//! Explicit, narrowly scoped secret provisioning.
//! Explicit, narrowly scoped secret provisioning.
//!
//! Nothing in this module runs during normal `serve`. It generates a Worker
//! token with the OS CSPRNG, accepts a MariaDB probe password through an
//! echo-suppressed input seam, and stores values through the existing DPAPI
//! protected store. No secret value is printed, logged, or passed via argv/env.

use std::ffi::c_void;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use crate::db_accounts::DbAccountExecutor;
use crate::db_secret_provider::DbProbeSecret;
use crate::db_shutdown::{DbShutdownConfig, ShutdownAccountProvisioner};
use crate::install_layout::InstallLayout;
use crate::mariadb_bootstrap::{
    BootstrapError, BootstrapOutcome, MysqlRootBootstrapExecutor, RuntimeAdminSecretSink,
};
use crate::protected_secret::SecretStoreError;
use crate::runtime_secrets::{AppKeyRotationState, RuntimeSecrets};
use crate::state;

const STD_INPUT_HANDLE: u32 = 0xffff_fff6;
const ENABLE_ECHO_INPUT: u32 = 0x0010;
const URLSAFE_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const TOKEN_BYTES: usize = 32;

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(std_handle: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
}

/// Fixed, non-sensitive provisioning failure tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvisionError {
    InvalidArguments,
    InvalidToken,
    InvalidCredential,
    AlreadyProvisioned,
    StateUnavailable,
    SecretStoreFailed,
    InputFailed,
    /// A rotation attempt failed but the pre-rotation state was restored.
    RotationFailed,
    /// Rotation state is partial or could not be rolled back; owner review and
    /// explicit recovery are required.
    RotationInterrupted,
    /// A previous key already exists after a completed rotation.
    PreviousKeyExists,
    /// Recovery was requested but no interrupted rotation is present.
    RotationNotInterrupted,
    /// Bootstrap target host/port is not the approved loopback instance.
    BootstrapInvalidTarget,
    /// Bootstrap identity verification failed; nothing was mutated.
    BootstrapIdentityMismatch,
    /// DPAPI candidate was stored but SQL root synchronization failed.
    BootstrapSyncFailed,
    /// Explicit host/port/path target failed validation.
    DatabaseTargetInvalid,
    /// Existing non-secret identity record conflicts with the requested one.
    IdentityConflict,
    /// Protected DbAdmin credential missing or invalid.
    AdminCredentialUnavailable,
    /// Isolated database operation failed after validation.
    DatabaseOperationFailed,
    /// Stable, secret-free diagnostics for specific database operations.
    DbConnectionFailed,
    DbCreateDatabaseFailed,
    DbCreateAppAccountFailed,
    DbCreateProbeAccountFailed,
    DbCreateShutdownAccountFailed,
    DbGrantAppFailed,
    DbGrantProbeFailed,
    DbGrantShutdownFailed,
    DbVerifyAppFailed,
    DbVerifyProbeFailed,
    DbVerifyShutdownFailed,
    DbUnexpectedResponse,
    DbDriverMappingFailed,
    /// SHUTDOWN was accepted by MariaDB but the process did not exit within
    /// the bounded verification window.
    DbShutdownStillRunning,
}

impl ProvisionError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArguments => "provision_invalid_arguments",
            Self::InvalidToken => "provision_invalid_token",
            Self::InvalidCredential => "provision_invalid_credential",
            Self::AlreadyProvisioned => "provision_already_provisioned",
            Self::StateUnavailable => "provision_state_unavailable",
            Self::SecretStoreFailed => "provision_secret_store_failed",
            Self::InputFailed => "provision_input_failed",
            Self::RotationFailed => "provision_rotation_failed",
            Self::RotationInterrupted => "provision_rotation_interrupted",
            Self::PreviousKeyExists => "provision_previous_key_exists",
            Self::RotationNotInterrupted => "provision_rotation_not_interrupted",
            Self::BootstrapInvalidTarget => "provision_bootstrap_invalid_target",
            Self::BootstrapIdentityMismatch => "provision_bootstrap_identity_mismatch",
            Self::BootstrapSyncFailed => "provision_bootstrap_sync_failed",
            Self::DatabaseTargetInvalid => "provision_database_target_invalid",
            Self::IdentityConflict => "provision_identity_conflict",
            Self::AdminCredentialUnavailable => "provision_admin_credential_unavailable",
            Self::DatabaseOperationFailed => "provision_database_operation_failed",
            Self::DbConnectionFailed => "db_connection_failed",
            Self::DbCreateDatabaseFailed => "db_create_database_failed",
            Self::DbCreateAppAccountFailed => "db_create_app_account_failed",
            Self::DbCreateProbeAccountFailed => "db_create_probe_account_failed",
            Self::DbCreateShutdownAccountFailed => "db_create_shutdown_account_failed",
            Self::DbGrantAppFailed => "db_grant_app_failed",
            Self::DbGrantProbeFailed => "db_grant_probe_failed",
            Self::DbGrantShutdownFailed => "db_grant_shutdown_failed",
            Self::DbVerifyAppFailed => "db_verify_app_failed",
            Self::DbVerifyProbeFailed => "db_verify_probe_failed",
            Self::DbVerifyShutdownFailed => "db_verify_shutdown_failed",
            Self::DbUnexpectedResponse => "db_unexpected_response",
            Self::DbDriverMappingFailed => "db_driver_mapping_failed",
            Self::DbShutdownStillRunning => "db_shutdown_still_running",
        }
    }
}

/// Presence/validity classes only; never contains a secret value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordStatus {
    Present,
    Missing,
    Invalid,
    InstallMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionStatus {
    pub worker_token: RecordStatus,
    pub db_probe: RecordStatus,
    pub runtime_control: RecordStatus,
    pub db_shutdown: RecordStatus,
    pub app_key: RecordStatus,
    pub previous_app_key: RecordStatus,
    pub app_key_rotation: AppKeyRotationState,
}

/// Explicit CLI selection. `serve` is deliberately not a provisioning command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvisionCommand {
    WorkerToken {
        state_dir: PathBuf,
    },
    DbProbe {
        state_dir: PathBuf,
        username: String,
        database: String,
        server_identity: String,
    },
    RuntimeControl {
        state_dir: PathBuf,
    },
    DbShutdown {
        state_dir: PathBuf,
        username: String,
        server_identity: String,
        install_root: Option<PathBuf>,
    },
    DbShutdownAccount {
        state_dir: PathBuf,
        admin_username: String,
        install_root: Option<PathBuf>,
    },
    AppDb {
        state_dir: PathBuf,
        username: String,
        database: String,
    },
    DbAdmin {
        state_dir: PathBuf,
    },
    BootstrapMariaDbRoot {
        state_dir: PathBuf,
        host: String,
        port: u16,
    },
    ResumeMariaDbRootBootstrap {
        state_dir: PathBuf,
        host: String,
        port: u16,
    },
    ReplaceDbAdmin {
        state_dir: PathBuf,
    },
    DbShutdownGenerated {
        state_dir: PathBuf,
    },
    DbAccounts {
        state_dir: PathBuf,
        admin_username: String,
        app_username: String,
        database: String,
    },
    ShutdownMariaDb {
        state_dir: PathBuf,
    },
    VerifyDbGrants {
        state_dir: PathBuf,
        admin_username: String,
    },
    ProvisionMariaDbIdentity {
        state_dir: PathBuf,
        host: String,
        port: u16,
        install_root: PathBuf,
        user_data_root: PathBuf,
        isolated_root: PathBuf,
        config_path: PathBuf,
        data_dir: PathBuf,
        server_identity: String,
    },
    AppKey {
        state_dir: PathBuf,
    },
    RotateAppKey {
        state_dir: PathBuf,
    },
    ClearPreviousAppKey {
        state_dir: PathBuf,
    },
    RecoverAppKeyRotation {
        state_dir: PathBuf,
    },
    Status {
        state_dir: PathBuf,
    },
}

pub const PROVISION_COMMANDS: [&str; 20] = [
    "provision-worker-token",
    "provision-db-probe",
    "provision-runtime-control",
    "provision-db-shutdown",
    "provision-db-shutdown-account",
    "provision-app-db",
    "provision-db-admin",
    "bootstrap-mariadb-root",
    "resume-mariadb-root-bootstrap",
    "replace-db-admin",
    "provision-db-shutdown-generated",
    "provision-db-accounts",
    "shutdown-mariadb",
    "verify-db-grants",
    "provision-mariadb-identity",
    "provision-app-key",
    "rotate-app-key",
    "clear-app-key-previous",
    "recover-app-key-rotation",
    "provision-status",
];

pub fn is_provision_command(command: &str) -> bool {
    PROVISION_COMMANDS.contains(&command)
}

/// Strict parser: no password argument is accepted, and unknown or missing
/// values are rejected. `--state-dir` is required for every command.
pub fn parse_provision_args(
    command: &str,
    args: &[String],
) -> Result<ProvisionCommand, ProvisionError> {
    let mut state_dir: Option<PathBuf> = None;
    let mut username: Option<String> = None;
    let mut database: Option<String> = None;
    let mut server_identity: Option<String> = None;
    let mut install_root: Option<PathBuf> = None;
    let mut admin_username: Option<String> = None;
    let mut host: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut user_data_root: Option<PathBuf> = None;
    let mut isolated_root: Option<PathBuf> = None;
    let mut config_path: Option<PathBuf> = None;
    let mut data_dir: Option<PathBuf> = None;
    let mut index = 0usize;

    while index < args.len() {
        let argument = &args[index];
        let (key, inline) = match argument.split_once('=') {
            Some((key, value)) => (key, Some(value.to_string())),
            None => (argument.as_str(), None),
        };
        let value = match key {
            "--state-dir" | "--username" | "--database" | "--server-identity"
            | "--install-root" | "--admin-username" | "--host" | "--port" | "--user-data-root"
            | "--isolated-root" | "--config-path" | "--data-dir" => match inline {
                Some(value) if !value.is_empty() => value,
                Some(_) => return Err(ProvisionError::InvalidArguments),
                None => {
                    index += 1;
                    match args.get(index) {
                        Some(value) if !value.is_empty() && !value.starts_with("--") => {
                            value.clone()
                        }
                        _ => return Err(ProvisionError::InvalidArguments),
                    }
                }
            },
            _ => return Err(ProvisionError::InvalidArguments),
        };
        match key {
            "--state-dir" => {
                if state_dir.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                state_dir = Some(PathBuf::from(value));
            }
            "--username" => {
                if username.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                username = Some(value);
            }
            "--database" => {
                if database.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                database = Some(value);
            }
            "--server-identity" => {
                if server_identity.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                server_identity = Some(value);
            }
            "--install-root" => {
                if install_root.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                install_root = Some(PathBuf::from(value));
            }
            "--admin-username" => {
                if admin_username.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                admin_username = Some(value);
            }
            "--host" => {
                if host.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                host = Some(value);
            }
            "--port" => {
                if port.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                port = Some(
                    value
                        .parse::<u16>()
                        .map_err(|_| ProvisionError::InvalidArguments)?,
                );
            }
            "--user-data-root" => {
                if user_data_root.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                user_data_root = Some(PathBuf::from(value));
            }
            "--isolated-root" => {
                if isolated_root.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                isolated_root = Some(PathBuf::from(value));
            }
            "--config-path" => {
                if config_path.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                config_path = Some(PathBuf::from(value));
            }
            "--data-dir" => {
                if data_dir.is_some() {
                    return Err(ProvisionError::InvalidArguments);
                }
                data_dir = Some(PathBuf::from(value));
            }
            _ => unreachable!(),
        }
        index += 1;
    }

    let state_dir = state_dir.ok_or(ProvisionError::InvalidArguments)?;
    let allows_target = matches!(
        command,
        "bootstrap-mariadb-root" | "resume-mariadb-root-bootstrap" | "provision-mariadb-identity"
    );
    if !allows_target && (host.is_some() || port.is_some()) {
        return Err(ProvisionError::InvalidArguments);
    }
    let identity_paths_used = user_data_root.is_some()
        || isolated_root.is_some()
        || config_path.is_some()
        || data_dir.is_some();
    if command != "provision-mariadb-identity" && identity_paths_used {
        return Err(ProvisionError::InvalidArguments);
    }
    match command {
        "provision-worker-token"
            if username.is_none() && database.is_none() && server_identity.is_none() =>
        {
            Ok(ProvisionCommand::WorkerToken { state_dir })
        }
        "provision-runtime-control"
            if username.is_none() && database.is_none() && server_identity.is_none() =>
        {
            Ok(ProvisionCommand::RuntimeControl { state_dir })
        }
        "provision-db-shutdown"
            if username.is_some()
                && database.is_none()
                && server_identity.is_some()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::DbShutdown {
                state_dir,
                username: username.expect("checked"),
                server_identity: server_identity.expect("checked"),
                install_root,
            })
        }
        "provision-db-shutdown-account"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && admin_username.is_some() =>
        {
            Ok(ProvisionCommand::DbShutdownAccount {
                state_dir,
                admin_username: admin_username.expect("checked"),
                install_root,
            })
        }
        "provision-app-db"
            if username.is_some()
                && database.is_some()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::AppDb {
                state_dir,
                username: username.expect("checked"),
                database: database.expect("checked"),
            })
        }
        "bootstrap-mariadb-root"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none()
                && host.is_some()
                && port.is_some() =>
        {
            Ok(ProvisionCommand::BootstrapMariaDbRoot {
                state_dir,
                host: host.expect("checked"),
                port: port.expect("checked"),
            })
        }
        "resume-mariadb-root-bootstrap"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none()
                && host.is_some()
                && port.is_some() =>
        {
            Ok(ProvisionCommand::ResumeMariaDbRootBootstrap {
                state_dir,
                host: host.expect("checked"),
                port: port.expect("checked"),
            })
        }
        "provision-db-admin"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::DbAdmin { state_dir })
        }
        "replace-db-admin"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::ReplaceDbAdmin { state_dir })
        }
        "provision-db-shutdown-generated"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::DbShutdownGenerated { state_dir })
        }
        "provision-db-accounts"
            if username.is_some()
                && database.is_some()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_some() =>
        {
            Ok(ProvisionCommand::DbAccounts {
                state_dir,
                admin_username: admin_username.expect("checked"),
                app_username: username.expect("checked"),
                database: database.expect("checked"),
            })
        }
        "shutdown-mariadb"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::ShutdownMariaDb { state_dir })
        }
        "verify-db-grants"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_some() =>
        {
            Ok(ProvisionCommand::VerifyDbGrants {
                state_dir,
                admin_username: admin_username.expect("checked"),
            })
        }
        "provision-mariadb-identity"
            if username.is_none()
                && database.is_none()
                && server_identity.is_some()
                && install_root.is_some()
                && admin_username.is_none()
                && host.is_some()
                && port.is_some()
                && user_data_root.is_some()
                && isolated_root.is_some()
                && config_path.is_some()
                && data_dir.is_some() =>
        {
            Ok(ProvisionCommand::ProvisionMariaDbIdentity {
                state_dir,
                host: host.expect("checked"),
                port: port.expect("checked"),
                install_root: install_root.expect("checked"),
                user_data_root: user_data_root.expect("checked"),
                isolated_root: isolated_root.expect("checked"),
                config_path: config_path.expect("checked"),
                data_dir: data_dir.expect("checked"),
                server_identity: server_identity.expect("checked"),
            })
        }
        "provision-app-key"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::AppKey { state_dir })
        }
        "rotate-app-key"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::RotateAppKey { state_dir })
        }
        "clear-app-key-previous"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::ClearPreviousAppKey { state_dir })
        }
        "recover-app-key-rotation"
            if username.is_none()
                && database.is_none()
                && server_identity.is_none()
                && install_root.is_none()
                && admin_username.is_none() =>
        {
            Ok(ProvisionCommand::RecoverAppKeyRotation { state_dir })
        }
        "provision-status"
            if username.is_none() && database.is_none() && server_identity.is_none() =>
        {
            Ok(ProvisionCommand::Status { state_dir })
        }
        "provision-db-probe"
            if username.is_some() && database.is_some() && server_identity.is_some() =>
        {
            Ok(ProvisionCommand::DbProbe {
                state_dir,
                username: username.expect("checked"),
                database: database.expect("checked"),
                server_identity: server_identity.expect("checked"),
            })
        }
        _ => Err(ProvisionError::InvalidArguments),
    }
}

/// Secret input seam. Production uses echo-suppressed console input.
pub trait SecretInput {
    fn read_secret(&mut self) -> Result<String, ProvisionError>;
}

/// Reads a password from stdin with console echo disabled when available.
pub struct ConsoleSecretInput;

impl SecretInput for ConsoleSecretInput {
    fn read_secret(&mut self) -> Result<String, ProvisionError> {
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let mut original_mode = 0u32;
        let mut echo_disabled = false;
        if !handle.is_null() && unsafe { GetConsoleMode(handle, &mut original_mode) } != 0 {
            let safe_mode = original_mode & !ENABLE_ECHO_INPUT;
            if unsafe { SetConsoleMode(handle, safe_mode) } == 0 {
                return Err(ProvisionError::InputFailed);
            }
            echo_disabled = true;
        }

        let mut line = String::new();
        let read = io::stdin().lock().read_line(&mut line);
        if echo_disabled {
            // Restoration is mandatory even when reading fails.
            unsafe {
                let _ = SetConsoleMode(handle, original_mode);
            }
        }
        if read.map_err(|_| ProvisionError::InputFailed)? == 0 {
            return Err(ProvisionError::InputFailed);
        }
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }
}

/// Non-interactive secret source for the automated first-run workflow.
///
/// Each call generates a fresh CSPRNG value in process memory. It is never
/// accepted from argv, environment, a file, a prompt, or a network response,
/// and it is never printed or logged. The generated value is hex encoded so it
/// satisfies the printable-ASCII policy of the MariaDB bootstrap. The secret
/// is dropped by the caller after it has been protected in the DPAPI store.
pub struct GeneratedSecretInput;

impl SecretInput for GeneratedSecretInput {
    fn read_secret(&mut self) -> Result<String, ProvisionError> {
        let bytes = crate::win::random_bytes(32).map_err(|_| ProvisionError::InputFailed)?;
        Ok(crate::auth::hex_encode(&bytes))
    }
}

fn encode_urlsafe(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    for chunk in bytes.chunks(3) {
        let combined = ((chunk[0] as u32) << 16)
            | ((chunk.get(1).copied().unwrap_or(0) as u32) << 8)
            | chunk.get(2).copied().unwrap_or(0) as u32;
        out.push(URLSAFE_ALPHABET[((combined >> 18) & 63) as usize] as char);
        out.push(URLSAFE_ALPHABET[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(URLSAFE_ALPHABET[((combined >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(URLSAFE_ALPHABET[(combined & 63) as usize] as char);
        }
    }
    out
}

fn decode_urlsafe(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 4 == 1 {
        return None;
    }
    let mut accumulator = 0u32;
    let mut bits = 0u32;
    let mut out = Vec::new();
    for byte in text.bytes() {
        let value = URLSAFE_ALPHABET
            .iter()
            .position(|candidate| *candidate == byte)? as u32;
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((accumulator >> bits) as u8);
            accumulator &= (1u32 << bits) - 1;
        }
    }
    if accumulator != 0 {
        return None; // non-canonical trailing bits
    }
    Some(out)
}

pub(crate) fn valid_token_format(token: &str) -> bool {
    decode_urlsafe(token)
        .is_some_and(|bytes| bytes.len() == TOKEN_BYTES && encode_urlsafe(&bytes) == token)
}

/// Generates a URL-safe token from 32 CSPRNG bytes.
pub fn generate_worker_token() -> Result<String, ProvisionError> {
    let bytes = crate::win::random_bytes(TOKEN_BYTES).map_err(|_| ProvisionError::InputFailed)?;
    if bytes.len() != TOKEN_BYTES {
        return Err(ProvisionError::InvalidToken);
    }
    let token = encode_urlsafe(&bytes);
    if !valid_token_format(&token) {
        return Err(ProvisionError::InvalidToken);
    }
    Ok(token)
}

fn install_for(state_dir: &Path) -> Result<String, ProvisionError> {
    state::install_id(state_dir).map_err(|_| ProvisionError::StateUnavailable)
}

/// Internal typed operation shared by generated-token provisioning and tests.
fn provision_worker_token_with(
    state_dir: &Path,
    install_id: &str,
    token: &str,
) -> Result<ProvisionStatus, ProvisionError> {
    if !valid_token_format(token) {
        return Err(ProvisionError::InvalidToken);
    }
    RuntimeSecrets::for_state_dir(state_dir)
        .create_worker_token(install_id, 1, token)
        .map_err(|_| ProvisionError::AlreadyProvisioned)?;
    status(state_dir)
}

pub fn provision_worker_token(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let token = generate_worker_token()?;
    let result = provision_worker_token_with(state_dir, &install_id, &token);
    // The generated token is never printed or logged.
    drop(token);
    result
}

/// Provisions the distinct HMAC secret for the offline Laravel <-> Python
/// bridge. Uses the same CSPRNG/DPAPI envelope rules as the worker token and
/// refuses to overwrite an existing record.
pub fn provision_worker_hmac_secret(
    state_dir: &Path,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secret = generate_worker_token()?;
    if !valid_token_format(&secret) {
        return Err(ProvisionError::InvalidToken);
    }
    let result = RuntimeSecrets::for_state_dir(state_dir)
        .create_worker_hmac_secret(&install_id, 1, &secret)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(secret);
    result
}

/// Internal typed operation shared by console and synthetic input paths.
fn provision_db_probe_with_input<I: SecretInput>(
    state_dir: &Path,
    install_id: &str,
    username: &str,
    database: &str,
    server_identity: &str,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    let password = input.read_secret()?;
    // Existing rules reject root/app names and empty values.
    if DbProbeSecret::new(username, password.clone(), database, server_identity).is_err() {
        drop(password);
        return Err(ProvisionError::InvalidCredential);
    }
    let result = RuntimeSecrets::for_state_dir(state_dir)
        .create_db_probe_password(install_id, 1, &password)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(password);
    result
}

pub fn provision_db_probe<I: SecretInput>(
    state_dir: &Path,
    username: &str,
    database: &str,
    server_identity: &str,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    provision_db_probe_with_input(
        state_dir,
        &install_id,
        username,
        database,
        server_identity,
        input,
    )
}

/// Generates and protects the separate Laravel runtime control credential.
/// The plaintext is never printed or logged; Laravel receives only its digest.
pub fn provision_runtime_control(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let token = generate_worker_token()?;
    let result = RuntimeSecrets::for_state_dir(state_dir)
        .create_runtime_control_secret(&install_id, 1, &token)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(token);
    result
}

/// Protects a dedicated MariaDB shutdown password supplied through the
/// echo-suppressed input seam. Account creation/grant is a separate operation
/// gated by isolated-instance verification; this function only stores bytes.
pub fn provision_db_shutdown<I: SecretInput>(
    state_dir: &Path,
    username: &str,
    server_identity: &str,
    install_root: Option<PathBuf>,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    crate::db_shutdown::validate_shutdown_username(username)
        .map_err(|_| ProvisionError::InvalidCredential)?;
    if server_identity.trim().is_empty() || server_identity == "unconfigured" {
        return Err(ProvisionError::InvalidCredential);
    }
    let layout = InstallLayout::from_args(&install_root_args(install_root))
        .map_err(|_| ProvisionError::StateUnavailable)?;
    let identity = crate::mariadb_identity::MariaDbIdentity::from_layout(
        &layout,
        *crate::port_alloc::MARIADB_PORTS.start(),
        username,
        server_identity,
    )
    .map_err(|_| ProvisionError::InvalidCredential)?;
    let install_id = install_for(state_dir)?;
    let password = input.read_secret()?;
    if password.is_empty() {
        drop(password);
        return Err(ProvisionError::InvalidCredential);
    }
    let result = RuntimeSecrets::for_state_dir(state_dir)
        .create_db_shutdown_password(&install_id, 1, &password)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| {
            crate::mariadb_identity::store(state_dir, &identity)
                .map_err(|_| ProvisionError::StateUnavailable)
        })
        .and_then(|_| status(state_dir));
    drop(password);
    result
}

fn install_root_args(install_root: Option<PathBuf>) -> Vec<String> {
    match install_root {
        Some(root) => vec![
            crate::install_layout::INSTALL_ROOT_ARG.to_string(),
            root.to_string_lossy().into_owned(),
        ],
        None => Vec::new(),
    }
}

/// Provisions the dedicated shutdown account against the isolated instance.
/// The transient admin password is read from `admin_input` and is never stored.
/// All SQL goes through the injected executor, which must verify the isolated
/// identity before executing anything.
pub fn provision_db_shutdown_account<I: SecretInput, E: crate::db_shutdown::ShutdownSqlExecutor>(
    state_dir: &Path,
    admin_username: &str,
    admin_input: &mut I,
    executor: &E,
) -> Result<ProvisionStatus, ProvisionError> {
    let identity = crate::mariadb_identity::load(state_dir)
        .ok()
        .flatten()
        .ok_or(ProvisionError::StateUnavailable)?;
    let shutdown_password = RuntimeSecrets::for_state_dir(state_dir)
        .load_db_shutdown_password(&install_for(state_dir)?)
        .ok()
        .flatten()
        .ok_or(ProvisionError::StateUnavailable)?;
    let admin_password = admin_input.read_secret()?;
    if admin_username.is_empty() || admin_password.is_empty() {
        drop(admin_password);
        drop(shutdown_password);
        return Err(ProvisionError::InvalidCredential);
    }
    let context = crate::db_shutdown::IsolationContext {
        install_root: std::path::Path::new(&identity.install_root),
        user_data_root: std::path::Path::new(&identity.user_data_root),
        executable: std::path::Path::new(""), // replaced in clone_isolation
        config_path: std::path::Path::new(&identity.config_path),
        port: identity.port,
        identity_port: identity.port,
        expected_server_identity: &identity.expected_server_identity,
    };
    let result = crate::db_shutdown::IsolatedAccountProvisioner {
        isolation: clone_isolation(&context),
        executor,
    }
    .provision(
        &identity.shutdown_username,
        admin_username,
        &admin_password,
        &shutdown_password,
    )
    .map_err(|_| ProvisionError::InvalidCredential)
    .and_then(|_| status(state_dir));
    drop(admin_password);
    drop(shutdown_password);
    result
}

fn clone_isolation(
    context: &crate::db_shutdown::IsolationContext<'_>,
) -> crate::db_shutdown::IsolationContext<'static> {
    let executable = context.install_root.join(r"runtime\mariadb\bin\mysqld.exe");
    crate::db_shutdown::IsolationContext {
        install_root: Box::leak(context.install_root.to_path_buf().into_boxed_path()),
        user_data_root: Box::leak(context.user_data_root.to_path_buf().into_boxed_path()),
        executable: Box::leak(executable.into_boxed_path()),
        config_path: Box::leak(context.config_path.to_path_buf().into_boxed_path()),
        port: context.port,
        identity_port: context.identity_port,
        expected_server_identity: Box::leak(
            context
                .expected_server_identity
                .to_string()
                .into_boxed_str(),
        ),
    }
}

fn safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Creates the isolated test database and the least-privilege application and
/// probe accounts. All passwords come from the DPAPI store; only the transient
/// administrator password is read from stdin and it is dropped immediately.
fn load_account_credentials(
    state_dir: &Path,
    install_id: &str,
) -> Result<crate::db_accounts::AccountCredentials, ProvisionError> {
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    let admin = secrets
        .load_db_admin_password(install_id)
        .map_err(|_| ProvisionError::AdminCredentialUnavailable)?
        .ok_or(ProvisionError::AdminCredentialUnavailable)?;
    let app = secrets
        .load_app_db_password(install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;
    let probe = secrets
        .load_db_probe_password(install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;
    let shutdown = secrets
        .load_db_shutdown_password(install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;
    Ok(crate::db_accounts::AccountCredentials {
        admin,
        app,
        probe,
        shutdown,
    })
}

fn validated_identity_for_db(
    state_dir: &Path,
) -> Result<crate::mariadb_identity::MariaDbIdentity, ProvisionError> {
    let identity = crate::mariadb_identity::load(state_dir)
        .ok()
        .flatten()
        .ok_or(ProvisionError::StateUnavailable)?;
    crate::db_accounts::validate_target(crate::db_accounts::EXPECTED_HOST, identity.port)
        .map_err(|_| ProvisionError::DatabaseTargetInvalid)?;
    Ok(identity)
}

/// Emits a fixed, secret-free diagnostic line before mapping to the public
/// error token. No driver message, SQL text, or credential value is printed.
fn db_error(error: crate::db_accounts::DbAccountError) -> ProvisionError {
    eprintln!("db_diagnostic {}", error.diagnostic());
    map_db_error(error)
}

fn map_db_error(error: crate::db_accounts::DbAccountError) -> ProvisionError {
    use crate::db_accounts::DbAccountError as E;
    match error {
        E::InvalidTarget => ProvisionError::DatabaseTargetInvalid,
        E::IdentityMismatch => ProvisionError::StateUnavailable,
        E::CredentialMissing => ProvisionError::AdminCredentialUnavailable,
        E::InvalidAccountIdentifier => ProvisionError::InvalidCredential,
        E::UnexpectedResponse { .. } => ProvisionError::DbUnexpectedResponse,
        E::DriverMappingFailed { .. } => ProvisionError::DbDriverMappingFailed,
        E::OperationFailed { operation, .. } => match operation {
            crate::db_accounts::DbOperation::Connect => ProvisionError::DbConnectionFailed,
            crate::db_accounts::DbOperation::VerifyServerIdentity => {
                ProvisionError::BootstrapIdentityMismatch
            }
            crate::db_accounts::DbOperation::CreateDatabase => {
                ProvisionError::DbCreateDatabaseFailed
            }
            crate::db_accounts::DbOperation::CreateAppAccount => {
                ProvisionError::DbCreateAppAccountFailed
            }
            crate::db_accounts::DbOperation::CreateProbeAccount => {
                ProvisionError::DbCreateProbeAccountFailed
            }
            crate::db_accounts::DbOperation::CreateShutdownAccount => {
                ProvisionError::DbCreateShutdownAccountFailed
            }
            crate::db_accounts::DbOperation::GrantAppPrivileges => ProvisionError::DbGrantAppFailed,
            crate::db_accounts::DbOperation::GrantProbePrivileges => {
                ProvisionError::DbGrantProbeFailed
            }
            crate::db_accounts::DbOperation::GrantShutdownPrivileges => {
                ProvisionError::DbGrantShutdownFailed
            }
            crate::db_accounts::DbOperation::VerifyAppGrants => ProvisionError::DbVerifyAppFailed,
            crate::db_accounts::DbOperation::VerifyProbeGrants => {
                ProvisionError::DbVerifyProbeFailed
            }
            crate::db_accounts::DbOperation::VerifyShutdownGrants => {
                ProvisionError::DbVerifyShutdownFailed
            }
        },
    }
}

/// Provisions the isolated database and least-privilege accounts using the
/// protected DbAdmin credential. No password is requested from the owner.
pub fn provision_db_accounts(
    state_dir: &Path,
    admin_username: &str,
    app_username: &str,
    database: &str,
) -> Result<ProvisionStatus, ProvisionError> {
    if !safe_identifier(admin_username)
        || !safe_identifier(app_username)
        || !safe_identifier(database)
    {
        return Err(ProvisionError::InvalidCredential);
    }
    let identity = validated_identity_for_db(state_dir)?;
    let install_id = install_for(state_dir)?;
    let credentials = load_account_credentials(state_dir, &install_id)?;
    let executor = crate::db_accounts::MysqlDbAccountExecutor;
    let evidence = crate::db_accounts::provision_accounts(
        &identity,
        admin_username,
        app_username,
        database,
        &credentials,
        &executor,
    )
    .map_err(db_error)?;
    drop(credentials);
    for (account, grant) in evidence {
        println!("db_grants {} {}", account, grant);
    }
    status(state_dir)
}

/// Verifies effective grants using the protected DbAdmin credential and the
/// same explicit target validation as account provisioning.
pub fn verify_db_grants(state_dir: &Path, admin_username: &str) -> Result<(), ProvisionError> {
    if !safe_identifier(admin_username) {
        return Err(ProvisionError::InvalidCredential);
    }
    let identity = validated_identity_for_db(state_dir)?;
    let install_id = install_for(state_dir)?;
    let admin_password = RuntimeSecrets::for_state_dir(state_dir)
        .load_db_admin_password(&install_id)
        .map_err(|_| ProvisionError::AdminCredentialUnavailable)?
        .ok_or(ProvisionError::AdminCredentialUnavailable)?;
    let executor = crate::db_accounts::MysqlDbAccountExecutor;
    executor
        .verify_identity(
            crate::db_accounts::EXPECTED_HOST,
            identity.port,
            admin_username,
            &admin_password,
            &identity.expected_server_identity,
        )
        .map_err(db_error)?;
    for account in [
        "applymate_app".to_string(),
        "applymate_probe".to_string(),
        identity.shutdown_username.clone(),
    ] {
        let operation = match account.as_str() {
            "applymate_app" => crate::db_accounts::DbOperation::VerifyAppGrants,
            "applymate_probe" => crate::db_accounts::DbOperation::VerifyProbeGrants,
            _ => crate::db_accounts::DbOperation::VerifyShutdownGrants,
        };
        let grants = executor
            .grants(
                crate::db_accounts::EXPECTED_HOST,
                identity.port,
                admin_username,
                &admin_password,
                &account,
                operation,
            )
            .map_err(db_error)?;
        crate::db_accounts::verify_grants(
            &account,
            &grants,
            "applymate",
            &identity.shutdown_username,
            operation,
        )
        .map_err(db_error)?;
        for grant in grants {
            println!(
                "db_grants {} {}",
                account,
                crate::db_accounts::redact_grant(&grant)
            );
        }
    }
    drop(admin_password);
    Ok(())
}
fn identity_equal_ignoring_time(
    left: &crate::mariadb_identity::MariaDbIdentity,
    right: &crate::mariadb_identity::MariaDbIdentity,
) -> bool {
    left.schema == right.schema
        && left.install_root == right.install_root
        && left.user_data_root == right.user_data_root
        && left.config_path == right.config_path
        && left.port == right.port
        && left.shutdown_username == right.shutdown_username
        && left.expected_server_identity == right.expected_server_identity
}

/// Creates the non-secret MariaDB identity record from explicit isolated
/// paths and target. Never derives a port or path from machine defaults.
pub fn provision_mariadb_identity(
    state_dir: &Path,
    host: &str,
    port: u16,
    install_root: &Path,
    user_data_root: &Path,
    isolated_root: &Path,
    config_path: &Path,
    data_dir: &Path,
    server_identity: &str,
) -> Result<(), ProvisionError> {
    let candidate = crate::mariadb_identity::MariaDbIdentity::from_explicit(
        host,
        port,
        install_root,
        user_data_root,
        isolated_root,
        config_path,
        data_dir,
        "applymate_shutdown",
        server_identity,
    )
    .map_err(|error| match error {
        crate::mariadb_identity::IdentityError::IoFailed => ProvisionError::StateUnavailable,
        _ => ProvisionError::DatabaseTargetInvalid,
    })?;

    // The record must be bound to this state directory's install identity.
    let _install_id = install_for(state_dir)?;
    let state = crate::identity::canonicalize_path_string(&state_dir.to_string_lossy());
    let user_data = crate::identity::canonicalize_path_string(&user_data_root.to_string_lossy());
    if state != user_data {
        return Err(ProvisionError::DatabaseTargetInvalid);
    }

    match crate::mariadb_identity::load(state_dir) {
        Ok(Some(existing)) => {
            if identity_equal_ignoring_time(&existing, &candidate) {
                Ok(())
            } else {
                Err(ProvisionError::IdentityConflict)
            }
        }
        Ok(None) => crate::mariadb_identity::store(state_dir, &candidate)
            .map_err(|_| ProvisionError::StateUnavailable),
        Err(_) => Err(ProvisionError::StateUnavailable),
    }
}

pub fn shutdown_mariadb(state_dir: &Path) -> Result<(), ProvisionError> {
    shutdown_mariadb_with(
        state_dir,
        &crate::db_shutdown::MysqlShutdownTransport,
        |port| {
            crate::port::inspect_listeners(port)
                .map(|listeners| listeners.is_empty())
                .unwrap_or(true)
        },
    )
}

/// Testable shutdown implementation. Accepts an injectable transport and port
/// checker so unit tests can exercise the logic without a live MariaDB.
pub fn shutdown_mariadb_with<T, F>(
    state_dir: &Path,
    transport: &T,
    port_is_free: F,
) -> Result<(), ProvisionError>
where
    T: crate::db_shutdown::DbShutdownTransport,
    F: Fn(u16) -> bool,
{
    let identity = crate::mariadb_identity::load(state_dir)
        .ok()
        .flatten()
        .ok_or(ProvisionError::StateUnavailable)?;
    if !crate::port_alloc::MARIADB_PORTS.contains(&identity.port) {
        return Err(ProvisionError::StateUnavailable);
    }
    let install_id = install_for(state_dir)?;
    let password = RuntimeSecrets::for_state_dir(state_dir)
        .load_db_shutdown_password(&install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;
    let config = DbShutdownConfig {
        port: identity.port,
        username: identity.shutdown_username.clone(),
        password,
        database: String::new(),
        expected_server_identity: identity.expected_server_identity.clone(),
        connect_timeout_ms: 5_000,
    };
    // Map transport errors to distinct diagnostic codes instead of collapsing
    // every failure into StateUnavailable.
    transport.shutdown(&config).map_err(|error| match error {
        crate::db_shutdown::ShutdownError::IsolationFailed => ProvisionError::DatabaseTargetInvalid,
        crate::db_shutdown::ShutdownError::CredentialMissing => {
            ProvisionError::AdminCredentialUnavailable
        }
        crate::db_shutdown::ShutdownError::ConnectFailed => ProvisionError::DbConnectionFailed,
        crate::db_shutdown::ShutdownError::IdentityMismatch => {
            ProvisionError::BootstrapIdentityMismatch
        }
        crate::db_shutdown::ShutdownError::QueryFailed => ProvisionError::DbUnexpectedResponse,
        crate::db_shutdown::ShutdownError::ExitUnverified => ProvisionError::DbShutdownStillRunning,
    })?;

    // The transport returning Ok means the SHUTDOWN command was accepted (the
    // expected connection drop is treated as success). Now verify that the
    // target process actually exited by polling the port with a bounded timeout.
    // We do not force-kill; if the process remains alive, report failure.
    let timeout_ms: u64 = 1_000;
    let poll_ms: u64 = 200;
    let mut elapsed: u64 = 0;
    loop {
        if port_is_free(config.port) {
            return Ok(());
        }
        if elapsed >= timeout_ms {
            return Err(ProvisionError::DbShutdownStillRunning);
        }
        std::thread::sleep(std::time::Duration::from_millis(poll_ms));
        elapsed += poll_ms;
    }
}

/// Stores the owner-supplied isolated MariaDB administrative password.
///
/// The value is read through the echo-suppressed stdin seam (a local hidden
/// terminal prompt), stored only in the CurrentUser DPAPI store, and never
/// printed, logged, or placed in argv/environment/plaintext files.
pub fn provision_db_admin<I: SecretInput>(
    state_dir: &Path,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    match secrets.load_db_admin_password(&install_id) {
        Ok(None) => {}
        Ok(Some(_)) => return Err(ProvisionError::AlreadyProvisioned),
        Err(SecretStoreError::InstallIdMismatch) => return Err(ProvisionError::StateUnavailable),
        Err(_) => return Err(ProvisionError::StateUnavailable),
    }
    let password = input.read_secret()?;
    if password.is_empty() {
        drop(password);
        return Err(ProvisionError::InvalidCredential);
    }
    let result = secrets
        .create_db_admin_password(&install_id, 1, &password)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(password);
    result
}

fn bootstrap_error(error: BootstrapError) -> ProvisionError {
    match error {
        BootstrapError::InvalidTarget => ProvisionError::BootstrapInvalidTarget,
        BootstrapError::VerificationFailed | BootstrapError::IdentityMismatch => {
            ProvisionError::BootstrapIdentityMismatch
        }
        BootstrapError::CredentialConflict => ProvisionError::AlreadyProvisioned,
        BootstrapError::CredentialUnavailable | BootstrapError::StateUnavailable => {
            ProvisionError::StateUnavailable
        }
        BootstrapError::SecretWriteFailed => ProvisionError::SecretStoreFailed,
        BootstrapError::WeakPassword => ProvisionError::InvalidCredential,
        BootstrapError::SqlFailed => ProvisionError::BootstrapSyncFailed,
    }
}

fn bootstrap_outcome(
    state_dir: &Path,
    outcome: BootstrapOutcome,
) -> Result<ProvisionStatus, ProvisionError> {
    match outcome {
        BootstrapOutcome::Complete => status(state_dir),
        // The protected candidate exists but the live root password was not
        // changed. This is never reported as a finished bootstrap.
        BootstrapOutcome::DpapiWrittenSyncPending => Err(ProvisionError::BootstrapSyncFailed),
    }
}

/// Bootstraps a fresh isolated root credential from one hidden input.
pub fn bootstrap_mariadb_root<I: SecretInput>(
    state_dir: &Path,
    host: &str,
    port: u16,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let sink = RuntimeAdminSecretSink::new(state_dir.to_path_buf());
    let executor = MysqlRootBootstrapExecutor;
    let outcome =
        crate::mariadb_bootstrap::bootstrap_root(&install_id, host, port, input, &executor, &sink)
            .map_err(bootstrap_error)?;
    bootstrap_outcome(state_dir, outcome)
}

/// Explicit owner-authorized resume after an interrupted root bootstrap.
/// Reuses the protected candidate and never reads a new password.
pub fn resume_mariadb_root_bootstrap(
    state_dir: &Path,
    host: &str,
    port: u16,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let sink = RuntimeAdminSecretSink::new(state_dir.to_path_buf());
    let executor = MysqlRootBootstrapExecutor;
    let outcome = crate::mariadb_bootstrap::resume_root(&install_id, host, port, &executor, &sink)
        .map_err(bootstrap_error)?;
    bootstrap_outcome(state_dir, outcome)
}

/// Safely replaces one existing protected administrative password.
///
/// The current record is fully validated (existence, kind, envelope, install
/// id, DPAPI payload) and its revision is read before any input is accepted.
/// The next revision is computed with a checked add. The old record is never
/// deleted first; the store's validated atomic `replace` commits the new value.
pub fn replace_db_admin<I: SecretInput>(
    state_dir: &Path,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);

    // Validate the current record before reading any new secret material.
    let current = secrets
        .load_db_admin_password(&install_id)
        .map_err(|error| match error {
            SecretStoreError::InstallIdMismatch => ProvisionError::StateUnavailable,
            _ => ProvisionError::SecretStoreFailed,
        })?
        .ok_or(ProvisionError::StateUnavailable)?;
    if current.is_empty() {
        drop(current);
        return Err(ProvisionError::SecretStoreFailed);
    }
    drop(current);

    let revision = secrets
        .db_admin_revision(&install_id)
        .map_err(|_| ProvisionError::SecretStoreFailed)?
        .ok_or(ProvisionError::StateUnavailable)?;
    let next_revision = revision
        .checked_add(1)
        .ok_or(ProvisionError::SecretStoreFailed)?;

    let password = input.read_secret()?;
    if password.is_empty() {
        drop(password);
        return Err(ProvisionError::InvalidCredential);
    }
    let result = secrets
        .replace_db_admin_password(&install_id, next_revision, &password)
        .map_err(|error| match error {
            SecretStoreError::InstallIdMismatch => ProvisionError::StateUnavailable,
            SecretStoreError::NotFound | SecretStoreError::InvalidRevision => {
                ProvisionError::StateUnavailable
            }
            _ => ProvisionError::SecretStoreFailed,
        })
        .and_then(|_| status(state_dir));
    drop(password);
    result
}

/// Generates a fresh shutdown password internally and replaces the existing
/// protected record. The previous record is read and validated first.
pub fn provision_db_shutdown_generated(
    state_dir: &Path,
) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    let existing = secrets
        .load_db_shutdown_password(&install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?;
    let revision = existing.as_ref().map(|_| 2u64).unwrap_or(1u64);
    drop(existing);
    let bytes = crate::win::random_bytes(32).map_err(|_| ProvisionError::SecretStoreFailed)?;
    let password = crate::auth::hex_encode(&bytes);
    let result = if revision == 1 {
        secrets.create_db_shutdown_password(&install_id, 1, &password)
    } else {
        secrets.replace_db_shutdown_password(&install_id, 2, &password)
    }
    .map_err(|_| ProvisionError::SecretStoreFailed)
    .and_then(|_| status(state_dir));
    drop(password);
    result
}

/// Provisions the shutdown account using the admin credential held in the
/// protected store. No password is accepted via argv or environment.
pub fn provision_db_shutdown_account_from_admin_record<
    E: crate::db_shutdown::ShutdownSqlExecutor + crate::db_accounts::DbAccountExecutor,
>(
    state_dir: &Path,
    executor: &E,
) -> Result<ProvisionStatus, ProvisionError> {
    let identity = validated_identity_for_db(state_dir)?;
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    let admin_password = secrets
        .load_db_admin_password(&install_id)
        .map_err(|_| ProvisionError::AdminCredentialUnavailable)?
        .ok_or(ProvisionError::AdminCredentialUnavailable)?;
    let shutdown_password = secrets
        .load_db_shutdown_password(&install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;

    // Verify the connected server identity before any account alteration.
    executor
        .verify_identity(
            crate::db_accounts::EXPECTED_HOST,
            identity.port,
            "root",
            &admin_password,
            &identity.expected_server_identity,
        )
        .map_err(db_error)?;
    let context = crate::db_shutdown::IsolationContext {
        install_root: std::path::Path::new(&identity.install_root),
        user_data_root: std::path::Path::new(&identity.user_data_root),
        executable: std::path::Path::new(""),
        config_path: std::path::Path::new(&identity.config_path),
        port: identity.port,
        identity_port: identity.port,
        expected_server_identity: &identity.expected_server_identity,
    };
    let result = crate::db_shutdown::IsolatedAccountProvisioner {
        isolation: clone_isolation(&context),
        executor,
    }
    .provision(
        &identity.shutdown_username,
        "root",
        &admin_password,
        &shutdown_password,
    )
    .map_err(|_| ProvisionError::InvalidCredential)
    .and_then(|_| {
        let grants = executor
            .grants(
                crate::db_accounts::EXPECTED_HOST,
                identity.port,
                "root",
                &admin_password,
                &identity.shutdown_username,
                crate::db_accounts::DbOperation::VerifyShutdownGrants,
            )
            .map_err(db_error)?;
        crate::db_accounts::verify_grants(
            &identity.shutdown_username,
            &grants,
            "applymate",
            &identity.shutdown_username,
            crate::db_accounts::DbOperation::VerifyShutdownGrants,
        )
        .map_err(db_error)?;
        status(state_dir)
    });
    drop(admin_password);
    drop(shutdown_password);
    result
}

/// Protects the least-privilege Laravel application database password.
///
/// The password is read through the echo-suppressed stdin seam and stored only
/// in the CurrentUser DPAPI secret store. The username/database pair is
/// non-secret configuration metadata and is returned in the fixed status line.
pub fn provision_app_db<I: SecretInput>(
    state_dir: &Path,
    username: &str,
    database: &str,
    input: &mut I,
) -> Result<ProvisionStatus, ProvisionError> {
    if username.trim().is_empty()
        || database.trim().is_empty()
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || !database
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(ProvisionError::InvalidCredential);
    }
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    match secrets.load_app_db_password(&install_id) {
        Ok(None) => {}
        Ok(Some(_)) => return Err(ProvisionError::AlreadyProvisioned),
        Err(_) => return Err(ProvisionError::StateUnavailable),
    }
    let password = input.read_secret()?;
    if password.is_empty() {
        drop(password);
        return Err(ProvisionError::InvalidCredential);
    }
    let result = secrets
        .create_app_db_password(&install_id, 1, &password)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(password);
    result
}

/// Initial APP_KEY provisioning. Refuses to overwrite an existing key.
pub fn provision_app_key(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    // An orphan previous record means state is not a clean pre-rotation state.
    // Refuse rather than silently writing a new current key alongside it.
    match secrets.load_previous_app_key(&install_id) {
        Ok(None) => {}
        Ok(Some(_)) => return Err(ProvisionError::StateUnavailable),
        Err(_) => return Err(ProvisionError::StateUnavailable),
    }
    match secrets.load_app_key(&install_id) {
        Ok(None) => {}
        Ok(Some(_)) => return Err(ProvisionError::AlreadyProvisioned),
        Err(_) => return Err(ProvisionError::StateUnavailable),
    }
    let key = crate::app_key::generate_app_key().map_err(|_| ProvisionError::RotationFailed)?;
    let result = secrets
        .create_app_key(&install_id, 1, &key)
        .map_err(|_| ProvisionError::AlreadyProvisioned)
        .and_then(|_| status(state_dir));
    drop(key);
    result
}

/// Manual, owner-authorized rotation. Promotes the current key to the single
/// previous-key record and installs a newly generated current key.
///
/// The promotion is committed as one staged transaction: a failure never leaves
/// a partially rotated state, and an interrupted rotation is detected on the
/// next invocation instead of being overwritten.
pub fn rotate_app_key(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    match secrets.app_key_rotation_state(&install_id) {
        AppKeyRotationState::Stable => {}
        AppKeyRotationState::Completed => return Err(ProvisionError::PreviousKeyExists),
        AppKeyRotationState::Interrupted => return Err(ProvisionError::RotationInterrupted),
        AppKeyRotationState::Missing | AppKeyRotationState::Invalid => {
            return Err(ProvisionError::StateUnavailable)
        }
    }
    let revision = secrets
        .app_key_revision(&install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?
        .ok_or(ProvisionError::StateUnavailable)?;
    let next_revision = revision
        .checked_add(1)
        .ok_or(ProvisionError::RotationFailed)?;
    let next = crate::app_key::generate_app_key().map_err(|_| ProvisionError::RotationFailed)?;
    secrets
        .rotate_app_key_to_previous(&install_id, next_revision, &next)
        .map_err(|error| match error {
            SecretStoreError::PreviousExists => ProvisionError::PreviousKeyExists,
            SecretStoreError::RotationRollbackFailed => ProvisionError::RotationInterrupted,
            SecretStoreError::InvalidRevision
            | SecretStoreError::InvalidPayload
            | SecretStoreError::ReplaceFailed => ProvisionError::RotationFailed,
            _ => ProvisionError::SecretStoreFailed,
        })?;
    drop(next);
    status(state_dir)
}

/// Explicit removal of the previous key after owner verification.
///
/// This is the approved removal action for a *completed* rotation. It is not a
/// recovery path: use [`recover_interrupted_rotation`] for an interrupted one.
pub fn clear_previous_app_key(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    RuntimeSecrets::for_state_dir(state_dir)
        .delete_previous_app_key(&install_id)
        .map_err(|_| ProvisionError::StateUnavailable)?;
    status(state_dir)
}

/// Recovers only the interrupted-rotation state: current and previous hold the
/// same key because the current record was never replaced. Both records must
/// validate and be equal; anything else fails closed without deleting a key.
pub fn recover_interrupted_rotation(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    RuntimeSecrets::for_state_dir(state_dir)
        .recover_interrupted_rotation(&install_id)
        .map_err(|error| match error {
            SecretStoreError::NotInterrupted | SecretStoreError::NotFound => {
                ProvisionError::RotationNotInterrupted
            }
            SecretStoreError::InstallIdMismatch => ProvisionError::StateUnavailable,
            _ => ProvisionError::SecretStoreFailed,
        })?;
    status(state_dir)
}

fn classify<T>(
    result: Result<Option<T>, crate::protected_secret::SecretStoreError>,
) -> RecordStatus {
    match result {
        Ok(Some(_)) => RecordStatus::Present,
        Ok(None) => RecordStatus::Missing,
        Err(crate::protected_secret::SecretStoreError::InstallIdMismatch) => {
            RecordStatus::InstallMismatch
        }
        Err(_) => RecordStatus::Invalid,
    }
}

/// Reports presence/validity only. No secret value is returned.
pub fn status(state_dir: &Path) -> Result<ProvisionStatus, ProvisionError> {
    let install_id = install_for(state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(state_dir);
    Ok(ProvisionStatus {
        worker_token: classify(secrets.load_worker_token(&install_id)),
        db_probe: classify(secrets.load_db_probe_password(&install_id)),
        runtime_control: classify(secrets.load_runtime_control_secret(&install_id)),
        db_shutdown: classify(secrets.load_db_shutdown_password(&install_id)),
        app_key: classify(secrets.load_app_key(&install_id)),
        previous_app_key: classify(secrets.load_previous_app_key(&install_id)),
        app_key_rotation: secrets.app_key_rotation_state(&install_id),
    })
}

/// Fixed, secret-free CLI output.
pub fn format_status(status: &ProvisionStatus) -> String {
    fn token(value: RecordStatus) -> &'static str {
        match value {
            RecordStatus::Present => "present",
            RecordStatus::Missing => "missing",
            RecordStatus::Invalid => "invalid",
            RecordStatus::InstallMismatch => "install_mismatch",
        }
    }
    format!(
        "worker_token={} db_probe={} runtime_control={} db_shutdown={} app_key={} previous_app_key={} app_key_rotation={}",
        token(status.worker_token),
        token(status.db_probe),
        token(status.runtime_control),
        token(status.db_shutdown),
        token(status.app_key),
        token(status.previous_app_key),
        status.app_key_rotation.as_str()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const INSTALL: &str = "0123456789abcdef";
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct MockSecretInput {
        value: String,
    }

    impl SecretInput for MockSecretInput {
        fn read_secret(&mut self) -> Result<String, ProvisionError> {
            Ok(self.value.clone())
        }
    }

    fn state_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "applymate-provision-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("state dir");
        dir
    }

    fn seed_install(dir: &Path) {
        let dacl = crate::win::CurrentUserDacl::new().expect("dacl");
        crate::win::create_private_dir(dir, &dacl).expect("state dir");
        let path = dir.join("install.id");
        let bytes = b"install_id=0123456789abcdef\n";
        let handle = crate::win::create_private_file(&path, &dacl).expect("install file");
        crate::win::write_all_sync(&handle, bytes).expect("write install");
        crate::win::flush_file(&handle).expect("flush install");
    }

    fn synthetic_token() -> String {
        encode_urlsafe(&[7u8; TOKEN_BYTES])
    }

    #[test]
    fn csprng_token_has_expected_length_and_format() {
        let first = generate_worker_token().expect("token");
        let second = generate_worker_token().expect("token");
        for token in [&first, &second] {
            assert_eq!(token.len(), 43);
            assert!(valid_token_format(token));
            assert_eq!(decode_urlsafe(token).expect("decode").len(), TOKEN_BYTES);
        }
        assert_ne!(first, second, "CSPRNG must not repeat");
    }

    #[test]
    fn worker_token_provisioning_and_reload() {
        let dir = state_dir();
        seed_install(&dir);
        let result =
            provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("provision");
        assert_eq!(result.worker_token, RecordStatus::Present);
        let token = RuntimeSecrets::for_state_dir(&dir)
            .load_worker_token(INSTALL)
            .expect("load")
            .expect("present");
        assert!(valid_token_format(&token));
    }

    #[test]
    fn existing_token_prevents_duplicate_provisioning() {
        let dir = state_dir();
        seed_install(&dir);
        provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("first");
        assert_eq!(
            provision_worker_token_with(&dir, INSTALL, &synthetic_token()).unwrap_err(),
            ProvisionError::AlreadyProvisioned
        );
    }

    #[test]
    fn corrupt_existing_record_fails_closed() {
        let dir = state_dir();
        seed_install(&dir);
        provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("first");
        let path = dir.join("secrets").join("worker_token.v1.bin");
        std::fs::write(&path, b"corrupt").expect("corrupt");
        assert_eq!(
            provision_worker_token_with(&dir, INSTALL, &synthetic_token()).unwrap_err(),
            ProvisionError::AlreadyProvisioned
        );
        assert_eq!(
            status(&dir).expect("status").worker_token,
            RecordStatus::Invalid
        );
    }

    #[test]
    fn wrong_install_id_fails_closed() {
        let dir = state_dir();
        seed_install(&dir);
        provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("provision");
        let install_id = install_for(&dir).expect("install");
        assert_ne!(install_id, "ffffffffffffffff");
        assert!(matches!(
            RuntimeSecrets::for_state_dir(&dir).load_worker_token("ffffffffffffffff"),
            Err(crate::protected_secret::SecretStoreError::InstallIdMismatch)
        ));
    }

    #[test]
    fn synthetic_worker_token_is_stored_via_typed_operation() {
        let dir = state_dir();
        seed_install(&dir);
        let token = synthetic_token();
        provision_worker_token_with(&dir, INSTALL, &token).expect("provision");
        let loaded = RuntimeSecrets::for_state_dir(&dir)
            .load_worker_token(INSTALL)
            .expect("load")
            .expect("present");
        assert_eq!(loaded, token);
    }

    #[test]
    fn db_credential_provisioning_and_reload() {
        let dir = state_dir();
        seed_install(&dir);
        let mut input = MockSecretInput {
            value: "synthetic-db-password".to_string(),
        };
        let result = provision_db_probe(&dir, "applymate_probe", "applymate", "10.11", &mut input)
            .expect("provision");
        assert_eq!(result.db_probe, RecordStatus::Present);
        assert_eq!(
            RuntimeSecrets::for_state_dir(&dir)
                .load_db_probe_password(INSTALL)
                .expect("load")
                .as_deref(),
            Some("synthetic-db-password")
        );
    }

    #[test]
    fn invalid_db_credentials_are_rejected() {
        let dir = state_dir();
        seed_install(&dir);
        for (username, password) in [("root", "pw"), ("applymate_probe", "")] {
            let mut input = MockSecretInput {
                value: password.to_string(),
            };
            assert_eq!(
                provision_db_probe(&dir, username, "applymate", "10.11", &mut input).unwrap_err(),
                ProvisionError::InvalidCredential
            );
        }
        assert_eq!(
            status(&dir).expect("status").db_probe,
            RecordStatus::Missing
        );
    }

    #[test]
    fn existing_db_credential_cannot_be_silently_replaced() {
        let dir = state_dir();
        seed_install(&dir);
        let mut input = MockSecretInput {
            value: "synthetic-db-password".to_string(),
        };
        provision_db_probe(&dir, "applymate_probe", "applymate", "10.11", &mut input)
            .expect("first");
        let mut replacement = MockSecretInput {
            value: "second-password".to_string(),
        };
        assert_eq!(
            provision_db_probe(
                &dir,
                "applymate_probe",
                "applymate",
                "10.11",
                &mut replacement
            )
            .unwrap_err(),
            ProvisionError::AlreadyProvisioned
        );
        assert_eq!(
            RuntimeSecrets::for_state_dir(&dir)
                .load_db_probe_password(INSTALL)
                .expect("load")
                .as_deref(),
            Some("synthetic-db-password")
        );
    }

    #[test]
    fn shutdown_identity_is_persisted_and_loaded_consistently() {
        let dir = state_dir();
        seed_install(&dir);
        let root = dir.join("layout");
        let install = root.join("install");
        for sub in [
            "runtime/mariadb/bin",
            "runtime/php",
            "runtime/python",
            "app/backend",
            "app/worker",
        ] {
            std::fs::create_dir_all(install.join(sub)).expect("dir");
        }
        for file in [
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/php/php.exe",
            "runtime/python/python.exe",
        ] {
            std::fs::write(install.join(file), b"").expect("file");
        }
        let data = root.join("data");
        std::fs::create_dir_all(&data).expect("data");
        let args = vec![
            "--install-root".to_string(),
            install.to_string_lossy().into_owned(),
        ];
        let layout = InstallLayout::from_args(&args).expect("layout");
        let mut input = MockSecretInput {
            value: "shutdown-secret".to_string(),
        };
        let status = provision_db_shutdown(
            &dir,
            "applymate_shutdown",
            "10.11.6-MariaDB",
            Some(install.clone()),
            &mut input,
        )
        .expect("provision");
        assert_eq!(status.db_shutdown, RecordStatus::Present);
        let identity = crate::mariadb_identity::load(&dir)
            .expect("load")
            .expect("present");
        assert_eq!(identity.expected_server_identity, "10.11.6-MariaDB");
        assert_eq!(identity.shutdown_username, "applymate_shutdown");
        assert!(identity.matches_paths(&layout));
        assert!(!format!("{:?}", identity).contains("shutdown-secret"));
    }

    #[test]
    fn shutdown_account_provisioning_uses_injected_executor_only() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_admin_password(INSTALL, 1, "transient-admin")
            .expect("admin");
        secrets
            .create_db_shutdown_password(INSTALL, 1, "shutdown-secret")
            .expect("shutdown");
        let executor = ShutdownProvisionFake::default();
        provision_db_shutdown_account_from_admin_record(&dir, &executor)
            .expect("account provisioning");
        let sql = executor.statements.lock().expect("sql").clone();
        assert!(sql
            .iter()
            .any(|statement| statement.contains("CREATE USER IF NOT EXISTS")));
        assert!(sql
            .iter()
            .any(|statement| statement.contains("GRANT SHUTDOWN ON *.*")));
        assert!(sql
            .iter()
            .all(|statement| !statement.contains("ALL PRIVILEGES")));
        assert_eq!(
            executor.verify.lock().expect("verify").as_slice(),
            &[("127.0.0.1".to_string(), 3308)]
        );
    }

    #[test]
    fn app_key_provisioning_rotation_and_explicit_removal() {
        let dir = state_dir();
        seed_install(&dir);
        let first = provision_app_key(&dir).expect("initial provision");
        assert_eq!(first.app_key, RecordStatus::Present);
        assert_eq!(first.previous_app_key, RecordStatus::Missing);
        assert!(provision_app_key(&dir).is_err(), "refuse overwrite");

        let rotated = rotate_app_key(&dir).expect("rotation");
        assert_eq!(rotated.app_key, RecordStatus::Present);
        assert_eq!(rotated.previous_app_key, RecordStatus::Present);
        assert_eq!(rotated.app_key_rotation, AppKeyRotationState::Completed);
        assert_eq!(
            rotate_app_key(&dir).unwrap_err(),
            ProvisionError::PreviousKeyExists,
            "refuse a second rotation while one previous key exists"
        );

        let cleared = clear_previous_app_key(&dir).expect("explicit removal");
        assert_eq!(cleared.previous_app_key, RecordStatus::Missing);
        assert_eq!(cleared.app_key_rotation, AppKeyRotationState::Stable);
        let rendered = format!("{:?}", rotated);
        assert!(!rendered.contains("base64:"));
    }

    #[test]
    fn failed_rotation_rolls_back_and_keeps_the_current_key_usable() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let before = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");

        let current_path = dir.join("secrets").join("app_key.v1.bin");
        let _lock = crate::win::open_share_read_no_delete(&current_path).expect("lock");
        assert_eq!(
            rotate_app_key(&dir).unwrap_err(),
            ProvisionError::RotationFailed
        );
        drop(_lock);

        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(before)
        );
        assert!(secrets
            .load_previous_app_key(&install_id)
            .expect("previous")
            .is_none());
        assert_eq!(
            status(&dir).expect("status").app_key_rotation,
            AppKeyRotationState::Stable
        );
    }

    #[test]
    fn interrupted_rotation_is_detected_and_requires_explicit_recovery() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");

        // Simulate a crash between the two commit steps: previous == current.
        secrets
            .create_previous_app_key(&install_id, 1, &current)
            .expect("previous");

        assert_eq!(
            status(&dir).expect("status").app_key_rotation,
            AppKeyRotationState::Interrupted
        );
        assert_eq!(
            rotate_app_key(&dir).unwrap_err(),
            ProvisionError::RotationInterrupted
        );
        assert_eq!(
            provision_app_key(&dir).unwrap_err(),
            ProvisionError::StateUnavailable,
            "never overwrite an interrupted rotation"
        );
        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current)
        );

        clear_previous_app_key(&dir).expect("explicit recovery");
        let rotated = rotate_app_key(&dir).expect("rotation after recovery");
        assert_eq!(rotated.app_key_rotation, AppKeyRotationState::Completed);
    }

    /// Simulates a crash between the two rotation commits: previous == current.
    fn interrupt_rotation(dir: &Path) -> String {
        let secrets = RuntimeSecrets::for_state_dir(dir);
        let install_id = install_for(dir).expect("install id");
        let current = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");
        secrets
            .create_previous_app_key(&install_id, 1, &current)
            .expect("previous");
        current
    }

    #[test]
    fn recovery_accepts_only_the_interrupted_state_and_unblocks_rotation() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = interrupt_rotation(&dir);

        assert_eq!(
            status(&dir).expect("status").app_key_rotation,
            AppKeyRotationState::Interrupted
        );

        let recovered = recover_interrupted_rotation(&dir).expect("recovery");
        assert_eq!(recovered.app_key, RecordStatus::Present);
        assert_eq!(recovered.previous_app_key, RecordStatus::Missing);
        assert_eq!(recovered.app_key_rotation, AppKeyRotationState::Stable);
        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current.clone()),
            "current key must be untouched"
        );

        // A second recovery has nothing to do and fails closed.
        assert_eq!(
            recover_interrupted_rotation(&dir).unwrap_err(),
            ProvisionError::RotationNotInterrupted
        );
        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current.clone()),
            "a repeated recovery must not disturb the current key"
        );

        // Rotation is possible again afterwards.
        assert_eq!(
            rotate_app_key(&dir).expect("rotate").app_key_rotation,
            AppKeyRotationState::Completed
        );
    }

    #[test]
    fn recovery_never_deletes_a_distinct_previous_key() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        rotate_app_key(&dir).expect("completed rotation");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");
        let previous = secrets
            .load_previous_app_key(&install_id)
            .expect("load")
            .expect("present");

        assert_eq!(
            recover_interrupted_rotation(&dir).unwrap_err(),
            ProvisionError::RotationNotInterrupted
        );

        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current)
        );
        assert_eq!(
            secrets.load_previous_app_key(&install_id).expect("load"),
            Some(previous),
            "a distinct previous key must never be removed by recovery"
        );
    }

    #[test]
    fn recovery_fails_closed_when_the_current_record_is_corrupt() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = interrupt_rotation(&dir);

        std::fs::write(dir.join("secrets").join("app_key.v1.bin"), b"corrupt")
            .expect("corrupt current");

        assert!(recover_interrupted_rotation(&dir).is_err());
        // The previous record still holds the only readable copy and is retained.
        assert_eq!(
            secrets.load_previous_app_key(&install_id).expect("load"),
            Some(current)
        );
        assert!(dir.join("secrets").join("app_previous_key.v1.bin").exists());
    }

    #[test]
    fn recovery_fails_closed_when_the_previous_record_is_corrupt() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = interrupt_rotation(&dir);

        std::fs::write(
            dir.join("secrets").join("app_previous_key.v1.bin"),
            b"corrupt",
        )
        .expect("corrupt previous");

        assert!(recover_interrupted_rotation(&dir).is_err());
        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current)
        );
        assert!(dir.join("secrets").join("app_previous_key.v1.bin").exists());
    }

    #[test]
    fn recovery_rejects_install_mismatched_previous_record() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");
        secrets
            .create_previous_app_key("ffffffffffffffff", 1, &current)
            .expect("foreign previous");

        assert_eq!(
            recover_interrupted_rotation(&dir).unwrap_err(),
            ProvisionError::StateUnavailable
        );
        assert_eq!(
            secrets.load_app_key(&install_id).expect("load"),
            Some(current)
        );
        assert!(dir.join("secrets").join("app_previous_key.v1.bin").exists());
    }

    #[test]
    fn recovery_never_removes_the_previous_copy_when_current_is_missing() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = interrupt_rotation(&dir);

        std::fs::remove_file(dir.join("secrets").join("app_key.v1.bin")).expect("delete current");

        assert!(recover_interrupted_rotation(&dir).is_err());
        assert_eq!(
            secrets.load_previous_app_key(&install_id).expect("load"),
            Some(current),
            "recovery must never delete the last readable key"
        );
    }

    #[test]
    fn recovery_command_parses_with_state_dir_only() {
        let state = "--state-dir".to_string();
        let value = state_dir().to_string_lossy().to_string();
        assert!(is_provision_command("recover-app-key-rotation"));
        assert!(matches!(
            parse_provision_args("recover-app-key-rotation", &[state.clone(), value.clone()])
                .expect("parse"),
            ProvisionCommand::RecoverAppKeyRotation { .. }
        ));
        assert_eq!(
            parse_provision_args(
                "recover-app-key-rotation",
                &[state, value, "--username".to_string(), "u".to_string()]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
    }

    fn admin_path(dir: &Path) -> PathBuf {
        dir.join("secrets").join("db_admin.v1.bin")
    }

    fn seed_admin(dir: &Path, install_id: &str, revision: u64, value: &str) {
        RuntimeSecrets::for_state_dir(dir)
            .create_db_admin_password(install_id, revision, value)
            .expect("seed admin");
    }

    struct FailingSecretInput;

    impl SecretInput for FailingSecretInput {
        fn read_secret(&mut self) -> Result<String, ProvisionError> {
            Err(ProvisionError::InputFailed)
        }
    }

    #[test]
    fn replace_db_admin_rejects_missing_record() {
        let dir = state_dir();
        seed_install(&dir);
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert_eq!(
            replace_db_admin(&dir, &mut input).unwrap_err(),
            ProvisionError::StateUnavailable
        );
        assert!(!admin_path(&dir).exists());
    }

    #[test]
    fn replace_db_admin_succeeds_and_increments_revision_once() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let before = std::fs::read(admin_path(&dir)).expect("before");
        let mut input = MockSecretInput {
            value: "new-unique-password".to_string(),
        };
        let status = replace_db_admin(&dir, &mut input).expect("replace");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        assert_eq!(
            secrets
                .db_admin_revision(INSTALL)
                .expect("revision")
                .expect("present"),
            2
        );
        assert_eq!(
            secrets
                .load_db_admin_password(INSTALL)
                .expect("load")
                .as_deref(),
            Some("new-unique-password")
        );
        assert_ne!(std::fs::read(admin_path(&dir)).expect("after"), before);
        assert_eq!(status.app_key_rotation, AppKeyRotationState::Missing);
        let rendered = format!("{:?}", status);
        assert!(!rendered.contains("new-unique-password"));
        assert!(!rendered.contains("old-password"));
    }

    #[test]
    fn replace_db_admin_preserves_other_records() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_probe_password(INSTALL, 1, "probe-secret")
            .expect("probe");
        secrets
            .create_app_db_password(INSTALL, 1, "app-secret")
            .expect("app");
        let probe_path = dir.join("secrets").join("db_probe.v1.bin");
        let app_path = dir.join("secrets").join("app_db.v1.bin");
        let probe_before = std::fs::read(&probe_path).expect("probe before");
        let app_before = std::fs::read(&app_path).expect("app before");

        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        replace_db_admin(&dir, &mut input).expect("replace");

        assert_eq!(
            std::fs::read(&probe_path).expect("probe after"),
            probe_before
        );
        assert_eq!(std::fs::read(&app_path).expect("app after"), app_before);
        assert_eq!(
            secrets
                .load_db_probe_password(INSTALL)
                .expect("probe load")
                .as_deref(),
            Some("probe-secret")
        );
        assert_eq!(
            secrets
                .load_app_db_password(INSTALL)
                .expect("app load")
                .as_deref(),
            Some("app-secret")
        );
    }

    #[test]
    fn replace_db_admin_rejects_corrupt_record_without_modification() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let path = admin_path(&dir);
        std::fs::write(&path, b"corrupt").expect("corrupt");
        let before = std::fs::read(&path).expect("before");
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert!(replace_db_admin(&dir, &mut input).is_err());
        assert_eq!(std::fs::read(&path).expect("after"), before);
    }

    #[test]
    fn replace_db_admin_rejects_invalid_envelope_without_modification() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let path = admin_path(&dir);
        std::fs::write(&path, b"APPLYRM-SECRET\nnot-a-valid-envelope\n").expect("envelope");
        let before = std::fs::read(&path).expect("before");
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert!(replace_db_admin(&dir, &mut input).is_err());
        assert_eq!(std::fs::read(&path).expect("after"), before);
    }

    #[test]
    fn replace_db_admin_rejects_foreign_install_without_modification() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, "ffffffffffffffff", 1, "foreign-password");
        let path = admin_path(&dir);
        let before = std::fs::read(&path).expect("before");
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert_eq!(
            replace_db_admin(&dir, &mut input).unwrap_err(),
            ProvisionError::StateUnavailable
        );
        assert_eq!(std::fs::read(&path).expect("after"), before);
    }

    #[test]
    fn replace_db_admin_rejects_revision_overflow_and_preserves_record() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, u64::MAX, "old-password");
        let path = admin_path(&dir);
        let before = std::fs::read(&path).expect("before");
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert_eq!(
            replace_db_admin(&dir, &mut input).unwrap_err(),
            ProvisionError::SecretStoreFailed
        );
        assert_eq!(std::fs::read(&path).expect("after"), before);
        assert_eq!(
            RuntimeSecrets::for_state_dir(&dir)
                .db_admin_revision(INSTALL)
                .expect("revision"),
            Some(u64::MAX)
        );
    }

    #[test]
    fn replace_db_admin_preserves_original_when_input_fails() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let path = admin_path(&dir);
        let before = std::fs::read(&path).expect("before");
        let mut input = FailingSecretInput;
        assert_eq!(
            replace_db_admin(&dir, &mut input).unwrap_err(),
            ProvisionError::InputFailed
        );
        assert_eq!(std::fs::read(&path).expect("after"), before);
        assert_eq!(
            RuntimeSecrets::for_state_dir(&dir)
                .db_admin_revision(INSTALL)
                .expect("revision"),
            Some(1)
        );
    }

    #[test]
    fn initial_admin_provisioning_still_refuses_overwrite() {
        let dir = state_dir();
        seed_install(&dir);
        seed_admin(&dir, INSTALL, 1, "old-password");
        let mut input = MockSecretInput {
            value: "new-password".to_string(),
        };
        assert_eq!(
            provision_db_admin(&dir, &mut input).unwrap_err(),
            ProvisionError::AlreadyProvisioned
        );
        assert_eq!(
            RuntimeSecrets::for_state_dir(&dir)
                .load_db_admin_password(INSTALL)
                .expect("load")
                .as_deref(),
            Some("old-password")
        );
    }

    #[test]
    fn replace_db_admin_command_is_registered_with_state_dir_only() {
        let state = "--state-dir".to_string();
        let value = state_dir().to_string_lossy().to_string();
        assert!(is_provision_command("replace-db-admin"));
        assert!(matches!(
            parse_provision_args("replace-db-admin", &[state.clone(), value.clone()])
                .expect("parse"),
            ProvisionCommand::ReplaceDbAdmin { .. }
        ));
        assert_eq!(
            parse_provision_args(
                "replace-db-admin",
                &[state, value, "--username".to_string(), "root".to_string()]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
    }

    #[test]
    fn bootstrap_root_commands_parse_with_explicit_loopback_target() {
        let sd = "--state-dir".to_string();
        let dir = state_dir().to_string_lossy().to_string();
        let h = "--host".to_string();
        let host = "127.0.0.1".to_string();
        let p = "--port".to_string();
        let port = "3308".to_string();

        assert!(is_provision_command("bootstrap-mariadb-root"));
        assert!(is_provision_command("resume-mariadb-root-bootstrap"));
        assert!(matches!(
            parse_provision_args(
                "bootstrap-mariadb-root",
                &[
                    sd.clone(),
                    dir.clone(),
                    h.clone(),
                    host.clone(),
                    p.clone(),
                    port.clone()
                ]
            )
            .expect("parse"),
            ProvisionCommand::BootstrapMariaDbRoot { .. }
        ));
        assert!(matches!(
            parse_provision_args(
                "resume-mariadb-root-bootstrap",
                &[
                    sd.clone(),
                    dir.clone(),
                    h.clone(),
                    host.clone(),
                    p.clone(),
                    port.clone()
                ]
            )
            .expect("parse"),
            ProvisionCommand::ResumeMariaDbRootBootstrap { .. }
        ));
        assert_eq!(
            parse_provision_args(
                "bootstrap-mariadb-root",
                &[sd.clone(), dir.clone(), h, host]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
        assert_eq!(
            parse_provision_args(
                "provision-db-admin",
                &[sd, dir, "--host".to_string(), "127.0.0.1".to_string()]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
    }

    #[test]
    fn bootstrap_error_tokens_are_secret_free() {
        for error in [
            ProvisionError::BootstrapInvalidTarget,
            ProvisionError::BootstrapIdentityMismatch,
            ProvisionError::BootstrapSyncFailed,
        ] {
            let code = error.as_str();
            assert!(code.starts_with("provision_bootstrap_"));
            assert!(!code.contains("password"));
        }
    }

    fn seed_v2_identity(dir: &Path, port: u16) {
        let identity = crate::mariadb_identity::MariaDbIdentity {
            schema: crate::mariadb_identity::IDENTITY_SCHEMA,
            install_root: dir.join("install").to_string_lossy().into_owned(),
            user_data_root: dir.to_string_lossy().into_owned(),
            config_path: dir
                .join("config")
                .join("my.ini")
                .to_string_lossy()
                .into_owned(),
            port,
            shutdown_username: "applymate_shutdown".to_string(),
            expected_server_identity: "10.11.20-MariaDB".to_string(),
            observed_unix_ms: 1,
        };
        crate::mariadb_identity::store(dir, &identity).expect("store identity");
    }

    #[derive(Default)]
    struct ShutdownProvisionFake {
        verify: std::sync::Mutex<Vec<(String, u16)>>,
        statements: std::sync::Mutex<Vec<String>>,
        grants_calls: std::sync::Mutex<Vec<String>>,
        over_privileged: bool,
        fail_grants: bool,
    }

    impl crate::db_shutdown::ShutdownSqlExecutor for ShutdownProvisionFake {
        fn execute(
            &self,
            statements: &[String],
            _admin_username: &str,
            _admin_password: &str,
            _shutdown_password: &str,
        ) -> Result<(), crate::db_shutdown::ShutdownError> {
            self.statements
                .lock()
                .expect("lock")
                .extend_from_slice(statements);
            Ok(())
        }
    }

    impl crate::db_accounts::DbAccountExecutor for ShutdownProvisionFake {
        fn verify_identity(
            &self,
            host: &str,
            port: u16,
            _admin_user: &str,
            _admin_password: &str,
            _expected: &str,
        ) -> Result<(), crate::db_accounts::DbAccountError> {
            self.verify
                .lock()
                .expect("lock")
                .push((host.to_string(), port));
            Ok(())
        }
        fn execute_operation(
            &self,
            _host: &str,
            _port: u16,
            _admin_user: &str,
            _admin_password: &str,
            _op: crate::db_accounts::DbOperation,
            statements: &[String],
        ) -> Result<(), crate::db_accounts::DbAccountError> {
            self.statements
                .lock()
                .expect("lock")
                .extend_from_slice(statements);
            Ok(())
        }
        fn grants(
            &self,
            _host: &str,
            _port: u16,
            _admin_user: &str,
            _admin_password: &str,
            account: &str,
            _op: crate::db_accounts::DbOperation,
        ) -> Result<Vec<String>, crate::db_accounts::DbAccountError> {
            self.grants_calls
                .lock()
                .expect("lock")
                .push(account.to_string());
            if self.fail_grants {
                return Err(crate::db_accounts::DbAccountError::operation_failed(
                    crate::db_accounts::DbOperation::VerifyShutdownGrants,
                    crate::db_accounts::DbErrorDetail {
                        category: "mysql_server",
                        sqlstate: Some("42000".into()),
                        code: Some(1064),
                    },
                ));
            }
            if self.over_privileged {
                return Ok(vec![
                    "GRANT ALL PRIVILEGES ON *.* TO 'applymate_shutdown'@'127.0.0.1'".to_string(),
                ]);
            }
            Ok(vec![
                "GRANT USAGE ON *.* TO 'applymate_shutdown'@'127.0.0.1'".to_string(),
                "GRANT SHUTDOWN ON *.* TO 'applymate_shutdown'@'127.0.0.1'".to_string(),
            ])
        }
    }

    #[test]
    fn identity_metadata_accepts_explicit_3308_and_rejects_p2_and_xampp() {
        let dir = state_dir();
        let install = dir.join("install");
        let config = dir.join("config").join("my.ini");
        let data = dir.join("data");
        assert!(crate::mariadb_identity::MariaDbIdentity::from_explicit(
            "127.0.0.1",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "applymate_shutdown",
            "10.11.20-MariaDB"
        )
        .is_ok());
        for port in [3306, 3307, 3318] {
            assert!(crate::mariadb_identity::MariaDbIdentity::from_explicit(
                "127.0.0.1",
                port,
                &install,
                &dir,
                &dir,
                &config,
                &data,
                "applymate_shutdown",
                "10.11.20-MariaDB"
            )
            .is_err());
        }
        assert!(crate::mariadb_identity::MariaDbIdentity::from_explicit(
            "0.0.0.0",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "applymate_shutdown",
            "10.11.20-MariaDB"
        )
        .is_err());
    }

    #[test]
    fn identity_metadata_rejects_paths_outside_isolated_root() {
        let dir = state_dir();
        let install = dir.join("install");
        let config = PathBuf::from(r"C:\xampp\mysql\bin\my.ini");
        let data = dir.join("data");
        assert!(crate::mariadb_identity::MariaDbIdentity::from_explicit(
            "127.0.0.1",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "applymate_shutdown",
            "10.11.20-MariaDB"
        )
        .is_err());
    }

    #[test]
    fn identity_metadata_writes_atomically_and_refuses_conflicting_overwrite() {
        let dir = state_dir();
        seed_install(&dir);
        let install = dir.join("install");
        let config = dir.join("config").join("my.ini");
        let data = dir.join("data");
        provision_mariadb_identity(
            &dir,
            "127.0.0.1",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "10.11.20-MariaDB",
        )
        .expect("first");
        let stored = crate::mariadb_identity::load(&dir)
            .expect("load")
            .expect("present");
        assert_eq!(stored.port, 3308);
        // Idempotent identical request succeeds.
        provision_mariadb_identity(
            &dir,
            "127.0.0.1",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "10.11.20-MariaDB",
        )
        .expect("idempotent");
        // Conflicting request must not alter the record.
        assert_eq!(
            provision_mariadb_identity(
                &dir,
                "127.0.0.1",
                3309,
                &install,
                &dir,
                &dir,
                &config,
                &data,
                "10.11.20-MariaDB",
            )
            .unwrap_err(),
            ProvisionError::IdentityConflict
        );
        let after = crate::mariadb_identity::load(&dir)
            .expect("load")
            .expect("present");
        assert_eq!(after.port, 3308);
        assert!(!dir.join("mariadb-identity.tmp").exists());
    }

    #[test]
    fn shutdown_provisioning_refuses_missing_identity() {
        let dir = state_dir();
        seed_install(&dir);
        let fake = ShutdownProvisionFake::default();
        assert_eq!(
            provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err(),
            ProvisionError::StateUnavailable
        );
    }

    #[test]
    fn shutdown_provisioning_refuses_p2_port_identity() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3307);
        let fake = ShutdownProvisionFake::default();
        assert_eq!(
            provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err(),
            ProvisionError::DatabaseTargetInvalid
        );
        assert!(fake.verify.lock().expect("lock").is_empty());
    }

    #[test]
    fn shutdown_provisioning_loads_protected_admin_and_uses_explicit_port() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_admin_password(INSTALL, 1, "protected-admin")
            .expect("admin");
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let fake = ShutdownProvisionFake::default();
        provision_db_shutdown_account_from_admin_record(&dir, &fake).expect("provision");
        assert_eq!(
            fake.verify.lock().expect("lock").as_slice(),
            &[("127.0.0.1".to_string(), 3308)]
        );
        let statements = fake.statements.lock().expect("lock");
        assert!(statements
            .iter()
            .any(|s| s.contains("GRANT SHUTDOWN ON *.*")));
        assert!(statements.iter().all(|s| !s.contains("protected-admin")));
        assert_eq!(
            fake.grants_calls.lock().expect("lock").as_slice(),
            &["applymate_shutdown".to_string()]
        );
    }

    #[test]
    fn shutdown_provisioning_refuses_missing_protected_admin() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let fake = ShutdownProvisionFake::default();
        assert_eq!(
            provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err(),
            ProvisionError::AdminCredentialUnavailable
        );
    }

    #[test]
    fn shutdown_provisioning_refuses_over_privileged_grants() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_admin_password(INSTALL, 1, "protected-admin")
            .expect("admin");
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let fake = ShutdownProvisionFake {
            over_privileged: true,
            ..Default::default()
        };
        assert_eq!(
            provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err(),
            ProvisionError::DbVerifyShutdownFailed
        );
    }

    #[test]
    fn db_provisioning_diagnostics_never_contain_secrets() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let fake = ShutdownProvisionFake::default();
        let error = provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err();
        let rendered = format!("{:?}", error);
        assert!(!rendered.contains("protected"));
        assert!(!error.as_str().contains("password"));
    }

    #[derive(Clone, Copy)]
    struct MockShutdownTransport {
        result: Result<(), crate::db_shutdown::ShutdownError>,
    }
    impl crate::db_shutdown::DbShutdownTransport for MockShutdownTransport {
        fn shutdown(
            &self,
            _config: &crate::db_shutdown::DbShutdownConfig,
        ) -> Result<(), crate::db_shutdown::ShutdownError> {
            self.result
        }
    }

    #[test]
    fn shutdown_mariadb_with_maps_transport_success_and_port_free_to_ok() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport { result: Ok(()) };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert!(result.is_ok());
    }

    #[test]
    fn shutdown_mariadb_with_maps_connect_failure() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport {
            result: Err(crate::db_shutdown::ShutdownError::ConnectFailed),
        };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::DbConnectionFailed));
    }

    #[test]
    fn shutdown_mariadb_with_maps_identity_mismatch() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport {
            result: Err(crate::db_shutdown::ShutdownError::IdentityMismatch),
        };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::BootstrapIdentityMismatch));
    }

    #[test]
    fn shutdown_mariadb_with_maps_query_failure() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport {
            result: Err(crate::db_shutdown::ShutdownError::QueryFailed),
        };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::DbUnexpectedResponse));
    }

    #[test]
    fn shutdown_mariadb_with_maps_credential_missing() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport {
            result: Err(crate::db_shutdown::ShutdownError::CredentialMissing),
        };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::AdminCredentialUnavailable));
    }

    #[test]
    fn shutdown_mariadb_with_maps_isolation_failure() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport {
            result: Err(crate::db_shutdown::ShutdownError::IsolationFailed),
        };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::DatabaseTargetInvalid));
    }

    #[test]
    fn shutdown_mariadb_with_accepted_but_port_still_occupied_reports_still_running() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport { result: Ok(()) };
        let result = shutdown_mariadb_with(&dir, &transport, |_| false);
        assert_eq!(result, Err(ProvisionError::DbShutdownStillRunning));
    }

    #[test]
    fn shutdown_mariadb_with_accepted_and_port_free_reports_ok() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown")
            .expect("shutdown");
        let transport = MockShutdownTransport { result: Ok(()) };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert!(result.is_ok());
    }

    #[test]
    fn shutdown_mariadb_with_missing_identity_fails() {
        let dir = state_dir();
        seed_install(&dir);
        let transport = MockShutdownTransport { result: Ok(()) };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::StateUnavailable));
    }

    #[test]
    fn shutdown_mariadb_with_missing_shutdown_credential_fails() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let transport = MockShutdownTransport { result: Ok(()) };
        let result = shutdown_mariadb_with(&dir, &transport, |_| true);
        assert_eq!(result, Err(ProvisionError::StateUnavailable));
    }

    #[test]
    fn identity_metadata_rejects_data_outside_isolated_root() {
        let dir = state_dir();
        seed_install(&dir);
        let install = dir.join("install");
        let config = dir.join("config").join("my.ini");
        let data = PathBuf::from(r"C:\Windows\Temp\data");
        assert_eq!(
            provision_mariadb_identity(
                &dir,
                "127.0.0.1",
                3308,
                &install,
                &dir,
                &dir,
                &config,
                &data,
                "10.11.20-MariaDB",
            )
            .unwrap_err(),
            ProvisionError::DatabaseTargetInvalid
        );
    }

    #[test]
    fn identity_metadata_refuses_foreign_install_root() {
        let dir = state_dir();
        seed_install(&dir);
        let install = dir.join("install");
        let config = dir.join("config").join("my.ini");
        let data = dir.join("data");
        provision_mariadb_identity(
            &dir,
            "127.0.0.1",
            3308,
            &install,
            &dir,
            &dir,
            &config,
            &data,
            "10.11.20-MariaDB",
        )
        .expect("first");
        let foreign_install = dir.join("other-install");
        assert_eq!(
            provision_mariadb_identity(
                &dir,
                "127.0.0.1",
                3308,
                &foreign_install,
                &dir,
                &dir,
                &config,
                &data,
                "10.11.20-MariaDB",
            )
            .unwrap_err(),
            ProvisionError::IdentityConflict
        );
        let stored = crate::mariadb_identity::load(&dir)
            .expect("load")
            .expect("present");
        assert_eq!(stored.install_root, install.to_string_lossy().into_owned());
    }

    #[test]
    fn identity_metadata_rejects_p2_port() {
        let dir = state_dir();
        seed_install(&dir);
        let install = dir.join("install");
        let config = dir.join("config").join("my.ini");
        let data = dir.join("data");
        assert_eq!(
            provision_mariadb_identity(
                &dir,
                "127.0.0.1",
                3307,
                &install,
                &dir,
                &dir,
                &config,
                &data,
                "10.11.20-MariaDB",
            )
            .unwrap_err(),
            ProvisionError::DatabaseTargetInvalid
        );
    }

    #[test]
    fn exhausted_revision_counter_fails_without_mutation() {
        let dir = state_dir();
        seed_install(&dir);
        provision_app_key(&dir).expect("provision");
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        let install_id = install_for(&dir).expect("install id");
        let current = secrets
            .load_app_key(&install_id)
            .expect("load")
            .expect("present");
        secrets
            .replace_app_key(&install_id, u64::MAX, &current)
            .expect("set revision");

        assert_eq!(
            rotate_app_key(&dir).unwrap_err(),
            ProvisionError::RotationFailed
        );
        assert!(secrets
            .load_previous_app_key(&install_id)
            .expect("previous")
            .is_none());
        assert_eq!(
            secrets.app_key_revision(&install_id).expect("rev"),
            Some(u64::MAX)
        );
    }

    #[test]
    fn app_key_records_bind_install_id_and_reject_invalid_keys() {
        let dir = state_dir();
        seed_install(&dir);
        let secrets = crate::runtime_secrets::RuntimeSecrets::for_state_dir(&dir);
        assert!(secrets.create_app_key(INSTALL, 1, "invalid-key").is_err());
        provision_app_key(&dir).expect("provision");
        let install_id = install_for(&dir).expect("install id");
        assert!(secrets.load_app_key(&install_id).ok().flatten().is_some());
        assert!(secrets
            .load_app_key("ffffffffffffffff")
            .ok()
            .flatten()
            .is_none());
    }

    #[test]
    fn status_output_contains_no_secret_material() {
        let dir = state_dir();
        seed_install(&dir);
        provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("provision worker");
        let mut input = MockSecretInput {
            value: "top-secret-db-value".to_string(),
        };
        provision_db_probe(&dir, "applymate_probe", "applymate", "10.11", &mut input)
            .expect("provision db");
        let rendered = format_status(&status(&dir).expect("status"));
        assert!(!rendered.contains("top-secret-db-value"));
        assert!(rendered.contains("worker_token=present"));
        assert!(rendered.contains("db_probe=present"));
        assert!(!format!(
            "{:?}",
            ProvisionStatus {
                worker_token: RecordStatus::Present,
                db_probe: RecordStatus::Present,
                runtime_control: RecordStatus::Missing,
                db_shutdown: RecordStatus::Missing,
                app_key: RecordStatus::Missing,
                previous_app_key: RecordStatus::Missing,
                app_key_rotation: AppKeyRotationState::Missing,
            }
        )
        .contains("top-secret-db-value"));
    }

    #[test]
    fn debug_and_error_output_contain_no_secret_material() {
        let secret = "error-secret-value";
        for error in [
            ProvisionError::InvalidToken,
            ProvisionError::InvalidCredential,
            ProvisionError::AlreadyProvisioned,
            ProvisionError::StateUnavailable,
            ProvisionError::SecretStoreFailed,
            ProvisionError::InputFailed,
            ProvisionError::InvalidArguments,
            ProvisionError::RotationFailed,
            ProvisionError::RotationInterrupted,
            ProvisionError::PreviousKeyExists,
            ProvisionError::RotationNotInterrupted,
        ] {
            assert!(!format!("{:?}", error).contains(secret));
            assert!(!error.as_str().contains(secret));
        }
    }

    #[test]
    fn serve_is_not_a_provisioning_command() {
        assert!(!is_provision_command("serve"));
        assert!(is_provision_command("provision-worker-token"));
        assert!(is_provision_command("provision-db-probe"));
        assert!(is_provision_command("provision-status"));
    }

    #[test]
    fn cli_parsing_rejects_missing_and_unexpected_arguments() {
        let state = "--state-dir".to_string();
        let value = state_dir().to_string_lossy().to_string();
        assert!(matches!(
            parse_provision_args("provision-worker-token", &[state.clone(), value.clone()])
                .expect("parse"),
            ProvisionCommand::WorkerToken { .. }
        ));
        assert_eq!(
            parse_provision_args("provision-worker-token", &[]).unwrap_err(),
            ProvisionError::InvalidArguments
        );
        assert_eq!(
            parse_provision_args(
                "provision-worker-token",
                &[
                    state.clone(),
                    value.clone(),
                    "--password".to_string(),
                    "x".to_string()
                ]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
        assert_eq!(
            parse_provision_args(
                "provision-db-probe",
                &[
                    state.clone(),
                    value.clone(),
                    "--username".to_string(),
                    "u".to_string()
                ]
            )
            .unwrap_err(),
            ProvisionError::InvalidArguments
        );
    }

    #[test]
    fn failed_provisioning_preserves_previous_valid_record() {
        let dir = state_dir();
        seed_install(&dir);
        provision_worker_token_with(&dir, INSTALL, &synthetic_token()).expect("first");
        let path = dir.join("secrets").join("worker_token.v1.bin");
        let _lock = crate::win::open_share_read_no_delete(&path).expect("lock");
        assert_eq!(
            provision_worker_token_with(&dir, INSTALL, &synthetic_token()).unwrap_err(),
            ProvisionError::AlreadyProvisioned
        );
        drop(_lock);
        let token = RuntimeSecrets::for_state_dir(&dir)
            .load_worker_token(INSTALL)
            .expect("load")
            .expect("present");
        assert!(valid_token_format(&token));
    }

    #[test]
    fn shutdown_account_diagnostic_is_stage_specific_and_secret_free() {
        let dir = state_dir();
        seed_install(&dir);
        seed_v2_identity(&dir, 3308);
        let secrets = RuntimeSecrets::for_state_dir(&dir);
        secrets
            .create_db_admin_password(INSTALL, 1, "protected-admin-secret")
            .expect("admin");
        secrets
            .create_db_shutdown_password(INSTALL, 1, "protected-shutdown-secret")
            .expect("shutdown");
        let fake = ShutdownProvisionFake {
            fail_grants: true,
            ..Default::default()
        };
        let error = provision_db_shutdown_account_from_admin_record(&dir, &fake).unwrap_err();
        assert_eq!(error, ProvisionError::DbVerifyShutdownFailed);
        assert_eq!(error.as_str(), "db_verify_shutdown_failed");
        let rendered = format!("{:?}", error);
        assert!(!rendered.contains("protected-admin-secret"));
        assert!(!rendered.contains("protected-shutdown-secret"));
    }
}
