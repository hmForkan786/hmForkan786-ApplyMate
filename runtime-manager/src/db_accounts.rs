//! Least-privilege isolated MariaDB account provisioning.
//!
//! Every operation targets an explicitly supplied loopback host/port. The
//! protected DbAdmin credential is supplied by the caller from the DPAPI store;
//! it is never read from argv, environment, files, or an interactive prompt by
//! this module.

use mysql::{prelude::Queryable, Conn, OptsBuilder};

use crate::mariadb_identity::MariaDbIdentity;
use crate::port_alloc::MARIADB_PORTS;

/// Only this host is accepted for isolated database provisioning.
pub const EXPECTED_HOST: &str = "127.0.0.1";

/// Sanitized driver metadata. Raw driver messages (which may contain SQL or
/// secret values) are deliberately excluded.
#[derive(Clone, PartialEq, Eq)]
pub struct DbErrorDetail {
    pub category: &'static str,
    pub sqlstate: Option<String>,
    pub code: Option<u16>,
}

impl std::fmt::Debug for DbErrorDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbErrorDetail")
            .field("category", &self.category)
            .field(
                "sqlstate",
                &self.sqlstate.as_deref().unwrap_or("unavailable"),
            )
            .field(
                "code",
                &self
                    .code
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unavailable".into()),
            )
            .finish()
    }
}

impl DbErrorDetail {
    pub fn unavailable(category: &'static str) -> Self {
        Self {
            category,
            sqlstate: None,
            code: None,
        }
    }

    /// Fixed-format, secret-free diagnostic line for controlled troubleshooting.
    pub fn diagnostic(&self) -> String {
        format!(
            "category={} sqlstate={} code={}",
            self.category,
            self.sqlstate.as_deref().unwrap_or("unavailable"),
            self.code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "unavailable".into())
        )
    }
}

/// Identifies the exact database operation that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbOperation {
    Connect,
    VerifyServerIdentity,
    CreateDatabase,
    CreateAppAccount,
    CreateProbeAccount,
    CreateShutdownAccount,
    GrantAppPrivileges,
    GrantProbePrivileges,
    GrantShutdownPrivileges,
    VerifyAppGrants,
    VerifyProbeGrants,
    VerifyShutdownGrants,
}

impl DbOperation {
    pub fn id(self) -> &'static str {
        match self {
            Self::Connect => "connect",
            Self::VerifyServerIdentity => "verify_server_identity",
            Self::CreateDatabase => "create_database",
            Self::CreateAppAccount => "create_app_account",
            Self::CreateProbeAccount => "create_probe_account",
            Self::CreateShutdownAccount => "create_shutdown_account",
            Self::GrantAppPrivileges => "grant_app_privileges",
            Self::GrantProbePrivileges => "grant_probe_privileges",
            Self::GrantShutdownPrivileges => "grant_shutdown_privileges",
            Self::VerifyAppGrants => "verify_app_grants",
            Self::VerifyProbeGrants => "verify_probe_grants",
            Self::VerifyShutdownGrants => "verify_shutdown_grants",
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::Connect => "db_connection_failed",
            Self::VerifyServerIdentity => "db_identity_verification_failed",
            Self::CreateDatabase => "db_create_database_failed",
            Self::CreateAppAccount => "db_create_app_account_failed",
            Self::CreateProbeAccount => "db_create_probe_account_failed",
            Self::CreateShutdownAccount => "db_create_shutdown_account_failed",
            Self::GrantAppPrivileges => "db_grant_app_failed",
            Self::GrantProbePrivileges => "db_grant_probe_failed",
            Self::GrantShutdownPrivileges => "db_grant_shutdown_failed",
            Self::VerifyAppGrants => "db_verify_app_failed",
            Self::VerifyProbeGrants => "db_verify_probe_failed",
            Self::VerifyShutdownGrants => "db_verify_shutdown_failed",
        }
    }
}

#[derive(Clone, Eq)]
pub enum DbAccountError {
    InvalidTarget,
    IdentityMismatch,
    CredentialMissing,
    InvalidAccountIdentifier,
    OperationFailed {
        operation: DbOperation,
        detail: DbErrorDetail,
    },
    UnexpectedResponse {
        operation: DbOperation,
        detail: DbErrorDetail,
    },
    DriverMappingFailed {
        operation: DbOperation,
        detail: DbErrorDetail,
    },
}

impl PartialEq for DbAccountError {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
            && match (self, other) {
                (
                    Self::OperationFailed { operation: a, .. },
                    Self::OperationFailed { operation: b, .. },
                )
                | (
                    Self::UnexpectedResponse { operation: a, .. },
                    Self::UnexpectedResponse { operation: b, .. },
                )
                | (
                    Self::DriverMappingFailed { operation: a, .. },
                    Self::DriverMappingFailed { operation: b, .. },
                ) => a == b,
                _ => true,
            }
    }
}

impl std::fmt::Debug for DbAccountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbAccountError")
            .field("code", &self.code())
            .field("operation", &self.operation_id())
            .field("detail", &self.detail())
            .finish()
    }
}

impl DbAccountError {
    pub fn operation_failed(operation: DbOperation, detail: DbErrorDetail) -> Self {
        Self::OperationFailed { operation, detail }
    }

    pub fn unexpected(operation: DbOperation) -> Self {
        Self::UnexpectedResponse {
            operation,
            detail: DbErrorDetail::unavailable("unexpected_response"),
        }
    }

    pub fn verification_failed(operation: DbOperation) -> Self {
        Self::OperationFailed {
            operation,
            detail: DbErrorDetail::unavailable("verification"),
        }
    }

    pub fn operation_id(&self) -> &'static str {
        match self {
            Self::OperationFailed { operation, .. }
            | Self::UnexpectedResponse { operation, .. }
            | Self::DriverMappingFailed { operation, .. } => operation.id(),
            _ => "none",
        }
    }

    pub fn detail(&self) -> DbErrorDetail {
        match self {
            Self::OperationFailed { detail, .. }
            | Self::UnexpectedResponse { detail, .. }
            | Self::DriverMappingFailed { detail, .. } => detail.clone(),
            _ => DbErrorDetail::unavailable("local_validation"),
        }
    }

    pub fn diagnostic(&self) -> String {
        format!(
            "code={} operation={} {}",
            self.code(),
            self.operation_id(),
            self.detail().diagnostic()
        )
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidTarget => "db_account_invalid_target",
            Self::IdentityMismatch => "db_account_identity_mismatch",
            Self::CredentialMissing => "db_account_credential_missing",
            Self::InvalidAccountIdentifier => "db_account_invalid_identifier",
            Self::OperationFailed { operation, .. } => operation.token(),
            Self::UnexpectedResponse { .. } => "db_unexpected_response",
            Self::DriverMappingFailed { .. } => "db_driver_mapping_failed",
        }
    }
}

/// Extracts only SQLSTATE and numeric code from a driver error. The raw error
/// message is never retained because it may contain SQL or secret values.
pub fn detail_from_driver_error(error: &mysql::Error) -> DbErrorDetail {
    match error {
        mysql::Error::MySqlError(server) => DbErrorDetail {
            category: "mysql_server",
            sqlstate: Some(server.state.clone()),
            code: Some(server.code),
        },
        mysql::Error::DriverError(_) => DbErrorDetail::unavailable("driver"),
        mysql::Error::IoError(_) => DbErrorDetail::unavailable("io"),
        _ => DbErrorDetail::unavailable("unclassified"),
    }
}

/// Rejects XAMPP (3306), the protected P2 instance (3307), non-loopback hosts,
/// and any port outside the approved isolated range.
pub fn validate_target(host: &str, port: u16) -> Result<(), DbAccountError> {
    if host != EXPECTED_HOST
        || port == 3306
        || port == 3307
        || !MARIADB_PORTS.contains(&port)
        || !(3308..=3317).contains(&port)
    {
        return Err(DbAccountError::InvalidTarget);
    }
    Ok(())
}

/// SQL seam used by focused tests; no test connects to a real database.
pub trait DbAccountExecutor {
    fn verify_identity(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        expected: &str,
    ) -> Result<(), DbAccountError>;
    fn execute_operation(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        operation: DbOperation,
        statements: &[String],
    ) -> Result<(), DbAccountError>;
    fn grants(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        account: &str,
        operation: DbOperation,
    ) -> Result<Vec<String>, DbAccountError>;
}

/// Production executor pinned to an explicitly validated loopback port.
#[derive(Debug, Clone, Copy)]
pub struct MysqlDbAccountExecutor;

fn options(host: &str, port: u16, admin_user: &str, admin_password: &str) -> OptsBuilder {
    OptsBuilder::new()
        .ip_or_hostname(Some(host.to_string()))
        .tcp_port(port)
        .user(Some(admin_user.to_string()))
        .pass(Some(admin_password.to_string()))
        .prefer_socket(false)
        .tcp_connect_timeout(Some(std::time::Duration::from_millis(5_000)))
        .read_timeout(Some(std::time::Duration::from_millis(5_000)))
        .write_timeout(Some(std::time::Duration::from_millis(5_000)))
}

impl DbAccountExecutor for MysqlDbAccountExecutor {
    fn verify_identity(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        expected: &str,
    ) -> Result<(), DbAccountError> {
        validate_target(host, port)?;
        let mut connection =
            Conn::new(options(host, port, admin_user, admin_password)).map_err(|error| {
                DbAccountError::operation_failed(
                    DbOperation::VerifyServerIdentity,
                    detail_from_driver_error(&error),
                )
            })?;
        let version: String = connection
            .query_first("SELECT VERSION()")
            .map_err(|error| {
                DbAccountError::operation_failed(
                    DbOperation::VerifyServerIdentity,
                    detail_from_driver_error(&error),
                )
            })?
            .ok_or_else(|| DbAccountError::unexpected(DbOperation::VerifyServerIdentity))?;
        if version != expected {
            return Err(DbAccountError::IdentityMismatch);
        }
        Ok(())
    }

    fn execute_operation(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        operation: DbOperation,
        statements: &[String],
    ) -> Result<(), DbAccountError> {
        validate_target(host, port)?;
        let mut connection =
            Conn::new(options(host, port, admin_user, admin_password)).map_err(|error| {
                DbAccountError::operation_failed(
                    DbOperation::Connect,
                    detail_from_driver_error(&error),
                )
            })?;
        for statement in statements {
            connection.query_drop(statement.as_str()).map_err(|error| {
                DbAccountError::operation_failed(operation, detail_from_driver_error(&error))
            })?;
        }
        Ok(())
    }

    fn grants(
        &self,
        host: &str,
        port: u16,
        admin_user: &str,
        admin_password: &str,
        account: &str,
        operation: DbOperation,
    ) -> Result<Vec<String>, DbAccountError> {
        validate_target(host, port)?;
        let mut connection =
            Conn::new(options(host, port, admin_user, admin_password)).map_err(|error| {
                DbAccountError::operation_failed(
                    DbOperation::Connect,
                    detail_from_driver_error(&error),
                )
            })?;
        let query = format!(
            "SHOW GRANTS FOR '{}'@'{}'",
            account_identifier(account)?,
            account_host(host)?
        );
        let rows = connection.query_iter(query).map_err(|error| {
            DbAccountError::operation_failed(operation, detail_from_driver_error(&error))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let row = row.map_err(|error| {
                DbAccountError::operation_failed(operation, detail_from_driver_error(&error))
            })?;
            result.push(row.get(0).unwrap_or_default());
        }
        Ok(result)
    }
}

/// Validates and returns a bare MariaDB account (or database) identifier.
/// Only `[A-Za-z0-9_]+` is accepted; the caller supplies the surrounding
/// single quotes or backticks. Never pass this through `literal()`.
pub fn account_identifier(value: &str) -> Result<&str, DbAccountError> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(DbAccountError::InvalidAccountIdentifier);
    }
    Ok(value)
}

/// Validates a MariaDB account host component. Dots and hyphens are allowed
/// for loopback literals and `localhost`, but quoting, whitespace, separators,
/// and SQL comment markers are rejected.
pub fn account_host(value: &str) -> Result<&str, DbAccountError> {
    if value.is_empty()
        || value.len() > 255
        || value.contains("--")
        || value.contains("/*")
        || value.contains("*/")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
    {
        return Err(DbAccountError::InvalidAccountIdentifier);
    }
    Ok(value)
}

/// Official driver literal escaping; no hand-written password quoting.
pub fn literal(value: &str) -> String {
    mysql::Value::Bytes(value.as_bytes().to_vec()).as_sql(false)
}

/// Removes password hashes from `SHOW GRANTS` output before any display.
pub fn redact_grant(grant: &str) -> String {
    let mut result = grant.to_string();
    if let Some(start) = result.find("IDENTIFIED BY PASSWORD ") {
        result.truncate(start);
        result.push_str("IDENTIFIED BY PASSWORD <redacted>");
    }
    result
}

/// Credentials supplied from the protected DPAPI store by the caller.
pub struct AccountCredentials {
    pub admin: String,
    pub app: String,
    pub probe: String,
    pub shutdown: String,
}

/// Creates only the approved database and least-privilege accounts, then
/// verifies effective grants. Returns secret-free grant evidence.
pub fn provision_accounts<E: DbAccountExecutor>(
    identity: &MariaDbIdentity,
    admin_user: &str,
    app_user: &str,
    database: &str,
    credentials: &AccountCredentials,
    executor: &E,
) -> Result<Vec<(String, String)>, DbAccountError> {
    validate_target(EXPECTED_HOST, identity.port)?;
    if identity.port != identity.port || !(3308..=3317).contains(&identity.port) {
        return Err(DbAccountError::InvalidTarget);
    }
    if credentials.admin.is_empty()
        || credentials.app.is_empty()
        || credentials.probe.is_empty()
        || credentials.shutdown.is_empty()
    {
        return Err(DbAccountError::CredentialMissing);
    }

    executor.verify_identity(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        &identity.expected_server_identity,
    )?;

    let database = account_identifier(database)?;
    let app = account_identifier(app_user)?;
    let shutdown = account_identifier(&identity.shutdown_username)?;
    let host = account_host(EXPECTED_HOST)?;

    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::CreateDatabase,
        &[format!("CREATE DATABASE IF NOT EXISTS `{}`", database)],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::CreateAppAccount,
        &[format!(
            "CREATE USER IF NOT EXISTS '{}'@'{}' IDENTIFIED BY {}",
            app,
            host,
            literal(&credentials.app)
        )],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::CreateProbeAccount,
        &[format!(
            "CREATE USER IF NOT EXISTS 'applymate_probe'@'{}' IDENTIFIED BY {}",
            host,
            literal(&credentials.probe)
        )],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::CreateShutdownAccount,
        &[format!(
            "CREATE USER IF NOT EXISTS '{}'@'{}' IDENTIFIED BY {}",
            shutdown,
            host,
            literal(&credentials.shutdown)
        )],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::GrantAppPrivileges,
        &[format!(
            "GRANT SELECT,INSERT,UPDATE,DELETE,CREATE,ALTER,DROP,INDEX,REFERENCES ON `{}`.* TO '{}'@'{}'",
            database, app, host
        )],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::GrantProbePrivileges,
        &[format!(
            "GRANT USAGE ON *.* TO 'applymate_probe'@'{}'",
            host
        )],
    )?;
    executor.execute_operation(
        EXPECTED_HOST,
        identity.port,
        admin_user,
        &credentials.admin,
        DbOperation::GrantShutdownPrivileges,
        &[format!(
            "GRANT SHUTDOWN ON *.* TO '{}'@'{}'",
            shutdown, host
        )],
    )?;

    let mut evidence = Vec::new();
    for (account, operation) in [
        (app_user.to_string(), DbOperation::VerifyAppGrants),
        (
            "applymate_probe".to_string(),
            DbOperation::VerifyProbeGrants,
        ),
        (
            identity.shutdown_username.clone(),
            DbOperation::VerifyShutdownGrants,
        ),
    ] {
        let grants = executor.grants(
            EXPECTED_HOST,
            identity.port,
            admin_user,
            &credentials.admin,
            &account,
            operation,
        )?;
        verify_grants(
            &account,
            &grants,
            database,
            &identity.shutdown_username,
            operation,
        )?;
        for grant in grants {
            evidence.push((account.clone(), redact_grant(&grant)));
        }
    }
    Ok(evidence)
}

/// Verifies least-privilege scope. USAGE is inherent and allowed on *.*; any
/// other global privilege or SHUTDOWN on a non-shutdown account is rejected.
pub fn verify_grants(
    account: &str,
    grants: &[String],
    database: &str,
    shutdown_username: &str,
    operation: DbOperation,
) -> Result<(), DbAccountError> {
    if grants.is_empty() {
        return Err(DbAccountError::verification_failed(operation));
    }
    let mut scoped = false;
    let mut shutdown = false;
    for grant in grants {
        let upper = grant.to_ascii_uppercase();
        // MariaDB may append `IDENTIFIED BY PASSWORD ...` to the same GRANT
        // line. Strip only that suffix before privilege checks; never treat a
        // combined line as carrying no privilege information.
        let privilege = if let Some(position) = upper.find("IDENTIFIED BY PASSWORD") {
            upper[..position].trim_end()
        } else {
            upper.as_str()
        };
        if upper.contains("IDENTIFIED BY PASSWORD") && privilege.is_empty() {
            // A password-only USAGE line carries no additional privilege.
            continue;
        }
        if privilege.contains("GRANT USAGE ON *.*") {
            continue;
        }
        if privilege.contains("SHUTDOWN") {
            if account != shutdown_username {
                return Err(DbAccountError::verification_failed(operation));
            }
            let upper_privilege = privilege.to_ascii_uppercase();
            for forbidden in [
                "ALL PRIVILEGES",
                "CREATE",
                "SELECT",
                "INSERT",
                "UPDATE",
                "DELETE",
                "ALTER",
                "DROP",
                "INDEX",
                "REFERENCES",
            ] {
                if upper_privilege.contains(forbidden) {
                    return Err(DbAccountError::verification_failed(operation));
                }
            }
            shutdown = true;
            continue;
        }
        let marker = format!("ON `{}`.*", database).to_ascii_uppercase();
        if privilege.contains(&marker) {
            if account == "applymate_probe" || account == shutdown_username {
                return Err(DbAccountError::verification_failed(operation));
            }
            scoped = true;
            continue;
        }
        // Any unrecognized grant is treated as over-privileged.
        return Err(DbAccountError::verification_failed(operation));
    }
    if account == shutdown_username && !shutdown {
        return Err(DbAccountError::verification_failed(operation));
    }
    if account != shutdown_username && account != "applymate_probe" && !scoped {
        return Err(DbAccountError::verification_failed(operation));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeExecutor {
        grants: Vec<String>,
        sql: std::sync::Mutex<Vec<String>>,
        fail_verify: bool,
    }

    impl DbAccountExecutor for FakeExecutor {
        fn verify_identity(
            &self,
            host: &str,
            port: u16,
            _u: &str,
            _p: &str,
            _e: &str,
        ) -> Result<(), DbAccountError> {
            validate_target(host, port)?;
            if self.fail_verify {
                return Err(DbAccountError::IdentityMismatch);
            }
            Ok(())
        }
        fn execute_operation(
            &self,
            host: &str,
            port: u16,
            _u: &str,
            _p: &str,
            _op: DbOperation,
            statements: &[String],
        ) -> Result<(), DbAccountError> {
            validate_target(host, port)?;
            self.sql.lock().unwrap().extend_from_slice(statements);
            Ok(())
        }
        fn grants(
            &self,
            _h: &str,
            _p: u16,
            _u: &str,
            _p2: &str,
            _a: &str,
            _op: DbOperation,
        ) -> Result<Vec<String>, DbAccountError> {
            Ok(self.grants.clone())
        }
    }

    fn identity(port: u16) -> MariaDbIdentity {
        MariaDbIdentity {
            schema: crate::mariadb_identity::IDENTITY_SCHEMA,
            install_root: "C:/ApplyMate-Integration-Test/install".into(),
            user_data_root: "C:/ApplyMate-Integration-Test/appdata/ApplyMate/mariadb-v2-state"
                .into(),
            config_path: "C:/ApplyMate-Integration-Test/config/mariadb-v2/my.ini".into(),
            port,
            shutdown_username: "applymate_shutdown".into(),
            expected_server_identity: "10.11.20-MariaDB".into(),
            observed_unix_ms: 1,
        }
    }

    fn creds() -> AccountCredentials {
        AccountCredentials {
            admin: "protected-admin-secret".into(),
            app: "protected-app-secret".into(),
            probe: "protected-probe-secret".into(),
            shutdown: "protected-shutdown-secret".into(),
        }
    }

    fn grants_for(account: &str) -> Vec<String> {
        match account {
            "applymate_probe" => vec!["GRANT USAGE ON *.* TO 'applymate_probe'@'127.0.0.1'".into()],
            "applymate_shutdown" => vec![
                "GRANT USAGE ON *.* TO 'applymate_shutdown'@'127.0.0.1'".into(),
                "GRANT SHUTDOWN ON *.* TO 'applymate_shutdown'@'127.0.0.1'".into(),
            ],
            _ => vec![
                "GRANT USAGE ON *.* TO 'applymate_app'@'127.0.0.1'".into(),
                "GRANT SELECT, INSERT, UPDATE ON `applymate`.* TO 'applymate_app'@'127.0.0.1'"
                    .into(),
            ],
        }
    }

    #[test]
    fn explicit_port_3308_is_accepted() {
        assert!(validate_target("127.0.0.1", 3308).is_ok());
    }

    #[test]
    fn xampp_and_p2_ports_are_rejected() {
        assert_eq!(
            validate_target("127.0.0.1", 3306),
            Err(DbAccountError::InvalidTarget)
        );
        assert_eq!(
            validate_target("127.0.0.1", 3307),
            Err(DbAccountError::InvalidTarget)
        );
    }

    #[test]
    fn out_of_range_ports_are_rejected() {
        assert_eq!(
            validate_target("127.0.0.1", 3318),
            Err(DbAccountError::InvalidTarget)
        );
        assert_eq!(
            validate_target("0.0.0.0", 3308),
            Err(DbAccountError::InvalidTarget)
        );
    }

    #[test]
    fn provisioning_uses_explicit_port_and_least_privilege_grants() {
        struct DynExecutor;
        impl DbAccountExecutor for DynExecutor {
            fn verify_identity(
                &self,
                h: &str,
                p: u16,
                _u: &str,
                _pw: &str,
                _e: &str,
            ) -> Result<(), DbAccountError> {
                validate_target(h, p)
            }
            fn execute_operation(
                &self,
                h: &str,
                p: u16,
                _u: &str,
                _pw: &str,
                operation: DbOperation,
                s: &[String],
            ) -> Result<(), DbAccountError> {
                validate_target(h, p)?;
                if operation == DbOperation::GrantShutdownPrivileges {
                    assert!(s.iter().any(|x| x.contains("SHUTDOWN ON *.*")));
                }
                Ok(())
            }
            fn grants(
                &self,
                _h: &str,
                _p: u16,
                _u: &str,
                _pw: &str,
                a: &str,
                _op: DbOperation,
            ) -> Result<Vec<String>, DbAccountError> {
                Ok(grants_for(a))
            }
        }
        let evidence = provision_accounts(
            &identity(3308),
            "root",
            "applymate_app",
            "applymate",
            &creds(),
            &DynExecutor,
        )
        .expect("provision");
        // Two app grants + one probe grant + two shutdown grants.
        assert_eq!(evidence.len(), 5);
        assert!(evidence.iter().all(|(_, g)| !g.contains("protected-")));
    }

    #[test]
    fn identity_mismatch_prevents_any_sql() {
        let executor = FakeExecutor {
            grants: Vec::new(),
            sql: std::sync::Mutex::new(Vec::new()),
            fail_verify: true,
        };
        assert_eq!(
            provision_accounts(
                &identity(3308),
                "root",
                "applymate_app",
                "applymate",
                &creds(),
                &executor
            )
            .unwrap_err(),
            DbAccountError::IdentityMismatch
        );
        assert!(executor.sql.lock().unwrap().is_empty());
    }

    #[test]
    fn missing_protected_credential_fails_closed() {
        let mut c = creds();
        c.admin.clear();
        let executor = FakeExecutor {
            grants: Vec::new(),
            sql: std::sync::Mutex::new(Vec::new()),
            fail_verify: false,
        };
        assert_eq!(
            provision_accounts(
                &identity(3308),
                "root",
                "applymate_app",
                "applymate",
                &c,
                &executor
            )
            .unwrap_err(),
            DbAccountError::CredentialMissing
        );
    }

    #[test]
    fn shutdown_grant_requires_only_shutdown() {
        assert!(verify_grants(
            "applymate_shutdown",
            &grants_for("applymate_shutdown"),
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyShutdownGrants
        )
        .is_ok());
        assert!(verify_grants(
            "applymate_app",
            &grants_for("applymate_shutdown"),
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyAppGrants
        )
        .is_err());
        assert!(verify_grants(
            "applymate_probe",
            &["GRANT SELECT ON *.* TO 'applymate_probe'@'127.0.0.1'".into()],
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyProbeGrants
        )
        .is_err());
    }

    #[test]
    fn grant_redaction_removes_password_hash() {
        let line = "GRANT USAGE ON *.* TO 'u'@'h' IDENTIFIED BY PASSWORD '*ABCDEF'";
        assert!(!redact_grant(line).contains("*ABCDEF"));
    }
    struct SqlRecordingExecutor {
        statements: std::sync::Mutex<Vec<String>>,
    }

    impl DbAccountExecutor for SqlRecordingExecutor {
        fn verify_identity(
            &self,
            h: &str,
            p: u16,
            _u: &str,
            _pw: &str,
            _e: &str,
        ) -> Result<(), DbAccountError> {
            validate_target(h, p)
        }
        fn execute_operation(
            &self,
            h: &str,
            p: u16,
            _u: &str,
            _pw: &str,
            _op: DbOperation,
            statements: &[String],
        ) -> Result<(), DbAccountError> {
            validate_target(h, p)?;
            self.statements
                .lock()
                .unwrap()
                .extend_from_slice(statements);
            Ok(())
        }
        fn grants(
            &self,
            _h: &str,
            _p: u16,
            _u: &str,
            _pw: &str,
            account: &str,
            _op: DbOperation,
        ) -> Result<Vec<String>, DbAccountError> {
            Ok(grants_for(account))
        }
    }

    #[test]
    fn account_identifier_accepts_only_plain_identifiers() {
        assert_eq!(account_identifier("applymate_app"), Ok("applymate_app"));
        for invalid in [
            "", "a'b", "a`b", "a b", "a;b", "a--b", "a/*b", "a\\b", "a.b",
        ] {
            assert!(
                account_identifier(invalid).is_err(),
                "should reject: {:?}",
                invalid
            );
        }
    }

    #[test]
    fn account_host_allows_loopback_and_rejects_unsafe_components() {
        assert_eq!(account_host("127.0.0.1"), Ok("127.0.0.1"));
        assert_eq!(account_host("localhost"), Ok("localhost"));
        for invalid in [
            "",
            "127.0.0.1' OR 1=1 --",
            "host name",
            "host;drop",
            "host/*x*/",
        ] {
            assert!(
                account_host(invalid).is_err(),
                "should reject: {:?}",
                invalid
            );
        }
    }

    #[test]
    fn generated_account_sql_uses_correct_single_quoting() {
        let executor = SqlRecordingExecutor {
            statements: std::sync::Mutex::new(Vec::new()),
        };
        provision_accounts(
            &identity(3308),
            "root",
            "applymate_app",
            "applymate",
            &creds(),
            &executor,
        )
        .expect("provision");
        let sql = executor.statements.lock().unwrap().join("\n");
        assert!(
            sql.contains("CREATE USER IF NOT EXISTS 'applymate_app'@'127.0.0.1' IDENTIFIED BY ")
        );
        assert!(
            sql.contains("CREATE USER IF NOT EXISTS 'applymate_probe'@'127.0.0.1' IDENTIFIED BY ")
        );
        assert!(sql
            .contains("CREATE USER IF NOT EXISTS 'applymate_shutdown'@'127.0.0.1' IDENTIFIED BY "));
        assert!(!sql.contains("''applymate_app''"));
        assert!(!sql.contains("''127.0.0.1''"));
        assert!(sql.contains("GRANT SHUTDOWN ON *.* TO 'applymate_shutdown'@'127.0.0.1'"));
    }

    #[test]
    fn show_grants_query_uses_safe_identifier_formatter() {
        struct GrantCapture {
            queries: std::sync::Mutex<Vec<String>>,
        }
        impl DbAccountExecutor for GrantCapture {
            fn verify_identity(
                &self,
                h: &str,
                p: u16,
                _u: &str,
                _pw: &str,
                _e: &str,
            ) -> Result<(), DbAccountError> {
                validate_target(h, p)
            }
            fn execute_operation(
                &self,
                h: &str,
                p: u16,
                _u: &str,
                _pw: &str,
                _op: DbOperation,
                _s: &[String],
            ) -> Result<(), DbAccountError> {
                validate_target(h, p)
            }
            fn grants(
                &self,
                _h: &str,
                _p: u16,
                _u: &str,
                _pw: &str,
                account: &str,
                _op: DbOperation,
            ) -> Result<Vec<String>, DbAccountError> {
                self.queries.lock().unwrap().push(format!(
                    "SHOW GRANTS FOR '{}'@'{}'",
                    account_identifier(account).unwrap(),
                    account_host("127.0.0.1").unwrap()
                ));
                Ok(grants_for(account))
            }
        }
        let capture = GrantCapture {
            queries: std::sync::Mutex::new(Vec::new()),
        };
        provision_accounts(
            &identity(3308),
            "root",
            "applymate_app",
            "applymate",
            &creds(),
            &capture,
        )
        .expect("provision");
        let queries = capture.queries.lock().unwrap().join("\n");
        assert!(queries.contains("SHOW GRANTS FOR 'applymate_app'@'127.0.0.1'"));
        assert!(!queries.contains("''applymate_app''"));
    }

    #[test]
    fn password_literals_still_use_driver_escaping() {
        let escaped = literal("pa'ss\\word");
        assert!(escaped.starts_with('\'') && escaped.ends_with('\''));
        assert!(escaped.contains("\\'") || escaped.contains("''"));
    }

    #[test]
    fn shutdown_account_sql_uses_the_same_safe_formatter() {
        let statements =
            crate::db_shutdown::account_statements("applymate_shutdown", "pw").expect("statements");
        assert!(statements[0]
            .contains("CREATE USER IF NOT EXISTS 'applymate_shutdown'@'localhost' IDENTIFIED BY "));
        assert!(statements[1].contains("GRANT SHUTDOWN ON *.* TO 'applymate_shutdown'@'localhost'"));
        assert!(!statements[0].contains("''applymate_shutdown''"));
        assert!(crate::db_shutdown::account_statements("bad'name", "pw").is_err());
    }

    struct StageFailureExecutor {
        fail_on: Option<DbOperation>,
        detail: DbErrorDetail,
    }

    impl DbAccountExecutor for StageFailureExecutor {
        fn verify_identity(
            &self,
            _host: &str,
            _port: u16,
            _admin_user: &str,
            _admin_password: &str,
            _expected: &str,
        ) -> Result<(), DbAccountError> {
            Ok(())
        }
        fn execute_operation(
            &self,
            _host: &str,
            _port: u16,
            _admin_user: &str,
            _admin_password: &str,
            operation: DbOperation,
            _statements: &[String],
        ) -> Result<(), DbAccountError> {
            if self.fail_on == Some(DbOperation::Connect) {
                return Err(DbAccountError::operation_failed(
                    DbOperation::Connect,
                    self.detail.clone(),
                ));
            }
            if self.fail_on == Some(operation) {
                return Err(DbAccountError::operation_failed(
                    operation,
                    self.detail.clone(),
                ));
            }
            Ok(())
        }
        fn grants(
            &self,
            _host: &str,
            _port: u16,
            _admin_user: &str,
            _admin_password: &str,
            account: &str,
            operation: DbOperation,
        ) -> Result<Vec<String>, DbAccountError> {
            if self.fail_on == Some(operation) {
                return Err(DbAccountError::operation_failed(
                    operation,
                    self.detail.clone(),
                ));
            }
            Ok(grants_for(account))
        }
    }

    fn failure_detail() -> DbErrorDetail {
        DbErrorDetail {
            category: "mysql_server",
            sqlstate: Some("42000".into()),
            code: Some(1064),
        }
    }

    #[test]
    fn each_failed_operation_has_its_own_stable_token() {
        let cases = [
            (DbOperation::Connect, "db_connection_failed"),
            (DbOperation::CreateDatabase, "db_create_database_failed"),
            (
                DbOperation::CreateAppAccount,
                "db_create_app_account_failed",
            ),
            (
                DbOperation::CreateProbeAccount,
                "db_create_probe_account_failed",
            ),
            (
                DbOperation::CreateShutdownAccount,
                "db_create_shutdown_account_failed",
            ),
            (DbOperation::GrantAppPrivileges, "db_grant_app_failed"),
            (DbOperation::GrantProbePrivileges, "db_grant_probe_failed"),
            (
                DbOperation::GrantShutdownPrivileges,
                "db_grant_shutdown_failed",
            ),
            (DbOperation::VerifyAppGrants, "db_verify_app_failed"),
            (DbOperation::VerifyProbeGrants, "db_verify_probe_failed"),
            (
                DbOperation::VerifyShutdownGrants,
                "db_verify_shutdown_failed",
            ),
        ];
        for (operation, token) in cases {
            let executor = StageFailureExecutor {
                fail_on: Some(operation),
                detail: failure_detail(),
            };
            let error = provision_accounts(
                &identity(3308),
                "root",
                "applymate_app",
                "applymate",
                &creds(),
                &executor,
            )
            .unwrap_err();
            assert_eq!(error.code(), token, "wrong token for {:?}", operation);
            assert_eq!(error.operation_id(), operation.id());
            let rendered = format!("{:?} {}", error, error.diagnostic());
            assert!(!rendered.contains("protected-app-secret"));
            assert!(!rendered.contains("protected-admin"));
            assert!(rendered.contains("sqlstate=42000"));
            assert!(rendered.contains("code=1064"));
        }
    }

    #[test]
    fn current_generic_failure_is_now_attributed_to_precise_operation() {
        // Reproduces the previous collapse: an application-account creation
        // failure. The new diagnostic must identify that exact operation.
        let executor = StageFailureExecutor {
            fail_on: Some(DbOperation::CreateAppAccount),
            detail: DbErrorDetail::unavailable("unclassified"),
        };
        let error = provision_accounts(
            &identity(3308),
            "root",
            "applymate_app",
            "applymate",
            &creds(),
            &executor,
        )
        .unwrap_err();
        assert_eq!(error.code(), "db_create_app_account_failed");
        assert_eq!(error.operation_id(), "create_app_account");
        assert!(error.diagnostic().contains("sqlstate=unavailable"));
        assert!(error.diagnostic().contains("code=unavailable"));
    }

    #[test]
    fn driver_metadata_is_extracted_without_raw_messages() {
        let error = mysql::Error::MySqlError(mysql::MySqlError {
            state: "42000".to_string(),
            message: "SECRET SQL TEXT with password".to_string(),
            code: 1064,
        });
        let detail = detail_from_driver_error(&error);
        assert_eq!(detail.code, Some(1064));
        assert_eq!(detail.sqlstate.as_deref(), Some("42000"));
        assert!(!format!("{:?}", detail).contains("SECRET"));
        assert!(!detail.diagnostic().contains("SECRET"));

        let driver = mysql::Error::DriverError(mysql::DriverError::ConnectTimeout);
        let unavailable = detail_from_driver_error(&driver);
        assert_eq!(unavailable.code, None);
        assert_eq!(unavailable.sqlstate, None);
        assert!(unavailable.diagnostic().contains("unavailable"));
    }

    #[test]
    fn unexpected_response_and_mapping_failure_have_distinct_tokens() {
        let unexpected = DbAccountError::unexpected(DbOperation::CreateDatabase);
        assert_eq!(unexpected.code(), "db_unexpected_response");
        let mapping = DbAccountError::DriverMappingFailed {
            operation: DbOperation::CreateDatabase,
            detail: DbErrorDetail::unavailable("unclassified"),
        };
        assert_eq!(mapping.code(), "db_driver_mapping_failed");
        assert!(!format!("{:?}{:?}", unexpected, mapping).contains("password"));
    }

    #[test]
    fn combined_grant_line_with_password_is_not_skipped() {
        let shutdown = vec![
            "GRANT USAGE, SHUTDOWN ON *.* TO 'applymate_shutdown'@'127.0.0.1' IDENTIFIED BY PASSWORD '*HASH'".into(),
        ];
        assert!(verify_grants(
            "applymate_shutdown",
            &shutdown,
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyShutdownGrants
        )
        .is_ok());

        let app = vec![
            "GRANT USAGE, SELECT, INSERT ON `applymate`.* TO 'applymate_app'@'127.0.0.1' IDENTIFIED BY PASSWORD '*HASH'".into(),
        ];
        assert!(verify_grants(
            "applymate_app",
            &app,
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyAppGrants
        )
        .is_ok());

        let probe = vec![
            "GRANT SELECT ON *.* TO 'applymate_probe'@'127.0.0.1' IDENTIFIED BY PASSWORD '*HASH'"
                .into(),
        ];
        assert!(verify_grants(
            "applymate_probe",
            &probe,
            "applymate",
            "applymate_shutdown",
            DbOperation::VerifyProbeGrants
        )
        .is_err());
    }
}
