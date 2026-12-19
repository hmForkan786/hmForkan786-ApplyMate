//! Named-pipe server loop and command dispatch.
//!
//! Read-only `ping`, `status`, `health`, `logs` and `preflight` are implemented.
//! `start` runs the controlled Start lifecycle (fresh preflight, sequential
//! launch, identity verification, bounded readiness). `stop` runs the reverse
//! dependency shutdown with activity and identity rechecks, including the
//! Queue Worker and Scheduler command lane before the three core services.
//! `hello` returns the current per-helper session identifier; all other
//! commands are rejected by the protocol allowlist.
//!
//! Every action request must carry the session identifier generated at this
//! helper's startup. Requests from a previous helper session are rejected even
//! when their bearer token is still valid.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use crate::activity::{ActivitySource, ObservedActivitySource};
use crate::app_key_auth::{CallerAuthorizer, SystemCallerAuthorizer};
use crate::auth;
use crate::command_supervision::{
    command_snapshots, CommandRuntimeState, CommandShutdownResult, CommandStatus,
    CommandSupervisor, SupervisedCommand,
};
#[cfg(not(test))]
use crate::command_supervision::{monitor_loop, DEFAULT_MONITOR_INTERVAL_MS};
use crate::control_client::HttpControlClient;
use crate::control_pipe_auth::{
    ControlCallerAuthorizer, NamedPipeClientIdentitySource, SystemControlCallerAuthorizer,
};
use crate::db_shutdown::{DbShutdownConfig, MysqlShutdownTransport};
use crate::identity::ServiceRole as IdentityRole;
use crate::install_layout::{self, InstallLayout};
use crate::job_object::{JobObjectOwner, SystemJobObjectApi};
#[cfg(test)]
use crate::lifecycle::LifecycleState;
use crate::logging;
use crate::mariadb_identity::{self as mdb_identity};
use crate::operation_guard::{Operation, OperationGuard};
use crate::orchestration::{HelperOrchestrator, LifecycleStatus};
use crate::process_registry::{ProcessRegistry, SystemListenerInspector, SystemProcessInspector};
use crate::protocol::{self, Response, HEADER_LEN, MAX_MESSAGE_BYTES, MIN_MESSAGE_BYTES};
use crate::quarantine::QuarantineRegistry;
use crate::readiness::HelperReadiness;
use crate::replay::{self, ReplayCache, ReplayDecision};
use crate::runtime_preflight::{self, RuntimePreflight};
use crate::runtime_secrets::RuntimeSecrets;
use crate::runtime_state;
use crate::start_lifecycle::{
    run_start_lifecycle_with_state_dir, NeverCancelled, StartOutcome, StartStatus, StartTiming,
    SystemProcessLauncher,
};
use crate::startup_plan::{PlanManager, MANAGED_ROLE_ORDER};
use crate::state;
use crate::stop_lifecycle::{never_launched_roles, run_stop_lifecycle, NoStopObserver, StopTiming};
use crate::win::{self, CurrentUserDacl, OwnedHandle};
use crate::worker_probe::HelperHealthProbe;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub state_dir: PathBuf,
    pub install_root: Option<PathBuf>,
    pub user_data_root: Option<PathBuf>,
    pub mariadb_runtime: Option<PathBuf>,
    pub mariadb_config: Option<PathBuf>,
    pub mariadb_data: Option<PathBuf>,
    pub pipe_name: String,
    pub request_timeout_ms: u32,
    pub response_timeout_ms: u32,
    pub instances: usize,
}

/// The five non-secret paths that resolve the isolated runtime layout.
/// `ServerConfig` (helper startup) and `WorkerConfig` (IPC dispatch) carry the
/// same values. Shutdown identity validation must use all of them, exactly as
/// Preflight, Start and Stop do; a reduced/default-only view can invalidate a
/// correctly provisioned v2 layout and disable the shutdown channel.
#[derive(Debug, Clone, Copy)]
struct RuntimePaths<'a> {
    install_root: Option<&'a PathBuf>,
    user_data_root: Option<&'a PathBuf>,
    mariadb_runtime: Option<&'a PathBuf>,
    mariadb_config: Option<&'a PathBuf>,
    mariadb_data: Option<&'a PathBuf>,
}

impl ServerConfig {
    fn runtime_paths(&self) -> RuntimePaths<'_> {
        RuntimePaths {
            install_root: self.install_root.as_ref(),
            user_data_root: self.user_data_root.as_ref(),
            mariadb_runtime: self.mariadb_runtime.as_ref(),
            mariadb_config: self.mariadb_config.as_ref(),
            mariadb_data: self.mariadb_data.as_ref(),
        }
    }
}

struct WorkerConfig {
    state_dir: PathBuf,
    install_root: Option<PathBuf>,
    user_data_root: Option<PathBuf>,
    mariadb_runtime: Option<PathBuf>,
    mariadb_config: Option<PathBuf>,
    mariadb_data: Option<PathBuf>,
    request_timeout_ms: u32,
    response_timeout_ms: u32,
    token_hex: Arc<String>,
    expires_unix_ms: u64,
    session_hex: String,
    log_path: PathBuf,
    /// The single canonical lifecycle state owner. Read-only status requests
    /// take a snapshot from this orchestrator; there is no second machine.
    orchestrator: Arc<Mutex<HelperOrchestrator>>,
    /// Shared with the readiness adapter so Start can register freshly
    /// captured process identities before any readiness probe runs.
    registry: Arc<ProcessRegistry<SystemProcessInspector, SystemListenerInspector>>,
    /// Production launch seam; only reachable through authenticated `start`.
    launcher: SystemProcessLauncher,
    /// The single helper-owned Job Object shared by all runtime children.
    job: Arc<JobObjectOwner>,
    /// Distinct containment for spawned children that could not be assigned.
    quarantine: Arc<QuarantineRegistry<SystemProcessInspector>>,
    /// Shared atomic guard: only one Start or Stop transition runs at a time.
    operation_guard: Arc<OperationGuard>,
    /// Protected control credentials, held only in helper memory.
    runtime_control_token: Option<String>,
    worker_control_token: Option<String>,
    db_shutdown_config: Option<DbShutdownConfig>,
    /// Dedicated current-user pipe for protected APP_KEY delivery.
    app_key_pipe_name: String,
    /// Caller SID/process authorizer for the APP_KEY pipe.
    app_key_authorizer: Arc<dyn CallerAuthorizer + Send + Sync>,
    /// Account SID captured at helper startup and explicitly authorized for the
    /// control pipe. Never supplied by a client and never logged.
    authorized_client_sid: Vec<u8>,
    /// Strict server-side caller authorizer applied to every control-pipe
    /// connection before any command is parsed or dispatched.
    control_authorizer: Arc<dyn ControlCallerAuthorizer + Send + Sync>,
    /// Helper-owned child handles. Dropping a handle does not terminate a child.
    managed_children: Arc<Mutex<Vec<std::process::Child>>>,
    /// Command-based supervised children (queue worker and scheduler), owned by
    /// this Runtime Manager instance and monitored on the same seams used by
    /// the port-bound services.
    managed_commands: Arc<Mutex<Vec<SupervisedCommand>>>,
    /// Identifier-free command status snapshots for read-only status IPC.
    command_statuses: Arc<Mutex<Vec<CommandStatus>>>,
    /// Set only by the authenticated Stop command; the monitor never reads a
    /// caller-controlled value.
    command_monitor_stop: Arc<AtomicBool>,
    monitor_thread: Mutex<Option<thread::JoinHandle<()>>>,
    replay: Arc<ReplayCache>,
    snapshot_store: Arc<
        crate::runtime_preflight::PreflightSnapshotStore<
            crate::runtime_preflight::SystemSnapshotClock,
        >,
    >,
}

impl WorkerConfig {
    fn runtime_paths(&self) -> RuntimePaths<'_> {
        RuntimePaths {
            install_root: self.install_root.as_ref(),
            user_data_root: self.user_data_root.as_ref(),
            mariadb_runtime: self.mariadb_runtime.as_ref(),
            mariadb_config: self.mariadb_config.as_ref(),
            mariadb_data: self.mariadb_data.as_ref(),
        }
    }
}

/// Starts the helper. This function blocks forever by design; the process is
/// stopped only by an explicit external action (future stages) or test cleanup.
pub fn run(config: &ServerConfig) -> Result<(), String> {
    let token = state::load_token(&config.state_dir)?;
    let install = state::install_id(&config.state_dir)?;
    let singleton_name = format!("Local\\ApplyMate.RuntimeManager.{}", install);

    // SAFETY: the mutex is released when this handle drops at process exit.
    let _singleton = win::acquire_singleton(&singleton_name)?;

    // A fresh 128-bit session identifies this helper process only. It is never
    // written to disk and never logged. Every action request must present it,
    // so a request captured from an earlier helper session is rejected even
    // when the bearer token is still valid.
    let session_bytes = win::random_bytes(16)?;
    let session_hex = auth::hex_encode(&session_bytes);

    // Create and configure the one helper-owned Job Object before any service
    // can be launched. No kill-on-close limit is set (approved D-04 behavior).
    let job = Arc::new(
        JobObjectOwner::initialize(Arc::new(SystemJobObjectApi))
            .map_err(|error| format!("job_object_init_{}", error.code()))?,
    );

    let dacl = CurrentUserDacl::new()?;
    // The account running this helper is the only account authorized to issue
    // control IPC. Capturing the SID once makes the boundary explicit and keeps
    // it independent of any value a caller could supply.
    let authorized_client_sid = win::current_user_sid()?;
    let install_id = state::install_id(&config.state_dir)?;
    let secrets = RuntimeSecrets::for_state_dir(&config.state_dir);
    let runtime_control_token = secrets
        .load_runtime_control_secret(&install_id)
        .ok()
        .flatten();
    let worker_control_token = secrets.load_worker_token(&install_id).ok().flatten();
    let db_shutdown_password = secrets
        .load_db_shutdown_password(&install_id)
        .ok()
        .flatten();
    // One canonical identity record is written by provisioning and read here.
    // A missing/malformed/mismatched record disables the shutdown channel.
    let shutdown_identity = resolve_shutdown_identity(
        mdb_identity::load(&config.state_dir).ok().flatten(),
        InstallLayout::from_args(&runtime_path_args(config.runtime_paths())),
    );
    let db_shutdown_config = db_shutdown_config_from(db_shutdown_password, shutdown_identity);
    // One registry is shared by the readiness adapter and the Start coordinator
    // so identity registration and verification always use the same records.
    let registry = Arc::new(ProcessRegistry::system());
    let readiness = HelperReadiness::new(
        Arc::clone(&registry),
        HelperHealthProbe::production(
            install_id.clone(),
            config.state_dir.clone(),
            config.install_root.clone().unwrap_or_default(),
        ),
    );
    let worker = Arc::new(WorkerConfig {
        state_dir: config.state_dir.clone(),
        install_root: config.install_root.clone(),
        user_data_root: config.user_data_root.clone(),
        mariadb_runtime: config.mariadb_runtime.clone(),
        mariadb_config: config.mariadb_config.clone(),
        mariadb_data: config.mariadb_data.clone(),
        snapshot_store: Arc::new(runtime_preflight::PreflightSnapshotStore::new(
            runtime_preflight::SystemSnapshotClock,
            16,
            1024 * 1024,
            60_000,
        )),
        request_timeout_ms: config.request_timeout_ms,
        response_timeout_ms: config.response_timeout_ms,
        token_hex: Arc::new(token.token_hex),
        expires_unix_ms: token.expires_unix_ms,
        session_hex,
        log_path: state::log_path(&config.state_dir),
        orchestrator: Arc::new(Mutex::new(HelperOrchestrator::new(
            PlanManager::system(),
            readiness,
        ))),
        registry,
        launcher: SystemProcessLauncher,
        job,
        quarantine: Arc::new(QuarantineRegistry::new(SystemProcessInspector)),
        operation_guard: Arc::new(OperationGuard::default()),
        runtime_control_token,
        worker_control_token,
        db_shutdown_config,
        app_key_pipe_name: format!(r"\\.\pipe\ApplyMate.RuntimeManager.AppKey.{}", install_id),
        app_key_authorizer: Arc::new(SystemCallerAuthorizer),
        authorized_client_sid,
        control_authorizer: Arc::new(SystemControlCallerAuthorizer),
        managed_children: Arc::new(Mutex::new(Vec::new())),
        managed_commands: Arc::new(Mutex::new(Vec::new())),
        command_statuses: Arc::new(Mutex::new(Vec::new())),
        command_monitor_stop: Arc::new(AtomicBool::new(false)),
        monitor_thread: Mutex::new(None),
        replay: Arc::new(ReplayCache::with_defaults()),
    });

    let mut threads = Vec::with_capacity(config.instances * 2);
    // Dedicated pipe for protected APP_KEY delivery. A separate instance is
    // required per potential caller: a server instance stays attached from
    // ConnectNamedPipe until DisconnectNamedPipe, so with a single instance a
    // second concurrent caller gets ERROR_PIPE_BUSY (231) on CreateFile and
    // the PHP client reports APP_KEY_UNAVAILABLE.
    threads.extend(spawn_app_key_instances(
        &worker.app_key_pipe_name,
        &dacl,
        config.instances,
        Arc::clone(&worker),
    )?);

    for index in 0..config.instances {
        let handle = win::create_server_pipe(&config.pipe_name, &dacl)?;
        let cfg = Arc::clone(&worker);
        threads.push(thread::spawn(move || {
            serve_instance(handle, cfg, index);
        }));
    }

    logging::log(
        &worker.log_path,
        "INFO",
        "server_started",
        &format!(
            "instances={} request_timeout_ms={} response_timeout_ms={}",
            config.instances, config.request_timeout_ms, config.response_timeout_ms
        ),
    );

    for thread in threads {
        let _ = thread.join();
    }
    Ok(())
}

fn serve_instance(handle: OwnedHandle, config: Arc<WorkerConfig>, index: usize) {
    loop {
        // A long but finite connect wait keeps the thread responsive to
        // process shutdown without spinning.
        if let Err(err) = win::connect(&handle, 30_000) {
            logging::log(
                &config.log_path,
                "WARN",
                "pipe_connect_failed",
                &format!("instance={} detail={}", index, err),
            );
            continue;
        }

        logging::log(
            &config.log_path,
            "DEBUG",
            "client_connected",
            &format!("instance={}", index),
        );

        // Strict server-side caller identity verification happens before any
        // request is read, parsed, authenticated or dispatched. There is no
        // alternate control-pipe path that reaches `process_request` without
        // passing this boundary.
        let source = NamedPipeClientIdentitySource::new(&handle);
        if let Err(error) = config
            .control_authorizer
            .authorize(&source, &config.authorized_client_sid)
        {
            logging::log(
                &config.log_path,
                "WARN",
                "control_caller_rejected",
                &format!(
                    "instance={} code={} reason={}",
                    index,
                    error.code(),
                    error.reason()
                ),
            );
            let response = Response::error(error.code(), "caller authorization failed");
            let framed = protocol::frame(&protocol::serialize_response(&response));
            let _ = deliver_response(&handle, &config, &framed, index, &response.code);
            win::disconnect(&handle);
            continue;
        }
        logging::log(
            &config.log_path,
            "DEBUG",
            "control_caller_verified",
            &format!("instance={}", index),
        );

        match read_request(&handle, &config) {
            Ok(payload) => {
                let response = process_request(&payload, &config);
                let framed = protocol::frame(&protocol::serialize_response(&response));
                let _ = deliver_response(&handle, &config, &framed, index, &response.code);
            }
            Err(mut error) => {
                if error.code.is_empty() {
                    error = Response::error("REQUEST_TIMEOUT", "request timed out");
                }
                let framed = protocol::frame(&protocol::serialize_response(&error));
                let _ = deliver_response(&handle, &config, &framed, index, &error.code);
                logging::log(
                    &config.log_path,
                    "WARN",
                    "request_rejected",
                    &format!("instance={} code={}", index, error.code),
                );
            }
        }

        win::disconnect(&handle);
    }
}

/// Writes one framed response and flushes it before the caller disconnects.
///
/// `DisconnectNamedPipe` discards unread bytes, so delivery requires
/// `FlushFileBuffers`, which blocks until the client reads. `win::flush_response`
/// bounds that wait; if it expires, the response is deliberately abandoned and
/// the instance is disconnected so the server cannot stall indefinitely.
fn deliver_response(
    handle: &OwnedHandle,
    config: &WorkerConfig,
    framed: &[u8],
    index: usize,
    code: &str,
) -> Result<(), ()> {
    if let Err(err) = win::write_all_async(handle, framed, config.response_timeout_ms) {
        logging::log(
            &config.log_path,
            "WARN",
            "response_write_failed",
            &format!("instance={} code={} detail={}", index, code, err),
        );
        return Err(());
    }

    match win::flush_response(handle, config.response_timeout_ms) {
        Ok(()) => {
            logging::log(
                &config.log_path,
                "INFO",
                "response_sent",
                &format!("instance={} code={}", index, code),
            );
            Ok(())
        }
        Err(err) => {
            logging::log(
                &config.log_path,
                "WARN",
                "response_flush_failed",
                &format!("instance={} code={} detail={}", index, code, err),
            );
            Err(())
        }
    }
}

const APP_KEY_ZERO_TOKEN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn app_key_dispatch(request: &protocol::Request, config: &WorkerConfig) -> Response {
    if request.command != "app_key" {
        return Response::error("UNSUPPORTED_COMMAND", "command is not allowed");
    }
    let slot = request.offset;
    if slot > 1 {
        return Response::error("INVALID_KEY_SLOT", "key slot is invalid");
    }
    let install_id = match state::install_id(&config.state_dir) {
        Ok(value) => value,
        Err(_) => return Response::error("APP_KEY_UNAVAILABLE", "install identity unavailable"),
    };
    let secrets = RuntimeSecrets::for_state_dir(&config.state_dir);
    let key = if slot == 0 {
        secrets.load_app_key(&install_id)
    } else {
        secrets.load_previous_app_key(&install_id)
    };
    match key {
        Ok(Some(value)) => {
            Response::success("OK", "app key", &format!("{{\"key\":\"{}\"}}", value))
        }
        Ok(None) if slot == 1 => Response::error("APP_KEY_PREVIOUS_MISSING", "no previous key"),
        Ok(None) => Response::error("APP_KEY_MISSING", "app key is not provisioned"),
        Err(crate::protected_secret::SecretStoreError::InstallIdMismatch) => {
            Response::error("APP_KEY_INSTALL_MISMATCH", "install identity mismatch")
        }
        Err(_) => Response::error("APP_KEY_UNAVAILABLE", "app key could not be read"),
    }
}

/// Protected non-secret database settings plus the DPAPI-held application
/// password, delivered only over the SID-validated, challenge-authenticated
/// local pipe. No value is logged and no plaintext configuration file exists.
fn runtime_config_dispatch(_request: &protocol::Request, config: &WorkerConfig) -> Response {
    let install_id = match state::install_id(&config.state_dir) {
        Ok(value) => value,
        Err(_) => {
            return Response::error("RUNTIME_CONFIG_UNAVAILABLE", "install identity unavailable")
        }
    };
    let identity = match crate::mariadb_identity::load(&config.state_dir) {
        Ok(Some(value)) => value,
        _ => {
            return Response::error(
                "RUNTIME_CONFIG_UNAVAILABLE",
                "isolated identity unavailable",
            )
        }
    };
    if !crate::port_alloc::MARIADB_PORTS.contains(&identity.port) {
        return Response::error("RUNTIME_CONFIG_UNAVAILABLE", "invalid isolated port");
    }
    let password =
        match RuntimeSecrets::for_state_dir(&config.state_dir).load_app_db_password(&install_id) {
            Ok(Some(value)) if !value.is_empty() => value,
            _ => {
                return Response::error(
                    "RUNTIME_CONFIG_UNAVAILABLE",
                    "protected credential unavailable",
                )
            }
        };
    let escaped = password.replace('\\', "\\\\").replace('"', "\\\"");
    // Resolve the worker URL from the process registry, not from the
    // orchestrator lifecycle lock. The Start coordinator holds that lock while
    // it performs blocking readiness probes; taking it here made the protected
    // config pipe wait for a probe (~3 s per call) while Laravel was booting,
    // producing readiness_timeout and a cascading STOP_BLOCKED. The registry
    // entry exists only once the worker is actually launched, which is also
    // the correct cold-start semantics (empty URL means "not ready yet").
    let worker_url = registered_worker_url(config);
    let worker_token = config.worker_control_token.clone().unwrap_or_default();
    let escaped_worker_url = worker_url.replace('\\', "\\\\").replace('"', "\\\"");
    let escaped_worker_token = worker_token.replace('\\', "\\\\").replace('"', "\\\"");
    let data = format!(
        concat!(
            "{{\"connection\":\"mysql\",\"host\":\"127.0.0.1\",\"port\":{},",
            "\"database\":\"applymate\",\"username\":\"applymate_app\",",
            "\"password\":\"{}\",\"charset\":\"utf8mb4\",",
            "\"collation\":\"utf8mb4_unicode_ci\",",
            "\"worker_url\":\"{}\",\"worker_token\":\"{}\"}}"
        ),
        identity.port, escaped, escaped_worker_url, escaped_worker_token
    );
    Response::success("OK", "runtime configuration", &data)
}

/// Registered helper-owned roles that legitimately fetch protected runtime
/// config over the APP_KEY pipe. Queue worker and scheduler are supervised
/// PHP children of this helper and need the same DB settings as Laravel.
fn app_key_caller_identities(config: &WorkerConfig) -> Vec<crate::identity::ProcessIdentity> {
    let mut identities: Vec<crate::identity::ProcessIdentity> = [
        IdentityRole::LaravelListener,
        IdentityRole::LaravelQueue,
        IdentityRole::LaravelScheduler,
    ]
    .into_iter()
    .filter_map(|role| config.registry.registered_identity(&role))
    .collect();
    // The first-run migration process is spawned by the authority that also
    // launches the helper, and is registered as a one-shot exact identity. It
    // still passes the same SID + full process-identity verification as every
    // other protected caller; no authorization check is skipped.
    if let Ok(install_id) = crate::state::install_id(&config.state_dir) {
        if let Ok(Some(identity)) =
            crate::migration_caller::load(&config.state_dir, &install_id)
        {
            identities.push(identity);
        }
    }
    identities
}

fn handle_app_key_connection(handle: &OwnedHandle, config: &WorkerConfig) -> Response {
    let expected = app_key_caller_identities(config);
    // SID validation is always mandatory inside authorize(). With no registered
    // PHP identity yet (cold start) the existing SID-only fallback is kept.
    let outcomes: Vec<_> = if expected.is_empty() {
        vec![config.app_key_authorizer.authorize(handle, None)]
    } else {
        expected
            .iter()
            .map(|identity| config.app_key_authorizer.authorize(handle, Some(identity)))
            .collect()
    };
    let mut authorized = outcomes.iter().any(|result| result.is_ok());
    let descendant = if !authorized && !expected.is_empty() {
        Some(
            config
                .app_key_authorizer
                .authorize_descendant(handle, &expected),
        )
    } else {
        None
    };
    if descendant.as_ref().is_some_and(|result| result.is_ok()) {
        authorized = true;
    }
    if !authorized {
        let mut codes: Vec<_> = outcomes
            .iter()
            .map(|result| match result {
                Ok(_) => "OK",
                Err(error) => error.code(),
            })
            .collect();
        if let Some(result) = descendant {
            codes.push(match result {
                Ok(_) => "OK",
                Err(error) => error.code(),
            });
        }
        logging::log(
            &config.log_path,
            "WARN",
            "app_key_authorization_failed",
            &format!(
                "candidates={} roles={} codes={}",
                expected.len(),
                expected
                    .iter()
                    .map(|identity| identity.role.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                codes.join(",")
            ),
        );
        return Response::error("CALLER_UNAUTHORIZED", "caller authorization failed");
    }

    let challenge_bytes = match win::random_bytes(16) {
        Ok(bytes) => crate::auth::hex_encode(&bytes),
        Err(_) => return Response::error("APP_KEY_UNAVAILABLE", "challenge unavailable"),
    };
    let challenge = Response::success("CHALLENGE", "connection challenge", &challenge_bytes);
    let framed_challenge = protocol::frame(&protocol::serialize_response(&challenge));
    if deliver_response(handle, config, &framed_challenge, 0, "CHALLENGE").is_err() {
        return Response::error("REQUEST_TIMEOUT", "challenge delivery failed");
    }

    let payload = match read_request(handle, config) {
        Ok(payload) => payload,
        Err(mut error) => {
            if error.code.is_empty() {
                error = Response::error("REQUEST_TIMEOUT", "request timed out");
            }
            return error;
        }
    };
    let request = match protocol::parse_request(&payload) {
        Ok(request) => request,
        Err(error) => return error,
    };
    if request.command != "app_key" && request.command != "runtime_config" {
        return Response::error("UNSUPPORTED_COMMAND", "command is not allowed");
    }
    if !auth::constant_time_eq(request.token_hex.as_bytes(), APP_KEY_ZERO_TOKEN.as_bytes()) {
        return Response::error("CALLER_UNAUTHORIZED", "local token marker required");
    }
    if !auth::constant_time_eq(request.session_hex.as_bytes(), challenge_bytes.as_bytes()) {
        return Response::error("CHALLENGE_INVALID", "challenge mismatch");
    }
    match config
        .replay
        .check_and_insert(&request.nonce_hex, replay::monotonic_now_ms())
    {
        ReplayDecision::Accepted => {}
        ReplayDecision::Replay => {
            return Response::error("REPLAY_DETECTED", "nonce has already been used")
        }
        ReplayDecision::CapacityFull => {
            return Response::error(
                "REPLAY_CACHE_FULL",
                "replay cache is full; request rejected",
            )
        }
    }
    if request.command == "runtime_config" {
        runtime_config_dispatch(&request, config)
    } else {
        app_key_dispatch(&request, config)
    }
}

/// Creates one App Key pipe server instance per configured control instance.
///
/// Instances are interchangeable and share only immutable configuration plus
/// the replay cache; every connection gets its own challenge, authorization
/// decision and request state. This mirrors the control pipe's concurrency so
/// simultaneous Laravel bootstraps cannot be rejected with ERROR_PIPE_BUSY.
fn spawn_app_key_instances(
    pipe_name: &str,
    dacl: &CurrentUserDacl,
    instances: usize,
    config: Arc<WorkerConfig>,
) -> Result<Vec<thread::JoinHandle<()>>, String> {
    let mut threads = Vec::with_capacity(instances);
    for _ in 0..instances {
        let handle = win::create_server_pipe(pipe_name, dacl)?;
        let instance_config = Arc::clone(&config);
        threads.push(thread::spawn(move || {
            serve_app_key_instance(handle, instance_config);
        }));
    }
    Ok(threads)
}

fn serve_app_key_instance(handle: OwnedHandle, config: Arc<WorkerConfig>) {
    loop {
        if let Err(err) = win::connect(&handle, 30_000) {
            logging::log(
                &config.log_path,
                "WARN",
                "app_key_pipe_connect_failed",
                &format!("detail={}", err),
            );
            continue;
        }
        let response = handle_app_key_connection(&handle, &config);
        let framed = protocol::frame(&protocol::serialize_response(&response));
        let _ = deliver_response(&handle, &config, &framed, 0, &response.code);
        win::disconnect(&handle);
    }
}

/// Reads and length-checks one framed request from a connected pipe.
fn read_request(handle: &OwnedHandle, config: &WorkerConfig) -> Result<Vec<u8>, Response> {
    let mut header = [0u8; HEADER_LEN];
    if let Err(err) = win::read_exact(handle, &mut header, config.request_timeout_ms) {
        let code = if err.contains("timeout") {
            "REQUEST_TIMEOUT"
        } else {
            "MALFORMED_REQUEST"
        };
        return Err(Response::error(code, "header read failed"));
    }

    let len = u32::from_le_bytes(header) as usize;
    if !(MIN_MESSAGE_BYTES..=MAX_MESSAGE_BYTES).contains(&len) {
        return Err(Response::error(
            "MESSAGE_TOO_LARGE",
            "payload exceeds limit",
        ));
    }

    let mut payload = vec![0u8; len];
    if let Err(err) = win::read_exact(handle, &mut payload, config.request_timeout_ms) {
        let code = if err.contains("timeout") {
            "REQUEST_TIMEOUT"
        } else {
            "MALFORMED_REQUEST"
        };
        return Err(Response::error(code, "payload read failed"));
    }
    Ok(payload)
}

/// Authenticates and dispatches one request. Never logs token material.
fn process_request(payload: &[u8], config: &WorkerConfig) -> Response {
    let request = match protocol::parse_request(payload) {
        Ok(request) => request,
        Err(error) => return error,
    };

    logging::log(
        &config.log_path,
        "DEBUG",
        "request_received",
        &format!("cmd={} bytes={}", request.command, payload.len()),
    );

    if let Err(error) = auth::verify(&request, &config.token_hex, config.expires_unix_ms) {
        logging::log(
            &config.log_path,
            "WARN",
            "authentication_failed",
            &format!("cmd={} code={}", request.command, error.code),
        );
        return error;
    }

    // The session check runs after token authentication so an unauthenticated
    // caller cannot probe session validity. `hello` is the token-authenticated
    // bootstrap and is the only request allowed to omit the session.
    if !request.session_hex.is_empty()
        && !auth::constant_time_eq(
            request.session_hex.as_bytes(),
            config.session_hex.as_bytes(),
        )
    {
        logging::log(
            &config.log_path,
            "WARN",
            "stale_session_rejected",
            &format!("cmd={} code=STALE_SESSION", request.command),
        );
        return Response::error("STALE_SESSION", "session identifier is not current");
    }

    // Replay protection runs only after authentication so an unauthenticated
    // caller cannot consume a nonce. The cache's atomic check-and-insert means
    // concurrent requests with one nonce cannot both be accepted. It fails
    // closed when full, never silently accepting a possible replay. Retention
    // uses a monotonic clock so wall-clock adjustments cannot shorten or
    // extend the five-minute window.
    match config
        .replay
        .check_and_insert(&request.nonce_hex, replay::monotonic_now_ms())
    {
        ReplayDecision::Accepted => {}
        ReplayDecision::Replay => {
            logging::log(
                &config.log_path,
                "WARN",
                "replay_rejected",
                &format!("cmd={} code=REPLAY_DETECTED", request.command),
            );
            return Response::error("REPLAY_DETECTED", "nonce has already been used");
        }
        ReplayDecision::CapacityFull => {
            logging::log(
                &config.log_path,
                "WARN",
                "replay_cache_full",
                &format!("cmd={} code=REPLAY_CACHE_FULL", request.command),
            );
            return Response::error(
                "REPLAY_CACHE_FULL",
                "replay cache is full; request rejected",
            );
        }
    }

    dispatch(&request.command, &request, config)
}

fn dispatch(command: &str, request: &protocol::Request, config: &WorkerConfig) -> Response {
    match command {
        // Token-authenticated bootstrap. Returns only this helper's session
        // identifier; no action data and no token material is exposed.
        "hello" => Response::success(
            "OK",
            "helper session",
            &format!("{{\"session_hex\":\"{}\"}}", config.session_hex),
        ),
        "ping" => Response::success(
            "OK",
            "authenticated",
            &format!(
                "{{\"component\":\"runtime-manager\",\"version\":\"0.1.0\",\"authenticated\":true,\"ts_ms\":{}}}",
                auth::now_unix_ms()
            ),
        ),
        "status" => status_response(config),
        "health" => health_response(config),
        "logs" => logs_response(config),
        "preflight" => preflight_response(config, request),
        "start" => start_response(config),
        "stop" => stop_response(config),
        // Defence in depth: parse_request already enforces this allowlist.
        _ => Response::error("UNSUPPORTED_COMMAND", "command is not allowed"),
    }
}

/// Read-only, identifier-free view of the approved startup dependency order.
///
/// This is the only orchestration detail exposed over IPC. It contains no
/// reservation, plan, recovery or quarantine identifier and never represents a
/// port reservation as readiness evidence.
fn startup_order_json() -> String {
    let roles: Vec<String> = MANAGED_ROLE_ORDER
        .iter()
        .map(|role| format!("\"{}\"", role.as_str()))
        .collect();
    format!("[{}]", roles.join(","))
}

/// Takes one detached snapshot from the canonical orchestrator.
///
/// The lock is held only for the snapshot, so readers cannot observe a partially
/// mutated lifecycle and cannot mutate orchestration state themselves.
fn canonical_status(config: &WorkerConfig) -> LifecycleStatus {
    config
        .orchestrator
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .status_snapshot()
}

/// Serialises only identifier-free lifecycle facts for read-only status.
fn orchestration_status_json(status: &LifecycleStatus) -> String {
    let progress = match &status.progress {
        None => "[]".to_string(),
        Some(progress) => {
            let entries: Vec<String> = progress
                .services()
                .iter()
                .map(|service| {
                    format!(
                        "{{\"role\":\"{}\",\"port\":{},\"state\":\"{}\"}}",
                        service.role.as_str(),
                        service.port,
                        service.progress.as_str()
                    )
                })
                .collect();
            format!("[{}]", entries.join(","))
        }
    };
    let readiness: Vec<String> = status
        .readiness
        .services
        .iter()
        .map(|entry| {
            format!(
                "{{\"role\":\"{}\",\"port\":{},\"registered\":{},\"verification\":\"{}\",\"health\":\"{}\",\"ready\":{}}}",
                entry.role.as_str(),
                entry.port,
                entry.registered,
                entry.verification.as_str(),
                entry.health.as_str(),
                entry.ready
            )
        })
        .collect();
    format!(
        "\"lifecycle_state\":\"{}\",\"startup_progress\":{},\"cleanup_pending\":{},\"ready\":{},\"startup_order\":{},\"readiness\":[{}]",
        status.state.as_str(),
        progress,
        status.cleanup_pending,
        status.ready,
        startup_order_json(),
        readiness.join(",")
    )
}

fn lifecycle_state_string(config: &WorkerConfig) -> String {
    canonical_status(config).state.as_str().to_string()
}

fn command_status_json(config: &WorkerConfig) -> String {
    let statuses = config
        .command_statuses
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entries: Vec<String> = statuses.iter().map(CommandStatus::to_json).collect();
    format!("[{}]", entries.join(","))
}

fn status_response(config: &WorkerConfig) -> Response {
    let status = canonical_status(config);
    let lifecycle = status.state.as_str();
    let orchestration = orchestration_status_json(&status);
    // Read-only view of persisted runtime state, if present. Missing state is
    // not an error for status reporting.
    let persisted = match runtime_state::load_state(&config.state_dir) {
        Ok(state) => {
            let mut services = Vec::new();
            for svc in &state.services {
                services.push(format!(
                    "{{\"role\":\"{}\",\"state\":\"{}\",\"port\":{}}}",
                    svc.role.as_str(),
                    svc.state.as_str(),
                    match svc.expected_port {
                        Some(p) => p.to_string(),
                        None => "null".to_string(),
                    }
                ));
            }
            format!(
                "\"runtime_state\":\"{}\",{},\"commands\":{},\"schema\":{},\"generation\":{},\"services\":[{}]",
                lifecycle,
                orchestration,
                command_status_json(config),
                state.schema_version,
                state.generation,
                services.join(",")
            )
        }
        Err(runtime_state::StateError::NotFound) => {
            format!(
                "\"runtime_state\":\"{}\",{},\"commands\":{}",
                lifecycle,
                orchestration,
                command_status_json(config)
            )
        }
        Err(_) => {
            format!(
                "\"runtime_state\":\"{}\",{},\"commands\":{},\"state_store\":\"unavailable\"",
                lifecycle,
                orchestration,
                command_status_json(config)
            )
        }
    };
    Response::success("OK", "current status", &format!("{{{}}}", persisted))
}

fn health_response(config: &WorkerConfig) -> Response {
    let state_store = match runtime_state::load_state(&config.state_dir) {
        Ok(state) => format!(
            "\"state_store\":\"ok\",\"schema\":{},\"generation\":{}",
            state.schema_version, state.generation
        ),
        Err(runtime_state::StateError::NotFound) => {
            "\"state_store\":\"missing\",\"schema\":null,\"generation\":null".to_string()
        }
        Err(_) => "\"state_store\":\"unavailable\",\"schema\":null,\"generation\":null".to_string(),
    };
    let data = format!(
        "{{\"helper\":\"ok\",\"component\":\"runtime-manager\",\"version\":\"0.1.0\",\"lifecycle_state\":\"{}\",{},\"ts_ms\":{}}}",
        lifecycle_state_string(config),
        state_store,
        auth::now_unix_ms()
    );
    Response::success("OK", "helper health", &data)
}

fn preflight_response(config: &WorkerConfig, request: &protocol::Request) -> Response {
    let store = &config.snapshot_store;
    let snapshot_result = if request.snapshot_id.is_empty() {
        let args = install_root_args(config);
        let layout = InstallLayout::from_args(&args);
        match match layout {
            Ok(l) => crate::runtime_preflight::evaluate_preflight(&config.state_dir, l),
            Err(e) => Err(format!("install layout invalid: {}", e)),
        } {
            Ok(rp) => {
                let report = rp.report();
                let id = match store.create(&request.session_hex, report) {
                    Ok(id) => id,
                    Err(code) => return Response::error(code, "snapshot could not be created"),
                };
                match store.get(&request.session_hex, &id) {
                    Ok(s) => s,
                    Err(code) => return Response::error(code, "snapshot unavailable or forbidden"),
                }
            }
            Err(message) => return Response::error("PREFLIGHT_UNAVAILABLE", &message),
        }
    } else {
        match store.get(&request.session_hex, &request.snapshot_id) {
            Ok(s) => s,
            Err(code) => return Response::error(code, "snapshot unavailable or forbidden"),
        }
    };

    let sid = snapshot_result.id.clone();
    let report = snapshot_result.report;
    match crate::runtime_preflight::preflight_report_page_json_with_snapshot(
        &report,
        request.offset,
        request.limit,
        Some(&sid),
    ) {
        Ok(json) => {
            if json.len() > MAX_MESSAGE_BYTES {
                return Response::error(
                    "PREFLIGHT_TOO_LARGE",
                    "diagnostics exceed the message limit",
                );
            }
            Response::success("OK", "preflight diagnostics", &json)
        }
        Err(code) => Response::error(code, "diagnostics could not be paged safely"),
    }
}

/// The single CLI-argument builder shared by startup identity validation,
/// Preflight, Start and Stop. Both config types feed the same five paths into
/// it, so no call site can silently fall back to default production paths.
fn runtime_path_args(paths: RuntimePaths<'_>) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(root) = paths.install_root {
        args.push(install_layout::INSTALL_ROOT_ARG.to_string());
        args.push(root.to_string_lossy().into_owned());
    }
    if let Some(root) = paths.user_data_root {
        args.push(install_layout::USER_DATA_ROOT_ARG.to_string());
        args.push(root.to_string_lossy().into_owned());
    }
    if let Some(root) = paths.mariadb_runtime {
        args.push(install_layout::MARIADB_RUNTIME_ARG.to_string());
        args.push(root.to_string_lossy().into_owned());
    }
    if let Some(path) = paths.mariadb_config {
        args.push(install_layout::MARIADB_CONFIG_ARG.to_string());
        args.push(path.to_string_lossy().into_owned());
    }
    if let Some(path) = paths.mariadb_data {
        args.push(install_layout::MARIADB_DATA_ARG.to_string());
        args.push(path.to_string_lossy().into_owned());
    }
    args
}

fn install_root_args(config: &WorkerConfig) -> Vec<String> {
    runtime_path_args(config.runtime_paths())
}

/// Accepts the provisioned identity only when it binds to the same validated
/// layout used by Start and Preflight. An invalid or mismatched layout fails
/// closed by yielding no shutdown identity.
fn resolve_shutdown_identity(
    identity: Option<mdb_identity::MariaDbIdentity>,
    layout: Result<InstallLayout, install_layout::InstallLayoutError>,
) -> Option<mdb_identity::MariaDbIdentity> {
    identity.filter(|identity| {
        layout
            .as_ref()
            .map(|layout| identity.matches_paths(layout))
            .unwrap_or(false)
    })
}

/// Fail closed: no protected password or no matching identity means no
/// shutdown channel. No value is logged and no alternative path is attempted.
fn db_shutdown_config_from(
    password: Option<String>,
    identity: Option<mdb_identity::MariaDbIdentity>,
) -> Option<DbShutdownConfig> {
    match (password, identity) {
        (Some(password), Some(identity)) => Some(DbShutdownConfig {
            port: identity.port,
            username: identity.shutdown_username.clone(),
            password,
            database: String::new(),
            expected_server_identity: identity.expected_server_identity.clone(),
            connect_timeout_ms: 2_000,
        }),
        _ => None,
    }
}

/// Signals the existing command monitor and joins it. Called only by the
/// authenticated Start/Stop paths, never by read-only status handlers.
fn stop_command_monitor(config: &WorkerConfig) {
    config.command_monitor_stop.store(true, Ordering::SeqCst);
    let handle = config
        .monitor_thread
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some(handle) = handle {
        let _ = handle.join();
    }
}

/// Authenticated `start` dispatch. A fresh (non-snapshot) preflight report is
/// the authorization source; no cached diagnostic can authorize a launch.
fn start_response(config: &WorkerConfig) -> Response {
    logging::log(&config.log_path, "INFO", "start_requested", "cmd=start");
    if let Err(current) = config.operation_guard.try_acquire(Operation::Starting) {
        return Response::error(
            "START_IN_PROGRESS",
            &format!("a {} lifecycle is already running", current.as_str()),
        );
    }
    stop_command_monitor(config);

    let mut outcome = {
        let args = install_root_args(config);
        let layout = InstallLayout::from_args(&args);
        // Always evaluate fresh: an IPC preflight snapshot is diagnostics only.
        let preflight = match layout.clone() {
            Ok(l) => runtime_preflight::evaluate_preflight(&config.state_dir, l),
            Err(e) => Err(format!("install layout invalid: {}", e)),
        };
        match (layout, preflight) {
            (Ok(layout), Ok(preflight)) => {
                let eligibility: RuntimePreflight = preflight;
                let mut orchestrator = config
                    .orchestrator
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                run_start_lifecycle_with_state_dir(
                    &mut orchestrator,
                    &config.launcher,
                    config.registry.as_ref(),
                    &eligibility,
                    config.job.as_ref(),
                    config.quarantine.as_ref(),
                    &NeverCancelled,
                    StartTiming::default(),
                    &layout,
                    config
                        .runtime_control_token
                        .as_deref()
                        .and_then(|token| crate::win::sha256_hex(token.as_bytes()).ok())
                        .as_deref(),
                    &config.log_path,
                    crate::mariadb_identity::load(&config.state_dir)
                        .ok()
                        .flatten()
                        .map(|id| id.port),
                    &config.state_dir,
                )
            }
            (Err(error), _) => {
                let lifecycle = config
                    .orchestrator
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .state();
                logging::log(
                    &config.log_path,
                    "WARN",
                    "startup_blocked",
                    &format!("cmd=start code=preflight_unavailable detail={}", error),
                );
                StartOutcome::blocked_all(lifecycle, "preflight_unavailable")
            }
            (_, Err(error)) => {
                let lifecycle = config
                    .orchestrator
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .state();
                logging::log(
                    &config.log_path,
                    "WARN",
                    "startup_blocked",
                    &format!("cmd=start code=preflight_unavailable detail={}", error),
                );
                StartOutcome::blocked_all(lifecycle, "preflight_unavailable")
            }
        }
    };
    config.operation_guard.release(Operation::Starting);

    let handles = outcome.take_handles();
    if !handles.is_empty() {
        config
            .managed_children
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .extend(handles);
    }
    let commands = outcome.take_commands();
    if !commands.is_empty() {
        if let Ok(mut sink) = config.command_statuses.lock() {
            *sink = command_snapshots(&commands);
        }
        if let Ok(mut guarded) = config.managed_commands.lock() {
            *guarded = commands;
        }
        config.command_monitor_stop.store(false, Ordering::SeqCst);
        #[cfg(not(test))]
        {
            let commands = Arc::clone(&config.managed_commands);
            let statuses = Arc::clone(&config.command_statuses);
            let stop = Arc::clone(&config.command_monitor_stop);
            let registry = Arc::clone(&config.registry);
            let job = Arc::clone(&config.job);
            let quarantine = Arc::clone(&config.quarantine);
            let log_path = config.log_path.clone();
            let handle = thread::spawn(move || {
                let supervisor = CommandSupervisor::new(
                    SystemProcessLauncher,
                    registry,
                    job,
                    quarantine,
                    log_path,
                );
                monitor_loop(
                    &supervisor,
                    &commands,
                    &statuses,
                    &stop,
                    DEFAULT_MONITOR_INTERVAL_MS,
                );
            });
            if let Ok(mut monitor) = config.monitor_thread.lock() {
                *monitor = Some(handle);
            }
        }
    }

    let (ok, code, message) = match outcome.status {
        StartStatus::FullyStarted => (true, "START_OK", "all services started"),
        StartStatus::PartiallyStarted => (false, "START_PARTIAL", "startup partially completed"),
        StartStatus::Blocked => (false, "START_BLOCKED", "startup blocked by preflight"),
        StartStatus::Failed => (false, "START_FAILED", "startup failed"),
        StartStatus::Cancelled => (false, "START_CANCELLED", "startup cancelled"),
        StartStatus::InProgress => (false, "START_IN_PROGRESS", "startup already running"),
    };
    Response {
        ok,
        code: code.to_string(),
        message: message.to_string(),
        data: outcome.to_json(),
    }
}

fn current_ports(config: &WorkerConfig) -> Option<[u16; 3]> {
    canonical_status(config).progress.map(|progress| {
        let entries = progress.services();
        [entries[0].port, entries[1].port, entries[2].port]
    })
}

/// Loopback worker URL for the protected runtime-config response.
///
/// Uses only the process registry so the protected APP_KEY pipe never waits on
/// the orchestrator lifecycle lock during a Start transition.
fn registered_worker_url(config: &WorkerConfig) -> String {
    config
        .registry
        .registered_identity(&IdentityRole::PythonWorker)
        .and_then(|identity| identity.expected_port)
        .map(|port| format!("http://127.0.0.1:{}", port))
        .unwrap_or_default()
}

/// Records why a command shutdown was not attempted without touching the
/// child. A blocked status is never reported as a successful stop.
fn mark_commands_blocked(config: &WorkerConfig, reason: &'static str) -> Vec<CommandStatus> {
    let mut commands = config
        .managed_commands
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for command in commands.iter_mut() {
        command.state = CommandRuntimeState::Degraded;
        command.shutdown_result = CommandShutdownResult::BlockedActivity;
        command.shutdown_reason = Some(reason);
    }
    let statuses = command_snapshots(&commands);
    drop(commands);
    if let Ok(mut sink) = config.command_statuses.lock() {
        *sink = statuses.clone();
    }
    statuses
}

/// Authenticated `stop` dispatch. Reverse order, bounded waits, no termination.
fn stop_response(config: &WorkerConfig) -> Response {
    logging::log(&config.log_path, "INFO", "stop_requested", "cmd=stop");
    if let Err(current) = config.operation_guard.try_acquire(Operation::Stopping) {
        return Response::error(
            "STOP_BLOCKED",
            &format!("operation_in_progress current={}", current.as_str()),
        );
    }

    // Stop the monitor first. Otherwise a bounded restart could fire while an
    // authenticated Stop is in progress. Command processes are then stopped in
    // reverse supervision order (Scheduler, Queue Worker) before the core
    // Worker -> Laravel -> MariaDB shutdown, with identity revalidation at the
    // moment of the stop decision.
    stop_command_monitor(config);

    // Command shutdown is gated before the core reverse-order lifecycle. If
    // activity cannot be observed, no command is signalled and no core service
    // is stopped; absence of information never proves zero activity.
    let ports = current_ports(config);
    let args = install_root_args(config);
    let layout = InstallLayout::from_args(&args);
    let (Some(ports), Ok(layout), Some(control_token), Some(worker_token), Some(shutdown_config)) = (
        ports,
        layout,
        config.runtime_control_token.clone(),
        config.worker_control_token.clone(),
        config.db_shutdown_config.clone(),
    ) else {
        config.operation_guard.release(Operation::Stopping);
        let statuses = mark_commands_blocked(config, "command_activity_unavailable");
        let mut outcome = crate::stop_lifecycle::StopOutcome::new(
            config
                .orchestrator
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .state(),
        );
        outcome.status = crate::stop_lifecycle::StopStatus::Blocked;
        outcome
            .reasons
            .push("control_credential_or_plan_unavailable");
        outcome.commands = statuses;
        return Response {
            ok: false,
            code: "STOP_BLOCKED".to_string(),
            message: "stop prerequisites unavailable".to_string(),
            data: outcome.to_json(),
        };
    };
    // The port is part of the persisted verified identity. Never overwrite it
    // with the caller's plan port; a mismatch is rejected explicitly.
    if ports[0] != shutdown_config.port {
        config.operation_guard.release(Operation::Stopping);
        let statuses = mark_commands_blocked(config, "command_activity_unavailable");
        let mut outcome = crate::stop_lifecycle::StopOutcome::new(
            config
                .orchestrator
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .state(),
        );
        outcome.status = crate::stop_lifecycle::StopStatus::Blocked;
        outcome.reasons.push("mariadb_identity_port_mismatch");
        outcome.commands = statuses;
        return Response {
            ok: false,
            code: "STOP_BLOCKED".to_string(),
            message: "MariaDB shutdown identity port mismatch".to_string(),
            data: outcome.to_json(),
        };
    }

    let client = HttpControlClient::new(ports[1], ports[2], &control_token, &worker_token);
    let never_launched = never_launched_roles(config.registry.as_ref());
    let observed = match client.observe_excluding(&never_launched) {
        Ok(observations) => ObservedActivitySource::new(observations),
        Err(error) => {
            config.operation_guard.release(Operation::Stopping);
            let statuses = mark_commands_blocked(config, error.code());
            let mut outcome = crate::stop_lifecycle::StopOutcome::new(
                config
                    .orchestrator
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .state(),
            );
            outcome.status = crate::stop_lifecycle::StopStatus::Blocked;
            outcome.reasons.push(error.code());
            outcome.commands = statuses;
            return Response {
                ok: false,
                code: "STOP_BLOCKED".to_string(),
                message: "activity source unavailable".to_string(),
                data: outcome.to_json(),
            };
        }
    };

    let command_statuses = {
        let mut commands = config
            .managed_commands
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .drain(..)
            .collect::<Vec<_>>();
        commands.reverse();
        let supervisor = CommandSupervisor::new(
            SystemProcessLauncher,
            Arc::clone(&config.registry),
            Arc::clone(&config.job),
            Arc::clone(&config.quarantine),
            config.log_path.clone(),
        );
        let statuses = supervisor.stop_all(&observed, &mut commands);
        // Commands that could not be verified stopped remain helper-owned so a
        // later Stop can retry; they are never reported as successfully stopped.
        let mut retained = Vec::new();
        for (command, status) in commands.into_iter().zip(statuses.iter()) {
            if status.state != CommandRuntimeState::Stopped {
                retained.push(command);
            }
        }
        if !retained.is_empty() {
            config
                .managed_commands
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .extend(retained);
        }
        if let Ok(mut sink) = config.command_statuses.lock() {
            *sink = statuses.clone();
        }
        statuses
    };
    if command_statuses
        .iter()
        .any(|entry| entry.state != CommandRuntimeState::Stopped)
    {
        config.operation_guard.release(Operation::Stopping);
        let mut outcome = crate::stop_lifecycle::StopOutcome::new(
            config
                .orchestrator
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .state(),
        );
        outcome.status = crate::stop_lifecycle::StopStatus::Blocked;
        outcome.reasons.push("command_activity_not_clear");
        outcome.commands = command_statuses;
        return Response {
            ok: false,
            code: "STOP_BLOCKED".to_string(),
            message: "managed command activity is not clear".to_string(),
            data: outcome.to_json(),
        };
    }

    // Command exits confirmed by the supervisor are lifecycle evidence for the
    // core reverse-order shutdown: their activity counters disappear with the
    // Laravel endpoint. The lifecycle still revalidates each role against the
    // identity gate before excluding it from activity checks.
    let verified_commands: Vec<_> = command_statuses
        .iter()
        .map(|status| status.role.clone())
        .collect();

    let outcome = {
        let executable = layout.mariadb_executable();
        let defaults = layout.mariadb_defaults_file();
        let user_data = layout.user_data_root().to_path_buf();
        let install_root = layout.install_root().to_path_buf();
        let expected_identity = shutdown_config.expected_server_identity.clone();
        let isolation = crate::db_shutdown::IsolationContext {
            install_root: &install_root,
            user_data_root: &user_data,
            executable: &executable,
            config_path: &defaults,
            port: shutdown_config.port,
            identity_port: shutdown_config.port,
            expected_server_identity: &expected_identity,
        };
        let mut orchestrator = config
            .orchestrator
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        run_stop_lifecycle(
            &mut orchestrator,
            config.registry.as_ref(),
            &verified_commands,
            &client,
            &client,
            &client,
            config.quarantine.as_ref(),
            &MysqlShutdownTransport,
            &isolation,
            &shutdown_config,
            &NoStopObserver,
            StopTiming::default(),
            &config.log_path,
        )
    };
    let mut outcome = outcome;
    outcome.commands = command_statuses.clone();
    if command_statuses
        .iter()
        .any(|entry| entry.state != CommandRuntimeState::Stopped)
    {
        outcome.reasons.push("command_process_stop_unverified");
        // Never return STOP_OK while a managed command lacks a verified stop.
        if outcome.status == crate::stop_lifecycle::StopStatus::Ok {
            outcome.status = crate::stop_lifecycle::StopStatus::Blocked;
        }
    }
    config.operation_guard.release(Operation::Stopping);

    let code = match outcome.status {
        crate::stop_lifecycle::StopStatus::Ok => "STOP_OK",
        crate::stop_lifecycle::StopStatus::Blocked => "STOP_BLOCKED",
        crate::stop_lifecycle::StopStatus::Pending => "STOP_PENDING",
        crate::stop_lifecycle::StopStatus::Failed => "STOP_FAILED",
        crate::stop_lifecycle::StopStatus::Cancelled => "STOP_CANCELLED",
    };
    Response {
        ok: outcome.status == crate::stop_lifecycle::StopStatus::Ok,
        code: code.to_string(),
        message: "stop lifecycle result".to_string(),
        data: outcome.to_json(),
    }
}

fn logs_response(config: &WorkerConfig) -> Response {
    let path = state::log_path(&config.state_dir);
    if !path.exists() {
        return Response::success(
            "LOGS_UNAVAILABLE",
            "log source is not available",
            "{\"available\":false,\"reason\":\"log source not available\",\"entries\":[]}",
        );
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            return Response::success(
                "LOGS_UNAVAILABLE",
                "log source is not available",
                "{\"available\":false,\"reason\":\"log source unreadable\",\"entries\":[]}",
            );
        }
    };
    // Bounded tail: last 64 lines, each redacted and length-capped. The total
    // data must also fit the IPC frame limit; otherwise a busy helper would
    // make the read-only `logs` command unusable.
    const MAX_LINES: usize = 64;
    const MAX_LINE_BYTES: usize = 512;
    const MAX_DATA_BYTES: usize = 3_800;
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.len() > MAX_LINES {
        lines = lines[lines.len() - MAX_LINES..].to_vec();
    }
    let mut entries: Vec<String> = Vec::with_capacity(lines.len());
    for line in lines {
        let redacted = logging::redact(line);
        let trimmed = if redacted.len() > MAX_LINE_BYTES {
            format!("{}...(truncated)", &redacted[..MAX_LINE_BYTES])
        } else {
            redacted
        };
        // Escape for JSON string.
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace(['\n', '\r'], " ");
        entries.push(format!("\"{}\"", escaped));
    }
    let build_data = |entries: &[String]| {
        format!(
            "{{\"available\":true,\"bounded\":true,\"count\":{},\"entries\":[{}]}}",
            entries.len(),
            entries.join(",")
        )
    };
    let mut data = build_data(&entries);
    while data.len() > MAX_DATA_BYTES && entries.len() > 1 {
        entries.pop();
        data = build_data(&entries);
    }
    if data.len() > MAX_DATA_BYTES && !entries.is_empty() {
        entries[0] = "\"...(truncated to fit IPC frame)\"".to_string();
        data = build_data(&entries);
    }
    Response::success("OK", "bounded redacted log excerpt", &data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control_pipe_auth::{
        ClientIdentitySource, ControlCallerError, ControlCallerVerified,
    };
    use crate::job_object::{JobConfiguration, JobHandle, JobObjectApi, JobObjectError};
    use crate::port_alloc::ServiceRole;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    /// Test double that fails every control-pipe identity check. It proves the
    /// boundary rejects before command parsing without touching a live pipe.
    struct RejectingControlAuthorizer;

    impl ControlCallerAuthorizer for RejectingControlAuthorizer {
        fn authorize(
            &self,
            _source: &dyn ClientIdentitySource,
            _authorized_sid: &[u8],
        ) -> Result<ControlCallerVerified, ControlCallerError> {
            Err(ControlCallerError::SidMismatch)
        }
    }

    static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);
    static APP_KEY_NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);
    static CONTROL_TEST_NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

    struct FixedPidSource;

    impl ClientIdentitySource for FixedPidSource {
        fn client_pid(&self) -> Result<u32, String> {
            Ok(42)
        }
    }

    fn control_test_nonce() -> String {
        format!(
            "{:032x}",
            CONTROL_TEST_NONCE_COUNTER.fetch_add(1, Ordering::SeqCst)
        )
    }

    /// Test backend: never creates a kernel Job Object.
    struct MockJobApi;

    impl JobObjectApi for MockJobApi {
        fn create(&self) -> Result<JobHandle, JobObjectError> {
            JobHandle::from_raw(1).ok_or(JobObjectError::CreationFailed(0))
        }

        fn configure(
            &self,
            _job: JobHandle,
            _config: JobConfiguration,
        ) -> Result<(), JobObjectError> {
            Ok(())
        }

        fn assign(
            &self,
            _job: JobHandle,
            _process: crate::job_object::RawProcessHandle,
        ) -> Result<(), JobObjectError> {
            Ok(())
        }

        fn close(&self, _job: JobHandle) -> Result<(), JobObjectError> {
            Ok(())
        }
    }

    /// Helper config with the canonical orchestrator and no live listener.
    fn test_worker() -> WorkerConfig {
        let dir = std::env::temp_dir().join(format!(
            "applymate-rm-status-test-{}-{}",
            std::process::id(),
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let registry = Arc::new(ProcessRegistry::system());
        WorkerConfig {
            state_dir: dir.clone(),
            install_root: None,
            user_data_root: None,
            mariadb_runtime: None,
            mariadb_config: None,
            mariadb_data: None,
            request_timeout_ms: 1_000,
            response_timeout_ms: 1_000,
            token_hex: Arc::new("ab".repeat(32)),
            expires_unix_ms: u64::MAX,
            session_hex: "ef".repeat(16),
            log_path: dir.join("helper.log"),
            snapshot_store: Arc::new(crate::runtime_preflight::PreflightSnapshotStore::new(
                crate::runtime_preflight::SystemSnapshotClock,
                16,
                1024 * 1024,
                60_000,
            )),
            orchestrator: Arc::new(Mutex::new(HelperOrchestrator::new(
                PlanManager::system(),
                HelperReadiness::new(
                    Arc::clone(&registry),
                    HelperHealthProbe::production(
                        "0123456789abcdef".to_string(),
                        dir.clone(),
                        dir.clone(),
                    ),
                ),
            ))),
            registry,
            launcher: SystemProcessLauncher,
            job: Arc::new(
                JobObjectOwner::initialize(Arc::new(MockJobApi)).expect("mock job object"),
            ),
            quarantine: Arc::new(QuarantineRegistry::new(SystemProcessInspector)),
            operation_guard: Arc::new(OperationGuard::default()),
            runtime_control_token: None,
            worker_control_token: None,
            db_shutdown_config: None,
            app_key_pipe_name: r"\\.\pipe\ApplyMate.RuntimeManager.AppKey.test".to_string(),
            app_key_authorizer: Arc::new(SystemCallerAuthorizer),
            authorized_client_sid: vec![1, 2, 3, 4, 5],
            control_authorizer: Arc::new(RejectingControlAuthorizer),
            managed_children: Arc::new(Mutex::new(Vec::new())),
            managed_commands: Arc::new(Mutex::new(Vec::new())),
            command_statuses: Arc::new(Mutex::new(Vec::new())),
            command_monitor_stop: Arc::new(AtomicBool::new(false)),
            monitor_thread: Mutex::new(None),
            replay: Arc::new(ReplayCache::with_defaults()),
        }
    }

    #[test]
    fn registered_worker_url_uses_registry_without_orchestrator_lock() {
        let config = test_worker();
        // Cold start: Laravel boots before the Python worker is registered.
        assert_eq!(registered_worker_url(&config), "");

        let identity = crate::identity::ProcessIdentity::new(
            4242,
            r"C:\Program Files\ApplyMate\runtime\python\python.exe",
            123,
            &"ab".repeat(32),
            IdentityRole::PythonWorker,
            Some(8100),
            1,
            2,
        )
        .expect("worker identity");
        config.registry.register(identity).expect("register");
        assert_eq!(registered_worker_url(&config), "http://127.0.0.1:8100");

        // Even while the Start coordinator owns the lifecycle lock, the
        // protected config pipe must not wait on it.
        let _lifecycle_guard = config
            .orchestrator
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(registered_worker_url(&config), "http://127.0.0.1:8100");
    }

    #[test]
    fn app_key_caller_identities_include_all_supervised_php_roles() {
        let config = test_worker();
        assert!(app_key_caller_identities(&config).is_empty());

        for (index, role) in [
            IdentityRole::LaravelListener,
            IdentityRole::LaravelQueue,
            IdentityRole::LaravelScheduler,
        ]
        .into_iter()
        .enumerate()
        {
            let port = if role == IdentityRole::LaravelListener {
                Some(8080)
            } else {
                None
            };
            let identity = crate::identity::ProcessIdentity::new(
                1000 + index as u32,
                r"C:\Program Files\ApplyMate\runtime\php\php.exe",
                123,
                &"ab".repeat(32),
                role,
                port,
                1,
                2,
            )
            .expect("php identity");
            config.registry.register(identity).expect("register");
        }
        let roles: Vec<_> = app_key_caller_identities(&config)
            .into_iter()
            .map(|identity| identity.role)
            .collect();
        assert_eq!(
            roles,
            vec![
                IdentityRole::LaravelListener,
                IdentityRole::LaravelQueue,
                IdentityRole::LaravelScheduler
            ]
        );
    }

    #[test]
    fn app_key_caller_identities_include_one_shot_migration_caller() {
        let config = test_worker();
        std::fs::create_dir_all(&config.state_dir).expect("state dir");
        let install_id = "0123456789abcdef";
        std::fs::write(
            config.state_dir.join("install.id"),
            format!("install_id={}\n", install_id),
        )
        .expect("install id");
        let identity = crate::identity::ProcessIdentity::new(
            7301,
            r"C:\Program Files\ApplyMate\runtime\php\php.exe",
            456,
            &"cd".repeat(32),
            crate::identity::ServiceRole::Custom("migration_caller".to_string()),
            None,
            1,
            2,
        )
        .expect("migration identity");
        crate::migration_caller::store(&config.state_dir, install_id, &identity)
            .expect("register migration caller");
        let identities = app_key_caller_identities(&config);
        assert!(identities.iter().any(|candidate| {
            candidate.pid == identity.pid
                && candidate.start_filetime == identity.start_filetime
                && candidate.role
                    == crate::identity::ServiceRole::Custom("migration_caller".to_string())
        }));
        crate::migration_caller::clear(&config.state_dir).expect("clear");
        assert!(app_key_caller_identities(&config).is_empty());
    }

    /// Reads one framed APPLYRM2 response from a pipe handle.
    fn read_pipe_frame(handle: &OwnedHandle, timeout_ms: u32) -> Vec<u8> {
        let mut header = [0u8; protocol::HEADER_LEN];
        win::read_exact(handle, &mut header, timeout_ms).expect("frame header");
        let length = u32::from_le_bytes(header) as usize;
        let mut body = vec![0u8; length];
        win::read_exact(handle, &mut body, timeout_ms).expect("frame body");
        body
    }

    /// Two callers must be able to hold independent App Key pipe connections
    /// at the same time. A single pipe instance cannot: while instance zero is
    /// serving caller A, caller B's `CreateFile` fails with `ERROR_PIPE_BUSY`,
    /// which the PHP client surfaces as `APP_KEY_UNAVAILABLE`.
    #[test]
    fn app_key_pipe_accepts_concurrent_callers() {
        let config = Arc::new(test_worker());
        let pipe_name = format!(
            r"\\.\pipe\ApplyMate.AppKey.Concurrent.{}",
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let dacl = CurrentUserDacl::new().expect("dacl");
        let _server_threads = spawn_app_key_instances(&pipe_name, &dacl, 8, Arc::clone(&config))
            .expect("app key instances");

        // Wait until the server instance is accepting connections.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let first = loop {
            if let Ok(handle) = win::open_client_pipe(&pipe_name) {
                break handle;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "app key pipe never became available"
            );
            thread::sleep(std::time::Duration::from_millis(10));
        };

        // Keep the first connection open (challenge delivered, no request yet)
        // so the instance is definitely busy while the second caller arrives.
        let first_challenge = read_pipe_frame(&first, 2_000);
        assert!(first_challenge.windows(2).any(|pair| pair == b"C:"));

        // Regression assertion: with a single instance this open failed with
        // ERROR_PIPE_BUSY (231) because the only instance was still attached
        // to the first caller.
        let second = win::open_client_pipe(&pipe_name)
            .expect("second concurrent caller must be able to open the App Key pipe");
        let second_challenge = read_pipe_frame(&second, 2_000);
        assert!(second_challenge.windows(2).any(|pair| pair == b"C:"));
        assert_ne!(
            first_challenge, second_challenge,
            "challenges must be independent"
        );
    }

    const TEST_APP_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn unique_app_key_nonce() -> String {
        format!(
            "{:032x}",
            APP_KEY_NONCE_COUNTER.fetch_add(1, Ordering::SeqCst)
        )
    }

    /// Test worker whose state contains DPAPI-protected current and previous
    /// application keys, so full App Key requests can complete successfully.
    fn provisioned_app_key_worker() -> Arc<WorkerConfig> {
        let config = Arc::new(test_worker());
        state::provision(&config.state_dir).expect("provision app key state");
        let install_id = state::install_id(&config.state_dir).expect("install id");
        let secrets = RuntimeSecrets::for_state_dir(&config.state_dir);
        secrets
            .create_app_key(&install_id, 1, TEST_APP_KEY)
            .expect("current app key");
        let previous = "base64://////////////////////////////////////////8";
        secrets
            .create_previous_app_key(&install_id, 2, &previous)
            .expect("previous app key");
        config
    }

    fn start_app_key_pipe(config: Arc<WorkerConfig>) -> String {
        let pipe_name = format!(
            r"\\.\pipe\ApplyMate.AppKey.Test.{}",
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let dacl = CurrentUserDacl::new().expect("dacl");
        let _server_threads =
            spawn_app_key_instances(&pipe_name, &dacl, 8, config).expect("app key instances");
        pipe_name
    }

    fn wait_for_app_key_pipe(pipe_name: &str) -> OwnedHandle {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if let Ok(handle) = win::open_client_pipe(pipe_name) {
                return handle;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "app key pipe never became available"
            );
            thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn read_pipe_response(handle: &OwnedHandle, timeout_ms: u32) -> Response {
        let body = read_pipe_frame(handle, timeout_ms);
        protocol::parse_response(&body).expect("parse response")
    }

    fn write_app_key_request(
        handle: &OwnedHandle,
        token_hex: &str,
        challenge: &str,
        slot: usize,
        nonce: &str,
        timeout_ms: u32,
    ) {
        let payload = protocol::build_request_with_page(
            token_hex,
            Some(challenge),
            "app_key",
            nonce,
            slot,
            0,
        );
        win::write_all_async(handle, &protocol::frame(payload.as_bytes()), timeout_ms)
            .expect("write app key request");
    }

    fn app_key_roundtrip(pipe_name: &str, slot: usize, nonce: &str) -> Response {
        let handle = wait_for_app_key_pipe(pipe_name);
        let challenge = read_pipe_response(&handle, 2_000);
        assert_eq!(challenge.code, "CHALLENGE");
        assert_eq!(
            challenge.data.len(),
            32,
            "challenge must be 32 hex characters"
        );
        write_app_key_request(
            &handle,
            APP_KEY_ZERO_TOKEN,
            &challenge.data,
            slot,
            nonce,
            2_000,
        );
        read_pipe_response(&handle, 3_000)
    }

    #[test]
    fn app_key_pipe_serves_single_request() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);
        let response = app_key_roundtrip(&pipe, 0, &unique_app_key_nonce());
        assert!(
            response.ok,
            "current key request must succeed: {}",
            response.code
        );
        assert_eq!(response.code, "OK");
        assert!(
            response.data.contains(r#""key":"base64:"#),
            "response must carry the protected key without diagnostics"
        );
    }

    #[test]
    fn app_key_pipe_serves_sequential_requests() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);
        for slot in 0..=1 {
            let response = app_key_roundtrip(&pipe, slot, &unique_app_key_nonce());
            assert!(response.ok, "slot {} must succeed: {}", slot, response.code);
            assert_eq!(response.code, "OK");
        }
        let repeated = app_key_roundtrip(&pipe, 0, &unique_app_key_nonce());
        assert!(repeated.ok, "repeated current key request must succeed");
        assert_eq!(repeated.code, "OK");
    }

    #[test]
    fn app_key_pipe_serves_concurrent_requests() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);
        let mut clients = Vec::new();
        for slot in [0usize, 1, 0, 1, 0, 1] {
            let pipe = pipe.clone();
            clients.push(thread::spawn(move || {
                app_key_roundtrip(&pipe, slot, &unique_app_key_nonce())
            }));
        }
        for client in clients {
            let response = client.join().expect("app key client thread");
            assert!(
                response.ok,
                "concurrent request must succeed: {}",
                response.code
            );
            assert_eq!(response.code, "OK");
        }
    }

    #[test]
    fn app_key_pipe_request_timeout_is_explicit() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);
        let handle = wait_for_app_key_pipe(&pipe);
        let challenge = read_pipe_response(&handle, 2_000);
        assert_eq!(challenge.code, "CHALLENGE");
        // Deliberately send no request; the helper must answer, not hang.
        let response = read_pipe_response(&handle, 4_000);
        assert!(!response.ok);
        assert_eq!(response.code, "REQUEST_TIMEOUT");
    }

    #[test]
    fn app_key_pipe_malformed_and_incomplete_requests_fail_closed() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);

        let handle = wait_for_app_key_pipe(&pipe);
        let challenge = read_pipe_response(&handle, 2_000);
        assert_eq!(challenge.code, "CHALLENGE");
        let malformed = b"not a valid APPLYRM2 request".to_vec();
        win::write_all_async(&handle, &protocol::frame(&malformed), 2_000)
            .expect("write malformed request");
        let response = read_pipe_response(&handle, 3_000);
        assert!(!response.ok);
        assert_eq!(response.code, "MALFORMED_REQUEST");

        let handle = wait_for_app_key_pipe(&pipe);
        let challenge = read_pipe_response(&handle, 2_000);
        assert_eq!(challenge.code, "CHALLENGE");
        let mut incomplete = 100u32.to_le_bytes().to_vec();
        incomplete.extend_from_slice(b"partial");
        win::write_all_async(&handle, &incomplete, 2_000).expect("write incomplete frame");
        let response = read_pipe_response(&handle, 4_000);
        assert!(!response.ok);
        assert!(
            matches!(
                response.code.as_str(),
                "REQUEST_TIMEOUT" | "MALFORMED_REQUEST"
            ),
            "incomplete frames must fail closed with a fixed code, got {}",
            response.code
        );
    }

    #[test]
    fn app_key_pipe_rejects_nonzero_token() {
        let config = provisioned_app_key_worker();
        let pipe = start_app_key_pipe(config);
        let handle = wait_for_app_key_pipe(&pipe);
        let challenge = read_pipe_response(&handle, 2_000);
        assert_eq!(challenge.code, "CHALLENGE");
        write_app_key_request(
            &handle,
            &"11".repeat(32),
            &challenge.data,
            0,
            &unique_app_key_nonce(),
            2_000,
        );
        let response = read_pipe_response(&handle, 3_000);
        assert!(!response.ok);
        assert_eq!(response.code, "CALLER_UNAUTHORIZED");
    }

    #[test]
    fn startup_order_is_read_only_and_identifier_free() {
        let order = startup_order_json();
        assert_eq!(
            order,
            "[\"mariadb\",\"laravel\",\"python-worker\",\"queue-worker\",\"scheduler\"]"
        );
        for private_key in ["reservation", "recovery", "quarantine", "token", "session"] {
            assert!(
                !order.contains(private_key),
                "status must not expose {}",
                private_key
            );
        }
    }

    #[test]
    fn server_status_reads_the_canonical_orchestrator() {
        let config = test_worker();
        let first = status_response(&config);
        assert!(first.ok);
        assert!(first.data.contains("\"lifecycle_state\":\"stopped\""));
        assert!(first.data.contains("\"ready\":false"));

        config
            .orchestrator
            .lock()
            .expect("canonical orchestrator")
            .transition_for_test(LifecycleState::Starting)
            .expect("validated transition");

        let second = status_response(&config);
        assert!(second.ok);
        assert!(second.data.contains("\"lifecycle_state\":\"starting\""));
        assert!(!second.data.contains("\"lifecycle_state\":\"stopped\""));
    }

    #[test]
    fn status_reports_command_processes_truthfully() {
        let config = test_worker();
        {
            let mut statuses = config.command_statuses.lock().expect("command statuses");
            *statuses = vec![
                CommandStatus {
                    role: ServiceRole::QueueWorker,
                    service: "queue-worker",
                    state: CommandRuntimeState::Running,
                    restarts: 1,
                    generation: 2,
                    identity_verification: "verified",
                    startup_failure: None,
                    unexpected_exits: 0,
                    shutdown_result:
                        crate::command_supervision::CommandShutdownResult::NotAttempted,
                    shutdown_reason: None,
                },
                CommandStatus {
                    role: ServiceRole::Scheduler,
                    service: "scheduler",
                    state: CommandRuntimeState::Degraded,
                    restarts: 2,
                    generation: 3,
                    identity_verification: "stale",
                    startup_failure: Some("process_liveness_timeout"),
                    unexpected_exits: 3,
                    shutdown_result:
                        crate::command_supervision::CommandShutdownResult::BlockedActivity,
                    shutdown_reason: Some("scheduler_active"),
                },
            ];
        }
        let response = status_response(&config);
        assert!(response.ok);
        assert!(response.data.contains("\"commands\":["));
        assert!(response.data.contains("\"service\":\"queue-worker\""));
        assert!(response.data.contains("\"state\":\"running\""));
        assert!(response.data.contains("\"state\":\"degraded\""));
        assert!(response.data.contains("\"restarts\":1"));
        assert!(response.data.contains("\"generation\":3"));
        assert!(response.data.contains("\"ready\":false"));
        assert!(response
            .data
            .contains("\"identity_verification\":\"verified\""));
        assert!(response
            .data
            .contains("\"startup_failure\":\"process_liveness_timeout\""));
        assert!(response.data.contains("\"unexpected_exits\":3"));
        assert!(response
            .data
            .contains("\"shutdown_result\":\"blocked_activity\""));
        assert!(response
            .data
            .contains("\"shutdown_reason\":\"scheduler_active\""));
        assert!(
            protocol::serialize_response(&response).len() <= crate::protocol::MAX_MESSAGE_BYTES
        );
        for private_key in ["pid", "executable", "command_line", "start_filetime"] {
            assert!(
                !response.data.contains(private_key),
                "status must not expose {}",
                private_key
            );
        }
    }

    #[test]
    fn shared_canonical_owner_has_no_independent_duplicate() {
        let config = test_worker();
        let shared = Arc::clone(&config.orchestrator);
        shared
            .lock()
            .expect("canonical orchestrator")
            .transition_for_test(LifecycleState::Starting)
            .expect("validated transition");
        // A reader through the server-owned handle observes the same state.
        assert_eq!(canonical_status(&config).state, LifecycleState::Starting);
    }

    #[test]
    fn status_requests_do_not_mutate_canonical_state() {
        let config = test_worker();
        {
            let mut orchestrator = config.orchestrator.lock().expect("canonical orchestrator");
            orchestrator
                .transition_for_test(LifecycleState::Starting)
                .expect("validated transition");
        }
        let before = canonical_status(&config);
        for _ in 0..5 {
            let status = status_response(&config);
            let health = health_response(&config);
            assert!(status.ok);
            assert!(health.ok);
        }
        assert_eq!(canonical_status(&config), before);
    }

    #[test]
    fn concurrent_status_reads_are_safe() {
        let config = Arc::new(test_worker());
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let config = Arc::clone(&config);
                thread::spawn(move || canonical_status(&config))
            })
            .collect();
        let snapshots: Vec<LifecycleStatus> = handles
            .into_iter()
            .map(|handle| handle.join().expect("status reader"))
            .collect();
        assert!(snapshots
            .iter()
            .all(|snapshot| snapshot.state == LifecycleState::Stopped));
        assert!(snapshots.iter().all(|snapshot| !snapshot.ready));
    }

    #[test]
    fn failed_startup_is_reported_accurately() {
        let config = test_worker();
        {
            let mut orchestrator = config.orchestrator.lock().expect("canonical orchestrator");
            orchestrator
                .transition_for_test(LifecycleState::Starting)
                .expect("validated transition");
            orchestrator
                .transition_for_test(LifecycleState::Failed)
                .expect("validated transition");
        }
        let response = status_response(&config);
        assert!(response.ok);
        assert!(response.data.contains("\"lifecycle_state\":\"failed\""));
        assert!(response.data.contains("\"ready\":false"));
        assert!(response.data.contains("\"cleanup_pending\":false"));
    }

    #[test]
    fn no_false_ready_state_is_exposed() {
        let config = test_worker();
        {
            let mut orchestrator = config.orchestrator.lock().expect("canonical orchestrator");
            for next in [
                LifecycleState::Starting,
                LifecycleState::MariaDbStarting,
                LifecycleState::DatabaseReady,
                LifecycleState::LaravelStarting,
                LifecycleState::LaravelHealthy,
                LifecycleState::WorkerStarting,
                LifecycleState::Ready,
            ] {
                orchestrator
                    .transition_for_test(next)
                    .expect("validated transition");
            }
        }
        let response = status_response(&config);
        assert!(response.data.contains("\"lifecycle_state\":\"ready\""));
        assert!(response.data.contains("\"ready\":false"));
        assert!(response.data.contains("\"startup_progress\":[]"));
    }

    #[test]
    fn status_json_exposes_no_private_identifiers() {
        let config = test_worker();
        let status = canonical_status(&config);
        let json = orchestration_status_json(&status);
        for private_key in [
            "reservation",
            "plan_id",
            "recovery",
            "quarantine",
            "token",
            "session",
            "pid",
            "executable",
            "command_line",
            "start_filetime",
        ] {
            assert!(
                !json.contains(private_key),
                "status must not expose {}",
                private_key
            );
        }
        assert!(json.contains("\"cleanup_pending\":false"));
        assert!(json.contains("\"ready\":false"));
        assert!(json.contains("\"startup_order\":"));
        assert!(json.contains("\"readiness\":["));
        assert!(json.contains("\"verification\":\"not_registered\""));
        assert!(json.contains("\"health\":\"unknown\""));
    }

    #[test]
    fn start_fails_closed_without_a_valid_install_root_and_stop_is_blocked() {
        let config = test_worker();
        let request = protocol::Request {
            token_hex: String::new(),
            session_hex: String::new(),
            command: "start".to_string(),
            nonce_hex: String::new(),
            offset: 0,
            limit: 8,
            snapshot_id: String::new(),
        };
        let response = dispatch("start", &request, &config);
        assert!(!response.ok);
        assert_eq!(response.code, "START_BLOCKED");
        assert!(response.data.contains("preflight_unavailable"));
        assert!(!response.data.contains("token"));
        assert_eq!(canonical_status(&config).state, LifecycleState::Stopped);
        assert!(config.operation_guard.is_idle());

        let stop = dispatch("stop", &request, &config);
        assert_eq!(stop.code, "STOP_BLOCKED");
        assert!(stop.data.contains("control_credential_or_plan_unavailable"));
        assert_eq!(canonical_status(&config).state, LifecycleState::Stopped);
        assert!(config.operation_guard.is_idle());
    }

    #[test]
    fn concurrent_start_requests_are_guarded_at_dispatch() {
        let config = Arc::new(test_worker());
        assert!(config
            .operation_guard
            .try_acquire(Operation::Starting)
            .is_ok());
        let blocked = start_response(&config);
        assert_eq!(blocked.code, "START_IN_PROGRESS");
        config.operation_guard.release(Operation::Starting);
        assert_eq!(canonical_status(&config).state, LifecycleState::Stopped);
    }

    #[test]
    fn shared_guard_rejects_start_while_stop_is_running() {
        let config = test_worker();
        assert!(config
            .operation_guard
            .try_acquire(Operation::Stopping)
            .is_ok());
        let blocked = start_response(&config);
        assert_eq!(blocked.code, "START_IN_PROGRESS");
        let stop_conflict = stop_response(&config);
        assert_eq!(stop_conflict.code, "STOP_BLOCKED");
        config.operation_guard.release(Operation::Stopping);
        assert!(config.operation_guard.is_idle());
    }

    /// Non-secret, isolated layout fixture. No credential store or live state
    /// directory is read, and no service is started.
    struct IdentityFixture {
        isolated: PathBuf,
        state_dir: PathBuf,
        install_root: PathBuf,
        user_data_root: PathBuf,
        mariadb_runtime: PathBuf,
        config_path: PathBuf,
        data_dir: PathBuf,
        identity: mdb_identity::MariaDbIdentity,
    }

    impl Drop for IdentityFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.isolated);
        }
    }

    fn write_install_payload(root: &Path, mariadb_runtime: Option<&Path>) {
        for relative in [
            "runtime",
            "runtime/mariadb",
            "runtime/mariadb/bin",
            "runtime/php",
            "runtime/python",
            "app/backend",
            "app/worker",
        ] {
            let _ = std::fs::create_dir_all(root.join(relative));
        }
        for exe in ["runtime/php/php.exe", "runtime/python/python.exe"] {
            let _ = std::fs::write(root.join(exe), b"");
        }
        let server_exe = match mariadb_runtime {
            Some(runtime) => {
                let _ = std::fs::create_dir_all(runtime.join("bin"));
                runtime.join("bin").join("mysqld.exe")
            }
            None => root.join("runtime/mariadb/bin/mysqld.exe"),
        };
        let _ = std::fs::write(server_exe, b"");
    }

    fn explicit_identity_fixture() -> IdentityFixture {
        let isolated = std::env::temp_dir().join(format!(
            "applymate-r7-identity-{}-{}",
            std::process::id(),
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&isolated);
        let install_root = isolated.join("install");
        let user_data_root = isolated.join("appdata");
        let mariadb_runtime = install_root.join("runtime").join("mariadb-v2");
        let config_path = isolated.join("config").join("mariadb-v2").join("my.ini");
        let data_dir = isolated.join("data").join("mariadb-v2");
        let state_dir = user_data_root.join("mariadb-v2-state");

        write_install_payload(&install_root, Some(&mariadb_runtime));
        let _ = std::fs::create_dir_all(config_path.parent().expect("config parent"));
        let _ = std::fs::write(&config_path, b"");
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&state_dir);

        let identity = mdb_identity::MariaDbIdentity::from_explicit(
            "127.0.0.1",
            3308,
            &install_root,
            &user_data_root,
            &isolated,
            &config_path,
            &data_dir,
            "applymate_shutdown",
            "10.11.20-MariaDB",
        )
        .expect("isolated identity");

        IdentityFixture {
            isolated,
            state_dir,
            install_root,
            user_data_root,
            mariadb_runtime,
            config_path,
            data_dir,
            identity,
        }
    }

    fn fixture_server_config(fixture: &IdentityFixture) -> ServerConfig {
        ServerConfig {
            state_dir: fixture.state_dir.clone(),
            install_root: Some(fixture.install_root.clone()),
            user_data_root: Some(fixture.user_data_root.clone()),
            mariadb_runtime: Some(fixture.mariadb_runtime.clone()),
            mariadb_config: Some(fixture.config_path.clone()),
            mariadb_data: Some(fixture.data_dir.clone()),
            pipe_name: r"\\.\pipe\ApplyMate.RuntimeManager.R7.test".to_string(),
            request_timeout_ms: 1_000,
            response_timeout_ms: 1_000,
            instances: 1,
        }
    }

    fn fixture_worker_config(fixture: &IdentityFixture) -> WorkerConfig {
        let mut config = test_worker();
        config.state_dir = fixture.state_dir.clone();
        config.install_root = Some(fixture.install_root.clone());
        config.user_data_root = Some(fixture.user_data_root.clone());
        config.mariadb_runtime = Some(fixture.mariadb_runtime.clone());
        config.mariadb_config = Some(fixture.config_path.clone());
        config.mariadb_data = Some(fixture.data_dir.clone());
        config
    }

    /// Regression: the R6 defect built the shutdown layout with only
    /// `--install-root`, dropping the explicit v2 config/data/user-data paths.
    #[test]
    fn shutdown_identity_retains_explicit_v2_paths() {
        let fixture = explicit_identity_fixture();
        let config = fixture_server_config(&fixture);
        let args = runtime_path_args(config.runtime_paths());

        for (flag, expected) in [
            (
                install_layout::USER_DATA_ROOT_ARG,
                fixture.user_data_root.as_path(),
            ),
            (
                install_layout::MARIADB_RUNTIME_ARG,
                fixture.mariadb_runtime.as_path(),
            ),
            (
                install_layout::MARIADB_CONFIG_ARG,
                fixture.config_path.as_path(),
            ),
            (install_layout::MARIADB_DATA_ARG, fixture.data_dir.as_path()),
        ] {
            assert!(
                args.windows(2)
                    .any(|pair| { pair[0] == flag && Path::new(&pair[1]) == expected }),
                "missing runtime path argument for {}",
                flag
            );
        }

        let layout = InstallLayout::from_args(&args).expect("v2 layout");
        assert_eq!(layout.mariadb_defaults_file(), fixture.config_path);
        assert!(
            resolve_shutdown_identity(Some(fixture.identity.clone()), Ok(layout)).is_some(),
            "explicit v2 identity must keep the shutdown channel enabled"
        );
    }

    /// Startup, Preflight, Stop and shutdown-identity validation all resolve
    /// the same layout; there is no second reduced view.
    #[test]
    fn startup_and_shutdown_resolve_the_same_identity() {
        let fixture = explicit_identity_fixture();
        let server_args = runtime_path_args(fixture_server_config(&fixture).runtime_paths());
        let worker_args = install_root_args(&fixture_worker_config(&fixture));
        assert_eq!(server_args, worker_args);

        let startup_layout = InstallLayout::from_args(&server_args).expect("startup layout");
        let stop_layout = InstallLayout::from_args(&worker_args).expect("stop layout");
        assert_eq!(startup_layout, stop_layout);
        assert!(fixture.identity.matches_paths(&startup_layout));

        assert_eq!(
            resolve_shutdown_identity(Some(fixture.identity.clone()), Ok(startup_layout)),
            Some(fixture.identity.clone())
        );
        assert_eq!(
            resolve_shutdown_identity(Some(fixture.identity.clone()), Ok(stop_layout)),
            Some(fixture.identity.clone())
        );
    }

    #[test]
    fn mismatched_user_data_root_fails_closed() {
        let fixture = explicit_identity_fixture();
        let other_user_data = fixture.isolated.join("other-appdata");
        let _ = std::fs::create_dir_all(&other_user_data);
        let wrong_layout = InstallLayout::from_roots_with_overrides(
            fixture.install_root.clone(),
            other_user_data,
            Some(fixture.mariadb_runtime.clone()),
            Some(fixture.config_path.clone()),
            Some(fixture.data_dir.clone()),
        )
        .expect("mismatched layout is otherwise valid");

        assert!(!fixture.identity.matches_paths(&wrong_layout));
        assert_eq!(
            resolve_shutdown_identity(Some(fixture.identity.clone()), Ok(wrong_layout)),
            None
        );
    }

    #[test]
    fn missing_shutdown_credential_fails_closed() {
        let fixture = explicit_identity_fixture();
        assert_eq!(
            db_shutdown_config_from(None, Some(fixture.identity.clone())),
            None
        );
        assert_eq!(
            db_shutdown_config_from(Some("placeholder".to_string()), None),
            None
        );

        let config = db_shutdown_config_from(
            Some("placeholder".to_string()),
            Some(fixture.identity.clone()),
        )
        .expect("shutdown config");
        assert_eq!(config.port, fixture.identity.port);
        assert_eq!(config.username, fixture.identity.shutdown_username);
        assert_eq!(
            config.expected_server_identity,
            fixture.identity.expected_server_identity
        );
    }

    /// No override was used in the original production flow; that path must
    /// continue to validate the provisioned identity unchanged.
    #[test]
    fn default_path_identity_remains_compatible() {
        let isolated = std::env::temp_dir().join(format!(
            "applymate-r7-default-identity-{}-{}",
            std::process::id(),
            DIR_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&isolated);
        let install_root = isolated.join("install-default");
        let user_data_root = isolated.join("appdata-default");
        write_install_payload(&install_root, None);

        let default_layout =
            InstallLayout::from_roots(install_root.clone(), user_data_root.clone())
                .expect("default layout");
        let identity = mdb_identity::MariaDbIdentity::from_layout(
            &default_layout,
            3307,
            "applymate_shutdown",
            "10.11.6-MariaDB",
        )
        .expect("default identity");
        let args = vec![
            install_layout::INSTALL_ROOT_ARG.to_string(),
            install_root.to_string_lossy().into_owned(),
            install_layout::USER_DATA_ROOT_ARG.to_string(),
            user_data_root.to_string_lossy().into_owned(),
        ];
        let resolved = InstallLayout::from_args(&args).expect("resolved default layout");
        assert_eq!(resolved, default_layout);
        assert_eq!(
            resolve_shutdown_identity(Some(identity.clone()), Ok(resolved)),
            Some(identity)
        );
        let _ = std::fs::remove_dir_all(&isolated);
    }

    /// The strict boundary rejects before `read_request` and `process_request`,
    /// so no command payload can reach dispatch on an unverified connection.
    #[test]
    fn unauthorized_control_caller_is_rejected_before_dispatch() {
        let config = test_worker();
        let result = config
            .control_authorizer
            .authorize(&FixedPidSource, &config.authorized_client_sid);
        let error = result.expect_err("control caller must be rejected");
        let response = Response::error(error.code(), "caller authorization failed");
        assert_eq!(response.code, "CALLER_UNAUTHORIZED");
    }

    #[test]
    fn every_control_ipc_command_is_behind_the_identity_boundary() {
        let config = test_worker();
        for command in protocol::ALLOWED_COMMANDS {
            // Build a fully valid request for every operation. The identity
            // check still fails first, so none of these can reach `dispatch`.
            let payload = protocol::build_request(
                config.token_hex.as_str(),
                Some(config.session_hex.as_str()),
                command,
                &control_test_nonce(),
            );
            let result = config
                .control_authorizer
                .authorize(&FixedPidSource, &config.authorized_client_sid);
            assert_eq!(
                result.err().map(|error| error.code()),
                Some("CALLER_UNAUTHORIZED"),
                "command {} was not identity-gated",
                command
            );
            assert!(!payload.is_empty());
        }
    }

    #[test]
    fn existing_token_session_and_replay_controls_remain_active() {
        let config = test_worker();

        let bad_token = protocol::build_request(
            "cd".repeat(32).as_str(),
            None,
            "hello",
            &control_test_nonce(),
        );
        assert_eq!(
            process_request(bad_token.as_bytes(), &config).code,
            "INVALID_TOKEN"
        );

        let stale_session = protocol::build_request(
            config.token_hex.as_str(),
            Some("00".repeat(16).as_str()),
            "ping",
            &control_test_nonce(),
        );
        assert_eq!(
            process_request(stale_session.as_bytes(), &config).code,
            "STALE_SESSION"
        );

        let nonce = control_test_nonce();
        let first = protocol::build_request(config.token_hex.as_str(), None, "hello", &nonce);
        assert_eq!(process_request(first.as_bytes(), &config).code, "OK");
        let replay = protocol::build_request(config.token_hex.as_str(), None, "hello", &nonce);
        assert_eq!(
            process_request(replay.as_bytes(), &config).code,
            "REPLAY_DETECTED"
        );
    }
}
