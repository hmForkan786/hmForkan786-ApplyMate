//! MariaDB readiness probe over a verified loopback TCP connection.
//!
//! The probe uses the approved synchronous `mysql 28.0.4` client. All I/O is
//! behind [`DbTransport`] so tests use synthetic evidence and never connect to
//! a database. Identity verification remains the responsibility of
//! `RegistryReadiness`; this probe runs only after a fresh `Verified` result.

use std::time::{Duration, Instant};

use mysql::prelude::Queryable;
use mysql::{Conn, OptsBuilder};

use crate::db_secret_provider::{DbProbeSecret, DbSecretProvider};
use crate::port_alloc::ServiceRole;
use crate::readiness::{HealthEvidence, HealthProbe};

/// Numeric loopback host only. No DNS or hostname resolution is permitted.
pub const LOOPBACK_HOST: &str = "127.0.0.1";
pub const CONNECT_TIMEOUT_MS: u64 = 2_000;
pub const READ_TIMEOUT_MS: u64 = 2_000;
pub const WRITE_TIMEOUT_MS: u64 = 2_000;
/// Post-probe fail-closed budget. This is NOT a hard execution bound: the
/// mysql client has no preemptive query cancellation API. The effective bound
/// is the sum of the bounded connect/read/write phases plus this post-check.
/// Future process-control code must never treat this as a deadline guarantee.
pub const OVERALL_BUDGET_MS: u64 = 5_000;

/// Fixed, non-sensitive transport failure classifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbTransportError {
    ConnectFailed,
    AuthFailed,
    SelectOneFailed,
    DatabaseQueryFailed,
    ServerQueryFailed,
    GrantQueryFailed,
    QueryFailed,
    ConnectTimeout,
    ReadTimeout,
    WriteTimeout,
    OverallDeadline,
}

/// Sanitised probe observations. No raw driver message or grant text appears
/// in `Debug` output; grants are reduced to a verified boolean by the probe.
#[derive(Clone, PartialEq, Eq)]
pub struct DbProbeResponse {
    pub one: i64,
    pub database: String,
    pub server_identity: String,
    pub grants: Vec<String>,
}

impl std::fmt::Debug for DbProbeResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DbProbeResponse")
            .field("one", &self.one)
            .field("database", &"<redacted>")
            .field("server_identity", &"<redacted>")
            .field("grants", &"<redacted>")
            .finish()
    }
}

/// Immutable connection policy passed to a transport. The password is kept
/// private and is never present in `Debug` output.
#[derive(Clone, PartialEq, Eq)]
pub struct DbConnectionConfig {
    host: String,
    port: u16,
    username: String,
    password: String,
    database: String,
    expected_server_identity: String,
    connect_timeout_ms: u64,
    read_timeout_ms: u64,
    write_timeout_ms: u64,
    prefer_socket: bool,
    socket_path: Option<String>,
    parameterized_queries: bool,
}

impl std::fmt::Debug for DbConnectionConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DbConnectionConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &"<redacted>")
            .field("password", &"<redacted>")
            .field("connect_timeout_ms", &self.connect_timeout_ms)
            .field("read_timeout_ms", &self.read_timeout_ms)
            .field("write_timeout_ms", &self.write_timeout_ms)
            .field("prefer_socket", &self.prefer_socket)
            .field("socket_path", &"<redacted>")
            .field("parameterized_queries", &self.parameterized_queries)
            .finish()
    }
}

impl DbConnectionConfig {
    /// Builds a TCP-only configuration from a validated secret and the exact
    /// port supplied by the verified identity evidence.
    pub fn from_secret(secret: DbProbeSecret, port: u16) -> Self {
        Self {
            host: LOOPBACK_HOST.to_string(),
            port,
            username: secret.username().to_string(),
            password: secret.password().to_string(),
            database: secret.database().to_string(),
            expected_server_identity: secret.expected_server_identity().to_string(),
            connect_timeout_ms: CONNECT_TIMEOUT_MS,
            read_timeout_ms: READ_TIMEOUT_MS,
            write_timeout_ms: WRITE_TIMEOUT_MS,
            // Always disabled: no socket or Windows named-pipe fallback.
            prefer_socket: false,
            socket_path: None,
            parameterized_queries: true,
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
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

    pub fn connect_timeout_ms(&self) -> u64 {
        self.connect_timeout_ms
    }

    pub fn read_timeout_ms(&self) -> u64 {
        self.read_timeout_ms
    }

    pub fn write_timeout_ms(&self) -> u64 {
        self.write_timeout_ms
    }

    pub fn prefer_socket(&self) -> bool {
        self.prefer_socket
    }

    pub fn socket_path(&self) -> Option<&str> {
        self.socket_path.as_deref()
    }

    pub fn parameterized_queries(&self) -> bool {
        self.parameterized_queries
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }
}

/// Mockable database transport seam.
pub trait DbTransport {
    fn probe(&self, config: &DbConnectionConfig) -> Result<DbProbeResponse, DbTransportError>;
}

/// Production transport using the pinned `mysql` crate, synchronously.
#[derive(Debug, Default, Clone, Copy)]
pub struct MysqlDbTransport;

fn classify_error(error: mysql::Error) -> DbTransportError {
    match error {
        mysql::Error::DriverError(mysql::DriverError::ConnectTimeout)
        | mysql::Error::DriverError(mysql::DriverError::Timeout) => {
            DbTransportError::ConnectTimeout
        }
        mysql::Error::IoError(ref io_error) if io_error.kind() == std::io::ErrorKind::TimedOut => {
            DbTransportError::ReadTimeout
        }
        mysql::Error::MySqlError(ref sql_error) if sql_error.code == 1045 => {
            DbTransportError::AuthFailed
        }
        error if error.is_connectivity_error() => DbTransportError::ConnectFailed,
        _ => DbTransportError::QueryFailed,
    }
}

impl DbTransport for MysqlDbTransport {
    fn probe(&self, config: &DbConnectionConfig) -> Result<DbProbeResponse, DbTransportError> {
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(config.host().to_string()))
            .tcp_port(config.port())
            .user(Some(config.username().to_string()))
            .pass(Some(config.password().to_string()))
            // Do not select a database: the probe account has USAGE on *.* only
            // and may not have access to a specific database. SELECT DATABASE()
            // returns NULL (handled as empty string) in that case.
            .db_name(None::<String>)
            .prefer_socket(config.prefer_socket())
            .socket(config.socket_path().map(str::to_string))
            .tcp_connect_timeout(Some(Duration::from_millis(config.connect_timeout_ms())))
            .read_timeout(Some(Duration::from_millis(config.read_timeout_ms())))
            .write_timeout(Some(Duration::from_millis(config.write_timeout_ms())));

        let mut connection = Conn::new(options).map_err(classify_error)?;
        // Parameterized query: no SQL is built from external values.
        let one: i64 = connection
            .exec_first("SELECT ?", (1_i64,))
            .map_err(classify_error)?
            .ok_or(DbTransportError::SelectOneFailed)?;
        let database: String = connection
            .exec_first("SELECT IFNULL(DATABASE(), '')", ())
            .map_err(classify_error)?
            .unwrap_or_default();
        let server_identity: String = connection
            .exec_first("SELECT VERSION()", ())
            .map_err(classify_error)?
            .ok_or(DbTransportError::ServerQueryFailed)?;
        // Fixed SQL with no external input. The raw rows are never logged or
        // returned to IPC; the probe reduces them to a fixed classification.
        let grants: Vec<String> = connection
            .query_map("SHOW GRANTS FOR CURRENT_USER()", |row| {
                mysql::from_row::<String>(row)
            })
            .map_err(classify_error)?;

        Ok(DbProbeResponse {
            one,
            database,
            server_identity,
            grants,
        })
    }
}

/// Readiness probe for the MariaDB role only.
pub struct DbHealthProbe<T: DbTransport, S: DbSecretProvider> {
    transport: T,
    secrets: S,
}

impl<T: DbTransport, S: DbSecretProvider> DbHealthProbe<T, S> {
    pub fn new(transport: T, secrets: S) -> Self {
        Self { transport, secrets }
    }

    /// Test-only override for the overall budget, used to prove fail-closed
    /// deadline handling without sleeping in the test suite.
    #[cfg(test)]
    pub fn probe_with_budget(&self, port: u16, budget_ms: u64) -> HealthEvidence {
        self.probe_mariadb_with_budget(port, budget_ms)
    }

    fn probe_mariadb(&self, port: u16) -> HealthEvidence {
        self.probe_mariadb_with_budget(port, OVERALL_BUDGET_MS)
    }

    fn probe_mariadb_with_budget(&self, port: u16, budget_ms: u64) -> HealthEvidence {
        let secret = match self.secrets.db_probe_secret() {
            Some(secret) => secret,
            None => return HealthEvidence::Unhealthy("db_secret_unavailable".to_string()),
        };
        let config = DbConnectionConfig::from_secret(secret, port);
        let started = Instant::now();
        let response = match self.transport.probe(&config) {
            Ok(response) => response,
            Err(error) => {
                return HealthEvidence::Unhealthy(classification_token(error).to_string())
            }
        };
        if started.elapsed() > Duration::from_millis(budget_ms) {
            return HealthEvidence::Unhealthy("db_timeout".to_string());
        }
        let expected_database = config.database().to_string();
        let expected_identity = config.expected_server_identity().to_string();
        if response.one != 1 {
            return HealthEvidence::Unhealthy("db_query_failed".to_string());
        }
        if !response.database.is_empty() && response.database != expected_database {
            return HealthEvidence::Unhealthy("db_identity_mismatch".to_string());
        }
        if !response
            .server_identity
            .starts_with(expected_identity.as_str())
        {
            return HealthEvidence::Unhealthy("db_identity_mismatch".to_string());
        }
        if !verify_grants(&response.grants, config.username()) {
            return HealthEvidence::Unhealthy("db_privilege_mismatch".to_string());
        }
        HealthEvidence::Healthy
    }
}

/// Strict minimum-privilege grant verification.
///
/// The probe only runs `SELECT ?`, `SELECT DATABASE()`, `SELECT VERSION()` and
/// `SHOW GRANTS FOR CURRENT_USER()`. None of these read application tables, so
/// the only accepted output is exactly one row:
///
///   `GRANT USAGE ON *.* TO '<expected_user>'@'<host>'`
///
/// Backtick-quoted account identifiers are accepted as well; both components
/// must use the same quoting style.
///
/// USAGE grants no privileges. Every other grant — database/table/column
/// SELECT, global privileges, write/schema/admin/replication privileges,
/// GRANT OPTION, duplicate or additional rows, and malformed syntax — fails
/// closed. Raw grant text is never returned or logged.
fn verify_grants(grants: &[String], expected_username: &str) -> bool {
    if grants.len() != 1 {
        return false;
    }
    let grant = &grants[0];
    let upper = grant.to_ascii_uppercase();
    // MariaDB may append `IDENTIFIED BY PASSWORD ...` to the same GRANT
    // line. Strip only that suffix before privilege checks.
    let stripped = if let Some(position) = upper.find("IDENTIFIED BY PASSWORD") {
        grant[..position].trim_end()
    } else {
        grant.as_str()
    };
    let upper_stripped = stripped.to_ascii_uppercase();
    if upper_stripped.contains("GRANT OPTION") || !upper_stripped.starts_with("GRANT ") {
        return false;
    }
    let Some(on_index) = upper_stripped.find(" ON ") else {
        return false;
    };
    let Some(to_index) = upper_stripped.find(" TO ") else {
        return false;
    };
    if to_index <= on_index {
        return false;
    }
    // Exact privilege and scope: no lists, parentheses, or database names.
    if &upper_stripped[6..on_index] != "USAGE" {
        return false;
    }
    if stripped[on_index + 4..to_index].trim() != "*.*" {
        return false;
    }
    validate_grantee(stripped[to_index + 4..].trim(), expected_username)
}

/// Finds the single `@` separator that is outside quoted account components.
/// Any other character outside quotes, or a second separator, is malformed.
fn split_grantee(grantee: &str) -> Option<(&str, &str)> {
    let bytes = grantee.as_bytes();
    let mut quote: Option<u8> = None;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if active == b'\'' && byte == b'\\' {
                index += 2; // skip escaped character inside a string literal
                continue;
            }
            if byte == active {
                if index + 1 < bytes.len() && bytes[index + 1] == active {
                    index += 2; // doubled quote escape
                    continue;
                }
                quote = None;
            }
        } else if byte == b'\'' || byte == b'`' {
            quote = Some(byte);
        } else if byte == b'@' {
            return Some((&grantee[..index], &grantee[index + 1..]));
        } else {
            return None;
        }
        index += 1;
    }
    None
}

/// Parses one strictly quoted account component. Supported quoting:
///
/// - single quotes with doubled-quote or backslash escapes
/// - backticks with doubled-backtick escapes
///
/// Returns the decoded value and any unconsumed trailing text.
fn parse_account_component(input: &str, quote: u8) -> Option<(String, &str)> {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&quote) {
        return None;
    }
    let mut decoded = String::new();
    let mut index = 1usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == quote {
            if index + 1 < bytes.len() && bytes[index + 1] == quote {
                decoded.push(quote as char);
                index += 2;
                continue;
            }
            if decoded.is_empty() {
                return None;
            }
            return Some((decoded, &input[index + 1..]));
        }
        if quote == b'\'' && byte == b'\\' {
            let escaped = *bytes.get(index + 1)?;
            match escaped {
                b'\'' => decoded.push('\''),
                b'\\' => decoded.push('\\'),
                b'"' => decoded.push('"'),
                _ => return None,
            }
            index += 2;
            continue;
        }
        // Only printable ASCII is accepted; our configured account policy is
        // ASCII and anything else fails closed.
        if !(0x20..=0x7e).contains(&byte) {
            return None;
        }
        decoded.push(byte as char);
        index += 1;
    }
    None // unterminated quote
}

/// Validates MariaDB account identifiers as emitted by SHOW GRANTS.
/// Both single-quoted strings and backtick-quoted identifiers are supported.
/// Both components must use the same quote style, be non-empty, decode without
/// malformed escapes, consume their entire component, and the decoded user
/// must exactly match the configured probe username. Hosts allow conservative
/// hostname/IP/wildcard characters (MariaDB also permits `/` in netmasks).
fn validate_grantee(grantee: &str, expected_username: &str) -> bool {
    let parse = || -> Option<()> {
        let (user_part, host_part) = split_grantee(grantee)?;
        let quote = *user_part.as_bytes().first()?;
        if quote != b'\'' && quote != b'`' {
            return None;
        }
        if host_part.as_bytes().first() != Some(&quote) {
            return None; // mixed or mismatched quoting
        }
        let (user, user_rest) = parse_account_component(user_part, quote)?;
        if !user_rest.is_empty() {
            return None;
        }
        let (host, host_rest) = parse_account_component(host_part, quote)?;
        if !host_rest.is_empty() {
            return None; // trailing SQL clause
        }
        if user.is_empty() || host.is_empty() || user != expected_username {
            return None;
        }
        if !host.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '.' | '_' | '-' | '%' | ':' | '/')
        }) {
            return None;
        }
        Some(())
    };
    parse().is_some()
}

fn classification_token(error: DbTransportError) -> &'static str {
    match error {
        DbTransportError::ConnectFailed => "db_connect_failed",
        DbTransportError::AuthFailed => "db_auth_failed",
        DbTransportError::SelectOneFailed
        | DbTransportError::DatabaseQueryFailed
        | DbTransportError::QueryFailed => "db_query_failed",
        DbTransportError::ServerQueryFailed => "db_identity_mismatch",
        DbTransportError::GrantQueryFailed => "db_privilege_mismatch",
        DbTransportError::ConnectTimeout
        | DbTransportError::ReadTimeout
        | DbTransportError::WriteTimeout
        | DbTransportError::OverallDeadline => "db_timeout",
    }
}

impl<T: DbTransport, S: DbSecretProvider> HealthProbe for DbHealthProbe<T, S> {
    fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence {
        if role != ServiceRole::MariaDb {
            return HealthEvidence::Unhealthy("db_probe_wrong_role".to_string());
        }
        self.probe_mariadb(port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db_secret_provider::{DbProbeSecret, NoDbSecrets};
    use crate::identity::{ProcessIdentity, ServiceRole as IdentityRole, IDENTITY_SCHEMA_VERSION};
    use crate::inspect::{InspectionError, LiveIdentity};
    use crate::lifecycle::LifecycleState;
    use crate::orchestration::{Orchestrator, Readiness, StartupReadiness, VerificationClass};
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::{ListenerInspector, ProcessRegistry};
    use crate::readiness::RegistryReadiness;
    use crate::startup_plan::PlanManager;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::{Arc, Mutex};

    const PASSWORD: &str = "probe-secret-91ac";
    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\mariadb\bin\mysqld.exe";
    const START: u64 = 134_000_000_000_000_000;
    const HASH: &str = "abababababababababababababababababababababababababababababababab";

    fn valid_secret() -> DbProbeSecret {
        DbProbeSecret::new("applymate_probe", PASSWORD, "applymate", "10.11")
            .expect("valid probe secret")
    }

    fn valid_grants() -> Vec<String> {
        vec!["GRANT USAGE ON *.* TO `applymate_probe`@`localhost`".to_string()]
    }

    fn valid_response() -> DbProbeResponse {
        DbProbeResponse {
            one: 1,
            database: "applymate".to_string(),
            server_identity: "10.11".to_string(),
            grants: valid_grants(),
        }
    }

    #[derive(Clone)]
    struct MockDbTransport {
        result: Result<DbProbeResponse, DbTransportError>,
        calls: Arc<Mutex<Vec<DbConnectionConfig>>>,
    }

    impl DbTransport for MockDbTransport {
        fn probe(&self, config: &DbConnectionConfig) -> Result<DbProbeResponse, DbTransportError> {
            self.calls.lock().expect("calls").push(config.clone());
            self.result.clone()
        }
    }

    struct StaticSecrets {
        secret: Option<DbProbeSecret>,
    }

    impl DbSecretProvider for StaticSecrets {
        fn db_probe_secret(&self) -> Option<DbProbeSecret> {
            self.secret.clone()
        }
    }

    struct LocalPortInspector {
        occupied: Vec<u16>,
    }

    impl ListenerInspector for LocalPortInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            if self.occupied.contains(&port) {
                Ok(vec![ListenerInfo {
                    port,
                    address: IpAddr::V4(Ipv4Addr::LOCALHOST),
                    owning_pid: 55,
                }])
            } else {
                Ok(vec![])
            }
        }
    }

    struct ProcessInspector {
        live_pid: Option<u32>,
    }

    impl crate::process_registry::ProcessInspector for ProcessInspector {
        fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
            match self.live_pid {
                Some(observed) => Ok(LiveIdentity {
                    pid: observed,
                    executable_path: PATH.to_string(),
                    start_filetime: START,
                    command_line_hash: HASH.to_string(),
                    parent_pid: 1,
                }),
                None => {
                    let _ = pid;
                    Err(InspectionError::NotFound)
                }
            }
        }
    }

    fn identity() -> ProcessIdentity {
        ProcessIdentity {
            schema_version: IDENTITY_SCHEMA_VERSION,
            pid: 55,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            role: IdentityRole::MariaDbServer,
            expected_port: Some(3307),
            parent_pid: 1,
            observed_unix_ms: 42,
        }
    }

    type TestReadiness = RegistryReadiness<
        ProcessInspector,
        LocalPortInspector,
        DbHealthProbe<MockDbTransport, StaticSecrets>,
    >;

    fn fixture(
        registered: bool,
        live_pid: Option<u32>,
        listener_pid: u16,
        secret: Option<DbProbeSecret>,
        result: Result<DbProbeResponse, DbTransportError>,
    ) -> (TestReadiness, Arc<Mutex<Vec<DbConnectionConfig>>>) {
        let registry = Arc::new(ProcessRegistry::new(
            ProcessInspector { live_pid },
            LocalPortInspector {
                occupied: if listener_pid == 0 {
                    vec![]
                } else {
                    vec![3307]
                },
            },
        ));
        if registered {
            registry.register(identity()).expect("register mariadb");
        }
        let calls = Arc::new(Mutex::new(Vec::new()));
        let adapter = RegistryReadiness::new(
            registry,
            DbHealthProbe::new(
                MockDbTransport {
                    result,
                    calls: Arc::clone(&calls),
                },
                StaticSecrets { secret },
            ),
        );
        (adapter, calls)
    }

    fn ok_fixture() -> (TestReadiness, Arc<Mutex<Vec<DbConnectionConfig>>>) {
        fixture(
            true,
            Some(55),
            55,
            Some(valid_secret()),
            Ok(valid_response()),
        )
    }

    #[test]
    fn valid_identity_and_successful_probe_produce_readiness() {
        let (adapter, calls) = ok_fixture();
        assert_eq!(adapter.probe(ServiceRole::MariaDb, 3307), Readiness::Ready);
        assert_eq!(calls.lock().expect("calls").len(), 1);
    }

    #[test]
    fn missing_process_identity_prevents_probe() {
        let (adapter, calls) = fixture(
            false,
            Some(55),
            55,
            Some(valid_secret()),
            Ok(valid_response()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::MariaDb, 3307),
            Readiness::Failed(_)
        ));
        assert!(calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn pid_reuse_prevents_readiness() {
        let (adapter, _) = fixture(
            true,
            Some(999),
            55,
            Some(valid_secret()),
            Ok(valid_response()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::MariaDb, 3307),
            Readiness::Failed(_)
        ));
    }

    #[test]
    fn listener_ownership_mismatch_prevents_readiness() {
        let (adapter, _) = fixture(
            true,
            Some(55),
            0,
            Some(valid_secret()),
            Ok(valid_response()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::MariaDb, 3307),
            Readiness::Failed(_)
        ));
    }

    #[test]
    fn missing_credentials_fail_closed() {
        let (adapter, calls) = fixture(true, Some(55), 55, None, Ok(valid_response()));
        assert!(matches!(
            adapter.probe(ServiceRole::MariaDb, 3307),
            Readiness::Failed(_)
        ));
        assert!(calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn secret_validation_rejects_weak_or_application_accounts() {
        assert!(DbProbeSecret::new("applymate_probe", "", "db", "id").is_err());
        assert!(DbProbeSecret::new("root", "pw", "db", "id").is_err());
        assert!(DbProbeSecret::new("laravel", "pw", "db", "id").is_err());
    }

    #[test]
    fn no_db_secrets_fails_closed_without_transport_call() {
        let probe = DbHealthProbe::new(
            MockDbTransport {
                result: Ok(valid_response()),
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            NoDbSecrets,
        );
        assert_eq!(
            probe.probe(ServiceRole::MariaDb, 3307),
            HealthEvidence::Unhealthy("db_secret_unavailable".to_string())
        );
    }

    fn direct_evidence(
        result: Result<DbProbeResponse, DbTransportError>,
        secret: Option<DbProbeSecret>,
    ) -> HealthEvidence {
        DbHealthProbe::new(
            MockDbTransport {
                result,
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            StaticSecrets { secret },
        )
        .probe(ServiceRole::MariaDb, 3307)
    }

    #[test]
    fn authentication_failure_is_classified_without_driver_detail() {
        let evidence = direct_evidence(Err(DbTransportError::AuthFailed), Some(valid_secret()));
        assert_eq!(evidence, HealthEvidence::Unhealthy("db_auth_failed".into()));
        assert!(!format!("{:?}", evidence).contains(PASSWORD));
    }

    #[test]
    fn connection_failure_is_classified() {
        let evidence = direct_evidence(Err(DbTransportError::ConnectFailed), Some(valid_secret()));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_connect_failed".into())
        );
    }

    #[test]
    fn select_one_failure_is_classified() {
        let evidence =
            direct_evidence(Err(DbTransportError::SelectOneFailed), Some(valid_secret()));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_query_failed".into())
        );
    }

    #[test]
    fn database_identity_query_failure_is_classified() {
        let evidence = direct_evidence(
            Err(DbTransportError::DatabaseQueryFailed),
            Some(valid_secret()),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_query_failed".into())
        );
    }

    #[test]
    fn database_identity_mismatch_is_classified() {
        let mut response = valid_response();
        response.database = "other_db".to_string();
        let evidence = direct_evidence(Ok(response), Some(valid_secret()));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_identity_mismatch".into())
        );
    }

    #[test]
    fn server_identity_mismatch_is_classified() {
        let mut response = valid_response();
        response.server_identity = "11.4".to_string();
        let evidence = direct_evidence(Ok(response), Some(valid_secret()));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_identity_mismatch".into())
        );
    }

    #[test]
    fn server_identity_query_failure_is_classified() {
        let evidence = direct_evidence(
            Err(DbTransportError::ServerQueryFailed),
            Some(valid_secret()),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_identity_mismatch".into())
        );
    }

    #[test]
    fn connect_timeout_is_classified() {
        let evidence = direct_evidence(Err(DbTransportError::ConnectTimeout), Some(valid_secret()));
        assert_eq!(evidence, HealthEvidence::Unhealthy("db_timeout".into()));
    }

    #[test]
    fn read_timeout_is_classified() {
        let evidence = direct_evidence(Err(DbTransportError::ReadTimeout), Some(valid_secret()));
        assert_eq!(evidence, HealthEvidence::Unhealthy("db_timeout".into()));
    }

    #[test]
    fn write_timeout_is_classified() {
        let evidence = direct_evidence(Err(DbTransportError::WriteTimeout), Some(valid_secret()));
        assert_eq!(evidence, HealthEvidence::Unhealthy("db_timeout".into()));
    }

    #[test]
    fn overall_deadline_is_enforced_fail_closed() {
        let probe = DbHealthProbe::new(
            MockDbTransport {
                result: Ok(valid_response()),
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            StaticSecrets {
                secret: Some(valid_secret()),
            },
        );
        assert_eq!(
            probe.probe_with_budget(3307, 0),
            HealthEvidence::Unhealthy("db_timeout".to_string())
        );
    }

    #[test]
    fn tcp_only_settings_are_enforced_in_connection_config() {
        let (adapter, calls) = ok_fixture();
        assert_eq!(adapter.probe(ServiceRole::MariaDb, 3307), Readiness::Ready);
        let configs = calls.lock().expect("calls");
        assert_eq!(configs.len(), 1);
        let config = &configs[0];
        assert_eq!(config.host(), "127.0.0.1");
        assert_eq!(config.port(), 3307);
        assert!(!config.prefer_socket());
        assert!(config.socket_path().is_none());
        assert!(config.parameterized_queries());
        assert_eq!(config.connect_timeout_ms(), 2_000);
        assert_eq!(config.read_timeout_ms(), 2_000);
        assert_eq!(config.write_timeout_ms(), 2_000);
    }

    #[test]
    fn named_pipe_and_socket_fallback_are_disabled() {
        let (adapter, calls) = ok_fixture();
        let _ = adapter.probe(ServiceRole::MariaDb, 3307);
        let configs = calls.lock().expect("calls");
        assert!(configs.iter().all(|config| !config.prefer_socket()));
        assert!(configs.iter().all(|config| config.socket_path().is_none()));
    }

    #[test]
    fn exact_loopback_host_and_verified_port_are_used() {
        let (adapter, calls) = ok_fixture();
        let _ = adapter.probe(ServiceRole::MariaDb, 3307);
        let configs = calls.lock().expect("calls");
        assert!(configs.iter().all(|config| config.host() == LOOPBACK_HOST));
        assert!(configs.iter().all(|config| config.port() == 3307));
    }

    #[test]
    fn parameterized_queries_are_enabled() {
        let (adapter, calls) = ok_fixture();
        let _ = adapter.probe(ServiceRole::MariaDb, 3307);
        assert!(calls
            .lock()
            .expect("calls")
            .iter()
            .all(|config| config.parameterized_queries()));
    }

    #[test]
    fn credentials_are_absent_from_logs_and_errors() {
        let (config, evidence) = {
            let secret = valid_secret();
            let config = DbConnectionConfig::from_secret(secret, 3307);
            let evidence = direct_evidence(Err(DbTransportError::AuthFailed), Some(valid_secret()));
            (config, evidence)
        };
        assert!(!format!("{:?}", config).contains(PASSWORD));
        assert!(!format!("{:?}", evidence).contains(PASSWORD));
        assert!(!config.username().contains(PASSWORD));
    }

    #[test]
    fn failed_probe_never_produces_healthy_evidence() {
        for error in [
            DbTransportError::ConnectFailed,
            DbTransportError::AuthFailed,
            DbTransportError::SelectOneFailed,
            DbTransportError::DatabaseQueryFailed,
            DbTransportError::ServerQueryFailed,
            DbTransportError::GrantQueryFailed,
            DbTransportError::ConnectTimeout,
            DbTransportError::ReadTimeout,
            DbTransportError::WriteTimeout,
            DbTransportError::OverallDeadline,
        ] {
            let evidence = direct_evidence(Err(error), Some(valid_secret()));
            assert!(matches!(evidence, HealthEvidence::Unhealthy(_)));
        }
    }

    #[test]
    fn mariadb_readiness_alone_cannot_produce_overall_ready() {
        let (adapter, _) = ok_fixture();
        let report = adapter.report(None);
        assert_eq!(report.services.len(), 3);
        let mariadb = report
            .services
            .iter()
            .find(|entry| entry.role == ServiceRole::MariaDb)
            .expect("mariadb");
        assert!(mariadb.ready);
        assert_eq!(mariadb.verification, VerificationClass::Verified);
        assert!(report
            .services
            .iter()
            .any(|entry| entry.role == ServiceRole::Laravel && !entry.ready));
        assert!(report
            .services
            .iter()
            .any(|entry| entry.role == ServiceRole::PythonWorker && !entry.ready));
        assert!(!report.services.iter().all(|entry| entry.ready));
    }

    #[test]
    fn probe_never_mutates_lifecycle_or_registry_state() {
        let (adapter, _) = ok_fixture();
        let orchestrator = Orchestrator::new(PlanManager::system(), adapter);
        let before = orchestrator.status_snapshot();
        let _ = direct_evidence(Ok(valid_response()), Some(valid_secret()));
        let after = orchestrator.status_snapshot();
        assert_eq!(before, after);
        assert_eq!(before.state, LifecycleState::Stopped);
        assert!(!before.cleanup_pending);
    }

    fn evidence_with_grants(grants: Vec<String>) -> HealthEvidence {
        evidence_with_grants_and_secret(grants, valid_secret())
    }

    fn evidence_with_grants_and_secret(
        grants: Vec<String>,
        secret: DbProbeSecret,
    ) -> HealthEvidence {
        let mut response = valid_response();
        response.grants = grants;
        response.database = secret.database().to_string();
        response.server_identity = secret.expected_server_identity().to_string();
        direct_evidence(Ok(response), Some(secret))
    }

    fn grant_with(privileges: &str, target: &str) -> String {
        format!(
            "GRANT {} ON {} TO `applymate_probe`@`localhost`",
            privileges, target
        )
    }

    #[test]
    fn exactly_permitted_read_only_grants_are_accepted() {
        assert!(verify_grants(&valid_grants(), "applymate_probe"));
        assert_eq!(
            evidence_with_grants(valid_grants()),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn global_privilege_is_rejected() {
        let grants = vec![grant_with("SELECT", "*.*")];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn write_privileges_are_rejected() {
        for privilege in ["INSERT", "UPDATE", "DELETE", "SELECT, INSERT"] {
            let grants = vec![grant_with(privilege, "`applymate`.*")];
            assert_eq!(
                evidence_with_grants(grants),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn schema_privileges_are_rejected() {
        for privilege in ["CREATE", "ALTER", "DROP", "ALL PRIVILEGES"] {
            let grants = vec![grant_with(privilege, "`applymate`.*")];
            assert_eq!(
                evidence_with_grants(grants),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn grant_option_is_rejected() {
        let grants = vec![format!(
            "{} WITH GRANT OPTION",
            grant_with("SELECT", "`applymate`.*")
        )];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn administrative_privileges_are_rejected() {
        for privilege in [
            "PROCESS",
            "RELOAD",
            "SHUTDOWN",
            "SUPER",
            "FILE",
            "LOCK TABLES",
            "REPLICATION SLAVE",
        ] {
            let grants = vec![grant_with(privilege, "*.*")];
            assert_eq!(
                evidence_with_grants(grants),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn unexpected_database_and_table_grants_are_rejected() {
        let grants = vec![grant_with("SELECT", "`other_db`.*")];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
        let grants = vec![grant_with("SELECT", "`applymate`.`jobs`")];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
        let grants = vec![grant_with("SELECT", "`applymate` (`id`)")];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn malformed_grant_output_is_rejected() {
        for grant in [
            String::new(),
            "SELECT ON *.* TO `u`@`h`".to_string(),
            "GRANT SELECT TO `u`@`h`".to_string(),
            "GRANT SELECT ON `applymate`.*".to_string(),
            "GRANT SELECT ON `applymate`.* TO ".to_string(),
            "GRANT USAGE ON `applymate`.* TO `applymate_probe`@`localhost`".to_string(),
            "GRANT USAGE, SELECT ON *.* TO `applymate_probe`@`localhost`".to_string(),
            "GRANT USAGE ON *.* TO ".to_string(),
        ] {
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn usage_plus_database_select_is_rejected() {
        let mut grants = valid_grants();
        grants.push(grant_with("SELECT", "`applymate`.*"));
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn multiple_and_duplicate_grant_rows_are_rejected() {
        let mut grants = valid_grants();
        grants.push(grant_with("USAGE", "*.*"));
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
        assert_eq!(
            evidence_with_grants(vec![
                grant_with("USAGE", "*.*"),
                grant_with("USAGE", "*.*"),
                grant_with("USAGE", "*.*"),
            ]),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn empty_grant_output_is_rejected() {
        assert_eq!(
            evidence_with_grants(vec![]),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn malformed_grantee_is_rejected() {
        for grantee in [
            "applymate_probe@localhost",
            "`applymate_probe`@localhost",
            "applymate_probe`@`localhost`",
            "`applymate_probe`@`local`host`",
            "`@`localhost`",
            "`applymate_probe`@``",
            "`other_user`@`localhost`",
            "`applymate_probe`@`localhost`@`extra`",
        ] {
            let grant = format!("GRANT USAGE ON *.* TO {}", grantee);
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn grant_option_on_usage_is_rejected() {
        let grant = format!("{} WITH GRANT OPTION", grant_with("USAGE", "*.*"));
        assert_eq!(
            evidence_with_grants(vec![grant]),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn grant_query_failure_is_classified_without_healthy_evidence() {
        let evidence = direct_evidence(
            Err(DbTransportError::GrantQueryFailed),
            Some(valid_secret()),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }

    #[test]
    fn raw_grant_output_is_never_exposed() {
        let grants = vec![
            "GRANT SUPER ON *.* TO `secret_user`@`localhost`".to_string(),
            "GRANT SELECT ON `private_db`.* TO `secret_user`@`localhost`".to_string(),
        ];
        let response = DbProbeResponse {
            one: 1,
            database: "applymate".to_string(),
            server_identity: "10.11".to_string(),
            grants,
        };
        let debug = format!("{:?}", response);
        assert!(!debug.contains("SUPER"));
        assert!(!debug.contains("secret_user"));
        assert!(!debug.contains("private_db"));
        let evidence = evidence_with_grants(vec![grant_with("SUPER", "*.*")]);
        assert!(!format!("{:?}", evidence).contains("SUPER"));
    }

    #[test]
    fn single_quoted_mariadb_account_output_is_accepted() {
        let grants = vec!["GRANT USAGE ON *.* TO 'applymate_probe'@'localhost'".to_string()];
        assert_eq!(evidence_with_grants(grants), HealthEvidence::Healthy);
    }

    #[test]
    fn escaped_single_quote_in_username_is_accepted() {
        let secret = DbProbeSecret::new("probe'user", "pw", "db", "id").expect("secret");
        let grants = vec!["GRANT USAGE ON *.* TO 'probe''user'@'localhost'".to_string()];
        assert_eq!(
            evidence_with_grants_and_secret(grants, secret),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn backslash_escaped_single_quote_is_accepted() {
        let secret = DbProbeSecret::new("probe'user", "pw", "db", "id").expect("secret");
        let grants = vec!["GRANT USAGE ON *.* TO 'probe\\'user'@'localhost'".to_string()];
        assert_eq!(
            evidence_with_grants_and_secret(grants, secret),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn doubled_backtick_in_username_is_accepted() {
        let secret = DbProbeSecret::new("probe`user", "pw", "db", "id").expect("secret");
        let grants = vec!["GRANT USAGE ON *.* TO `probe``user`@`localhost`".to_string()];
        assert_eq!(
            evidence_with_grants_and_secret(grants, secret),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn mixed_or_mismatched_quoting_is_rejected() {
        for grant in [
            "GRANT USAGE ON *.* TO 'applymate_probe`@`localhost`".to_string(),
            "GRANT USAGE ON *.* TO `applymate_probe'@'localhost'".to_string(),
            "GRANT USAGE ON *.* TO 'applymate_probe'@`localhost`".to_string(),
        ] {
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn unterminated_quote_is_rejected() {
        for grant in [
            "GRANT USAGE ON *.* TO 'applymate_probe@'localhost'".to_string(),
            "GRANT USAGE ON *.* TO `applymate_probe`@`localhost".to_string(),
            "GRANT USAGE ON *.* TO 'applymate_probe'@'localhost".to_string(),
        ] {
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn unexpected_trailing_clause_is_rejected() {
        for suffix in ["REQUIRE SSL", "WITH GRANT OPTION", "MAX_QUERIES_PER_HOUR 1"] {
            let grant = format!(
                "GRANT USAGE ON *.* TO 'applymate_probe'@'localhost' {}",
                suffix
            );
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn malformed_host_is_rejected() {
        for grant in [
            "GRANT USAGE ON *.* TO 'applymate_probe'@''".to_string(),
            "GRANT USAGE ON *.* TO 'applymate_probe'@'bad host'".to_string(),
            "GRANT USAGE ON *.* TO 'applymate_probe'@'bad;host'".to_string(),
            "GRANT USAGE ON *.* TO 'applymate_probe'@'bad
host'"
                .to_string(),
        ] {
            assert_eq!(
                evidence_with_grants(vec![grant]),
                HealthEvidence::Unhealthy("db_privilege_mismatch".into())
            );
        }
    }

    #[test]
    fn different_username_is_rejected() {
        let grants = vec!["GRANT USAGE ON *.* TO 'other_user'@'localhost'".to_string()];
        assert_eq!(
            evidence_with_grants(grants),
            HealthEvidence::Unhealthy("db_privilege_mismatch".into())
        );
    }
}
