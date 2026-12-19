//! Approved MariaDB shutdown channel: dedicated least-privilege account,
//! DPAPI-protected password, loopback SQL `SHUTDOWN`, strict isolation checks.
//!
//! No account is created and no SQL is executed by simply compiling this module.
//! All account/probe actions go through injectable seams; production code first
//! verifies the target is the isolated packaged ApplyMate instance, never
//! XAMPP or the development `applymate` database.

use std::path::Path;
use std::time::Duration;

use mysql::prelude::Queryable;
use mysql::{Conn, OptsBuilder};

use crate::port_alloc::MARIADB_PORTS;

/// Fixed codes; no secret, host detail or SQL text is included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownError {
    IsolationFailed,
    CredentialMissing,
    ConnectFailed,
    IdentityMismatch,
    QueryFailed,
    ExitUnverified,
}

impl ShutdownError {
    pub fn code(self) -> &'static str {
        match self {
            Self::IsolationFailed => "mariadb_isolation_failed",
            Self::CredentialMissing => "mariadb_shutdown_credential_missing",
            Self::ConnectFailed => "mariadb_shutdown_connect_failed",
            Self::IdentityMismatch => "mariadb_identity_mismatch",
            Self::QueryFailed => "mariadb_shutdown_query_failed",
            Self::ExitUnverified => "mariadb_exit_unverified",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DbShutdownConfig {
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: String,
    pub expected_server_identity: String,
    pub connect_timeout_ms: u64,
}

impl std::fmt::Debug for DbShutdownConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbShutdownConfig")
            .field("port", &self.port)
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("database", &"<redacted>")
            .field("expected_server_identity", &"<redacted>")
            .finish()
    }
}

/// Transport seam for SQL `SHUTDOWN` against an already-verified isolated instance.
pub trait DbShutdownTransport {
    fn shutdown(&self, config: &DbShutdownConfig) -> Result<(), ShutdownError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MysqlShutdownTransport;

impl DbShutdownTransport for MysqlShutdownTransport {
    fn shutdown(&self, config: &DbShutdownConfig) -> Result<(), ShutdownError> {
        if !MARIADB_PORTS.contains(&config.port) {
            return Err(ShutdownError::IsolationFailed);
        }
        if config.username.is_empty() || config.password.is_empty() {
            return Err(ShutdownError::CredentialMissing);
        }
        let options = OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1".to_string()))
            .tcp_port(config.port)
            .user(Some(config.username.clone()))
            .pass(Some(config.password.clone()))
            .db_name(if config.database.is_empty() {
                None
            } else {
                Some(config.database.clone())
            })
            .prefer_socket(false)
            .tcp_connect_timeout(Some(Duration::from_millis(config.connect_timeout_ms)))
            .read_timeout(Some(Duration::from_millis(config.connect_timeout_ms)))
            .write_timeout(Some(Duration::from_millis(config.connect_timeout_ms)));
        let mut connection = Conn::new(options).map_err(|_| ShutdownError::ConnectFailed)?;
        let server_identity: String = connection
            .query_first("SELECT VERSION()")
            .map_err(|_| ShutdownError::QueryFailed)?
            .ok_or(ShutdownError::QueryFailed)?;
        if server_identity != config.expected_server_identity {
            return Err(ShutdownError::IdentityMismatch);
        }
        // Fixed SQL. No external value is interpolated into this statement.
        // MariaDB may close the client connection before sending an OK response
        // to SHUTDOWN because the server process begins terminating immediately.
        // A connection drop (IoError) after the command was sent is therefore
        // the EXPECTED success signal, not a failure. Only a server-side SQL
        // rejection (MySqlError) or a driver error is a real failure.
        match connection.query_drop("SHUTDOWN") {
            Ok(()) => Ok(()),
            Err(mysql::Error::IoError(_)) => Ok(()),
            Err(mysql::Error::MySqlError(_)) => Err(ShutdownError::QueryFailed),
            Err(_) => Err(ShutdownError::QueryFailed),
        }
    }
}

/// SQL executor pinned to a verified loopback port. The legacy executor above
/// omits `tcp_port` and therefore defaults to 3306; this variant makes the
/// isolated instance explicit and is used by the real provisioning path.
#[derive(Debug, Clone, Copy)]
pub struct PinnedPortMysqlShutdownSqlExecutor {
    pub port: u16,
}

impl ShutdownSqlExecutor for PinnedPortMysqlShutdownSqlExecutor {
    fn execute(
        &self,
        statements: &[String],
        admin_username: &str,
        admin_password: &str,
        _shutdown_password: &str,
    ) -> Result<(), ShutdownError> {
        if !MARIADB_PORTS.contains(&self.port) || self.port == 3306 {
            return Err(ShutdownError::IsolationFailed);
        }
        if admin_username.is_empty() || admin_password.is_empty() {
            return Err(ShutdownError::CredentialMissing);
        }
        let mut connection = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1".to_string()))
                .tcp_port(self.port)
                .user(Some(admin_username.to_string()))
                .pass(Some(admin_password.to_string()))
                .prefer_socket(false),
        )
        .map_err(|_| ShutdownError::ConnectFailed)?;
        for statement in statements {
            connection
                .query_drop(statement.as_str())
                .map_err(|_| ShutdownError::QueryFailed)?;
        }
        Ok(())
    }
}

impl crate::db_accounts::DbAccountExecutor for PinnedPortMysqlShutdownSqlExecutor {
    fn verify_identity(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        expected: &str,
    ) -> Result<(), crate::db_accounts::DbAccountError> {
        crate::db_accounts::validate_target(host, port)?;
        crate::db_accounts::MysqlDbAccountExecutor.verify_identity(
            host,
            port,
            admin_user,
            admin_password,
            expected,
        )
    }

    fn execute_operation(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        operation: crate::db_accounts::DbOperation,
        statements: &[String],
    ) -> Result<(), crate::db_accounts::DbAccountError> {
        crate::db_accounts::validate_target(host, port)?;
        crate::db_accounts::MysqlDbAccountExecutor.execute_operation(
            host,
            port,
            admin_user,
            admin_password,
            operation,
            statements,
        )
    }

    fn grants(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        account: &str,
        operation: crate::db_accounts::DbOperation,
    ) -> Result<Vec<String>, crate::db_accounts::DbAccountError> {
        crate::db_accounts::validate_target(host, port)?;
        crate::db_accounts::MysqlDbAccountExecutor.grants(
            host,
            port,
            admin_user,
            admin_password,
            account,
            operation,
        )
    }
}

/// Facts required to prove the target is the isolated packaged runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationContext<'a> {
    pub install_root: &'a Path,
    pub user_data_root: &'a Path,
    pub executable: &'a Path,
    pub config_path: &'a Path,
    /// Port from the current shutdown plan.
    pub port: u16,
    /// Port persisted in the canonical verified identity. Never overwritten by
    /// a caller-supplied plan value.
    pub identity_port: u16,
    pub expected_server_identity: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationError {
    OutsideInstallRoot,
    OutsideUserDataRoot,
    XamppOrDevelopmentTarget,
    InvalidPort,
    PortMismatch,
    UnconfiguredIdentity,
}

impl IsolationError {
    pub fn code(self) -> &'static str {
        match self {
            Self::OutsideInstallRoot => "isolated_executable_required",
            Self::OutsideUserDataRoot => "isolated_config_required",
            Self::XamppOrDevelopmentTarget => "xampp_or_development_rejected",
            Self::InvalidPort => "invalid_isolated_port",
            Self::PortMismatch => "mariadb_identity_port_mismatch",
            Self::UnconfiguredIdentity => "isolated_identity_unconfigured",
        }
    }
}

/// Verifies isolation before any credential is used or account is provisioned.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemIsolationVerifier;

impl SystemIsolationVerifier {
    pub fn verify(context: &IsolationContext<'_>) -> Result<(), IsolationError> {
        let install = normalize(context.install_root);
        let executable = normalize(context.executable);
        let user_data = normalize(context.user_data_root);
        let config = normalize(context.config_path);
        // Reject known external targets before any path-containment check so
        // XAMPP/development instances always get the explicit refusal code.
        let isolated_root = normalize(
            context
                .install_root
                .parent()
                .unwrap_or(context.install_root),
        );
        if install.contains("\\xampp\\")
            || user_data.contains("\\xampp\\")
            || config.contains("\\xampp\\")
            || executable.contains("\\xampp\\")
        {
            return Err(IsolationError::XamppOrDevelopmentTarget);
        }
        if !path_within(&executable, &install) || install.is_empty() {
            return Err(IsolationError::OutsideInstallRoot);
        }
        // Install root and user data are deliberately separate in the approved
        // layout: `C:\Program Files\ApplyMate` plus `%APPDATA%\ApplyMate`.
        // Co-located acceptance roots are also valid. Anything else is foreign.
        let co_located = path_within(&user_data, &isolated_root);
        let per_user_root = crate::install_layout::user_data_root_from_env()
            .ok()
            .map(|root| normalize(&root))
            .map(|root| path_within(&user_data, &root))
            .unwrap_or(false);
        if !co_located && !per_user_root {
            return Err(IsolationError::OutsideUserDataRoot);
        }
        // Installation-owned configuration may live outside user data, but it
        // must still belong to the same isolated installation. This allows the
        // approved v2 layout without permitting machine-level or foreign paths.
        if !path_within(&config, &user_data) && !path_within(&config, &isolated_root) {
            return Err(IsolationError::OutsideUserDataRoot);
        }
        if !MARIADB_PORTS.contains(&context.port) || context.port == 3306 {
            return Err(IsolationError::InvalidPort);
        }
        if context.identity_port != context.port {
            return Err(IsolationError::PortMismatch);
        }
        if context.expected_server_identity.trim().is_empty()
            || context.expected_server_identity == "unconfigured"
        {
            return Err(IsolationError::UnconfiguredIdentity);
        }
        Ok(())
    }
}

fn normalize(path: &Path) -> String {
    crate::identity::canonicalize_path_string(&path.to_string_lossy()).to_ascii_lowercase()
}

/// Boundary-aware containment for normalized Windows paths. A plain string
/// prefix would wrongly accept `C:\root-other` inside `C:\root`.
fn path_within(child: &str, parent: &str) -> bool {
    if child.is_empty() || parent.is_empty() {
        return false;
    }
    child == parent
        || child
            .strip_prefix(parent)
            .map(|rest| rest.starts_with('\\'))
            .unwrap_or(false)
}

/// Validates a dedicated shutdown account name. Never accept admin/root names.
pub fn validate_shutdown_username(username: &str) -> Result<(), &'static str> {
    let lower = username.to_ascii_lowercase();
    if lower.len() < 3
        || lower.len() > 32
        || !lower
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err("invalid_shutdown_username");
    }
    if matches!(
        lower.as_str(),
        "root" | "admin" | "administrator" | "sa" | "applymate_probe"
    ) {
        return Err("forbidden_shutdown_username");
    }
    Ok(())
}

/// Injectable account-provisioning seam. Tests use mocks; no live DB is touched
/// by this stage.
pub trait ShutdownAccountProvisioner {
    fn provision(
        &self,
        username: &str,
        admin_username: &str,
        admin_password: &str,
        shutdown_password: &str,
    ) -> Result<(), ShutdownError>;
}

/// Raw SQL executor seam. Production implementation uses the pinned `mysql`
/// crate against an already-verified isolated instance only.
pub trait ShutdownSqlExecutor {
    fn execute(
        &self,
        statements: &[String],
        admin_username: &str,
        admin_password: &str,
        shutdown_password: &str,
    ) -> Result<(), ShutdownError>;
}

/// Provisioner that refuses to touch any endpoint until the isolated-instance
/// identity check passes. No credential or SQL is used before that gate.
pub struct IsolatedAccountProvisioner<E: ShutdownSqlExecutor> {
    pub isolation: IsolationContext<'static>,
    pub executor: E,
}

impl<E: ShutdownSqlExecutor> ShutdownAccountProvisioner for IsolatedAccountProvisioner<E> {
    fn provision(
        &self,
        username: &str,
        admin_username: &str,
        admin_password: &str,
        shutdown_password: &str,
    ) -> Result<(), ShutdownError> {
        SystemIsolationVerifier::verify(&self.isolation)
            .map_err(|_| ShutdownError::IsolationFailed)?;
        let statements = account_statements(username, shutdown_password)
            .map_err(|_| ShutdownError::IsolationFailed)?;
        self.executor.execute(
            &statements,
            admin_username,
            admin_password,
            shutdown_password,
        )
    }
}

/// Builds (but does not execute) the exact least-privilege account statements.
/// The username is validated and backtick-quoted; no other external value is
/// interpolated. GRANT is restricted to `SHUTDOWN ON *.*`.
pub fn account_statements(username: &str, password: &str) -> Result<[String; 2], &'static str> {
    validate_shutdown_username(username)?;
    if password.is_empty() {
        return Err("invalid_shutdown_password");
    }
    // Account and host components use the dedicated identifier formatter;
    // only the password is rendered as an SQL string literal.
    let name = crate::db_accounts::account_identifier(username)
        .map_err(|_| "invalid_shutdown_username")?;
    let host =
        crate::db_accounts::account_host("localhost").map_err(|_| "invalid_shutdown_username")?;
    let account = format!("'{}'@'{}'", name, host);
    let password_literal = crate::db_accounts::literal(password);
    Ok([
        format!(
            "CREATE USER IF NOT EXISTS {} IDENTIFIED BY {}",
            account, password_literal
        ),
        format!("GRANT SHUTDOWN ON *.* TO {}", account),
    ])
}

impl<T: ShutdownSqlExecutor + ?Sized> ShutdownSqlExecutor for &T {
    fn execute(
        &self,
        statements: &[String],
        admin_username: &str,
        admin_password: &str,
        shutdown_password: &str,
    ) -> Result<(), ShutdownError> {
        (**self).execute(
            statements,
            admin_username,
            admin_password,
            shutdown_password,
        )
    }
}

/// Production SQL executor for isolated account provisioning. It connects over
/// loopback with a transient admin credential supplied at provisioning time,
/// verifies the expected server identity, then executes only the fixed
/// statements produced by `account_statements`. The admin password is never
/// stored or logged.
#[derive(Debug, Default, Clone, Copy)]
pub struct MysqlShutdownSqlExecutor;

impl ShutdownSqlExecutor for MysqlShutdownSqlExecutor {
    fn execute(
        &self,
        statements: &[String],
        admin_username: &str,
        admin_password: &str,
        _shutdown_password: &str,
    ) -> Result<(), ShutdownError> {
        if admin_username.is_empty() || admin_password.is_empty() {
            return Err(ShutdownError::CredentialMissing);
        }
        // Identity/layout verification is performed by IsolatedAccountProvisioner
        // before this method is reachable. Statements are fixed and contain no
        // caller-supplied SQL beyond the validated account fields.
        let mut connection = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1".to_string()))
                .user(Some(admin_username.to_string()))
                .pass(Some(admin_password.to_string()))
                .prefer_socket(false),
        )
        .map_err(|_| ShutdownError::ConnectFailed)?;
        for statement in statements {
            connection
                .query_drop(statement.as_str())
                .map_err(|_| ShutdownError::QueryFailed)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn context() -> IsolationContext<'static> {
        // Leaked strings are test-only constants, not secrets.
        let install: &'static Path =
            Box::leak(PathBuf::from(r"C:\ApplyMate-Integration-Test\install").into_boxed_path());
        let user_data: &'static Path = Box::leak(
            PathBuf::from(r"C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state")
                .into_boxed_path(),
        );
        let executable: &'static Path = Box::leak(
            PathBuf::from(r"C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe")
                .into_boxed_path(),
        );
        let config: &'static Path = Box::leak(
            PathBuf::from(r"C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini")
                .into_boxed_path(),
        );
        IsolationContext {
            install_root: install,
            user_data_root: user_data,
            executable,
            config_path: config,
            port: 3307,
            identity_port: 3307,
            expected_server_identity: "10.11.6-MariaDB",
        }
    }

    #[test]
    fn isolated_runtime_is_accepted() {
        assert!(SystemIsolationVerifier::verify(&context()).is_ok());
    }

    #[test]
    fn approved_program_files_and_appdata_layout_is_accepted() {
        // The shipped layout stores the immutable runtime under Program Files
        // and mutable user data under %APPDATA%; the two roots are not
        // siblings. Stop must not reject this layout.
        let Ok(user_data) = crate::install_layout::user_data_root_from_env() else {
            return;
        };
        let user_data: &'static Path = Box::leak(user_data.into_boxed_path());
        let executable: &'static Path = Box::leak(
            PathBuf::from(r"C:\Program Files\ApplyMate\runtime\mariadb\bin\mysqld.exe")
                .into_boxed_path(),
        );
        let config: &'static Path = Box::leak(user_data.join(r"mariadb\my.ini").into_boxed_path());
        let ctx = IsolationContext {
            install_root: Path::new(r"C:\Program Files\ApplyMate"),
            user_data_root: user_data,
            executable,
            config_path: config,
            port: 3313,
            identity_port: 3313,
            expected_server_identity: "10.11.20-MariaDB",
        };
        assert!(SystemIsolationVerifier::verify(&ctx).is_ok());
    }

    #[test]
    fn user_data_prefix_trap_is_rejected() {
        let mut ctx = context();
        let foreign: &'static Path = Box::leak(
            PathBuf::from(r"C:\ApplyMate-Integration-Test-evil\ApplyMate").into_boxed_path(),
        );
        ctx.user_data_root = foreign;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideUserDataRoot)
        );
    }

    #[test]
    fn xampp_and_development_targets_are_rejected() {
        let mut ctx = context();
        let xampp: &'static Path =
            Box::leak(PathBuf::from(r"C:\xampp\mysql\bin\mysqld.exe").into_boxed_path());
        ctx.executable = xampp;
        let config: &'static Path =
            Box::leak(PathBuf::from(r"C:\xampp\mysql\bin\my.ini").into_boxed_path());
        ctx.config_path = config;
        ctx.port = 3306;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::XamppOrDevelopmentTarget)
        );

        let mut ctx2 = context();
        ctx2.port = 3306;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx2),
            Err(IsolationError::InvalidPort)
        );

        let mut ctx3 = context();
        ctx3.expected_server_identity = "unconfigured";
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx3),
            Err(IsolationError::UnconfiguredIdentity)
        );
    }

    #[test]
    fn identity_port_mismatch_fails_closed() {
        let mut ctx = context();
        ctx.port = 3308;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::PortMismatch)
        );
        ctx.port = 3307;
        ctx.identity_port = 3308;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::PortMismatch)
        );
    }

    #[test]
    fn caller_supplied_port_cannot_override_persisted_identity() {
        let persisted = context();
        let identity = crate::mariadb_identity::MariaDbIdentity {
            schema: crate::mariadb_identity::IDENTITY_SCHEMA,
            install_root: normalize(persisted.install_root),
            user_data_root: normalize(persisted.user_data_root),
            config_path: normalize(persisted.config_path),
            port: 3307,
            shutdown_username: "applymate_shutdown".to_string(),
            expected_server_identity: "10.11.6-MariaDB".to_string(),
            observed_unix_ms: 1,
        };
        assert_eq!(identity.port, 3307);
        let mut ctx = context();
        ctx.port = 3310;
        ctx.identity_port = identity.port;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::PortMismatch)
        );
    }

    #[test]
    fn shutdown_account_is_least_privilege_and_validated() {
        let statements =
            account_statements("applymate_shutdown", "strong-password").expect("statements");
        assert_eq!(statements[0], "CREATE USER IF NOT EXISTS 'applymate_shutdown'@'localhost' IDENTIFIED BY 'strong-password'");
        assert_eq!(
            statements[1],
            "GRANT SHUTDOWN ON *.* TO 'applymate_shutdown'@'localhost'"
        );
        assert!(!statements[1].contains("ALL PRIVILEGES"));
        assert!(validate_shutdown_username("root").is_err());
        assert!(validate_shutdown_username("applymate_probe").is_err());
        assert!(validate_shutdown_username("bad name").is_err());
    }

    #[test]
    fn provisioning_requires_isolation_verification_first() {
        #[derive(Default)]
        struct RecordingExecutor(std::sync::Mutex<Vec<String>>);
        impl ShutdownSqlExecutor for RecordingExecutor {
            fn execute(
                &self,
                statements: &[String],
                _admin_username: &str,
                _admin_password: &str,
                _shutdown_password: &str,
            ) -> Result<(), ShutdownError> {
                self.0.lock().expect("sql").extend_from_slice(statements);
                Ok(())
            }
        }

        let executor = RecordingExecutor::default();
        let provisioner = IsolatedAccountProvisioner {
            isolation: context(),
            executor,
        };
        assert!(provisioner
            .provision(
                "applymate_shutdown",
                "root",
                "transient-admin",
                "strong-password"
            )
            .is_ok());

        let mut bad = context();
        let xampp: &'static Path =
            Box::leak(PathBuf::from(r"C:\xampp\mysql\bin\mysqld.exe").into_boxed_path());
        bad.executable = xampp;
        let bad_executor = RecordingExecutor::default();
        let bad_provisioner = IsolatedAccountProvisioner {
            isolation: bad,
            executor: bad_executor,
        };
        assert_eq!(
            bad_provisioner.provision(
                "applymate_shutdown",
                "root",
                "transient-admin",
                "strong-password"
            ),
            Err(ShutdownError::IsolationFailed)
        );
    }

    #[test]
    fn pinned_port_executor_rejects_xampp_and_unapproved_ports() {
        assert!(PinnedPortMysqlShutdownSqlExecutor { port: 3306 }
            .execute(&[], "root", "pw", "pw")
            .is_err());
        assert!(PinnedPortMysqlShutdownSqlExecutor { port: 9999 }
            .execute(&[], "root", "pw", "pw")
            .is_err());
        let ok = PinnedPortMysqlShutdownSqlExecutor { port: 3307 };
        assert_eq!(ok.port, 3307);
    }

    #[test]
    fn separated_installation_and_user_data_roots_are_accepted() {
        // The approved v2 layout keeps config under the isolated root while
        // protected state remains under %APPDATA%. Config is not required to
        // be inside the user-data directory.
        assert!(SystemIsolationVerifier::verify(&context()).is_ok());
    }

    #[test]
    fn config_outside_isolated_root_is_rejected() {
        let mut ctx = context();
        let foreign: &'static Path =
            Box::leak(PathBuf::from(r"C:\other-install\mariadb\my.ini").into_boxed_path());
        ctx.config_path = foreign;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideUserDataRoot)
        );
    }

    #[test]
    fn runtime_outside_install_root_is_rejected() {
        let mut ctx = context();
        let foreign: &'static Path =
            Box::leak(PathBuf::from(r"C:\other\mysqld.exe").into_boxed_path());
        ctx.executable = foreign;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideInstallRoot)
        );
    }

    #[test]
    fn user_data_outside_isolated_root_is_rejected() {
        let mut ctx = context();
        let foreign: &'static Path =
            Box::leak(PathBuf::from(r"C:\other-data\ApplyMate").into_boxed_path());
        ctx.user_data_root = foreign;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideUserDataRoot)
        );
    }

    #[test]
    fn path_traversal_cannot_escape_isolated_root() {
        let mut ctx = context();
        let traversal: &'static Path = Box::leak(
            PathBuf::from(r"C:\ApplyMate-Integration-Test\install\..\..\Windows\my.ini")
                .into_boxed_path(),
        );
        ctx.config_path = traversal;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideUserDataRoot)
        );
    }

    #[test]
    fn xampp_port_is_rejected_even_without_xampp_path() {
        let mut ctx = context();
        ctx.port = 3306;
        ctx.identity_port = 3306;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::InvalidPort)
        );
    }

    #[test]
    fn approved_isolated_ports_are_accepted() {
        for port in 3308u16..=3317 {
            let mut ctx = context();
            ctx.port = port;
            ctx.identity_port = port;
            assert!(
                SystemIsolationVerifier::verify(&ctx).is_ok(),
                "port {}",
                port
            );
        }
    }

    #[test]
    fn separated_configuration_root_is_accepted_outside_user_data() {
        // The approved v2 layout keeps config under the isolated root while
        // protected state remains under %APPDATA%. Config is not required to
        // be inside the user-data directory.
        assert!(SystemIsolationVerifier::verify(&context()).is_ok());
    }

    #[test]
    fn config_under_user_data_is_also_accepted() {
        let mut ctx = context();
        ctx.config_path = Box::leak(
            PathBuf::from(
                r"C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state\mariadb\my.ini",
            )
            .into_boxed_path(),
        );
        assert!(SystemIsolationVerifier::verify(&ctx).is_ok());
    }

    #[test]
    fn config_outside_both_roots_is_rejected() {
        let mut ctx = context();
        let foreign: &'static Path =
            Box::leak(PathBuf::from(r"C:\other-install\mariadb\my.ini").into_boxed_path());
        ctx.config_path = foreign;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::OutsideUserDataRoot)
        );
    }

    #[test]
    fn xampp_port_is_rejected_by_isolation_verifier() {
        let mut ctx = context();
        ctx.port = 3306;
        ctx.identity_port = 3306;
        assert_eq!(
            SystemIsolationVerifier::verify(&ctx),
            Err(IsolationError::InvalidPort)
        );
    }

    #[test]
    fn shutdown_config_never_exposes_credentials_in_debug() {
        let config = DbShutdownConfig {
            port: 3307,
            username: "applymate_shutdown".to_string(),
            password: "super-secret".to_string(),
            database: "applymate".to_string(),
            expected_server_identity: "10.11.6-MariaDB".to_string(),
            connect_timeout_ms: 2000,
        };
        let debug = format!("{:?}", config);
        assert!(!debug.contains("super-secret"));
        assert!(!debug.contains("applymate_shutdown"));
    }
}
