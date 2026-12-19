//! Typed, fail-closed database secret boundary for the MariaDB readiness probe.
//!
//! No DPAPI, Credential Manager, generation or provisioning is implemented here.
//! The production provider has no secret, so the probe fails closed until a
//! separately approved provisioning stage supplies one. Credential values are
//! never formatted for logs, errors, IPC or status snapshots.

/// Why a database secret was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbSecretError {
    EmptyUsername,
    ForbiddenUsername,
    EmptyPassword,
    EmptyDatabase,
    EmptyServerIdentity,
}

/// Account names that must never be used for the probe. These include the
/// database superuser and common application/service accounts; the probe
/// requires a dedicated least-privilege account.
const FORBIDDEN_USERNAMES: [&str; 6] = [
    "root",
    "laravel",
    "applymate",
    "app",
    "application",
    "admin",
];

/// Dedicated probe credentials and expected non-secret identity policy.
#[derive(Clone, PartialEq, Eq)]
pub struct DbProbeSecret {
    username: String,
    password: String,
    database: String,
    expected_server_identity: String,
}

impl std::fmt::Debug for DbProbeSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DbProbeSecret")
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("database", &"<redacted>")
            .field("expected_server_identity", &"<redacted>")
            .finish()
    }
}

impl DbProbeSecret {
    /// Constructs a validated probe secret. Missing values, root and common
    /// application accounts are rejected before any connection is attempted.
    pub fn new(
        username: impl Into<String>,
        password: impl Into<String>,
        database: impl Into<String>,
        expected_server_identity: impl Into<String>,
    ) -> Result<Self, DbSecretError> {
        let username = username.into();
        let password = password.into();
        let database = database.into();
        let expected_server_identity = expected_server_identity.into();

        if username.trim().is_empty() {
            return Err(DbSecretError::EmptyUsername);
        }
        let normalized = username.trim().to_ascii_lowercase();
        if FORBIDDEN_USERNAMES
            .iter()
            .any(|forbidden| normalized == *forbidden)
        {
            return Err(DbSecretError::ForbiddenUsername);
        }
        if password.is_empty() {
            return Err(DbSecretError::EmptyPassword);
        }
        if database.trim().is_empty() {
            return Err(DbSecretError::EmptyDatabase);
        }
        if expected_server_identity.trim().is_empty() {
            return Err(DbSecretError::EmptyServerIdentity);
        }
        Ok(Self {
            username,
            password,
            database,
            expected_server_identity,
        })
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn database(&self) -> &str {
        &self.database
    }

    pub fn expected_server_identity(&self) -> &str {
        &self.expected_server_identity
    }

    /// Crate-private password access; never exposed through public APIs.
    pub(crate) fn password(&self) -> &str {
        &self.password
    }
}

/// Typed secret source. Implementations are intentionally read-only.
pub trait DbSecretProvider {
    fn db_probe_secret(&self) -> Option<DbProbeSecret>;
}

/// Non-secret probe account policy. Password is never part of this struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedDbPolicy {
    pub username: String,
    pub database: String,
    pub expected_server_identity: String,
}

impl Default for ProtectedDbPolicy {
    /// Placeholder policy: no real secret is provisioned in this stage, and
    /// the identity value intentionally fails real verification until a later
    /// provisioning stage supplies approved values.
    fn default() -> Self {
        Self {
            username: "applymate_probe".to_string(),
            database: "applymate".to_string(),
            expected_server_identity: "unconfigured".to_string(),
        }
    }
}

/// Reads the protected MariaDB probe password from the DPAPI secret store.
pub struct ProtectedDbSecrets {
    secrets: std::sync::Arc<crate::runtime_secrets::RuntimeSecrets>,
    install_id: String,
    policy: ProtectedDbPolicy,
}

impl ProtectedDbSecrets {
    pub fn new(
        secrets: std::sync::Arc<crate::runtime_secrets::RuntimeSecrets>,
        install_id: String,
        policy: ProtectedDbPolicy,
    ) -> Self {
        Self {
            secrets,
            install_id,
            policy,
        }
    }
}

impl std::fmt::Debug for ProtectedDbSecrets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProtectedDbSecrets")
            .field("install_id", &"<redacted>")
            .field("policy", &"<redacted>")
            .finish()
    }
}

impl DbSecretProvider for ProtectedDbSecrets {
    fn db_probe_secret(&self) -> Option<DbProbeSecret> {
        let password = match self.secrets.load_db_probe_password(&self.install_id) {
            Ok(Some(password)) if !password.is_empty() => password,
            _ => return None,
        };
        DbProbeSecret::new(
            self.policy.username.clone(),
            password,
            self.policy.database.clone(),
            self.policy.expected_server_identity.clone(),
        )
        .ok()
    }
}

/// Production provider with no credentials. Fails closed.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoDbSecrets;

impl DbSecretProvider for NoDbSecrets {
    fn db_probe_secret(&self) -> Option<DbProbeSecret> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_secrets::RuntimeSecrets;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const INSTALL: &str = "0123456789abcdef";
    const PASSWORD: &str = "synthetic-protected-db-password";

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "applymate-db-secret-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn policy() -> ProtectedDbPolicy {
        ProtectedDbPolicy {
            username: "applymate_probe".to_string(),
            database: "applymate".to_string(),
            expected_server_identity: "10.11".to_string(),
        }
    }

    #[test]
    fn protected_provider_reads_valid_record() {
        let dir = temp_dir();
        RuntimeSecrets::with_dir(dir.clone())
            .create_db_probe_password(INSTALL, 1, PASSWORD)
            .expect("create");
        let provider = ProtectedDbSecrets::new(
            Arc::new(RuntimeSecrets::with_dir(dir)),
            INSTALL.to_string(),
            policy(),
        );
        let secret = provider.db_probe_secret().expect("secret");
        assert_eq!(secret.username(), "applymate_probe");
        assert_eq!(secret.database(), "applymate");
        assert_eq!(secret.expected_server_identity(), "10.11");
    }

    #[test]
    fn protected_provider_fails_closed_without_record() {
        let provider = ProtectedDbSecrets::new(
            Arc::new(RuntimeSecrets::with_dir(temp_dir())),
            INSTALL.to_string(),
            policy(),
        );
        assert!(provider.db_probe_secret().is_none());
    }

    #[test]
    fn protected_provider_rejects_forbidden_policy_username() {
        let dir = temp_dir();
        RuntimeSecrets::with_dir(dir.clone())
            .create_db_probe_password(INSTALL, 1, PASSWORD)
            .expect("create");
        let mut bad_policy = policy();
        bad_policy.username = "root".to_string();
        let provider = ProtectedDbSecrets::new(
            Arc::new(RuntimeSecrets::with_dir(dir)),
            INSTALL.to_string(),
            bad_policy,
        );
        assert!(provider.db_probe_secret().is_none());
    }

    #[test]
    fn protected_provider_debug_never_reveals_password() {
        let dir = temp_dir();
        RuntimeSecrets::with_dir(dir.clone())
            .create_db_probe_password(INSTALL, 1, PASSWORD)
            .expect("create");
        let provider = ProtectedDbSecrets::new(
            Arc::new(RuntimeSecrets::with_dir(dir)),
            INSTALL.to_string(),
            policy(),
        );
        assert!(!format!("{:?}", provider).contains(PASSWORD));
    }

    #[test]
    fn valid_probe_secret_is_accepted() {
        let secret = DbProbeSecret::new("applymate_probe", "secret-value", "applymate", "10.11")
            .expect("valid secret");
        assert_eq!(secret.username(), "applymate_probe");
        assert_eq!(secret.database(), "applymate");
        assert_eq!(secret.expected_server_identity(), "10.11");
    }

    #[test]
    fn empty_and_forbidden_values_are_rejected() {
        assert_eq!(
            DbProbeSecret::new("", "x", "db", "id").unwrap_err(),
            DbSecretError::EmptyUsername
        );
        assert_eq!(
            DbProbeSecret::new("u", "", "db", "id").unwrap_err(),
            DbSecretError::EmptyPassword
        );
        assert_eq!(
            DbProbeSecret::new("u", "x", "", "id").unwrap_err(),
            DbSecretError::EmptyDatabase
        );
        assert_eq!(
            DbProbeSecret::new("u", "x", "db", "").unwrap_err(),
            DbSecretError::EmptyServerIdentity
        );
        for forbidden in FORBIDDEN_USERNAMES {
            assert_eq!(
                DbProbeSecret::new(forbidden, "x", "db", "id").unwrap_err(),
                DbSecretError::ForbiddenUsername
            );
        }
    }

    #[test]
    fn secret_is_redacted_in_debug_and_no_provider_fails_closed() {
        let secret = DbProbeSecret::new("applymate_probe", "top-secret", "db", "id").unwrap();
        let debug = format!("{:?}", secret);
        assert!(!debug.contains("top-secret"));
        assert!(!debug.contains("applymate_probe"));
        assert!(NoDbSecrets.db_probe_secret().is_none());
    }
}
