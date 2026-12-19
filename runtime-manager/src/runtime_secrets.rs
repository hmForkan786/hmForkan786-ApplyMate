//! Typed facade over the protected secret store.
//!
//! This module deliberately has no generation, provisioning, CLI or IPC entry
//! point. It only protects supplied values and reads previously protected
//! values for future typed secret providers.

use std::path::PathBuf;

use crate::protected_secret::{ProtectedSecretStore, SecretKind, SecretStoreError, WindowsDpapi};
use crate::state;

/// Coarse, secret-free classification of the APP_KEY rotation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKeyRotationState {
    /// No current key is provisioned.
    Missing,
    /// Current key present, no previous key: nothing to rotate yet.
    Stable,
    /// Current and previous keys present and distinct: a rotation completed.
    Completed,
    /// Current and previous keys are identical: an interrupted rotation left
    /// the previous record behind and the current key was never replaced.
    Interrupted,
    /// A record exists but could not be read or validated.
    Invalid,
}

impl AppKeyRotationState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Stable => "stable",
            Self::Completed => "completed",
            Self::Interrupted => "interrupted",
            Self::Invalid => "invalid",
        }
    }
}

/// High-level access to the two authorized runtime secrets.
pub struct RuntimeSecrets {
    store: ProtectedSecretStore<WindowsDpapi>,
}

impl RuntimeSecrets {
    /// Uses the standard per-user runtime-state secrets directory.
    pub fn system() -> Self {
        Self::for_state_dir(&state::default_state_dir())
    }

    /// Derives the protected secrets directory from an explicit state root.
    /// All callers (helper and future provisioning) must use this single rule.
    pub fn for_state_dir(state_dir: &std::path::Path) -> Self {
        Self::with_dir(state_dir.join("secrets"))
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            store: ProtectedSecretStore::new(WindowsDpapi, dir),
        }
    }

    /// Reads the Worker token previously protected by an explicit provisioning
    /// step. Missing file yields `Ok(None)`; any uncertainty fails closed.
    pub fn load_worker_token(&self, install_id: &str) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::WorkerToken, install_id)
    }

    /// Reads the distinct HMAC secret used by the Laravel <-> Python bridge.
    pub fn load_worker_hmac_secret(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::WorkerHmacSecret, install_id)
    }

    /// Reads the dedicated MariaDB probe password. No account creation or
    /// database connection is performed here.
    pub fn load_db_probe_password(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::DbProbe, install_id)
    }

    /// Reads the separate runtime control credential used by the helper to
    /// authenticate to the Laravel control endpoint. The credential itself is
    /// never passed to a child process; only its SHA-256 digest may be.
    pub fn load_runtime_control_secret(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::RuntimeControl, install_id)
    }

    /// Reads the dedicated MariaDB shutdown password. Distinct from the
    /// USAGE-only probe credential and never used for health checks.
    pub fn load_db_shutdown_password(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::DbShutdown, install_id)
    }

    pub fn create_runtime_control_secret(
        &self,
        install_id: &str,
        revision: u64,
        value: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::RuntimeControl,
            install_id,
            revision,
            value.as_bytes(),
        )
    }

    pub fn create_db_shutdown_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::DbShutdown,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    /// Reads the protected Laravel application database password.
    pub fn load_app_db_password(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::AppDb, install_id)
    }

    /// Creates the DPAPI-protected Laravel application database password.
    pub fn create_app_db_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store
            .create(SecretKind::AppDb, install_id, revision, password.as_bytes())
    }

    /// Reads the current revision of the protected administrative record.
    /// Returns `None` only when no record exists; any uncertainty fails closed.
    pub fn db_admin_revision(&self, install_id: &str) -> Result<Option<u64>, SecretStoreError> {
        Ok(self
            .store
            .read(SecretKind::DbAdmin, install_id)?
            .map(|secret| secret.revision()))
    }

    /// Reads the owner-supplied isolated MariaDB administrative password.
    pub fn load_db_admin_password(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_string(SecretKind::DbAdmin, install_id)
    }

    /// Creates the DPAPI-protected administrative password. Refuses to
    /// overwrite an existing record.
    pub fn create_db_admin_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::DbAdmin,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    /// Replaces an existing DPAPI-protected administrative password. The store
    /// re-validates the record's kind, envelope, install id and DPAPI payload
    /// before committing the atomic replacement.
    pub fn replace_db_admin_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.replace(
            SecretKind::DbAdmin,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    /// Replaces an existing DPAPI-protected shutdown password after the caller
    /// has verified the current record state.
    pub fn replace_db_shutdown_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.replace(
            SecretKind::DbShutdown,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    /// Reads the protected Laravel APP_KEY. The value is returned only to
    /// callers that will immediately use it; it is never logged here.
    pub fn load_app_key(&self, install_id: &str) -> Result<Option<String>, SecretStoreError> {
        self.load_validated(SecretKind::AppKey, install_id)
    }

    /// Reads the single protected previous APP_KEY.
    pub fn load_previous_app_key(
        &self,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        self.load_validated(SecretKind::PreviousAppKey, install_id)
    }

    pub fn app_key_revision(&self, install_id: &str) -> Result<Option<u64>, SecretStoreError> {
        Ok(self
            .store
            .read(SecretKind::AppKey, install_id)?
            .map(|secret| secret.revision()))
    }

    pub fn delete_previous_app_key(&self, install_id: &str) -> Result<(), SecretStoreError> {
        self.store.delete(SecretKind::PreviousAppKey, install_id)
    }

    /// Describes the rotation state without exposing either key. Both records
    /// are read and validated, so any decryption or envelope failure is reported
    /// as [`AppKeyRotationState::Invalid`] rather than a false `Stable`.
    pub fn app_key_rotation_state(&self, install_id: &str) -> AppKeyRotationState {
        let current = match self.load_app_key(install_id) {
            Ok(Some(value)) => value,
            Ok(None) => return AppKeyRotationState::Missing,
            Err(_) => return AppKeyRotationState::Invalid,
        };
        match self.load_previous_app_key(install_id) {
            Ok(None) => AppKeyRotationState::Stable,
            Ok(Some(previous))
                if crate::auth::constant_time_eq(previous.as_bytes(), current.as_bytes()) =>
            {
                AppKeyRotationState::Interrupted
            }
            Ok(Some(_)) => AppKeyRotationState::Completed,
            Err(_) => AppKeyRotationState::Invalid,
        }
    }

    /// Recovers exactly one state: an interrupted rotation where the current and
    /// previous records hold the same key.
    ///
    /// Both records are read, envelope-checked, installation-bound, DPAPI-
    /// unprotected and format-validated before anything is removed. The equality
    /// check is repeated immediately before the delete. A distinct previous key
    /// (a completed rotation) is therefore never removed by this operation; that
    /// remains the explicit `clear_previous_app_key` action.
    pub fn recover_interrupted_rotation(&self, install_id: &str) -> Result<(), SecretStoreError> {
        let current = self
            .load_app_key(install_id)?
            .ok_or(SecretStoreError::NotFound)?;
        let previous = self
            .load_previous_app_key(install_id)?
            .ok_or(SecretStoreError::NotFound)?;
        if !crate::auth::constant_time_eq(current.as_bytes(), previous.as_bytes()) {
            return Err(SecretStoreError::NotInterrupted);
        }

        // Re-validate both records immediately before the mutation.
        let current = self
            .load_app_key(install_id)?
            .ok_or(SecretStoreError::NotFound)?;
        let previous = self
            .load_previous_app_key(install_id)?
            .ok_or(SecretStoreError::NotFound)?;
        if !crate::auth::constant_time_eq(current.as_bytes(), previous.as_bytes()) {
            return Err(SecretStoreError::NotInterrupted);
        }

        // `delete` re-validates kind, envelope, installation id and DPAPI.
        self.store.delete(SecretKind::PreviousAppKey, install_id)
    }

    /// Commits a manual rotation: current becomes the single previous key and
    /// `new_key` becomes the current key at `new_revision`.
    pub fn rotate_app_key_to_previous(
        &self,
        install_id: &str,
        new_revision: u64,
        new_key: &str,
    ) -> Result<(), SecretStoreError> {
        if !crate::app_key::validate_app_key(new_key) {
            return Err(SecretStoreError::InvalidPayload);
        }
        self.store
            .rotate_current_to_previous(install_id, new_revision, new_key.as_bytes())
    }

    pub fn create_app_key(
        &self,
        install_id: &str,
        revision: u64,
        key: &str,
    ) -> Result<(), SecretStoreError> {
        if !crate::app_key::validate_app_key(key) {
            return Err(SecretStoreError::InvalidPayload);
        }
        self.store
            .create(SecretKind::AppKey, install_id, revision, key.as_bytes())
    }

    pub fn replace_app_key(
        &self,
        install_id: &str,
        revision: u64,
        key: &str,
    ) -> Result<(), SecretStoreError> {
        if !crate::app_key::validate_app_key(key) {
            return Err(SecretStoreError::InvalidPayload);
        }
        self.store
            .replace(SecretKind::AppKey, install_id, revision, key.as_bytes())
    }

    pub fn create_previous_app_key(
        &self,
        install_id: &str,
        revision: u64,
        key: &str,
    ) -> Result<(), SecretStoreError> {
        if !crate::app_key::validate_app_key(key) {
            return Err(SecretStoreError::InvalidPayload);
        }
        self.store.create(
            SecretKind::PreviousAppKey,
            install_id,
            revision,
            key.as_bytes(),
        )
    }

    fn load_validated(
        &self,
        kind: SecretKind,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        match self.load_string(kind, install_id)? {
            None => Ok(None),
            Some(value) if crate::app_key::validate_app_key(&value) => Ok(Some(value)),
            Some(_) => Err(SecretStoreError::InvalidPayload),
        }
    }

    /// Explicitly protects a supplied Worker token. The caller owns generation
    /// and authorization; this method only stores.
    pub fn put_worker_token(
        &self,
        install_id: &str,
        revision: u64,
        token: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.replace(
            SecretKind::WorkerToken,
            install_id,
            revision,
            token.as_bytes(),
        )
    }

    /// Explicitly protects a supplied Worker token into a new file.
    pub fn create_worker_token(
        &self,
        install_id: &str,
        revision: u64,
        token: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::WorkerToken,
            install_id,
            revision,
            token.as_bytes(),
        )
    }

    /// Explicitly protects a supplied Worker HMAC secret into a new file.
    pub fn create_worker_hmac_secret(
        &self,
        install_id: &str,
        revision: u64,
        secret: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::WorkerHmacSecret,
            install_id,
            revision,
            secret.as_bytes(),
        )
    }

    /// Explicitly protects a supplied MariaDB probe password into a new file.
    pub fn create_db_probe_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.create(
            SecretKind::DbProbe,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    /// Explicitly protects a supplied MariaDB probe password.
    pub fn put_db_probe_password(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        self.store.replace(
            SecretKind::DbProbe,
            install_id,
            revision,
            password.as_bytes(),
        )
    }

    fn load_string(
        &self,
        kind: SecretKind,
        install_id: &str,
    ) -> Result<Option<String>, SecretStoreError> {
        match self.store.read(kind, install_id)? {
            None => Ok(None),
            Some(secret) => {
                let text = std::str::from_utf8(secret.as_bytes())
                    .map_err(|_| SecretStoreError::InvalidPayload)?;
                Ok(Some(text.to_string()))
            }
        }
    }
}
