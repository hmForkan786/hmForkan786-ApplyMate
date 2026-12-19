//! Narrow internal initializer for the isolated MariaDB data directory.
//!
//! This module is deliberately not a CLI command. It accepts only an explicit
//! isolated layout, validates the authoritative non-secret `my.ini`, and runs
//! the exact packaged Windows utility with a fixed argument list. It never
//! creates credentials, registers a service, starts a server, or touches a
//! foreign installation.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;

use crate::diagnostics::{drain_bounded, InitDiagnostic, MAX_DIAGNOSTIC_BYTES};
use crate::identity::canonicalize_path_string;
use crate::install_layout::is_path_within;
use crate::mariadb_bootstrap::{EXPECTED_SERVER_VERSION, LOOPBACK_HOST};
use crate::mariadb_config;
use crate::win;

/// The only port this isolated initializer is allowed to use.
pub const APPROVED_PORT: u16 = 3313;
/// Server base directory beneath the install root.
pub const MARIADB_RELATIVE_PATH: &str = "runtime/mariadb";
/// Relative path of the verified Windows initialization utility.
pub const INIT_RELATIVE_PATH: &str = "runtime/mariadb/bin/mariadb-install-db.exe";
/// Relative path of the packaged version metadata file.
pub const VERSION_RELATIVE_PATH: &str = "runtime/mariadb/bin/mysql_config.pl";
/// SHA-256 of the verified packaged `mariadb-install-db.exe` (x64, 10.11.20).
pub const INIT_EXE_SHA256: &str =
    "736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4";
/// Expected PE machine type for x64.
const PE_MACHINE_AMD64: u16 = 0x8664;

/// Structured failure. Messages contain no secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitError {
    MissingUtility,
    ArtifactMismatch,
    WrongVersion {
        found: String,
    },
    WrongArchitecture {
        machine: u16,
    },
    InvalidLayout {
        field: &'static str,
    },
    XamppPath,
    PathTraversal {
        field: &'static str,
    },
    ReparsePoint {
        field: &'static str,
    },
    ConfigUnreadable,
    ConfigMalformed {
        field: &'static str,
    },
    ConfigConflict {
        field: &'static str,
    },
    PortRejected {
        port: u16,
    },
    BindRejected,
    DataDirUnavailable,
    DataDirPopulated,
    DataDirAlreadyInitialized,
    SpawnFailed {
        diagnostic: InitDiagnostic,
    },
    ProcessObservationFailed {
        diagnostic: InitDiagnostic,
    },
    ProcessFailed {
        status: Option<i32>,
        diagnostic: InitDiagnostic,
    },
}

impl InitError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingUtility => "mariadb_init_missing_utility",
            Self::ArtifactMismatch => "mariadb_init_artifact_mismatch",
            Self::WrongVersion { .. } => "mariadb_init_wrong_version",
            Self::WrongArchitecture { .. } => "mariadb_init_wrong_architecture",
            Self::InvalidLayout { .. } => "mariadb_init_invalid_layout",
            Self::XamppPath => "mariadb_init_xampp_path",
            Self::PathTraversal { .. } => "mariadb_init_path_traversal",
            Self::ReparsePoint { .. } => "mariadb_init_reparse_point",
            Self::ConfigUnreadable => "mariadb_init_config_unreadable",
            Self::ConfigMalformed { .. } => "mariadb_init_config_malformed",
            Self::ConfigConflict { .. } => "mariadb_init_config_conflict",
            Self::PortRejected { .. } => "mariadb_init_port_rejected",
            Self::BindRejected => "mariadb_init_bind_rejected",
            Self::DataDirUnavailable => "mariadb_init_datadir_unavailable",
            Self::DataDirPopulated => "mariadb_init_datadir_populated",
            Self::DataDirAlreadyInitialized => "mariadb_init_datadir_already_initialized",
            Self::SpawnFailed { .. } => "mariadb_init_spawn_failed",
            Self::ProcessObservationFailed { .. } => "mariadb_init_process_observation_failed",
            Self::ProcessFailed { .. } => "mariadb_init_process_failed",
        }
    }

    /// Returns the already-redacted diagnostic attached to process failures.
    pub fn diagnostic(&self) -> Option<&InitDiagnostic> {
        match self {
            Self::SpawnFailed { diagnostic }
            | Self::ProcessObservationFailed { diagnostic }
            | Self::ProcessFailed { diagnostic, .. } => Some(diagnostic),
            _ => None,
        }
    }
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongVersion { found } => write!(f, "unsupported MariaDB version: {}", found),
            Self::WrongArchitecture { machine } => {
                write!(f, "unsupported PE machine type: 0x{:04X}", machine)
            }
            Self::PortRejected { port } => write!(f, "port {} is not the approved port", port),
            Self::ProcessFailed { diagnostic, .. } => {
                write!(f, "initialization failed: {}", diagnostic.report_fields())
            }
            Self::SpawnFailed { diagnostic } | Self::ProcessObservationFailed { diagnostic } => {
                write!(f, "{}: {}", self.code(), diagnostic.report_fields())
            }
            other => write!(f, "{}", other.code()),
        }
    }
}

impl std::error::Error for InitError {}

/// Layout family accepted by the narrow initializer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitLayout {
    /// Legacy isolated fixture layout.
    Isolated,
    /// Production layout with mutable user data outside the install root.
    UserData,
}

/// Explicit layout accepted by this initializer. There is no caller-supplied
/// port, executable path, or server-identity field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitRequest {
    pub layout: InitLayout,
    /// Isolated root for legacy requests, user-data root for production.
    pub isolated_root: PathBuf,
    pub install_root: PathBuf,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
}

/// Process result returned by an injectable runner. Output remains raw here;
/// redaction and bounding happen before any diagnostic is constructed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutput {
    pub success: bool,
    pub status: Option<i32>,
    pub normal_exit: bool,
    pub stdout: Vec<u8>,
    pub stdout_original_bytes: usize,
    pub stderr: Vec<u8>,
    pub stderr_original_bytes: usize,
}

/// Process boundary. Tests supply a mock; production uses `Command::spawn`
/// with bounded concurrent stream drains.
pub trait InitRunner {
    fn run(&self, executable: &Path, args: &[OsString]) -> Result<InitOutput, InitError>;
}

/// Production runner. It uses `Command` with an argument slice, never a shell,
/// and never sets `current_dir` or environment variables.
pub struct CommandInitRunner;

impl InitRunner for CommandInitRunner {
    fn run(&self, executable: &Path, args: &[OsString]) -> Result<InitOutput, InitError> {
        let mut child = Command::new(executable)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| InitError::SpawnFailed {
                diagnostic: InitDiagnostic::spawn_failed(executable, &error, INIT_EXE_SHA256),
            })?;

        let stdout_thread = child
            .stdout
            .take()
            .map(|pipe| thread::spawn(move || drain_bounded(pipe, MAX_DIAGNOSTIC_BYTES)));
        let stderr_thread = child
            .stderr
            .take()
            .map(|pipe| thread::spawn(move || drain_bounded(pipe, MAX_DIAGNOSTIC_BYTES)));

        let status = child
            .wait()
            .map_err(|error| InitError::ProcessObservationFailed {
                diagnostic: InitDiagnostic::observation_failed(executable, &error, INIT_EXE_SHA256),
            })?;

        let stdout = join_drain(stdout_thread, executable)?;
        let stderr = join_drain(stderr_thread, executable)?;

        Ok(InitOutput {
            success: status.success(),
            status: status.code(),
            normal_exit: is_normal_exit(&status),
            stdout: stdout.0,
            stdout_original_bytes: stdout.1,
            stderr: stderr.0,
            stderr_original_bytes: stderr.1,
        })
    }
}

fn join_drain(
    handle: Option<thread::JoinHandle<io::Result<(Vec<u8>, usize)>>>,
    executable: &Path,
) -> Result<(Vec<u8>, usize), InitError> {
    let Some(handle) = handle else {
        return Ok((Vec::new(), 0));
    };
    match handle.join() {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(InitError::ProcessObservationFailed {
            diagnostic: InitDiagnostic::observation_failed(executable, &error, INIT_EXE_SHA256),
        }),
        Err(_) => Err(InitError::ProcessObservationFailed {
            diagnostic: InitDiagnostic::observation_failed(
                executable,
                &io::Error::other("diagnostic drain thread panicked"),
                INIT_EXE_SHA256,
            ),
        }),
    }
}

fn is_normal_exit(status: &ExitStatus) -> bool {
    const EXCEPTION_STATUS_FLAG: u32 = 0xC000_0000;
    match status.code() {
        Some(code) => (code as u32) & EXCEPTION_STATUS_FLAG != EXCEPTION_STATUS_FLAG,
        None => false,
    }
}

/// Artifact verification boundary. Tests can supply a mock verifier.
pub trait ArtifactVerifier {
    fn verify(&self, request: &InitRequest) -> Result<PathBuf, InitError>;
}

/// Verifies the exact packaged binary, its architecture, and package version
/// without executing anything.
pub struct PackagedArtifactVerifier;

impl ArtifactVerifier for PackagedArtifactVerifier {
    fn verify(&self, request: &InitRequest) -> Result<PathBuf, InitError> {
        let executable = request.install_root.join(INIT_RELATIVE_PATH);
        if !executable.is_file() {
            return Err(InitError::MissingUtility);
        }
        reject_reparse_points(&[
            (&request.isolated_root, "isolated root"),
            (&request.install_root, "install root"),
            (&executable, "initialization utility"),
        ])?;

        let bytes = fs::read(&executable).map_err(|_| InitError::MissingUtility)?;
        let digest = win::sha256_hex(&bytes).map_err(|_| InitError::ArtifactMismatch)?;
        if !digest.eq_ignore_ascii_case(INIT_EXE_SHA256) {
            return Err(InitError::ArtifactMismatch);
        }
        let machine = pe_machine(&bytes).ok_or(InitError::ArtifactMismatch)?;
        if machine != PE_MACHINE_AMD64 {
            return Err(InitError::WrongArchitecture { machine });
        }
        let found = package_version(&request.install_root)?;
        if found != expected_package_version() {
            return Err(InitError::WrongVersion { found });
        }
        Ok(executable)
    }
}

/// Classification of the isolated datadir based on non-secret file evidence.
///
/// A single marker is `Partial`; it is never sufficient to claim successful
/// initialization. `Initialized` requires a config copy, system tables and at
/// least one storage-engine or upgrade marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataDirClass {
    Empty,
    Initialized,
    Partial,
    Populated,
    Unavailable,
}

impl DataDirClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Initialized => "initialized",
            Self::Partial => "partial",
            Self::Populated => "populated",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn is_initialized(self) -> bool {
        self == Self::Initialized
    }
}

/// Successful initialization result. No secret material is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitSuccess {
    pub executable: PathBuf,
    pub args: Vec<OsString>,
    pub data_dir: PathBuf,
    pub diagnostic: InitDiagnostic,
}

/// Evidence produced by the R23 preflight. No process has been started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitPreflight {
    pub executable: PathBuf,
    pub args: Vec<OsString>,
    pub data_dir: PathBuf,
}

/// Performs every R23 preflight check without starting the initialization
/// process. This is the seam used by the R24 first-run coordinator.
pub fn preflight_initialization<V: ArtifactVerifier>(
    request: &InitRequest,
    verifier: &V,
) -> Result<InitPreflight, InitError> {
    validate_layout(request)?;

    let text = fs::read_to_string(&request.config_path).map_err(|_| InitError::ConfigUnreadable)?;
    validate_config(&text, request)?;

    let executable = verifier.verify(request)?;
    ensure_uninitialized(request)?;

    Ok(InitPreflight {
        executable,
        args: build_args(&request.config_path, &request.data_dir),
        data_dir: request.data_dir.clone(),
    })
}

/// Classifies datadir evidence using the same marker set as the initializer.
pub fn classify_data_dir(data_dir: &Path) -> Result<DataDirClass, InitError> {
    if !data_dir.is_dir() {
        return Err(InitError::DataDirUnavailable);
    }
    let entries = fs::read_dir(data_dir).map_err(|_| InitError::DataDirUnavailable)?;
    let mut config_copy = false;
    let mut system_tables = false;
    let mut performance_schema = false;
    let mut storage_marker = false;
    let mut upgrade_marker = false;
    let mut unexpected = false;
    let mut marker_count = 0usize;

    for entry in entries {
        let entry = entry.map_err(|_| InitError::DataDirUnavailable)?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let file_type = entry
            .file_type()
            .map_err(|_| InitError::DataDirUnavailable)?;
        match name.as_str() {
            "my.ini" => {
                config_copy = file_type.is_file();
                marker_count += 1;
            }
            "mysql" => {
                system_tables = file_type.is_dir();
                marker_count += 1;
            }
            "performance_schema" => {
                performance_schema = file_type.is_dir();
                marker_count += 1;
            }
            "aria_log_control" | "ibdata1" | "ib_logfile0" => {
                storage_marker = storage_marker || file_type.is_file();
                marker_count += 1;
            }
            "mariadb_upgrade_info" | "mysql_upgrade_info" => {
                upgrade_marker = upgrade_marker || file_type.is_file();
                marker_count += 1;
            }
            _ => unexpected = true,
        }
    }

    if config_copy
        && system_tables
        && marker_count >= 3
        && (storage_marker || upgrade_marker || performance_schema)
    {
        return Ok(DataDirClass::Initialized);
    }
    if marker_count > 0 {
        return Ok(DataDirClass::Partial);
    }
    if unexpected {
        return Ok(DataDirClass::Populated);
    }
    Ok(DataDirClass::Empty)
}

/// Runs the narrow, validated initialization operation.
///
/// Every preflight check completes before the process runner is called. The
/// runner is never called on a populated datadir, a foreign path, or an
/// unverified artifact.
pub fn initialize_datadir<R: InitRunner, V: ArtifactVerifier>(
    request: &InitRequest,
    verifier: &V,
    runner: &R,
) -> Result<InitSuccess, InitError> {
    let preflight = preflight_initialization(request, verifier)?;
    let output = runner.run(&preflight.executable, &preflight.args)?;
    if !output.success {
        return Err(InitError::ProcessFailed {
            status: output.status,
            diagnostic: InitDiagnostic::nonzero_exit(
                &preflight.executable,
                output.status,
                output.normal_exit,
                &output.stdout,
                output.stdout_original_bytes,
                &output.stderr,
                output.stderr_original_bytes,
                None,
                INIT_EXE_SHA256,
            ),
        });
    }

    Ok(InitSuccess {
        executable: preflight.executable.clone(),
        args: preflight.args,
        data_dir: preflight.data_dir,
        diagnostic: InitDiagnostic::success(
            &preflight.executable,
            output.status,
            output.normal_exit,
            &output.stdout,
            output.stdout_original_bytes,
            &output.stderr,
            output.stderr_original_bytes,
            None,
            INIT_EXE_SHA256,
        ),
    })
}

/// Builds the fixed argument list. No user string is interpreted as a shell.
pub fn build_args(config_path: &Path, data_dir: &Path) -> Vec<OsString> {
    vec![
        flag_with_path("--config=", config_path),
        flag_with_path("--datadir=", data_dir),
        OsString::from(format!("--port={}", APPROVED_PORT)),
    ]
}

/// Parses the packaged `mysql_config.pl` version line without executing it.
pub fn package_version(install_root: &Path) -> Result<String, InitError> {
    let path = install_root.join(VERSION_RELATIVE_PATH);
    let text = fs::read_to_string(path).map_err(|_| InitError::WrongVersion {
        found: "<unreadable>".to_string(),
    })?;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("my $version =") {
            let value = rest
                .trim()
                .trim_matches(|c| c == '\'' || c == '"' || c == ';');
            if !value.is_empty() {
                return Ok(value.to_string());
            }
        }
    }
    Err(InitError::WrongVersion {
        found: "<missing>".to_string(),
    })
}

/// `EXPECTED_SERVER_VERSION` is `10.11.20-MariaDB`; package metadata stores
/// the bare `10.11.20` value.
pub fn expected_package_version() -> String {
    EXPECTED_SERVER_VERSION
        .split('-')
        .next()
        .unwrap_or(EXPECTED_SERVER_VERSION)
        .to_string()
}

fn flag_with_path(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path.as_os_str());
    value
}

fn validate_layout(request: &InitRequest) -> Result<(), InitError> {
    for (field, path) in [
        ("isolated root", &request.isolated_root),
        ("install root", &request.install_root),
        ("config path", &request.config_path),
        ("data directory", &request.data_dir),
    ] {
        reject_traversal(field, path)?;
        let canonical = canonicalize_path_string(&path.to_string_lossy()).to_ascii_lowercase();
        if canonical == "c:\\xampp" || canonical.starts_with("c:\\xampp\\") {
            return Err(InitError::XamppPath);
        }
    }

    let containment_ok = match request.layout {
        InitLayout::Isolated => {
            let approved_install_root = request.isolated_root.join("install");
            let approved_appdata_root = request.isolated_root.join("appdata");
            is_path_within(&approved_install_root, &request.install_root)
                && is_path_within(&approved_appdata_root, &request.config_path)
                && is_path_within(&approved_appdata_root, &request.data_dir)
        }
        InitLayout::UserData => {
            let user_data_root = &request.isolated_root;
            is_path_within(user_data_root, &request.config_path)
                && is_path_within(user_data_root, &request.data_dir)
                && !is_path_within(user_data_root, &request.install_root)
        }
    };
    if !containment_ok {
        return Err(InitError::InvalidLayout {
            field: "isolated containment",
        });
    }
    let config_filename = request
        .config_path
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("my.ini"))
        .unwrap_or(false);
    if !config_filename {
        return Err(InitError::ConfigConflict { field: "filename" });
    }

    reject_reparse_points(&[
        (&request.isolated_root, "isolated root"),
        (&request.install_root, "install root"),
        (&request.config_path, "config path"),
        (&request.data_dir, "data directory"),
    ])
}

/// Validates the non-secret authoritative config against an initialization
/// request. This is read-only and is reused by recovery target validation.
pub fn validate_config(text: &str, request: &InitRequest) -> Result<(), InitError> {
    mariadb_config::validate_content(text).map_err(|_| InitError::ConfigMalformed {
        field: "directives",
    })?;

    let port_text = single_value(text, "port")?;
    let port = port_text
        .parse::<u16>()
        .map_err(|_| InitError::ConfigMalformed { field: "port" })?;
    if port == 3306 || port == 3307 {
        return Err(InitError::PortRejected { port });
    }
    if port != APPROVED_PORT {
        return Err(InitError::ConfigMalformed { field: "port" });
    }
    if single_value(text, "bind-address")? != LOOPBACK_HOST {
        return Err(InitError::BindRejected);
    }

    let basedir = PathBuf::from(single_value(text, "basedir")?);
    let datadir = PathBuf::from(single_value(text, "datadir")?);
    reject_traversal("basedir", &basedir)?;
    reject_traversal("datadir", &datadir)?;
    let expected_basedir = request.install_root.join(MARIADB_RELATIVE_PATH);
    if !paths_equal(&basedir, &expected_basedir) {
        return Err(InitError::ConfigConflict { field: "basedir" });
    }
    if !paths_equal(&datadir, &request.data_dir) {
        return Err(InitError::ConfigConflict { field: "datadir" });
    }
    Ok(())
}

fn single_value(text: &str, key: &'static str) -> Result<String, InitError> {
    let mut found = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let (candidate, value) = line.split_once('=').unwrap_or((line, ""));
        if candidate.trim() == key {
            if found.is_some() {
                return Err(InitError::ConfigMalformed { field: key });
            }
            found = Some(value.trim().to_string());
        }
    }
    found.ok_or(InitError::ConfigMalformed { field: key })
}

fn ensure_uninitialized(request: &InitRequest) -> Result<(), InitError> {
    match classify_data_dir(&request.data_dir)? {
        DataDirClass::Empty => Ok(()),
        DataDirClass::Initialized | DataDirClass::Partial => {
            Err(InitError::DataDirAlreadyInitialized)
        }
        DataDirClass::Populated => Err(InitError::DataDirPopulated),
        DataDirClass::Unavailable => Err(InitError::DataDirUnavailable),
    }
}

fn reject_traversal(field: &'static str, path: &Path) -> Result<(), InitError> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(InitError::PathTraversal { field });
    }
    Ok(())
}

fn reject_reparse_points(paths: &[(&Path, &'static str)]) -> Result<(), InitError> {
    for (path, field) in paths {
        let mut current = Some(*path);
        while let Some(candidate) = current {
            if candidate.as_os_str().is_empty() {
                break;
            }
            if candidate.exists()
                && win::is_reparse_point(candidate)
                    .map_err(|_| InitError::ReparsePoint { field })?
            {
                return Err(InitError::ReparsePoint { field });
            }
            current = candidate.parent();
        }
    }
    Ok(())
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    canonicalize_path_string(&a.to_string_lossy())
        .eq_ignore_ascii_case(&canonicalize_path_string(&b.to_string_lossy()))
}

fn pe_machine(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 0x40 || &bytes[..2] != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(bytes[0x3c..0x40].try_into().ok()?) as usize;
    if bytes.len() < offset + 6 || &bytes[offset..offset + 4] != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes(
        bytes[offset + 4..offset + 6].try_into().ok()?,
    ))
}
