//! Stage 3C-5J: controlled Stop orchestration (no forced termination).
//!
//! Reverse dependency order: Scheduler → Queue Worker → Worker → Laravel →
//! MariaDB. Every step re-checks process identity, activity evidence and
//! quarantine containment. Incomplete or uncertain shutdown transitions the
//! canonical lifecycle `Stopping → Degraded` and reports `STOP_PENDING` or
//! `STOP_BLOCKED`. The core shutdown never adopts or removes quarantine records;
//! command children are stopped separately by Runtime Manager's command
//! supervision lane after identity reverification.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::activity::{ActivitySnapshot, ActivitySource};
use crate::command_supervision::CommandStatus;
use crate::db_shutdown::{DbShutdownConfig, DbShutdownTransport, IsolationContext};
use crate::identity::ServiceRole as IdentityRole;
use crate::lifecycle::LifecycleState;
use crate::logging;
use crate::orchestration::{Orchestrator, StartupReadiness};
use crate::port_alloc::{PortInspector, ServiceRole};
use crate::process_registry::{RegistrationState, VerificationResult};
use crate::quarantine::{QuarantineSink, QuarantineSnapshot};
use crate::start_lifecycle::IdentityGate;
use crate::startup_plan::STARTUP_ROLE_ORDER;

/// Approved timeouts and bounded polling (typed constants).
pub const WORKER_DRAIN_TIMEOUT_MS: u64 = 300_000;
pub const LARAVEL_DRAIN_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_STOP_POLL_MS: u64 = 500;
pub const DEFAULT_EXIT_VERIFY_MS: u64 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopStatus {
    Ok,
    Blocked,
    Pending,
    Failed,
    Cancelled,
}

impl StopStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "stop_ok",
            Self::Blocked => "stop_blocked",
            Self::Pending => "stop_pending",
            Self::Failed => "stop_failed",
            Self::Cancelled => "stop_cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceStopState {
    NotStarted,
    Draining,
    Stopping,
    Stopped,
    Blocked,
    Pending,
}

impl ServiceStopState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::Draining => "draining",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Blocked => "blocked",
            Self::Pending => "pending",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceStopRecord {
    pub service: &'static str,
    pub role: ServiceRole,
    pub state: ServiceStopState,
    pub code: &'static str,
}

#[derive(Debug, Clone)]
pub struct StopOutcome {
    pub status: StopStatus,
    pub lifecycle: LifecycleState,
    pub services: Vec<ServiceStopRecord>,
    /// Command-process stop records. Populated by Runtime Manager's command
    /// supervision lane before the core reverse-order shutdown begins.
    pub commands: Vec<CommandStatus>,
    pub reasons: Vec<&'static str>,
    /// Identifier-free retained quarantine states. Non-empty forbids full stop.
    pub quarantine: Vec<QuarantineSnapshot>,
}

impl StopOutcome {
    pub fn new(lifecycle: LifecycleState) -> Self {
        Self {
            status: StopStatus::Failed,
            lifecycle,
            services: Vec::new(),
            commands: Vec::new(),
            reasons: Vec::new(),
            quarantine: Vec::new(),
        }
    }

    fn record(
        &mut self,
        service: &'static str,
        index: usize,
        state: ServiceStopState,
        code: &'static str,
    ) {
        self.services.push(ServiceStopRecord {
            service,
            role: STARTUP_ROLE_ORDER[index],
            state,
            code,
        });
    }

    /// Authoritative full-stop flag. True only for a successful operation with
    /// every service independently confirmed stopped and no live quarantine.
    pub fn all_stopped(&self) -> bool {
        self.status == StopStatus::Ok
            && self.quarantine.is_empty()
            && self.services.len() == 3
            && self
                .services
                .iter()
                .all(|entry| entry.state == ServiceStopState::Stopped)
            && (self.commands.is_empty()
                || self.commands.iter().all(|entry| {
                    entry.state == crate::command_supervision::CommandRuntimeState::Stopped
                }))
    }

    pub fn to_json(&self) -> String {
        let services: Vec<String> = self
            .services
            .iter()
            .map(|entry| {
                format!(
                    "{{\"service\":\"{}\",\"role\":\"{}\",\"state\":\"{}\",\"code\":\"{}\"}}",
                    entry.service,
                    entry.role.as_str(),
                    entry.state.as_str(),
                    entry.code
                )
            })
            .collect();
        let commands: Vec<String> = self.commands.iter().map(CommandStatus::to_json).collect();
        let reasons: Vec<String> = self
            .reasons
            .iter()
            .map(|reason| format!("\"{}\"", reason))
            .collect();
        format!(
            "{{\"status\":\"{}\",\"lifecycle\":\"{}\",\"all_stopped\":{},\"services\":[{}],\"commands\":[{}],\"reasons\":[{}]}}",
            self.status.as_str(),
            self.lifecycle.as_str(),
            self.all_stopped(),
            services.join(","),
            commands.join(","),
            reasons.join(",")
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopTiming {
    pub worker_timeout_ms: u64,
    pub laravel_timeout_ms: u64,
    pub poll_ms: u64,
    pub exit_verify_ms: u64,
}

impl Default for StopTiming {
    fn default() -> Self {
        Self {
            worker_timeout_ms: WORKER_DRAIN_TIMEOUT_MS,
            laravel_timeout_ms: LARAVEL_DRAIN_TIMEOUT_MS,
            poll_ms: DEFAULT_STOP_POLL_MS,
            exit_verify_ms: DEFAULT_EXIT_VERIFY_MS,
        }
    }
}

impl StopTiming {
    fn validate(self) -> bool {
        self.worker_timeout_ms > 0
            && self.laravel_timeout_ms > 0
            && self.poll_ms > 0
            && self.exit_verify_ms > 0
            && self.poll_ms <= self.worker_timeout_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlState {
    Accepting,
    Draining,
    Drained,
    ExitRequested,
    Unknown,
}

impl ControlState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepting => "accepting",
            Self::Draining => "draining",
            Self::Drained => "drained",
            Self::ExitRequested => "exit_requested",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlError {
    Unauthorized,
    Unavailable,
    InvalidState,
}

impl ControlError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unauthorized => "control_unauthorized",
            Self::Unavailable => "control_unavailable",
            Self::InvalidState => "control_invalid_state",
        }
    }
}

pub trait WorkerControl {
    fn drain(&self) -> Result<ControlState, ControlError>;
    fn status(&self) -> Result<ControlState, ControlError>;
    fn request_exit(&self) -> Result<(), ControlError>;
}

pub trait LaravelControl {
    fn enter_drain(&self) -> Result<ControlState, ControlError>;
    fn status(&self) -> Result<ControlState, ControlError>;
    fn request_exit(&self) -> Result<(), ControlError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopCancellation {
    None,
    Requested,
}

pub trait StopObserver {
    fn cancelled(&self) -> StopCancellation {
        StopCancellation::None
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoStopObserver;

impl StopObserver for NoStopObserver {}

fn identity_role(role: ServiceRole) -> IdentityRole {
    match role {
        ServiceRole::MariaDb => IdentityRole::MariaDbServer,
        ServiceRole::Laravel => IdentityRole::LaravelListener,
        ServiceRole::PythonWorker => IdentityRole::PythonWorker,
        ServiceRole::QueueWorker => IdentityRole::LaravelQueue,
        ServiceRole::Scheduler => IdentityRole::LaravelScheduler,
    }
}

fn log_event(
    log_path: &Path,
    level: &str,
    event: &str,
    service: &str,
    transition: &str,
    code: &str,
) {
    let fields = format!(
        "service={} transition={} code={}",
        service.replace(['\n', '\r'], " "),
        transition.replace(['\n', '\r'], " "),
        code.replace(['\n', '\r'], " ")
    );
    logging::log(log_path, level, event, &logging::redact(&fields));
}

fn verified<G: IdentityGate + ?Sized>(gate: &G, role: ServiceRole) -> bool {
    gate.verify(identity_role(role)).is_verified()
}

/// Returns true only when the helper's own registry and a fresh verification
/// both prove that this role was never launched by this helper. This is
/// lifecycle/process-identity evidence, not an activity observation; endpoint
/// loss alone can never select a role.
fn known_never_launched<G: IdentityGate + ?Sized>(gate: &G, role: ServiceRole) -> bool {
    let identity_role = identity_role(role);
    gate.registration_state(identity_role.clone()) == RegistrationState::Unknown
        && matches!(
            gate.verify(identity_role),
            VerificationResult::NotRegistered { .. }
        )
}

/// Roles that can be excluded from the initial activity gate because their
/// never-launched state is positively established by identity evidence.
pub fn never_launched_roles<G: IdentityGate + ?Sized>(gate: &G) -> Vec<ServiceRole> {
    [
        ServiceRole::PythonWorker,
        ServiceRole::Laravel,
        ServiceRole::MariaDb,
        ServiceRole::QueueWorker,
        ServiceRole::Scheduler,
    ]
    .into_iter()
    .filter(|role| known_never_launched(gate, *role))
    .collect()
}

fn wait_for_exit<G: IdentityGate + ?Sized>(
    gate: &G,
    role: ServiceRole,
    timeout_ms: u64,
    poll_ms: u64,
) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if !verified(gate, role) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(poll_ms));
    }
}

fn finish_incomplete<I: PortInspector, A: StartupReadiness>(
    orchestrator: &mut Orchestrator<I, A>,
    outcome: &mut StopOutcome,
    log_path: &Path,
    reason: &'static str,
) {
    let _ = orchestrator.transition_for_lifecycle(LifecycleState::Degraded);
    outcome.lifecycle = orchestrator.state();
    if !outcome.reasons.contains(&reason) {
        outcome.reasons.push(reason);
    }
    if outcome.status != StopStatus::Blocked {
        outcome.status = StopStatus::Pending;
    }
    log_event(log_path, "WARN", "stop_pending", "all", "degraded", reason);
}

/// Revalidates activity at a shutdown boundary. A new lease/request or an
/// unverifiable source blocks the next unsafe step and degrades the outcome.
fn recheck_activity<I: PortInspector, A: StartupReadiness, S: ActivitySource + ?Sized>(
    activity: &S,
    orchestrator: &mut Orchestrator<I, A>,
    outcome: &mut StopOutcome,
    log_path: &Path,
    boundary: &'static str,
    verified_stopped: &[ServiceRole],
    lifecycle_excluded: &[ServiceRole],
) -> bool {
    // Combine two different kinds of evidence without conflating them:
    // independently verified exits and positively established never-launched
    // roles. Both are process/lifecycle evidence, never inferred idle activity.
    let mut excluded = verified_stopped.to_vec();
    for role in lifecycle_excluded {
        if !excluded.contains(role) {
            excluded.push(*role);
        }
    }
    let snapshot = match activity.observe_excluding(&excluded) {
        Ok(values) => ActivitySnapshot {
            observations: values,
        },
        Err(error) => {
            finish_incomplete(orchestrator, outcome, log_path, error.code());
            return false;
        }
    };
    if snapshot.is_clear() {
        return true;
    }
    for reason in snapshot.reason_codes() {
        if !outcome.reasons.contains(&reason) {
            outcome.reasons.push(reason);
        }
    }
    finish_incomplete(orchestrator, outcome, log_path, "activity_at_boundary");
    log_event(
        log_path,
        "WARN",
        "stop_activity_recheck_failed",
        "all",
        boundary,
        "activity_not_clear",
    );
    false
}

/// Runs one Stop request. The caller must hold the shared operation guard.
pub fn run_stop_lifecycle<I, A, G, W, L, S, Q, D, O>(
    orchestrator: &mut Orchestrator<I, A>,
    gate: &G,
    verified_commands: &[ServiceRole],
    worker: &W,
    laravel: &L,
    activity: &S,
    quarantine: &Q,
    shutdown: &D,
    isolation: &IsolationContext<'_>,
    shutdown_config: &DbShutdownConfig,
    observer: &O,
    timing: StopTiming,
    log_path: &Path,
) -> StopOutcome
where
    I: PortInspector,
    A: StartupReadiness,
    G: IdentityGate + ?Sized,
    W: WorkerControl + ?Sized,
    L: LaravelControl + ?Sized,
    S: ActivitySource + ?Sized,
    Q: QuarantineSink + ?Sized,
    D: DbShutdownTransport + ?Sized,
    O: StopObserver + ?Sized,
{
    let mut outcome = StopOutcome::new(orchestrator.state());
    // Roles whose exit has been independently verified. Command-lane exits are
    // established by the supervisor before this core reverse-order shutdown
    // begins; core-service exits are added as each identity is re-verified.
    // A caller claim alone is insufficient: the command role must also be
    // positively absent according to a fresh identity verification.
    let mut verified_stopped: Vec<ServiceRole> = verified_commands
        .iter()
        .copied()
        .filter(|role| matches!(role, ServiceRole::QueueWorker | ServiceRole::Scheduler))
        .filter(|role| {
            matches!(
                gate.verify(identity_role(*role)),
                VerificationResult::Stale { .. }
            )
        })
        .collect();
    log_event(
        log_path,
        "INFO",
        "stop_requested",
        "all",
        "requested",
        "operation=stop",
    );
    if !timing.validate() {
        outcome.status = StopStatus::Failed;
        outcome.reasons.push("invalid_timing");
        return outcome;
    }
    if !matches!(
        orchestrator.state(),
        LifecycleState::Ready | LifecycleState::Degraded | LifecycleState::Failed
    ) {
        outcome.status = StopStatus::Blocked;
        outcome.reasons.push("invalid_lifecycle_state");
        return outcome;
    }

    // Quarantined children are never terminated or adopted. A live one blocks
    // any Stop whose outcome cannot be guaranteed safe.
    if quarantine.has_live_any() {
        outcome.status = StopStatus::Blocked;
        outcome.reasons.push("unmanaged_child_present");
        log_event(
            log_path,
            "WARN",
            "stop_blocked",
            "all",
            "blocked",
            "unmanaged_child_present",
        );
        return outcome;
    }

    // D-07: health endpoints alone are never sufficient authorization. The
    // one correction here is to stop demanding an endpoint observation from a
    // service that this helper positively knows it never launched (for example
    // the Worker after a Laravel readiness failure). Every other role still
    // needs a fresh successful activity observation, so the gate stays closed
    // on any unknown source.
    let never_launched = never_launched_roles(gate);
    if !never_launched.is_empty() {
        let roles: Vec<&'static str> = never_launched.iter().map(|role| role.as_str()).collect();
        log_event(
            log_path,
            "INFO",
            "activity_exclusion",
            "all",
            "known_never_launched",
            &roles.join(","),
        );
    }
    let mut initial_excluded = never_launched.clone();
    for role in &verified_stopped {
        if !initial_excluded.contains(role) {
            initial_excluded.push(*role);
        }
    }
    let observations = match activity.observe_excluding(&initial_excluded) {
        Ok(values) => ActivitySnapshot {
            observations: values,
        },
        Err(error) => {
            outcome.status = StopStatus::Blocked;
            outcome.reasons.push(error.code());
            log_event(
                log_path,
                "WARN",
                "stop_blocked",
                "all",
                "blocked",
                error.code(),
            );
            return outcome;
        }
    };
    if !observations.is_clear() {
        outcome.status = StopStatus::Blocked;
        for reason in observations.reason_codes() {
            outcome.reasons.push(reason);
        }
        log_event(
            log_path,
            "WARN",
            "stop_blocked",
            "all",
            "blocked",
            "activity_not_clear",
        );
        return outcome;
    }

    let _ = orchestrator.transition_for_lifecycle(LifecycleState::Stopping);

    // --- 1. Worker drain -------------------------------------------------
    if !recheck_activity(
        activity,
        orchestrator,
        &mut outcome,
        log_path,
        "before_worker_drain",
        &[],
        &never_launched,
    ) {
        return outcome;
    }
    outcome.record("worker", 2, ServiceStopState::NotStarted, "pending");
    if observer.cancelled() == StopCancellation::Requested {
        outcome.status = StopStatus::Cancelled;
        outcome.reasons.push("client_disconnected");
        let _ = orchestrator.transition_for_lifecycle(LifecycleState::Degraded);
        outcome.lifecycle = orchestrator.state();
        return outcome;
    }
    if never_launched.contains(&ServiceRole::PythonWorker) {
        outcome.services[0].state = ServiceStopState::Stopped;
        outcome.services[0].code = "never_launched";
        verified_stopped.push(ServiceRole::PythonWorker);
        log_event(
            log_path,
            "INFO",
            "service_stop_skipped",
            "worker",
            "never_launched",
            "identity_evidence",
        );
    } else {
        if !verified(gate, ServiceRole::PythonWorker) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "worker_identity_uncertain",
            );
            outcome.services[0].state = ServiceStopState::Pending;
            return outcome;
        }
        outcome.services[0].state = ServiceStopState::Draining;
        log_event(
            log_path,
            "INFO",
            "service_drain_requested",
            "worker",
            "draining",
            "ok",
        );
        match worker.drain() {
            Ok(_) => {}
            Err(error) => {
                finish_incomplete(orchestrator, &mut outcome, log_path, error.code());
                outcome.services[0].state = ServiceStopState::Pending;
                return outcome;
            }
        }
        let deadline = Instant::now() + Duration::from_millis(timing.worker_timeout_ms);
        #[allow(unused_assignments)]
        let mut worker_drained = false;
        loop {
            if observer.cancelled() == StopCancellation::Requested {
                outcome.status = StopStatus::Cancelled;
                outcome.reasons.push("client_disconnected");
                let _ = orchestrator.transition_for_lifecycle(LifecycleState::Degraded);
                outcome.lifecycle = orchestrator.state();
                return outcome;
            }
            if !verified(gate, ServiceRole::PythonWorker) {
                finish_incomplete(
                    orchestrator,
                    &mut outcome,
                    log_path,
                    "worker_identity_uncertain",
                );
                outcome.services[0].state = ServiceStopState::Pending;
                return outcome;
            }
            match worker.status() {
                Ok(ControlState::Drained) => {
                    worker_drained = true;
                    break;
                }
                Ok(
                    ControlState::Draining | ControlState::Accepting | ControlState::ExitRequested,
                ) => {}
                Ok(ControlState::Unknown) | Err(_) => {
                    finish_incomplete(orchestrator, &mut outcome, log_path, "worker_state_unknown");
                    outcome.services[0].state = ServiceStopState::Pending;
                    return outcome;
                }
            }
            if Instant::now() >= deadline {
                finish_incomplete(orchestrator, &mut outcome, log_path, "worker_drain_timeout");
                outcome.services[0].state = ServiceStopState::Pending;
                return outcome;
            }
            thread::sleep(Duration::from_millis(timing.poll_ms));
        }
        if !worker_drained {
            return outcome;
        }
        if worker.request_exit().is_err() {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "worker_exit_request_failed",
            );
            outcome.services[0].state = ServiceStopState::Pending;
            return outcome;
        }
        outcome.services[0].state = ServiceStopState::Stopping;
        if !wait_for_exit(
            gate,
            ServiceRole::PythonWorker,
            timing.exit_verify_ms,
            timing.poll_ms,
        ) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "worker_exit_unverified",
            );
            outcome.services[0].state = ServiceStopState::Pending;
            return outcome;
        }
        log_event(
            log_path,
            "INFO",
            "service_stopped",
            "worker",
            "stopped",
            "ok",
        );
        verified_stopped.push(ServiceRole::PythonWorker);
        outcome.services[0].state = ServiceStopState::Stopped;
        outcome.services[0].code = "stopped";
        let _ = orchestrator.transition_for_lifecycle(LifecycleState::Stopping);
    }
    if !recheck_activity(
        activity,
        orchestrator,
        &mut outcome,
        log_path,
        "before_laravel_drain",
        &verified_stopped,
        &never_launched,
    ) {
        return outcome;
    }
    if !verified_stopped.contains(&ServiceRole::PythonWorker) {
        finish_incomplete(
            orchestrator,
            &mut outcome,
            log_path,
            "worker_exit_unverified",
        );
        return outcome;
    }
    outcome.record("laravel", 1, ServiceStopState::NotStarted, "pending");
    if never_launched.contains(&ServiceRole::Laravel) {
        outcome.services[1].state = ServiceStopState::Stopped;
        outcome.services[1].code = "never_launched";
        verified_stopped.push(ServiceRole::Laravel);
        log_event(
            log_path,
            "INFO",
            "service_stop_skipped",
            "laravel",
            "never_launched",
            "identity_evidence",
        );
    } else {
        if !verified(gate, ServiceRole::Laravel) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "laravel_identity_uncertain",
            );
            outcome.services[1].state = ServiceStopState::Pending;
            return outcome;
        }
        outcome.services[1].state = ServiceStopState::Draining;
        if laravel.enter_drain().is_err() {
            finish_incomplete(orchestrator, &mut outcome, log_path, "laravel_drain_failed");
            outcome.services[1].state = ServiceStopState::Pending;
            return outcome;
        }
        let deadline = Instant::now() + Duration::from_millis(timing.laravel_timeout_ms);
        loop {
            if !verified(gate, ServiceRole::Laravel) {
                finish_incomplete(
                    orchestrator,
                    &mut outcome,
                    log_path,
                    "laravel_identity_uncertain",
                );
                outcome.services[1].state = ServiceStopState::Pending;
                return outcome;
            }
            match laravel.status() {
                Ok(ControlState::Drained) => break,
                Ok(
                    ControlState::Draining | ControlState::Accepting | ControlState::ExitRequested,
                ) => {}
                Ok(ControlState::Unknown) | Err(_) => {
                    finish_incomplete(
                        orchestrator,
                        &mut outcome,
                        log_path,
                        "laravel_state_unknown",
                    );
                    outcome.services[1].state = ServiceStopState::Pending;
                    return outcome;
                }
            }
            if Instant::now() >= deadline {
                finish_incomplete(
                    orchestrator,
                    &mut outcome,
                    log_path,
                    "laravel_drain_timeout",
                );
                outcome.services[1].state = ServiceStopState::Pending;
                return outcome;
            }
            thread::sleep(Duration::from_millis(timing.poll_ms));
        }
        if laravel.request_exit().is_err() {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "laravel_exit_request_failed",
            );
            outcome.services[1].state = ServiceStopState::Pending;
            return outcome;
        }
        outcome.services[1].state = ServiceStopState::Stopping;
        if !wait_for_exit(
            gate,
            ServiceRole::Laravel,
            timing.exit_verify_ms,
            timing.poll_ms,
        ) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "laravel_exit_unverified",
            );
            outcome.services[1].state = ServiceStopState::Pending;
            return outcome;
        }
        verified_stopped.push(ServiceRole::Laravel);
        outcome.services[1].state = ServiceStopState::Stopped;
        outcome.services[1].code = "stopped";
        log_event(
            log_path,
            "INFO",
            "service_stopped",
            "laravel",
            "stopped",
            "ok",
        );
    }
    // --- 3. MariaDB shutdown ---------------------------------------------
    if !recheck_activity(
        activity,
        orchestrator,
        &mut outcome,
        log_path,
        "before_mariadb_shutdown",
        &verified_stopped,
        &never_launched,
    ) {
        return outcome;
    }
    if !verified_stopped.contains(&ServiceRole::PythonWorker)
        || !verified_stopped.contains(&ServiceRole::Laravel)
    {
        finish_incomplete(
            orchestrator,
            &mut outcome,
            log_path,
            "dependency_exit_unverified",
        );
        return outcome;
    }
    outcome.record("mariadb", 0, ServiceStopState::NotStarted, "pending");
    if never_launched.contains(&ServiceRole::MariaDb) {
        outcome.services[2].state = ServiceStopState::Stopped;
        outcome.services[2].code = "never_launched";
        verified_stopped.push(ServiceRole::MariaDb);
        log_event(
            log_path,
            "INFO",
            "service_stop_skipped",
            "mariadb",
            "never_launched",
            "identity_evidence",
        );
    } else {
        if !verified(gate, ServiceRole::MariaDb) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "mariadb_identity_uncertain",
            );
            outcome.services[2].state = ServiceStopState::Pending;
            return outcome;
        }
        if crate::db_shutdown::SystemIsolationVerifier::verify(isolation).is_err() {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "mariadb_isolation_failed",
            );
            outcome.services[2].state = ServiceStopState::Blocked;
            return outcome;
        }
        outcome.services[2].state = ServiceStopState::Stopping;
        if shutdown.shutdown(shutdown_config).is_err() {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "mariadb_shutdown_failed",
            );
            outcome.services[2].state = ServiceStopState::Pending;
            return outcome;
        }
        if !wait_for_exit(
            gate,
            ServiceRole::MariaDb,
            timing.exit_verify_ms,
            timing.poll_ms,
        ) {
            finish_incomplete(
                orchestrator,
                &mut outcome,
                log_path,
                "mariadb_exit_unverified",
            );
            outcome.services[2].state = ServiceStopState::Pending;
            return outcome;
        }
        verified_stopped.push(ServiceRole::MariaDb);
        outcome.services[2].state = ServiceStopState::Stopped;
        outcome.services[2].code = "stopped";
        if !recheck_activity(
            activity,
            orchestrator,
            &mut outcome,
            log_path,
            "before_stop_ok",
            &verified_stopped,
            &never_launched,
        ) {
            // MariaDB was already shut down; report honestly as partial/degraded.
            return outcome;
        }
    }
    if never_launched.contains(&ServiceRole::MariaDb)
        && !recheck_activity(
            activity,
            orchestrator,
            &mut outcome,
            log_path,
            "before_stop_ok",
            &verified_stopped,
            &never_launched,
        )
    {
        return outcome;
    }
    outcome.quarantine = quarantine.snapshot();
    let all_service_states_stopped = outcome.services.len() == 3
        && outcome
            .services
            .iter()
            .all(|entry| entry.state == ServiceStopState::Stopped);
    let all_core_roles_verified = [
        ServiceRole::PythonWorker,
        ServiceRole::Laravel,
        ServiceRole::MariaDb,
    ]
    .iter()
    .all(|role| verified_stopped.contains(role));
    if !all_core_roles_verified || !all_service_states_stopped || quarantine.has_live_any() {
        finish_incomplete(
            orchestrator,
            &mut outcome,
            log_path,
            "final_exit_or_quarantine_unresolved",
        );
        return outcome;
    }
    // Release the startup plan/port reservations so the same helper process
    // can accept a clean next start. Services are already stopped and verified.
    if let Err(error) = orchestrator.retry_cleanup() {
        outcome.reasons.push("plan_release_failed");
        log_event(
            log_path,
            "WARN",
            "stop_pending",
            "all",
            "plan_release_failed",
            &format!("{error:?}"),
        );
        outcome.lifecycle = orchestrator.state();
        outcome.status = StopStatus::Pending;
        return outcome;
    }
    // Clear process-registry registrations for cleanly stopped roles so the
    // same helper process can register fresh identities on next start.
    for identity_role in [
        IdentityRole::PythonWorker,
        IdentityRole::LaravelListener,
        IdentityRole::MariaDbServer,
        IdentityRole::LaravelQueue,
        IdentityRole::LaravelScheduler,
    ] {
        if let Some(identity) = gate.registered_identity(identity_role) {
            if let Err(error) = gate.remove(identity) {
                outcome.reasons.push("registration_release_failed");
                log_event(
                    log_path,
                    "WARN",
                    "stop_pending",
                    "all",
                    "registration_release_failed",
                    &format!("{error:?}"),
                );
                outcome.lifecycle = orchestrator.state();
                outcome.status = StopStatus::Pending;
                return outcome;
            }
        }
    }
    if orchestrator.state() != LifecycleState::Stopped {
        let _ = orchestrator.transition_for_lifecycle(LifecycleState::Stopped);
    }
    outcome.lifecycle = orchestrator.state();
    outcome.status = StopStatus::Ok;
    log_event(
        log_path,
        "INFO",
        "startup_completed",
        "all",
        "stopped",
        "ok",
    );
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{ActivityObservation, ActivityState};
    use crate::identity::{ProcessIdentity, ServiceRole as IdentityRole};
    use crate::orchestration::Readiness;
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::VerificationResult;
    use crate::quarantine::QuarantineSnapshot;
    use crate::startup_plan::PlanManager;
    use std::path::PathBuf;
    use std::process::Child;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[derive(Default)]
    struct FreePorts;
    impl PortInspector for FreePorts {
        fn listeners(&self, _port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(Vec::new())
        }
    }

    struct Ready;
    impl StartupReadiness for Ready {
        fn probe(&self, _role: ServiceRole, _port: u16) -> Readiness {
            Readiness::Ready
        }
    }

    struct Gate {
        worker_running: bool,
        laravel_running: bool,
        mariadb_running: bool,
    }
    impl IdentityGate for Gate {
        fn register(
            &self,
            _identity: ProcessIdentity,
        ) -> Result<(), crate::process_registry::RegistrationError> {
            Ok(())
        }
        fn verify(&self, role: IdentityRole) -> VerificationResult {
            let running = match role {
                IdentityRole::PythonWorker => self.worker_running,
                IdentityRole::LaravelListener => self.laravel_running,
                IdentityRole::MariaDbServer => self.mariadb_running,
                _ => false,
            };
            if running {
                VerificationResult::Verified { role, port: 3307 }
            } else {
                VerificationResult::Stale { role }
            }
        }
    }

    struct ScriptedWorker {
        states: std::sync::Mutex<Vec<ControlState>>,
        exit_error: bool,
    }
    impl WorkerControl for ScriptedWorker {
        fn drain(&self) -> Result<ControlState, ControlError> {
            Ok(ControlState::Draining)
        }
        fn status(&self) -> Result<ControlState, ControlError> {
            let mut states = self.states.lock().expect("states");
            if states.len() > 1 {
                Ok(states.remove(0))
            } else {
                Ok(states[0])
            }
        }
        fn request_exit(&self) -> Result<(), ControlError> {
            if self.exit_error {
                Err(ControlError::InvalidState)
            } else {
                Ok(())
            }
        }
    }

    struct ScriptedLaravel {
        states: std::sync::Mutex<Vec<ControlState>>,
    }
    impl LaravelControl for ScriptedLaravel {
        fn enter_drain(&self) -> Result<ControlState, ControlError> {
            Ok(ControlState::Draining)
        }
        fn status(&self) -> Result<ControlState, ControlError> {
            let mut states = self.states.lock().expect("states");
            if states.len() > 1 {
                Ok(states.remove(0))
            } else {
                Ok(states[0])
            }
        }
        fn request_exit(&self) -> Result<(), ControlError> {
            Ok(())
        }
    }

    struct Sources(Vec<ActivityObservation>);
    impl ActivitySource for Sources {
        fn observe(&self) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            Ok(self.0.clone())
        }
    }

    struct ScriptedActivity {
        responses: std::sync::Mutex<
            std::collections::VecDeque<
                Result<Vec<ActivityObservation>, crate::activity::ActivityError>,
            >,
        >,
    }

    impl ActivitySource for ScriptedActivity {
        fn observe(&self) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            let mut responses = self.responses.lock().expect("responses");
            if responses.len() > 1 {
                responses.pop_front().expect("response")
            } else {
                responses.front().cloned().expect("response")
            }
        }
    }

    fn active_dashboard() -> Vec<ActivityObservation> {
        vec![ActivityObservation {
            source: "dashboard",
            state: ActivityState::Known,
            active_requests: 0,
            dashboard_leases: 1,
            worker_in_flight: 0,
            ..ActivityObservation::known("dashboard")
        }]
    }

    /// Simulates control endpoints that disappear after their process exits.
    /// The initial full observation succeeds; any later full observation fails.
    /// Excluding an independently verified stopped service yields an observations
    /// set that no longer requires that service's endpoint.
    struct EndpointAwareActivity {
        calls: Arc<AtomicUsize>,
    }

    impl EndpointAwareActivity {
        fn new() -> Self {
            Self {
                calls: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl ActivitySource for EndpointAwareActivity {
        fn observe(&self) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            let index = self.calls.fetch_add(1, Ordering::SeqCst);
            if index == 0 {
                Ok(activity().0)
            } else {
                // Both service endpoints are gone after their verified exits.
                Err(crate::activity::ActivityError::Unknown)
            }
        }

        fn observe_excluding(
            &self,
            _verified_stopped: &[ServiceRole],
        ) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            // Both sources remain present in the snapshot. A verified stopped
            // service contributes Known/zero without any HTTP query; a running
            // service would still be queried by the production adapter.
            Ok(vec![
                ActivityObservation {
                    source: "laravel",
                    state: ActivityState::Known,
                    active_requests: 0,
                    dashboard_leases: 0,
                    worker_in_flight: 0,
                    ..ActivityObservation::known("laravel")
                },
                ActivityObservation {
                    source: "worker",
                    state: ActivityState::Known,
                    active_requests: 0,
                    dashboard_leases: 0,
                    worker_in_flight: 0,
                    ..ActivityObservation::known("worker")
                },
            ])
        }
    }

    /// R11 lifecycle-evidence gate. Only the `NeverLaunchedWorker` mode proves
    /// that the helper never registered the Worker; `RegisteredStaleWorker`
    /// models a dead endpoint whose process registration still exists.
    enum EvidenceMode {
        NeverLaunchedWorker,
        RegisteredStaleWorker,
    }

    struct LifecycleEvidenceGate {
        mode: EvidenceMode,
    }

    impl LifecycleEvidenceGate {
        fn never_launched_worker() -> Self {
            Self {
                mode: EvidenceMode::NeverLaunchedWorker,
            }
        }

        fn registered_stale_worker() -> Self {
            Self {
                mode: EvidenceMode::RegisteredStaleWorker,
            }
        }
    }

    impl IdentityGate for LifecycleEvidenceGate {
        fn register(
            &self,
            _identity: ProcessIdentity,
        ) -> Result<(), crate::process_registry::RegistrationError> {
            Ok(())
        }

        fn verify(&self, role: IdentityRole) -> VerificationResult {
            match role {
                IdentityRole::PythonWorker => match self.mode {
                    EvidenceMode::NeverLaunchedWorker => VerificationResult::NotRegistered { role },
                    EvidenceMode::RegisteredStaleWorker => VerificationResult::Stale { role },
                },
                IdentityRole::LaravelListener => VerificationResult::Verified { role, port: 8080 },
                IdentityRole::MariaDbServer => VerificationResult::Verified { role, port: 3307 },
                _ => VerificationResult::Stale { role },
            }
        }

        fn registration_state(&self, role: IdentityRole) -> RegistrationState {
            match (&self.mode, role) {
                (EvidenceMode::NeverLaunchedWorker, IdentityRole::PythonWorker) => {
                    RegistrationState::Unknown
                }
                _ => RegistrationState::Registered,
            }
        }
    }

    /// Records which roles were excluded from each observation and fails if
    /// the full `observe()` path is used after a verified lifecycle decision.
    struct ExclusionAwareActivity {
        exclusions: Arc<std::sync::Mutex<Vec<Vec<ServiceRole>>>>,
        observe_calls: Arc<AtomicUsize>,
    }

    impl ExclusionAwareActivity {
        fn new() -> Self {
            Self {
                exclusions: Arc::new(std::sync::Mutex::new(Vec::new())),
                observe_calls: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl ActivitySource for ExclusionAwareActivity {
        fn observe(&self) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            self.observe_calls.fetch_add(1, Ordering::SeqCst);
            Err(crate::activity::ActivityError::WorkerUnknown)
        }

        fn observe_excluding(
            &self,
            verified_stopped: &[ServiceRole],
        ) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            self.exclusions
                .lock()
                .expect("exclusions")
                .push(verified_stopped.to_vec());
            if verified_stopped.contains(&ServiceRole::PythonWorker) {
                Ok(activity().0)
            } else {
                Err(crate::activity::ActivityError::WorkerUnknown)
            }
        }
    }

    struct NoQuarantine;
    impl QuarantineSink for NoQuarantine {
        fn quarantine(
            &self,
            _record: crate::quarantine::QuarantinedChild,
            _child: Option<Child>,
            _handle: Option<usize>,
        ) {
        }
        fn blocks_service(&self, _service: &str) -> bool {
            false
        }
        fn snapshot(&self) -> Vec<QuarantineSnapshot> {
            Vec::new()
        }
    }

    struct LiveQuarantine;
    impl QuarantineSink for LiveQuarantine {
        fn quarantine(
            &self,
            _record: crate::quarantine::QuarantinedChild,
            _child: Option<Child>,
            _handle: Option<usize>,
        ) {
        }
        fn blocks_service(&self, service: &str) -> bool {
            service == "worker"
        }
        fn snapshot(&self) -> Vec<QuarantineSnapshot> {
            Vec::new()
        }
    }

    struct Shutdown {
        fail: bool,
    }
    impl DbShutdownTransport for Shutdown {
        fn shutdown(
            &self,
            _config: &DbShutdownConfig,
        ) -> Result<(), crate::db_shutdown::ShutdownError> {
            if self.fail {
                Err(crate::db_shutdown::ShutdownError::QueryFailed)
            } else {
                Ok(())
            }
        }
    }

    fn activity() -> Sources {
        Sources(vec![
            ActivityObservation {
                source: "laravel",
                state: ActivityState::Known,
                active_requests: 0,
                dashboard_leases: 0,
                worker_in_flight: 0,
                ..ActivityObservation::known("laravel")
            },
            ActivityObservation {
                source: "worker",
                state: ActivityState::Known,
                active_requests: 0,
                dashboard_leases: 0,
                worker_in_flight: 0,
                ..ActivityObservation::known("worker")
            },
        ])
    }

    fn timing() -> StopTiming {
        // Real deadlines remain bounded; these test values are wide enough to
        // avoid scheduler flakiness when the whole crate runs in parallel.
        StopTiming {
            worker_timeout_ms: 100,
            laravel_timeout_ms: 100,
            poll_ms: 2,
            exit_verify_ms: 20,
        }
    }

    fn config() -> DbShutdownConfig {
        DbShutdownConfig {
            port: 3307,
            username: "applymate_shutdown".to_string(),
            password: "not-a-real-secret".to_string(),
            database: String::new(),
            expected_server_identity: "10.11.6-MariaDB".to_string(),
            connect_timeout_ms: 100,
        }
    }

    fn isolation() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("applymate-stop-{}", std::process::id()));
        let install = root.join("install");
        let data = root.join("data");
        let exe = install.join("runtime/mariadb/bin/mysqld.exe");
        let ini = data.join("mariadb/my.ini");
        (install, data, exe, ini)
    }

    fn ready_orchestrator() -> crate::orchestration::Orchestrator<FreePorts, Ready> {
        let mut orch = crate::orchestration::Orchestrator::new(PlanManager::new(FreePorts), Ready);
        orch.transition_for_lifecycle(LifecycleState::Starting)
            .expect("starting");
        orch.transition_for_lifecycle(LifecycleState::MariaDbStarting)
            .expect("mdb");
        orch.transition_for_lifecycle(LifecycleState::DatabaseReady)
            .expect("db ready");
        orch.transition_for_lifecycle(LifecycleState::LaravelStarting)
            .expect("laravel");
        orch.transition_for_lifecycle(LifecycleState::LaravelHealthy)
            .expect("laravel healthy");
        orch.transition_for_lifecycle(LifecycleState::WorkerStarting)
            .expect("worker");
        orch.transition_for_lifecycle(LifecycleState::Ready)
            .expect("ready");
        orch
    }

    fn run_success(gate: Gate) -> StopOutcome {
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let identity = "10.11.6-MariaDB";
        let mut orch = ready_orchestrator();
        let worker = ScriptedWorker {
            states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
            exit_error: false,
        };
        let laravel = ScriptedLaravel {
            states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
        };
        run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &worker,
            &laravel,
            &activity(),
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: identity,
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        )
    }

    #[test]
    fn command_statuses_are_part_of_full_stop_truth() {
        use crate::command_supervision::CommandRuntimeState;

        let mut outcome = StopOutcome::new(LifecycleState::Ready);
        outcome.status = StopStatus::Ok;
        for (index, service) in STARTUP_ROLE_ORDER.iter().enumerate() {
            outcome.record(
                service.as_str(),
                index,
                ServiceStopState::Stopped,
                "verified_exit",
            );
        }
        outcome.commands = vec![
            CommandStatus {
                role: ServiceRole::QueueWorker,
                service: "queue-worker",
                state: CommandRuntimeState::Stopped,
                restarts: 0,
                generation: 1,
                identity_verification: "verified",
                startup_failure: None,
                unexpected_exits: 0,
                shutdown_result: crate::command_supervision::CommandShutdownResult::Graceful,
                shutdown_reason: None,
            },
            CommandStatus {
                role: ServiceRole::Scheduler,
                service: "scheduler",
                state: CommandRuntimeState::Stopped,
                restarts: 0,
                generation: 1,
                identity_verification: "verified",
                startup_failure: None,
                unexpected_exits: 0,
                shutdown_result: crate::command_supervision::CommandShutdownResult::Graceful,
                shutdown_reason: None,
            },
        ];
        assert!(outcome.all_stopped());
        assert!(outcome.to_json().contains("\"commands\":["));

        outcome.commands[0].state = CommandRuntimeState::Running;
        assert!(
            !outcome.all_stopped(),
            "a live command must forbid a full-stop claim"
        );
    }

    #[test]
    fn worker_laravel_mariadb_order_and_full_success() {
        let mut gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        // Simulate process exit after each exit request by flipping flags in
        // the gate through identity checks is not possible here; use a gate
        // whose verify becomes stale after a few calls per role.
        let outcome = run_success_with_exit_sequence(&mut gate);
        assert_eq!(outcome.status, StopStatus::Ok);
        assert!(outcome.all_stopped());
        assert_eq!(outcome.lifecycle, LifecycleState::Stopped);
    }

    /// Gate for the production ordering where the command supervisor has
    /// already verified the Queue Worker and Scheduler exits. Their recorded
    /// identities remain registered and verify as Stale; core roles exit
    /// during the stop.
    struct CommandStoppedGate {
        commands_running: bool,
        core_checks: std::sync::Mutex<Vec<(IdentityRole, usize)>>,
    }

    impl CommandStoppedGate {
        fn stopped() -> Self {
            Self {
                commands_running: false,
                core_checks: std::sync::Mutex::new(Vec::new()),
            }
        }

        fn running() -> Self {
            Self {
                commands_running: true,
                core_checks: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    impl IdentityGate for CommandStoppedGate {
        fn register(
            &self,
            _identity: ProcessIdentity,
        ) -> Result<(), crate::process_registry::RegistrationError> {
            Ok(())
        }

        fn verify(&self, role: IdentityRole) -> VerificationResult {
            if matches!(
                role,
                IdentityRole::LaravelQueue | IdentityRole::LaravelScheduler
            ) {
                return if self.commands_running {
                    VerificationResult::Verified { role, port: 0 }
                } else {
                    VerificationResult::Stale { role }
                };
            }
            let mut checks = self.core_checks.lock().expect("checks");
            let count = match checks.iter_mut().find(|(candidate, _)| *candidate == role) {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    checks.push((role.clone(), 1));
                    1
                }
            };
            if count <= 4 {
                VerificationResult::Verified { role, port: 3307 }
            } else {
                VerificationResult::Stale { role }
            }
        }
    }

    /// Production-shaped activity: the queue and scheduler counters come from
    /// the Laravel snapshot. Once Laravel is independently stopped, those
    /// counters are unknown unless the command's own verified exit is passed
    /// through as an exclusion.
    struct CommandLaneActivity;

    impl ActivitySource for CommandLaneActivity {
        fn observe(&self) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            self.observe_excluding(&[])
        }

        fn observe_excluding(
            &self,
            verified_stopped: &[ServiceRole],
        ) -> Result<Vec<ActivityObservation>, crate::activity::ActivityError> {
            let laravel_stopped = verified_stopped.contains(&ServiceRole::Laravel);
            let queue_stopped = verified_stopped.contains(&ServiceRole::QueueWorker);
            let scheduler_stopped = verified_stopped.contains(&ServiceRole::Scheduler);
            let queue_state = if laravel_stopped && !queue_stopped {
                ActivityState::Unknown
            } else {
                ActivityState::Known
            };
            let scheduler_state = if laravel_stopped && !scheduler_stopped {
                ActivityState::Unknown
            } else {
                ActivityState::Known
            };
            Ok(vec![
                ActivityObservation::known("laravel"),
                ActivityObservation {
                    source: "queue",
                    state: queue_state,
                    ..ActivityObservation::known("queue")
                },
                ActivityObservation {
                    source: "scheduler",
                    state: scheduler_state,
                    ..ActivityObservation::known("scheduler")
                },
                ActivityObservation::known("worker"),
            ])
        }
    }

    fn run_command_stop(
        gate: &CommandStoppedGate,
        verified_commands: &[ServiceRole],
    ) -> (
        StopOutcome,
        crate::orchestration::Orchestrator<FreePorts, Ready>,
    ) {
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            gate,
            verified_commands,
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
            },
            &CommandLaneActivity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        (outcome, orch)
    }

    /// Regression: the supervisor stopped Queue Worker and Scheduler before the
    /// core lifecycle. Their counters vanish with Laravel's activity endpoint,
    /// so the verified command exits must be excluded at the MariaDB boundary.
    #[test]
    fn verified_command_exits_are_excluded_from_mariadb_boundary_activity() {
        let gate = CommandStoppedGate::stopped();
        let (outcome, _orch) =
            run_command_stop(&gate, &[ServiceRole::QueueWorker, ServiceRole::Scheduler]);
        assert_eq!(
            outcome.status,
            StopStatus::Ok,
            "reasons: {:?}",
            outcome.reasons
        );
        assert!(outcome.all_stopped());
    }

    /// The exclusion must come from verified command exits, never from an
    /// assumption that stopping Laravel also stopped its command children.
    #[test]
    fn unverified_command_exits_still_block_before_mariadb_shutdown() {
        let gate = CommandStoppedGate::stopped();
        let (outcome, orch) = run_command_stop(&gate, &[]);
        assert_eq!(
            outcome.status,
            StopStatus::Pending,
            "reasons: {:?}",
            outcome.reasons
        );
        assert!(outcome.reasons.contains(&"activity_queue_unknown"));
        assert!(outcome.reasons.contains(&"activity_scheduler_unknown"));
        assert_eq!(orch.state(), LifecycleState::Degraded);
        assert!(!outcome.all_stopped());
    }

    /// A command still verified alive is never excluded even if a caller lists
    /// it, so a live queue worker continues to block the stop.
    #[test]
    fn live_command_is_not_excluded_by_caller_claim() {
        let gate = CommandStoppedGate::running();
        let (outcome, _orch) =
            run_command_stop(&gate, &[ServiceRole::QueueWorker, ServiceRole::Scheduler]);
        assert_eq!(
            outcome.status,
            StopStatus::Pending,
            "reasons: {:?}",
            outcome.reasons
        );
        assert!(outcome.reasons.contains(&"activity_queue_unknown"));
        assert!(outcome.reasons.contains(&"activity_scheduler_unknown"));
    }

    /// Gate that reports Verified for the first three checks of each role and
    /// Stale afterwards, proving that exit verification is real.
    struct ExitGate(std::sync::Mutex<Vec<(IdentityRole, usize)>>);

    impl IdentityGate for ExitGate {
        fn register(
            &self,
            _identity: ProcessIdentity,
        ) -> Result<(), crate::process_registry::RegistrationError> {
            Ok(())
        }
        fn verify(&self, role: IdentityRole) -> VerificationResult {
            let mut counts = self.0.lock().expect("counts");
            let entry = counts.iter_mut().find(|(candidate, _)| *candidate == role);
            let count = match entry {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    counts.push((role.clone(), 1));
                    1
                }
            };
            if count <= 3 {
                VerificationResult::Verified { role, port: 3307 }
            } else {
                VerificationResult::Stale { role }
            }
        }
    }

    fn run_success_with_exit_sequence(_gate: &mut Gate) -> StopOutcome {
        let gate = ExitGate(std::sync::Mutex::new(Vec::new()));
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let mut orch = ready_orchestrator();
        let worker = ScriptedWorker {
            states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
            exit_error: false,
        };
        let laravel = ScriptedLaravel {
            states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
        };
        run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &worker,
            &laravel,
            &activity(),
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        )
    }

    #[test]
    fn active_activity_blocks_stop() {
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let active = Sources(vec![ActivityObservation {
            source: "dashboard",
            state: ActivityState::Known,
            active_requests: 0,
            dashboard_leases: 2,
            worker_in_flight: 0,
            ..ActivityObservation::known("dashboard")
        }]);
        let gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &active,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Blocked);
        assert!(outcome.reasons.contains(&"dashboard_sessions_active"));
        assert_eq!(
            orch.state(),
            LifecycleState::Ready,
            "no transition on block"
        );
    }

    #[test]
    fn live_quarantine_blocks_stop() {
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity(),
            &LiveQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Blocked);
        assert!(outcome.reasons.contains(&"unmanaged_child_present"));
        assert!(!outcome.all_stopped());
    }

    #[test]
    fn new_dashboard_lease_before_laravel_drain_blocks_progression() {
        let gate = ExitGate(std::sync::Mutex::new(Vec::new()));
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        // clear, clear (initial + worker boundary), then active at laravel boundary
        let activity = ScriptedActivity {
            responses: std::sync::Mutex::new(std::collections::VecDeque::from(vec![
                Ok(activity().0),
                Ok(activity().0),
                Ok(active_dashboard()),
            ])),
        };
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Pending);
        assert_eq!(outcome.lifecycle, LifecycleState::Degraded);
        assert!(outcome.reasons.contains(&"dashboard_sessions_active"));
        assert_eq!(outcome.services.len(), 1);
        assert_eq!(outcome.services[0].state, ServiceStopState::Stopped);
    }

    #[test]
    fn unknown_activity_before_stop_ok_prevents_full_success() {
        let gate = ExitGate(std::sync::Mutex::new(Vec::new()));
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let cleared = activity().0;
        let activity = ScriptedActivity {
            responses: std::sync::Mutex::new(std::collections::VecDeque::from(vec![
                Ok(cleared.clone()),
                Ok(cleared.clone()),
                Ok(cleared.clone()),
                Ok(cleared.clone()),
                Err(crate::activity::ActivityError::Unknown),
            ])),
        };
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Pending);
        assert_eq!(outcome.lifecycle, LifecycleState::Degraded);
        assert!(
            outcome.reasons.contains(&"activity_unknown"),
            "outcome: {}",
            outcome.to_json()
        );
        assert!(
            !outcome.all_stopped(),
            "pending result must never claim full stop"
        );
    }

    #[test]
    fn verified_exits_remove_dead_endpoint_activity_requirements() {
        let gate = ExitGate(std::sync::Mutex::new(Vec::new()));
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let activity = EndpointAwareActivity::new();
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(
            outcome.status,
            StopStatus::Ok,
            "outcome: {}",
            outcome.to_json()
        );
        assert!(outcome.all_stopped());
        assert_eq!(outcome.services.len(), 3);
    }

    #[test]
    fn stop_pending_never_claims_all_stopped() {
        let gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        let outcome = run_success(gate);
        assert_eq!(outcome.status, StopStatus::Pending);
        assert_eq!(outcome.lifecycle, LifecycleState::Degraded);
        assert!(!outcome.all_stopped());
        let json = outcome.to_json();
        assert!(json.contains("\"status\":\"stop_pending\""));
        assert!(json.contains("\"all_stopped\":false"));
    }

    #[test]
    fn unverified_exit_yields_pending_and_degraded() {
        let gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        let outcome = run_success(gate);
        assert_eq!(outcome.status, StopStatus::Pending);
        assert_eq!(outcome.lifecycle, LifecycleState::Degraded);
        assert!(outcome.reasons.contains(&"worker_exit_unverified"));
    }

    #[test]
    fn never_launched_roles_include_queue_and_scheduler_when_never_registered() {
        struct G;
        impl IdentityGate for G {
            fn register(
                &self,
                _identity: ProcessIdentity,
            ) -> Result<(), crate::process_registry::RegistrationError> {
                Ok(())
            }
            fn verify(&self, role: IdentityRole) -> VerificationResult {
                match role {
                    IdentityRole::LaravelQueue
                    | IdentityRole::LaravelScheduler
                    | IdentityRole::PythonWorker => VerificationResult::NotRegistered { role },
                    IdentityRole::LaravelListener => {
                        VerificationResult::Verified { role, port: 8080 }
                    }
                    IdentityRole::MariaDbServer => {
                        VerificationResult::Verified { role, port: 3307 }
                    }
                    _ => VerificationResult::NotRegistered { role },
                }
            }
            fn registration_state(&self, role: IdentityRole) -> RegistrationState {
                match role {
                    IdentityRole::LaravelQueue
                    | IdentityRole::LaravelScheduler
                    | IdentityRole::PythonWorker => RegistrationState::Unknown,
                    _ => RegistrationState::Registered,
                }
            }
        }
        let roles = never_launched_roles(&G);
        assert!(roles.contains(&ServiceRole::QueueWorker));
        assert!(roles.contains(&ServiceRole::Scheduler));
        assert!(roles.contains(&ServiceRole::PythonWorker));
    }

    /// R11 regression: a Worker positively proven never launched is excluded
    /// from the initial activity gate using identity/lifecycle evidence. The
    /// Stop still refuses to claim it was stopped.
    #[test]
    fn never_launched_worker_is_excluded_from_initial_activity_gate() {
        let gate = LifecycleEvidenceGate::never_launched_worker();
        let activity = ExclusionAwareActivity::new();
        let exclusions = activity.exclusions.clone();
        let observe_calls = activity.observe_calls.clone();
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        // Never-launched worker is excluded from initial activity gate and, with
        // positive identity evidence, stop completes without worker_identity_uncertain.
        assert_ne!(outcome.status, StopStatus::Blocked);
        assert!(
            !outcome.reasons.contains(&"worker_identity_uncertain"),
            "outcome: {}",
            outcome.to_json()
        );
        assert!(!outcome
            .reasons
            .iter()
            .any(|reason| reason.starts_with("activity_")));
        assert_eq!(observe_calls.load(Ordering::SeqCst), 0);
        let observed = exclusions.lock().expect("exclusions");
        assert!(!observed.is_empty());
        assert_eq!(observed[0], vec![ServiceRole::PythonWorker]);
    }

    /// R11 regression: a registered but stale Worker endpoint is not evidence
    /// of "never launched". Endpoint loss alone must keep the gate closed.
    #[test]
    fn stale_worker_endpoint_does_not_earn_activity_exclusion() {
        let gate = LifecycleEvidenceGate::registered_stale_worker();
        let activity = ExclusionAwareActivity::new();
        let exclusions = activity.exclusions.clone();
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Blocked);
        assert!(outcome.reasons.contains(&"activity_worker_unknown"));
        let observed = exclusions.lock().expect("exclusions");
        assert!(!observed.is_empty());
        assert!(observed[0].is_empty());
    }

    /// R11 regression: a failing Laravel activity source is named directly
    /// instead of being collapsed into the generic `activity_unknown`.
    #[test]
    fn laravel_activity_transport_failure_reports_its_source() {
        let gate = Gate {
            worker_running: true,
            laravel_running: true,
            mariadb_running: true,
        };
        let activity = ScriptedActivity {
            responses: std::sync::Mutex::new(std::collections::VecDeque::from(vec![Err(
                crate::activity::ActivityError::LaravelUnknown,
            )])),
        };
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let mut orch = ready_orchestrator();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Drained]),
            },
            &activity,
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(outcome.status, StopStatus::Blocked);
        assert!(outcome.reasons.contains(&"activity_laravel_unknown"));
        assert!(!outcome.reasons.contains(&"activity_unknown"));
    }

    /// Phase 2B regression: a clean stop must release plan/port ownership so
    /// the same helper process can start again.
    #[test]
    fn clean_stop_releases_plan_for_next_start() {
        let mut orch = crate::orchestration::Orchestrator::new(PlanManager::new(FreePorts), Ready);
        orch.begin_startup(None).expect("plan");
        orch.transition_for_lifecycle(LifecycleState::DatabaseReady)
            .expect("db ready");
        orch.transition_for_lifecycle(LifecycleState::LaravelStarting)
            .expect("laravel starting");
        orch.transition_for_lifecycle(LifecycleState::LaravelHealthy)
            .expect("laravel healthy");
        orch.transition_for_lifecycle(LifecycleState::WorkerStarting)
            .expect("worker starting");
        orch.transition_for_lifecycle(LifecycleState::Ready)
            .expect("ready");

        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &ExitGate(std::sync::Mutex::new(Vec::new())),
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
            },
            &activity(),
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(
            outcome.status,
            StopStatus::Ok,
            "reasons={:?} services={:?}",
            outcome.reasons,
            outcome.services
        );
        assert!(
            !orch.has_ownership(),
            "plan ownership must be released after clean stop"
        );
        orch.begin_startup(None)
            .expect("same helper process should be able to start after clean stop");
    }

    #[test]
    fn clean_stop_clears_command_registrations() {
        use std::sync::Mutex;
        struct RecordingGate {
            removed: Mutex<Vec<IdentityRole>>,
            checks: Mutex<Vec<(IdentityRole, usize)>>,
        }
        impl RecordingGate {
            fn new() -> Self {
                Self {
                    removed: Mutex::new(Vec::new()),
                    checks: Mutex::new(Vec::new()),
                }
            }
        }
        impl IdentityGate for RecordingGate {
            fn register(
                &self,
                _identity: ProcessIdentity,
            ) -> Result<(), crate::process_registry::RegistrationError> {
                Ok(())
            }
            fn verify(&self, role: IdentityRole) -> VerificationResult {
                let mut counts = self.checks.lock().expect("counts");
                let count = match counts.iter_mut().find(|(candidate, _)| *candidate == role) {
                    Some((_, count)) => {
                        *count += 1;
                        *count
                    }
                    None => {
                        counts.push((role.clone(), 1));
                        1
                    }
                };
                if count <= 3 {
                    VerificationResult::Verified { role, port: 3307 }
                } else {
                    VerificationResult::Stale { role }
                }
            }
            fn registered_identity(&self, role: IdentityRole) -> Option<ProcessIdentity> {
                let (service, port, pid) = match role {
                    IdentityRole::PythonWorker => {
                        (IdentityRole::PythonWorker, Some(8100u16), 1001u32)
                    }
                    IdentityRole::LaravelListener => {
                        (IdentityRole::LaravelListener, Some(8080u16), 1002u32)
                    }
                    IdentityRole::MariaDbServer => {
                        (IdentityRole::MariaDbServer, Some(3307u16), 1003u32)
                    }
                    IdentityRole::LaravelQueue => (IdentityRole::LaravelQueue, None, 1004u32),
                    IdentityRole::LaravelScheduler => {
                        (IdentityRole::LaravelScheduler, None, 1005u32)
                    }
                    _ => return None,
                };
                Some(
                    ProcessIdentity::new(
                        pid,
                        "C:\\fake.exe",
                        1,
                        &"ab".repeat(32),
                        service,
                        port,
                        1,
                        1,
                    )
                    .expect("id"),
                )
            }
            fn remove(
                &self,
                identity: ProcessIdentity,
            ) -> Result<(), crate::process_registry::RegistrationError> {
                let role = match identity.role {
                    IdentityRole::PythonWorker => IdentityRole::PythonWorker,
                    IdentityRole::LaravelListener => IdentityRole::LaravelListener,
                    IdentityRole::MariaDbServer => IdentityRole::MariaDbServer,
                    IdentityRole::LaravelQueue => IdentityRole::LaravelQueue,
                    IdentityRole::LaravelScheduler => IdentityRole::LaravelScheduler,
                    _ => return Ok(()),
                };
                self.removed.lock().expect("lock").push(role);
                Ok(())
            }
        }

        let mut orch = crate::orchestration::Orchestrator::new(PlanManager::new(FreePorts), Ready);
        orch.begin_startup(None).expect("plan");
        orch.transition_for_lifecycle(LifecycleState::DatabaseReady)
            .expect("db");
        orch.transition_for_lifecycle(LifecycleState::LaravelStarting)
            .expect("ls");
        orch.transition_for_lifecycle(LifecycleState::LaravelHealthy)
            .expect("lh");
        orch.transition_for_lifecycle(LifecycleState::WorkerStarting)
            .expect("ws");
        orch.transition_for_lifecycle(LifecycleState::Ready)
            .expect("ready");
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let gate = RecordingGate::new();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &gate,
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![ControlState::Draining, ControlState::Drained]),
            },
            &activity(),
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(
            outcome.status,
            StopStatus::Ok,
            "reasons={:?}",
            outcome.reasons
        );
        let removed = gate.removed.lock().expect("lock");
        assert!(
            removed.contains(&IdentityRole::LaravelQueue),
            "queue registration must be cleared: {:?}",
            *removed
        );
        assert!(
            removed.contains(&IdentityRole::LaravelScheduler),
            "scheduler registration must be cleared: {:?}",
            *removed
        );
    }

    /// Phase 2F regression: partial-start where core worker/laravel/queue/scheduler
    /// were never launched must stop cleanly. Never-launched roles are positive
    /// identity evidence, not worker_identity_uncertain.
    #[test]
    fn partial_start_never_launched_core_roles_stop_cleanly() {
        use std::sync::Mutex;
        struct Gate {
            mariadb_checks: Mutex<usize>,
        }
        impl Gate {
            fn new() -> Self {
                Self {
                    mariadb_checks: Mutex::new(0),
                }
            }
        }
        impl IdentityGate for Gate {
            fn register(
                &self,
                _identity: ProcessIdentity,
            ) -> Result<(), crate::process_registry::RegistrationError> {
                Ok(())
            }
            fn verify(&self, role: IdentityRole) -> VerificationResult {
                match role {
                    IdentityRole::MariaDbServer => {
                        let mut c = self.mariadb_checks.lock().expect("c");
                        *c += 1;
                        if *c <= 3 {
                            VerificationResult::Verified { role, port: 3307 }
                        } else {
                            VerificationResult::Stale { role }
                        }
                    }
                    IdentityRole::PythonWorker
                    | IdentityRole::LaravelListener
                    | IdentityRole::LaravelQueue
                    | IdentityRole::LaravelScheduler => VerificationResult::NotRegistered { role },
                    _ => VerificationResult::NotRegistered { role },
                }
            }
            fn registration_state(&self, role: IdentityRole) -> RegistrationState {
                match role {
                    IdentityRole::MariaDbServer => RegistrationState::Registered,
                    _ => RegistrationState::Unknown,
                }
            }
        }

        let mut orch = crate::orchestration::Orchestrator::new(PlanManager::new(FreePorts), Ready);
        orch.begin_startup(None).expect("plan");
        orch.transition_for_lifecycle(LifecycleState::DatabaseReady)
            .expect("db");
        let _ = orch.transition_for_lifecycle(LifecycleState::Degraded);
        let (install, data, exe, ini) = isolation();
        let install_s = install.to_string_lossy().into_owned();
        let data_s = data.to_string_lossy().into_owned();
        let exe_s = exe.to_string_lossy().into_owned();
        let ini_s = ini.to_string_lossy().into_owned();
        let outcome = run_stop_lifecycle(
            &mut orch,
            &Gate::new(),
            &[],
            &ScriptedWorker {
                states: std::sync::Mutex::new(vec![]),
                exit_error: false,
            },
            &ScriptedLaravel {
                states: std::sync::Mutex::new(vec![]),
            },
            &activity(),
            &NoQuarantine,
            &Shutdown { fail: false },
            &IsolationContext {
                install_root: std::path::Path::new(&install_s),
                user_data_root: std::path::Path::new(&data_s),
                executable: std::path::Path::new(&exe_s),
                config_path: std::path::Path::new(&ini_s),
                port: 3307,
                identity_port: 3307,
                expected_server_identity: "10.11.6-MariaDB",
            },
            &config(),
            &NoStopObserver,
            timing(),
            std::path::Path::new("stop-test.log"),
        );
        assert_eq!(
            outcome.status,
            StopStatus::Ok,
            "reasons={:?} services={:?}",
            outcome.reasons,
            outcome.services
        );
        assert!(outcome.all_stopped());
        assert!(!outcome.reasons.contains(&"worker_identity_uncertain"));
        let worker = outcome
            .services
            .iter()
            .find(|s| s.service == "worker")
            .expect("worker");
        assert_eq!(worker.state, ServiceStopState::Stopped);
        assert_eq!(worker.code, "never_launched");
        let laravel = outcome
            .services
            .iter()
            .find(|s| s.service == "laravel")
            .expect("laravel");
        assert_eq!(laravel.state, ServiceStopState::Stopped);
        assert_eq!(laravel.code, "never_launched");
        let mariadb = outcome
            .services
            .iter()
            .find(|s| s.service == "mariadb")
            .expect("mariadb");
        assert_eq!(mariadb.state, ServiceStopState::Stopped);
    }
}
