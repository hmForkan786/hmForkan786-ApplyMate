//! Development runtime-state provisioning and loading.
//!
//! The token is generated only by the explicit `provision` command, stored in
//! a current-user-only file outside the repository, and never printed.

use std::path::{Path, PathBuf};

use crate::auth::{hex_encode, now_unix_ms};
use crate::win::{self, CurrentUserDacl};

const TOKEN_FILE: &str = "control.token";
const INSTALL_FILE: &str = "install.id";
const RUNTIME_FILE: &str = "runtime.json";
const LOG_FILE: &str = "helper.log";

/// The per-install control token record. Never format this struct with Debug
/// in log statements: `token_hex` is a secret.
pub struct TokenRecord {
    pub token_hex: String,
    pub issued_unix_ms: u64,
    pub expires_unix_ms: u64,
}

/// Metadata-only classification of the four first-run guard files.
///
/// This is the recovery-safe state evidence path: it never opens
/// `control.token`. The token is represented only by its presence and
/// filesystem length. Both are non-secret metadata and are sufficient to
/// preserve the guard without validating its contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStateClass {
    NotProvisioned,
    InstallIdOnly,
    PreservableBundle,
    Partial,
    Conflict,
    Unsupported,
}

impl RecoveryStateClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotProvisioned => "not_provisioned",
            Self::InstallIdOnly => "install_id_only",
            Self::PreservableBundle => "preservable_bundle",
            Self::Partial => "partial",
            Self::Conflict => "conflict",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Non-secret classification evidence. No token value, digest or parsed record
/// is ever stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryStateEvidence {
    pub class: RecoveryStateClass,
    pub install_id: Option<String>,
    pub token_present: bool,
    pub token_bytes: Option<u64>,
    pub runtime_present: bool,
    pub log_present: bool,
}

/// Metadata snapshot returned by [`StateMetadataProbe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryMetadata {
    pub present: bool,
    pub is_file: bool,
    pub is_dir: bool,
    pub is_reparse_point: bool,
    pub len: u64,
}

impl Default for EntryMetadata {
    fn default() -> Self {
        Self {
            present: false,
            is_file: false,
            is_dir: false,
            is_reparse_point: false,
            len: 0,
        }
    }
}

/// Read-only seam used by recovery classification. `inspect` may be called for
/// any guard file; `read_non_secret` must never be called for `control.token`.
pub trait StateMetadataProbe {
    fn inspect(&self, path: &Path) -> Result<EntryMetadata, String>;
    fn read_non_secret(&self, path: &Path) -> Result<Vec<u8>, String>;
}

/// Production probe. It inspects token metadata only and reads only the
/// non-secret Install ID and runtime-state files.
#[derive(Debug, Clone, Copy, Default)]
pub struct FilesystemStateMetadataProbe;

impl StateMetadataProbe for FilesystemStateMetadataProbe {
    fn inspect(&self, path: &Path) -> Result<EntryMetadata, String> {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) => {
                let is_reparse_point = win::is_reparse_point(path)
                    .map_err(|_| "state file reparse status could not be inspected".to_string())?;
                Ok(EntryMetadata {
                    present: true,
                    is_file: metadata.is_file(),
                    is_dir: metadata.is_dir(),
                    is_reparse_point,
                    len: metadata.len(),
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(EntryMetadata::default())
            }
            Err(_) => Err("state file metadata could not be inspected".to_string()),
        }
    }

    fn read_non_secret(&self, path: &Path) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|_| "non-secret state file could not be read".to_string())
    }
}

/// Classifies recovery state metadata without opening `control.token`.
///
/// `expected_install_id` is optional: when supplied, a different valid ID is
/// reported as [`RecoveryStateClass::Conflict`] rather than being preserved.
pub fn classify_recovery_state<P: StateMetadataProbe>(
    state_dir: &Path,
    expected_install_id: Option<&str>,
    probe: &P,
) -> Result<RecoveryStateEvidence, String> {
    let install_path = state_dir.join(INSTALL_FILE);
    let token_path = state_dir.join(TOKEN_FILE);
    let runtime_path = state_dir.join(RUNTIME_FILE);
    let log_path = state_dir.join(LOG_FILE);

    let install = probe.inspect(&install_path)?;
    let token = probe.inspect(&token_path)?;
    let runtime = probe.inspect(&runtime_path)?;
    let log = probe.inspect(&log_path)?;

    for (entry, field) in [
        (install, "install.id"),
        (token, "control.token"),
        (runtime, "runtime.json"),
        (log, "helper.log"),
    ] {
        if !entry.present {
            continue;
        }
        if entry.is_reparse_point || (!entry.is_file && !entry.is_dir) {
            return Err(format!("{} has an unsupported filesystem type", field));
        }
        if entry.is_dir {
            return Err(format!("{} must be a file, not a directory", field));
        }
    }

    let evidence = |class| RecoveryStateEvidence {
        class,
        install_id: None,
        token_present: token.present,
        token_bytes: if token.present { Some(token.len) } else { None },
        runtime_present: runtime.present,
        log_present: log.present,
    };

    if !install.present && !token.present && !runtime.present && !log.present {
        return Ok(evidence(RecoveryStateClass::NotProvisioned));
    }
    if !install.present {
        return Ok(evidence(RecoveryStateClass::Unsupported));
    }

    let install_bytes = probe.read_non_secret(&install_path)?;
    let install_id = parse_install_id_bytes(&install_bytes)
        .map_err(|_| "install.id is malformed".to_string())?;
    if let Some(expected) = expected_install_id {
        if !install_id.eq_ignore_ascii_case(expected) {
            return Ok(RecoveryStateEvidence {
                install_id: Some(install_id),
                ..evidence(RecoveryStateClass::Conflict)
            });
        }
    }

    let runtime_ok = if runtime.present {
        probe.read_non_secret(&runtime_path)? == b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n"
    } else {
        false
    };
    if runtime.present && !runtime_ok {
        return Ok(RecoveryStateEvidence {
            install_id: Some(install_id),
            ..evidence(RecoveryStateClass::Conflict)
        });
    }
    if token.present && token.len == 0 {
        return Ok(RecoveryStateEvidence {
            install_id: Some(install_id),
            ..evidence(RecoveryStateClass::Conflict)
        });
    }

    let class = if token.present && runtime.present && log.present {
        RecoveryStateClass::PreservableBundle
    } else if !token.present && !runtime.present && !log.present {
        RecoveryStateClass::InstallIdOnly
    } else {
        RecoveryStateClass::Partial
    };
    Ok(RecoveryStateEvidence {
        class,
        install_id: Some(install_id),
        ..evidence(class)
    })
}

/// Convenience wrapper using the production metadata-only probe.
pub fn classify_recovery_state_default(
    state_dir: &Path,
    expected_install_id: Option<&str>,
) -> Result<RecoveryStateEvidence, String> {
    classify_recovery_state(
        state_dir,
        expected_install_id,
        &FilesystemStateMetadataProbe,
    )
}

fn parse_install_id_bytes(bytes: &[u8]) -> Result<String, ()> {
    let text = String::from_utf8(bytes.to_vec()).map_err(|_| ())?;
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix("install_id="))
        .ok_or(())?;
    if value.len() != 16 || !crate::auth::is_hex(value) {
        return Err(());
    }
    Ok(value.to_string())
}

/// Default state location, used only when no `--state-dir` is given.
///
/// Resolution is delegated to the shared layout helper so the Helper and
/// first-run agree on `%APPDATA%\ApplyMate`. The temporary fallback is used
/// only when the environment exposes neither APPDATA nor USERPROFILE; it is
/// portable and contains no user-specific path.
pub fn default_state_dir() -> PathBuf {
    crate::install_layout::user_data_root_from_env()
        .map(|root| root.join(crate::install_layout::RUNTIME_STATE_DIR_NAME))
        .unwrap_or_else(|_| {
            std::env::temp_dir()
                .join(crate::install_layout::USER_DATA_DIR_NAME)
                .join(crate::install_layout::RUNTIME_STATE_DIR_NAME)
        })
}

/// How provisioning should treat an existing install identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallIdPolicy {
    /// Generate a fresh Install ID only when none exists. An existing ID is
    /// never overwritten because `CREATE_NEW` semantics are preserved.
    GenerateNew,
    /// Reuse a valid existing Install ID byte-for-byte. This is the only
    /// policy used by the supported `provision` CLI command.
    PreserveExisting,
}

/// Explicit development provisioning. Refuses to overwrite an existing token.
///
/// The supported CLI wrapper uses [`InstallIdPolicy::PreserveExisting`] so an
/// existing valid Install ID is never replaced by first-run provisioning.
pub fn provision(state_dir: &Path) -> Result<PathBuf, String> {
    provision_with_install_id_policy(state_dir, InstallIdPolicy::PreserveExisting)
}

/// Policy-taking provisioning seam. All preflight checks happen before any
/// provisioning file is generated or written.
pub fn provision_with_install_id_policy(
    state_dir: &Path,
    policy: InstallIdPolicy,
) -> Result<PathBuf, String> {
    // Complete every preflight check before creating even the state directory.
    // A refusal therefore leaves no new filesystem artifact behind.
    let token_path = state_dir.join(TOKEN_FILE);
    if token_path.exists() {
        return Err("token already provisioned; refusing to overwrite".to_string());
    }

    // These files are only ever created by this function. Their presence
    // without a token indicates an unsupported partial state; fail before
    // generating or writing anything.
    for conflicting in [RUNTIME_FILE, LOG_FILE] {
        if state_dir.join(conflicting).exists() {
            return Err(format!(
                "{} already present; refusing to overwrite",
                conflicting
            ));
        }
    }

    let install_path = state_dir.join(INSTALL_FILE);
    let (install_id, must_write_install) = if install_path.exists() {
        match policy {
            InstallIdPolicy::PreserveExisting => (
                install_id(state_dir)
                    .map_err(|_| "install id is malformed; refusing to provision".to_string())?,
                false,
            ),
            InstallIdPolicy::GenerateNew => {
                return Err("install id already present; refusing to overwrite".to_string())
            }
        }
    } else {
        (hex_encode(&win::random_bytes(8)?), true)
    };

    let dacl = CurrentUserDacl::new()?;
    win::create_private_dir(state_dir, &dacl)?;

    let token_bytes = win::random_bytes(32)?;
    let token_hex = hex_encode(&token_bytes);
    let issued = now_unix_ms();
    // Development tokens expire after one year. Production secret handling
    // (DPAPI / OS credential store) is deferred and documented in the report.
    let expires = issued.saturating_add(365 * 24 * 60 * 60 * 1000);

    let token_contents = format!(
        "v=1\ntoken_hex={}\nissued_unix_ms={}\nexpires_unix_ms={}\n",
        token_hex, issued, expires
    );

    // Write the Install ID first when it is absent: an interruption at this
    // point leaves a supported, recoverable state. The control token guard is
    // written last so a failure before that point never poisons the directory.
    if must_write_install {
        write_private(
            state_dir,
            INSTALL_FILE,
            format!("install_id={}\n", install_id).as_bytes(),
            &dacl,
        )?;
    }
    write_private(
        state_dir,
        RUNTIME_FILE,
        b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
        &dacl,
    )?;
    write_private(state_dir, LOG_FILE, b"", &dacl)?;
    write_private(state_dir, TOKEN_FILE, token_contents.as_bytes(), &dacl)?;

    Ok(token_path)
}

/// Loads the token record. The token is returned to the caller only; it is
/// never printed or logged by this module.
pub fn load_token(state_dir: &Path) -> Result<TokenRecord, String> {
    let text = std::fs::read_to_string(state_dir.join(TOKEN_FILE))
        .map_err(|_| "control token file is missing or unreadable".to_string())?;
    let mut version = None;
    let mut token_hex = None;
    let mut issued = None;
    let mut expires = None;

    for line in text.lines() {
        if let Some(v) = line.strip_prefix("v=") {
            version = Some(v);
        } else if let Some(v) = line.strip_prefix("token_hex=") {
            token_hex = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("issued_unix_ms=") {
            issued = Some(
                v.parse::<u64>()
                    .map_err(|_| "invalid issue time".to_string())?,
            );
        } else if let Some(v) = line.strip_prefix("expires_unix_ms=") {
            expires = Some(
                v.parse::<u64>()
                    .map_err(|_| "invalid expiry time".to_string())?,
            );
        }
    }

    if version != Some("1") {
        return Err("unsupported token record version".to_string());
    }
    let token_hex = token_hex.ok_or_else(|| "token field missing".to_string())?;
    let issued = issued.ok_or_else(|| "issue time missing".to_string())?;
    let expires = expires.ok_or_else(|| "expiry time missing".to_string())?;
    if token_hex.len() != 64 || !crate::auth::is_hex(&token_hex) {
        return Err("stored token is malformed".to_string());
    }

    Ok(TokenRecord {
        token_hex,
        issued_unix_ms: issued,
        expires_unix_ms: expires,
    })
}

/// Returns the install id generated during provisioning.
pub fn install_id(state_dir: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(state_dir.join(INSTALL_FILE))
        .map_err(|_| "install id file is missing".to_string())?;
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix("install_id="))
        .ok_or_else(|| "install id field missing".to_string())?;
    if value.len() != 16 || !crate::auth::is_hex(value) {
        return Err("install id is malformed".to_string());
    }
    Ok(value.to_string())
}

/// The local-only named pipe endpoint for this install.
pub fn pipe_name(state_dir: &Path) -> Result<String, String> {
    Ok(format!(
        "\\\\.\\pipe\\ApplyMate.RuntimeManager.{}",
        install_id(state_dir)?
    ))
}

/// Log file path in the state directory.
pub fn log_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LOG_FILE)
}

fn write_private(
    state_dir: &Path,
    name: &str,
    bytes: &[u8],
    dacl: &CurrentUserDacl,
) -> Result<(), String> {
    let handle = win::create_private_file(&state_dir.join(name), dacl)?;
    win::write_all_sync(&handle, bytes)
}
