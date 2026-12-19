//! Stage 3C-2 internal startup-planning layer.
//!
//! This module composes the approved [`PortAllocator`] into a planning-only
//! API. It allocates one port for each runtime service in a fixed order Ã¢â‚¬â€
//! MariaDB, Laravel, Python Worker Ã¢â‚¬â€ and returns a complete, typed
//! [`StartupPlan`] only when all three reservations succeed.
//!
//! # Safety boundaries
//!
//! Planning performs **no** service lifecycle work. It never launches, stops,
//! restarts, adopts or terminates a process, never creates a listening socket,
//! and never changes firewall, Windows-service, Job Object or network state.
//! This module itself performs no IPC dispatch. The authenticated `start` and
//! `stop` dispatch in `server.rs` consumes plans through the canonical lifecycle.
//!
//! # Atomic planning and rollback
//!
//! A plan is created by allocating MariaDB, then Laravel, then the Python
//! Worker. If any allocation fails, every reservation created by that
//! attempted plan is released by its exact [`ReservationId`]; no other plan's
//! reservations are touched, and no partial plan is registered. The failure is
//! reported with the failed role and the underlying [`PortAllocationError`].
//!
//! Rollback is fail-closed. If releasing one of the attempt's own reservations
//! fails, the unreleased identifiers are kept in a private recovery record
//! identified by a [`RecoveryId`]. The attempt is never registered as an active
//! plan, and its reservations can be cleaned up later with
//! [`PlanManager::retry_recovery`].
//!
//! # Recovery records
//!
//! A recovery record is created for an incomplete creation attempt whose
//! rollback failed, and for a plan release that released only some of its
//! reservations. The record tracks which exact reservations were already
//! released and which remain held. Retrying cleanup only touches the remaining
//! identifiers, so an already released reservation is never released twice.
//! Records are private to the manager and every operation requires the exact
//! recovery identity; unknown, foreign and already completed identities are
//! rejected. A plan becomes [`StartupPlanState::Released`] only after all of its
//! reservations have been released.
//!
//! Recovery registration is collision-checked. A collision means the monotonic
//! generation invariant was violated: the existing record is left unchanged,
//! the attempted record is not registered as a normal recovery, and
//! [`PlanError::RecoveryIdCollision`] reports both records' outstanding
//! reservations. The attempted reservations are moved into a private
//! quarantine record with its own [`QuarantineId`] namespace and can be
//! cleaned up later with [`PlanManager::retry_quarantine`]. Collision handling
//! never releases or reassigns reservations and never touches the existing
//! record.
//!
//! # Coordination and concurrency
//!
//! One [`PlanManager`] owns one allocator and one plan book behind a single
//! mutex. The lock is held only for the planning, lookup or release operation
//! itself; no logging, file, IPC or unrelated work runs under it. A single
//! manager is intended to coordinate all planning in a helper process, so
//! concurrent planning requests cannot receive overlapping reservations.
//!
//! Reservations remain advisory in-memory bookkeeping, not OS ownership. A
//! bind race can still occur between planning and a future service bind, and
//! another process can take the port in that window.
//!
//! # Plan identity and stale plans
//!
//! A [`PlanId`] combines a process-unique manager identity with a
//! monotonically increasing plan generation. Manager identities come from a
//! process-wide atomic counter that never wraps; exhaustion fails closed.
//! Consequently plan identifiers from different managers cannot collide, and
//! identifiers are never reused. Only identifiers present in the active plan
//! book can be read or released: unknown, foreign, previously released and
//! stale identifiers are rejected without changing any reservation.
//!
//! Plans contain no secrets, tokens, credentials or environment values. The
//! creation timestamp is informational; it is not used for authorization or
//! stale-plan detection.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::auth;
use crate::port_alloc::{
    PortAllocationError, PortAllocator, PortInspector, ReleaseError, Reservation, ReservationId,
    ServiceRole, SystemPortInspector,
};

/// Fixed port-reservation planning order: MariaDB, Laravel, Python Worker.
///
/// This constant deliberately remains limited to roles that own a port. The
/// allocator can only reserve ports; command-based processes have no port and
/// must not be injected into a reservation plan.
pub const STARTUP_ROLE_ORDER: [ServiceRole; 3] = [
    ServiceRole::MariaDb,
    ServiceRole::Laravel,
    ServiceRole::PythonWorker,
];

/// Complete managed-process startup and shutdown order.
///
/// The three port-bound services start first in their dependency order. Only
/// after all three are ready does the helper launch the Laravel Queue Worker
/// and Laravel Scheduler, which depend on the database and Laravel runtime but
/// do not bind a port. Shutdown uses the reverse of this order.
pub const MANAGED_ROLE_ORDER: [ServiceRole; 5] = [
    ServiceRole::MariaDb,
    ServiceRole::Laravel,
    ServiceRole::PythonWorker,
    ServiceRole::QueueWorker,
    ServiceRole::Scheduler,
];

/// Opaque, manager-scoped identity of one startup plan.
///
/// The identifier combines the originating manager's process-unique identity
/// with that manager's monotonically increasing plan generation. It is not a
/// secret and is only meaningful to the manager that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanId {
    manager: u64,
    generation: u64,
}

impl PlanId {
    /// The opaque identity of the manager that issued this plan.
    pub fn manager_id(self) -> u64 {
        self.manager
    }

    /// The manager-scoped generation of this plan.
    pub fn generation(self) -> u64 {
        self.generation
    }
}

/// Lifecycle state recorded on a startup plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartupPlanState {
    /// Registered in the manager's active plan book and usable for startup.
    Active,
    /// A release attempt failed partway through. The plan is no longer usable
    /// for startup, but it owns unreleased reservations that remain tracked for
    /// recovery.
    ReleaseIncomplete,
    /// Every reservation was released; the plan is no longer active.
    Released,
}

impl StartupPlanState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::ReleaseIncomplete => "release-incomplete",
            Self::Released => "released",
        }
    }
}

/// One role, port and reservation in a startup plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedService {
    pub role: ServiceRole,
    pub port: u16,
    /// Exact reservation minted by the plan manager's allocator.
    pub reservation_id: ReservationId,
}

impl PlannedService {
    fn from_reservation(reservation: &Reservation) -> Self {
        Self {
            role: reservation.role,
            port: reservation.port,
            reservation_id: reservation.id,
        }
    }
}

/// Complete, typed startup plan for the three runtime services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupPlan {
    pub id: PlanId,
    /// Manager-scoped plan generation; equals `id.generation()`.
    pub generation: u64,
    /// Informational wall-clock creation time; never used for authorization.
    pub created_unix_ms: u64,
    pub state: StartupPlanState,
    /// Always exactly three entries in [`STARTUP_ROLE_ORDER`] order.
    pub services: [PlannedService; 3],
}

/// One reservation that could not be released during rollback or plan release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFailure {
    pub role: ServiceRole,
    pub reservation_id: ReservationId,
    pub error: ReleaseError,
}

/// Opaque identity of one internal recovery record.
///
/// A record is identified by the manager identity and the plan generation
/// consumed by the attempt it belongs to. Generations are never reused, so a
/// recovery identity is unique within a manager and cannot collide with a
/// different attempt or plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecoveryId {
    manager: u64,
    generation: u64,
}

impl RecoveryId {
    /// The opaque identity of the manager that issued this recovery record.
    pub fn manager_id(self) -> u64 {
        self.manager
    }

    /// The manager-scoped generation of the attempt this record belongs to.
    pub fn generation(self) -> u64 {
        self.generation
    }
}

/// Opaque identity of one quarantined collision attempt.
///
/// A recovery collision means an attempted record could not be registered
/// because its [`RecoveryId`] was already in use. The attempted ownership is
/// moved into a quarantine record instead of being dropped. Quarantine
/// identities live in a namespace separate from [`RecoveryId`]: the same
/// numeric generation always refers to a different entity, so a quarantine
/// identity can never be used to clean up an existing recovery record.
///
/// The generation is the attempted plan's own consumed generation. Generations
/// are consumed exactly once per attempt, so at most one quarantine record can
/// exist per manager generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuarantineId {
    manager: u64,
    generation: u64,
}

impl QuarantineId {
    /// The opaque identity of the manager that quarantined this attempt.
    pub fn manager_id(self) -> u64 {
        self.manager
    }

    /// The attempted plan generation this quarantine belongs to.
    pub fn generation(self) -> u64 {
        self.generation
    }
}

/// Why a recovery record exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOrigin {
    /// A `create_plan` attempt failed after acquiring reservations, and at
    /// least one of those reservations could not be released during rollback.
    IncompleteCreation,
    /// A `release_plan` call released some reservations but could not release
    /// all of them.
    PartialRelease,
}

/// Private ownership record for reservations that are still held.
///
/// Records are owned by [`PlanInner`] and are never exposed directly. Callers
/// only ever receive the opaque [`RecoveryId`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct RecoveryRecord {
    id: RecoveryId,
    plan_id: PlanId,
    origin: RecoveryOrigin,
    /// Reservations that still need to be released, in startup role order.
    outstanding: Vec<PlannedService>,
    /// Reservations already released from this record, in release order.
    released: Vec<PlannedService>,
}

/// Private ownership record for an attempt rejected by a recovery collision.
///
/// The existing recovery record keeps its own reservations. This record owns
/// only the attempted attempt's reservations, so cleanup can never touch the
/// record it collided with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct QuarantineRecord {
    id: QuarantineId,
    attempted_plan_id: PlanId,
    origin: RecoveryOrigin,
    /// Reservations that still need to be released, in startup role order.
    outstanding: Vec<PlannedService>,
    /// Reservations already released from this record, in release order.
    released: Vec<PlannedService>,
}

/// Details of a recovery-identity collision.
///
/// A collision means the monotonic generation invariant was violated. The
/// existing record is left untouched and the attempted record is not
/// registered. Both records' outstanding reservations are reported so no
/// ownership information is silently lost, and the attempted reservations are
/// moved into a quarantine record identified by `quarantine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCollision {
    pub recovery_id: RecoveryId,
    pub existing_plan_id: PlanId,
    pub existing_origin: RecoveryOrigin,
    pub existing_outstanding: Vec<PlannedService>,
    pub attempted_plan_id: PlanId,
    pub attempted_origin: RecoveryOrigin,
    pub attempted_outstanding: Vec<PlannedService>,
    pub attempted_released: Vec<PlannedService>,
    /// Quarantine identity that owns the attempted reservations, or `None` if
    /// the attempted generation already had a quarantine record. In that
    /// unreachable case the existing quarantine is preserved and the attempted
    /// ownership is still reported in this collision.
    pub quarantine: Option<QuarantineId>,
}

/// Successful cleanup of a recovery record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub recovery_id: RecoveryId,
    pub plan_id: PlanId,
    /// Reservations released by this recovery call.
    pub released: Vec<PlannedService>,
    /// The fully released plan, present only when recovery completed a
    /// partially released plan.
    pub plan: Option<StartupPlan>,
}

/// Successful cleanup of a quarantined collision attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineOutcome {
    pub quarantine_id: QuarantineId,
    pub attempted_plan_id: PlanId,
    /// Reservations released by this cleanup call.
    pub released: Vec<PlannedService>,
    /// The attempted plan, present only when quarantine cleanup completed a
    /// partially released plan that was rejected by a collision.
    pub plan: Option<StartupPlan>,
}

/// Structured planning, lookup, release and recovery failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// A role failed to allocate. Reservations created earlier in this
    /// attempted plan were released by their exact identifiers. If any release
    /// failed, `recovery` identifies the private record holding the unreleased
    /// reservations.
    AllocationFailed {
        failed_role: ServiceRole,
        error: PortAllocationError,
        rollback_failures: Vec<ReleaseFailure>,
        recovery: Option<RecoveryId>,
    },
    /// The identifier is unknown, stale, already released or foreign.
    UnknownPlan(PlanId),
    /// The plan exists but is not usable for startup, for example because a
    /// release attempt failed partway through.
    PlanNotActive {
        plan_id: PlanId,
        state: StartupPlanState,
    },
    /// The manager could not obtain a process-unique identity.
    PlanIdentityExhausted,
    /// No further plan generations are available.
    PlanGenerationExhausted,
    /// One or more of the plan's own reservations could not be released. The
    /// plan is no longer usable for startup, remains owned by the manager and
    /// is tracked by `recovery` for a later cleanup retry.
    ReservationReleaseFailed {
        plan_id: PlanId,
        state: StartupPlanState,
        failures: Vec<ReleaseFailure>,
        recovery: RecoveryId,
    },
    /// The recovery identifier is unknown, foreign or already completed.
    UnknownRecovery(RecoveryId),
    /// A new recovery record could not be registered because its identity is
    /// already in use. This indicates a violated generation invariant. The
    /// existing record is left unchanged, the attempted record is not
    /// registered as a normal recovery, and both records' outstanding
    /// reservations are reported. The attempted reservations are quarantined
    /// and can be cleaned up with [`PlanManager::retry_quarantine`].
    RecoveryIdCollision(Box<RecoveryCollision>),
    /// The quarantine identifier is unknown, foreign or already completed.
    UnknownQuarantine(QuarantineId),
    /// A quarantine cleanup released some reservations but not all of them.
    /// The quarantine record remains available for another retry.
    QuarantineIncomplete {
        quarantine_id: QuarantineId,
        attempted_plan_id: PlanId,
        failures: Vec<ReleaseFailure>,
        outstanding: Vec<PlannedService>,
    },
    /// A cleanup retry released some reservations but not all of them. The
    /// record remains available for another retry.
    RecoveryIncomplete {
        recovery_id: RecoveryId,
        plan_id: PlanId,
        failures: Vec<ReleaseFailure>,
        outstanding: Vec<PlannedService>,
    },
    /// The internal mutex was poisoned by a panic in another caller.
    LockPoisoned,
}

/// Process-wide plan-manager identity counter. Starts at one so zero is never
/// a valid identity, and `checked_add` prevents wrap at `u64::MAX`.
static NEXT_PLAN_MANAGER_IDENTITY: AtomicU64 = AtomicU64::new(1);

/// Issues a process-unique manager identity, or `None` at exhaustion.
///
/// Identities are never reused: the counter only advances through a checked
/// add, and the final `u64::MAX` step fails closed instead of wrapping to
/// zero. The compare-exchange loop keeps concurrent construction unique.
fn next_plan_manager_identity() -> Option<u64> {
    let mut current = NEXT_PLAN_MANAGER_IDENTITY.load(Ordering::SeqCst);
    loop {
        let next = current.checked_add(1)?;
        match NEXT_PLAN_MANAGER_IDENTITY.compare_exchange_weak(
            current,
            next,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return Some(current),
            Err(observed) => current = observed,
        }
    }
}

/// Allocator, plan book and private recovery records under one narrow mutex.
struct PlanInner<I: PortInspector> {
    allocator: PortAllocator<I>,
    /// Manager identity, or `None` when identity allocation was exhausted.
    identity: Option<u64>,
    next_plan_generation: u64,
    /// Active and partially released plans. Fully released plans are removed.
    plans: BTreeMap<PlanId, StartupPlan>,
    /// Private ownership records for reservations that could not be released.
    recoveries: BTreeMap<RecoveryId, RecoveryRecord>,
    /// Private ownership records for attempts rejected by a recovery-identity
    /// collision. Kept in a separate namespace from `recoveries`.
    quarantines: BTreeMap<QuarantineId, QuarantineRecord>,
    /// Test-only one-shot release fault, keyed by port. Production builds have
    /// no such field, so no production check is weakened.
    #[cfg(test)]
    release_faults: std::collections::BTreeSet<u16>,
    /// Test-only log of exact release attempts.
    #[cfg(test)]
    release_calls: Vec<ReservationId>,
    /// Test-only override for the next recovery identity, used to exercise
    /// collision handling without modifying production counters.
    #[cfg(test)]
    forced_recovery_id: Option<RecoveryId>,
}

impl<I: PortInspector> PlanInner<I> {
    /// Releases one exact reservation, recording the attempt in tests.
    ///
    /// The test-only fault is consumed on first use and leaves the reservation
    /// held, which makes recovery paths deterministic without changing the
    /// production release path.
    fn release_one(&mut self, id: ReservationId) -> Result<Reservation, ReleaseError> {
        #[cfg(test)]
        self.release_calls.push(id);
        #[cfg(test)]
        if let Some(port) = self.allocator.reservation(id).map(|r| r.port) {
            if self.release_faults.remove(&port) {
                return Err(ReleaseError::UnknownReservation(id));
            }
        }
        self.allocator.release(id)
    }

    /// Recovery identity derived from the attempt's consumed plan generation.
    fn recovery_id(plan_id: PlanId) -> RecoveryId {
        RecoveryId {
            manager: plan_id.manager,
            generation: plan_id.generation,
        }
    }

    /// Consumes a test-only recovery-identity override when present. Production
    /// builds always derive the identity from the consumed plan generation.
    fn next_recovery_id(&mut self, plan_id: PlanId) -> RecoveryId {
        #[cfg(test)]
        if let Some(forced) = self.forced_recovery_id.take() {
            return forced;
        }
        Self::recovery_id(plan_id)
    }

    /// Registers a recovery record only when its identity is unused.
    ///
    /// On collision the existing record is untouched, the attempted ownership
    /// is moved into a quarantine record, and a structured collision error is
    /// returned. The attempted record is never registered as a normal recovery
    /// and no successful registration is claimed.
    fn register_recovery(&mut self, record: RecoveryRecord) -> Result<(), PlanError> {
        if self.recoveries.contains_key(&record.id) {
            let existing = self
                .recoveries
                .get(&record.id)
                .cloned()
                .expect("collision requires an existing recovery record");
            let quarantine = self.quarantine_attempt(&record);
            return Err(PlanError::RecoveryIdCollision(Box::new(
                RecoveryCollision {
                    recovery_id: record.id,
                    existing_plan_id: existing.plan_id,
                    existing_origin: existing.origin,
                    existing_outstanding: existing.outstanding,
                    attempted_plan_id: record.plan_id,
                    attempted_origin: record.origin,
                    attempted_outstanding: record.outstanding,
                    attempted_released: record.released,
                    quarantine,
                },
            )));
        }
        self.recoveries.insert(record.id, record);
        Ok(())
    }

    /// Moves a rejected attempt into a quarantine record.
    ///
    /// The quarantine identity is derived from the attempted plan generation,
    /// which is consumed exactly once per attempt, so it cannot collide with
    /// the existing recovery record or with another quarantine in reachable
    /// code. If a quarantine with the same identity already exists, it is left
    /// untouched and `None` is returned; the attempted ownership is still
    /// reported in the collision error.
    fn quarantine_attempt(&mut self, record: &RecoveryRecord) -> Option<QuarantineId> {
        let id = QuarantineId {
            manager: record.plan_id.manager,
            generation: record.plan_id.generation,
        };
        if self.quarantines.contains_key(&id) {
            debug_assert!(false, "quarantine identity reused for one generation");
            return None;
        }
        self.quarantines.insert(
            id,
            QuarantineRecord {
                id,
                attempted_plan_id: record.plan_id,
                origin: record.origin,
                outstanding: record.outstanding.clone(),
                released: record.released.clone(),
            },
        );
        Some(id)
    }
}

/// Planning-only coordinator for the three runtime service roles.
///
/// A single instance is intended to coordinate all planning in one helper
/// process. The manager owns its allocator; reservation and plan identifiers
/// are scoped to this instance and are never persisted.
pub struct PlanManager<I: PortInspector> {
    inner: Mutex<PlanInner<I>>,
}

impl<I: PortInspector> PlanManager<I> {
    pub fn new(inspector: I) -> Self {
        Self {
            inner: Mutex::new(PlanInner {
                allocator: PortAllocator::new(inspector),
                identity: next_plan_manager_identity(),
                next_plan_generation: 0,
                plans: BTreeMap::new(),
                recoveries: BTreeMap::new(),
                quarantines: BTreeMap::new(),
                #[cfg(test)]
                release_faults: std::collections::BTreeSet::new(),
                #[cfg(test)]
                release_calls: Vec::new(),
                #[cfg(test)]
                forced_recovery_id: None,
            }),
        }
    }

    /// Test seam: builds a manager with an explicit identity state so identity
    /// exhaustion can be exercised without touching the process-wide counter.
    #[cfg(test)]
    fn with_identity(inspector: I, identity: Option<u64>) -> Self {
        Self {
            inner: Mutex::new(PlanInner {
                allocator: PortAllocator::new(inspector),
                identity,
                next_plan_generation: 0,
                plans: BTreeMap::new(),
                recoveries: BTreeMap::new(),
                quarantines: BTreeMap::new(),
                release_faults: std::collections::BTreeSet::new(),
                release_calls: Vec::new(),
                forced_recovery_id: None,
            }),
        }
    }

    /// Test seam: forces the next recovery identity so collision handling can
    /// be exercised deterministically without touching production counters.
    /// Visible to in-crate orchestration tests only; absent from production.
    #[cfg(test)]
    pub fn force_next_recovery_id(&self, id: RecoveryId) {
        self.inner
            .lock()
            .expect("plan manager lock")
            .forced_recovery_id = Some(id);
    }

    /// Test seam: arms a one-shot release failure for `port`. Used by
    /// orchestration tests to exercise partial cleanup deterministically.
    /// Production builds have no such entry point.
    #[cfg(test)]
    pub fn fail_next_release(&self, port: u16) {
        self.inner
            .lock()
            .expect("plan manager lock")
            .release_faults
            .insert(port);
    }

    fn lock(&self) -> Result<MutexGuard<'_, PlanInner<I>>, PlanError> {
        self.inner.lock().map_err(|_| PlanError::LockPoisoned)
    }

    /// Read-only diagnostics recover a poisoned lock; they mutate nothing.
    fn read(&self) -> MutexGuard<'_, PlanInner<I>> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Allocates MariaDB, Laravel and Python Worker ports, in that order, and
    /// returns one complete plan only when all three reservations succeed.
    ///
    /// On failure every reservation created by this attempt is released by its
    /// exact identifier. If a release fails, the unreleased reservations are
    /// preserved in a private recovery record and the returned error carries
    /// its [`RecoveryId`]. If that identity collides with an existing record,
    /// the existing record is untouched, the attempted reservations are
    /// quarantined, and [`PlanError::RecoveryIdCollision`] is returned
    /// instead. No partial plan is registered as active.
    pub fn create_plan(
        &self,
        preferred_mariadb_port: Option<u16>,
    ) -> Result<StartupPlan, PlanError> {
        let mut inner = self.lock()?;
        let manager = inner.identity.ok_or(PlanError::PlanIdentityExhausted)?;

        // Consume a generation even on failure so a plan identifier is never
        // reused, including after an incomplete attempt.
        let generation = inner
            .next_plan_generation
            .checked_add(1)
            .ok_or(PlanError::PlanGenerationExhausted)?;
        inner.next_plan_generation = generation;

        let mut reservations: Vec<Reservation> = Vec::with_capacity(STARTUP_ROLE_ORDER.len());
        for role in STARTUP_ROLE_ORDER {
            let preferred = if role == ServiceRole::MariaDb {
                preferred_mariadb_port
            } else {
                None
            };
            match inner.allocator.allocate(role, preferred) {
                Ok(reservation) => reservations.push(reservation),
                Err(error) => {
                    let plan_id = PlanId {
                        manager,
                        generation,
                    };
                    let mut released = Vec::new();
                    let mut rollback_failures = Vec::new();
                    let mut outstanding = Vec::new();
                    for reservation in reservations.iter().rev() {
                        match inner.release_one(reservation.id) {
                            Ok(_) => released.push(PlannedService::from_reservation(reservation)),
                            Err(release_error) => {
                                rollback_failures.push(ReleaseFailure {
                                    role: reservation.role,
                                    reservation_id: reservation.id,
                                    error: release_error,
                                });
                                outstanding.push(PlannedService::from_reservation(reservation));
                            }
                        }
                    }

                    let recovery = if rollback_failures.is_empty() {
                        None
                    } else {
                        // Keep the record in startup role order for deterministic
                        // inspection and retry. Only the exact reservations that
                        // this attempt acquired are recorded.
                        outstanding.reverse();
                        let recovery_id = inner.next_recovery_id(plan_id);
                        let record = RecoveryRecord {
                            id: recovery_id,
                            plan_id,
                            origin: RecoveryOrigin::IncompleteCreation,
                            outstanding,
                            released,
                        };
                        match inner.register_recovery(record) {
                            Ok(()) => Some(recovery_id),
                            // A collision is fail-closed: the existing record
                            // is untouched and the attempted ownership is
                            // quarantined inside the manager.
                            Err(error) => return Err(error),
                        }
                    };

                    return Err(PlanError::AllocationFailed {
                        failed_role: role,
                        error,
                        rollback_failures,
                        recovery,
                    });
                }
            }
        }

        debug_assert_eq!(reservations.len(), STARTUP_ROLE_ORDER.len());
        let plan = StartupPlan {
            id: PlanId {
                manager,
                generation,
            },
            generation,
            created_unix_ms: auth::now_unix_ms(),
            state: StartupPlanState::Active,
            services: [
                PlannedService::from_reservation(&reservations[0]),
                PlannedService::from_reservation(&reservations[1]),
                PlannedService::from_reservation(&reservations[2]),
            ],
        };
        inner.plans.insert(plan.id, plan.clone());
        Ok(plan)
    }

    /// Reads an active plan. Unknown, foreign, stale and released identifiers
    /// are rejected with [`PlanError::UnknownPlan`]. A plan whose release was
    /// incomplete is rejected with [`PlanError::PlanNotActive`].
    pub fn get_plan(&self, id: PlanId) -> Result<StartupPlan, PlanError> {
        let inner = self.lock()?;
        if inner.identity != Some(id.manager) {
            return Err(PlanError::UnknownPlan(id));
        }
        match inner.plans.get(&id) {
            Some(plan) if plan.state == StartupPlanState::Active => Ok(plan.clone()),
            Some(plan) => Err(PlanError::PlanNotActive {
                plan_id: id,
                state: plan.state,
            }),
            None => Err(PlanError::UnknownPlan(id)),
        }
    }

    /// Releases an active plan and its own reservations by exact identifier.
    ///
    /// Foreign, unknown, stale and already released identifiers are rejected
    /// before anything is touched. A plan whose release was already incomplete
    /// is rejected with [`PlanError::PlanNotActive`] and must be completed
    /// through [`PlanManager::retry_recovery`]. Duplicate release of a fully
    /// released plan is deterministic: it returns [`PlanError::UnknownPlan`]
    /// and changes nothing. If the partial-release recovery identity collides
    /// with an existing record, the existing record is untouched, the plan
    /// remains `ReleaseIncomplete`, the attempted reservations are quarantined,
    /// and [`PlanError::RecoveryIdCollision`] is returned.
    pub fn release_plan(&self, id: PlanId) -> Result<StartupPlan, PlanError> {
        let mut inner = self.lock()?;
        if inner.identity != Some(id.manager) {
            return Err(PlanError::UnknownPlan(id));
        }
        let plan = inner
            .plans
            .get(&id)
            .cloned()
            .ok_or(PlanError::UnknownPlan(id))?;
        if plan.state != StartupPlanState::Active {
            return Err(PlanError::PlanNotActive {
                plan_id: id,
                state: plan.state,
            });
        }

        // Release only the identifiers recorded on this plan, newest first.
        let mut released = Vec::new();
        let mut failures = Vec::new();
        let mut outstanding = Vec::new();
        for service in plan.services.iter().rev() {
            match inner.release_one(service.reservation_id) {
                Ok(_) => released.push(service.clone()),
                Err(error) => {
                    failures.push(ReleaseFailure {
                        role: service.role,
                        reservation_id: service.reservation_id,
                        error,
                    });
                    outstanding.push(service.clone());
                }
            }
        }

        if failures.is_empty() {
            inner.plans.remove(&id);
            let mut released_plan = plan;
            released_plan.state = StartupPlanState::Released;
            return Ok(released_plan);
        }

        // Keep the plan's ownership record but make it unusable for startup.
        // Track exactly which reservations were released and which remain held.
        outstanding.reverse();
        let recovery_id = inner.next_recovery_id(id);
        let record = RecoveryRecord {
            id: recovery_id,
            plan_id: id,
            origin: RecoveryOrigin::PartialRelease,
            outstanding,
            released,
        };
        if let Some(stored) = inner.plans.get_mut(&id) {
            stored.state = StartupPlanState::ReleaseIncomplete;
        }
        match inner.register_recovery(record) {
            Ok(()) => Err(PlanError::ReservationReleaseFailed {
                plan_id: id,
                state: StartupPlanState::ReleaseIncomplete,
                failures,
                recovery: recovery_id,
            }),
            // A collision is fail-closed: the existing record is untouched, the
            // plan remains ReleaseIncomplete, and the attempted ownership is
            // quarantined inside the manager.
            Err(error) => Err(error),
        }
    }

    /// Retries cleanup for a private recovery record.
    ///
    /// Only the exact reservations still recorded as outstanding are released.
    /// Already released reservations are never touched again. Unknown, foreign
    /// and already completed identities are rejected. A successful retry
    /// removes the record; if it belonged to a partially released plan, that
    /// plan then becomes fully [`StartupPlanState::Released`].
    pub fn retry_recovery(&self, id: RecoveryId) -> Result<RecoveryOutcome, PlanError> {
        let mut inner = self.lock()?;
        if inner.identity != Some(id.manager) {
            return Err(PlanError::UnknownRecovery(id));
        }
        let record = inner
            .recoveries
            .get(&id)
            .cloned()
            .ok_or(PlanError::UnknownRecovery(id))?;
        let plan_id = record.plan_id;

        let mut released = Vec::new();
        let mut failures = Vec::new();
        let mut outstanding = Vec::new();
        for service in &record.outstanding {
            match inner.release_one(service.reservation_id) {
                Ok(_) => released.push(service.clone()),
                Err(error) => {
                    failures.push(ReleaseFailure {
                        role: service.role,
                        reservation_id: service.reservation_id,
                        error,
                    });
                    outstanding.push(service.clone());
                }
            }
        }

        if !failures.is_empty() {
            let mut updated = record;
            updated.outstanding = outstanding.clone();
            updated.released.extend(released);
            inner.recoveries.insert(id, updated);
            return Err(PlanError::RecoveryIncomplete {
                recovery_id: id,
                plan_id,
                failures,
                outstanding,
            });
        }

        inner.recoveries.remove(&id);
        let plan = match record.origin {
            RecoveryOrigin::IncompleteCreation => None,
            RecoveryOrigin::PartialRelease => inner.plans.remove(&plan_id).map(|mut plan| {
                plan.state = StartupPlanState::Released;
                plan
            }),
        };
        Ok(RecoveryOutcome {
            recovery_id: id,
            plan_id,
            released,
            plan,
        })
    }

    /// Retries cleanup for a quarantine record created by a recovery-identity
    /// collision.
    ///
    /// Only the exact reservations still recorded as outstanding are released.
    /// Already released reservations are never touched again, and reservations
    /// owned by the existing recovery record or any other plan are never
    /// touched. Unknown, foreign and already completed quarantine identities
    /// are rejected. A successful retry removes only the quarantine record; if
    /// the attempted attempt was a partially released plan, that plan then
    /// becomes fully [`StartupPlanState::Released`].
    pub fn retry_quarantine(&self, id: QuarantineId) -> Result<QuarantineOutcome, PlanError> {
        let mut inner = self.lock()?;
        if inner.identity != Some(id.manager) {
            return Err(PlanError::UnknownQuarantine(id));
        }
        let record = inner
            .quarantines
            .get(&id)
            .cloned()
            .ok_or(PlanError::UnknownQuarantine(id))?;
        let attempted_plan_id = record.attempted_plan_id;

        let mut released = Vec::new();
        let mut failures = Vec::new();
        let mut outstanding = Vec::new();
        for service in &record.outstanding {
            match inner.release_one(service.reservation_id) {
                Ok(_) => released.push(service.clone()),
                Err(error) => {
                    failures.push(ReleaseFailure {
                        role: service.role,
                        reservation_id: service.reservation_id,
                        error,
                    });
                    outstanding.push(service.clone());
                }
            }
        }

        if !failures.is_empty() {
            let mut updated = record;
            updated.outstanding = outstanding.clone();
            updated.released.extend(released);
            inner.quarantines.insert(id, updated);
            return Err(PlanError::QuarantineIncomplete {
                quarantine_id: id,
                attempted_plan_id,
                failures,
                outstanding,
            });
        }

        inner.quarantines.remove(&id);
        let plan = match record.origin {
            RecoveryOrigin::IncompleteCreation => None,
            RecoveryOrigin::PartialRelease => {
                inner.plans.remove(&attempted_plan_id).map(|mut plan| {
                    plan.state = StartupPlanState::Released;
                    plan
                })
            }
        };
        Ok(QuarantineOutcome {
            quarantine_id: id,
            attempted_plan_id,
            released,
            plan,
        })
    }

    /// Number of active plans. A partially released plan is tracked as a
    /// recovery record and does not count as active.
    pub fn plan_count(&self) -> usize {
        self.read()
            .plans
            .values()
            .filter(|plan| plan.state == StartupPlanState::Active)
            .count()
    }

    /// Number of private recovery records awaiting cleanup.
    pub fn recovery_count(&self) -> usize {
        self.read().recoveries.len()
    }

    /// Number of private quarantine records awaiting cleanup.
    pub fn quarantine_count(&self) -> usize {
        self.read().quarantines.len()
    }

    /// Number of in-memory port reservations currently held by the manager.
    pub fn reservation_count(&self) -> usize {
        self.read().allocator.reservation_count()
    }

    /// Whether the manager's allocator currently reserves `port`.
    pub fn is_port_reserved(&self, port: u16) -> bool {
        self.read().allocator.is_port_reserved(port)
    }

    /// Whether a reservation identifier is still held by the manager.
    pub fn is_reservation_active(&self, id: ReservationId) -> bool {
        self.read().allocator.reservation(id).is_some()
    }
}

impl PlanManager<SystemPortInspector> {
    /// Manager backed by the real read-only TCP listener table.
    pub fn system() -> Self {
        Self::new(SystemPortInspector)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::{ListenerInfo, PortInspectionError};
    use std::collections::BTreeSet;
    use std::ops::RangeInclusive;
    use std::sync::{Arc, Barrier};
    use std::thread;

    /// Deterministic listener data for planning tests.
    #[derive(Default)]
    struct SyntheticInspector {
        listeners: BTreeMap<u16, Vec<ListenerInfo>>,
        failures: BTreeSet<u16>,
    }

    impl SyntheticInspector {
        fn with_listener(mut self, port: u16, address: &str) -> Self {
            self.listeners.entry(port).or_default().push(ListenerInfo {
                port,
                address: address.parse().expect("synthetic address"),
                owning_pid: 4242,
            });
            self
        }

        fn failing_on(mut self, port: u16) -> Self {
            self.failures.insert(port);
            self
        }
    }

    impl PortInspector for SyntheticInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            if self.failures.contains(&port) {
                return Err(PortInspectionError::InspectionFailed(format!(
                    "synthetic inspection failure for {}",
                    port
                )));
            }
            Ok(self.listeners.get(&port).cloned().unwrap_or_default())
        }
    }

    fn manager(inspector: SyntheticInspector) -> PlanManager<SyntheticInspector> {
        PlanManager::new(inspector)
    }

    fn occupied(range: RangeInclusive<u16>) -> SyntheticInspector {
        let mut inspector = SyntheticInspector::default();
        for port in range {
            inspector = inspector.with_listener(port, "127.0.0.1");
        }
        inspector
    }

    /// Extracts a structured allocation failure for assertions.
    fn allocation_failure(
        error: PlanError,
    ) -> (
        ServiceRole,
        PortAllocationError,
        Vec<ReleaseFailure>,
        Option<RecoveryId>,
    ) {
        match error {
            PlanError::AllocationFailed {
                failed_role,
                error,
                rollback_failures,
                recovery,
            } => (failed_role, error, rollback_failures, recovery),
            other => panic!("expected allocation failure, got {:?}", other),
        }
    }

    #[test]
    fn role_order_matches_allocator_roles() {
        assert_eq!(STARTUP_ROLE_ORDER, ServiceRole::ALL);
        assert_eq!(
            STARTUP_ROLE_ORDER.map(|role| role.as_str()),
            ["mariadb", "laravel", "python-worker"]
        );
    }

    #[test]
    fn complete_plan_has_three_services_in_order_with_distinct_ports() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("startup plan");

        assert_eq!(plan.state, StartupPlanState::Active);
        assert!(plan.id.manager_id() > 0);
        assert_eq!(plan.generation, plan.id.generation());
        assert!(plan.created_unix_ms > 0);

        assert_eq!(plan.services[0].role, ServiceRole::MariaDb);
        assert_eq!(plan.services[1].role, ServiceRole::Laravel);
        assert_eq!(plan.services[2].role, ServiceRole::PythonWorker);
        assert_eq!(plan.services[0].port, 3307);
        assert_eq!(plan.services[1].port, 8080);
        assert_eq!(plan.services[2].port, 8100);

        let ports: BTreeSet<u16> = plan.services.iter().map(|service| service.port).collect();
        assert_eq!(ports.len(), 3, "each role must receive a distinct port");
        for service in &plan.services {
            assert!(
                service.role.port_range().contains(&service.port),
                "{} on non-approved port {}",
                service.role.as_str(),
                service.port
            );
            assert!(manager.is_port_reserved(service.port));
            assert!(manager.is_reservation_active(service.reservation_id));
        }

        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
        assert_eq!(manager.get_plan(plan.id), Ok(plan.clone()));
    }

    #[test]
    fn complete_plan_ids_are_unique_and_active() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        let second = manager.create_plan(None).expect("second plan");

        assert_ne!(first.id, second.id);
        assert_eq!(first.id.manager_id(), second.id.manager_id());
        assert_eq!(second.id.generation(), first.id.generation() + 1);

        let reservation_ids: BTreeSet<ReservationId> = first
            .services
            .iter()
            .chain(second.services.iter())
            .map(|service| service.reservation_id)
            .collect();
        assert_eq!(reservation_ids.len(), 6, "reservation ids must be unique");

        assert_eq!(manager.plan_count(), 2);
        assert_eq!(manager.reservation_count(), 6);
        assert!(manager.get_plan(first.id).is_ok());
        assert!(manager.get_plan(second.id).is_ok());
    }

    #[test]
    fn busy_mariadb_range_fails_without_partial_plan() {
        let manager = manager(occupied(3307..=3317));
        let (role, error, rollback, recovery) =
            allocation_failure(manager.create_plan(None).unwrap_err());

        assert_eq!(role, ServiceRole::MariaDb);
        assert_eq!(
            error,
            PortAllocationError::RangeExhausted {
                role: ServiceRole::MariaDb
            }
        );
        assert!(rollback.is_empty());
        assert!(
            recovery.is_none(),
            "successful rollback must leave no record"
        );
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert!(!manager.is_port_reserved(8080));
        assert!(!manager.is_port_reserved(8100));
    }

    #[test]
    fn busy_laravel_range_releases_mariadb_reservation() {
        let manager = manager(occupied(8080..=8090));
        let (role, error, rollback, recovery) =
            allocation_failure(manager.create_plan(None).unwrap_err());

        assert_eq!(role, ServiceRole::Laravel);
        assert_eq!(
            error,
            PortAllocationError::RangeExhausted {
                role: ServiceRole::Laravel
            }
        );
        assert!(rollback.is_empty());
        assert!(
            recovery.is_none(),
            "successful rollback must leave no record"
        );
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert!(
            !manager.is_port_reserved(3307),
            "MariaDB reservation must be rolled back"
        );
    }

    #[test]
    fn busy_worker_range_releases_both_earlier_reservations() {
        let manager = manager(occupied(8100..=8110));
        let (role, error, rollback, recovery) =
            allocation_failure(manager.create_plan(None).unwrap_err());

        assert_eq!(role, ServiceRole::PythonWorker);
        assert_eq!(
            error,
            PortAllocationError::RangeExhausted {
                role: ServiceRole::PythonWorker
            }
        );
        assert!(rollback.is_empty());
        assert!(
            recovery.is_none(),
            "successful rollback must leave no record"
        );
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert!(!manager.is_port_reserved(3307));
        assert!(!manager.is_port_reserved(8080));
    }

    #[test]
    fn inspection_errors_fail_closed_and_roll_back() {
        // Laravel inspection failure must release the earlier MariaDB
        // reservation.
        let laravel_failure = manager(SyntheticInspector::default().failing_on(8080));
        let (role, error, rollback, recovery) =
            allocation_failure(laravel_failure.create_plan(None).unwrap_err());
        assert_eq!(role, ServiceRole::Laravel);
        assert!(matches!(
            error,
            PortAllocationError::InspectionFailed { port: 8080, .. }
        ));
        assert!(rollback.is_empty());
        assert!(
            recovery.is_none(),
            "successful rollback must leave no record"
        );
        assert_eq!(laravel_failure.plan_count(), 0);
        assert_eq!(laravel_failure.reservation_count(), 0);
        assert!(!laravel_failure.is_port_reserved(3307));

        // Worker inspection failure must release both earlier reservations.
        let worker_failure = manager(SyntheticInspector::default().failing_on(8100));
        let (role, error, rollback, recovery) =
            allocation_failure(worker_failure.create_plan(None).unwrap_err());
        assert_eq!(role, ServiceRole::PythonWorker);
        assert!(matches!(
            error,
            PortAllocationError::InspectionFailed { port: 8100, .. }
        ));
        assert!(rollback.is_empty());
        assert!(
            recovery.is_none(),
            "successful rollback must leave no record"
        );
        assert_eq!(worker_failure.plan_count(), 0);
        assert_eq!(worker_failure.reservation_count(), 0);
        assert!(!worker_failure.is_port_reserved(3307));
        assert!(!worker_failure.is_port_reserved(8080));
    }

    #[test]
    fn concurrent_planning_never_shares_reservations() {
        let manager = Arc::new(manager(SyntheticInspector::default()));
        let barrier = Arc::new(Barrier::new(8));
        let mut handles = Vec::new();

        for _ in 0..8 {
            let manager = Arc::clone(&manager);
            let barrier = Arc::clone(&barrier);
            handles.push(thread::spawn(move || {
                barrier.wait();
                manager.create_plan(None).expect("concurrent plan")
            }));
        }

        let plans: Vec<StartupPlan> = handles
            .into_iter()
            .map(|handle| handle.join().expect("planning thread"))
            .collect();

        let mut ports = BTreeSet::new();
        let mut reservation_ids = BTreeSet::new();
        let mut plan_ids = BTreeSet::new();
        for plan in &plans {
            assert!(plan_ids.insert(plan.id));
            for (index, service) in plan.services.iter().enumerate() {
                assert_eq!(service.role, STARTUP_ROLE_ORDER[index]);
                assert!(
                    ports.insert(service.port),
                    "concurrent plans shared port {}",
                    service.port
                );
                assert!(reservation_ids.insert(service.reservation_id));
            }
        }

        assert_eq!(plans.len(), 8);
        assert_eq!(ports.len(), 24);
        assert_eq!(reservation_ids.len(), 24);
        assert_eq!(manager.plan_count(), 8);
        assert_eq!(manager.reservation_count(), 24);
    }

    #[test]
    fn plan_can_release_its_own_reservations() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");
        let reservation_ids: Vec<ReservationId> = plan
            .services
            .iter()
            .map(|service| service.reservation_id)
            .collect();
        let ports: Vec<u16> = plan.services.iter().map(|service| service.port).collect();

        let released = manager.release_plan(plan.id).expect("release plan");
        assert_eq!(released.state, StartupPlanState::Released);
        assert_eq!(released.services, plan.services);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        for id in reservation_ids {
            assert!(!manager.is_reservation_active(id));
        }
        for port in ports {
            assert!(!manager.is_port_reserved(port));
        }
        assert_eq!(
            manager.get_plan(plan.id),
            Err(PlanError::UnknownPlan(plan.id)),
            "a released plan must not be treated as active"
        );
    }

    #[test]
    fn releasing_plan_twice_is_deterministic() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");

        let first = manager.release_plan(plan.id).expect("first release");
        assert_eq!(first.state, StartupPlanState::Released);

        for _ in 0..2 {
            assert_eq!(
                manager.release_plan(plan.id),
                Err(PlanError::UnknownPlan(plan.id))
            );
        }
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    #[test]
    fn unknown_plan_id_is_rejected() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");

        let foreign_manager = PlanId {
            manager: 0,
            generation: 1,
        };
        let unknown_generation = PlanId {
            manager: plan.id.manager_id(),
            generation: plan.id.generation() + 1,
        };

        for id in [foreign_manager, unknown_generation] {
            assert_eq!(manager.get_plan(id), Err(PlanError::UnknownPlan(id)));
            assert_eq!(manager.release_plan(id), Err(PlanError::UnknownPlan(id)));
        }

        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
        assert!(manager.is_reservation_active(plan.services[0].reservation_id));
    }

    #[test]
    fn stale_plan_id_cannot_release_current_reservations() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        assert!(manager.release_plan(first.id).is_ok());

        let second = manager.create_plan(None).expect("second plan");
        assert_ne!(first.id, second.id);

        assert_eq!(
            manager.release_plan(first.id),
            Err(PlanError::UnknownPlan(first.id))
        );
        assert_eq!(
            manager.get_plan(first.id),
            Err(PlanError::UnknownPlan(first.id))
        );

        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
        for service in &second.services {
            assert!(
                manager.is_reservation_active(service.reservation_id),
                "stale plan must not release the current plan's reservation"
            );
        }
        assert!(manager.get_plan(second.id).is_ok());
    }

    #[test]
    fn releasing_one_plan_does_not_affect_another() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        let second = manager.create_plan(None).expect("second plan");

        let first_ports: Vec<u16> = first.services.iter().map(|service| service.port).collect();
        let second_ports: Vec<u16> = second.services.iter().map(|service| service.port).collect();
        let second_reservations: Vec<ReservationId> = second
            .services
            .iter()
            .map(|service| service.reservation_id)
            .collect();

        assert!(manager.release_plan(first.id).is_ok());

        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
        assert!(manager.get_plan(second.id).is_ok());
        for id in second_reservations {
            assert!(manager.is_reservation_active(id));
        }
        for port in second_ports {
            assert!(manager.is_port_reserved(port));
        }
        for port in first_ports {
            assert!(!manager.is_port_reserved(port));
        }
    }

    #[test]
    fn foreign_manager_plan_id_is_rejected() {
        // Explicit identities keep the test independent of the process-wide
        // identity counter while still proving manager isolation.
        let a = PlanManager::with_identity(SyntheticInspector::default(), Some(101));
        let b = PlanManager::with_identity(SyntheticInspector::default(), Some(202));
        let plan_a = a.create_plan(None).expect("manager a plan");
        assert_eq!(plan_a.id.manager_id(), 101);

        // B cannot read or release A's plan, even at a matching generation.
        assert_eq!(
            b.get_plan(plan_a.id),
            Err(PlanError::UnknownPlan(plan_a.id))
        );
        assert_eq!(
            b.release_plan(plan_a.id),
            Err(PlanError::UnknownPlan(plan_a.id))
        );

        // A cannot release an identifier that carries B's manager identity.
        let foreign_to_a = PlanId {
            manager: 202,
            generation: plan_a.id.generation(),
        };
        assert_eq!(
            a.get_plan(foreign_to_a),
            Err(PlanError::UnknownPlan(foreign_to_a))
        );
        assert_eq!(
            a.release_plan(foreign_to_a),
            Err(PlanError::UnknownPlan(foreign_to_a))
        );

        assert_eq!(a.plan_count(), 1);
        assert_eq!(a.reservation_count(), 3);
        assert!(a.get_plan(plan_a.id).is_ok());
        assert_eq!(
            a.release_plan(plan_a.id).expect("release own").state,
            StartupPlanState::Released
        );
        assert_eq!(a.reservation_count(), 0);
        assert_eq!(b.reservation_count(), 0);
    }

    #[test]
    fn plan_identity_exhaustion_fails_closed() {
        let manager = PlanManager::with_identity(SyntheticInspector::default(), None);

        assert_eq!(
            manager.create_plan(None),
            Err(PlanError::PlanIdentityExhausted)
        );
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    /// Arms a deterministic one-shot release failure for `port`. The
    /// reservation remains held, and the next retry can succeed.
    fn fail_next_release(manager: &PlanManager<SyntheticInspector>, port: u16) {
        manager
            .inner
            .lock()
            .expect("plan manager lock")
            .release_faults
            .insert(port);
    }

    /// Reads the private outstanding list for an internal recovery record.
    fn outstanding_services(
        manager: &PlanManager<SyntheticInspector>,
        id: RecoveryId,
    ) -> Vec<PlannedService> {
        manager
            .inner
            .lock()
            .expect("plan manager lock")
            .recoveries
            .get(&id)
            .map(|record| record.outstanding.clone())
            .expect("recovery record")
    }

    /// Reads the private outstanding list for a quarantine record.
    fn quarantined_services(
        manager: &PlanManager<SyntheticInspector>,
        id: QuarantineId,
    ) -> Vec<PlannedService> {
        manager
            .inner
            .lock()
            .expect("plan manager lock")
            .quarantines
            .get(&id)
            .map(|record| record.outstanding.clone())
            .expect("quarantine record")
    }

    /// Seeds an existing recovery record and forces the next creation attempt's
    /// recovery identity to collide with it. The existing record owns the
    /// seeded MariaDB reservation (3307); the attempted rollback failure is
    /// armed for the next MariaDB port (3308).
    fn arm_creation_collision(
        manager: &PlanManager<SyntheticInspector>,
    ) -> (RecoveryId, PlannedService) {
        let manager_id = manager
            .inner
            .lock()
            .expect("plan manager lock")
            .identity
            .expect("manager identity");
        let existing_reservation = manager
            .inner
            .lock()
            .expect("plan manager lock")
            .allocator
            .allocate(ServiceRole::MariaDb, None)
            .expect("seed reservation");
        let existing_service = PlannedService::from_reservation(&existing_reservation);
        let existing_id = RecoveryId {
            manager: manager_id,
            generation: 999,
        };
        let existing_plan_id = PlanId {
            manager: manager_id,
            generation: 999,
        };
        manager
            .inner
            .lock()
            .expect("plan manager lock")
            .recoveries
            .insert(
                existing_id,
                RecoveryRecord {
                    id: existing_id,
                    plan_id: existing_plan_id,
                    origin: RecoveryOrigin::IncompleteCreation,
                    outstanding: vec![existing_service.clone()],
                    released: Vec::new(),
                },
            );
        manager.force_next_recovery_id(existing_id);
        fail_next_release(manager, 3308);
        (existing_id, existing_service)
    }

    /// Arms and performs one creation-recovery collision.
    fn creation_collision(
        manager: &PlanManager<SyntheticInspector>,
    ) -> (RecoveryId, PlannedService, RecoveryCollision) {
        let (existing_id, existing_service) = arm_creation_collision(manager);
        let collision = match manager.create_plan(None).unwrap_err() {
            PlanError::RecoveryIdCollision(collision) => *collision,
            other => panic!("expected recovery collision, got {:?}", other),
        };
        (existing_id, existing_service, collision)
    }

    /// Extracts a structured partial-release failure for assertions.
    fn plan_release_failure(
        error: PlanError,
    ) -> (PlanId, StartupPlanState, Vec<ReleaseFailure>, RecoveryId) {
        match error {
            PlanError::ReservationReleaseFailed {
                plan_id,
                state,
                failures,
                recovery,
            } => (plan_id, state, failures, recovery),
            other => panic!("expected partial release failure, got {:?}", other),
        }
    }

    #[test]
    fn creation_rollback_succeeds_and_leaves_no_recovery_record() {
        // The Worker range is busy, so MariaDB and Laravel are acquired and
        // then rolled back successfully.
        let manager = manager(occupied(8100..=8110));
        let (role, _error, rollback, recovery) =
            allocation_failure(manager.create_plan(None).unwrap_err());

        assert_eq!(role, ServiceRole::PythonWorker);
        assert!(rollback.is_empty());
        assert!(recovery.is_none());
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    #[test]
    fn creation_rollback_partial_failure_preserves_unreleased_reservation() {
        let manager = manager(occupied(8100..=8110));
        fail_next_release(&manager, 3307);

        let (role, _error, rollback, recovery) =
            allocation_failure(manager.create_plan(None).unwrap_err());
        let recovery = recovery.expect("partial rollback must create a record");

        assert_eq!(role, ServiceRole::PythonWorker);
        assert_eq!(rollback.len(), 1);
        assert_eq!(rollback[0].role, ServiceRole::MariaDb);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_port_reserved(3307));
        assert!(!manager.is_port_reserved(8080));

        let outstanding = outstanding_services(&manager, recovery);
        assert_eq!(outstanding.len(), 1);
        assert_eq!(outstanding[0].role, ServiceRole::MariaDb);
        assert_eq!(outstanding[0].port, 3307);
        assert_eq!(outstanding[0].reservation_id, rollback[0].reservation_id);

        // The incomplete attempt is never exposed as a plan.
        let attempted = PlanId {
            manager: recovery.manager_id(),
            generation: recovery.generation(),
        };
        assert_eq!(
            manager.get_plan(attempted),
            Err(PlanError::UnknownPlan(attempted))
        );
    }

    #[test]
    fn failed_creation_rollback_can_be_retried_successfully() {
        let manager = manager(occupied(8100..=8110));
        fail_next_release(&manager, 3307);
        let (_, _, _, recovery) = allocation_failure(manager.create_plan(None).unwrap_err());
        let recovery = recovery.expect("partial rollback must create a record");

        let outcome = manager.retry_recovery(recovery).expect("recovery retry");
        assert_eq!(outcome.recovery_id, recovery);
        assert_eq!(outcome.released.len(), 1);
        assert_eq!(outcome.released[0].role, ServiceRole::MariaDb);
        assert_eq!(outcome.released[0].port, 3307);
        assert!(outcome.plan.is_none());
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert_eq!(
            manager.retry_recovery(recovery),
            Err(PlanError::UnknownRecovery(recovery))
        );
    }

    #[test]
    fn failed_plan_release_preserves_ownership_record() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");
        fail_next_release(&manager, 8080);

        let (plan_id, state, failures, recovery) =
            plan_release_failure(manager.release_plan(plan.id).unwrap_err());

        assert_eq!(plan_id, plan.id);
        assert_eq!(state, StartupPlanState::ReleaseIncomplete);
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].role, ServiceRole::Laravel);
        assert_eq!(failures[0].reservation_id, plan.services[1].reservation_id);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
        assert!(!manager.is_reservation_active(plan.services[0].reservation_id));
        assert!(manager.is_reservation_active(plan.services[1].reservation_id));
        assert!(!manager.is_reservation_active(plan.services[2].reservation_id));

        let outstanding = outstanding_services(&manager, recovery);
        assert_eq!(outstanding, vec![plan.services[1].clone()]);
    }

    #[test]
    fn partially_released_plan_is_not_usable_for_startup() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");
        fail_next_release(&manager, 8080);
        let (_, _, _, recovery) = plan_release_failure(manager.release_plan(plan.id).unwrap_err());
        assert_eq!(manager.recovery_count(), 1);

        let not_active = PlanError::PlanNotActive {
            plan_id: plan.id,
            state: StartupPlanState::ReleaseIncomplete,
        };
        assert_eq!(manager.get_plan(plan.id), Err(not_active.clone()));
        assert_eq!(manager.release_plan(plan.id), Err(not_active));

        // It is not reported as fully released: the record and the
        // reservation it still owns remain present.
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_reservation_active(plan.services[1].reservation_id));
        assert!(manager.retry_recovery(recovery).is_ok());
    }

    #[test]
    fn repeated_cleanup_does_not_release_already_released_reservations() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");
        fail_next_release(&manager, 8080);
        let (_, _, _, recovery) = plan_release_failure(manager.release_plan(plan.id).unwrap_err());

        // The first attempt tried every plan reservation exactly once, newest
        // first: Worker, Laravel, MariaDB.
        assert_eq!(
            manager.inner.lock().expect("lock").release_calls.clone(),
            vec![
                plan.services[2].reservation_id,
                plan.services[1].reservation_id,
                plan.services[0].reservation_id,
            ]
        );

        // Retry only touches the one reservation still recorded as outstanding.
        manager.inner.lock().expect("lock").release_calls.clear();
        let outcome = manager.retry_recovery(recovery).expect("recovery retry");
        assert_eq!(outcome.released, vec![plan.services[1].clone()]);
        assert_eq!(
            manager.inner.lock().expect("lock").release_calls.clone(),
            vec![plan.services[1].reservation_id]
        );

        // A completed record cannot be cleaned up again, so no release is
        // attempted a third time.
        manager.inner.lock().expect("lock").release_calls.clear();
        assert_eq!(
            manager.retry_recovery(recovery),
            Err(PlanError::UnknownRecovery(recovery))
        );
        assert!(manager.inner.lock().expect("lock").release_calls.is_empty());
    }

    #[test]
    fn cleanup_retry_completes_plan_release() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");
        fail_next_release(&manager, 8080);
        let (_, _, _, recovery) = plan_release_failure(manager.release_plan(plan.id).unwrap_err());

        let outcome = manager.retry_recovery(recovery).expect("recovery retry");
        let released_plan = outcome.plan.expect("completed plan release");
        assert_eq!(released_plan.id, plan.id);
        assert_eq!(released_plan.state, StartupPlanState::Released);
        assert_eq!(released_plan.services, plan.services);
        assert_eq!(
            outcome.released,
            vec![plan.services[1].clone()],
            "recovery must release only the outstanding reservation"
        );

        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert_eq!(
            manager.get_plan(plan.id),
            Err(PlanError::UnknownPlan(plan.id))
        );
    }

    #[test]
    fn unknown_recovery_id_is_rejected() {
        let manager = manager(SyntheticInspector::default());
        let plan = manager.create_plan(None).expect("plan");

        let unknown = RecoveryId {
            manager: plan.id.manager_id(),
            generation: plan.id.generation() + 1_000,
        };
        let plan_without_recovery = RecoveryId {
            manager: plan.id.manager_id(),
            generation: plan.id.generation(),
        };

        for id in [unknown, plan_without_recovery] {
            assert_eq!(
                manager.retry_recovery(id),
                Err(PlanError::UnknownRecovery(id))
            );
        }
        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
    }

    #[test]
    fn foreign_recovery_id_is_rejected() {
        let a = PlanManager::with_identity(SyntheticInspector::default(), Some(303));
        let b = PlanManager::with_identity(SyntheticInspector::default(), Some(404));
        let plan_a = a.create_plan(None).expect("manager a plan");

        let foreign = RecoveryId {
            manager: 404,
            generation: plan_a.id.generation(),
        };
        assert_eq!(
            a.retry_recovery(foreign),
            Err(PlanError::UnknownRecovery(foreign))
        );
        assert_eq!(
            b.retry_recovery(foreign),
            Err(PlanError::UnknownRecovery(foreign))
        );

        assert_eq!(a.plan_count(), 1);
        assert_eq!(a.reservation_count(), 3);
        assert_eq!(b.reservation_count(), 0);
        assert_eq!(b.recovery_count(), 0);
        assert!(a.get_plan(plan_a.id).is_ok());
    }

    #[test]
    fn one_plans_recovery_cannot_release_another_plans_reservations() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        let second = manager.create_plan(None).expect("second plan");

        // Only the first plan uses Laravel port 8080.
        fail_next_release(&manager, 8080);
        let (_, _, _, recovery) = plan_release_failure(manager.release_plan(first.id).unwrap_err());

        for service in &second.services {
            assert!(
                manager.is_reservation_active(service.reservation_id),
                "another plan's reservation must not be released"
            );
        }

        let outcome = manager.retry_recovery(recovery).expect("recovery retry");
        assert_eq!(outcome.released, vec![first.services[1].clone()]);
        assert!(outcome.plan.is_some());

        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.plan_count(), 1);
        assert_eq!(manager.reservation_count(), 3);
        assert!(manager.get_plan(second.id).is_ok());
        for service in &second.services {
            assert!(manager.is_reservation_active(service.reservation_id));
            assert!(manager.is_port_reserved(service.port));
        }
    }

    #[test]
    fn plan_generation_exhaustion_fails_closed() {
        let manager = manager(SyntheticInspector::default());
        {
            let mut inner = manager.inner.lock().expect("plan manager lock");
            inner.next_plan_generation = u64::MAX;
        }

        assert_eq!(
            manager.create_plan(None),
            Err(PlanError::PlanGenerationExhausted)
        );
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    #[test]
    fn simultaneous_recovery_records_have_distinct_ids() {
        let manager = manager(occupied(8100..=8110));

        fail_next_release(&manager, 3307);
        let (_, _, _, first) = allocation_failure(manager.create_plan(None).unwrap_err());
        let first = first.expect("first recovery");

        fail_next_release(&manager, 3308);
        let (_, _, _, second) = allocation_failure(manager.create_plan(None).unwrap_err());
        let second = second.expect("second recovery");

        assert_ne!(first, second);
        assert_eq!(first.manager_id(), second.manager_id());
        assert_eq!(second.generation(), first.generation() + 1);
        assert_eq!(manager.recovery_count(), 2);
        assert_eq!(manager.reservation_count(), 2);
        assert_eq!(manager.plan_count(), 0);

        let first_outstanding = outstanding_services(&manager, first);
        let second_outstanding = outstanding_services(&manager, second);
        assert_eq!(first_outstanding.len(), 1);
        assert_eq!(second_outstanding.len(), 1);
        assert_eq!(first_outstanding[0].port, 3307);
        assert_eq!(second_outstanding[0].port, 3308);
        assert_ne!(
            first_outstanding[0].reservation_id,
            second_outstanding[0].reservation_id
        );
    }

    #[test]
    fn simultaneous_recovery_records_retry_independently() {
        let manager = manager(occupied(8100..=8110));

        fail_next_release(&manager, 3307);
        let (_, _, _, first) = allocation_failure(manager.create_plan(None).unwrap_err());
        let first = first.expect("first recovery");

        fail_next_release(&manager, 3308);
        let (_, _, _, second) = allocation_failure(manager.create_plan(None).unwrap_err());
        let second = second.expect("second recovery");

        let mut first_outstanding = outstanding_services(&manager, first);
        let mut second_outstanding = outstanding_services(&manager, second);
        let first_service = first_outstanding.remove(0);
        let second_service = second_outstanding.remove(0);

        let outcome = manager.retry_recovery(first).expect("first retry");
        assert_eq!(outcome.released, vec![first_service.clone()]);
        assert!(outcome.plan.is_none());
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 1);
        assert!(!manager.is_reservation_active(first_service.reservation_id));
        assert!(manager.is_reservation_active(second_service.reservation_id));
        assert_eq!(
            outstanding_services(&manager, second),
            vec![second_service.clone()]
        );

        let outcome = manager.retry_recovery(second).expect("second retry");
        assert_eq!(outcome.released, vec![second_service.clone()]);
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
        assert_eq!(
            manager.retry_recovery(second),
            Err(PlanError::UnknownRecovery(second))
        );
    }

    #[test]
    fn creation_recovery_collision_preserves_existing_record() {
        let manager = manager(occupied(8100..=8110));

        let manager_id = manager
            .inner
            .lock()
            .expect("plan manager lock")
            .identity
            .expect("manager identity");
        let existing_reservation = manager
            .inner
            .lock()
            .expect("plan manager lock")
            .allocator
            .allocate(ServiceRole::MariaDb, None)
            .expect("seed reservation");
        let existing_service = PlannedService::from_reservation(&existing_reservation);
        let existing_id = RecoveryId {
            manager: manager_id,
            generation: 999,
        };
        let existing_plan_id = PlanId {
            manager: manager_id,
            generation: 999,
        };
        manager
            .inner
            .lock()
            .expect("plan manager lock")
            .recoveries
            .insert(
                existing_id,
                RecoveryRecord {
                    id: existing_id,
                    plan_id: existing_plan_id,
                    origin: RecoveryOrigin::IncompleteCreation,
                    outstanding: vec![existing_service.clone()],
                    released: Vec::new(),
                },
            );
        manager.force_next_recovery_id(existing_id);
        fail_next_release(&manager, 3308);

        let collision = match manager.create_plan(None).unwrap_err() {
            PlanError::RecoveryIdCollision(collision) => *collision,
            other => panic!("expected recovery collision, got {:?}", other),
        };

        assert_eq!(collision.recovery_id, existing_id);
        assert_eq!(collision.existing_plan_id, existing_plan_id);
        assert_eq!(
            collision.existing_origin,
            RecoveryOrigin::IncompleteCreation
        );
        assert_eq!(
            collision.existing_outstanding,
            vec![existing_service.clone()]
        );
        assert_eq!(
            collision.attempted_origin,
            RecoveryOrigin::IncompleteCreation
        );
        assert_eq!(collision.attempted_outstanding.len(), 1);
        assert_eq!(
            collision.attempted_outstanding[0].role,
            ServiceRole::MariaDb
        );
        assert_eq!(collision.attempted_outstanding[0].port, 3308);

        let quarantine = collision.quarantine.expect("quarantined attempt");
        assert_eq!(
            quarantined_services(&manager, quarantine),
            collision.attempted_outstanding
        );
        assert_eq!(manager.quarantine_count(), 1);

        // The existing record and its reservation are untouched.
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![existing_service.clone()]
        );
        assert!(manager.is_reservation_active(existing_service.reservation_id));
        // The attempted ownership is preserved in the error and remains held.
        let attempted_id = collision.attempted_outstanding[0].reservation_id;
        assert!(manager.is_reservation_active(attempted_id));
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 2);
        assert_eq!(manager.plan_count(), 0);

        // The existing record remains retryable and releases only its own id.
        let outcome = manager.retry_recovery(existing_id).expect("retry existing");
        assert_eq!(outcome.released, vec![existing_service.clone()]);
        assert!(!manager.is_reservation_active(existing_service.reservation_id));
        assert!(manager.is_reservation_active(attempted_id));
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
    }

    #[test]
    fn release_recovery_collision_preserves_existing_record() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        fail_next_release(&manager, 8080);
        let (_, _, _, existing_id) =
            plan_release_failure(manager.release_plan(first.id).unwrap_err());
        assert_eq!(manager.recovery_count(), 1);

        // The first plan keeps Laravel 8080; the second plan gets 8081.
        let second = manager.create_plan(None).expect("second plan");
        assert_eq!(second.services[1].port, 8081);

        manager.force_next_recovery_id(existing_id);
        fail_next_release(&manager, 8081);

        let collision = match manager.release_plan(second.id).unwrap_err() {
            PlanError::RecoveryIdCollision(collision) => *collision,
            other => panic!("expected recovery collision, got {:?}", other),
        };

        assert_eq!(collision.recovery_id, existing_id);
        assert_eq!(collision.existing_plan_id, first.id);
        assert_eq!(collision.existing_origin, RecoveryOrigin::PartialRelease);
        assert_eq!(
            collision.existing_outstanding,
            vec![first.services[1].clone()]
        );
        assert_eq!(collision.attempted_plan_id, second.id);
        assert_eq!(collision.attempted_origin, RecoveryOrigin::PartialRelease);
        assert_eq!(
            collision.attempted_outstanding,
            vec![second.services[1].clone()]
        );

        let quarantine = collision.quarantine.expect("quarantined attempt");
        assert_eq!(
            quarantined_services(&manager, quarantine),
            collision.attempted_outstanding
        );
        assert_eq!(manager.quarantine_count(), 1);

        // The existing record is unchanged and its reservation is still held.
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![first.services[1].clone()]
        );
        assert!(manager.is_reservation_active(first.services[1].reservation_id));
        // The attempted plan is non-active and its reservation is still held.
        assert_eq!(
            manager.get_plan(second.id),
            Err(PlanError::PlanNotActive {
                plan_id: second.id,
                state: StartupPlanState::ReleaseIncomplete,
            })
        );
        assert!(manager.is_reservation_active(second.services[1].reservation_id));
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 2);
        assert_eq!(manager.plan_count(), 0);

        // Retrying the existing record releases only the first plan's Laravel.
        let outcome = manager.retry_recovery(existing_id).expect("retry existing");
        assert_eq!(outcome.released, vec![first.services[1].clone()]);
        assert!(outcome.plan.is_some());
        assert!(!manager.is_reservation_active(first.services[1].reservation_id));
        assert!(manager.is_reservation_active(second.services[1].reservation_id));
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
    }

    #[test]
    fn existing_recovery_record_survives_generation_exhaustion() {
        let manager = manager(occupied(8100..=8110));
        fail_next_release(&manager, 3307);
        let (_, _, _, recovery) = allocation_failure(manager.create_plan(None).unwrap_err());
        let recovery = recovery.expect("recovery");
        let before = outstanding_services(&manager, recovery);

        {
            let mut inner = manager.inner.lock().expect("plan manager lock");
            inner.next_plan_generation = u64::MAX;
        }

        assert_eq!(
            manager.create_plan(None),
            Err(PlanError::PlanGenerationExhausted)
        );
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(outstanding_services(&manager, recovery), before);
        assert_eq!(manager.reservation_count(), 1);
        assert_eq!(manager.plan_count(), 0);

        let outcome = manager
            .retry_recovery(recovery)
            .expect("retry after exhaustion");
        assert_eq!(outcome.released, before);
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    #[test]
    fn generation_exhaustion_creates_no_recovery_record() {
        let manager = manager(SyntheticInspector::default());
        {
            let mut inner = manager.inner.lock().expect("plan manager lock");
            inner.next_plan_generation = u64::MAX;
        }

        assert_eq!(
            manager.create_plan(None),
            Err(PlanError::PlanGenerationExhausted)
        );
        assert_eq!(manager.recovery_count(), 0);
        assert_eq!(manager.plan_count(), 0);
        assert_eq!(manager.reservation_count(), 0);
    }

    #[test]
    fn foreign_recovery_id_cannot_target_existing_record() {
        let a = PlanManager::with_identity(occupied(8100..=8110), Some(606));
        fail_next_release(&a, 3307);
        let (_, _, _, recovery) = allocation_failure(a.create_plan(None).unwrap_err());
        let recovery = recovery.expect("recovery");
        let before = outstanding_services(&a, recovery);

        let foreign = RecoveryId {
            manager: 707,
            generation: recovery.generation(),
        };
        assert_eq!(
            a.retry_recovery(foreign),
            Err(PlanError::UnknownRecovery(foreign))
        );

        let b = PlanManager::with_identity(SyntheticInspector::default(), Some(707));
        assert_eq!(
            b.retry_recovery(foreign),
            Err(PlanError::UnknownRecovery(foreign))
        );

        assert_eq!(a.recovery_count(), 1);
        assert_eq!(outstanding_services(&a, recovery), before);
        assert_eq!(a.reservation_count(), 1);
        assert_eq!(b.recovery_count(), 0);
    }

    #[test]
    fn collision_quarantine_has_separate_identity_and_preserves_ownership() {
        let manager = manager(occupied(8100..=8110));
        let (existing_id, existing_service, collision) = creation_collision(&manager);
        let quarantine = collision.quarantine.expect("quarantined attempt");

        // The quarantine identity is its own namespace: same manager, but the
        // attempted generation, never the existing recovery identity.
        assert_eq!(quarantine.manager_id(), existing_id.manager_id());
        assert_eq!(
            quarantine.generation(),
            collision.attempted_plan_id.generation()
        );
        assert_ne!(
            (quarantine.manager_id(), quarantine.generation()),
            (existing_id.manager_id(), existing_id.generation())
        );

        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.quarantine_count(), 1);
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![existing_service.clone()]
        );
        assert_eq!(
            quarantined_services(&manager, quarantine),
            collision.attempted_outstanding
        );
        for service in &collision.attempted_outstanding {
            assert!(manager.is_reservation_active(service.reservation_id));
        }
        assert!(manager.is_reservation_active(existing_service.reservation_id));
        assert_eq!(manager.reservation_count(), 2);
        assert_eq!(manager.plan_count(), 0);
    }

    #[test]
    fn quarantine_cleanup_releases_only_attempted_reservations() {
        let manager = manager(occupied(8100..=8110));
        let (existing_id, existing_service, collision) = creation_collision(&manager);
        let quarantine = collision.quarantine.expect("quarantined attempt");
        let attempted = collision.attempted_outstanding.clone();

        manager.inner.lock().expect("lock").release_calls.clear();
        let outcome = manager
            .retry_quarantine(quarantine)
            .expect("quarantine cleanup");
        assert_eq!(outcome.quarantine_id, quarantine);
        assert_eq!(outcome.attempted_plan_id, collision.attempted_plan_id);
        assert_eq!(outcome.released, attempted);
        assert!(outcome.plan.is_none());

        // Only the attempted reservation identifiers were released.
        let attempted_ids: Vec<ReservationId> = attempted
            .iter()
            .map(|service| service.reservation_id)
            .collect();
        let calls = manager.inner.lock().expect("lock").release_calls.clone();
        assert_eq!(calls, attempted_ids);
        assert!(!calls.contains(&existing_service.reservation_id));

        assert_eq!(manager.quarantine_count(), 0);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_reservation_active(existing_service.reservation_id));
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![existing_service]
        );
        for service in &attempted {
            assert!(!manager.is_reservation_active(service.reservation_id));
        }
    }

    #[test]
    fn failed_quarantine_cleanup_remains_retryable() {
        let manager = manager(occupied(8100..=8110));
        let (existing_id, existing_service, collision) = creation_collision(&manager);
        let quarantine = collision.quarantine.expect("quarantined attempt");
        let attempted = collision.attempted_outstanding.clone();

        fail_next_release(&manager, 3308);
        let error = manager.retry_quarantine(quarantine).unwrap_err();
        match error {
            PlanError::QuarantineIncomplete {
                quarantine_id,
                attempted_plan_id,
                failures,
                outstanding,
            } => {
                assert_eq!(quarantine_id, quarantine);
                assert_eq!(attempted_plan_id, collision.attempted_plan_id);
                assert_eq!(failures.len(), 1);
                assert_eq!(failures[0].role, ServiceRole::MariaDb);
                assert_eq!(outstanding, attempted);
            }
            other => panic!("expected incomplete quarantine cleanup, got {:?}", other),
        }

        // The quarantine record still owns exactly the outstanding reservation.
        assert_eq!(manager.quarantine_count(), 1);
        assert_eq!(quarantined_services(&manager, quarantine), attempted);
        assert!(manager.is_reservation_active(attempted[0].reservation_id));
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 2);
        assert!(manager.is_reservation_active(existing_service.reservation_id));

        let outcome = manager
            .retry_quarantine(quarantine)
            .expect("second quarantine cleanup");
        assert_eq!(outcome.released, attempted);
        assert_eq!(manager.quarantine_count(), 0);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 1);
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![existing_service]
        );
    }

    #[test]
    fn repeated_quarantine_cleanup_touches_only_outstanding_reservations() {
        let manager = manager(occupied(8100..=8110));
        let (_, existing_service) = arm_creation_collision(&manager);
        // Fail both rollback releases so the quarantined attempt owns two
        // reservations.
        fail_next_release(&manager, 8080);

        let collision = match manager.create_plan(None).unwrap_err() {
            PlanError::RecoveryIdCollision(collision) => *collision,
            other => panic!("expected recovery collision, got {:?}", other),
        };
        let quarantine = collision.quarantine.expect("quarantined attempt");
        assert_eq!(collision.attempted_outstanding.len(), 2);
        let attempted = collision.attempted_outstanding.clone();
        let maria = attempted
            .iter()
            .find(|service| service.role == ServiceRole::MariaDb)
            .cloned()
            .expect("MariaDB reservation");
        let laravel = attempted
            .iter()
            .find(|service| service.role == ServiceRole::Laravel)
            .cloned()
            .expect("Laravel reservation");

        // First cleanup releases Laravel and leaves MariaDB outstanding.
        fail_next_release(&manager, 3308);
        let error = manager.retry_quarantine(quarantine).unwrap_err();
        match error {
            PlanError::QuarantineIncomplete {
                quarantine_id,
                failures,
                outstanding,
                ..
            } => {
                assert_eq!(quarantine_id, quarantine);
                assert_eq!(failures.len(), 1);
                assert_eq!(failures[0].role, ServiceRole::MariaDb);
                assert_eq!(outstanding, vec![maria.clone()]);
            }
            other => panic!("expected incomplete quarantine cleanup, got {:?}", other),
        }
        assert_eq!(manager.quarantine_count(), 1);
        assert_eq!(
            quarantined_services(&manager, quarantine),
            vec![maria.clone()]
        );
        assert!(!manager.is_reservation_active(laravel.reservation_id));
        assert!(manager.is_reservation_active(maria.reservation_id));

        // Second cleanup releases only the still-outstanding MariaDB id.
        manager.inner.lock().expect("lock").release_calls.clear();
        let outcome = manager
            .retry_quarantine(quarantine)
            .expect("second quarantine cleanup");
        assert_eq!(outcome.released, vec![maria.clone()]);
        assert_eq!(
            manager.inner.lock().expect("lock").release_calls.clone(),
            vec![maria.reservation_id]
        );

        assert_eq!(manager.quarantine_count(), 0);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_reservation_active(existing_service.reservation_id));

        // A completed quarantine identity is stale and releases nothing.
        manager.inner.lock().expect("lock").release_calls.clear();
        assert_eq!(
            manager.retry_quarantine(quarantine),
            Err(PlanError::UnknownQuarantine(quarantine))
        );
        assert!(manager.inner.lock().expect("lock").release_calls.is_empty());
    }

    #[test]
    fn unknown_foreign_and_stale_quarantine_ids_are_rejected() {
        let manager = manager(occupied(8100..=8110));
        let (_, _, collision) = creation_collision(&manager);
        let quarantine = collision.quarantine.expect("quarantined attempt");
        let before = quarantined_services(&manager, quarantine);

        let unknown = QuarantineId {
            manager: quarantine.manager_id(),
            generation: quarantine.generation() + 1_000,
        };
        assert_eq!(
            manager.retry_quarantine(unknown),
            Err(PlanError::UnknownQuarantine(unknown))
        );

        let foreign = QuarantineId {
            manager: 707,
            generation: quarantine.generation(),
        };
        let other = PlanManager::with_identity(SyntheticInspector::default(), Some(707));
        assert_eq!(
            manager.retry_quarantine(foreign),
            Err(PlanError::UnknownQuarantine(foreign))
        );
        assert_eq!(
            other.retry_quarantine(foreign),
            Err(PlanError::UnknownQuarantine(foreign))
        );

        assert_eq!(manager.quarantine_count(), 1);
        assert_eq!(quarantined_services(&manager, quarantine), before);
        assert_eq!(manager.reservation_count(), 2);
        assert_eq!(other.reservation_count(), 0);
    }

    #[test]
    fn quarantine_cleanup_completes_attempted_plan_release() {
        let manager = manager(SyntheticInspector::default());
        let first = manager.create_plan(None).expect("first plan");
        fail_next_release(&manager, 8080);
        let (_, _, _, existing_id) =
            plan_release_failure(manager.release_plan(first.id).unwrap_err());

        let second = manager.create_plan(None).expect("second plan");
        assert_eq!(second.services[1].port, 8081);
        manager.force_next_recovery_id(existing_id);
        fail_next_release(&manager, 8081);

        let collision = match manager.release_plan(second.id).unwrap_err() {
            PlanError::RecoveryIdCollision(collision) => *collision,
            other => panic!("expected recovery collision, got {:?}", other),
        };
        let quarantine = collision.quarantine.expect("quarantined attempt");
        assert_eq!(manager.quarantine_count(), 1);
        assert!(manager.is_reservation_active(second.services[1].reservation_id));

        let outcome = manager
            .retry_quarantine(quarantine)
            .expect("quarantine cleanup");
        assert_eq!(outcome.released, vec![second.services[1].clone()]);
        let released_plan = outcome.plan.expect("attempted plan completed");
        assert_eq!(released_plan.id, second.id);
        assert_eq!(released_plan.state, StartupPlanState::Released);
        assert_eq!(
            manager.get_plan(second.id),
            Err(PlanError::UnknownPlan(second.id))
        );

        // The existing recovery record and its reservation are untouched.
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.quarantine_count(), 0);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_reservation_active(first.services[1].reservation_id));
        assert_eq!(
            outstanding_services(&manager, existing_id),
            vec![first.services[1].clone()]
        );
    }

    #[test]
    fn generation_exhaustion_preserves_quarantine_record() {
        let manager = manager(occupied(8100..=8110));
        let (_, existing_service, collision) = creation_collision(&manager);
        let quarantine = collision.quarantine.expect("quarantined attempt");
        let before = quarantined_services(&manager, quarantine);

        {
            let mut inner = manager.inner.lock().expect("plan manager lock");
            inner.next_plan_generation = u64::MAX;
        }

        assert_eq!(
            manager.create_plan(None),
            Err(PlanError::PlanGenerationExhausted)
        );
        assert_eq!(manager.quarantine_count(), 1);
        assert_eq!(quarantined_services(&manager, quarantine), before);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 2);

        let outcome = manager
            .retry_quarantine(quarantine)
            .expect("retry after exhaustion");
        assert_eq!(outcome.released, before);
        assert_eq!(manager.quarantine_count(), 0);
        assert_eq!(manager.recovery_count(), 1);
        assert_eq!(manager.reservation_count(), 1);
        assert!(manager.is_reservation_active(existing_service.reservation_id));
    }
}
