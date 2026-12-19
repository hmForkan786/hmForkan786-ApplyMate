//! Controlled Start lifecycle for the five Runtime Manager-managed processes.
//!
//! This module is the **only** place that turns a validated [`ServiceSpec`]
//! into a managed process. It deliberately reuses the existing typed
//! abstractions instead of introducing new ones:
//!
//! - [`crate::install_layout::InstallLayout`] for every absolute path;
//! - [`crate::service_spec::ServiceSpec`] for executable/args/working directory;
//! - [`crate::process_registry::ProcessRegistry`] for identity registration and
//!   fresh verification;
//! - [`crate::readiness::RegistryReadiness`] / [`crate::orchestration::StartupReadiness`]
//!   for service-specific health evidence;
//! - [`crate::runtime_preflight`] for a **fresh** preflight gate;
//! - [`crate::orchestration::Orchestrator`] as the single lifecycle owner.
//!
//! No service is launched by merely compiling or reading this module. The
//! production launcher is reachable only through the authenticated IPC `start`
//! command. All tests use injectable process-launch, identity-gate, eligibility,
//! readiness and cancellation seams and never spawn a real service.
//!
//! All five processes use this one lifecycle: three port-bound services and two
//! Laravel commands. Command liveness is tracked as process state only, never as
//! application readiness. Command monitoring and stop use the same launcher,
//! registry, Job Object and quarantine seams; adoption of foreign processes and
//! mutation of protected secrets remain out of scope.

use std::fmt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::command_supervision::SupervisedCommand;
use crate::identity::{path_eq, ProcessIdentity, ServiceRole as IdentityRole};
use crate::inspect::inspect_process;
use crate::install_layout::InstallLayout;
use crate::job_object::{JobAssigner, JobObjectError, RawProcessHandle};
use crate::lifecycle::LifecycleState;
use crate::logging;
use crate::orchestration::{
    retryable_readiness_token, Orchestrator, StartupFailure, StartupReadiness,
};
use crate::port_alloc::{PortInspector, ServiceRole};
use crate::process_registry::{
    ListenerInspector, ProcessInspector, ProcessRegistry, RegistrationError, RegistrationState,
    VerificationResult,
};
use crate::quarantine::{QuarantineSink, QuarantineSnapshot, QuarantineState, QuarantinedChild};
use crate::runtime_preflight::RuntimePreflight;
use crate::service_spec::{
    service_specs_from_ports_with_context, ServiceKind, ServiceSpec, ServiceSpecs,
};
use crate::startup_plan::MANAGED_ROLE_ORDER;
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

/// Managed services in the one approved startup order. Indices match
/// `MANAGED_ROLE_ORDER`. The first three roles own ports; the last two are
/// supervised commands and never fabricate a listening port.
pub const STARTUP_SERVICES: [&str; 5] =
    ["mariadb", "laravel", "worker", "queue-worker", "scheduler"];

/// Bounded readiness timing. Defaults are typed constants, never ad-hoc sleeps.
///
/// R11: the outer budget covers the measured cold first-request window (about
/// 19 s in the isolated integration install) plus a small margin. Individual
/// HTTP probes keep their own short 3 s response-header timeout; a cold probe
/// is retried only while this overall deadline and the attempt cap permit it.
pub const DEFAULT_READINESS_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_READINESS_RETRY_MS: u64 = 250;
pub const DEFAULT_MAX_READINESS_ATTEMPTS: u32 = 48;
pub const DEFAULT_IDENTITY_SETTLE_MS: u64 = 5000;

/// Exit status of one Start request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStatus {
    FullyStarted,
    PartiallyStarted,
    Blocked,
    Failed,
    Cancelled,
    InProgress,
}

impl StartStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FullyStarted => "fully_started",
            Self::PartiallyStarted => "partially_started",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::InProgress => "in_progress",
        }
    }
}

/// Outcome of one service within a Start request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceStartState {
    NotStarted,
    Blocked,
    LaunchFailed,
    JobAssignmentFailed,
    Quarantined,
    IdentityFailed,
    ReadinessFailed,
    Cancelled,
    /// Identity-verified command process is alive. This is not application
    /// readiness; no reliable app-level probe exists for these roles.
    ProcessRunning,
    /// Port-bound service passed its real readiness probe.
    Running,
}

impl ServiceStartState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::Blocked => "blocked",
            Self::LaunchFailed => "launch_failed",
            Self::JobAssignmentFailed => "job_assignment_failed",
            Self::Quarantined => "quarantined",
            Self::IdentityFailed => "identity_failed",
            Self::ReadinessFailed => "readiness_failed",
            Self::Cancelled => "cancelled",
            Self::ProcessRunning => "process_running",
            Self::Running => "running",
        }
    }
}

/// Safe, identifier-free record for one managed process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceStartRecord {
    pub service: &'static str,
    pub role: ServiceRole,
    pub port: u16,
    pub state: ServiceStartState,
    pub code: &'static str,
    /// Component IDs of failing required preflight checks (never values/secrets).
    pub failed_checks: Vec<String>,
}

impl ServiceStartRecord {
    /// Application-level readiness is only claimed for port-bound services that
    /// passed a real readiness probe. A live command process is not ready.
    pub fn is_ready(&self) -> bool {
        self.state == ServiceStartState::Running
    }
}

/// Structured result distinguishing full, partial, blocked and failed starts.
pub struct StartOutcome {
    pub status: StartStatus,
    pub lifecycle: LifecycleState,
    pub services: Vec<ServiceStartRecord>,
    /// Fixed, secret-free containment states. Presence forbids full success.
    pub quarantine: Vec<QuarantineSnapshot>,
    handles: Vec<Child>,
    /// Helper-owned command processes. They are retained by the Runtime Manager
    /// for ongoing monitoring and identity-verified shutdown; no second process
    /// manager is created.
    commands: Vec<SupervisedCommand>,
}

impl fmt::Debug for StartOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartOutcome")
            .field("status", &self.status)
            .field("lifecycle", &self.lifecycle)
            .field("services", &self.services)
            .field("quarantine", &self.quarantine)
            .field("handles", &self.handles.len())
            .field(
                "commands",
                &self
                    .commands
                    .iter()
                    .map(|command| {
                        (
                            command.service,
                            command.state.as_str(),
                            command.restarts,
                            command.generation,
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl StartOutcome {
    fn new(lifecycle: LifecycleState) -> Self {
        Self {
            status: StartStatus::Failed,
            lifecycle,
            services: Vec::new(),
            quarantine: Vec::new(),
            handles: Vec::new(),
            commands: Vec::new(),
        }
    }

    /// All services blocked before any plan or process is created (for example
    /// when a fresh preflight cannot be evaluated at all).
    pub fn blocked_all(lifecycle: LifecycleState, code: &'static str) -> Self {
        let mut outcome = Self::new(lifecycle);
        for (index, service) in STARTUP_SERVICES.iter().enumerate() {
            outcome.record(service, index, ServiceStartState::Blocked, code);
            outcome.set_blocked_checks(index, vec![code.to_string()]);
        }
        outcome.status = StartStatus::Blocked;
        outcome
    }

    fn record(
        &mut self,
        service: &'static str,
        index: usize,
        state: ServiceStartState,
        code: &'static str,
    ) {
        self.services.push(ServiceStartRecord {
            service,
            role: MANAGED_ROLE_ORDER[index],
            port: 0,
            state,
            code,
            failed_checks: Vec::new(),
        });
    }

    fn set_port(&mut self, index: usize, port: u16) {
        if let Some(entry) = self.services.get_mut(index) {
            entry.port = port;
        }
    }

    fn set_blocked_checks(&mut self, index: usize, checks: Vec<String>) {
        if let Some(entry) = self.services.get_mut(index) {
            entry.failed_checks = checks;
        }
    }

    pub fn running_count(&self) -> usize {
        self.services
            .iter()
            .filter(|entry| {
                matches!(
                    entry.state,
                    ServiceStartState::Running | ServiceStartState::ProcessRunning
                )
            })
            .count()
    }

    /// Takes ownership of helper-owned child handles so they can be retained by
    /// the helper. Dropping a `Child` does **not** terminate the process.
    pub fn take_handles(&mut self) -> Vec<Child> {
        std::mem::take(&mut self.handles)
    }

    /// Takes ownership of the helper-owned command processes so the server can
    /// monitor and stop them through the same Runtime Manager seams.
    pub fn take_commands(&mut self) -> Vec<SupervisedCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Secret-free JSON for IPC. Contains only coarse states and component IDs.
    pub fn to_json(&self) -> String {
        let entries: Vec<String> = self
            .services
            .iter()
            .map(|entry| {
                let checks: Vec<String> = entry
                    .failed_checks
                    .iter()
                    .map(|check| format!("\"{}\"", json_escape(check)))
                    .collect();
                format!(
                    "{{\"service\":\"{}\",\"role\":\"{}\",\"port\":{},\"state\":\"{}\",\"code\":\"{}\",\"ready\":{},\"failed_checks\":[{}]}}",
                    json_escape(entry.service),
                    json_escape(entry.role.as_str()),
                    entry.port,
                    json_escape(entry.state.as_str()),
                    json_escape(entry.code),
                    entry.is_ready(),
                    checks.join(",")
                )
            })
            .collect();
        let quarantined: Vec<String> = self
            .quarantine
            .iter()
            .map(|entry| {
                format!(
                    "{{\"service\":\"{}\",\"state\":\"{}\",\"code\":\"{}\"}}",
                    json_escape(entry.service),
                    json_escape(entry.state.as_str()),
                    json_escape(entry.code)
                )
            })
            .collect();
        format!(
            "{{\"status\":\"{}\",\"lifecycle\":\"{}\",\"running\":{},\"services\":[{}],\"quarantine\":[{}]}}",
            json_escape(self.status.as_str()),
            json_escape(self.lifecycle.as_str()),
            self.running_count(),
            entries.join(","),
            quarantined.join(",")
        )
    }
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Bounded timing configuration for readiness polling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTiming {
    pub readiness_timeout_ms: u64,
    pub readiness_retry_ms: u64,
    pub max_readiness_attempts: u32,
    pub identity_settle_ms: u64,
}

impl Default for StartTiming {
    fn default() -> Self {
        Self {
            readiness_timeout_ms: DEFAULT_READINESS_TIMEOUT_MS,
            readiness_retry_ms: DEFAULT_READINESS_RETRY_MS,
            max_readiness_attempts: DEFAULT_MAX_READINESS_ATTEMPTS,
            identity_settle_ms: DEFAULT_IDENTITY_SETTLE_MS,
        }
    }
}

impl StartTiming {
    /// Rejects unbounded or degenerate timing before any process is launched.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.readiness_timeout_ms == 0 || self.readiness_retry_ms == 0 {
            return Err("INVALID_TIMING");
        }
        if self.max_readiness_attempts == 0 || self.max_readiness_attempts > 4096 {
            return Err("INVALID_TIMING");
        }
        if self.identity_settle_ms > 10_000 {
            return Err("INVALID_TIMING");
        }
        Ok(())
    }
}

/// Atomic duplicate-Start guard shared by all IPC worker threads.
#[derive(Debug, Default)]
pub struct StartGuard {
    in_progress: AtomicBool,
}

impl StartGuard {
    pub fn try_acquire(&self) -> bool {
        self.in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn release(&self) {
        self.in_progress.store(false, Ordering::SeqCst);
    }

    pub fn is_in_progress(&self) -> bool {
        self.in_progress.load(Ordering::SeqCst)
    }
}

/// Failure categories from the launch seam. No secret, path or command line is
/// exposed: the OS error is reduced to a numeric code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchFailure {
    ExecutableMissing,
    WorkingDirectoryMissing,
    InvalidSpec(&'static str),
    SpawnFailed(i32),
    IdentityCaptureFailed(&'static str),
    Cancelled,
}

impl LaunchFailure {
    pub fn code(&self) -> &'static str {
        match self {
            Self::ExecutableMissing => "executable_missing",
            Self::WorkingDirectoryMissing => "working_directory_missing",
            Self::InvalidSpec(_) => "invalid_spec",
            Self::SpawnFailed(_) => "process_creation_failed",
            Self::IdentityCaptureFailed(_) => "identity_capture_failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Evidence produced by a launch. The child handle stays helper-owned; dropping
/// it never terminates the process.
pub struct LaunchedProcess {
    pub pid: u32,
    pub executable_path: String,
    pub start_filetime: u64,
    pub command_line_hash: String,
    pub parent_pid: u32,
    pub child: Option<Child>,
    /// Explicit test seam: injectable handle when no real `Child` exists.
    /// Production always leaves this `None` and uses the real spawn handle.
    pub synthetic_handle: Option<RawProcessHandle>,
    /// False when live identity capture failed after spawn. The child still
    /// exists and must be quarantined, never discarded.
    pub identity_captured: bool,
    /// Safe reason code when identity capture failed.
    pub identity_failure: Option<&'static str>,
    /// Controlled test seam for simulating an exited child without spawning a
    /// protected or unrelated process. Production always leaves this false.
    pub forced_exit: bool,
}

impl fmt::Debug for LaunchedProcess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchedProcess")
            .field("pid", &self.pid)
            .field("start_filetime", &self.start_filetime)
            .field("command_line_hash", &"<omitted>")
            .finish()
    }
}

impl LaunchedProcess {
    /// The exact handle produced by our own `spawn`. No PID-based fallback is
    /// available, so an unrelated process can never be assigned by mistake.
    pub fn process_handle(&self) -> Option<RawProcessHandle> {
        self.child
            .as_ref()
            .map(|child| child.as_raw_handle() as RawProcessHandle)
            .or(self.synthetic_handle)
    }
}

/// Injectable process-launch seam. Tests supply mocks; no real service is
/// spawned by a test.
pub trait ProcessLauncher {
    fn launch(&self, spec: &ServiceSpec) -> Result<LaunchedProcess, LaunchFailure>;
}

/// Only the Laravel/PHP child gets its own console process group. This makes
/// the PHP process its own group leader so its documented self-exit API can
/// target exactly that group. Worker and MariaDB launch flags are unchanged.
pub fn process_creation_flags(kind: ServiceKind) -> u32 {
    match kind {
        ServiceKind::Laravel | ServiceKind::QueueWorker | ServiceKind::Scheduler => {
            CREATE_NEW_PROCESS_GROUP
        }
        _ => 0,
    }
}

/// Builds the child command for a validated spec. Arguments stay structured and
/// no shell is involved. Only entries already validated by `EnvVar::new` are
/// copied into the child environment; every other parent variable is inherited
/// unchanged. The plaintext control credential is never passed — Laravel only
/// receives the non-secret SHA-256 control hash.
fn build_command(spec: &ServiceSpec) -> Result<std::process::Command, LaunchFailure> {
    if !spec.executable.is_absolute() {
        return Err(LaunchFailure::InvalidSpec("executable_not_absolute"));
    }
    if !spec.working_directory.is_absolute() {
        return Err(LaunchFailure::InvalidSpec("working_directory_not_absolute"));
    }
    if !spec.executable.is_file() {
        return Err(LaunchFailure::ExecutableMissing);
    }
    if !spec.working_directory.is_dir() {
        return Err(LaunchFailure::WorkingDirectoryMissing);
    }

    let mut command = std::process::Command::new(&spec.executable);
    command.current_dir(&spec.working_directory);
    command.args(&spec.arguments);
    for entry in &spec.environment {
        command.env(&entry.key, &entry.value);
    }
    command.creation_flags(process_creation_flags(spec.kind));
    Ok(command)
}

/// Production launcher. Uses `Command` with a structured argument array, an
/// absolute executable and working directory, no shell, and only validated
/// non-secret environment entries.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProcessLauncher;

impl ProcessLauncher for SystemProcessLauncher {
    fn launch(&self, spec: &ServiceSpec) -> Result<LaunchedProcess, LaunchFailure> {
        let mut command = build_command(spec)?;

        let child = command
            .spawn()
            .map_err(|error| LaunchFailure::SpawnFailed(error.raw_os_error().unwrap_or(0)))?;
        let pid = child.id();
        let spec_path = spec.executable.to_string_lossy().into_owned();
        // Never drop the spawned child because inspection failed: the process
        // keeps running after the handle is dropped, so containment is required.
        let (executable_path, start_filetime, command_line_hash, parent_pid, identity_failure) =
            match inspect_process(pid) {
                Ok(live) if live.pid == pid && path_eq(&live.executable_path, &spec_path) => (
                    live.executable_path,
                    live.start_filetime,
                    live.command_line_hash,
                    live.parent_pid,
                    None,
                ),
                Ok(_) => (spec_path, 0, String::new(), 0, Some("executable_mismatch")),
                Err(_) => (
                    spec_path,
                    0,
                    String::new(),
                    0,
                    Some("live_inspection_failed"),
                ),
            };
        Ok(LaunchedProcess {
            pid,
            executable_path,
            start_filetime,
            command_line_hash,
            parent_pid,
            child: Some(child),
            synthetic_handle: None,
            identity_captured: identity_failure.is_none(),
            identity_failure,
            forced_exit: false,
        })
    }
}

/// Registration and fresh verification gate. Implemented by the existing
/// read-only `ProcessRegistry`; PID alone is never accepted as ownership.
pub trait IdentityGate {
    fn register(&self, identity: ProcessIdentity) -> Result<(), RegistrationError>;
    fn verify(&self, role: IdentityRole) -> VerificationResult;

    /// Replaces an identity only when the caller presents the exact stored
    /// record. Used by bounded restart after an owned command exits; never an
    /// implicit overwrite.
    fn replace(
        &self,
        _existing: ProcessIdentity,
        _replacement: ProcessIdentity,
    ) -> Result<(), RegistrationError> {
        Err(RegistrationError::NotRegistered(_existing.role))
    }

    /// Returns the exact stored identity for a role. Callers must never log or
    /// serialise it; it exists only for exact replacement/removal preconditions.
    fn registered_identity(&self, _role: IdentityRole) -> Option<ProcessIdentity> {
        None
    }

    /// Whether this helper has ever registered a managed identity for the role.
    /// A negative answer is verified lifecycle evidence that the service was
    /// never launched by this helper; it is not an idle activity observation.
    /// Defaulting to `Registered` keeps existing fail-closed test doubles.
    fn registration_state(&self, _role: IdentityRole) -> RegistrationState {
        RegistrationState::Registered
    }

    /// Removes an exact registered identity. Used after a verified clean stop so
    /// the same helper process can register fresh identities on the next start.
    fn remove(&self, _identity: ProcessIdentity) -> Result<(), RegistrationError> {
        Ok(())
    }
}

impl<T: IdentityGate + ?Sized> IdentityGate for std::sync::Arc<T> {
    fn register(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
        (**self).register(identity)
    }
    fn verify(&self, role: IdentityRole) -> VerificationResult {
        (**self).verify(role)
    }
    fn replace(
        &self,
        existing: ProcessIdentity,
        replacement: ProcessIdentity,
    ) -> Result<(), RegistrationError> {
        (**self).replace(existing, replacement)
    }
    fn registered_identity(&self, role: IdentityRole) -> Option<ProcessIdentity> {
        (**self).registered_identity(role)
    }
    fn registration_state(&self, role: IdentityRole) -> RegistrationState {
        (**self).registration_state(role)
    }
    fn remove(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
        (**self).remove(identity)
    }
}

impl<P: ProcessInspector, L: ListenerInspector> IdentityGate for ProcessRegistry<P, L> {
    fn register(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
        ProcessRegistry::register(self, identity)
    }

    fn verify(&self, role: IdentityRole) -> VerificationResult {
        self.verify_for_action(role)
    }

    fn replace(
        &self,
        existing: ProcessIdentity,
        replacement: ProcessIdentity,
    ) -> Result<(), RegistrationError> {
        ProcessRegistry::replace(self, existing, replacement)
    }

    fn registered_identity(&self, role: IdentityRole) -> Option<ProcessIdentity> {
        ProcessRegistry::registered_identity(self, &role)
    }

    fn registration_state(&self, role: IdentityRole) -> RegistrationState {
        match registration_role(role) {
            Some(service) => ProcessRegistry::registration_state(self, &service),
            None => RegistrationState::Unknown,
        }
    }

    fn remove(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
        ProcessRegistry::remove(self, identity)
    }
}

/// Fresh preflight eligibility. The real implementation is the canonical
/// `RuntimePreflight`; snapshots are never accepted as authorization.
pub trait StartEligibility {
    fn service_eligible(&self, service: &str) -> bool;
    fn failed_checks(&self, service: &str) -> Vec<String>;
}

impl StartEligibility for RuntimePreflight {
    fn service_eligible(&self, service: &str) -> bool {
        RuntimePreflight::service_eligible(self, service)
    }

    fn failed_checks(&self, service: &str) -> Vec<String> {
        self.failed_components(service)
    }
}

/// Eligibility for a preflight that could not be evaluated at all.
#[derive(Debug, Clone, Copy)]
pub struct BlockedEligibility {
    pub code: &'static str,
}

impl StartEligibility for BlockedEligibility {
    fn service_eligible(&self, _service: &str) -> bool {
        false
    }

    fn failed_checks(&self, _service: &str) -> Vec<String> {
        vec![self.code.to_string()]
    }
}

/// Cooperative cancellation seam. The helper currently supplies
/// `NeverCancelled`; a future IPC transport can wire a real disconnect signal
/// without changing this module.
pub trait StartCancellation {
    fn is_cancelled(&self) -> bool;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NeverCancelled;

impl StartCancellation for NeverCancelled {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Secret-free structured lifecycle fields. `logging::redact` is defence in
/// depth; callers never pass token/secret values in the first place.
pub fn lifecycle_log_fields(service: &str, code: &str, detail: &str) -> String {
    let raw = format!(
        "service={} code={} detail={}",
        service.replace(['\n', '\r'], " "),
        code.replace(['\n', '\r'], " "),
        detail.replace(['\n', '\r'], " ")
    );
    logging::redact(&raw)
}

fn log_event(log_path: &Path, level: &str, event: &str, service: &str, code: &str, detail: &str) {
    logging::log(
        log_path,
        level,
        event,
        &lifecycle_log_fields(service, code, detail),
    );
}

fn failure_code(failure: &StartupFailure) -> &'static str {
    match failure {
        StartupFailure::ProbeFailed { .. } => "readiness_failed",
        StartupFailure::ProbePending { .. } => "readiness_timeout",
        StartupFailure::ProbeRetryable { .. } => "readiness_retry",
        StartupFailure::Transition(_) => "invalid_transition",
        StartupFailure::Plan(_) => "plan_failed",
        StartupFailure::Cleanup(_) => "cleanup_failed",
        StartupFailure::StaleOwnership => "stale_ownership",
        StartupFailure::NoPlan => "no_plan",
        StartupFailure::AlreadyReady => "already_ready",
    }
}

pub fn identity_role(role: ServiceRole) -> IdentityRole {
    match role {
        ServiceRole::MariaDb => IdentityRole::MariaDbServer,
        ServiceRole::Laravel => IdentityRole::LaravelListener,
        ServiceRole::PythonWorker => IdentityRole::PythonWorker,
        ServiceRole::QueueWorker => IdentityRole::LaravelQueue,
        ServiceRole::Scheduler => IdentityRole::LaravelScheduler,
    }
}

fn registration_role(role: IdentityRole) -> Option<IdentityRole> {
    match role {
        IdentityRole::MariaDbServer
        | IdentityRole::LaravelListener
        | IdentityRole::PythonWorker
        | IdentityRole::LaravelQueue
        | IdentityRole::LaravelScheduler => Some(role),
        _ => None,
    }
}

fn spec_for<'a>(specs: &'a ServiceSpecs, index: usize) -> &'a ServiceSpec {
    match index {
        0 => &specs.mariadb,
        1 => &specs.laravel,
        2 => &specs.python_worker,
        3 => &specs.queue_worker,
        4 => &specs.scheduler,
        _ => unreachable!("only five managed services"),
    }
}

/// Port for one managed role. Command-based roles have no port and always
/// report zero; no readiness or identity value is fabricated for them.
fn port_for_index(ports: [u16; 3], index: usize) -> u16 {
    match index {
        0..=2 => ports[index],
        3..=4 => 0,
        _ => unreachable!("only five managed services"),
    }
}

fn is_command_role(role: ServiceRole) -> bool {
    matches!(role, ServiceRole::QueueWorker | ServiceRole::Scheduler)
}

/// Runs one Start request. The caller must hold the atomic Start guard for the
/// duration of this call so concurrent requests cannot launch duplicate services.
///
/// The canonical `Orchestrator` remains the only lifecycle owner. Services are
/// launched strictly in `STARTUP_ROLE_ORDER`, and a dependent service is not
/// launched until its dependency's readiness probe succeeded.
/// Backwards-compatible entry point used by the existing tests and callers.
/// The packaged layout derives the Worker state directory from `user_data_root`.
pub fn run_start_lifecycle<I: PortInspector, A: StartupReadiness>(
    orchestrator: &mut Orchestrator<I, A>,
    launcher: &dyn ProcessLauncher,
    gate: &dyn IdentityGate,
    eligibility: &dyn StartEligibility,
    job: &dyn JobAssigner,
    quarantine: &dyn QuarantineSink,
    cancellation: &dyn StartCancellation,
    timing: StartTiming,
    layout: &InstallLayout,
    control_hash: Option<&str>,
    log_path: &Path,
    preferred_mariadb_port: Option<u16>,
) -> StartOutcome {
    let state_dir = layout.runtime_state_dir();
    run_start_lifecycle_with_state_dir(
        orchestrator,
        launcher,
        gate,
        eligibility,
        job,
        quarantine,
        cancellation,
        timing,
        layout,
        control_hash,
        log_path,
        preferred_mariadb_port,
        &state_dir,
    )
}

/// Start lifecycle with an explicit authoritative state directory. The helper
/// passes its own `--state-dir` so the Worker, the readiness probe and Stop all
/// resolve credentials from one directory.
pub fn run_start_lifecycle_with_state_dir<I: PortInspector, A: StartupReadiness>(
    orchestrator: &mut Orchestrator<I, A>,
    launcher: &dyn ProcessLauncher,
    gate: &dyn IdentityGate,
    eligibility: &dyn StartEligibility,
    job: &dyn JobAssigner,
    quarantine: &dyn QuarantineSink,
    cancellation: &dyn StartCancellation,
    timing: StartTiming,
    layout: &InstallLayout,
    control_hash: Option<&str>,
    log_path: &Path,
    preferred_mariadb_port: Option<u16>,
    state_dir: &Path,
) -> StartOutcome {
    let mut outcome = StartOutcome::new(orchestrator.state());
    log_event(log_path, "INFO", "start_requested", "all", "requested", "");

    if timing.validate().is_err() {
        log_event(
            log_path,
            "WARN",
            "startup_blocked",
            "all",
            "invalid_timing",
            "",
        );
        outcome.status = StartStatus::Blocked;
        return outcome;
    }

    let current = orchestrator.state();
    if !matches!(
        current,
        LifecycleState::Stopped | LifecycleState::Failed | LifecycleState::Degraded
    ) {
        log_event(
            log_path,
            "WARN",
            "startup_blocked",
            "all",
            "invalid_lifecycle_state",
            "",
        );
        outcome.status = StartStatus::Blocked;
        return outcome;
    }

    let eligible: Vec<bool> = STARTUP_SERVICES
        .iter()
        .map(|service| eligibility.service_eligible(service))
        .collect();
    log_event(
        log_path,
        "INFO",
        "preflight_completed",
        "all",
        if eligible.iter().all(|value| *value) {
            "eligible"
        } else {
            "partially_blocked"
        },
        "",
    );

    if !eligible.iter().any(|value| *value) {
        for (index, service) in STARTUP_SERVICES.iter().enumerate() {
            outcome.record(
                service,
                index,
                ServiceStartState::Blocked,
                "preflight_blocked",
            );
            outcome.set_blocked_checks(index, eligibility.failed_checks(service));
        }
        outcome.status = StartStatus::Blocked;
        log_event(
            log_path,
            "WARN",
            "startup_blocked",
            "all",
            "preflight_blocked",
            "",
        );
        return outcome;
    }

    // One plan owns all three port reservations. It is created only after the
    // fresh preflight gate has admitted at least one service.
    if orchestrator.begin_startup(preferred_mariadb_port).is_err() {
        log_event(
            log_path,
            "WARN",
            "startup_blocked",
            "all",
            "plan_failed",
            "",
        );
        outcome.status = StartStatus::Failed;
        return outcome;
    }

    let ports = match orchestrator.progress() {
        Some(progress) => {
            let entries = progress.services();
            [entries[0].port, entries[1].port, entries[2].port]
        }
        None => {
            let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
            outcome.status = StartStatus::Failed;
            return outcome;
        }
    };
    let start_generation = match crate::win::random_bytes(16) {
        Ok(bytes) => crate::auth::hex_encode(&bytes),
        Err(_) => {
            let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
            log_event(
                log_path,
                "WARN",
                "startup_blocked",
                "all",
                "start_generation_failed",
                "",
            );
            outcome.status = StartStatus::Failed;
            return outcome;
        }
    };
    let specs = match service_specs_from_ports_with_context(layout, ports, control_hash, state_dir)
        .and_then(|mut specs| {
            specs.apply_start_generation(&start_generation)?;
            Ok(specs)
        }) {
        Ok(specs) => specs,
        Err(_) => {
            let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
            log_event(
                log_path,
                "WARN",
                "startup_blocked",
                "all",
                "invalid_service_spec",
                "",
            );
            outcome.status = StartStatus::Failed;
            return outcome;
        }
    };

    let mut previous_role: Option<ServiceRole> = None;

    'services: for (index, service) in STARTUP_SERVICES.iter().enumerate() {
        let role = MANAGED_ROLE_ORDER[index];
        let port = port_for_index(ports, index);
        outcome.record(service, index, ServiceStartState::NotStarted, "pending");
        outcome.set_port(index, port);

        if cancellation.is_cancelled() {
            outcome.services[index].state = ServiceStartState::Cancelled;
            outcome.services[index].code = "client_disconnected";
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Cancelled
            };
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            break 'services;
        }

        if !eligible[index] {
            outcome.services[index].state = ServiceStartState::Blocked;
            outcome.services[index].code = "preflight_blocked";
            outcome.set_blocked_checks(index, eligibility.failed_checks(service));
            log_event(
                log_path,
                "WARN",
                "startup_blocked",
                service,
                "preflight_blocked",
                &format!(
                    "failed_checks={}",
                    outcome.services[index].failed_checks.len()
                ),
            );
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Blocked
            };
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            break 'services;
        }

        // A previously quarantined child of this same service may still be
        // running. Never launch a duplicate while that record is live.
        if quarantine.blocks_service(service) {
            outcome.services[index].state = ServiceStartState::Blocked;
            outcome.services[index].code = "unmanaged_child_present";
            log_event(
                log_path,
                "WARN",
                "startup_blocked",
                service,
                "unmanaged_child_present",
                "quarantine",
            );
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Blocked
            };
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            break 'services;
        }

        // A dependency that disappeared after its own readiness succeeded must
        // never authorize the next launch. This is a fresh identity/port check,
        // not a cached successful result.
        if let Some(dependency) = previous_role {
            if !gate.verify(identity_role(dependency)).is_verified() {
                outcome.services[index].state = ServiceStartState::NotStarted;
                outcome.services[index].code = "dependency_unavailable";
                log_event(
                    log_path,
                    "WARN",
                    "readiness_failed",
                    service,
                    "dependency_unavailable",
                    "prelaunch_recheck",
                );
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Failed
                };
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                break 'services;
            }
        }

        // For the first service `begin_startup` already selected the probing
        // state. For later services this advances the preceding Ready state to
        // the next *Starting state; launch still happens strictly before probe.
        if index > 0 && !is_command_role(role) {
            if let Err(failure) = orchestrator.advance_startup() {
                outcome.services[index].state = ServiceStartState::NotStarted;
                outcome.services[index].code = failure_code(&failure);
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Failed
                };
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                break 'services;
            }
        }

        log_event(
            log_path,
            "INFO",
            "service_launch_requested",
            service,
            "launch",
            "",
        );
        let mut launched = match launcher.launch(spec_for(&specs, index)) {
            Ok(launched) => launched,
            Err(failure) => {
                outcome.services[index].state = ServiceStartState::LaunchFailed;
                outcome.services[index].code = failure.code();
                log_event(
                    log_path,
                    "WARN",
                    "readiness_failed",
                    service,
                    failure.code(),
                    "launch",
                );
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Failed
                };
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                break 'services;
            }
        };
        let process_handle = launched.process_handle();
        log_event(
            log_path,
            "INFO",
            "process_created",
            service,
            "created",
            &format!("port={}", port),
        );

        // If live identity capture failed after spawn, the child is still
        // running. Retain its handle in quarantine with an unknown identity.
        if !launched.identity_captured {
            let code = launched
                .identity_failure
                .unwrap_or("identity_capture_failed");
            quarantine.quarantine(
                QuarantinedChild {
                    service,
                    pid: launched.pid,
                    executable_path: launched.executable_path.clone(),
                    start_filetime: launched.start_filetime,
                    state: QuarantineState::IdentityUnknown,
                    code,
                    observed_unix_ms: crate::auth::now_unix_ms(),
                },
                launched.child.take(),
                process_handle,
            );
            outcome.services[index].state = ServiceStartState::Quarantined;
            outcome.services[index].code = code;
            log_event(
                log_path,
                "WARN",
                "unmanaged_child_quarantined",
                service,
                code,
                "identity_unknown",
            );
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Failed
            };
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            break 'services;
        }

        // Assignment happens before the identity is registered or verified:
        // a child that is not in the helper-owned Job Object is never treated
        // as a managed runtime process. Only the exact handle returned by our
        // own spawn is accepted; no PID fallback exists.
        let assignment = match process_handle {
            Some(handle) => job.assign_process(handle),
            None => Err(JobObjectError::InvalidProcessHandle),
        };
        if let Err(error) = assignment {
            let code = error.code();
            // The spawned process is not ours to control: keep its exact handle
            // alive in a distinct quarantine registry, with its verified PID,
            // executable path and start time where available. Never register it
            // as a normal managed process and never terminate it.
            quarantine.quarantine(
                QuarantinedChild {
                    service,
                    pid: launched.pid,
                    executable_path: launched.executable_path.clone(),
                    start_filetime: launched.start_filetime,
                    state: QuarantineState::UnmanagedChild,
                    code,
                    observed_unix_ms: crate::auth::now_unix_ms(),
                },
                launched.child.take(),
                process_handle,
            );
            outcome.services[index].state = ServiceStartState::Quarantined;
            outcome.services[index].code = code;
            log_event(
                log_path,
                "WARN",
                "unmanaged_child_quarantined",
                service,
                code,
                "assignment",
            );
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Failed
            };
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            break 'services;
        }
        // Only a successfully assigned child becomes a normal managed handle.
        // Command children are retained with their exact identity below so the
        // same Runtime Manager can monitor and stop them; they are never put in
        // the port-bound handle list.
        if !is_command_role(role) {
            if let Some(child) = launched.child.take() {
                outcome.handles.push(child);
            }
        }
        log_event(
            log_path,
            "INFO",
            "process_identity_verified",
            service,
            "job_assigned",
            "",
        );

        let identity = match ProcessIdentity::new(
            launched.pid,
            &launched.executable_path,
            launched.start_filetime,
            &launched.command_line_hash,
            identity_role(role),
            if is_command_role(role) {
                None
            } else {
                Some(port)
            },
            launched.parent_pid,
            crate::auth::now_unix_ms(),
        ) {
            Ok(identity) => identity,
            Err(_) => {
                outcome.services[index].state = ServiceStartState::IdentityFailed;
                outcome.services[index].code = "invalid_identity";
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Failed
                };
                break 'services;
            }
        };

        if let Err(error) = gate.register(identity.clone()) {
            let code = match error {
                RegistrationError::Duplicate(_) => "duplicate_identity",
                RegistrationError::Conflict(_) => "identity_conflict",
                _ => "identity_registration_failed",
            };
            outcome.services[index].state = ServiceStartState::IdentityFailed;
            outcome.services[index].code = code;
            log_event(
                log_path,
                "WARN",
                "readiness_failed",
                service,
                code,
                "register",
            );
            let target = if outcome.running_count() > 0 {
                LifecycleState::Degraded
            } else {
                LifecycleState::Failed
            };
            let _ = orchestrator.transition_for_lifecycle(target);
            outcome.status = if outcome.running_count() > 0 {
                StartStatus::PartiallyStarted
            } else {
                StartStatus::Failed
            };
            break 'services;
        }

        // The identity is registered first so a supervised PHP child that
        // immediately fetches protected config can be authorized by the AppKey
        // pipe. The settle delay belongs to verification, not registration.
        if timing.identity_settle_ms > 0 {
            std::thread::sleep(Duration::from_millis(timing.identity_settle_ms));
        }

        // Bounded identity verification: a port-bound process may need time to
        // bind/listen after spawn. Retry only transient non-verified states
        // (Stale/NotRegistered, e.g. port not listening yet). Hard-fail on
        // Mismatched/Ambiguous to preserve fail-closed identity guarantees.
        let mut identity_verified = false;
        let verify_deadline = Instant::now() + Duration::from_millis(timing.readiness_timeout_ms);
        let mut verify_attempts = 0u32;
        loop {
            if cancellation.is_cancelled() {
                outcome.services[index].state = ServiceStartState::Cancelled;
                outcome.services[index].code = "client_disconnected";
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Cancelled
                };
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                break 'services;
            }
            if verify_attempts >= timing.max_readiness_attempts || Instant::now() >= verify_deadline
            {
                outcome.services[index].state = ServiceStartState::IdentityFailed;
                outcome.services[index].code = "identity_verification_failed";
                log_event(
                    log_path,
                    "WARN",
                    "readiness_failed",
                    service,
                    "identity_verification_failed",
                    &format!("verify attempts={}", verify_attempts),
                );
                let target = if outcome.running_count() > 0 {
                    LifecycleState::Degraded
                } else {
                    LifecycleState::Failed
                };
                let _ = orchestrator.transition_for_lifecycle(target);
                outcome.status = if outcome.running_count() > 0 {
                    StartStatus::PartiallyStarted
                } else {
                    StartStatus::Failed
                };
                break 'services;
            }
            verify_attempts += 1;
            let verification = gate.verify(identity_role(role));
            if verification.is_verified() {
                identity_verified = true;
                break;
            }
            match &verification {
                VerificationResult::Mismatched { .. } | VerificationResult::Ambiguous { .. } => {
                    outcome.services[index].state = ServiceStartState::IdentityFailed;
                    outcome.services[index].code = "identity_verification_failed";
                    log_event(
                        log_path,
                        "WARN",
                        "readiness_failed",
                        service,
                        "identity_verification_failed",
                        &format!("verify hard_fail={:?}", verification.state()),
                    );
                    let target = if outcome.running_count() > 0 {
                        LifecycleState::Degraded
                    } else {
                        LifecycleState::Failed
                    };
                    let _ = orchestrator.transition_for_lifecycle(target);
                    outcome.status = if outcome.running_count() > 0 {
                        StartStatus::PartiallyStarted
                    } else {
                        StartStatus::Failed
                    };
                    break 'services;
                }
                _ => {
                    std::thread::sleep(Duration::from_millis(timing.readiness_retry_ms));
                }
            }
        }
        if !identity_verified {
            break 'services;
        }
        log_event(
            log_path,
            "INFO",
            "process_identity_verified",
            service,
            "verified",
            "",
        );

        let mut ready = false;
        if is_command_role(role) {
            // Command processes have no port and no reliable application-level
            // probe. Readiness here means exactly two things: the helper-owned
            // identity still verifies and our own child has not exited.
            let _ = orchestrator.begin_command_process(role);
            let deadline = Instant::now() + Duration::from_millis(timing.readiness_timeout_ms);
            let mut attempts = 0u32;
            loop {
                if cancellation.is_cancelled() {
                    outcome.services[index].state = ServiceStartState::Cancelled;
                    outcome.services[index].code = "client_disconnected";
                    outcome.status = if outcome.running_count() > 0 {
                        StartStatus::PartiallyStarted
                    } else {
                        StartStatus::Cancelled
                    };
                    let _ = orchestrator.fail_command_process(role);
                    let target = if outcome.running_count() > 0 {
                        LifecycleState::Degraded
                    } else {
                        LifecycleState::Failed
                    };
                    let _ = orchestrator.transition_for_lifecycle(target);
                    break 'services;
                }
                if attempts >= timing.max_readiness_attempts || Instant::now() >= deadline {
                    outcome.services[index].state = ServiceStartState::ReadinessFailed;
                    outcome.services[index].code = "process_liveness_timeout";
                    let _ = orchestrator.fail_command_process(role);
                    let target = if outcome.running_count() > 0 {
                        LifecycleState::Degraded
                    } else {
                        LifecycleState::Failed
                    };
                    let _ = orchestrator.transition_for_lifecycle(target);
                    outcome.status = if outcome.running_count() > 0 {
                        StartStatus::PartiallyStarted
                    } else {
                        StartStatus::Failed
                    };
                    break 'services;
                }
                attempts += 1;
                let alive = !launched.forced_exit
                    && launched
                        .child
                        .as_mut()
                        .map(|child| matches!(child.try_wait(), Ok(None)))
                        .unwrap_or(true);
                if alive && gate.verify(identity_role(role)).is_verified() {
                    ready = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(timing.readiness_retry_ms));
            }
            // Only a verified, live child is retained for monitoring. A failed
            // verification above breaks the labelled loop before this point.
            let mut command = SupervisedCommand::new(
                role,
                service,
                spec_for(&specs, index).clone(),
                identity.clone(),
                launched.child.take(),
                1,
            );
            command.forced_exit = launched.forced_exit;
            outcome.commands.push(command);
        } else {
            // Bounded readiness for port-bound services: both a wall-clock
            // deadline and an attempt cap.
            let deadline = Instant::now() + Duration::from_millis(timing.readiness_timeout_ms);
            let mut attempts = 0u32;
            loop {
                if cancellation.is_cancelled() {
                    outcome.services[index].state = ServiceStartState::Cancelled;
                    outcome.services[index].code = "client_disconnected";
                    outcome.status = if outcome.running_count() > 0 {
                        StartStatus::PartiallyStarted
                    } else {
                        StartStatus::Cancelled
                    };
                    let target = if outcome.running_count() > 0 {
                        LifecycleState::Degraded
                    } else {
                        LifecycleState::Failed
                    };
                    let _ = orchestrator.transition_for_lifecycle(target);
                    break 'services;
                }
                if attempts >= timing.max_readiness_attempts || Instant::now() >= deadline {
                    outcome.services[index].state = ServiceStartState::ReadinessFailed;
                    outcome.services[index].code = "readiness_timeout";
                    log_event(
                        log_path,
                        "WARN",
                        "readiness_failed",
                        service,
                        "readiness_timeout",
                        &format!("attempts={}", attempts),
                    );
                    let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
                    outcome.status = if outcome.running_count() > 0 {
                        StartStatus::PartiallyStarted
                    } else {
                        StartStatus::Failed
                    };
                    break 'services;
                }
                attempts += 1;
                match orchestrator.advance_startup() {
                    Ok(()) => {
                        // A valid health response that arrives after the overall
                        // deadline is still too late: fail closed rather than
                        // extending the bounded startup window by accident.
                        if Instant::now() > deadline {
                            outcome.services[index].state = ServiceStartState::ReadinessFailed;
                            outcome.services[index].code = "readiness_timeout";
                            log_event(
                                log_path,
                                "WARN",
                                "readiness_failed",
                                service,
                                "readiness_timeout",
                                &format!("attempts={} detail=deadline_exceeded", attempts),
                            );
                            let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
                            outcome.status = if outcome.running_count() > 0 {
                                StartStatus::PartiallyStarted
                            } else {
                                StartStatus::Failed
                            };
                            break 'services;
                        }
                        ready = true;
                        break;
                    }
                    Err(StartupFailure::ProbePending { .. }) => {
                        std::thread::sleep(Duration::from_millis(timing.readiness_retry_ms));
                    }
                    Err(failure) => {
                        let transient = match &failure {
                            StartupFailure::ProbeRetryable {
                                role: failed_role,
                                detail,
                                ..
                            } => retryable_readiness_token(*failed_role, detail),
                            _ => None,
                        };
                        if let Some(token) = transient {
                            // Cold Laravel bootstraps can outlive one 3 s response
                            // timeout. Retry only this fixed transport token and
                            // only inside the existing wall-clock/attempt bounds.
                            log_event(
                                log_path,
                                "INFO",
                                "readiness_retry",
                                service,
                                "retry",
                                &format!("attempts={} detail={}", attempts, token),
                            );
                            std::thread::sleep(Duration::from_millis(timing.readiness_retry_ms));
                            continue;
                        }
                        let code = failure_code(&failure);
                        outcome.services[index].state = ServiceStartState::ReadinessFailed;
                        outcome.services[index].code = code;
                        let detail = match &failure {
                            StartupFailure::ProbeFailed { detail, .. } => {
                                format!("attempts={} detail={}", attempts, detail)
                            }
                            _ => format!("attempts={}", attempts),
                        };
                        log_event(log_path, "WARN", "readiness_failed", service, code, &detail);
                        let _ = orchestrator.transition_for_lifecycle(LifecycleState::Failed);
                        outcome.status = if outcome.running_count() > 0 {
                            StartStatus::PartiallyStarted
                        } else {
                            StartStatus::Failed
                        };
                        break 'services;
                    }
                }
            }
        }
        if !ready {
            break 'services;
        }
        if is_command_role(role) {
            outcome.services[index].state = ServiceStartState::ProcessRunning;
            outcome.services[index].code = "identity_verified";
            let _ = orchestrator.complete_command_process(role);
        } else {
            outcome.services[index].state = ServiceStartState::Running;
            outcome.services[index].code = "ok";
        }
        previous_role = Some(role);
        log_event(
            log_path,
            "INFO",
            if is_command_role(role) {
                "process_running"
            } else {
                "readiness_succeeded"
            },
            service,
            if is_command_role(role) {
                "identity_verified"
            } else {
                "ready"
            },
            &format!("state={}", outcome.services[index].state.as_str()),
        );
    }

    let all_running = outcome.services.len() == STARTUP_SERVICES.len()
        && outcome
            .services
            .iter()
            .filter(|entry| {
                matches!(
                    entry.state,
                    ServiceStartState::Running | ServiceStartState::ProcessRunning
                )
            })
            .count()
            == STARTUP_SERVICES.len();
    if !all_running && orchestrator.state() == LifecycleState::Ready {
        // Core services may be Ready while a command process failed. The
        // aggregate lifecycle must not claim an unqualified Ready state.
        let _ = orchestrator.transition_for_lifecycle(LifecycleState::Degraded);
    }
    outcome.lifecycle = orchestrator.state();
    outcome.quarantine = quarantine.snapshot();
    if all_running && outcome.quarantine.is_empty() {
        outcome.status = StartStatus::FullyStarted;
        log_event(
            log_path,
            "INFO",
            "startup_completed",
            "all",
            "completed",
            "",
        );
    } else if all_running && !outcome.quarantine.is_empty() {
        // All services may be running now, but a retained unmanaged child still
        // exists. Never report full success in that state.
        outcome.status = StartStatus::PartiallyStarted;
        log_event(
            log_path,
            "WARN",
            "startup_partially_completed",
            "all",
            "quarantine_present",
            &format!("quarantined={}", outcome.quarantine.len()),
        );
    } else if outcome.running_count() > 0 {
        if outcome.status == StartStatus::Failed || outcome.status == StartStatus::Blocked {
            outcome.status = StartStatus::PartiallyStarted;
        }
        log_event(
            log_path,
            "WARN",
            "startup_partially_completed",
            "all",
            outcome.status.as_str(),
            &format!("running={}", outcome.running_count()),
        );
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::Readiness;
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::startup_plan::PlanManager;
    use std::collections::VecDeque;
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const HASH: &str = "abababababababababababababababababababababababababababababababab";
    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";

    #[derive(Default)]
    struct FreePorts;

    impl PortInspector for FreePorts {
        fn listeners(&self, _port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(Vec::new())
        }
    }

    /// Scripted readiness answers. Each `probe` returns the next answer for the
    /// role, falling back to the last one. No real service is contacted.
    #[derive(Clone)]
    struct ScriptedReadiness {
        answers: Arc<Mutex<Vec<VecDeque<Readiness>>>>,
        calls: Arc<AtomicUsize>,
    }

    fn role_index(role: ServiceRole) -> usize {
        match role {
            ServiceRole::MariaDb => 0,
            ServiceRole::Laravel => 1,
            ServiceRole::PythonWorker => 2,
            ServiceRole::QueueWorker => 3,
            ServiceRole::Scheduler => 4,
        }
    }

    impl ScriptedReadiness {
        fn new(answers: [(ServiceRole, Vec<Readiness>); 3]) -> Self {
            let mut all = Vec::new();
            for (_, values) in answers {
                all.push(VecDeque::from(values));
            }
            Self {
                answers: Arc::new(Mutex::new(all)),
                calls: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn all_ready() -> Self {
            Self::new([
                (ServiceRole::MariaDb, vec![Readiness::Ready]),
                (ServiceRole::Laravel, vec![Readiness::Ready]),
                (ServiceRole::PythonWorker, vec![Readiness::Ready]),
            ])
        }

        fn pending_forever(role: ServiceRole) -> Self {
            let mut answers = [
                (ServiceRole::MariaDb, vec![Readiness::Ready]),
                (ServiceRole::Laravel, vec![Readiness::Ready]),
                (ServiceRole::PythonWorker, vec![Readiness::Ready]),
            ];
            for (candidate, values) in answers.iter_mut() {
                *values = if *candidate == role {
                    vec![Readiness::Pending]
                } else {
                    vec![Readiness::Ready]
                };
            }
            Self::new(answers)
        }

        fn call_count(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl StartupReadiness for ScriptedReadiness {
        fn probe(&self, role: ServiceRole, _port: u16) -> Readiness {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut all = self.answers.lock().expect("answers");
            let queue = all.get_mut(role_index(role)).expect("role answer");
            if queue.len() > 1 {
                queue.pop_front().expect("answer")
            } else {
                queue.front().cloned().expect("answer")
            }
        }
    }

    struct MockLauncher {
        calls: Arc<Mutex<Vec<ServiceRole>>>,
        failure: Option<(ServiceRole, LaunchFailure)>,
        no_handle: bool,
        identity_failure: Option<&'static str>,
        exited_command: Option<ServiceRole>,
    }

    impl MockLauncher {
        fn new() -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                failure: None,
                no_handle: false,
                identity_failure: None,
                exited_command: None,
            }
        }

        fn failing(role: ServiceRole, failure: LaunchFailure) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                failure: Some((role, failure)),
                no_handle: false,
                identity_failure: None,
                exited_command: None,
            }
        }

        fn with_exited_command(role: ServiceRole) -> Self {
            let mut launcher = Self::new();
            launcher.exited_command = Some(role);
            launcher
        }

        fn without_handle() -> Self {
            let mut launcher = Self::new();
            launcher.no_handle = true;
            launcher
        }

        fn without_identity() -> Self {
            let mut launcher = Self::new();
            launcher.identity_failure = Some("live_inspection_failed");
            launcher
        }

        fn order(&self) -> Vec<ServiceRole> {
            self.calls.lock().expect("calls").clone()
        }
    }

    impl ProcessLauncher for MockLauncher {
        fn launch(&self, spec: &ServiceSpec) -> Result<LaunchedProcess, LaunchFailure> {
            self.calls.lock().expect("calls").push(spec.role);
            if let Some((role, failure)) = &self.failure {
                if *role == spec.role {
                    return Err(failure.clone());
                }
            }
            Ok(LaunchedProcess {
                pid: 100 + role_index(spec.role) as u32,
                executable_path: PATH.to_string(),
                start_filetime: 134_000_000_000_000_000,
                command_line_hash: HASH.to_string(),
                parent_pid: 12,
                child: None,
                synthetic_handle: if self.no_handle {
                    None
                } else {
                    Some(0x1234 + role_index(spec.role) as usize)
                },
                identity_captured: self.identity_failure.is_none(),
                identity_failure: self.identity_failure,
                forced_exit: self.exited_command == Some(spec.role),
            })
        }
    }

    /// Test assigner that accepts every child handle and records job assignment
    /// attempts. It never creates a real Job Object.
    #[derive(Default)]
    struct RecordingAssigner {
        handles: Arc<Mutex<Vec<RawProcessHandle>>>,
        error: Option<JobObjectError>,
    }

    impl RecordingAssigner {
        fn accepting() -> Self {
            Self::default()
        }

        fn failing(error: JobObjectError) -> Self {
            Self {
                handles: Arc::new(Mutex::new(Vec::new())),
                error: Some(error),
            }
        }

        fn calls(&self) -> Vec<RawProcessHandle> {
            self.handles.lock().expect("handles").clone()
        }
    }

    impl JobAssigner for RecordingAssigner {
        fn assign_process(&self, process: RawProcessHandle) -> Result<(), JobObjectError> {
            self.handles.lock().expect("handles").push(process);
            match self.error {
                Some(error) => Err(error),
                None => Ok(()),
            }
        }
    }

    /// Test quarantine sink. Records containment and can simulate a live or
    /// exited child without touching a real process.
    #[derive(Default)]
    struct MockQuarantine {
        records: Mutex<Vec<QuarantinedChild>>,
        retained_handles: Arc<AtomicUsize>,
        child_live: AtomicBool,
    }

    impl MockQuarantine {
        fn live() -> Self {
            Self {
                child_live: AtomicBool::new(true),
                ..Default::default()
            }
        }

        fn handle_count(&self) -> usize {
            self.retained_handles.load(Ordering::SeqCst)
        }

        fn record_count(&self) -> usize {
            self.records.lock().expect("records").len()
        }

        fn mark_exited(&self) {
            self.child_live.store(false, Ordering::SeqCst);
        }
    }

    impl QuarantineSink for MockQuarantine {
        fn quarantine(
            &self,
            record: QuarantinedChild,
            child: Option<Child>,
            handle: Option<usize>,
        ) {
            if child.is_some() || handle.is_some() {
                self.retained_handles.fetch_add(1, Ordering::SeqCst);
            }
            self.records.lock().expect("records").push(record);
        }

        fn blocks_service(&self, service: &str) -> bool {
            if !self.child_live.load(Ordering::SeqCst) {
                return false;
            }
            self.records
                .lock()
                .expect("records")
                .iter()
                .any(|record| record.service == service)
        }

        fn snapshot(&self) -> Vec<QuarantineSnapshot> {
            self.records
                .lock()
                .expect("records")
                .iter()
                .map(|record| QuarantineSnapshot {
                    service: record.service,
                    state: record.state,
                    code: record.code,
                })
                .collect()
        }
    }

    struct MockGate {
        verification: VerificationResult,
        registrations: Arc<AtomicUsize>,
        duplicate: Option<IdentityRole>,
    }

    impl MockGate {
        fn verified() -> Self {
            Self {
                verification: VerificationResult::Verified {
                    role: IdentityRole::MariaDbServer,
                    port: 3307,
                },
                registrations: Arc::new(AtomicUsize::new(0)),
                duplicate: None,
            }
        }

        fn with_result(verification: VerificationResult) -> Self {
            Self {
                verification,
                registrations: Arc::new(AtomicUsize::new(0)),
                duplicate: None,
            }
        }

        fn with_duplicate(role: IdentityRole) -> Self {
            Self {
                verification: VerificationResult::Verified {
                    role: IdentityRole::MariaDbServer,
                    port: 3307,
                },
                registrations: Arc::new(AtomicUsize::new(0)),
                duplicate: Some(role),
            }
        }
    }

    impl IdentityGate for MockGate {
        fn register(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
            self.registrations.fetch_add(1, Ordering::SeqCst);
            if self.duplicate == Some(identity.role.clone()) {
                return Err(RegistrationError::Duplicate(identity.role));
            }
            Ok(())
        }

        fn verify(&self, _role: IdentityRole) -> VerificationResult {
            self.verification.clone()
        }
    }

    /// Verification results in call order: one per launched service plus one
    /// pre-launch dependency recheck before each later service.
    struct ScriptedGate {
        results: Mutex<VecDeque<VerificationResult>>,
    }

    impl ScriptedGate {
        fn new(results: Vec<VerificationResult>) -> Self {
            Self {
                results: Mutex::new(VecDeque::from(results)),
            }
        }
    }

    impl IdentityGate for ScriptedGate {
        fn register(&self, _identity: ProcessIdentity) -> Result<(), RegistrationError> {
            Ok(())
        }

        fn verify(&self, _role: IdentityRole) -> VerificationResult {
            let mut results = self.results.lock().expect("results");
            if results.len() > 1 {
                results.pop_front().expect("result")
            } else {
                results.front().cloned().expect("result")
            }
        }
    }

    /// Registers the Queue Worker identity, then loses its liveness evidence.
    /// Used to prove that command readiness is bounded and fails closed.
    struct QueueLivenessTimeoutGate {
        queue_calls: AtomicUsize,
    }

    impl IdentityGate for QueueLivenessTimeoutGate {
        fn register(&self, _identity: ProcessIdentity) -> Result<(), RegistrationError> {
            Ok(())
        }

        fn verify(&self, role: IdentityRole) -> VerificationResult {
            if role == IdentityRole::LaravelQueue {
                let call = self.queue_calls.fetch_add(1, Ordering::SeqCst);
                if call == 0 {
                    return VerificationResult::Verified { role, port: 0 };
                }
                return VerificationResult::NotRegistered { role };
            }
            VerificationResult::Verified { role, port: 0 }
        }
    }

    struct MockEligibility {
        eligible: [bool; 5],
        checks: Vec<String>,
    }

    impl MockEligibility {
        fn all() -> Self {
            Self {
                eligible: [true; 5],
                checks: Vec::new(),
            }
        }

        fn blocking(index: usize) -> Self {
            let mut eligible = [true; 5];
            eligible[index] = false;
            Self {
                eligible,
                checks: vec!["mock.required_check".to_string()],
            }
        }
    }

    impl StartEligibility for MockEligibility {
        fn service_eligible(&self, service: &str) -> bool {
            let index = STARTUP_SERVICES
                .iter()
                .position(|candidate| *candidate == service)
                .expect("service");
            self.eligible[index]
        }

        fn failed_checks(&self, _service: &str) -> Vec<String> {
            self.checks.clone()
        }
    }

    struct CancelAfter {
        calls: AtomicUsize,
        cancel_at: usize,
    }

    impl StartCancellation for CancelAfter {
        fn is_cancelled(&self) -> bool {
            self.calls.fetch_add(1, Ordering::SeqCst) >= self.cancel_at
        }
    }

    struct Fixture {
        _root: std::path::PathBuf,
        layout: InstallLayout,
        log_path: std::path::PathBuf,
    }

    impl Fixture {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "applymate-3c5h-{}-{}-{}",
                label,
                std::process::id(),
                crate::auth::now_unix_ms()
            ));
            let install = root.join("install");
            for dir in [
                "runtime",
                "runtime/mariadb/bin",
                "runtime/php",
                "runtime/python",
                "app/backend",
                "app/worker",
            ] {
                fs::create_dir_all(install.join(dir)).expect("fixture dir");
            }
            for file in [
                "runtime/mariadb/bin/mysqld.exe",
                "runtime/php/php.exe",
                "runtime/python/python.exe",
            ] {
                fs::write(install.join(file), b"").expect("fixture executable");
            }
            let user_data = root.join("user-data");
            fs::create_dir_all(&user_data).expect("fixture user data");
            let layout = InstallLayout::from_roots(install, user_data).expect("fixture layout");
            Self {
                _root: root.clone(),
                layout,
                log_path: root.join("helper.log"),
            }
        }
    }

    fn fast_timing() -> StartTiming {
        StartTiming {
            readiness_timeout_ms: 250,
            readiness_retry_ms: 1,
            max_readiness_attempts: 3,
            identity_settle_ms: 0,
        }
    }

    /// R11 regression: a cold Laravel response-header timeout is retryable,
    /// but only inside the fixed wall-clock window and attempt cap.
    #[test]
    fn cold_laravel_transport_timeout_is_retried_then_becomes_ready() {
        let fixture = Fixture::new("cold-laravel");
        let readiness = ScriptedReadiness::new([
            (ServiceRole::MariaDb, vec![Readiness::Ready]),
            (
                ServiceRole::Laravel,
                vec![
                    Readiness::Failed(
                        "identity_verified_health_unhealthy detail=laravel_timeout".to_string(),
                    ),
                    Readiness::Ready,
                ],
            ),
            (ServiceRole::PythonWorker, vec![Readiness::Ready]),
        ]);
        let calls = readiness.clone();
        let mut orch = orchestrator(readiness);
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        let log = fs::read_to_string(&fixture.log_path).expect("helper log");
        assert_eq!(
            outcome.status,
            StartStatus::FullyStarted,
            "helper log: {}",
            log
        );
        assert_eq!(calls.call_count(), 4);
        assert!(log.contains("event=readiness_retry"));
        assert!(log.contains("detail=laravel_timeout"));
        assert!(log.contains("event=readiness_succeeded"));
    }

    /// R11 regression: HTTP status and body failures are not transport
    /// timeouts. They fail immediately and are never hidden by a retry.
    #[test]
    fn laravel_http_status_failure_is_not_retried() {
        let fixture = Fixture::new("laravel-http-status");
        let readiness = ScriptedReadiness::new([
            (ServiceRole::MariaDb, vec![Readiness::Ready]),
            (
                ServiceRole::Laravel,
                vec![
                    Readiness::Failed(
                        "identity_verified_health_unhealthy detail=laravel_http_status".to_string(),
                    ),
                    Readiness::Ready,
                ],
            ),
            (ServiceRole::PythonWorker, vec![Readiness::Ready]),
        ]);
        let calls = readiness.clone();
        let mut orch = orchestrator(readiness);
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(outcome.services[1].code, "readiness_failed");
        assert_eq!(calls.call_count(), 2);
        let log = fs::read_to_string(&fixture.log_path).expect("helper log");
        assert!(!log.contains("event=readiness_retry"));
        assert!(log.contains("detail=laravel_http_status"));
    }

    /// R11 regression: an absent readiness answer never advances the stage or
    /// launches the next service.
    #[test]
    fn pending_readiness_stays_pending_until_the_attempt_cap() {
        let fixture = Fixture::new("pending-laravel");
        let readiness = ScriptedReadiness::pending_forever(ServiceRole::Laravel);
        let calls = readiness.clone();
        let launcher = MockLauncher::new();
        let mut orch = orchestrator(readiness);
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(calls.call_count(), 4);
        assert_eq!(
            launcher.order(),
            vec![ServiceRole::MariaDb, ServiceRole::Laravel]
        );
        assert_eq!(orch.state(), LifecycleState::Failed);
        let log = fs::read_to_string(&fixture.log_path).expect("helper log");
        assert!(log.contains("event=readiness_failed"));
        assert!(log.contains("attempts=3"));
        assert!(!log.contains("service=laravel code=ready"));
    }

    /// Readiness that sleeps past the bounded deadline is rejected even when
    /// the eventual answer is a valid health response.
    struct LateReady;

    impl StartupReadiness for LateReady {
        fn probe(&self, role: ServiceRole, _port: u16) -> Readiness {
            if role == ServiceRole::Laravel {
                std::thread::sleep(Duration::from_millis(10));
            }
            Readiness::Ready
        }
    }

    #[test]
    fn late_valid_health_response_cannot_make_service_ready() {
        let fixture = Fixture::new("late-ready");
        let mut orch = Orchestrator::new(PlanManager::new(FreePorts), LateReady);
        let timing = StartTiming {
            readiness_timeout_ms: 1,
            readiness_retry_ms: 1,
            max_readiness_attempts: 10,
            identity_settle_ms: 0,
        };
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            timing,
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(outcome.services[1].code, "readiness_timeout");
        assert_eq!(orch.state(), LifecycleState::Failed);
        let log = fs::read_to_string(&fixture.log_path).expect("helper log");
        assert!(log.contains("detail=deadline_exceeded"));
        assert!(!log.contains("service=laravel code=ready"));
    }

    /// R11 regression: only fixed Laravel transport tokens are retried. Any
    /// other probe detail remains an immediate, visible failure.
    #[test]
    fn only_fixed_transport_tokens_are_retried() {
        let fixture = Fixture::new("transport-filter");
        let readiness = ScriptedReadiness::new([
            (ServiceRole::MariaDb, vec![Readiness::Ready]),
            (
                ServiceRole::Laravel,
                vec![
                    Readiness::Failed(
                        "identity_verified_health_unhealthy detail=laravel_connect_failed"
                            .to_string(),
                    ),
                    Readiness::Failed(
                        "identity_verified_health_unhealthy detail=unexpected_probe_detail"
                            .to_string(),
                    ),
                    Readiness::Ready,
                ],
            ),
            (ServiceRole::PythonWorker, vec![Readiness::Ready]),
        ]);
        let mut orch = orchestrator(readiness);
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        let log = fs::read_to_string(&fixture.log_path).expect("helper log");
        assert_eq!(
            outcome.status,
            StartStatus::PartiallyStarted,
            "helper log: {}",
            log
        );
        assert!(log.contains("detail=laravel_connect_failed"));
        assert!(log.contains("detail=unexpected_probe_detail"));
        assert_eq!(log.matches("event=readiness_retry").count(), 1);
    }

    fn orchestrator(readiness: ScriptedReadiness) -> Orchestrator<FreePorts, ScriptedReadiness> {
        Orchestrator::new(PlanManager::new(FreePorts), readiness)
    }

    #[test]
    fn only_laravel_child_uses_its_own_process_group() {
        assert_eq!(process_creation_flags(ServiceKind::Laravel), 512);
        assert_eq!(process_creation_flags(ServiceKind::MariaDb), 0);
        assert_eq!(process_creation_flags(ServiceKind::PythonWorker), 0);
    }

    #[test]
    fn services_start_in_mariadb_laravel_worker_order() {
        let fixture = Fixture::new("order");
        let readiness = ScriptedReadiness::all_ready();
        let readiness_calls = readiness.clone();
        let mut orch = orchestrator(readiness);
        let launcher = MockLauncher::new();
        let assigner = RecordingAssigner::accepting();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &assigner,
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::FullyStarted);
        assert_eq!(
            launcher.order(),
            vec![
                ServiceRole::MariaDb,
                ServiceRole::Laravel,
                ServiceRole::PythonWorker,
                ServiceRole::QueueWorker,
                ServiceRole::Scheduler
            ]
        );
        assert_eq!(orch.state(), LifecycleState::Ready);
        assert_eq!(readiness_calls.call_count(), 3);
        let assigned = assigner.calls();
        assert_eq!(assigned.len(), 5);
        assert_eq!(
            assigned
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            5
        );
        assert!(outcome.to_json().contains("\"status\":\"fully_started\""));
    }

    #[test]
    fn command_roles_are_live_but_never_claim_application_readiness() {
        let fixture = Fixture::new("command-truth");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );

        assert_eq!(outcome.status, StartStatus::FullyStarted);
        for role in [ServiceRole::QueueWorker, ServiceRole::Scheduler] {
            let entry = outcome
                .services
                .iter()
                .find(|candidate| candidate.role == role)
                .expect("command record");
            assert_eq!(entry.port, 0, "command roles must not invent a port");
            assert_eq!(entry.state, ServiceStartState::ProcessRunning);
            assert_eq!(entry.code, "identity_verified");
            assert!(!entry.is_ready(), "live command is not app-ready");
            assert_eq!(
                orch.progress()
                    .expect("progress")
                    .for_role(role)
                    .expect("progress entry")
                    .port,
                0
            );
        }
        let json = outcome.to_json();
        assert!(json.contains("\"state\":\"process_running\""));
        assert!(json.contains("\"ready\":false"));
        assert!(json.contains("\"service\":\"queue-worker\""));
        assert!(json.contains("\"service\":\"scheduler\""));
    }

    #[test]
    fn duplicate_command_identity_blocks_only_the_command_role() {
        let fixture = Fixture::new("command-duplicate");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::with_duplicate(IdentityRole::LaravelQueue),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );

        let queue = outcome
            .services
            .iter()
            .find(|entry| entry.role == ServiceRole::QueueWorker)
            .expect("queue record");
        assert_eq!(queue.state, ServiceStartState::IdentityFailed);
        assert_eq!(queue.code, "duplicate_identity");
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(orch.state(), LifecycleState::Degraded);
    }

    #[test]
    fn command_liveness_timeout_is_bounded_and_fails_closed() {
        let fixture = Fixture::new("command-timeout");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let gate = QueueLivenessTimeoutGate {
            queue_calls: AtomicUsize::new(0),
        };
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &gate,
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );

        let queue = outcome
            .services
            .iter()
            .find(|entry| entry.role == ServiceRole::QueueWorker)
            .expect("queue record");
        assert_eq!(queue.state, ServiceStartState::ReadinessFailed);
        assert_eq!(queue.code, "process_liveness_timeout");
        assert_eq!(
            orch.progress()
                .expect("progress")
                .for_role(ServiceRole::QueueWorker)
                .expect("progress entry")
                .progress,
            crate::orchestration::ServiceProgress::Failed
        );
        assert!(gate.queue_calls.load(Ordering::SeqCst) >= 2);
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
    }

    #[test]
    fn exited_command_process_is_not_retained_or_claimed_running() {
        let fixture = Fixture::new("command-exit");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::with_exited_command(ServiceRole::QueueWorker);
        let mut outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );

        let queue = outcome
            .services
            .iter()
            .find(|entry| entry.role == ServiceRole::QueueWorker)
            .expect("queue record");
        assert_eq!(queue.state, ServiceStartState::ReadinessFailed);
        assert_eq!(queue.code, "process_liveness_timeout");
        assert!(
            outcome.take_commands().is_empty(),
            "an exited child must not enter the supervisor"
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(orch.state(), LifecycleState::Degraded);
    }

    #[test]
    fn laravel_cannot_start_when_mariadb_readiness_fails() {
        let fixture = Fixture::new("mariadb-fail");
        let readiness = ScriptedReadiness::new([
            (
                ServiceRole::MariaDb,
                vec![Readiness::Failed("mock".to_string())],
            ),
            (ServiceRole::Laravel, vec![Readiness::Ready]),
            (ServiceRole::PythonWorker, vec![Readiness::Ready]),
        ]);
        let mut orch = orchestrator(readiness);
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::Failed);
        assert_eq!(launcher.order(), vec![ServiceRole::MariaDb]);
        assert_eq!(outcome.running_count(), 0);
        assert_eq!(orch.state(), LifecycleState::Failed);
    }

    #[test]
    fn worker_cannot_start_when_laravel_readiness_fails() {
        let fixture = Fixture::new("laravel-fail");
        let readiness = ScriptedReadiness::new([
            (ServiceRole::MariaDb, vec![Readiness::Ready]),
            (
                ServiceRole::Laravel,
                vec![Readiness::Failed("mock".to_string())],
            ),
            (ServiceRole::PythonWorker, vec![Readiness::Ready]),
        ]);
        let mut orch = orchestrator(readiness);
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(
            launcher.order(),
            vec![ServiceRole::MariaDb, ServiceRole::Laravel]
        );
        assert_eq!(outcome.running_count(), 1);
        assert_eq!(orch.state(), LifecycleState::Failed);
    }

    #[test]
    fn required_preflight_failure_blocks_only_the_affected_service() {
        let fixture = Fixture::new("preflight");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let eligibility = MockEligibility::blocking(1);
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &eligibility,
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(launcher.order(), vec![ServiceRole::MariaDb]);
        let blocked = outcome
            .services
            .iter()
            .find(|entry| entry.service == "laravel")
            .expect("laravel record");
        assert_eq!(blocked.state, ServiceStartState::Blocked);
        assert!(blocked
            .failed_checks
            .contains(&"mock.required_check".to_string()));
        assert!(!outcome.to_json().contains("token"));
    }

    #[test]
    fn optional_preflight_failure_does_not_block_unrelated_services() {
        let runtime = RuntimePreflight {
            mariadb_items: Vec::new(),
            php_items: Vec::new(),
            python_items: Vec::new(),
        };
        assert!(runtime.service_eligible("mariadb"));
        assert!(runtime.service_eligible("laravel"));
        assert!(runtime.service_eligible("worker"));
        assert!(runtime.failed_checks("worker").is_empty());
        assert!(!runtime.service_eligible("queue-worker"));
        assert!(!runtime.service_eligible("scheduler"));
        assert!(runtime
            .failed_checks("queue-worker")
            .contains(&"php.config".to_string()));
        assert!(runtime
            .failed_checks("scheduler")
            .contains(&"laravel.backend".to_string()));

        let fixture = Fixture::new("optional");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &runtime,
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(
            launcher.order(),
            vec![
                ServiceRole::MariaDb,
                ServiceRole::Laravel,
                ServiceRole::PythonWorker
            ]
        );
        assert_eq!(outcome.services.len(), 4);
        assert_eq!(outcome.services[3].state, ServiceStartState::Blocked);
        assert_eq!(outcome.services[3].code, "preflight_blocked");
        assert!(!outcome.services[3].failed_checks.is_empty());
    }

    #[test]
    fn process_creation_failure_is_reported_with_partial_state() {
        let fixture = Fixture::new("spawn-fail");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::failing(ServiceRole::Laravel, LaunchFailure::SpawnFailed(5));
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(outcome.services[1].code, "process_creation_failed");
        assert_eq!(outcome.services[0].state, ServiceStartState::Running);
        assert_eq!(outcome.running_count(), 1);
    }

    #[test]
    fn immediate_exit_and_identity_mismatches_fail_closed() {
        let cases = [
            (
                VerificationResult::Stale {
                    role: IdentityRole::MariaDbServer,
                },
                "identity_verification_failed",
            ),
            (
                VerificationResult::Mismatched {
                    role: IdentityRole::MariaDbServer,
                },
                "identity_verification_failed",
            ),
            (
                VerificationResult::NotRegistered {
                    role: IdentityRole::MariaDbServer,
                },
                "identity_verification_failed",
            ),
            (
                VerificationResult::Ambiguous {
                    role: IdentityRole::MariaDbServer,
                },
                "identity_verification_failed",
            ),
        ];
        for (verification, expected_code) in cases {
            let fixture = Fixture::new("identity");
            let mut orch = orchestrator(ScriptedReadiness::all_ready());
            let launcher = MockLauncher::new();
            let outcome = run_start_lifecycle(
                &mut orch,
                &launcher,
                &MockGate::with_result(verification),
                &MockEligibility::all(),
                &RecordingAssigner::accepting(),
                &MockQuarantine::default(),
                &NeverCancelled,
                fast_timing(),
                &fixture.layout,
                None,
                &fixture.log_path,
                None,
            );
            assert_eq!(outcome.status, StartStatus::Failed);
            assert_eq!(outcome.services[0].code, expected_code);
            assert_eq!(launcher.order().len(), 1);
        }
    }

    #[test]
    fn readiness_timeout_is_bounded_and_does_not_start_dependents() {
        let fixture = Fixture::new("timeout");
        let mut orch = orchestrator(ScriptedReadiness::pending_forever(ServiceRole::MariaDb));
        let launcher = MockLauncher::new();
        let before = Instant::now();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert!(before.elapsed() < Duration::from_secs(5));
        assert_eq!(outcome.services[0].code, "readiness_timeout");
        assert_eq!(launcher.order(), vec![ServiceRole::MariaDb]);
        assert_eq!(outcome.running_count(), 0);
    }

    #[test]
    fn dependency_loss_during_startup_stops_the_sequence() {
        let fixture = Fixture::new("dep-loss");
        let verified = VerificationResult::Verified {
            role: IdentityRole::MariaDbServer,
            port: 3307,
        };
        let stale = VerificationResult::Stale {
            role: IdentityRole::MariaDbServer,
        };
        // Call order: MariaDB post-launch verify, pre-Laravel dependency
        // recheck (stale), then any later verification stays stale.
        let gate = ScriptedGate::new(vec![verified.clone(), stale.clone()]);
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &gate,
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::PartiallyStarted);
        assert_eq!(launcher.order(), vec![ServiceRole::MariaDb]);
        assert_eq!(outcome.services[1].code, "dependency_unavailable");
        assert_eq!(outcome.running_count(), 1);
        assert_eq!(orch.state(), LifecycleState::Degraded);
    }

    #[test]
    fn duplicate_concurrent_start_requests_are_rejected() {
        let guard = Arc::new(StartGuard::default());
        let mut successes = 0;
        for _ in 0..8 {
            if guard.try_acquire() {
                successes += 1;
            }
        }
        assert_eq!(successes, 1);
        assert!(guard.is_in_progress());
        guard.release();
        assert!(!guard.is_in_progress());
        assert!(guard.try_acquire());
        guard.release();
    }

    #[test]
    fn existing_helper_conflict_is_blocking_and_non_destructive() {
        let name = format!("Local\\ApplyMate.3C5H.Conflict.{}", std::process::id());
        let first = crate::win::acquire_singleton(&name).expect("first helper owns the runtime");
        let second = crate::win::acquire_singleton(&name);
        assert!(second.is_err(), "a second helper must not take ownership");
        // Releasing our own mutex restores availability; nothing is terminated.
        drop(first);
        assert!(crate::win::acquire_singleton(&name).is_ok());
    }

    #[test]
    fn cancellation_keeps_earlier_services_accurate() {
        let fixture = Fixture::new("cancel");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let cancellation = CancelAfter {
            calls: AtomicUsize::new(0),
            cancel_at: 4,
        };
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &cancellation,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_ne!(outcome.status, StartStatus::FullyStarted);
        assert_eq!(launcher.order().len(), 2);
        assert_eq!(outcome.services[0].state, ServiceStartState::Running);
        assert_eq!(orch.state(), LifecycleState::Degraded);
    }

    #[test]
    fn lifecycle_log_fields_are_secret_free() {
        let fields = lifecycle_log_fields(
            "worker",
            "ready",
            "worker_token=mock-secret-value db_probe_password=another-secret",
        );
        assert!(!fields.contains("mock-secret-value"));
        assert!(!fields.contains("another-secret"));
        assert!(fields.contains("service=worker"));
        assert!(fields.contains("[REDACTED]"));
    }

    #[test]
    fn outcome_json_is_bounded_and_identifier_free() {
        let fixture = Fixture::new("json");
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        let json = outcome.to_json();
        assert!(json.len() < crate::protocol::MAX_MESSAGE_BYTES);
        for private in [
            "pid",
            "executable",
            "hash",
            "token",
            "command_line",
            "password",
        ] {
            assert!(!json.contains(private), "json leaked {}", private);
        }
    }

    #[test]
    fn job_assignment_failure_retains_child_and_quarantines_it() {
        let fixture = Fixture::new("job-fail");
        let gate = MockGate::verified();
        let registrations = Arc::clone(&gate.registrations);
        let assigner = RecordingAssigner::failing(JobObjectError::AssignmentFailed(5));
        let quarantine = MockQuarantine::live();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &gate,
            &MockEligibility::all(),
            &assigner,
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::Failed);
        assert_eq!(outcome.services[0].state, ServiceStartState::Quarantined);
        assert_eq!(outcome.services[0].code, "job_object_assignment_failed");
        assert_eq!(outcome.running_count(), 0);
        assert_ne!(outcome.status, StartStatus::FullyStarted);
        assert_eq!(registrations.load(Ordering::SeqCst), 0, "not managed");
        assert_eq!(launcher.order().len(), 1, "no dependent launched");
        assert_eq!(assigner.calls().len(), 1);
        assert_eq!(quarantine.handle_count(), 1, "spawn handle retained");
        assert_eq!(quarantine.record_count(), 1);
        assert_eq!(outcome.quarantine.len(), 1);
        assert_eq!(outcome.quarantine[0].state.as_str(), "unmanaged_child");
        assert!(outcome.to_json().contains("unmanaged_child"));
        assert!(!outcome.to_json().contains("1234"), "no PID in diagnostics");
        assert!(outcome.handles.is_empty(), "not a normal managed handle");
    }

    #[test]
    fn quarantined_live_child_blocks_a_duplicate_launch() {
        let fixture = Fixture::new("dup-quarantine");
        let quarantine = MockQuarantine::live();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let launcher = MockLauncher::new();
        let outcome = run_start_lifecycle(
            &mut orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        // Preload a quarantined record, then start again on the same helper.
        quarantine.quarantine(
            QuarantinedChild {
                service: "mariadb",
                pid: 4321,
                executable_path: PATH.to_string(),
                start_filetime: 134_000_000_000_000_000,
                state: QuarantineState::UnmanagedChild,
                code: "job_object_assignment_failed",
                observed_unix_ms: 1,
            },
            None,
            None,
        );
        let mut second_orch = orchestrator(ScriptedReadiness::all_ready());
        let second = run_start_lifecycle(
            &mut second_orch,
            &launcher,
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::FullyStarted);
        assert_eq!(second.status, StartStatus::Blocked);
        assert_eq!(second.services[0].code, "unmanaged_child_present");
        assert_eq!(launcher.order().len(), 5, "second request launched nothing");
    }

    #[test]
    fn exited_quarantined_child_no_longer_blocks_but_record_is_kept() {
        let fixture = Fixture::new("exited-quarantine");
        let quarantine = MockQuarantine::live();
        quarantine.quarantine(
            QuarantinedChild {
                service: "mariadb",
                pid: 4321,
                executable_path: PATH.to_string(),
                start_filetime: 134_000_000_000_000_000,
                state: QuarantineState::UnmanagedChild,
                code: "job_object_assignment_failed",
                observed_unix_ms: 1,
            },
            None,
            None,
        );
        quarantine.mark_exited();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &RecordingAssigner::accepting(),
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(
            outcome.status,
            StartStatus::PartiallyStarted,
            "old record forbids full success"
        );
        assert_eq!(
            outcome.running_count(),
            5,
            "exited child no longer blocks launch"
        );
        assert_eq!(quarantine.record_count(), 1, "record retained after exit");
    }

    #[test]
    fn identity_capture_failure_quarantines_with_unknown_state() {
        let fixture = Fixture::new("identity-unknown");
        let quarantine = MockQuarantine::live();
        let assigner = RecordingAssigner::accepting();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::without_identity(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &assigner,
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::Failed);
        assert_eq!(outcome.services[0].state, ServiceStartState::Quarantined);
        assert_eq!(outcome.services[0].code, "live_inspection_failed");
        assert_eq!(
            quarantine.handle_count(),
            1,
            "handle retained, not discarded"
        );
        assert_eq!(outcome.quarantine[0].state.as_str(), "identity_unknown");
        assert!(
            assigner.calls().is_empty(),
            "no assignment without identity"
        );
        assert_ne!(outcome.status, StartStatus::FullyStarted);
    }

    #[test]
    fn assignment_failure_never_terminates_or_adopts_the_child() {
        let fixture = Fixture::new("no-terminate");
        let quarantine = MockQuarantine::live();
        let gate = MockGate::verified();
        let registrations = Arc::clone(&gate.registrations);
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &gate,
            &MockEligibility::all(),
            &RecordingAssigner::failing(JobObjectError::AssignmentFailed(5)),
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        // No termination/adoption API is reachable from this path. The only
        // observable actions are one assignment attempt and one quarantine.
        assert_eq!(registrations.load(Ordering::SeqCst), 0);
        assert_eq!(quarantine.handle_count(), 1);
        assert_eq!(quarantine.record_count(), 1);
    }

    #[test]
    fn successful_assignment_is_unchanged_and_not_quarantined() {
        let fixture = Fixture::new("success-unchanged");
        let quarantine = MockQuarantine::live();
        let assigner = RecordingAssigner::accepting();
        let gate = MockGate::verified();
        let registrations = Arc::clone(&gate.registrations);
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &gate,
            &MockEligibility::all(),
            &assigner,
            &quarantine,
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::FullyStarted);
        assert_eq!(assigner.calls().len(), 5);
        assert_eq!(registrations.load(Ordering::SeqCst), 5);
        assert_eq!(quarantine.record_count(), 0);
        assert!(outcome.quarantine.is_empty());
    }

    #[test]
    fn missing_process_handle_fails_closed_without_assignment() {
        let fixture = Fixture::new("no-handle");
        let assigner = RecordingAssigner::accepting();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::without_handle(),
            &MockGate::verified(),
            &MockEligibility::all(),
            &assigner,
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.services[0].code, "invalid_process_handle");
        assert!(assigner.calls().is_empty(), "no handle means no assignment");
        assert_eq!(outcome.running_count(), 0);
    }

    #[test]
    fn identity_verification_remains_mandatory_after_successful_assignment() {
        let fixture = Fixture::new("identity-after-job");
        let assigner = RecordingAssigner::accepting();
        let gate = MockGate::with_result(VerificationResult::Stale {
            role: IdentityRole::MariaDbServer,
        });
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &gate,
            &MockEligibility::all(),
            &assigner,
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(assigner.calls().len(), 1, "assignment happened first");
        assert_eq!(outcome.services[0].state, ServiceStartState::IdentityFailed);
        assert_eq!(outcome.services[0].code, "identity_verification_failed");
        assert_ne!(outcome.status, StartStatus::FullyStarted);
    }

    #[test]
    fn transient_identity_verification_is_retried_before_failing() {
        let fixture = Fixture::new("identity-retry");
        let gate = ScriptedGate::new(vec![
            VerificationResult::Stale {
                role: IdentityRole::MariaDbServer,
            },
            VerificationResult::Verified {
                role: IdentityRole::MariaDbServer,
                port: 3307,
            },
        ]);
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &gate,
            &MockEligibility {
                eligible: [true, false, false, false, false],
                checks: Vec::new(),
            },
            &RecordingAssigner::accepting(),
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(
            outcome.services[0].state,
            ServiceStartState::Running,
            "outcome={}",
            outcome.to_json()
        );
        assert_ne!(outcome.services[0].code, "identity_verification_failed");
    }

    #[test]
    fn blocked_service_is_never_assigned() {
        let fixture = Fixture::new("blocked-no-job");
        let assigner = RecordingAssigner::accepting();
        let mut orch = orchestrator(ScriptedReadiness::all_ready());
        let outcome = run_start_lifecycle(
            &mut orch,
            &MockLauncher::new(),
            &MockGate::verified(),
            &MockEligibility::blocking(0),
            &assigner,
            &MockQuarantine::default(),
            &NeverCancelled,
            fast_timing(),
            &fixture.layout,
            None,
            &fixture.log_path,
            None,
        );
        assert_eq!(outcome.status, StartStatus::Blocked);
        assert!(assigner.calls().is_empty());
    }

    #[test]
    fn build_command_applies_only_validated_environment_entries() {
        use crate::service_spec::EnvVar;

        let hash = "ab".repeat(32);
        let spec = ServiceSpec {
            kind: ServiceKind::Laravel,
            role: ServiceRole::Laravel,
            executable: std::env::current_exe().expect("current exe"),
            working_directory: std::env::temp_dir(),
            arguments: vec!["--probe".to_string()],
            environment: vec![EnvVar::new("APPLYMATE_RUNTIME_CONTROL_HASH", hash.as_str())
                .expect("non-secret env")],
            expected_port: 8080,
            bind_address: "127.0.0.1".parse().expect("loopback"),
        };

        let command = build_command(&spec).expect("command");
        let applied: Vec<(String, Option<String>)> = command
            .get_envs()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect();

        assert_eq!(applied.len(), 1, "only the validated entry is added");
        assert_eq!(applied[0].0, "APPLYMATE_RUNTIME_CONTROL_HASH");
        assert_eq!(applied[0].1.as_deref(), Some(hash.as_str()));
        assert_eq!(command.get_args().count(), 1);
    }

    #[test]
    fn build_command_rejects_relative_executable_before_spawning() {
        let spec = ServiceSpec {
            kind: ServiceKind::Laravel,
            role: ServiceRole::Laravel,
            executable: std::path::PathBuf::from("php.exe"),
            working_directory: std::env::temp_dir(),
            arguments: Vec::new(),
            environment: Vec::new(),
            expected_port: 8080,
            bind_address: "127.0.0.1".parse().expect("loopback"),
        };

        assert_eq!(
            build_command(&spec).expect_err("relative executable"),
            LaunchFailure::InvalidSpec("executable_not_absolute")
        );
    }
}
