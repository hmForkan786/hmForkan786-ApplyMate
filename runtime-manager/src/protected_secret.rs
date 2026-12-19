//! Versioned DPAPI-protected secret files with atomic replacement.
//!
//! This module provides storage primitives only. It does not generate,
//! provision, log, or expose secret values. Plaintext is held only in the
//! short-lived [`ProtectedSecret`] wrapper, whose `Debug` implementation is
//! redacted. All production crypto uses CurrentUser DPAPI via `win.rs`.

use std::path::{Path, PathBuf};

use crate::auth::hex_encode;
use crate::win::{self, CurrentUserDacl, OwnedHandle};

/// Maximum total protected file size.
pub const MAX_FILE_BYTES: u64 = 128 * 1024;
/// Maximum DPAPI payload length accepted from an envelope.
pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

const MAGIC: &[u8] = b"APPLYRM-SECRET\n";
const SEPARATOR: &[u8] = b"\n--PAYLOAD--\n";
const SCHEMA: u32 = 1;
const ALGORITHM: &str = "dpapi-currentuser";

/// Fixed, non-sensitive failure classes. No raw error or payload is retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStoreError {
    NotFound,
    UnsafePath,
    Oversized,
    MalformedEnvelope,
    UnknownSchema,
    UnknownKind,
    KindMismatch,
    InstallIdMismatch,
    InvalidRevision,
    InvalidPayload,
    DpapiFailed,
    DaclFailed,
    WriteFailed,
    ReplaceFailed,
    /// A single previous record already exists; rotation would exceed the
    /// maximum-one-previous-key rule.
    PreviousExists,
    /// The current record could not be replaced and the transaction-local
    /// previous record could not be removed again. State needs owner review.
    RotationRollbackFailed,
    /// Recovery requested, but current and previous records do not hold the
    /// same key. A distinct previous key is never removed by recovery.
    NotInterrupted,
    TooLarge,
}

impl SecretStoreError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "secret_not_found",
            Self::UnsafePath => "secret_unsafe_path",
            Self::Oversized => "secret_oversized",
            Self::MalformedEnvelope => "secret_envelope_malformed",
            Self::UnknownSchema => "secret_schema_unknown",
            Self::UnknownKind => "secret_kind_unknown",
            Self::KindMismatch => "secret_kind_mismatch",
            Self::InstallIdMismatch => "secret_install_mismatch",
            Self::InvalidRevision => "secret_revision_invalid",
            Self::InvalidPayload => "secret_payload_invalid",
            Self::DpapiFailed => "secret_dpapi_failed",
            Self::DaclFailed => "secret_dacl_failed",
            Self::WriteFailed => "secret_write_failed",
            Self::ReplaceFailed => "secret_replace_failed",
            Self::PreviousExists => "secret_previous_exists",
            Self::RotationRollbackFailed => "secret_rotation_rollback_failed",
            Self::NotInterrupted => "secret_rotation_not_interrupted",
            Self::TooLarge => "secret_too_large",
        }
    }
}

/// Secret kinds authorized for this helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    WorkerToken,
    /// Distinct HMAC secret for the Laravel <-> Python extraction bridge.
    WorkerHmacSecret,
    DbProbe,
    RuntimeControl,
    DbShutdown,
    AppKey,
    PreviousAppKey,
    /// Password for the least-privilege Laravel application database account.
    AppDb,
    /// Owner-supplied administrative password for the isolated MariaDB instance.
    DbAdmin,
}

impl SecretKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkerToken => "worker_token",
            Self::WorkerHmacSecret => "worker_hmac_secret",
            Self::DbProbe => "db_probe",
            Self::RuntimeControl => "runtime_control",
            Self::DbShutdown => "db_shutdown",
            Self::AppKey => "app_key",
            Self::PreviousAppKey => "app_previous_key",
            Self::AppDb => "app_db",
            Self::DbAdmin => "db_admin",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "worker_token" => Some(Self::WorkerToken),
            "worker_hmac_secret" => Some(Self::WorkerHmacSecret),
            "db_probe" => Some(Self::DbProbe),
            "runtime_control" => Some(Self::RuntimeControl),
            "db_shutdown" => Some(Self::DbShutdown),
            "app_key" => Some(Self::AppKey),
            "app_previous_key" => Some(Self::PreviousAppKey),
            "app_db" => Some(Self::AppDb),
            "db_admin" => Some(Self::DbAdmin),
            _ => None,
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            Self::WorkerToken => "worker_token.v1.bin",
            Self::WorkerHmacSecret => "worker_hmac_secret.v1.bin",
            Self::DbProbe => "db_probe.v1.bin",
            Self::RuntimeControl => "runtime_control.v1.bin",
            Self::DbShutdown => "db_shutdown.v1.bin",
            Self::AppKey => "app_key.v1.bin",
            Self::PreviousAppKey => "app_previous_key.v1.bin",
            Self::AppDb => "app_db.v1.bin",
            Self::DbAdmin => "db_admin.v1.bin",
        }
    }
}

/// Short-lived, redacted plaintext wrapper.
#[derive(Clone, PartialEq, Eq)]
pub struct ProtectedSecret {
    kind: SecretKind,
    revision: u64,
    bytes: Vec<u8>,
}

impl std::fmt::Debug for ProtectedSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProtectedSecret")
            .field("kind", &self.kind)
            .field("bytes", &"<redacted>")
            .finish()
    }
}

impl ProtectedSecret {
    pub fn kind(&self) -> SecretKind {
        self.kind
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Crate-private access for future typed providers. Callers must not log or
    /// serialize the returned bytes.
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Parsed envelope metadata plus the protected payload.
struct Envelope {
    kind: SecretKind,
    install_id: String,
    revision: u64,
    payload: Vec<u8>,
}

impl std::fmt::Debug for Envelope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Envelope")
            .field("kind", &self.kind)
            .field("install_id", &"<redacted>")
            .field("revision", &self.revision)
            .field("payload", &"<redacted>")
            .finish()
    }
}

/// Fixed DPAPI failure marker. No error text can carry plaintext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpapiFailure;

/// Mockable DPAPI seam. Production uses [`WindowsDpapi`].
pub trait DpapiProvider {
    fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, DpapiFailure>;
    fn unprotect(&self, payload: &[u8]) -> Result<Vec<u8>, DpapiFailure>;
}

/// CurrentUser DPAPI implementation. Never uses machine scope.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsDpapi;

impl DpapiProvider for WindowsDpapi {
    fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, DpapiFailure> {
        win::protect_current_user(plaintext).map_err(|_| DpapiFailure)
    }

    fn unprotect(&self, payload: &[u8]) -> Result<Vec<u8>, DpapiFailure> {
        win::unprotect_current_user(payload).map_err(|_| DpapiFailure)
    }
}

fn valid_install_id(value: &str) -> bool {
    value.len() == 16
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        && value.bytes().all(|byte| !byte.is_ascii_uppercase())
}

fn build_envelope(
    kind: SecretKind,
    install_id: &str,
    revision: u64,
    payload: &[u8],
) -> Result<Vec<u8>, SecretStoreError> {
    if !valid_install_id(install_id) || revision == 0 || payload.is_empty() {
        return Err(SecretStoreError::MalformedEnvelope);
    }
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(SecretStoreError::TooLarge);
    }
    let mut bytes = Vec::with_capacity(MAGIC.len() + 160 + payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(
        format!(
            "v={}\nkind={}\nalg={}\ninstall_id={}\nrevision={}",
            SCHEMA,
            kind.as_str(),
            ALGORITHM,
            install_id,
            revision
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(SEPARATOR);
    bytes.extend_from_slice(payload);
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(SecretStoreError::TooLarge);
    }
    Ok(bytes)
}

fn parse_envelope(bytes: &[u8]) -> Result<Envelope, SecretStoreError> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(SecretStoreError::Oversized);
    }
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or(SecretStoreError::MalformedEnvelope)?;
    let split = find_subslice(rest, SEPARATOR).ok_or(SecretStoreError::MalformedEnvelope)?;
    let header = &rest[..split];
    let payload = &rest[split + SEPARATOR.len()..];
    if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES {
        return Err(SecretStoreError::InvalidPayload);
    }
    let header = std::str::from_utf8(header).map_err(|_| SecretStoreError::MalformedEnvelope)?;
    let lines: Vec<&str> = header.lines().collect();
    if lines.len() != 5 {
        return Err(SecretStoreError::MalformedEnvelope);
    }
    let version_text = lines[0]
        .strip_prefix("v=")
        .ok_or(SecretStoreError::MalformedEnvelope)?;
    let version: u32 = version_text
        .parse()
        .map_err(|_| SecretStoreError::UnknownSchema)?;
    if version != SCHEMA {
        return Err(SecretStoreError::UnknownSchema);
    }
    let kind_text = lines[1]
        .strip_prefix("kind=")
        .ok_or(SecretStoreError::MalformedEnvelope)?;
    let kind = SecretKind::parse(kind_text).ok_or(SecretStoreError::UnknownKind)?;
    let algorithm = lines[2]
        .strip_prefix("alg=")
        .ok_or(SecretStoreError::MalformedEnvelope)?;
    if algorithm != ALGORITHM {
        return Err(SecretStoreError::MalformedEnvelope);
    }
    let install_id = lines[3]
        .strip_prefix("install_id=")
        .ok_or(SecretStoreError::MalformedEnvelope)?
        .to_string();
    if !valid_install_id(&install_id) {
        return Err(SecretStoreError::MalformedEnvelope);
    }
    let revision_text = lines[4]
        .strip_prefix("revision=")
        .ok_or(SecretStoreError::MalformedEnvelope)?;
    let revision: u64 = revision_text
        .parse()
        .map_err(|_| SecretStoreError::InvalidRevision)?;
    if revision == 0 {
        return Err(SecretStoreError::InvalidRevision);
    }
    Ok(Envelope {
        kind,
        install_id,
        revision,
        payload: payload.to_vec(),
    })
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Protected storage rooted at a caller-supplied secrets directory.
pub struct ProtectedSecretStore<P: DpapiProvider> {
    dpapi: P,
    dir: PathBuf,
}

impl<P: DpapiProvider> ProtectedSecretStore<P> {
    pub fn new(dpapi: P, dir: PathBuf) -> Self {
        Self { dpapi, dir }
    }

    fn path(&self, kind: SecretKind) -> PathBuf {
        self.dir.join(kind.file_name())
    }

    /// Reads and unprotects a secret. Missing files are not an error.
    pub fn read(
        &self,
        kind: SecretKind,
        expected_install_id: &str,
    ) -> Result<Option<ProtectedSecret>, SecretStoreError> {
        let path = self.path(kind);
        if !path.exists() {
            return Ok(None);
        }
        if is_unsafe_path(&path)? {
            return Err(SecretStoreError::UnsafePath);
        }
        let metadata = std::fs::metadata(&path).map_err(|_| SecretStoreError::NotFound)?;
        if metadata.len() > MAX_FILE_BYTES {
            return Err(SecretStoreError::Oversized);
        }
        let bytes = std::fs::read(&path).map_err(|_| SecretStoreError::NotFound)?;
        let envelope = parse_envelope(&bytes)?;
        if envelope.kind != kind {
            return Err(SecretStoreError::KindMismatch);
        }
        if envelope.install_id != expected_install_id {
            return Err(SecretStoreError::InstallIdMismatch);
        }
        let plaintext = self
            .dpapi
            .unprotect(&envelope.payload)
            .map_err(|_| SecretStoreError::DpapiFailed)?;
        if plaintext.is_empty() {
            return Err(SecretStoreError::InvalidPayload);
        }
        Ok(Some(ProtectedSecret {
            kind,
            revision: envelope.revision,
            bytes: plaintext,
        }))
    }

    /// Explicitly creates a protected file from a supplied value.
    /// Refuses to touch an existing destination. Callers own generation and
    /// authorization; this method only protects and stores.
    pub fn create(
        &self,
        kind: SecretKind,
        install_id: &str,
        revision: u64,
        plaintext: &[u8],
    ) -> Result<(), SecretStoreError> {
        if plaintext.is_empty() {
            return Err(SecretStoreError::InvalidPayload);
        }
        let path = self.path(kind);
        if path.exists() {
            return Err(SecretStoreError::ReplaceFailed);
        }
        self.write_new_file(kind, install_id, revision, plaintext, &path)
    }

    /// Explicitly removes one protected record after validating its install id.
    /// Used only by an owner-authorized previous-key removal command; never
    /// called automatically by lifecycle code.
    pub fn delete(
        &self,
        kind: SecretKind,
        expected_install_id: &str,
    ) -> Result<(), SecretStoreError> {
        let path = self.path(kind);
        if !path.exists() {
            return Err(SecretStoreError::NotFound);
        }
        if is_unsafe_path(&path)? {
            return Err(SecretStoreError::UnsafePath);
        }
        if self.read(kind, expected_install_id)?.is_none() {
            return Err(SecretStoreError::InstallIdMismatch);
        }
        std::fs::remove_file(&path).map_err(|_| SecretStoreError::ReplaceFailed)
    }

    /// Explicitly replaces an existing valid secret with a supplied value.
    /// The destination must already exist and validate; no implicit creation,
    /// generation, or silent overwrite is performed.
    pub fn replace(
        &self,
        kind: SecretKind,
        expected_install_id: &str,
        revision: u64,
        plaintext: &[u8],
    ) -> Result<(), SecretStoreError> {
        if plaintext.is_empty() {
            return Err(SecretStoreError::InvalidPayload);
        }
        let path = self.path(kind);
        if !path.exists() {
            return Err(SecretStoreError::NotFound);
        }
        if is_unsafe_path(&path)? {
            return Err(SecretStoreError::UnsafePath);
        }
        // Preserve the prior value: validate before any write or rename.
        if self.read(kind, expected_install_id)?.is_none() {
            return Err(SecretStoreError::NotFound);
        }
        self.write_new_file(kind, expected_install_id, revision, plaintext, &path)
    }

    /// Atomically promotes the current record to the single previous record and
    /// installs a new current record.
    ///
    /// Both records are fully protected and staged on disk before either live
    /// path is touched. Commit order is previous-first, current-second, so the
    /// only intermediate state that can exist is `previous == old current`,
    /// which still decrypts every value written with the old key.
    ///
    /// If the current commit fails, the transaction-local previous record is
    /// removed again, restoring exactly the pre-rotation state. The entry check
    /// (`previous` absent) plus the non-replacing commit mean that file can only
    /// be the one created by this call; no previously established previous key
    /// can ever be removed by this rollback.
    pub fn rotate_current_to_previous(
        &self,
        install_id: &str,
        new_revision: u64,
        new_plaintext: &[u8],
    ) -> Result<(), SecretStoreError> {
        if new_plaintext.is_empty() {
            return Err(SecretStoreError::InvalidPayload);
        }
        let current_path = self.path(SecretKind::AppKey);
        let previous_path = self.path(SecretKind::PreviousAppKey);
        if previous_path.exists() {
            return Err(SecretStoreError::PreviousExists);
        }
        // `read` performs the unsafe-path check for the current record.
        let original = self
            .read(SecretKind::AppKey, install_id)?
            .ok_or(SecretStoreError::NotFound)?;
        if new_revision == 0 || new_revision <= original.revision {
            return Err(SecretStoreError::InvalidRevision);
        }
        if original.bytes.as_slice() == new_plaintext {
            return Err(SecretStoreError::InvalidPayload);
        }

        let dacl = CurrentUserDacl::new().map_err(|_| SecretStoreError::DaclFailed)?;
        win::create_private_dir(&self.dir, &dacl).map_err(|_| SecretStoreError::DaclFailed)?;

        // Stage both records before touching a live path.
        let previous_bytes =
            self.envelope_bytes(SecretKind::PreviousAppKey, install_id, 1, &original.bytes)?;
        let current_bytes =
            self.envelope_bytes(SecretKind::AppKey, install_id, new_revision, new_plaintext)?;
        let previous_temp = self.temp_path(SecretKind::PreviousAppKey)?;
        let current_temp = self.temp_path(SecretKind::AppKey)?;
        let staged = write_protected_file(&previous_temp, &previous_bytes, &dacl)
            .and_then(|()| write_protected_file(&current_temp, &current_bytes, &dacl));
        if staged.is_err() {
            let _ = std::fs::remove_file(&previous_temp);
            let _ = std::fs::remove_file(&current_temp);
            return Err(SecretStoreError::WriteFailed);
        }

        // Commit 1/2: create the previous record. Never replaces an existing one.
        if win::atomic_move_new(&previous_temp, &previous_path).is_err() {
            let _ = std::fs::remove_file(&previous_temp);
            let _ = std::fs::remove_file(&current_temp);
            return Err(SecretStoreError::ReplaceFailed);
        }

        // Commit 2/2: replace the current record. On failure, roll back 1/2.
        if win::atomic_replace(&current_temp, &current_path).is_err() {
            let _ = std::fs::remove_file(&current_temp);
            return Err(self.rollback_rotation(&previous_path));
        }

        Ok(())
    }

    /// Removes only the previous record created by an in-flight rotation whose
    /// current commit failed. Called exclusively from
    /// [`Self::rotate_current_to_previous`] on its error path.
    fn rollback_rotation(&self, previous_path: &Path) -> SecretStoreError {
        match std::fs::remove_file(previous_path) {
            Ok(()) => SecretStoreError::ReplaceFailed,
            Err(_) => SecretStoreError::RotationRollbackFailed,
        }
    }

    fn envelope_bytes(
        &self,
        kind: SecretKind,
        install_id: &str,
        revision: u64,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, SecretStoreError> {
        let payload = self
            .dpapi
            .protect(plaintext)
            .map_err(|_| SecretStoreError::DpapiFailed)?;
        build_envelope(kind, install_id, revision, &payload)
    }

    fn temp_path(&self, kind: SecretKind) -> Result<PathBuf, SecretStoreError> {
        Ok(self.dir.join(format!(
            ".{}.{}.tmp",
            kind.file_name(),
            hex_encode(&win::random_bytes(16).map_err(|_| SecretStoreError::DaclFailed)?)
        )))
    }

    fn write_new_file(
        &self,
        kind: SecretKind,
        install_id: &str,
        revision: u64,
        plaintext: &[u8],
        path: &Path,
    ) -> Result<(), SecretStoreError> {
        let bytes = self.envelope_bytes(kind, install_id, revision, plaintext)?;
        let dacl = CurrentUserDacl::new().map_err(|_| SecretStoreError::DaclFailed)?;
        win::create_private_dir(&self.dir, &dacl).map_err(|_| SecretStoreError::DaclFailed)?;
        let temp_path = self.temp_path(kind)?;
        let result = write_protected_file(&temp_path, &bytes, &dacl)
            .map_err(|_| SecretStoreError::WriteFailed)
            .and_then(|()| {
                win::atomic_replace(&temp_path, path).map_err(|_| SecretStoreError::ReplaceFailed)
            });
        if result.is_err() {
            let _ = std::fs::remove_file(&temp_path);
        }
        result
    }
}

fn is_unsafe_path(path: &Path) -> Result<bool, SecretStoreError> {
    win::is_reparse_point(path).map_err(|_| SecretStoreError::UnsafePath)
}

fn write_protected_file(path: &Path, bytes: &[u8], dacl: &CurrentUserDacl) -> Result<(), String> {
    let handle: OwnedHandle = win::create_private_file(path, dacl)?;
    win::write_all_sync(&handle, bytes)?;
    win::flush_file(&handle)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const INSTALL: &str = "0123456789abcdef";
    const TOKEN: &str = "synthetic-worker-token-4f1a";

    static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "applymate-secret-test-{}-{}",
            std::process::id(),
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[derive(Clone)]
    struct MockDpapi {
        fail: bool,
    }

    impl DpapiProvider for MockDpapi {
        fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, DpapiFailure> {
            if self.fail {
                return Err(DpapiFailure);
            }
            Ok(plaintext.iter().map(|byte| byte ^ 0xa5).collect())
        }

        fn unprotect(&self, payload: &[u8]) -> Result<Vec<u8>, DpapiFailure> {
            if self.fail {
                return Err(DpapiFailure);
            }
            if payload.is_empty() {
                return Err(DpapiFailure);
            }
            Ok(payload.iter().map(|byte| byte ^ 0xa5).collect())
        }
    }

    fn good_store(dir: &Path) -> ProtectedSecretStore<MockDpapi> {
        ProtectedSecretStore::new(MockDpapi { fail: false }, dir.to_path_buf())
    }

    fn raw_envelope(
        version: &str,
        kind: &str,
        algorithm: &str,
        install: &str,
        revision: &str,
        payload: &[u8],
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(
            format!(
                "v={}\nkind={}\nalg={}\ninstall_id={}\nrevision={}",
                version, kind, algorithm, install, revision
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(SEPARATOR);
        bytes.extend_from_slice(payload);
        bytes
    }

    fn write_raw(dir: &Path, name: &str, bytes: &[u8]) {
        let dacl = CurrentUserDacl::new().expect("dacl");
        win::create_private_dir(dir, &dacl).expect("dir");
        let path = dir.join(name);
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        let handle = win::create_private_file(&path, &dacl).expect("file");
        win::write_all_sync(&handle, bytes).expect("write");
        win::flush_file(&handle).expect("flush");
    }

    fn valid_secret_text(store: &ProtectedSecretStore<MockDpapi>) -> String {
        let secret = store
            .read(SecretKind::WorkerToken, INSTALL)
            .expect("read")
            .expect("present");
        String::from_utf8(secret.as_bytes().to_vec()).expect("utf8")
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let dir = temp_dir();
        let store = good_store(&dir);
        assert!(store
            .read(SecretKind::WorkerToken, INSTALL)
            .expect("read")
            .is_none());
    }

    #[test]
    fn corrupt_envelope_is_rejected() {
        let dir = temp_dir();
        write_raw(
            &dir,
            SecretKind::WorkerToken.file_name(),
            b"not an envelope",
        );
        assert_eq!(
            good_store(&dir)
                .read(SecretKind::WorkerToken, INSTALL)
                .unwrap_err(),
            SecretStoreError::MalformedEnvelope
        );
    }

    #[test]
    fn unknown_schema_version_is_rejected() {
        let dir = temp_dir();
        let bytes = raw_envelope("2", "worker_token", ALGORITHM, INSTALL, "1", b"abc");
        write_raw(&dir, SecretKind::WorkerToken.file_name(), &bytes);
        assert_eq!(
            good_store(&dir)
                .read(SecretKind::WorkerToken, INSTALL)
                .unwrap_err(),
            SecretStoreError::UnknownSchema
        );
    }

    #[test]
    fn wrong_secret_kind_is_rejected() {
        let dir = temp_dir();
        let bytes = raw_envelope("1", "db_probe", ALGORITHM, INSTALL, "1", b"abc");
        write_raw(&dir, SecretKind::WorkerToken.file_name(), &bytes);
        assert_eq!(
            good_store(&dir)
                .read(SecretKind::WorkerToken, INSTALL)
                .unwrap_err(),
            SecretStoreError::KindMismatch
        );
    }

    #[test]
    fn wrong_install_id_is_rejected() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        assert_eq!(
            store
                .read(SecretKind::WorkerToken, "ffffffffffffffff")
                .unwrap_err(),
            SecretStoreError::InstallIdMismatch
        );
    }

    #[test]
    fn invalid_revision_is_rejected() {
        let dir = temp_dir();
        let bytes = raw_envelope("1", "worker_token", ALGORITHM, INSTALL, "0", b"abc");
        write_raw(&dir, SecretKind::WorkerToken.file_name(), &bytes);
        assert_eq!(
            good_store(&dir)
                .read(SecretKind::WorkerToken, INSTALL)
                .unwrap_err(),
            SecretStoreError::InvalidRevision
        );
    }

    #[test]
    fn oversized_payload_is_rejected() {
        let dir = temp_dir();
        let payload = vec![1u8; MAX_PAYLOAD_BYTES + 1];
        let bytes = raw_envelope("1", "worker_token", ALGORITHM, INSTALL, "1", &payload);
        write_raw(&dir, SecretKind::WorkerToken.file_name(), &bytes);
        assert_eq!(
            good_store(&dir)
                .read(SecretKind::WorkerToken, INSTALL)
                .unwrap_err(),
            SecretStoreError::InvalidPayload
        );
    }

    #[test]
    fn failed_atomic_replacement_preserves_prior_file() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        let _lock =
            win::open_share_read_no_delete(&store.path(SecretKind::WorkerToken)).expect("lock");
        assert_eq!(
            store
                .replace(SecretKind::WorkerToken, INSTALL, 2, b"replacement")
                .unwrap_err(),
            SecretStoreError::ReplaceFailed
        );
        drop(_lock);
        assert_eq!(valid_secret_text(&store), TOKEN);
    }

    fn read_bytes(store: &ProtectedSecretStore<MockDpapi>, kind: SecretKind) -> Option<Vec<u8>> {
        store
            .read(kind, INSTALL)
            .expect("read")
            .map(|secret| secret.bytes.clone())
    }

    fn app_key_revision(store: &ProtectedSecretStore<MockDpapi>) -> Option<u64> {
        store
            .read(SecretKind::AppKey, INSTALL)
            .expect("read")
            .map(|secret| secret.revision)
    }

    #[test]
    fn rotation_promotes_current_to_previous_atomically() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::AppKey, INSTALL, 1, b"first-key")
            .expect("create");
        store
            .rotate_current_to_previous(INSTALL, 2, b"second-key")
            .expect("rotate");

        assert_eq!(
            read_bytes(&store, SecretKind::AppKey).as_deref(),
            Some(&b"second-key"[..])
        );
        assert_eq!(
            read_bytes(&store, SecretKind::PreviousAppKey).as_deref(),
            Some(&b"first-key"[..])
        );
        assert_eq!(app_key_revision(&store), Some(2));
    }

    #[test]
    fn rotation_refuses_existing_previous_without_touching_it() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::AppKey, INSTALL, 1, b"current")
            .expect("create");
        store
            .create(SecretKind::PreviousAppKey, INSTALL, 1, b"established")
            .expect("previous");

        assert_eq!(
            store
                .rotate_current_to_previous(INSTALL, 2, b"next")
                .unwrap_err(),
            SecretStoreError::PreviousExists
        );
        assert_eq!(
            read_bytes(&store, SecretKind::AppKey).as_deref(),
            Some(&b"current"[..])
        );
        assert_eq!(
            read_bytes(&store, SecretKind::PreviousAppKey).as_deref(),
            Some(&b"established"[..])
        );
        assert_eq!(app_key_revision(&store), Some(1));
    }

    #[test]
    fn failed_current_commit_rolls_back_the_transaction() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::AppKey, INSTALL, 1, b"current")
            .expect("create");
        let _lock = win::open_share_read_no_delete(&store.path(SecretKind::AppKey)).expect("lock");

        assert_eq!(
            store
                .rotate_current_to_previous(INSTALL, 2, b"next")
                .unwrap_err(),
            SecretStoreError::ReplaceFailed
        );
        drop(_lock);

        // Exact pre-rotation state: current unchanged, no previous record.
        assert_eq!(
            read_bytes(&store, SecretKind::AppKey).as_deref(),
            Some(&b"current"[..])
        );
        assert!(read_bytes(&store, SecretKind::PreviousAppKey).is_none());
        assert_eq!(app_key_revision(&store), Some(1));
    }

    #[test]
    fn rotation_rejects_revision_regression_and_identical_key() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::AppKey, INSTALL, 3, b"current")
            .expect("create");

        assert_eq!(
            store
                .rotate_current_to_previous(INSTALL, 3, b"next")
                .unwrap_err(),
            SecretStoreError::InvalidRevision
        );
        assert_eq!(
            store
                .rotate_current_to_previous(INSTALL, 4, b"current")
                .unwrap_err(),
            SecretStoreError::InvalidPayload
        );
        assert!(read_bytes(&store, SecretKind::PreviousAppKey).is_none());
        assert_eq!(app_key_revision(&store), Some(3));
    }

    #[test]
    fn dpapi_failure_fails_closed() {
        let dir = temp_dir();
        let failing = ProtectedSecretStore::new(MockDpapi { fail: true }, dir.clone());
        assert_eq!(
            failing
                .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
                .unwrap_err(),
            SecretStoreError::DpapiFailed
        );
        let good = good_store(&dir);
        good.create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        assert_eq!(
            failing.read(SecretKind::WorkerToken, INSTALL).unwrap_err(),
            SecretStoreError::DpapiFailed
        );
    }

    #[test]
    fn debug_and_error_tokens_never_reveal_payload() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        let secret = store
            .read(SecretKind::WorkerToken, INSTALL)
            .expect("read")
            .expect("present");
        assert!(!format!("{:?}", secret).contains(TOKEN));
        assert!(!SecretStoreError::DpapiFailed.as_str().contains(TOKEN));
        assert!(!SecretStoreError::InstallIdMismatch
            .as_str()
            .contains(INSTALL));
    }

    #[test]
    fn no_plaintext_temporary_file_remains() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        let files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").path())
            .collect();
        assert_eq!(files.len(), 1);
        assert!(!files[0].to_string_lossy().contains(".tmp"));
        let bytes = std::fs::read(&files[0]).expect("read file");
        assert!(!bytes
            .windows(TOKEN.len())
            .any(|window| window == TOKEN.as_bytes()));
    }

    #[test]
    fn existing_valid_file_is_not_silently_overwritten() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        assert_eq!(
            store
                .create(SecretKind::WorkerToken, INSTALL, 2, b"other")
                .unwrap_err(),
            SecretStoreError::ReplaceFailed
        );
        assert_eq!(valid_secret_text(&store), TOKEN);
    }

    #[test]
    fn explicit_replacement_updates_value() {
        let dir = temp_dir();
        let store = good_store(&dir);
        store
            .create(SecretKind::WorkerToken, INSTALL, 1, TOKEN.as_bytes())
            .expect("create");
        store
            .replace(SecretKind::WorkerToken, INSTALL, 2, b"replacement-token")
            .expect("replace");
        assert_eq!(valid_secret_text(&store), "replacement-token");
    }
}

#[cfg(all(test, windows))]
mod windows_dpapi_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const WIN_INSTALL: &str = "abcdef0123456789";
    const SYNTHETIC: &str = "windows-dpapi-synthetic-secret";

    fn isolated_dir() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "applymate-dpapi-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn current_user_round_trip() {
        let protected = win::protect_current_user(SYNTHETIC.as_bytes()).expect("protect");
        assert_ne!(protected, SYNTHETIC.as_bytes());
        let plain = win::unprotect_current_user(&protected).expect("unprotect");
        assert_eq!(plain, SYNTHETIC.as_bytes());
    }

    #[test]
    fn corrupted_ciphertext_is_rejected() {
        let mut protected = win::protect_current_user(SYNTHETIC.as_bytes()).expect("protect");
        if let Some(byte) = protected.first_mut() {
            *byte ^= 0xff;
        }
        assert!(win::unprotect_current_user(&protected).is_err());
        assert!(win::unprotect_current_user(b"garbage").is_err());
    }

    #[test]
    fn protected_file_reload_after_simulated_restart() {
        let dir = isolated_dir();
        {
            let store = ProtectedSecretStore::new(WindowsDpapi, dir.clone());
            store
                .create(
                    SecretKind::WorkerToken,
                    WIN_INSTALL,
                    1,
                    SYNTHETIC.as_bytes(),
                )
                .expect("create");
        }
        let reloaded = ProtectedSecretStore::new(WindowsDpapi, dir);
        let secret = reloaded
            .read(SecretKind::WorkerToken, WIN_INSTALL)
            .expect("read")
            .expect("present");
        assert_eq!(secret.as_bytes(), SYNTHETIC.as_bytes());
    }

    #[test]
    fn dpapi_context_unavailability_fail_closed_is_structural() {
        // A genuinely different Windows user cannot be simulated inside this
        // single-user test process. Instead verify that unprotect of a random
        // blob fails closed and that no plaintext fallback exists.
        assert!(win::unprotect_current_user(b"not-a-dpapi-blob").is_err());
        assert!(win::unprotect_current_user(&[]).is_err());
    }
}
