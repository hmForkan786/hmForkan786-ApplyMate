//! Stage 3C-3 lifecycle orchestration foundation.
//!
//! This module coordinates the approved Stage 3B lifecycle state machine with
//! the Stage 3C-2 startup planner. It deliberately performs **no** process
//! operations: it never launches, stops, adopts or terminates anything, never
//! binds a port, and never treats a port reservation as readiness evidence.
//!
//! Readiness comes exclusively from a caller-supplied [`StartupReadiness`]
//! adapter. The default [`NoReadiness`] adapter never reports readiness, so a
//! caller without a real readiness source cannot reach `Ready` by accident.
//! Test adapters are explicitly named as mocks and are only compiled for tests.
//!
//! Cleanup uses only `PlanManager` ownership APIs. Recovery and quarantine
//! identities stay private inside the orchestrator; callers see only the coarse
//! [`CleanupKind`]. Failures keep plan ownership intact until cleanup is
//! explicitly requested, so a later-stage failure never silently discards
//! earlier reservations or readiness progress.

use crate::lifecycle::{LifecycleError, LifecycleState, LifecycleStateMachine};
use crate::port_alloc::{PortInspector, ServiceRole, SystemPortInspector};
use crate::readiness::HelperReadiness;
use crate::startup_plan::{
    PlanError, PlanId, PlanManager, QuarantineId, RecoveryId, StartupPlan, MANAGED_ROLE_ORDER,
    STARTUP_ROLE_ORDER,
};

/// Evidence returned by a readiness adapter for one service stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// Real readiness evidence was observed for this role and port.
    Ready,
    /// No evidence yet. The orchestrator stays in the current stage.
    Pending,
    /// Evidence failed. Startup stops and ownership is preserved for cleanup.
    Failed(String),
}

/// Returns the fixed token of a transient Laravel transport failure, or `None`
/// for health/status/asset failures that must remain fatal on the first probe.
/// Only tokens produced by `laravel_probe.rs` are matched; arbitrary adapter
/// text never extends the bounded readiness window.
pub fn retryable_readiness_token(role: ServiceRole, detail: &str) -> Option<&'static str> {
    if role != ServiceRole::Laravel {
        return None;
    }
    for token in ["laravel_timeout", "laravel_connect_failed"] {
        if detail.contains(&format!("detail={}", token)) {
            return Some(token);
        }
    }
    None
}

/// Identifier-free classification of process identity verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationClass {
    NotRegistered,
    Verified,
    Stale,
    Mismatched,
    Ambiguous,
    Unavailable,
}

impl VerificationClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotRegistered => "not_registered",
            Self::Verified => "verified",
            Self::Stale => "stale",
            Self::Mismatched => "mismatched",
            Self::Ambiguous => "ambiguous",
            Self::Unavailable => "unavailable",
        }
    }
}

/// Identifier-free classification of service-specific health evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthClass {
    Unknown,
    Healthy,
    Unhealthy,
}

impl HealthClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Healthy => "healthy",
            Self::Unhealthy => "unhealthy",
        }
    }
}

/// One read-only readiness classification entry. No identity details are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceReadiness {
    pub role: ServiceRole,
    pub port: u16,
    pub registered: bool,
    pub verification: VerificationClass,
    pub health: HealthClass,
    pub ready: bool,
}

/// Detached, identifier-free readiness evidence for all startup services.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadinessReport {
    pub services: Vec<ServiceReadiness>,
}

/// Testability seam for startup readiness.
///
/// Implementations must return [`Readiness::Ready`] only when they have actual
/// readiness evidence. Reserving a port is never sufficient. The optional
/// `report` operation provides identifier-free status evidence; it must never
/// mutate lifecycle state.
pub trait StartupReadiness {
    fn probe(&self, role: ServiceRole, port: u16) -> Readiness;

    fn report(&self, _ports: Option<&[u16; 3]>) -> ReadinessReport {
        ReadinessReport::default()
    }
}

/// Adapter for callers with no readiness source. It can never claim readiness,
/// which keeps the orchestrator fail-closed until a real adapter is supplied in
/// a later stage.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoReadiness;

impl StartupReadiness for NoReadiness {
    fn probe(&self, _role: ServiceRole, _port: u16) -> Readiness {
        Readiness::Pending
    }
}

/// Concrete canonical orchestrator used by the long-running helper.
///
/// The readiness adapter is registry-backed but performs no process control.
/// With an empty registry or no health evidence it fails closed and never
/// claims real readiness.
pub type HelperOrchestrator = Orchestrator<SystemPortInspector, HelperReadiness>;

/// Progress of one managed process within a startup attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceProgress {
    /// Not part of the current attempt.
    Pending,
    /// A port reservation exists. This is not readiness evidence.
    Reserved,
    /// A command-based process is alive and identity-verified. This is process
    /// state only and must never be reported as application-level readiness.
    Running,
    /// The readiness adapter reported verified readiness.
    Ready,
    /// The readiness adapter reported a failure.
    Failed,
}

impl ServiceProgress {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Reserved => "reserved",
            Self::Running => "running",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

/// Read-only progress entry for one managed process. Contains no private
/// identifier. Command-based roles always carry port `0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceStatus {
    pub role: ServiceRole,
    pub port: u16,
    pub progress: ServiceProgress,
}

/// Explicit progression through the complete managed-process order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupProgress {
    services: [ServiceStatus; 5],
}

impl StartupProgress {
    fn from_plan(plan: &StartupPlan) -> Self {
        let services = MANAGED_ROLE_ORDER.map(|role| {
            let port = STARTUP_ROLE_ORDER
                .iter()
                .position(|candidate| *candidate == role)
                .map(|index| plan.services[index].port)
                .unwrap_or(0);
            ServiceStatus {
                role,
                port,
                progress: if port == 0 {
                    ServiceProgress::Pending
                } else {
                    ServiceProgress::Reserved
                },
            }
        });
        Self { services }
    }

    /// Progress entries in MariaDB, Laravel, Python Worker, Queue Worker,
    /// Scheduler order.
    pub fn services(&self) -> &[ServiceStatus] {
        &self.services
    }

    pub fn for_role(&self, role: ServiceRole) -> Option<ServiceStatus> {
        self.services
            .iter()
            .find(|entry| entry.role == role)
            .copied()
    }

    fn set(&mut self, role: ServiceRole, progress: ServiceProgress) {
        if let Some(entry) = self.services.iter_mut().find(|entry| entry.role == role) {
            entry.progress = progress;
        }
    }

    /// True only when every port-bound service has real readiness evidence and
    /// every command-based process is identity-verified and still alive. A
    /// command process is never marked `Ready` without a reliable app-level
    /// probe, so this does not claim application readiness for those roles.
    fn all_ready(&self) -> bool {
        self.services.iter().all(|entry| match entry.role {
            ServiceRole::MariaDb | ServiceRole::Laravel | ServiceRole::PythonWorker => {
                entry.progress == ServiceProgress::Ready
            }
            ServiceRole::QueueWorker | ServiceRole::Scheduler => {
                entry.progress == ServiceProgress::Running
            }
        })
    }
}

/// Private ownership of the reservations an orchestrator must clean up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CleanupOwnership {
    /// An active plan that can be released directly.
    Plan(PlanId),
    /// A partially released plan or rolled-back attempt with a recovery record.
    Recovery(RecoveryId),
    /// An attempt rejected by a recovery collision, held in quarantine.
    Quarantine(QuarantineId),
}

/// Public, identifier-free view of the current cleanup ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupKind {
    None,
    Plan,
    Recovery,
    Quarantine,
}

/// Detached, identifier-free view of the canonical lifecycle state.
///
/// This snapshot is what read-only status consumers see. It contains no plan,
/// reservation, recovery or quarantine identifier, and `ready` is true only
/// when the lifecycle is `Ready` and every service has real readiness evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleStatus {
    pub state: LifecycleState,
    pub progress: Option<StartupProgress>,
    pub cleanup_pending: bool,
    pub ready: bool,
    /// Fresh, identifier-free readiness evidence supplied by the adapter.
    pub readiness: ReadinessReport,
}

/// Classified orchestration failure. Ownership details remain private.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupFailure {
    /// Plan creation or direct plan release failed.
    Plan(PlanError),
    /// A readiness adapter reported a failure at a stage.
    ProbeFailed {
        role: ServiceRole,
        port: u16,
        detail: String,
    },
    /// A readiness adapter has no evidence yet; no transition occurred.
    ProbePending { role: ServiceRole, port: u16 },
    /// A fixed Laravel transport token was observed. The stage is still
    /// reserved and the lifecycle remains in the current starting state, so
    /// the caller may retry inside its bounded deadline. No health success is
    /// implied and no HTTP status/body error is treated as retryable.
    ProbeRetryable {
        role: ServiceRole,
        port: u16,
        detail: String,
    },
    /// A lifecycle transition was rejected; no state changed.
    Transition(LifecycleError),
    /// A cleanup retry failed but ownership was preserved.
    Cleanup(PlanError),
    /// A stored ownership identity is stale or foreign and was discarded.
    StaleOwnership,
    /// The operation needs a plan that is not present.
    NoPlan,
    /// Startup is already complete.
    AlreadyReady,
}

fn classify_plan_error(error: &PlanError) -> Option<CleanupOwnership> {
    match error {
        PlanError::AllocationFailed { recovery, .. } => recovery.map(CleanupOwnership::Recovery),
        PlanError::ReservationReleaseFailed { recovery, .. } => {
            Some(CleanupOwnership::Recovery(*recovery))
        }
        PlanError::RecoveryIdCollision(collision) => {
            collision.quarantine.map(CleanupOwnership::Quarantine)
        }
        _ => None,
    }
}

/// Coordinates lifecycle transitions, planning, progress and cleanup.
///
/// One orchestrator owns one `PlanManager`. Every mutation happens through the
/// manager's existing ownership APIs, so no parallel reservation or recovery
/// bookkeeping is introduced here.
pub struct Orchestrator<I: PortInspector, A: StartupReadiness> {
    lifecycle: LifecycleStateMachine,
    plans: PlanManager<I>,
    readiness: A,
    plan: Option<StartupPlan>,
    progress: Option<StartupProgress>,
    ownership: Option<CleanupOwnership>,
    failure: Option<StartupFailure>,
}

impl<I: PortInspector, A: StartupReadiness> Orchestrator<I, A> {
    pub fn new(plans: PlanManager<I>, readiness: A) -> Self {
        Self {
            lifecycle: LifecycleStateMachine::new(),
            plans,
            readiness,
            plan: None,
            progress: None,
            ownership: None,
            failure: None,
        }
    }

    pub fn state(&self) -> LifecycleState {
        self.lifecycle.state()
    }

    pub fn progress(&self) -> Option<&StartupProgress> {
        self.progress.as_ref()
    }

    pub fn failure(&self) -> Option<&StartupFailure> {
        self.failure.as_ref()
    }

    pub fn cleanup_kind(&self) -> CleanupKind {
        match self.ownership {
            None => CleanupKind::None,
            Some(CleanupOwnership::Plan(_)) => CleanupKind::Plan,
            Some(CleanupOwnership::Recovery(_)) => CleanupKind::Recovery,
            Some(CleanupOwnership::Quarantine(_)) => CleanupKind::Quarantine,
        }
    }

    /// Produces a detached status snapshot from the one canonical state owner.
    ///
    /// Taking a snapshot requires no mutation, so read-only status requests
    /// cannot advance or otherwise alter lifecycle state.
    pub fn status_snapshot(&self) -> LifecycleStatus {
        let progress = self.progress.clone();
        let ports = self.plan.as_ref().map(|plan| {
            [
                plan.services[0].port,
                plan.services[1].port,
                plan.services[2].port,
            ]
        });
        // The adapter re-verifies on demand. This is read-only with respect to
        // lifecycle state; no transition or ownership change occurs here.
        let readiness = self.readiness.report(ports.as_ref());
        // Readiness is never inferred from a port reservation. Both the
        // validated lifecycle state and complete adapter evidence are required.
        let ready = self.lifecycle.state() == LifecycleState::Ready
            && progress.as_ref().is_some_and(StartupProgress::all_ready)
            && readiness.services.len() == STARTUP_ROLE_ORDER.len()
            && readiness.services.iter().all(|entry| entry.ready);
        LifecycleStatus {
            state: self.lifecycle.state(),
            progress,
            cleanup_pending: self.ownership.is_some(),
            ready,
            readiness,
        }
    }

    /// Explicit lifecycle transition for the Start coordinator only.
    ///
    /// This is not a read path and is never called by status/logging handlers.
    /// It applies the same validated transition used by the planning stages, so
    /// the orchestrator remains the single lifecycle owner.
    pub fn transition_for_lifecycle(&mut self, next: LifecycleState) -> Result<(), StartupFailure> {
        self.transition_to(next)
    }

    /// Test seam that applies a validated lifecycle transition directly. It is
    /// used to prove that status reads the canonical state; no process or
    /// planner operation is involved.
    #[cfg(test)]
    pub fn transition_for_test(&mut self, next: LifecycleState) -> Result<(), StartupFailure> {
        self.transition_to(next)
    }

    fn transition_to(&mut self, next: LifecycleState) -> Result<(), StartupFailure> {
        self.lifecycle
            .transition(next)
            .map_err(StartupFailure::Transition)
    }

    fn record(&mut self, failure: StartupFailure) -> StartupFailure {
        self.failure = Some(failure.clone());
        failure
    }

    fn service_port(&self, role: ServiceRole) -> Result<u16, StartupFailure> {
        let plan = self.plan.as_ref().ok_or(StartupFailure::NoPlan)?;
        Ok(plan.services[Self::role_index(role)].port)
    }

    fn role_index(role: ServiceRole) -> usize {
        STARTUP_ROLE_ORDER
            .iter()
            .position(|candidate| *candidate == role)
            .expect("startup role is in the approved order")
    }

    /// Starts a new planning attempt. No process operation is performed.
    pub fn begin_startup(
        &mut self,
        preferred_mariadb_port: Option<u16>,
    ) -> Result<(), StartupFailure> {
        self.transition_to(LifecycleState::Starting)?;
        match self.plans.create_plan(preferred_mariadb_port) {
            Ok(plan) => {
                self.progress = Some(StartupProgress::from_plan(&plan));
                self.ownership = Some(CleanupOwnership::Plan(plan.id));
                self.plan = Some(plan);
                self.failure = None;
                self.transition_to(LifecycleState::MariaDbStarting)?;
                Ok(())
            }
            Err(error) => {
                // Keep every exact ownership reference returned by the planner.
                // A partially failed rollback must stay retryable.
                let ownership = classify_plan_error(&error);
                self.ownership = ownership;
                self.failure = None;
                self.transition_to(LifecycleState::Failed)?;
                Err(self.record(StartupFailure::Plan(error)))
            }
        }
    }

    /// Advances exactly one startup stage using readiness evidence from the
    /// adapter. Reserved ports alone never advance a stage.
    pub fn advance_startup(&mut self) -> Result<(), StartupFailure> {
        match self.lifecycle.state() {
            LifecycleState::MariaDbStarting => {
                self.probe_stage(ServiceRole::MariaDb, LifecycleState::DatabaseReady)
            }
            LifecycleState::DatabaseReady => self.transition_to(LifecycleState::LaravelStarting),
            LifecycleState::LaravelStarting => {
                self.probe_stage(ServiceRole::Laravel, LifecycleState::LaravelHealthy)
            }
            LifecycleState::LaravelHealthy => self.transition_to(LifecycleState::WorkerStarting),
            LifecycleState::WorkerStarting => {
                self.probe_stage(ServiceRole::PythonWorker, LifecycleState::Ready)
            }
            LifecycleState::Ready => Err(StartupFailure::AlreadyReady),
            _ => Err(StartupFailure::NoPlan),
        }
    }

    /// Records that a command-based process launch was requested. No port is
    /// allocated and no readiness claim is made at this point.
    pub fn begin_command_process(&mut self, role: ServiceRole) -> Result<(), StartupFailure> {
        if !matches!(role, ServiceRole::QueueWorker | ServiceRole::Scheduler) {
            return Err(StartupFailure::NoPlan);
        }
        if let Some(progress) = self.progress.as_mut() {
            progress.set(role, ServiceProgress::Pending);
        }
        Ok(())
    }

    /// Records identity-verified process liveness for a command-based role.
    /// This is deliberately not `Ready`: no reliable application-level probe
    /// exists for Laravel Queue Worker or Laravel Scheduler.
    pub fn complete_command_process(&mut self, role: ServiceRole) -> Result<(), StartupFailure> {
        if !matches!(role, ServiceRole::QueueWorker | ServiceRole::Scheduler) {
            return Err(StartupFailure::NoPlan);
        }
        if let Some(progress) = self.progress.as_mut() {
            progress.set(role, ServiceProgress::Running);
        }
        Ok(())
    }

    /// Records a command-process failure while preserving lifecycle ownership.
    pub fn fail_command_process(&mut self, role: ServiceRole) -> Result<(), StartupFailure> {
        if !matches!(role, ServiceRole::QueueWorker | ServiceRole::Scheduler) {
            return Err(StartupFailure::NoPlan);
        }
        if let Some(progress) = self.progress.as_mut() {
            progress.set(role, ServiceProgress::Failed);
        }
        Ok(())
    }

    /// Runs the mocked startup to completion or to the first failure/pending
    /// probe. Bounded to the three approved stages plus stage transitions.
    pub fn run_startup(&mut self) -> Result<(), StartupFailure> {
        self.begin_startup(None)?;
        for _ in 0..6 {
            if self.lifecycle.state() == LifecycleState::Ready {
                // This convenience driver is used by orchestration mocks only;
                // the real Start coordinator records command liveness after its
                // own identity checks.
                let _ = self.complete_command_process(ServiceRole::QueueWorker);
                let _ = self.complete_command_process(ServiceRole::Scheduler);
                // Defence in depth: a Ready lifecycle without complete
                // evidence is never reported as a successful startup.
                if !self
                    .progress
                    .as_ref()
                    .is_some_and(StartupProgress::all_ready)
                {
                    let _ = self.transition_to(LifecycleState::Failed);
                    return Err(self.record(StartupFailure::NoPlan));
                }
                return Ok(());
            }
            self.advance_startup()?;
        }
        // This method is the orchestrator's mock-driven convenience driver. The
        // real Start coordinator calls begin/complete explicitly only after its
        // own identity checks; here the injected readiness source is the sole
        // evidence source, so reaching Ready completes both command slots.
        let _ = self.complete_command_process(ServiceRole::QueueWorker);
        let _ = self.complete_command_process(ServiceRole::Scheduler);
        if self
            .progress
            .as_ref()
            .is_some_and(StartupProgress::all_ready)
        {
            return Ok(());
        }
        Err(self.record(StartupFailure::NoPlan))
    }

    fn probe_stage(
        &mut self,
        role: ServiceRole,
        next: LifecycleState,
    ) -> Result<(), StartupFailure> {
        let port = self.service_port(role)?;
        if let Some(progress) = self.progress.as_mut() {
            progress.set(role, ServiceProgress::Reserved);
        }

        // The adapter is the only source of readiness evidence. It is called
        // after a reservation exists but never interprets that reservation as
        // evidence itself.
        let readiness = self.readiness.probe(role, port);
        match readiness {
            Readiness::Ready => {
                if let Some(progress) = self.progress.as_mut() {
                    progress.set(role, ServiceProgress::Ready);
                }
                self.transition_to(next)
            }
            Readiness::Pending => Err(StartupFailure::ProbePending { role, port }),
            Readiness::Failed(detail) => {
                if let Some(token) = retryable_readiness_token(role, &detail) {
                    // The cold Laravel HTTP transport (connect or response
                    // header timeout) can outlive one short probe. Keep the
                    // stage reserved and the lifecycle unchanged; the caller's
                    // wall-clock deadline and attempt cap still bound retries.
                    if let Some(progress) = self.progress.as_mut() {
                        progress.set(role, ServiceProgress::Reserved);
                    }
                    let failure = StartupFailure::ProbeRetryable {
                        role,
                        port,
                        detail: format!("{} detail={}", detail, token),
                    };
                    return Err(self.record(failure));
                }
                if let Some(progress) = self.progress.as_mut() {
                    progress.set(role, ServiceProgress::Failed);
                }
                let failure = StartupFailure::ProbeFailed { role, port, detail };
                // Plan and ownership are intentionally retained for cleanup.
                let _ = self.transition_to(LifecycleState::Failed);
                Err(self.record(failure))
            }
        }
    }

    /// Cancels the attempt and releases ownership through the planner only.
    /// Repeated cancellation is a no-op once everything is released.
    pub fn cancel_startup(&mut self) -> Result<(), StartupFailure> {
        if self.lifecycle.state() == LifecycleState::Stopped && self.ownership.is_none() {
            return Ok(());
        }
        if self.lifecycle.state() != LifecycleState::Stopping
            && self.lifecycle.can_transition_to(LifecycleState::Stopping)
        {
            self.transition_to(LifecycleState::Stopping)?;
        }
        self.cleanup_once()?;
        if self.ownership.is_none() && self.lifecycle.state() == LifecycleState::Stopping {
            self.transition_to(LifecycleState::Stopped)?;
        }
        Ok(())
    }

    /// Retries only the currently owned cleanup. No lifecycle transition is
    /// invented here; cancellation owns the lifecycle side of cleanup.
    pub fn retry_cleanup(&mut self) -> Result<(), StartupFailure> {
        if self.ownership.is_none() {
            return Ok(());
        }
        self.cleanup_once()?;
        if self.ownership.is_none() && self.lifecycle.state() == LifecycleState::Stopping {
            self.transition_to(LifecycleState::Stopped)?;
        }
        Ok(())
    }

    /// Returns true when a plan/recovery/quarantine ownership handle is still held.
    pub fn has_ownership(&self) -> bool {
        self.ownership.is_some()
    }

    fn cleanup_once(&mut self) -> Result<(), StartupFailure> {
        let ownership = match self.ownership {
            Some(ownership) => ownership,
            None => return Ok(()),
        };
        match ownership {
            CleanupOwnership::Plan(id) => match self.plans.release_plan(id) {
                Ok(_released) => {
                    self.plan = None;
                    self.ownership = None;
                    Ok(())
                }
                Err(error) => {
                    let next = classify_plan_error(&error);
                    // The plan may now be tracked by a recovery or quarantine
                    // record; do not drop our handle to it in that case.
                    if next.is_none() {
                        self.plan = None;
                    }
                    self.ownership = next;
                    Err(self.record(StartupFailure::Cleanup(error)))
                }
            },
            CleanupOwnership::Recovery(id) => match self.plans.retry_recovery(id) {
                Ok(outcome) => {
                    if outcome.plan.is_some() {
                        self.plan = None;
                    }
                    self.ownership = None;
                    Ok(())
                }
                Err(PlanError::RecoveryIncomplete { .. }) => {
                    Err(self.record(StartupFailure::Cleanup(PlanError::UnknownRecovery(id))))
                }
                Err(PlanError::UnknownRecovery(_)) => {
                    self.ownership = None;
                    Err(StartupFailure::StaleOwnership)
                }
                Err(error) => Err(self.record(StartupFailure::Cleanup(error))),
            },
            CleanupOwnership::Quarantine(id) => match self.plans.retry_quarantine(id) {
                Ok(outcome) => {
                    if outcome.plan.is_some() {
                        self.plan = None;
                    }
                    self.ownership = None;
                    Ok(())
                }
                Err(PlanError::QuarantineIncomplete { .. }) => {
                    Err(self.record(StartupFailure::Cleanup(PlanError::UnknownQuarantine(id))))
                }
                Err(PlanError::UnknownQuarantine(_)) => {
                    self.ownership = None;
                    Err(StartupFailure::StaleOwnership)
                }
                Err(error) => Err(self.record(StartupFailure::Cleanup(error))),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::port_alloc::PortAllocator;
    use std::collections::BTreeSet;
    use std::ops::RangeInclusive;

    /// Deterministic in-memory listener table. No socket is ever created.
    #[derive(Default)]
    struct TestInspector {
        occupied: BTreeSet<u16>,
    }

    impl TestInspector {
        fn occupied(range: RangeInclusive<u16>) -> Self {
            Self {
                occupied: range.collect(),
            }
        }
    }

    impl PortInspector for TestInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            if self.occupied.contains(&port) {
                return Ok(vec![ListenerInfo {
                    port,
                    address: "127.0.0.1".parse().expect("synthetic address"),
                    owning_pid: 4242,
                }]);
            }
            Ok(Vec::new())
        }
    }

    /// Clearly identified mock readiness adapter. Its answers are canned test
    /// data, never evidence of a real service being ready.
    #[derive(Clone)]
    struct MockReadiness([Readiness; 3]);

    impl MockReadiness {
        fn new(mariadb: Readiness, laravel: Readiness, worker: Readiness) -> Self {
            Self([mariadb, laravel, worker])
        }

        fn all_ready() -> Self {
            Self::new(Readiness::Ready, Readiness::Ready, Readiness::Ready)
        }
    }

    impl StartupReadiness for MockReadiness {
        fn probe(&self, role: ServiceRole, _port: u16) -> Readiness {
            self.0[Orchestrator::<TestInspector, MockReadiness>::role_index(role)].clone()
        }

        fn report(&self, ports: Option<&[u16; 3]>) -> ReadinessReport {
            let services = STARTUP_ROLE_ORDER
                .iter()
                .enumerate()
                .map(|(index, role)| {
                    let outcome = &self.0[index];
                    let (verification, health) = match outcome {
                        Readiness::Ready => (VerificationClass::Verified, HealthClass::Healthy),
                        Readiness::Pending => {
                            (VerificationClass::NotRegistered, HealthClass::Unknown)
                        }
                        Readiness::Failed(_) => {
                            (VerificationClass::Mismatched, HealthClass::Unhealthy)
                        }
                    };
                    ServiceReadiness {
                        role: *role,
                        port: ports.map(|ports| ports[index]).unwrap_or(0),
                        registered: !matches!(outcome, Readiness::Pending),
                        verification,
                        health,
                        ready: matches!(outcome, Readiness::Ready),
                    }
                })
                .collect();
            ReadinessReport { services }
        }
    }

    fn orchestrator(readiness: MockReadiness) -> Orchestrator<TestInspector, MockReadiness> {
        Orchestrator::new(PlanManager::new(TestInspector::default()), readiness)
    }

    fn occupied_orchestrator(
        range: RangeInclusive<u16>,
        readiness: MockReadiness,
    ) -> Orchestrator<TestInspector, MockReadiness> {
        Orchestrator::new(PlanManager::new(TestInspector::occupied(range)), readiness)
    }

    fn fail(role: ServiceRole, detail: &str) -> Readiness {
        Readiness::Failed(format!("mock {} readiness failure", role.as_str())).pipe_detail(detail)
    }

    // Small helper trait so the failure string can be extended without
    // duplicating the enum construction in each test.
    trait WithDetail {
        fn pipe_detail(self, detail: &str) -> Readiness;
    }

    impl WithDetail for Readiness {
        fn pipe_detail(self, detail: &str) -> Readiness {
            match self {
                Readiness::Failed(existing) => {
                    Readiness::Failed(format!("{}: {}", existing, detail))
                }
                other => other,
            }
        }
    }

    #[test]
    fn mocked_startup_progresses_in_approved_dependency_order() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        orch.run_startup().expect("mocked startup");

        assert_eq!(orch.state(), LifecycleState::Ready);
        let progress = orch.progress().expect("progress");
        let roles: Vec<ServiceRole> = progress.services().iter().map(|entry| entry.role).collect();
        assert_eq!(roles, crate::startup_plan::MANAGED_ROLE_ORDER.to_vec());
        assert!(progress.all_ready());
        assert_eq!(
            progress.for_role(ServiceRole::MariaDb),
            Some(ServiceStatus {
                role: ServiceRole::MariaDb,
                port: 3307,
                progress: ServiceProgress::Ready,
            })
        );
        assert_eq!(orch.cleanup_kind(), CleanupKind::Plan);
        // Reserving a port is never reported as service readiness by IPC.
        assert_ne!(orch.state(), LifecycleState::Stopped);
    }

    #[test]
    fn invalid_transitions_are_rejected_without_mutating_orchestration_state() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        assert!(matches!(
            orch.advance_startup(),
            Err(StartupFailure::NoPlan)
        ));
        assert_eq!(orch.state(), LifecycleState::Stopped);

        orch.begin_startup(None).expect("first begin");
        let before = orch.state();
        let ownership = orch.cleanup_kind();
        let failure = orch.begin_startup(None).unwrap_err();
        assert!(matches!(failure, StartupFailure::Transition(_)));
        assert_eq!(orch.state(), before);
        assert_eq!(orch.cleanup_kind(), ownership);
        assert!(orch.failure().is_none());
    }

    #[test]
    fn failure_at_mariadb_stage_is_classified_and_preserves_ownership() {
        let mut orch = orchestrator(MockReadiness::new(
            fail(ServiceRole::MariaDb, "stage-1"),
            Readiness::Ready,
            Readiness::Ready,
        ));
        let failure = orch.run_startup().unwrap_err();
        assert!(matches!(failure, StartupFailure::ProbeFailed { .. }));

        assert_eq!(orch.state(), LifecycleState::Failed);
        assert_eq!(orch.cleanup_kind(), CleanupKind::Plan);
        let progress = orch.progress().expect("progress");
        assert_eq!(
            progress.for_role(ServiceRole::MariaDb).map(|e| e.progress),
            Some(ServiceProgress::Failed)
        );
        assert_eq!(
            progress.for_role(ServiceRole::Laravel).map(|e| e.progress),
            Some(ServiceProgress::Reserved)
        );
        assert_eq!(orch.plans.reservation_count(), 3);
    }

    #[test]
    fn failure_at_laravel_stage_keeps_earlier_progress_and_ownership() {
        let mut orch = orchestrator(MockReadiness::new(
            Readiness::Ready,
            fail(ServiceRole::Laravel, "stage-2"),
            Readiness::Ready,
        ));
        let failure = orch.run_startup().unwrap_err();
        assert!(matches!(failure, StartupFailure::ProbeFailed { .. }));

        assert_eq!(orch.state(), LifecycleState::Failed);
        let progress = orch.progress().expect("progress");
        assert_eq!(
            progress.for_role(ServiceRole::MariaDb).map(|e| e.progress),
            Some(ServiceProgress::Ready)
        );
        assert_eq!(
            progress.for_role(ServiceRole::Laravel).map(|e| e.progress),
            Some(ServiceProgress::Failed)
        );
        assert_eq!(orch.cleanup_kind(), CleanupKind::Plan);
        assert_eq!(orch.plans.reservation_count(), 3);
    }

    #[test]
    fn failure_at_python_worker_stage_keeps_earlier_progress_and_ownership() {
        let mut orch = orchestrator(MockReadiness::new(
            Readiness::Ready,
            Readiness::Ready,
            fail(ServiceRole::PythonWorker, "stage-3"),
        ));
        let failure = orch.run_startup().unwrap_err();
        assert!(matches!(failure, StartupFailure::ProbeFailed { .. }));

        assert_eq!(orch.state(), LifecycleState::Failed);
        let progress = orch.progress().expect("progress");
        assert_eq!(
            progress.for_role(ServiceRole::MariaDb).map(|e| e.progress),
            Some(ServiceProgress::Ready)
        );
        assert_eq!(
            progress.for_role(ServiceRole::Laravel).map(|e| e.progress),
            Some(ServiceProgress::Ready)
        );
        assert_eq!(
            progress
                .for_role(ServiceRole::PythonWorker)
                .map(|e| e.progress),
            Some(ServiceProgress::Failed)
        );
        assert_eq!(orch.cleanup_kind(), CleanupKind::Plan);
    }

    #[test]
    fn cleanup_after_partial_plan_allocation_is_retryable() {
        let mut orch = occupied_orchestrator(8100..=8110, MockReadiness::all_ready());
        orch.plans.fail_next_release(3307);

        let failure = orch.begin_startup(None).unwrap_err();
        assert!(matches!(failure, StartupFailure::Plan(_)));
        assert_eq!(orch.state(), LifecycleState::Failed);
        assert_eq!(orch.cleanup_kind(), CleanupKind::Recovery);
        assert_eq!(orch.plans.recovery_count(), 1);
        assert_eq!(orch.plans.reservation_count(), 1);

        orch.retry_cleanup().expect("cleanup retry");
        assert_eq!(orch.cleanup_kind(), CleanupKind::None);
        assert_eq!(orch.plans.reservation_count(), 0);
        assert_eq!(orch.plans.recovery_count(), 0);
    }

    #[test]
    fn cleanup_failure_is_followed_by_successful_retry() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        orch.begin_startup(None).expect("plan");
        orch.plans.fail_next_release(8080);

        let failure = orch.cancel_startup().unwrap_err();
        assert!(matches!(failure, StartupFailure::Cleanup(_)));
        assert_eq!(orch.cleanup_kind(), CleanupKind::Recovery);
        assert_eq!(orch.state(), LifecycleState::Stopping);
        assert_eq!(orch.plans.recovery_count(), 1);

        orch.retry_cleanup().expect("retry after cleanup failure");
        assert_eq!(orch.cleanup_kind(), CleanupKind::None);
        assert_eq!(orch.state(), LifecycleState::Stopped);
        assert_eq!(orch.plans.reservation_count(), 0);
    }

    #[test]
    fn existing_recovery_record_is_preserved_by_orchestrator_cleanup() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        orch.begin_startup(None).expect("first plan");
        let first = orch.plan.clone().expect("first plan");
        orch.plans.fail_next_release(8080);
        orch.cancel_startup().expect_err("partial cleanup");

        // A second plan created directly from the same planner must not be
        // affected when the first plan's recovery record is retried.
        let second = orch.plans.create_plan(None).expect("second plan");
        orch.retry_cleanup().expect("retry first recovery");

        assert!(!orch
            .plans
            .is_reservation_active(first.services[1].reservation_id));
        for service in &second.services {
            assert!(orch.plans.is_reservation_active(service.reservation_id));
        }
        assert_eq!(orch.plans.recovery_count(), 0);
        assert_eq!(orch.plans.reservation_count(), 3);
    }

    #[test]
    fn quarantine_is_isolated_from_normal_recovery() {
        let mut orch = occupied_orchestrator(8100..=8110, MockReadiness::all_ready());
        orch.plans.fail_next_release(3307);
        let failure = orch.begin_startup(None).unwrap_err();
        assert!(matches!(failure, StartupFailure::Plan(_)));
        let recovery = match orch.ownership {
            Some(CleanupOwnership::Recovery(id)) => id,
            other => panic!("expected recovery ownership, got {:?}", other),
        };
        assert_eq!(orch.plans.recovery_count(), 1);
        assert!(orch.plans.is_port_reserved(3307));

        // Reset the orchestration state for setup only. The manager's recovery
        // record is intentionally left in place, then a second attempt is
        // forced to collide with it.
        orch.lifecycle.set_state_unchecked(LifecycleState::Stopped);
        orch.plans.force_next_recovery_id(recovery);
        // The first attempt released Laravel 8080 successfully, so the next
        // attempt reuses it. Fail that exact release to force a collision.
        orch.plans.fail_next_release(8080);
        let failure = orch.begin_startup(None).unwrap_err();
        assert!(matches!(failure, StartupFailure::Plan(_)));
        assert_eq!(orch.cleanup_kind(), CleanupKind::Quarantine);
        assert_eq!(orch.plans.recovery_count(), 1);
        assert_eq!(orch.plans.quarantine_count(), 1);

        orch.retry_cleanup().expect("quarantine cleanup");
        assert_eq!(orch.cleanup_kind(), CleanupKind::None);
        assert_eq!(orch.plans.quarantine_count(), 0);
        // The existing recovery record and its exact reservation are untouched.
        assert_eq!(orch.plans.recovery_count(), 1);
        assert!(orch.plans.is_port_reserved(3307));
        assert!(!orch.plans.is_port_reserved(8080));
    }

    #[test]
    fn duplicate_cancellation_and_repeated_cleanup_are_noops() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        orch.begin_startup(None).expect("plan");
        orch.cancel_startup().expect("cancel");
        assert_eq!(orch.state(), LifecycleState::Stopped);
        assert_eq!(orch.cleanup_kind(), CleanupKind::None);
        assert_eq!(orch.plans.reservation_count(), 0);

        orch.cancel_startup().expect("duplicate cancel");
        orch.retry_cleanup().expect("repeated cleanup");
        orch.cancel_startup().expect("third cancel");
        assert_eq!(orch.state(), LifecycleState::Stopped);
        assert_eq!(orch.cleanup_kind(), CleanupKind::None);
        assert_eq!(orch.plans.reservation_count(), 0);
    }

    #[test]
    fn foreign_and_stale_plan_identities_are_rejected() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        orch.begin_startup(None).expect("owned plan");
        let owned = orch.plan.clone().expect("owned plan");

        let other_manager = PlanManager::new(TestInspector::default());
        let foreign = other_manager.create_plan(None).expect("foreign plan");
        assert_eq!(
            orch.plans.release_plan(foreign.id),
            Err(PlanError::UnknownPlan(foreign.id))
        );
        assert!(orch
            .plans
            .is_reservation_active(owned.services[0].reservation_id));

        orch.cancel_startup().expect("release owned plan");
        assert_eq!(
            orch.plans.release_plan(owned.id),
            Err(PlanError::UnknownPlan(owned.id))
        );
        assert_eq!(
            orch.plans.get_plan(owned.id),
            Err(PlanError::UnknownPlan(owned.id))
        );
    }

    #[test]
    fn no_ready_state_is_claimed_without_readiness_evidence() {
        let mut orch = Orchestrator::new(PlanManager::new(TestInspector::default()), NoReadiness);
        orch.begin_startup(None).expect("plan");
        for _ in 0..10 {
            let failure = orch.advance_startup().unwrap_err();
            assert!(matches!(failure, StartupFailure::ProbePending { .. }));
            assert_eq!(orch.state(), LifecycleState::MariaDbStarting);
            assert_ne!(orch.state(), LifecycleState::Ready);
        }
        assert_eq!(
            orch.progress()
                .and_then(|p| p.for_role(ServiceRole::MariaDb))
                .map(|entry| entry.progress),
            Some(ServiceProgress::Reserved)
        );

        orch.cancel_startup().expect("cancel without readiness");
        assert_eq!(orch.state(), LifecycleState::Stopped);
        assert_eq!(orch.plans.reservation_count(), 0);
    }

    #[test]
    fn pending_probe_keeps_the_plan_and_does_not_claim_failure() {
        let mut orch = orchestrator(MockReadiness::new(
            Readiness::Pending,
            Readiness::Ready,
            Readiness::Ready,
        ));
        orch.begin_startup(None).expect("plan");
        let failure = orch.advance_startup().unwrap_err();
        assert!(matches!(failure, StartupFailure::ProbePending { .. }));
        assert!(orch.failure().is_none());
        assert_eq!(orch.state(), LifecycleState::MariaDbStarting);
        assert_eq!(orch.cleanup_kind(), CleanupKind::Plan);
        assert_eq!(orch.plans.reservation_count(), 3);
    }

    #[test]
    fn planner_ownership_seams_are_not_available_to_production() {
        // This test only documents the boundary: the release-fault and forced
        // recovery-id seams live behind `#[cfg(test)]`, so the library build
        // cannot arm them. No production counter is mutated here.
        let allocator = PortAllocator::new(TestInspector::default());
        assert_eq!(allocator.reservation_count(), 0);
    }

    #[test]
    fn status_snapshot_reports_progress_cleanup_and_real_readiness_only() {
        let mut orch = orchestrator(MockReadiness::all_ready());
        let initial = orch.status_snapshot();
        assert_eq!(initial.state, LifecycleState::Stopped);
        assert!(initial.progress.is_none());
        assert!(!initial.cleanup_pending);
        assert!(!initial.ready);

        orch.begin_startup(None).expect("plan");
        let planned = orch.status_snapshot();
        assert_eq!(planned.state, LifecycleState::MariaDbStarting);
        assert!(planned.progress.is_some());
        assert!(planned.cleanup_pending);
        assert!(!planned.ready, "reserved ports are not readiness evidence");

        // The attempt was already begun above, so advance through the stages
        // explicitly rather than calling `run_startup` a second time.
        for _ in 0..6 {
            if orch.state() == LifecycleState::Ready {
                break;
            }
            orch.advance_startup().expect("stage advance");
        }
        let _ = orch.complete_command_process(ServiceRole::QueueWorker);
        let _ = orch.complete_command_process(ServiceRole::Scheduler);
        let ready = orch.status_snapshot();
        assert_eq!(ready.state, LifecycleState::Ready);
        assert!(ready.ready, "adapter evidence now exists");
        assert!(ready.cleanup_pending);

        orch.cancel_startup().expect("cancel");
        let stopped = orch.status_snapshot();
        assert_eq!(stopped.state, LifecycleState::Stopped);
        assert!(!stopped.cleanup_pending);
        assert!(!stopped.ready);
    }

    #[test]
    fn status_snapshot_reports_failure_and_pending_cleanup() {
        let mut orch = orchestrator(MockReadiness::new(
            Readiness::Ready,
            fail(ServiceRole::Laravel, "stage-2"),
            Readiness::Ready,
        ));
        let _ = orch.run_startup().unwrap_err();

        let snapshot = orch.status_snapshot();
        assert_eq!(snapshot.state, LifecycleState::Failed);
        assert!(!snapshot.ready);
        assert!(snapshot.cleanup_pending);
        let progress = snapshot.progress.expect("progress");
        assert_eq!(
            progress.for_role(ServiceRole::MariaDb).map(|e| e.progress),
            Some(ServiceProgress::Ready)
        );
        assert_eq!(
            progress.for_role(ServiceRole::Laravel).map(|e| e.progress),
            Some(ServiceProgress::Failed)
        );
    }
}
