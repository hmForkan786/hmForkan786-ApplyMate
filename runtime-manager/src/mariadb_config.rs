//! Stage 3C-5C: owner-local MariaDB configuration model and safe file handling.
//!
//! This module generates and validates only **non-secret** `my.ini` content.
//! No password ever enters a configuration file, argument, environment variable
//! or log. Credentials stay in the DPAPI-backed [`ProtectedDbSecrets`] provider
//! and are consumed by the readiness probe at connection time (never here).
//!
//! The configuration targets MariaDB 10.11 and binds exclusively to
//! `127.0.0.1` on the port reserved by the existing port allocator. Directives
//! are derived from verified local MariaDB 10.11 configuration files in this
//! environment and the application's verified database settings. No process is
//! started, no database is contacted, and no account is created.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::db_secret_provider::{DbSecretProvider, ProtectedDbSecrets};
use crate::install_layout::{is_path_within, InstallLayout};
use crate::port_alloc::ServiceRole;
use crate::preflight::{PreflightClassification, PreflightItem, PreflightStatus};
use crate::win;

/// Bind address required for every runtime service.
pub const BIND_ADDRESS: &str = "127.0.0.1";
/// Verified application charset (`backend/config/database.php`).
pub const CHARSET: &str = "utf8mb4";
/// Verified application collation (`backend/config/database.php`).
pub const COLLATION: &str = "utf8mb4_unicode_ci";
/// Verified storage engine for MariaDB 10.11.
pub const STORAGE_ENGINE: &str = "InnoDB";
/// Minimum reserved InnoDB buffer pool size (16 MiB).
pub const INNODB_BUFFER_POOL_SIZE: &str = "16M";
/// MariaDB major.minor target.
pub const MARIADB_TARGET: &str = "10.11";

/// Structured MariaDB configuration failure. Messages never contain secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MariaDbConfigError {
    /// Reserved port falls outside the approved MariaDB range.
    PortOutOfRange { port: u16 },
    /// A path escaped its approved user-data root.
    PathOutsideRoot { field: &'static str, path: String },
    /// A path is a reparse point (junction/symlink).
    ReparsePoint { path: String },
    /// Configuration is missing a required directive.
    MissingDirective { directive: &'static str },
    /// Configuration binds to something other than loopback.
    NonLoopbackBind { value: String },
    /// Configuration contains a secret-like directive/value.
    SecretLikeContent { field: &'static str },
    /// The existing configuration could not be read.
    ConfigUnreadable { path: String },
    /// Atomic replacement of the configuration failed.
    WriteFailed { reason: String },
}

impl fmt::Display for MariaDbConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PortOutOfRange { port } => write!(f, "port {} outside MariaDB range", port),
            Self::PathOutsideRoot { field, .. } => write!(f, "{} outside user-data root", field),
            Self::ReparsePoint { path } => write!(f, "reparse point rejected: {}", path),
            Self::MissingDirective { directive } => write!(f, "missing directive: {}", directive),
            Self::NonLoopbackBind { .. } => write!(f, "MariaDB bind address is not loopback"),
            Self::SecretLikeContent { field } => write!(f, "secret-like {} rejected", field),
            Self::ConfigUnreadable { .. } => write!(f, "existing configuration unreadable"),
            Self::WriteFailed { .. } => write!(f, "configuration write failed"),
        }
    }
}

impl std::error::Error for MariaDbConfigError {}

/// Non-secret inputs required to build a MariaDB configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MariaDbConfigInput {
    pub port: u16,
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
    pub error_log_path: PathBuf,
    pub pid_file_path: PathBuf,
    pub basedir: PathBuf,
}

/// A validated, non-secret MariaDB configuration model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MariaDbConfig {
    pub port: u16,
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
    pub error_log_path: PathBuf,
    pub pid_file_path: PathBuf,
    pub basedir: PathBuf,
    pub bind_address: String,
    pub charset: String,
    pub collation: String,
    pub storage_engine: String,
    pub innodb_buffer_pool_size: String,
}

/// Resolves the approved user-data paths for MariaDB from a validated layout.
pub fn paths_from_layout(layout: &InstallLayout) -> MariaDbConfigInput {
    let user_data = layout.user_data_root();
    let data_dir = match layout.mariadb_data_override() {
        Some(p) => p.to_path_buf(),
        None => user_data.join("database"),
    };
    let config_path = layout.mariadb_defaults_file();
    let (error_log_path, pid_file_path) = match layout.mariadb_data_override() {
        Some(p) => (p.join("mariadb-error.log"), p.join("mariadb.pid")),
        None => (
            user_data.join("mariadb").join("mariadb-error.log"),
            user_data.join("mariadb").join("mariadb.pid"),
        ),
    };
    let basedir = layout.mariadb_working_dir();
    MariaDbConfigInput {
        port: 0,
        data_dir,
        config_path,
        error_log_path,
        pid_file_path,
        basedir,
    }
}

/// Builds and validates a MariaDB configuration from allocator-owned inputs.
///
/// All generated paths must remain inside `layout`'s user-data root except
/// `basedir`, which must remain inside the install root.
pub fn build_config(
    layout: &InstallLayout,
    port: u16,
) -> Result<MariaDbConfig, MariaDbConfigError> {
    if !ServiceRole::MariaDb.port_range().contains(&port) {
        return Err(MariaDbConfigError::PortOutOfRange { port });
    }
    let mut input = paths_from_layout(layout);
    input.port = port;

    let user_data = layout.user_data_root();
    let install_root = layout.install_root();
    // When an override is active, the path may live outside user_data/install_root
    // but must still be within the approved isolated root (parent of install_root).
    let approved_root = install_root.parent().unwrap_or(install_root);
    for (field, path, is_override) in [
        (
            "data directory",
            &input.data_dir,
            layout.mariadb_data_override().is_some(),
        ),
        (
            "config path",
            &input.config_path,
            layout.mariadb_config_override().is_some(),
        ),
        (
            "error log",
            &input.error_log_path,
            layout.mariadb_data_override().is_some(),
        ),
        (
            "pid file",
            &input.pid_file_path,
            layout.mariadb_data_override().is_some(),
        ),
    ] {
        if is_override {
            if !is_path_within(approved_root, path) {
                return Err(MariaDbConfigError::PathOutsideRoot {
                    field,
                    path: path.to_string_lossy().into_owned(),
                });
            }
        } else if !is_path_within(user_data, path) {
            return Err(MariaDbConfigError::PathOutsideRoot {
                field,
                path: path.to_string_lossy().into_owned(),
            });
        }
        reject_reparse(path, field)?;
    }
    let basedir_override = layout.mariadb_runtime_override().is_some();
    if basedir_override {
        if !is_path_within(approved_root, &input.basedir) {
            return Err(MariaDbConfigError::PathOutsideRoot {
                field: "basedir",
                path: input.basedir.to_string_lossy().into_owned(),
            });
        }
    } else if !is_path_within(install_root, &input.basedir) {
        return Err(MariaDbConfigError::PathOutsideRoot {
            field: "basedir",
            path: input.basedir.to_string_lossy().into_owned(),
        });
    }

    Ok(MariaDbConfig {
        port: input.port,
        data_dir: input.data_dir,
        config_path: input.config_path,
        error_log_path: input.error_log_path,
        pid_file_path: input.pid_file_path,
        basedir: input.basedir,
        bind_address: BIND_ADDRESS.to_string(),
        charset: CHARSET.to_string(),
        collation: COLLATION.to_string(),
        storage_engine: STORAGE_ENGINE.to_string(),
        innodb_buffer_pool_size: INNODB_BUFFER_POOL_SIZE.to_string(),
    })
}

/// Renders non-secret `my.ini` content with stable directive ordering.
///
/// No password, token or URL is ever included. Windows paths use forward
/// slashes, matching verified local MariaDB 10.11 configuration files.
pub fn render(config: &MariaDbConfig) -> String {
    let mut out = String::from("[mysqld]\n");
    out.push_str(&format!("port={}\n", config.port));
    out.push_str(&format!("bind-address={}\n", config.bind_address));
    out.push_str(&format!("datadir={}\n", win_path(&config.data_dir)));
    out.push_str(&format!("basedir={}\n", win_path(&config.basedir)));
    out.push_str(&format!("character-set-server={}\n", config.charset));
    out.push_str(&format!("collation-server={}\n", config.collation));
    out.push_str(&format!(
        "default-storage-engine={}\n",
        config.storage_engine
    ));
    out.push_str(&format!(
        "innodb_buffer_pool_size={}\n",
        config.innodb_buffer_pool_size
    ));
    out.push_str(&format!("log-error={}\n", win_path(&config.error_log_path)));
    out.push_str(&format!("pid-file={}\n", win_path(&config.pid_file_path)));
    out.push_str("skip-name-resolve\n");
    out
}

/// Validates generated or existing `my.ini` content before it is used.
///
/// Checks loopback bind, approved charset/collation/engine, absence of
/// secret-like keys or values, and a bounded size. Path/ownership checks are
/// performed separately by [`build_config`] and the caller.
pub fn validate_content(text: &str) -> Result<(), MariaDbConfigError> {
    if text.len() > 64 * 1024 {
        return Err(MariaDbConfigError::WriteFailed {
            reason: "configuration too large".to_string(),
        });
    }
    let mut bind = None;
    let mut charset = None;
    let mut collation = None;
    let mut engine = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        let key = key.trim();
        let value = value.trim();
        if is_secret_like(key) {
            return Err(MariaDbConfigError::SecretLikeContent { field: "key" });
        }
        if is_secret_like(value) {
            return Err(MariaDbConfigError::SecretLikeContent { field: "value" });
        }
        match key {
            "bind-address" => bind = Some(value),
            "character-set-server" => charset = Some(value),
            "collation-server" => collation = Some(value),
            "default-storage-engine" => engine = Some(value),
            _ => {}
        }
    }
    match bind {
        Some(value) if value == BIND_ADDRESS => {}
        Some(value) => {
            return Err(MariaDbConfigError::NonLoopbackBind {
                value: value.to_string(),
            })
        }
        None => {
            return Err(MariaDbConfigError::MissingDirective {
                directive: "bind-address",
            })
        }
    }
    match charset {
        Some(value) if value == CHARSET => {}
        _ => {
            return Err(MariaDbConfigError::MissingDirective {
                directive: "character-set-server",
            })
        }
    }
    match collation {
        Some(value) if value == COLLATION => {}
        _ => {
            return Err(MariaDbConfigError::MissingDirective {
                directive: "collation-server",
            })
        }
    }
    match engine {
        Some(value) if value.eq_ignore_ascii_case(STORAGE_ENGINE) => {}
        _ => {
            return Err(MariaDbConfigError::MissingDirective {
                directive: "default-storage-engine",
            })
        }
    }
    Ok(())
}

/// Generates configuration text and validates it before returning.
pub fn generate(config: &MariaDbConfig) -> Result<String, MariaDbConfigError> {
    let text = render(config);
    validate_content(&text)?;
    Ok(text)
}

/// Result of preparing the non-secret MariaDB configuration and datadir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedConfigState {
    Created,
    ExistingValid,
}

impl GeneratedConfigState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::ExistingValid => "existing_valid",
        }
    }
}

/// Creates the authoritative `my.ini` and an empty datadir when absent, and
/// accepts an already-valid generated configuration without modifying it.
///
/// This is the narrow production write path used by automated first-run. It
/// never overwrites an existing file: a different valid configuration is a
/// conflict, and an invalid one is rejected by `read_existing`. All paths are
/// derived from a validated `InstallLayout` and rechecked by `build_config`.
pub fn ensure_generated(
    layout: &InstallLayout,
    port: u16,
) -> Result<GeneratedConfigState, MariaDbConfigError> {
    let config = build_config(layout, port)?;
    let expected = generate(&config)?;

    if let Some(existing) = read_existing(&config.config_path)? {
        if existing == expected {
            return Ok(GeneratedConfigState::ExistingValid);
        }
        return Err(MariaDbConfigError::WriteFailed {
            reason: "existing_config_conflict".to_string(),
        });
    }

    if let Some(parent) = config.config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| MariaDbConfigError::WriteFailed {
            reason: "config_directory_create_failed".to_string(),
        })?;
        reject_reparse(parent, "config parent")?;
    }
    if !config.data_dir.exists() {
        std::fs::create_dir_all(&config.data_dir).map_err(|_| MariaDbConfigError::WriteFailed {
            reason: "datadir_create_failed".to_string(),
        })?;
    }
    reject_reparse(&config.data_dir, "datadir")?;

    std::fs::write(&config.config_path, &expected).map_err(|_| {
        MariaDbConfigError::WriteFailed {
            reason: "config_write_failed".to_string(),
        }
    })?;
    match read_existing(&config.config_path)? {
        Some(written) if written == expected => Ok(GeneratedConfigState::Created),
        _ => Err(MariaDbConfigError::WriteFailed {
            reason: "config_verification_failed".to_string(),
        }),
    }
}

/// Returns the port recorded in an existing generated configuration without
/// modifying it. Used by idempotent first-run to reuse the authoritative port
/// of an already provisioned installation.
pub fn configured_port(path: &Path) -> Result<Option<u16>, MariaDbConfigError> {
    let Some(text) = read_existing(path)? else {
        return Ok(None);
    };
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("port=") {
            return value.trim().parse::<u16>().map(Some).map_err(|_| {
                MariaDbConfigError::WriteFailed {
                    reason: "existing_config_port_invalid".to_string(),
                }
            });
        }
    }
    Ok(None)
}

/// Reads an existing configuration and validates it without modifying it.
///
/// Missing files return `Ok(None)`; invalid content is rejected. Callers must
/// preserve existing user data and only replace configuration through an
/// explicitly approved, separately tested write path.
pub fn read_existing(path: &Path) -> Result<Option<String>, MariaDbConfigError> {
    if !path.exists() {
        return Ok(None);
    }
    reject_reparse(path, "existing config")?;
    let text = std::fs::read_to_string(path).map_err(|_| MariaDbConfigError::ConfigUnreadable {
        path: path.to_string_lossy().into_owned(),
    })?;
    validate_content(&text)?;
    Ok(Some(text))
}

fn reject_reparse(path: &Path, field: &'static str) -> Result<(), MariaDbConfigError> {
    if path.exists()
        && win::is_reparse_point(path).map_err(|_| MariaDbConfigError::ReparsePoint {
            path: path.to_string_lossy().into_owned(),
        })?
    {
        return Err(MariaDbConfigError::ReparsePoint {
            path: path.to_string_lossy().into_owned(),
        });
    }
    let _ = field;
    Ok(())
}

fn win_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Returns true when `value` contains a secret-like word as a whole token.
fn is_secret_like(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let forbidden = [
        "password",
        "passwd",
        "token",
        "secret",
        "credential",
        "apikey",
        "api_key",
        "private_key",
    ];
    for word in forbidden {
        let mut start = 0usize;
        while let Some(relative) = lower[start..].find(word) {
            let pos = start + relative;
            let before_ok = pos == 0 || !lower.as_bytes()[pos - 1].is_ascii_alphanumeric();
            let after = pos + word.len();
            let after_ok = after == lower.len() || !lower.as_bytes()[after].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
            start = pos + 1;
        }
    }
    false
}

/// Testable MariaDB probe abstraction. Real probing (running mysqld --version)
/// is a process launch and is not implemented here. `NoMariaDbProbe` fails closed.
pub trait MariaDbProbe {
    fn version(&self, _mysqld: &Path, _config: Option<&Path>) -> Result<String, MariaDbProbeError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MariaDbProbeError {
    Unavailable,
    ProbeFailed(String),
}

impl std::fmt::Display for MariaDbProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => write!(f, "mariadb probe unavailable"),
            Self::ProbeFailed(_) => write!(f, "mariadb probe failed"),
        }
    }
}

impl std::error::Error for MariaDbProbeError {}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoMariaDbProbe;

impl MariaDbProbe for NoMariaDbProbe {
    fn version(&self, _mysqld: &Path, _config: Option<&Path>) -> Result<String, MariaDbProbeError> {
        Err(MariaDbProbeError::Unavailable)
    }
}

/// Real (process-based) MariaDB version probe.
///
/// Spawns the exact configured `mysqld` executable with `--version` and
/// captures its stdout. No server is started, no database is contacted, and
/// no shell is used. Output is bounded to 4 KiB. A 5-second timeout is
/// enforced; if the process does not exit in time it is not force-killed
/// (the probe returns `Unavailable`).
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessMariaDbVersionProbe;

impl MariaDbProbe for ProcessMariaDbVersionProbe {
    fn version(&self, mysqld: &Path, _config: Option<&Path>) -> Result<String, MariaDbProbeError> {
        use std::process::{Command, Stdio};
        use std::time::Duration;

        if !mysqld.is_file() {
            return Err(MariaDbProbeError::ProbeFailed(
                "executable missing".to_string(),
            ));
        }

        let mut child = Command::new(mysqld)
            .arg("--version")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .spawn()
            .map_err(|e| MariaDbProbeError::ProbeFailed(format!("spawn failed: {}", e)))?;

        // Wait with timeout.
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(5);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    // Process exited.
                    let mut stdout = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        use std::io::Read;
                        let _ = out.read_to_string(&mut stdout);
                        if stdout.len() > 4096 {
                            stdout.truncate(4096);
                        }
                    }
                    let mut stderr = String::new();
                    if let Some(mut err) = child.stderr.take() {
                        use std::io::Read;
                        let _ = err.read_to_string(&mut stderr);
                        if stderr.len() > 4096 {
                            stderr.truncate(4096);
                        }
                    }
                    if !status.success() {
                        return Err(MariaDbProbeError::ProbeFailed(format!(
                            "nonzero exit: {}",
                            status
                        )));
                    }
                    let output = if stdout.trim().is_empty() {
                        stderr.trim().to_string()
                    } else {
                        stdout.trim().to_string()
                    };
                    if output.is_empty() {
                        return Err(MariaDbProbeError::ProbeFailed("empty output".to_string()));
                    }
                    return Ok(output);
                }
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        // Do not kill; return unavailable.
                        return Err(MariaDbProbeError::Unavailable);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    return Err(MariaDbProbeError::ProbeFailed(format!(
                        "wait failed: {}",
                        e
                    )));
                }
            }
        }
    }
}

/// Builds MariaDB preflight items using the canonical schema.
pub fn mariadb_preflight(
    layout: &InstallLayout,
    config: &MariaDbConfig,
    probe: &dyn MariaDbProbe,
    expected_version: &str,
    db_secrets: Option<&ProtectedDbSecrets>,
) -> Vec<PreflightItem> {
    let mut items = Vec::new();

    // mariadb.executable
    let exe_exists = layout.mariadb_executable().exists();
    items.push(PreflightItem {
        component_id: "mariadb.executable".to_string(),
        display_name: "MariaDB server (mysqld.exe)".to_string(),
        classification: PreflightClassification::Required,
        status: if exe_exists {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "mysqld.exe present".to_string(),
        detected: if exe_exists {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["mariadb".to_string()],
        remediation: "Use the packaged MariaDB 10.11 runtime; never reuse XAMPP.".to_string(),
    });

    // mariadb.version
    let version_result = probe.version(&layout.mariadb_executable(), Some(&config.config_path));
    let version_status = match &version_result {
        Ok(v) if v.contains(expected_version) => PreflightStatus::Ready,
        Ok(_) => PreflightStatus::VersionMismatch,
        Err(_) => {
            if exe_exists {
                PreflightStatus::Unknown
            } else {
                PreflightStatus::Missing
            }
        }
    };
    let version_detected = match &version_result {
        Ok(v) => v.clone(),
        Err(_) => "unknown".to_string(),
    };
    items.push(PreflightItem {
        component_id: "mariadb.version".to_string(),
        display_name: "MariaDB version".to_string(),
        classification: PreflightClassification::Required,
        status: version_status,
        expected: "10.11 LTS".to_string(),
        detected: version_detected,
        depends_on: vec!["mariadb".to_string()],
        remediation: "Install the packaged MariaDB 10.11 runtime.".to_string(),
    });

    // mariadb.config
    let config_status = match read_existing(&config.config_path) {
        Ok(Some(_)) => PreflightStatus::Ready,
        Ok(None) => PreflightStatus::Missing,
        Err(_) => PreflightStatus::VersionMismatch,
    };
    items.push(PreflightItem {
        component_id: "mariadb.config".to_string(),
        display_name: "MariaDB configuration (my.ini)".to_string(),
        classification: PreflightClassification::Required,
        status: config_status,
        expected: "valid non-secret my.ini".to_string(),
        detected: if config.config_path.exists() { "present".to_string() } else { "missing".to_string() },
        depends_on: vec!["mariadb".to_string()],
        remediation: "Generate the non-secret my.ini under %APPDATA%\\ApplyMate\\mariadb\\ via the approved step.".to_string(),
    });

    // mariadb.data_dir
    let data_ok = config.data_dir.exists();
    items.push(PreflightItem {
        component_id: "mariadb.data_dir".to_string(),
        display_name: "MariaDB data directory".to_string(),
        classification: PreflightClassification::Required,
        status: if data_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "%APPDATA%\\ApplyMate\\database\\".to_string(),
        detected: if data_ok {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["mariadb".to_string()],
        remediation:
            "Ensure the data directory exists under the user-data root; do not reuse XAMPP."
                .to_string(),
    });

    // mariadb.bind_address (loopback) — validated from config content.
    let bind_ok = read_existing(&config.config_path)
        .ok()
        .flatten()
        .map(|t| t.contains("bind-address=127.0.0.1"))
        .unwrap_or(false);
    items.push(PreflightItem {
        component_id: "mariadb.bind_address".to_string(),
        display_name: "MariaDB bind address".to_string(),
        classification: PreflightClassification::Required,
        status: if bind_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "127.0.0.1".to_string(),
        detected: if bind_ok {
            "127.0.0.1".to_string()
        } else {
            "unknown".to_string()
        },
        depends_on: vec!["mariadb".to_string()],
        remediation: "MariaDB must bind to 127.0.0.1 only.".to_string(),
    });

    // mariadb.protected_credential
    let cred_ok = db_secrets
        .map(|s| s.db_probe_secret().is_some())
        .unwrap_or(false);
    items.push(PreflightItem {
        component_id: "mariadb.protected_credential".to_string(),
        display_name: "MariaDB protected probe credential".to_string(),
        classification: PreflightClassification::Required,
        status: if cred_ok { PreflightStatus::Ready } else { PreflightStatus::Missing },
        expected: "valid DPAPI-protected probe secret".to_string(),
        detected: if cred_ok { "present".to_string() } else { "missing".to_string() },
        depends_on: vec!["mariadb".to_string()],
        remediation: "Protect a MariaDB probe password via the approved echo-suppressed command; never place it in config/argv/env."
            .to_string(),
    });

    items
}
