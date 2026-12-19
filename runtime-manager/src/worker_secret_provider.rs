//! Protected Worker token provider backed by the DPAPI secret store.
//!
//! This provider only reads a previously provisioned token. It does not
//! generate, log, or expose secrets and never falls back to a default value.

use std::path::PathBuf;
use std::sync::Arc;

use crate::provisioning;
use crate::runtime_secrets::RuntimeSecrets;
use crate::worker_probe::SecretProvider;

/// Safe, non-secret status of a protected Worker token record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerTokenStatus {
    /// Record exists, decrypts for this user, and has canonical format.
    Valid,
    /// No protected record is present.
    Missing,
    /// Record is present but corrupt, malformed, unsupported, or undecryptable.
    Invalid,
}

/// Reads the protected `worker_token` record for one install.
pub struct ProtectedWorkerSecrets {
    secrets: Arc<RuntimeSecrets>,
    install_id: String,
}

impl ProtectedWorkerSecrets {
    pub fn new(secrets: Arc<RuntimeSecrets>, install_id: String) -> Self {
        Self {
            secrets,
            install_id,
        }
    }

    /// Convenience for tests using an isolated secrets directory.
    pub fn with_dir(dir: PathBuf, install_id: String) -> Self {
        Self::new(Arc::new(RuntimeSecrets::with_dir(dir)), install_id)
    }
}

impl std::fmt::Debug for ProtectedWorkerSecrets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProtectedWorkerSecrets")
            .field("install_id", &"<redacted>")
            .finish()
    }
}

impl SecretProvider for ProtectedWorkerSecrets {
    /// Returns the stored token, or `None` for missing/corrupt/mismatched data.
    /// The probe remains responsible for rejecting empty values.
    fn worker_token(&self) -> Option<String> {
        match self.secrets.load_worker_token(&self.install_id) {
            Ok(Some(token)) if !token.is_empty() => Some(token),
            _ => None,
        }
    }
}

impl ProtectedWorkerSecrets {
    /// Validates the protected record internally and returns only a safe status.
    /// The plaintext token is never returned, logged or serialized.
    pub fn worker_token_status(&self) -> WorkerTokenStatus {
        match self.secrets.load_worker_token(&self.install_id) {
            Ok(Some(token)) if !token.is_empty() && provisioning::valid_token_format(&token) => {
                WorkerTokenStatus::Valid
            }
            Ok(Some(_)) => WorkerTokenStatus::Invalid,
            Ok(None) => WorkerTokenStatus::Missing,
            Err(_) => WorkerTokenStatus::Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const INSTALL: &str = "0123456789abcdef";
    const TOKEN: &str = "synthetic-protected-worker-token";

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "applymate-worker-secret-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_secret_fails_closed() {
        let provider = ProtectedWorkerSecrets::with_dir(temp_dir(), INSTALL.to_string());
        assert!(provider.worker_token().is_none());
    }

    #[test]
    fn stored_token_is_returned() {
        let dir = temp_dir();
        let secrets = RuntimeSecrets::with_dir(dir.clone());
        secrets
            .create_worker_token(INSTALL, 1, TOKEN)
            .expect("create");
        let provider = ProtectedWorkerSecrets::with_dir(dir, INSTALL.to_string());
        assert_eq!(provider.worker_token().as_deref(), Some(TOKEN));
    }

    #[test]
    fn wrong_install_id_fails_closed() {
        let dir = temp_dir();
        let secrets = RuntimeSecrets::with_dir(dir.clone());
        secrets
            .create_worker_token(INSTALL, 1, TOKEN)
            .expect("create");
        let provider = ProtectedWorkerSecrets::with_dir(dir, "ffffffffffffffff".to_string());
        assert!(provider.worker_token().is_none());
    }

    #[test]
    fn debug_output_never_reveals_token() {
        let dir = temp_dir();
        let secrets = RuntimeSecrets::with_dir(dir.clone());
        secrets
            .create_worker_token(INSTALL, 1, TOKEN)
            .expect("create");
        let provider = ProtectedWorkerSecrets::with_dir(dir, INSTALL.to_string());
        assert!(!format!("{:?}", provider).contains(TOKEN));
    }
}
