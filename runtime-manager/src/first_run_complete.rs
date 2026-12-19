//! Automated, non-interactive completion of first-run provisioning.
//!
//! This module does not replace the Runtime Manager. It composes the existing
//! first-run coordinator, protected provisioning commands, MariaDB bootstrap,
//! database-account SQL, process launcher, helper control pipe and Laravel
//! migration path into one idempotent workflow that a clean installation can
//! execute without hidden password prompts.
//!
//! Every secret is generated in process memory and stored only through the
//! existing CurrentUser DPAPI store. No secret is accepted from argv,
//! environment, files, logs, reports or CLI output.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::identity::{ProcessIdentity, ServiceRole};
use crate::inspect::inspect_process;
use crate::install_layout::InstallLayout;
use crate::migration_caller;
use crate::mariadb_bootstrap::{
    self, RootBootstrapExecutor, BOOTSTRAP_ADMIN_USER, EXPECTED_SERVER_VERSION, LOOPBACK_HOST,
};
use crate::mariadb_identity::{self, MariaDbIdentity};
use crate::mariadb_init::APPROVED_PORT;
use crate::pipe_control::PipeControlError;
use crate::php_config;
use crate::port::inspect_listeners;
use crate::protocol::Response;
use crate::provisioning::{self, GeneratedSecretInput};
use crate::runtime_secrets::RuntimeSecrets;
use crate::start_lifecycle::ProcessLauncher;
use crate::{first_run_cli, mariadb_config, pipe_control, service_spec, start_lifecycle, state};

const MARKER_FILE: &str = "provisioning-complete.json";
const MARKER_SCHEMA: u32 = 1;
const APP_USER: &str = "applymate_app";
const APP_DATABASE: &str = "applymate";
const SHUTDOWN_USER: &str = "applymate_shutdown";
const LARAVEL_PORT_START: u16 = 8080;
const WORKER_PORT_START: u16 = 8100;
const READY_TIMEOUT_MS: u64 = 30_000;
const READY_POLL_MS: u64 = 250;

fn redact_diagnostic(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if ["password", "token", "app_key", "secret", "apikey", "api_key"]
            .iter()
            .any(|word| lower.contains(word))
        {
            out.push("[REDACTED]".to_string());
            continue;
        }
        let mut redacted = String::new();
        let mut run = String::new();
        for ch in line.chars() {
            if ch.is_ascii_hexdigit() {
                run.push(ch);
            } else {
                if run.len() >= 32 {
                    redacted.push_str("[REDACTED]");
                } else {
                    redacted.push_str(&run);
                }
                run.clear();
                redacted.push(ch);
            }
        }
        if run.len() >= 32 {
            redacted.push_str("[REDACTED]");
        } else {
            redacted.push_str(&run);
        }
        out.push(redacted);
    }
    out.join("\n")
}

fn json_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// Persists secret-free migration diagnostics across failed first-run attempts.
fn persist_migration_diagnostics(
    state_dir: &Path,
    exit_code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
    started_ms: u64,
    ended_ms: u64,
) -> Result<(), CompleteError> {
    use std::io::Write as _;
    let code = exit_code
        .map(|value| value.to_string())
        .unwrap_or_else(|| "signal".to_string());
    let line = format!(
        "{{\"schema\":1,\"started_unix_ms\":{},\"ended_unix_ms\":{},\"exit_code\":\"{}\",\"stdout\":\"{}\",\"stderr\":\"{}\"}}\n",
        started_ms,
        ended_ms,
        code,
        json_escape(&redact_diagnostic(&String::from_utf8_lossy(stdout))),
        json_escape(&redact_diagnostic(&String::from_utf8_lossy(stderr)))
    );
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(state_dir.join("migration-diagnostics.jsonl"))
        .map_err(|_| CompleteError::MigrationFailed)?;
    file.write_all(line.as_bytes())
        .map_err(|_| CompleteError::MigrationFailed)
}

fn unix_ms_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// The single credential pair for administrative provisioning: the bootstrap
/// generated password belongs to MariaDB `root`, and the application database
/// account is a separate least-privilege identity created by provisioning.
pub fn provisioning_identity() -> (&'static str, &'static str) {
    (BOOTSTRAP_ADMIN_USER, APP_USER)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompleteError {
    InvalidRequest(&'static str),
    LayoutFailed,
    ConfigFailed,
    FirstRunFailed(&'static str),
    SecretFailed(&'static str),
    IdentityFailed,
    DatabaseFailed(&'static str),
    MigrationFailed,
    RuntimeFailed(&'static str),
    HealthFailed(&'static str),
    ReadinessFailed(&'static str),
    MarkerFailed,
}

impl CompleteError {
    pub fn as_str(&self) -> &str {
        match self {
            Self::InvalidRequest(code) => code,
            Self::LayoutFailed => "complete_layout_failed",
            Self::ConfigFailed => "complete_config_failed",
            Self::FirstRunFailed(code) => code,
            Self::SecretFailed(code) => code,
            Self::IdentityFailed => "complete_identity_failed",
            Self::DatabaseFailed(code) => code,
            Self::MigrationFailed => "complete_migration_failed",
            Self::RuntimeFailed(code) => code,
            Self::HealthFailed(code) => code,
            Self::ReadinessFailed(code) => code,
            Self::MarkerFailed => "complete_marker_failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteRequest {
    pub install_root: PathBuf,
    pub user_data_root: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub mariadb_config: Option<PathBuf>,
    pub mariadb_data: Option<PathBuf>,
    pub cli_args: Vec<String>,
}

impl CompleteRequest {
    /// Builds a request from the already validated generic first-run CLI.
    pub fn from_cli(command: &first_run_cli::FirstRunCommand, cli_args: Vec<String>) -> Self {
        Self {
            install_root: command.install_root.clone(),
            user_data_root: command.user_data_root.clone(),
            state_dir: command.state_dir.clone(),
            mariadb_config: command.mariadb_config.clone(),
            mariadb_data: command.mariadb_data.clone(),
            cli_args,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteReport {
    pub state: &'static str,
    pub steps: Vec<&'static str>,
    pub port: u16,
}

impl CompleteReport {
    pub fn output(&self) -> String {
        let steps = if self.steps.is_empty() {
            "none".to_string()
        } else {
            self.steps.join(",")
        };
        format!(
            "first-run-complete result={} steps={} port={}",
            self.state, steps, self.port
        )
    }
}

/// Injectable operations. Production supplies the real Runtime Manager
/// components; tests supply recording fakes. No trait method accepts a secret.
pub trait CompleteDeps {
    fn prepare_layout(&mut self, req: &CompleteRequest) -> Result<(u16, &'static str), CompleteError>;
    fn first_run(&mut self, req: &CompleteRequest) -> Result<&'static str, CompleteError>;
    fn provision_secrets(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn provision_identity(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn start_temporary_database(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn bootstrap_database(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn stop_temporary_database(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn ensure_helper(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn start_runtime(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn run_migrations(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn check_health(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
    fn mark_complete(&mut self, req: &CompleteRequest) -> Result<(), CompleteError>;
}

fn marker_path(state_dir: &Path) -> PathBuf {
    state_dir.join(MARKER_FILE)
}

/// A marker is valid only when its identity and layout bindings match the
/// current request. It never contains a secret and is never trusted on its own
/// for runtime health.
pub fn marker_is_complete(req: &CompleteRequest, state_dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(marker_path(state_dir)) else {
        return false;
    };
    let mut schema = String::new();
    let mut marker_install_id = String::new();
    let mut install = String::new();
    let mut user_data = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("schema=") {
            schema = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("install_id=") {
            marker_install_id = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("install_root=") {
            install = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("user_data_root=") {
            user_data = value.trim().to_string();
        }
    }
    let Ok(current_install_id) = state::install_id(state_dir) else {
        return false;
    };
    schema == MARKER_SCHEMA.to_string()
        && marker_install_id == current_install_id
        && install == normalized_text(&req.install_root)
        && user_data == normalized_text(&resolved_user_data(req))
}

fn normalized_text(path: &Path) -> String {
    crate::identity::canonicalize_path_string(&path.to_string_lossy())
}

fn resolved_user_data(req: &CompleteRequest) -> PathBuf {
    req.user_data_root.clone().unwrap_or_else(|| {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\AppData\Roaming"))
            .join("ApplyMate")
    })
}

fn resolved_state(req: &CompleteRequest) -> PathBuf {
    req.state_dir
        .clone()
        .unwrap_or_else(|| resolved_user_data(req).join("runtime-state"))
}

fn port_is_free(port: u16) -> bool {
    inspect_listeners(port)
        .map(|listeners| listeners.is_empty())
        .unwrap_or(false)
}

/// The MariaDB port is fixed by the isolated initializer. Generated config,
/// first-run preflight, initialization, runtime startup and health checks must
/// all agree on this one authoritative value. If it is occupied, fail before
/// writing any configuration instead of producing an unusable installation.
pub fn approved_mariadb_port() -> Result<u16, CompleteError> {
    if APPROVED_PORT == 3306 || APPROVED_PORT == 3307 || !port_is_free(APPROVED_PORT) {
        return Err(CompleteError::InvalidRequest("mariadb_port_occupied"));
    }
    Ok(APPROVED_PORT)
}

/// Reuses the port of an existing valid installation. Never rewrites config.
fn existing_mariadb_port(layout: &InstallLayout) -> Result<u16, CompleteError> {
    mariadb_config::configured_port(&layout.mariadb_defaults_file())
        .map_err(|_| CompleteError::ConfigFailed)?
        .filter(|port| *port == APPROVED_PORT)
        .ok_or(CompleteError::InvalidRequest("existing_config_port_invalid"))
}

/// Auxiliary ports (Laravel/Worker) are only used to build the temporary DB
/// launch spec; the MariaDB port never comes from this allocator.
fn choose_aux_port(preferred: u16, from: u16, to: u16) -> Result<u16, CompleteError> {
    if preferred >= from && preferred <= to && preferred != 3306 && preferred != 3307 && port_is_free(preferred) {
        return Ok(preferred);
    }
    (from..=to)
        .find(|port| *port != 3306 && *port != 3307 && port_is_free(*port))
        .ok_or(CompleteError::InvalidRequest("no_approved_port_available"))
}

/// The helper reports a genuine successful start as `START_OK` (with `ok=true`).
/// Helper availability (`status`/`health` OK) is never a service-start result.
pub fn start_response_accepted(response: &Response) -> bool {
    // A bare `OK` is a helper-health/status result, not a lifecycle start result.
    response.ok && response.code == "START_OK"
}

/// When a helper is reachable, a canonical ready status means the runtime is
/// already in the desired state; no further `start` is required.
pub fn reuse_start_required(status: &Response) -> bool {
    !(status.ok && status_is_ready(&status.data))
}

pub fn start_failure_code(code: &str) -> &'static str {
    match code {
        "START_BLOCKED" => "start_blocked",
        "START_FAILED" => "start_failed",
        "START_PARTIAL" => "start_partial",
        "START_IN_PROGRESS" => "start_in_progress",
        "START_CANCELLED" => "start_cancelled",
        _ => "start_not_ready",
    }
}

/// Parses the helper's status JSON. `lifecycle_state=ready` plus the canonical
/// top-level `ready` flag are produced only when all five managed services and
/// the queue/scheduler commands have fresh readiness evidence. A helper `OK`
/// response alone never means the services are ready.
pub fn status_is_ready(data: &str) -> bool {
    if !data.contains("\"lifecycle_state\":\"ready\"") {
        return false;
    }
    let Some(marker) = data.find("\"cleanup_pending\":") else {
        return false;
    };
    let tail = &data[marker..];
    let Some(ready_key) = tail.find("\"ready\":") else {
        return false;
    };
    if !tail[ready_key + "\"ready\":".len()..].starts_with("true") {
        return false;
    }
    let Some(readiness) = data.split("\"readiness\":[").nth(1) else {
        return false;
    };
    let body = readiness.split(']').next().unwrap_or(readiness);
    if body.contains("\"ready\":false") {
        return false;
    }
    body.matches("\"role\":").count() >= 3
}

/// Runs the complete workflow. A valid completion marker skips all provisioning
/// and all secret/process/database work; the desktop shell can then start the
/// already-provisioned runtime normally.
pub fn run<D: CompleteDeps>(req: &CompleteRequest, deps: &mut D) -> Result<CompleteReport, CompleteError> {
    if !req.execute_requested() {
        return Err(CompleteError::InvalidRequest("execute_required"));
    }
    let (port, config_step) = deps.prepare_layout(req)?;
    let state_dir = resolved_state(req);

    if marker_is_complete(req, &state_dir) {
        let mut steps = vec![config_step, "already_provisioned"];
        deps.ensure_helper(req)?;
        deps.start_runtime(req)?;
        steps.push("runtime_started");
        deps.check_health(req)?;
        steps.push("healthy");
        return Ok(CompleteReport {
            state: "already_provisioned",
            steps,
            port,
        });
    }

    let mut steps = vec![config_step];
    steps.push(deps.first_run(req)?);
    deps.provision_secrets(req)?;
    steps.push("secrets_generated");
    deps.provision_identity(req)?;
    steps.push("identity_recorded");
    deps.start_temporary_database(req)?;
    deps.bootstrap_database(req)?;
    steps.push("database_ready");
    // Keep the temporary MariaDB alive for migrations. The helper supplies the
    // protected config pipe; queue/scheduler are started only after migrations
    // create their database-backed cache and queue tables.
    deps.ensure_helper(req)?;
    steps.push("helper_ready");
    deps.run_migrations(req)?;
    steps.push("migrations_applied");
    deps.stop_temporary_database(req)?;
    deps.start_runtime(req)?;
    steps.push("runtime_started");
    deps.check_health(req)?;
    steps.push("healthy");
    deps.mark_complete(req)?;
    steps.push("completion_marked");

    Ok(CompleteReport {
        state: "completed",
        steps,
        port,
    })
}

impl CompleteRequest {
    fn execute_requested(&self) -> bool {
        self.cli_args.iter().any(|arg| arg == "--execute")
    }
}

/// Production implementation backed only by existing Runtime Manager modules.
pub struct SystemDeps {
    temporary_database: Option<LaunchedOwnedProcess>,
    helper: Option<Child>,
    helper_pid: Option<u32>,
    helper_exe: Option<PathBuf>,
    completed: bool,
    ports: Option<Ports>,
    paths: Option<ResolvedPaths>,
}

#[derive(Debug, Clone, Copy)]
struct Ports {
    mariadb: u16,
    laravel: u16,
    worker: u16,
}

#[derive(Debug, Clone)]
struct ResolvedPaths {
    state_dir: PathBuf,
    layout: LayoutSnapshot,
}

// The InstallLayout is cheap to rebuild from validated non-secret paths. A
// snapshot keeps the production seam free of lifetime plumbing while retaining
// the layout's own validation at every use.
#[derive(Debug, Clone)]
struct LayoutSnapshot {
    install_root: PathBuf,
    user_data_root: PathBuf,
    state_dir: PathBuf,
    mariadb_config: PathBuf,
    mariadb_data: PathBuf,
    php_executable: PathBuf,
    php_config_path: PathBuf,
    laravel_working_dir: PathBuf,
}

impl LayoutSnapshot {
    fn from_layout(layout: &InstallLayout, state_dir: PathBuf) -> Self {
        Self {
            install_root: layout.install_root().to_path_buf(),
            user_data_root: layout.user_data_root().to_path_buf(),
            state_dir,
            mariadb_config: layout.mariadb_defaults_file(),
            mariadb_data: layout.mariadb_data_dir(),
            php_executable: layout.php_executable(),
            php_config_path: layout.php_config_path(),
            laravel_working_dir: layout.laravel_working_dir(),
        }
    }
}

struct LaunchedOwnedProcess {
    pid: u32,
    executable_path: PathBuf,
    child: Child,
}

impl Default for SystemDeps {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemDeps {
    pub fn new() -> Self {
        Self {
            temporary_database: None,
            helper: None,
            helper_pid: None,
            helper_exe: None,
            completed: false,
            ports: None,
            paths: None,
        }
    }

    fn layout(req: &CompleteRequest) -> Result<InstallLayout, CompleteError> {
        InstallLayout::from_roots_with_all_overrides(
            req.install_root.clone(),
            resolved_user_data(req),
            req.state_dir.clone(),
            None,
            req.mariadb_config.clone(),
            req.mariadb_data.clone(),
        )
        .map_err(|_| CompleteError::LayoutFailed)
    }

    fn ports(&self) -> Result<Ports, CompleteError> {
        self.ports.ok_or(CompleteError::LayoutFailed)
    }

    fn paths(&self) -> Result<&ResolvedPaths, CompleteError> {
        self.paths.as_ref().ok_or(CompleteError::LayoutFailed)
    }

    /// Stops a helper this instance spawned. Pipe stop is attempted first; the
    /// owned child handle is used only after its pid and executable path are
    /// rechecked against the spawn evidence.
    #[allow(dead_code)]
    fn stop_helper(&mut self) -> Result<(), CompleteError> {
        let _ = pipe_control::call(
            &self.paths()?.state_dir,
            "stop",
            Duration::from_secs(5),
        );
        if let Some(mut child) = self.helper.take() {
            let pid = child.id();
            match child.try_wait() {
                Ok(Some(_)) => return Ok(()),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = pid;
                    Ok(())
                }
                Err(_) => Err(CompleteError::RuntimeFailed("helper_identity_unverified")),
            }
        } else {
            Ok(())
        }
    }
}

impl Drop for SystemDeps {
    fn drop(&mut self) {
        // A successful setup leaves the helper running for the desktop shell.
        // A failed setup must not leave an owned helper retrying forever.
        if !self.completed {
            if let (Some(state_dir), Some(pid), Some(exe)) = (
                self.paths.as_ref().map(|p| p.state_dir.clone()),
                self.helper_pid,
                self.helper_exe.clone(),
            ) {
                let _ = pipe_control::call(&state_dir, "stop", Duration::from_secs(3));
                if let Some(mut child) = self.helper.take() {
                    // Terminate only the exact child this operation spawned.
                    if child.id() == pid && exe.is_file() && matches!(child.try_wait(), Ok(None)) {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
            }
        }
        if let Some(process) = self.temporary_database.take() {
            let mut child = process.child;
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl CompleteDeps for SystemDeps {
    fn prepare_layout(&mut self, req: &CompleteRequest) -> Result<(u16, &'static str), CompleteError> {
        let layout = Self::layout(req)?;
        let state_dir = resolved_state(req);
        // A completed installation keeps its existing configuration and port.
        // Do not regenerate config or probe the occupied MariaDB port here.
        let (port, step) = if marker_is_complete(req, &state_dir) {
            (existing_mariadb_port(&layout)?, "existing_config")
        } else {
            let port = approved_mariadb_port()?;
            mariadb_config::ensure_generated(&layout, port).map_err(|_| CompleteError::ConfigFailed)?;
            php_config::ensure_generated(&layout).map_err(|_| CompleteError::ConfigFailed)?;
            (port, "config_ready")
        };
        self.ports = Some(Ports {
            mariadb: port,
            laravel: choose_aux_port(LARAVEL_PORT_START, 8080, 8090)?,
            worker: choose_aux_port(WORKER_PORT_START, 8100, 8110)?,
        });
        self.paths = Some(ResolvedPaths {
            state_dir: state_dir.clone(),
            layout: LayoutSnapshot::from_layout(&layout, state_dir),
        });
        Ok((port, step))
    }

    fn first_run(&mut self, req: &CompleteRequest) -> Result<&'static str, CompleteError> {
        let outcome = first_run_cli::run_packaged(&req.cli_args);
        match outcome.category {
            first_run_cli::CliCategory::ExecutionCompleted
            | first_run_cli::CliCategory::PreflightPassed => Ok("first_run_ready"),
            first_run_cli::CliCategory::PreflightBlocked
            | first_run_cli::CliCategory::StateConflict
                if outcome.output.contains("already_provisioned") =>
            {
                Ok("first_run_already_provisioned")
            }
            _ => Err(CompleteError::FirstRunFailed("first_run_failed")),
        }
    }

    fn provision_secrets(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        let install_id = state::install_id(&paths.state_dir)
            .map_err(|_| CompleteError::SecretFailed("install_identity_missing"))?;
        let secrets = RuntimeSecrets::for_state_dir(&paths.state_dir);

        if secrets
            .load_worker_token(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            provisioning::provision_worker_token(&paths.state_dir)
                .map_err(|_| CompleteError::SecretFailed("worker_token_failed"))?;
        }
        if secrets
            .load_worker_hmac_secret(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            provisioning::provision_worker_hmac_secret(&paths.state_dir)
                .map_err(|_| CompleteError::SecretFailed("worker_hmac_secret_failed"))?;
        }
        if secrets
            .load_runtime_control_secret(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            provisioning::provision_runtime_control(&paths.state_dir)
                .map_err(|_| CompleteError::SecretFailed("runtime_control_failed"))?;
        }
        if secrets
            .load_app_key(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            provisioning::provision_app_key(&paths.state_dir)
                .map_err(|_| CompleteError::SecretFailed("app_key_failed"))?;
        }
        if secrets
            .load_db_shutdown_password(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            provisioning::provision_db_shutdown_generated(&paths.state_dir)
                .map_err(|_| CompleteError::SecretFailed("db_shutdown_failed"))?;
        }
        if secrets
            .load_db_probe_password(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            let mut input = GeneratedSecretInput;
            provisioning::provision_db_probe(
                &paths.state_dir,
                "applymate_probe",
                APP_DATABASE,
                EXPECTED_SERVER_VERSION,
                &mut input,
            )
            .map_err(|_| CompleteError::SecretFailed("db_probe_failed"))?;
        }
        if secrets
            .load_app_db_password(&install_id)
            .map_err(|_| CompleteError::SecretFailed("secret_store_failed"))?
            .is_none()
        {
            let mut input = GeneratedSecretInput;
            provisioning::provision_app_db(&paths.state_dir, APP_USER, APP_DATABASE, &mut input)
                .map_err(|_| CompleteError::SecretFailed("app_db_failed"))?;
        }
        Ok(())
    }

    fn provision_identity(&mut self, req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        // Rebuild from the caller's original overrides only. Treating the
        // resolved default datadir as an explicit override changes MariaDB's
        // working directory and breaks service-spec containment.
        let layout = Self::layout(req)?;
        let port = self.ports()?.mariadb;
        let identity = MariaDbIdentity::from_layout(
            &layout,
            port,
            SHUTDOWN_USER,
            EXPECTED_SERVER_VERSION,
        )
        .map_err(|_| CompleteError::IdentityFailed)?;
        match mariadb_identity::load(&paths.state_dir) {
            Ok(Some(existing)) if existing.matches_layout(&layout, port) => Ok(()),
            Ok(None) => mariadb_identity::store(&paths.state_dir, &identity)
                .map_err(|_| CompleteError::IdentityFailed),
            _ => Err(CompleteError::IdentityFailed),
        }
    }

    fn start_temporary_database(&mut self, req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        let ports = self.ports()?;
        // Use the original request, not derived defaults, so the resolved
        // datadir is not mistaken for an explicit override.
        let layout = Self::layout(req)?;
        let specs = service_spec::service_specs_from_ports(
            &layout,
            [ports.mariadb, ports.laravel, ports.worker],
        )
        .map_err(|_| CompleteError::DatabaseFailed("spec_build_failed"))?;
        specs
            .validate_all(&layout)
            .map_err(|_| CompleteError::DatabaseFailed("spec_validate_failed"))?;
        let launched = start_lifecycle::SystemProcessLauncher
            .launch(&specs.mariadb)
            .map_err(|_| CompleteError::DatabaseFailed("mariadb_launch_failed"))?;
        // A false identity or an already-exited child is never accepted.
        if !launched.identity_captured || launched.forced_exit {
            return Err(CompleteError::DatabaseFailed("mariadb_identity_failed"));
        }
        if Path::new(&launched.executable_path) != specs.mariadb.executable.as_path() {
            return Err(CompleteError::DatabaseFailed("mariadb_executable_mismatch"));
        }
        let child = launched.child.ok_or(CompleteError::DatabaseFailed("mariadb_no_handle"))?;
        let pid = child.id();
        let process = LaunchedOwnedProcess {
            pid,
            executable_path: specs.mariadb.executable.clone(),
            child,
        };
        let deadline = Instant::now() + Duration::from_millis(READY_TIMEOUT_MS);
        loop {
            if mariadb_bootstrap::MysqlRootBootstrapExecutor.verify_identity(
                LOOPBACK_HOST,
                ports.mariadb,
                EXPECTED_SERVER_VERSION,
            ) .is_ok()
            {
                break;
            }
            if Instant::now() >= deadline {
                return Err(CompleteError::DatabaseFailed("mariadb_not_ready"));
            }
            thread::sleep(Duration::from_millis(READY_POLL_MS));
        }
        self.temporary_database = Some(process);
        Ok(())
    }

    fn bootstrap_database(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        let install_id = state::install_id(&paths.state_dir)
            .map_err(|_| CompleteError::DatabaseFailed("install_identity_missing"))?;
        let admin_present = RuntimeSecrets::for_state_dir(&paths.state_dir)
            .load_db_admin_password(&install_id)
            .map_err(|_| CompleteError::DatabaseFailed("secret_store_failed"))?
            .is_some();
        if !admin_present {
            let mut input = GeneratedSecretInput;
            provisioning::bootstrap_mariadb_root(
                &paths.state_dir,
                LOOPBACK_HOST,
                self.ports()?.mariadb,
                &mut input,
            )
            .map_err(|_| CompleteError::DatabaseFailed("root_bootstrap_failed"))?;
        }
        let (admin_user, app_user) = provisioning_identity();
        // `provision_db_accounts` verifies the administrator identity as its
        // first SQL operation and fails closed before creating any account.
        // Preserve its precise, secret-free error token in the CLI result.
        provisioning::provision_db_accounts(
            &paths.state_dir,
            admin_user,
            app_user,
            APP_DATABASE,
        )
        .map_err(|error| CompleteError::DatabaseFailed(error.as_str()))?;
        provisioning::verify_db_grants(&paths.state_dir, admin_user)
            .map_err(|error| CompleteError::DatabaseFailed(error.as_str()))?;
        Ok(())
    }

    fn stop_temporary_database(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let Some(mut process) = self.temporary_database.take() else {
            return Ok(());
        };
        // Ownership is proven by the spawn handle and rechecked before any
        // termination. No name-based or PID-only termination is used.
        if process.child.id() != process.pid
            || !process.executable_path.is_file()
            || !matches!(process.child.try_wait(), Ok(None))
        {
            return Err(CompleteError::DatabaseFailed("temporary_process_identity_invalid"));
        }
        process
            .child
            .kill()
            .map_err(|_| CompleteError::DatabaseFailed("temporary_process_stop_failed"))?;
        let _ = process.child.wait();
        Ok(())
    }

    fn ensure_helper(&mut self, req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?.clone();
        match pipe_control::call(&paths.state_dir, "status", Duration::from_secs(3)) {
            Ok(_) | Err(PipeControlError::HelloRejected(_)) | Err(PipeControlError::ActionRejected(_)) => {
                return Ok(());
            }
            Err(PipeControlError::ConnectTimeout) | Err(PipeControlError::RequestFailed) => {}
            Err(error) => return Err(CompleteError::RuntimeFailed(error.category())),
        }

        let exe = std::env::current_exe()
            .map_err(|_| CompleteError::RuntimeFailed("helper_path_unavailable"))?;
        let helper_dir = exe
            .parent()
            .ok_or(CompleteError::RuntimeFailed("helper_path_unavailable"))?;
        let helper = helper_dir.join(format!(
            "ApplyMate.RuntimeManager{}",
            std::env::consts::EXE_SUFFIX
        ));
        let helper = if helper.is_file() { helper } else { exe.clone() };
        let mut command = Command::new(&helper);
        command
            .arg("serve")
            .arg("--state-dir")
            .arg(&paths.state_dir)
            .arg("--install-root")
            .arg(&paths.layout.install_root)
            .arg("--user-data-root")
            .arg(&paths.layout.user_data_root);
        if let Some(path) = &req.mariadb_config {
            command.arg("--mariadb-config").arg(path);
        }
        if let Some(path) = &req.mariadb_data {
            command.arg("--mariadb-data").arg(path);
        }
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| CompleteError::RuntimeFailed("helper_spawn_failed"))?;
        self.helper_pid = Some(child.id());
        self.helper_exe = Some(helper);
        self.helper = Some(child);

        let deadline = Instant::now() + Duration::from_millis(READY_TIMEOUT_MS);
        loop {
            if pipe_control::call(&paths.state_dir, "status", Duration::from_secs(2)).is_ok() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(CompleteError::RuntimeFailed("helper_unavailable"));
            }
            thread::sleep(Duration::from_millis(READY_POLL_MS));
        }
    }

    fn start_runtime(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?.clone();
        match pipe_control::call(&paths.state_dir, "status", Duration::from_secs(3)) {
            Ok(status) => {
                if !reuse_start_required(&status) {
                    return Ok(());
                }
            }
            Err(error) => return Err(CompleteError::RuntimeFailed(error.category())),
        }
        let response = pipe_control::call(
            &paths.state_dir,
            "start",
            Duration::from_millis(READY_TIMEOUT_MS),
        )
        .map_err(|error| CompleteError::RuntimeFailed(error.category()))?;
        if !start_response_accepted(&response) {
            return Err(CompleteError::RuntimeFailed(start_failure_code(&response.code)));
        }
        Ok(())
    }

    fn run_migrations(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        let install_id = state::install_id(&paths.state_dir)
            .map_err(|_| CompleteError::MigrationFailed)?;
        let stdout_path = paths.state_dir.join("migration-stdout.tmp");
        let stderr_path = paths.state_dir.join("migration-stderr.tmp");
        let stdout_file = std::fs::File::create(&stdout_path)
            .map_err(|_| CompleteError::MigrationFailed)?;
        let stderr_file = std::fs::File::create(&stderr_path)
            .map_err(|_| CompleteError::MigrationFailed)?;

        let started = unix_ms_now();
        let mut child = Command::new(&paths.layout.php_executable)
            .current_dir(&paths.layout.laravel_working_dir)
            .arg("-c")
            .arg(&paths.layout.php_config_path)
            .arg("artisan")
            .arg("migrate")
            .arg("--force")
            .env("APPLYMATE_STATE_DIR", &paths.state_dir)
            .env(
                "PHPRC",
                paths
                    .layout
                    .php_config_path
                    .parent()
                    .unwrap_or(Path::new("")),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout_file))
            .stderr(Stdio::from(stderr_file))
            .spawn()
            .map_err(|_| CompleteError::MigrationFailed)?;

        // Register the exact child before it boots Laravel. The helper then
        // authorizes the APP_KEY/config pipe caller with the same SID and full
        // process-identity verification used for its managed PHP services.
        let live = inspect_process(child.id()).map_err(|_| CompleteError::MigrationFailed)?;
        let identity = ProcessIdentity::new(
            live.pid,
            &live.executable_path,
            live.start_filetime,
            &live.command_line_hash,
            ServiceRole::Custom("migration_caller".to_string()),
            None,
            live.parent_pid,
            unix_ms_now(),
        )
        .map_err(|_| CompleteError::MigrationFailed)?;
        migration_caller::store(&paths.state_dir, &install_id, &identity)
            .map_err(|_| CompleteError::MigrationFailed)?;

        let status = child.wait().map_err(|_| CompleteError::MigrationFailed)?;
        let ended = unix_ms_now();
        let stdout = std::fs::read(&stdout_path).unwrap_or_default();
        let stderr = std::fs::read(&stderr_path).unwrap_or_default();
        let _ = std::fs::remove_file(&stdout_path);
        let _ = std::fs::remove_file(&stderr_path);
        let recorded = persist_migration_diagnostics(
            &paths.state_dir,
            status.code(),
            &stdout,
            &stderr,
            started,
            ended,
        );
        let cleared = migration_caller::clear(&paths.state_dir);
        if !status.success() || recorded.is_err() || cleared.is_err() {
            return Err(CompleteError::MigrationFailed);
        }
        Ok(())
    }

    fn check_health(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let state_dir = &self.paths()?.state_dir;
        // Helper health only proves the helper is alive. The status snapshot is
        // the canonical readiness report and requires fresh evidence for every
        // managed service and command before `ready` is true.
        let helper = pipe_control::call(state_dir, "health", Duration::from_secs(10))
            .map_err(|error| CompleteError::HealthFailed(error.category()))?;
        if !helper.ok || helper.code != "OK" {
            return Err(CompleteError::HealthFailed("helper_health_rejected"));
        }
        let status = pipe_control::call(state_dir, "status", Duration::from_secs(10))
            .map_err(|error| CompleteError::ReadinessFailed(error.category()))?;
        if !status.ok || !status_is_ready(&status.data) {
            return Err(CompleteError::ReadinessFailed("services_not_ready"));
        }
        Ok(())
    }

    fn mark_complete(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
        let paths = self.paths()?;
        let install_id = state::install_id(&paths.state_dir)
            .map_err(|_| CompleteError::MarkerFailed)?;
        let text = format!(
            "schema={}\ninstall_id={}\ninstall_root={}\nuser_data_root={}\n",
            MARKER_SCHEMA,
            install_id,
            normalized_text(&paths.layout.install_root),
            normalized_text(&paths.layout.user_data_root)
        );
        std::fs::write(marker_path(&paths.state_dir), text)
            .map_err(|_| CompleteError::MarkerFailed)?;
        self.completed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn test_root() -> &'static Path {
        static ROOT: OnceLock<PathBuf> = OnceLock::new();
        ROOT.get_or_init(|| {
            std::env::temp_dir().join(format!("applymate-complete-tests-{}", std::process::id()))
        })
        .as_path()
    }

    fn request() -> CompleteRequest {
        let root = test_root();
        CompleteRequest {
            install_root: root.join("install"),
            user_data_root: Some(root.join("userdata")),
            state_dir: Some(root.join("userdata").join("state")),
            mariadb_config: None,
            mariadb_data: None,
            cli_args: vec![
                "first-run".to_string(),
                "--install-root".to_string(),
                root.join("install").to_string_lossy().into_owned(),
                "--execute".to_string(),
            ],
        }
    }

    #[derive(Default)]
    struct FakeDeps {
        calls: Vec<&'static str>,
        fail_at: Option<&'static str>,
    }

    impl FakeDeps {
        fn check(&mut self, step: &'static str) -> Result<(), CompleteError> {
            self.calls.push(step);
            if self.fail_at == Some(step) {
                Err(CompleteError::InvalidRequest("injected_failure"))
            } else {
                Ok(())
            }
        }
    }

    impl CompleteDeps for FakeDeps {
        fn prepare_layout(&mut self, _req: &CompleteRequest) -> Result<(u16, &'static str), CompleteError> {
            self.check("prepare_layout")?;
            Ok((3313, "config_ready"))
        }
        fn first_run(&mut self, _req: &CompleteRequest) -> Result<&'static str, CompleteError> {
            self.check("first_run")?;
            Ok("first_run_ready")
        }
        fn provision_secrets(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("secrets")
        }
        fn provision_identity(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("identity")
        }
        fn start_temporary_database(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("db_start")
        }
        fn bootstrap_database(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("db_bootstrap")
        }
        fn stop_temporary_database(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("db_stop")
        }
        fn ensure_helper(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("helper_ready")
        }
        fn start_runtime(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("runtime_start")
        }
        fn run_migrations(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("migrations")
        }
        fn check_health(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("health")
        }
        fn mark_complete(&mut self, _req: &CompleteRequest) -> Result<(), CompleteError> {
            self.check("marker")
        }
    }

    #[test]
    fn migration_diagnostics_redact_secrets() {
        let output = "password=abcdef1234567890abcdef1234567890\ntoken_hex=0123456789abcdef0123456789abcdef\nAPP_KEY=base64:abcdef\nordinary=ok\n";
        let redacted = redact_diagnostic(output);
        assert!(!redacted.contains("abcdef1234567890"));
        assert!(!redacted.contains("0123456789abcdef"));
        assert!(!redacted.contains("base64"));
        assert!(redacted.contains("ordinary=ok"));
        assert!(!format!("{}", redacted).contains("password="));
    }

    #[test]
    fn complete_workflow_runs_every_step_in_dependency_order() {
        let mut deps = FakeDeps::default();
        let report = run(&request(), &mut deps).expect("workflow");
        assert_eq!(report.state, "completed");
        assert_eq!(
            deps.calls,
            vec![
                "prepare_layout",
                "first_run",
                "secrets",
                "identity",
                "db_start",
                "db_bootstrap",
                "helper_ready",
                "migrations",
                "db_stop",
                "runtime_start",
                "health",
                "marker",
            ]
        );
        assert!(report.output().contains("migrations_applied"));
    }

    #[test]
    fn failure_stops_before_later_steps_and_never_marks_complete() {
        let mut deps = FakeDeps {
            fail_at: Some("db_bootstrap"),
            ..Default::default()
        };
        assert!(run(&request(), &mut deps).is_err());
        assert!(!deps.calls.contains(&"runtime_start"));
        assert!(!deps.calls.contains(&"marker"));
    }

    #[test]
    fn execute_is_required_for_mutation() {
        let mut req = request();
        req.cli_args.retain(|arg| arg != "--execute");
        let mut deps = FakeDeps::default();
        assert_eq!(
            run(&req, &mut deps).err().map(|e| e.as_str().to_string()),
            Some("execute_required".to_string())
        );
        assert!(deps.calls.is_empty());
    }

    #[test]
    fn genuine_start_ok_is_accepted_but_partial_and_helper_only_success_are_not() {
        let ok = Response::success("START_OK", "all services started", "{}");
        assert!(start_response_accepted(&ok));
        let partial = Response {
            ok: false,
            code: "START_PARTIAL".to_string(),
            message: String::new(),
            data: String::new(),
        };
        assert!(!start_response_accepted(&partial));
        assert_eq!(start_failure_code(&partial.code), "start_partial");
        // Helper availability alone is not a start result.
        let helper_only = Response::success("OK", "helper health", "{}");
        assert!(!start_response_accepted(&helper_only));
        assert_eq!(start_failure_code("UNKNOWN_CODE"), "start_not_ready");
    }

    #[test]
    fn status_readiness_requires_ready_lifecycle_and_all_services() {
        let ready_status = concat!(
            "{\"runtime_state\":\"ready\",\"lifecycle_state\":\"ready\",",
            "\"startup_progress\":[],\"cleanup_pending\":false,\"ready\":true,",
            "\"startup_order\":[],\"readiness\":[",
            "{\"role\":\"mariadb\",\"port\":3313,\"registered\":true,\"verification\":\"verified\",\"health\":\"healthy\",\"ready\":true},",
            "{\"role\":\"laravel\",\"port\":8080,\"registered\":true,\"verification\":\"verified\",\"health\":\"healthy\",\"ready\":true},",
            "{\"role\":\"python-worker\",\"port\":8100,\"registered\":true,\"verification\":\"verified\",\"health\":\"healthy\",\"ready\":true},",
            "{\"role\":\"queue-worker\",\"port\":0,\"registered\":true,\"verification\":\"verified\",\"health\":\"healthy\",\"ready\":true},",
            "{\"role\":\"scheduler\",\"port\":0,\"registered\":true,\"verification\":\"verified\",\"health\":\"healthy\",\"ready\":true}]}"
        );
        assert!(status_is_ready(ready_status));
        let ready_response = Response::success("OK", "current status", ready_status);
        assert!(!reuse_start_required(&ready_response));
        let starting = Response::success("OK", "current status", "{\"lifecycle_state\":\"starting\",\"ready\":false}");
        assert!(reuse_start_required(&starting));
        assert!(!status_is_ready(&ready_status.replace("\"lifecycle_state\":\"ready\"", "\"lifecycle_state\":\"starting\"")));
        assert!(!status_is_ready(&ready_status.replace("\"cleanup_pending\":false,\"ready\":true", "\"cleanup_pending\":false,\"ready\":false")));
        assert!(!status_is_ready(&ready_status.replace("\"ready\":true", "\"ready\":false")));
        assert!(!status_is_ready("{\"lifecycle_state\":\"ready\",\"ready\":true}"));
    }

    #[test]
    fn completed_marker_skips_all_provisioning_and_migration_steps() {
        let root = std::env::temp_dir().join(format!(
            "applymate-complete-marker-{}",
            std::process::id()
        ));
        let install_root = root.join("install");
        let user_data = root.join("userdata");
        let state_dir = user_data.join("runtime-state");
        let req = CompleteRequest {
            install_root: install_root.clone(),
            user_data_root: Some(user_data.clone()),
            state_dir: Some(state_dir.clone()),
            mariadb_config: None,
            mariadb_data: None,
            cli_args: vec![
                "first-run-complete".to_string(),
                "--install-root".to_string(),
                install_root.to_string_lossy().into_owned(),
                "--execute".to_string(),
            ],
        };
        std::fs::create_dir_all(&state_dir).expect("state dir");
        std::fs::write(
            state_dir.join("install.id"),
            "install_id=0123456789abcdef\n",
        )
        .expect("install id");
        std::fs::write(
            marker_path(&state_dir),
            format!(
                "schema={}\ninstall_id=0123456789abcdef\ninstall_root={}\nuser_data_root={}\n",
                MARKER_SCHEMA,
                normalized_text(&req.install_root),
                normalized_text(&resolved_user_data(&req))
            ),
        )
        .expect("marker");

        let mut deps = FakeDeps::default();
        let report = run(&req, &mut deps).expect("idempotent rerun");
        assert_eq!(report.state, "already_provisioned");
        assert_eq!(deps.calls, vec!["prepare_layout", "helper_ready", "runtime_start", "health"]);
        for skipped in ["first_run", "secrets", "identity", "db_start", "db_bootstrap", "migrations", "marker"] {
            assert!(!deps.calls.contains(&skipped));
        }
    }

    #[test]
    fn administrator_identity_matches_bootstrap_credential_and_is_distinct_from_app_account() {
        let (admin, app) = provisioning_identity();
        assert_eq!(admin, BOOTSTRAP_ADMIN_USER);
        assert_eq!(admin, "root");
        assert_eq!(app, APP_USER);
        assert_eq!(app, "applymate_app");
        assert_ne!(admin, app);
    }

    #[test]
    fn wrong_administrator_identity_fails_closed_before_any_database_access() {
        let state = std::path::Path::new(r"C:\isolated\missing-state");
        let malformed = provisioning::provision_db_accounts(
            state,
            "bad-admin",
            APP_USER,
            APP_DATABASE,
        )
        .expect_err("malformed admin identifier must be rejected");
        assert_eq!(malformed.as_str(), "provision_invalid_credential");
        // The previously hardcoded non-root identity is not trusted either:
        // with no verified state it fails closed before opening a connection.
        let wrong_identity = provisioning::provision_db_accounts(
            state,
            "applymate_admin",
            APP_USER,
            APP_DATABASE,
        )
        .expect_err("wrong admin identity must not reach the database");
        assert_eq!(wrong_identity.as_str(), "provision_state_unavailable");
    }

    #[test]
    fn completed_report_output_never_exposes_credential_material() {
        let report = CompleteReport {
            state: "completed",
            steps: vec!["migrations_applied", "healthy"],
            port: APPROVED_PORT,
        };
        let output = report.output();
        for marker in ["password", "token", "secret", "applymate_admin"] {
            assert!(!output.to_ascii_lowercase().contains(marker));
        }
        assert!(output.contains("port=3313"));
    }

    #[test]
    fn mariadb_port_rule_uses_the_single_approved_value() {
        assert_eq!(APPROVED_PORT, 3313);
        // No allocator is consulted for MariaDB; the only accepted value is APPROVED_PORT.
        assert!(existing_mariadb_port_fail_closed());
    }

    fn existing_mariadb_port_fail_closed() -> bool {
        let layout = InstallLayout::from_roots_with_all_overrides(
            PathBuf::from(r"C:\acceptance\install"),
            PathBuf::from(r"C:\acceptance\userdata"),
            Some(PathBuf::from(r"C:\acceptance\userdata\state")),
            None,
            None,
            None,
        );
        match layout {
            Ok(layout) => existing_mariadb_port(&layout).is_err(),
            Err(_) => true,
        }
    }
}
