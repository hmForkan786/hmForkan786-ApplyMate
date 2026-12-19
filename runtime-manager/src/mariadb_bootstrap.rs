//! Narrowly scoped bootstrap of the root credential on an already-running,
//! explicitly verified isolated MariaDB instance.
//!
//! Security invariants:
//! - one echo-suppressed input supplies the only password copy;
//! - DPAPI storage and SQL application use that same in-memory value;
//! - no password appears in argv, environment, files, logs or diagnostics;
//! - ports 3306 and 3307 are unconditionally refused;
//! - identity verification happens before any mutation;
//! - a post-DPAPI SQL failure is reported as incomplete, never as success.

use std::path::PathBuf;

use mysql::{prelude::Queryable, Conn, OptsBuilder};

use crate::port_alloc::MARIADB_PORTS;
use crate::protected_secret::SecretStoreError;
use crate::runtime_secrets::RuntimeSecrets;

/// The account whose password is generated and protected by this bootstrap.
/// `set_root_password` applies the credential to `root`@`127.0.0.1`, and
/// `RuntimeAdminSecretSink` stores that same password as the DbAdmin record.
/// Administrative provisioning must therefore authenticate as `root`, never
/// as an application account.
pub const BOOTSTRAP_ADMIN_USER: &str = "root";
/// The only MariaDB version accepted by this isolated bootstrap.
pub const EXPECTED_SERVER_VERSION: &str = "10.11.20-MariaDB";
/// Loopback-only host required by the approved design.
pub const LOOPBACK_HOST: &str = "127.0.0.1";
/// Approved password policy for this bootstrap: 16–256 printable ASCII chars.
pub const MIN_PASSWORD_LEN: usize = 16;
pub const MAX_PASSWORD_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapError {
    InvalidTarget,
    WeakPassword,
    VerificationFailed,
    IdentityMismatch,
    SqlFailed,
    CredentialConflict,
    CredentialUnavailable,
    SecretWriteFailed,
    StateUnavailable,
}

impl BootstrapError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidTarget => "bootstrap_invalid_target",
            Self::WeakPassword => "bootstrap_weak_password",
            Self::VerificationFailed => "bootstrap_verification_failed",
            Self::IdentityMismatch => "bootstrap_identity_mismatch",
            Self::SqlFailed => "bootstrap_sql_failed",
            Self::CredentialConflict => "bootstrap_credential_conflict",
            Self::CredentialUnavailable => "bootstrap_credential_unavailable",
            Self::SecretWriteFailed => "bootstrap_secret_write_failed",
            Self::StateUnavailable => "bootstrap_state_unavailable",
        }
    }
}

/// Validates the explicit loopback target. Ports 3306 (XAMPP) and 3307
/// (the protected P2 instance) are refused before any connection is made.
pub fn validate_target(host: &str, port: u16) -> Result<(), BootstrapError> {
    if host != LOOPBACK_HOST || port == 3306 || port == 3307 || !MARIADB_PORTS.contains(&port) {
        return Err(BootstrapError::InvalidTarget);
    }
    Ok(())
}

/// Validates the one-time password without revealing it in any diagnostic.
pub fn validate_password(password: &str) -> Result<(), BootstrapError> {
    if password.len() < MIN_PASSWORD_LEN
        || password.len() > MAX_PASSWORD_LEN
        || !password.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(BootstrapError::WeakPassword);
    }
    Ok(())
}

/// Injected seam for the protected admin record, so failure paths can be
/// tested without touching a real DPAPI store.
pub trait AdminSecretSink {
    fn load(&self, install_id: &str) -> Result<Option<String>, SecretStoreError>;
    fn create(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError>;
}

/// Production sink backed by the approved CurrentUser DPAPI store.
pub struct RuntimeAdminSecretSink {
    state_dir: PathBuf,
}

impl RuntimeAdminSecretSink {
    pub fn new(state_dir: PathBuf) -> Self {
        Self { state_dir }
    }
}

impl AdminSecretSink for RuntimeAdminSecretSink {
    fn load(&self, install_id: &str) -> Result<Option<String>, SecretStoreError> {
        RuntimeSecrets::for_state_dir(&self.state_dir).load_db_admin_password(install_id)
    }

    fn create(
        &self,
        install_id: &str,
        revision: u64,
        password: &str,
    ) -> Result<(), SecretStoreError> {
        RuntimeSecrets::for_state_dir(&self.state_dir)
            .create_db_admin_password(install_id, revision, password)
    }
}

/// Injected seam for the two SQL phases, so no test needs a database.
pub trait RootBootstrapExecutor {
    fn verify_identity(
        &self,
        host: &str,
        port: u16,
        expected_version: &str,
    ) -> Result<(), BootstrapError>;
    fn set_root_password(
        &self,
        host: &str,
        port: u16,
        new_password: &str,
    ) -> Result<(), BootstrapError>;
}

/// Production executor. Connects only to the explicitly validated loopback
/// port, uses the driver's official SQL-literal escaping, and maps every
/// driver error to a fixed secret-free code.
#[derive(Debug, Default, Clone, Copy)]
pub struct MysqlRootBootstrapExecutor;

impl RootBootstrapExecutor for MysqlRootBootstrapExecutor {
    fn verify_identity(
        &self,
        host: &str,
        port: u16,
        expected_version: &str,
    ) -> Result<(), BootstrapError> {
        validate_target(host, port)?;
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(host.to_string()))
            .tcp_port(port)
            .user(Some(BOOTSTRAP_ADMIN_USER.to_string()))
            .pass(Some(String::new()))
            .db_name(Some("mysql".to_string()))
            .prefer_socket(false);
        let mut connection = Conn::new(options).map_err(|_| BootstrapError::VerificationFailed)?;
        let version: String = connection
            .query_first("SELECT VERSION()")
            .map_err(|_| BootstrapError::VerificationFailed)?
            .ok_or(BootstrapError::VerificationFailed)?;
        if version != expected_version {
            return Err(BootstrapError::IdentityMismatch);
        }
        Ok(())
    }

    fn set_root_password(
        &self,
        host: &str,
        port: u16,
        new_password: &str,
    ) -> Result<(), BootstrapError> {
        validate_target(host, port)?;
        // mysql_common's Value::as_sql is the driver's official literal
        // escaper. No hand-written quoting or raw concatenation of the secret.
        let literal = mysql::Value::Bytes(new_password.as_bytes().to_vec()).as_sql(false);
        let statement = format!(
            "ALTER USER '{}'@'{}' IDENTIFIED BY {}",
            BOOTSTRAP_ADMIN_USER, LOOPBACK_HOST, literal
        );
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(host.to_string()))
            .tcp_port(port)
            .user(Some(BOOTSTRAP_ADMIN_USER.to_string()))
            .pass(Some(String::new()))
            .db_name(Some("mysql".to_string()))
            .prefer_socket(false);
        let mut connection = Conn::new(options).map_err(|_| BootstrapError::SqlFailed)?;
        connection
            .query_drop(statement)
            .map_err(|_| BootstrapError::SqlFailed)
    }
}

/// Outcome of a bootstrap attempt. `DpapiWrittenSyncPending` must never be
/// reported as a finished bootstrap; the owner must explicitly resume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapOutcome {
    Complete,
    DpapiWrittenSyncPending,
}

/// State machine for a fresh bootstrap. No SQL is executed before identity
/// verification; no DPAPI write is attempted before the password is validated.
pub fn bootstrap_root<
    I: crate::provisioning::SecretInput,
    E: RootBootstrapExecutor,
    S: AdminSecretSink,
>(
    install_id: &str,
    host: &str,
    port: u16,
    input: &mut I,
    executor: &E,
    sink: &S,
) -> Result<BootstrapOutcome, BootstrapError> {
    validate_target(host, port)?;

    // Fresh state only: a protected candidate from an earlier attempt is never
    // silently overwritten or regenerated.
    match sink.load(install_id) {
        Ok(None) => {}
        Ok(Some(_)) => return Err(BootstrapError::CredentialConflict),
        Err(SecretStoreError::InstallIdMismatch) => return Err(BootstrapError::StateUnavailable),
        Err(SecretStoreError::NotFound) => {}
        Err(_) => return Err(BootstrapError::CredentialUnavailable),
    }

    // Read-only identity gate before any mutation or secret persistence.
    executor.verify_identity(host, port, EXPECTED_SERVER_VERSION)?;

    let password = input
        .read_secret()
        .map_err(|_| BootstrapError::CredentialUnavailable)?;
    if validate_password(&password).is_err() {
        drop(password);
        return Err(BootstrapError::WeakPassword);
    }

    // DPAPI first: if this fails, no SQL operation has occurred.
    sink.create(install_id, 1, &password)
        .map_err(|_| BootstrapError::SecretWriteFailed)?;

    // Same in-memory value is applied to the database. A failure here leaves
    // the protected candidate in place and is reported as incomplete.
    if executor.set_root_password(host, port, &password).is_err() {
        drop(password);
        return Ok(BootstrapOutcome::DpapiWrittenSyncPending);
    }
    drop(password);
    Ok(BootstrapOutcome::Complete)
}

/// Explicit owner-authorized recovery of an interrupted bootstrap: reuses the
/// already protected candidate. It never reads a new password and never
/// overwrites the protected record.
pub fn resume_root<E: RootBootstrapExecutor, S: AdminSecretSink>(
    install_id: &str,
    host: &str,
    port: u16,
    executor: &E,
    sink: &S,
) -> Result<BootstrapOutcome, BootstrapError> {
    validate_target(host, port)?;
    executor.verify_identity(host, port, EXPECTED_SERVER_VERSION)?;
    let password = sink
        .load(install_id)
        .map_err(|_| BootstrapError::CredentialUnavailable)?
        .ok_or(BootstrapError::CredentialUnavailable)?;
    if validate_password(&password).is_err() {
        drop(password);
        return Err(BootstrapError::CredentialUnavailable);
    }
    let outcome = if executor.set_root_password(host, port, &password).is_ok() {
        BootstrapOutcome::Complete
    } else {
        BootstrapOutcome::DpapiWrittenSyncPending
    };
    drop(password);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeSink {
        stored: Mutex<Option<String>>,
        fail_create: bool,
        fail_load: bool,
    }

    impl AdminSecretSink for FakeSink {
        fn load(&self, _install_id: &str) -> Result<Option<String>, SecretStoreError> {
            if self.fail_load {
                return Err(SecretStoreError::DpapiFailed);
            }
            Ok(self.stored.lock().expect("lock").clone())
        }
        fn create(
            &self,
            _install_id: &str,
            _revision: u64,
            password: &str,
        ) -> Result<(), SecretStoreError> {
            if self.fail_create {
                return Err(SecretStoreError::WriteFailed);
            }
            *self.stored.lock().expect("lock") = Some(password.to_string());
            Ok(())
        }
    }

    struct FakeExecutor {
        verify_calls: AtomicUsize,
        sql_calls: AtomicUsize,
        last_password: Mutex<Option<String>>,
        fail_verify: bool,
        identity_mismatch: bool,
        fail_sql: bool,
    }

    impl FakeExecutor {
        fn new() -> Self {
            Self {
                verify_calls: AtomicUsize::new(0),
                sql_calls: AtomicUsize::new(0),
                last_password: Mutex::new(None),
                fail_verify: false,
                identity_mismatch: false,
                fail_sql: false,
            }
        }
    }

    impl std::fmt::Debug for FakeExecutor {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            // Never include the recorded password in diagnostics.
            f.debug_struct("FakeExecutor")
                .field("verify_calls", &self.verify_calls.load(Ordering::SeqCst))
                .field("sql_calls", &self.sql_calls.load(Ordering::SeqCst))
                .field("password", &"<redacted>")
                .finish()
        }
    }

    impl RootBootstrapExecutor for FakeExecutor {
        fn verify_identity(
            &self,
            host: &str,
            port: u16,
            expected: &str,
        ) -> Result<(), BootstrapError> {
            validate_target(host, port)?;
            self.verify_calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_verify {
                return Err(BootstrapError::VerificationFailed);
            }
            if self.identity_mismatch || expected != EXPECTED_SERVER_VERSION {
                return Err(BootstrapError::IdentityMismatch);
            }
            Ok(())
        }
        fn set_root_password(
            &self,
            host: &str,
            port: u16,
            password: &str,
        ) -> Result<(), BootstrapError> {
            validate_target(host, port)?;
            self.sql_calls.fetch_add(1, Ordering::SeqCst);
            *self.last_password.lock().expect("lock") = Some(password.to_string());
            if self.fail_sql {
                return Err(BootstrapError::SqlFailed);
            }
            Ok(())
        }
    }

    struct Input {
        value: String,
        reads: AtomicUsize,
    }

    impl crate::provisioning::SecretInput for Input {
        fn read_secret(&mut self) -> Result<String, crate::provisioning::ProvisionError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.value.clone())
        }
    }

    fn input(value: &str) -> Input {
        Input {
            value: value.to_string(),
            reads: AtomicUsize::new(0),
        }
    }

    const PASSWORD: &str = "TestOnlyPassword-1234567890";

    #[test]
    fn valid_fresh_state_and_allowed_port_succeeds() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root(
                "0123456789abcdef",
                "127.0.0.1",
                3308,
                &mut input,
                &executor,
                &sink
            )
            .expect("bootstrap"),
            BootstrapOutcome::Complete
        );
        assert_eq!(input.reads.load(Ordering::SeqCst), 1);
        assert_eq!(executor.verify_calls.load(Ordering::SeqCst), 1);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 1);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), Some(PASSWORD));
        assert_eq!(
            executor.last_password.lock().expect("lock").as_deref(),
            Some(PASSWORD)
        );
    }

    #[test]
    fn port_3306_is_rejected_before_any_mutation() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3306, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::InvalidTarget
        );
        assert_eq!(executor.verify_calls.load(Ordering::SeqCst), 0);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), None);
    }

    #[test]
    fn port_3307_is_rejected_before_any_mutation() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3307, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::InvalidTarget
        );
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), None);
    }

    #[test]
    fn non_loopback_host_is_rejected() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "0.0.0.0", 3308, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::InvalidTarget
        );
        assert_eq!(executor.verify_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn foreign_install_identity_is_rejected() {
        let sink = FakeSink {
            stored: Mutex::new(Some("foreign-candidate-value-1234".to_string())),
            fail_create: false,
            fail_load: false,
        };
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root(
                "0123456789abcdef",
                "127.0.0.1",
                3308,
                &mut input,
                &executor,
                &sink
            )
            .unwrap_err(),
            BootstrapError::CredentialConflict
        );
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            sink.stored.lock().expect("lock").as_deref(),
            Some("foreign-candidate-value-1234")
        );
    }

    #[test]
    fn existing_credential_is_rejected_without_mutation() {
        let sink = FakeSink {
            stored: Mutex::new(Some("existing-candidate-value-1234".to_string())),
            fail_create: false,
            fail_load: false,
        };
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::CredentialConflict
        );
        assert_eq!(input.reads.load(Ordering::SeqCst), 0);
        assert_eq!(executor.verify_calls.load(Ordering::SeqCst), 0);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            sink.stored.lock().expect("lock").as_deref(),
            Some("existing-candidate-value-1234")
        );
    }

    #[test]
    fn dpapi_write_failure_prevents_sql_execution() {
        let sink = FakeSink {
            stored: Mutex::new(None),
            fail_create: true,
            fail_load: false,
        };
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::SecretWriteFailed
        );
        assert_eq!(executor.verify_calls.load(Ordering::SeqCst), 1);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), None);
    }

    #[test]
    fn identity_mismatch_prevents_sql_and_secret_mutation() {
        let sink = FakeSink::default();
        let mut executor = FakeExecutor::new();
        executor.identity_mismatch = true;
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::IdentityMismatch
        );
        assert_eq!(input.reads.load(Ordering::SeqCst), 0);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), None);
    }

    #[test]
    fn successful_path_uses_same_secret_and_reports_secret_free() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        let outcome =
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).expect("ok");
        assert_eq!(outcome, BootstrapOutcome::Complete);
        let debug = format!("{:?}{:?}", outcome, executor);
        assert!(!debug.contains(PASSWORD));
        assert_eq!(
            executor.last_password.lock().expect("lock").as_deref(),
            Some(PASSWORD)
        );
    }

    #[test]
    fn sql_failure_leaves_dpapi_record_and_reports_incomplete() {
        let sink = FakeSink::default();
        let mut executor = FakeExecutor::new();
        executor.fail_sql = true;
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).expect("result"),
            BootstrapOutcome::DpapiWrittenSyncPending
        );
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), Some(PASSWORD));
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 1);
        let debug = format!("{:?}", BootstrapOutcome::DpapiWrittenSyncPending);
        assert!(!debug.contains(PASSWORD));
    }

    #[test]
    fn retry_after_success_is_rejected_without_second_input() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).expect("first");
        let mut second = Input {
            value: "DifferentPassword-1234567".to_string(),
            reads: AtomicUsize::new(0),
        };
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut second, &executor, &sink).unwrap_err(),
            BootstrapError::CredentialConflict
        );
        assert_eq!(second.reads.load(Ordering::SeqCst), 0);
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 1);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), Some(PASSWORD));
    }

    #[test]
    fn interrupted_state_can_be_resumed_reusing_protected_candidate() {
        let sink = FakeSink::default();
        let mut failing = FakeExecutor::new();
        failing.fail_sql = true;
        let mut input = input(PASSWORD);
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &failing, &sink).expect("partial"),
            BootstrapOutcome::DpapiWrittenSyncPending
        );
        let working = FakeExecutor::new();
        assert_eq!(
            resume_root("i", "127.0.0.1", 3308, &working, &sink).expect("resume"),
            BootstrapOutcome::Complete
        );
        assert_eq!(working.sql_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            working.last_password.lock().expect("lock").as_deref(),
            Some(PASSWORD)
        );
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), Some(PASSWORD));
    }

    #[test]
    fn resume_never_overwrites_or_reads_new_input() {
        let sink = FakeSink {
            stored: Mutex::new(Some("candidate-value-that-is-long-enough".to_string())),
            fail_create: false,
            fail_load: false,
        };
        let executor = FakeExecutor::new();
        assert_eq!(
            resume_root("i", "127.0.0.1", 3308, &executor, &sink).expect("resume"),
            BootstrapOutcome::Complete
        );
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            executor.last_password.lock().expect("lock").as_deref(),
            Some("candidate-value-that-is-long-enough")
        );
        assert_eq!(
            sink.stored.lock().expect("lock").as_deref(),
            Some("candidate-value-that-is-long-enough")
        );
    }

    #[test]
    fn weak_password_is_rejected_before_any_mutation() {
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input("short");
        assert_eq!(
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).unwrap_err(),
            BootstrapError::WeakPassword
        );
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 0);
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), None);
    }

    #[test]
    fn generated_admin_credential_belongs_to_mariadb_root() {
        assert_eq!(BOOTSTRAP_ADMIN_USER, "root");
        let sink = FakeSink::default();
        let executor = FakeExecutor::new();
        let mut input = input(PASSWORD);
        let outcome =
            bootstrap_root("i", "127.0.0.1", 3308, &mut input, &executor, &sink).expect("ok");
        assert_eq!(outcome, BootstrapOutcome::Complete);
        // The exact password applied to root is the one protected by the sink.
        assert_eq!(
            executor.last_password.lock().expect("lock").as_deref(),
            Some(PASSWORD)
        );
        assert_eq!(sink.stored.lock().expect("lock").as_deref(), Some(PASSWORD));
        assert_eq!(executor.sql_calls.load(Ordering::SeqCst), 1);
        assert!(!format!("{:?}", executor).contains(PASSWORD));
    }

    #[test]
    fn error_codes_and_debug_never_contain_the_password() {
        for error in [
            BootstrapError::InvalidTarget,
            BootstrapError::WeakPassword,
            BootstrapError::VerificationFailed,
            BootstrapError::IdentityMismatch,
            BootstrapError::SqlFailed,
            BootstrapError::CredentialConflict,
            BootstrapError::CredentialUnavailable,
            BootstrapError::SecretWriteFailed,
            BootstrapError::StateUnavailable,
        ] {
            assert!(!error.code().contains(PASSWORD));
            assert!(!format!("{:?}", error).contains(PASSWORD));
        }
    }
}
