//! Read-only process identity registry and fresh verification gate.
//!
//! This module stores `ProcessIdentity` records by runtime role and verifies
//! them against live process and listener evidence. It is intentionally
//! **read-only**: it never launches, stops, adopts, terminates or otherwise
//! modifies a process, never owns port reservations, and is not a lifecycle
//! state owner. The canonical lifecycle owner remains `HelperOrchestrator`.
//!
//! Verification is performed from scratch on every `verify_for_action()` call.
//! A `VerificationResult` is a plain observation snapshot, never a capability
//! or token that can authorize a later action. Future process-control code
//! must call this gate again immediately before each operation.
//!
//! # TOCTOU limitation
//!
//! Evidence can become stale the instant it is observed: a process may exit,
//! be replaced, or hand its port to another PID after inspection. This gate
//! cannot eliminate that window. It fails closed on any uncertainty and the
//! remaining mitigation is an immediate revalidation in the future control
//! layer, not caching or trusting this result.

use std::collections::BTreeMap;
use std::sync::RwLock;

use crate::adoption::classify_identity_with_port;
use crate::adoption::AdoptionClass;
use crate::identity::{path_eq, ProcessIdentity, ServiceRole, IDENTITY_SCHEMA_VERSION};
use crate::inspect::{inspect_process, InspectionError, LiveIdentity};
use crate::port::{inspect_listeners, ListenerInfo, PortInspectionError};

/// Runtime roles that may be registered. This is a restriction of the existing
/// `ServiceRole` type, not a competing identity schema.
pub const REGISTRY_ROLES: [ServiceRole; 5] = [
    ServiceRole::MariaDbServer,
    ServiceRole::LaravelListener,
    ServiceRole::PythonWorker,
    ServiceRole::LaravelQueue,
    ServiceRole::LaravelScheduler,
];

fn is_supported_role(role: &ServiceRole) -> bool {
    REGISTRY_ROLES.iter().any(|candidate| candidate == role)
}

/// Expected loopback port range for a supported role, from the allocator's
/// approved ranges. The registry only checks consistency; it never reserves.
fn port_allowed_for_role(role: &ServiceRole, port: u16) -> bool {
    match role {
        ServiceRole::MariaDbServer => crate::port_alloc::MARIADB_PORTS.contains(&port),
        ServiceRole::LaravelListener => crate::port_alloc::LARAVEL_PORTS.contains(&port),
        ServiceRole::PythonWorker => crate::port_alloc::PYTHON_WORKER_PORTS.contains(&port),
        // Command-based roles must not carry a port at all; even zero is
        // ambiguous and must fail closed.
        ServiceRole::LaravelQueue | ServiceRole::LaravelScheduler => false,
        _ => false,
    }
}

/// Least-privilege live process inspection seam.
pub trait ProcessInspector {
    fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError>;
}

/// Read-only listener inspection seam.
pub trait ListenerInspector {
    fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError>;
}

/// Production process inspector backed by the existing read-only module.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProcessInspector;

impl ProcessInspector for SystemProcessInspector {
    fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
        inspect_process(pid)
    }
}

/// Production listener inspector backed by the existing read-only module.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemListenerInspector;

impl ListenerInspector for SystemListenerInspector {
    fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
        inspect_listeners(port)
    }
}

/// Why a registration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationError {
    /// The role is not one of the three approved runtime roles.
    UnsupportedRole(ServiceRole),
    /// The record uses a schema this registry cannot verify.
    UnsupportedSchema(u32),
    /// A required identity field is missing, empty or inconsistent.
    Incomplete(String),
    /// The same identity is already registered for this role.
    Duplicate(ServiceRole),
    /// A different identity is already registered for this role.
    Conflict(ServiceRole),
    /// The role has no registration.
    NotRegistered(ServiceRole),
    /// The supplied identity does not exactly match the stored record, so a
    /// replacement or removal is unsafe and is refused.
    Stale(ServiceRole),
    /// The replacement record belongs to a different role.
    RoleMismatch {
        expected: ServiceRole,
        found: ServiceRole,
    },
}

/// Coarse, identifier-free registration query result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationState {
    Unknown,
    Registered,
}

/// Fresh, identifier-free identity state. Values are never cached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityState {
    Unknown,
    Registered,
    Verified,
    Stale,
    Mismatched,
    Ambiguous,
}

/// Read-only result of one verification attempt.
///
/// Contains no PID, executable path, command-line hash or parent PID. It is a
/// point-in-time observation and carries no authority to act on a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationResult {
    Verified { role: ServiceRole, port: u16 },
    NotRegistered { role: ServiceRole },
    Stale { role: ServiceRole },
    Mismatched { role: ServiceRole },
    Ambiguous { role: ServiceRole },
}

impl VerificationResult {
    pub fn is_verified(&self) -> bool {
        matches!(self, Self::Verified { .. })
    }

    pub fn role(&self) -> &ServiceRole {
        match self {
            Self::Verified { role, .. }
            | Self::NotRegistered { role }
            | Self::Stale { role }
            | Self::Mismatched { role }
            | Self::Ambiguous { role } => role,
        }
    }

    /// Coarse state for read-only diagnostics.
    pub fn state(&self) -> IdentityState {
        match self {
            Self::Verified { .. } => IdentityState::Verified,
            Self::NotRegistered { .. } => IdentityState::Unknown,
            Self::Stale { .. } => IdentityState::Stale,
            Self::Mismatched { .. } => IdentityState::Mismatched,
            Self::Ambiguous { .. } => IdentityState::Ambiguous,
        }
    }
}

/// Stores complete process identities by runtime role.
///
/// The registry owns no lifecycle state, no port reservations, and no recovery
/// or quarantine records. Mutations are limited to its private identity map.
pub struct ProcessRegistry<P: ProcessInspector, L: ListenerInspector> {
    identities: RwLock<BTreeMap<String, ProcessIdentity>>,
    processes: P,
    listeners: L,
}

impl ProcessRegistry<SystemProcessInspector, SystemListenerInspector> {
    /// Registry backed by the real read-only inspectors.
    pub fn system() -> Self {
        Self::new(SystemProcessInspector, SystemListenerInspector)
    }
}

impl<P: ProcessInspector, L: ListenerInspector> ProcessRegistry<P, L> {
    pub fn new(processes: P, listeners: L) -> Self {
        Self {
            identities: RwLock::new(BTreeMap::new()),
            processes,
            listeners,
        }
    }

    fn guard(&self) -> std::sync::RwLockWriteGuard<'_, BTreeMap<String, ProcessIdentity>> {
        self.identities
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read_guard(&self) -> std::sync::RwLockReadGuard<'_, BTreeMap<String, ProcessIdentity>> {
        self.identities
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers a complete identity for one approved runtime role.
    ///
    /// Duplicate and conflicting registrations are both rejected, so an old
    /// record can never be silently replaced by a new one.
    pub fn register(&self, identity: ProcessIdentity) -> Result<(), RegistrationError> {
        validate_identity(&identity)?;
        let mut identities = self.guard();
        match identities.get(identity.role.as_str().as_str()) {
            Some(existing) if existing == &identity => {
                Err(RegistrationError::Duplicate(identity.role))
            }
            Some(_) => Err(RegistrationError::Conflict(identity.role)),
            None => {
                identities.insert(identity.role.as_str(), identity);
                Ok(())
            }
        }
    }

    /// Replaces a record only when `existing` matches the stored identity
    /// exactly and `replacement` is a validated identity for the same role.
    ///
    /// There is no implicit replacement: `register()` still rejects any second
    /// registration. This explicit operation exists so a caller that genuinely
    /// owns the old record can hand over ownership without risking a silent
    /// overwrite of a stale or foreign identity.
    pub fn replace(
        &self,
        existing: ProcessIdentity,
        replacement: ProcessIdentity,
    ) -> Result<(), RegistrationError> {
        validate_identity(&existing)?;
        validate_identity(&replacement)?;
        if existing.role != replacement.role {
            return Err(RegistrationError::RoleMismatch {
                expected: existing.role,
                found: replacement.role,
            });
        }
        let mut identities = self.guard();
        let key = existing.role.as_str();
        match identities.get(&key) {
            None => Err(RegistrationError::NotRegistered(existing.role)),
            Some(stored) if stored != &existing => Err(RegistrationError::Stale(existing.role)),
            Some(stored) if stored == &replacement => {
                Err(RegistrationError::Duplicate(existing.role))
            }
            Some(_) => {
                identities.insert(key, replacement);
                Ok(())
            }
        }
    }

    /// Removes a record only when the supplied identity matches it exactly.
    ///
    /// Verification failures never remove records automatically; removal is an
    /// explicit caller action with an exact-identity precondition.
    pub fn remove(&self, expected: ProcessIdentity) -> Result<(), RegistrationError> {
        validate_identity(&expected)?;
        let mut identities = self.guard();
        let key = expected.role.as_str();
        match identities.get(&key) {
            None => Err(RegistrationError::NotRegistered(expected.role)),
            Some(stored) if stored != &expected => Err(RegistrationError::Stale(expected.role)),
            Some(_) => {
                identities.remove(&key);
                Ok(())
            }
        }
    }

    /// Returns whether a role has a registration, without any inspection.
    pub fn registration_state(&self, role: &ServiceRole) -> RegistrationState {
        if self.read_guard().contains_key(role.as_str().as_str()) {
            RegistrationState::Registered
        } else {
            RegistrationState::Unknown
        }
    }

    /// Returns the stored identity for internal helper authorization checks.
    /// Callers must never log or serialize the returned value.
    pub fn registered_identity(&self, role: &ServiceRole) -> Option<ProcessIdentity> {
        self.read_guard().get(role.as_str().as_str()).cloned()
    }

    /// Roles currently registered. Contains no identity details.
    pub fn registered_roles(&self) -> Vec<ServiceRole> {
        self.read_guard()
            .values()
            .map(|identity| identity.role.clone())
            .collect()
    }

    /// Verifies a registered identity against fresh live evidence.
    ///
    /// Every call performs a new process inspection and listener inspection;
    /// no successful result is cached. Parent PID is never an authorization
    /// factor. Any uncertainty fails closed.
    pub fn verify_for_action(&self, role: ServiceRole) -> VerificationResult {
        // Take a detached copy so no lock is held across OS inspection.
        let recorded = match self.read_guard().get(role.as_str().as_str()).cloned() {
            Some(identity) => identity,
            None => {
                let keys: Vec<String> = self.read_guard().keys().cloned().collect();
                return VerificationResult::NotRegistered { role };
            }
        };

        if recorded.schema_version != IDENTITY_SCHEMA_VERSION || recorded.pid == 0 {
            return VerificationResult::Ambiguous { role };
        }
        if !is_supported_role(&recorded.role) {
            return VerificationResult::Ambiguous { role };
        }
        let live = match self.processes.inspect(recorded.pid) {
            Ok(live) => live,
            Err(InspectionError::NotFound) => return VerificationResult::Stale { role },
            Err(InspectionError::AccessDenied) | Err(InspectionError::InspectionFailed(_)) => {
                return VerificationResult::Ambiguous { role }
            }
        };

        if live.pid != recorded.pid
            || !path_eq(&live.executable_path, &recorded.executable_path)
            || live.start_filetime != recorded.start_filetime
            || !live
                .command_line_hash
                .eq_ignore_ascii_case(&recorded.command_line_hash)
        {
            return VerificationResult::Mismatched { role };
        }

        if matches!(
            recorded.role,
            ServiceRole::LaravelQueue | ServiceRole::LaravelScheduler
        ) && recorded.expected_port.is_none()
        {
            return VerificationResult::Verified { role, port: 0 };
        }

        let port = match recorded.expected_port {
            Some(port) if port_allowed_for_role(&recorded.role, port) => port,
            _ => return VerificationResult::Ambiguous { role },
        };

        // Explicit exact comparisons before consulting the shared classifier.
        // A PID match alone is never sufficient.
        if live.pid != recorded.pid
            || !path_eq(&live.executable_path, &recorded.executable_path)
            || live.start_filetime != recorded.start_filetime
            || !live
                .command_line_hash
                .eq_ignore_ascii_case(&recorded.command_line_hash)
        {
            return VerificationResult::Mismatched { role };
        }

        let listeners = self.listeners.listeners(port);
        let class =
            classify_identity_with_port(&recorded, Some(&role), Some(port), Ok(live), listeners);
        match class {
            AdoptionClass::VerifiedRunning => VerificationResult::Verified { role, port },
            AdoptionClass::AlreadyExited | AdoptionClass::PortNotListening => {
                VerificationResult::Stale { role }
            }
            AdoptionClass::IdentityMismatch | AdoptionClass::PortOwnershipMismatch => {
                VerificationResult::Mismatched { role }
            }
            AdoptionClass::NotRecorded => VerificationResult::NotRegistered { role },
            AdoptionClass::AccessDenied | AdoptionClass::Ambiguous => {
                VerificationResult::Ambiguous { role }
            }
        }
    }
}

fn validate_identity(identity: &ProcessIdentity) -> Result<(), RegistrationError> {
    if !is_supported_role(&identity.role) {
        return Err(RegistrationError::UnsupportedRole(identity.role.clone()));
    }
    if identity.schema_version != IDENTITY_SCHEMA_VERSION {
        return Err(RegistrationError::UnsupportedSchema(
            identity.schema_version,
        ));
    }
    if identity.pid == 0 {
        return Err(RegistrationError::Incomplete(
            "pid must be non-zero".to_string(),
        ));
    }
    if identity.start_filetime == 0 {
        return Err(RegistrationError::Incomplete(
            "start time must be non-zero".to_string(),
        ));
    }
    if identity.executable_path.trim().is_empty() {
        return Err(RegistrationError::Incomplete(
            "executable path is empty".to_string(),
        ));
    }
    if identity.command_line_hash.len() != 64
        || !identity
            .command_line_hash
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(RegistrationError::Incomplete(
            "command line hash is invalid".to_string(),
        ));
    }
    match identity.expected_port {
        None if matches!(
            identity.role,
            ServiceRole::LaravelQueue | ServiceRole::LaravelScheduler
        ) =>
        {
            Ok(())
        }
        None => Err(RegistrationError::Incomplete(
            "expected port is missing".to_string(),
        )),
        Some(port) if !port_allowed_for_role(&identity.role, port) => Err(
            RegistrationError::Incomplete("expected port is outside the role range".to_string()),
        ),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";
    const START: u64 = 134_000_000_000_000_000;

    fn hash() -> String {
        "ab".repeat(32)
    }

    fn identity(role: ServiceRole, pid: u32, port: u16) -> ProcessIdentity {
        ProcessIdentity::new(
            pid,
            PATH,
            START,
            &hash(),
            role,
            Some(port),
            12,
            1_700_000_000_000,
        )
        .expect("identity")
    }

    fn live(pid: u32) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: hash(),
            parent_pid: 12,
        }
    }

    fn listener_on(pid: u32, port: u16, loopback: bool) -> ListenerInfo {
        ListenerInfo {
            port,
            address: if loopback {
                IpAddr::V4(Ipv4Addr::LOCALHOST)
            } else {
                IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))
            },
            owning_pid: pid,
        }
    }

    struct MockProcessInspector {
        result: Result<LiveIdentity, InspectionError>,
        calls: Arc<AtomicUsize>,
    }

    impl ProcessInspector for MockProcessInspector {
        fn inspect(&self, _pid: u32) -> Result<LiveIdentity, InspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    struct MockListenerInspector {
        result: Result<Vec<ListenerInfo>, PortInspectionError>,
        calls: Arc<AtomicUsize>,
    }

    impl ListenerInspector for MockListenerInspector {
        fn listeners(&self, _port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    type TestRegistry = ProcessRegistry<MockProcessInspector, MockListenerInspector>;

    fn registry_with(
        process: Result<LiveIdentity, InspectionError>,
        listeners: Result<Vec<ListenerInfo>, PortInspectionError>,
    ) -> (TestRegistry, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let process_calls = Arc::new(AtomicUsize::new(0));
        let listener_calls = Arc::new(AtomicUsize::new(0));
        let registry = ProcessRegistry::new(
            MockProcessInspector {
                result: process,
                calls: Arc::clone(&process_calls),
            },
            MockListenerInspector {
                result: listeners,
                calls: Arc::clone(&listener_calls),
            },
        );
        (registry, process_calls, listener_calls)
    }

    fn fixture() -> (TestRegistry, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let (registry, process_calls, listener_calls) =
            registry_with(Ok(live(100)), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        (registry, process_calls, listener_calls)
    }

    #[test]
    fn valid_identity_registration_succeeds() {
        let registry = ProcessRegistry::new(
            MockProcessInspector {
                result: Ok(live(100)),
                calls: Arc::new(AtomicUsize::new(0)),
            },
            MockListenerInspector {
                result: Ok(vec![listener_on(100, 3307, true)]),
                calls: Arc::new(AtomicUsize::new(0)),
            },
        );
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("mariadb");
        registry
            .register(identity(ServiceRole::LaravelListener, 101, 8080))
            .expect("laravel");
        registry
            .register(identity(ServiceRole::PythonWorker, 102, 8100))
            .expect("worker");
        let mut queue_identity = identity(ServiceRole::LaravelQueue, 103, 0);
        queue_identity.expected_port = None;
        registry.register(queue_identity).expect("queue");
        let mut scheduler_identity = identity(ServiceRole::LaravelScheduler, 104, 0);
        scheduler_identity.expected_port = None;
        registry.register(scheduler_identity).expect("scheduler");

        assert_eq!(registry.registered_roles().len(), 5);
        for role in REGISTRY_ROLES {
            assert_eq!(
                registry.registration_state(&role),
                RegistrationState::Registered
            );
        }
    }

    #[test]
    fn command_roles_require_no_port_and_verify_without_one() {
        let (registry, _, _) = registry_with(Ok(live(103)), Ok(Vec::new()));
        let mut with_zero = identity(ServiceRole::LaravelQueue, 103, 0);
        with_zero.expected_port = Some(0);
        assert!(
            matches!(
                registry.register(with_zero),
                Err(RegistrationError::Incomplete(_))
            ),
            "port zero must not be accepted as a command-role port"
        );

        let mut no_port = identity(ServiceRole::LaravelQueue, 103, 0);
        no_port.expected_port = None;
        registry.register(no_port).expect("queue");
        assert_eq!(
            registry.verify_for_action(ServiceRole::LaravelQueue),
            VerificationResult::Verified {
                role: ServiceRole::LaravelQueue,
                port: 0,
            }
        );
    }

    #[test]
    fn duplicate_role_registration_is_rejected() {
        let (registry, _, _) = fixture();
        let result = registry.register(identity(ServiceRole::MariaDbServer, 100, 3307));
        assert_eq!(
            result,
            Err(RegistrationError::Duplicate(ServiceRole::MariaDbServer))
        );
        assert_eq!(registry.registered_roles().len(), 1);
    }

    #[test]
    fn conflicting_role_registration_is_rejected_and_existing_record_preserved() {
        let (registry, _, _) = fixture();
        let result = registry.register(identity(ServiceRole::MariaDbServer, 200, 3307));
        assert_eq!(
            result,
            Err(RegistrationError::Conflict(ServiceRole::MariaDbServer))
        );
        assert!(registry
            .verify_for_action(ServiceRole::MariaDbServer)
            .is_verified());
    }

    #[test]
    fn incomplete_identity_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![]));

        let mut no_port = identity(ServiceRole::MariaDbServer, 100, 3307);
        no_port.expected_port = None;
        assert!(matches!(
            registry.register(no_port),
            Err(RegistrationError::Incomplete(_))
        ));

        let mut bad_hash = identity(ServiceRole::MariaDbServer, 100, 3307);
        bad_hash.command_line_hash = "zz".repeat(32);
        assert!(matches!(
            registry.register(bad_hash),
            Err(RegistrationError::Incomplete(_))
        ));

        let mut empty_path = identity(ServiceRole::MariaDbServer, 100, 3307);
        empty_path.executable_path = String::new();
        assert!(matches!(
            registry.register(empty_path),
            Err(RegistrationError::Incomplete(_))
        ));

        let bad_port = identity(ServiceRole::MariaDbServer, 100, 9999);
        assert!(matches!(
            registry.register(bad_port),
            Err(RegistrationError::Incomplete(_))
        ));
        assert!(registry.registered_roles().is_empty());
    }

    #[test]
    fn unsupported_schema_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![]));
        let mut record = identity(ServiceRole::MariaDbServer, 100, 3307);
        record.schema_version = 2;
        assert_eq!(
            registry.register(record),
            Err(RegistrationError::UnsupportedSchema(2))
        );
    }

    #[test]
    fn unsupported_role_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![]));
        let record = identity(ServiceRole::WorkerBrowserChild, 100, 3307);
        assert!(matches!(
            registry.register(record),
            Err(RegistrationError::UnsupportedRole(_))
        ));
    }

    #[test]
    fn exact_identity_verification_succeeds_with_mock_inspection() {
        let (registry, _, _) = fixture();
        let result = registry.verify_for_action(ServiceRole::MariaDbServer);
        assert_eq!(
            result,
            VerificationResult::Verified {
                role: ServiceRole::MariaDbServer,
                port: 3307
            }
        );
        assert!(result.is_verified());
        assert_eq!(result.state(), IdentityState::Verified);

        // No private identity detail is exposed in the read-only result.
        let debug = format!("{:?}", result);
        assert!(!debug.contains(PATH));
        assert!(!debug.contains(&START.to_string()));
        assert!(!debug.contains("command_line_hash"));
    }

    #[test]
    fn pid_reuse_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(200)), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry.verify_for_action(ServiceRole::MariaDbServer),
            VerificationResult::Mismatched {
                role: ServiceRole::MariaDbServer
            }
        );
    }

    #[test]
    fn executable_path_mismatch_is_rejected() {
        let mut observed = live(100);
        observed.executable_path = r"C:\Temp\evil.exe".to_string();
        let (registry, _, _) = registry_with(Ok(observed), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn start_time_mismatch_is_rejected() {
        let mut observed = live(100);
        observed.start_filetime = START + 1;
        let (registry, _, _) = registry_with(Ok(observed), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn command_line_hash_mismatch_is_rejected() {
        let mut observed = live(100);
        observed.command_line_hash = "cd".repeat(32);
        let (registry, _, _) = registry_with(Ok(observed), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn runtime_role_mismatch_is_rejected_as_not_registered() {
        let (registry, _, _) = fixture();
        assert_eq!(
            registry.verify_for_action(ServiceRole::LaravelListener),
            VerificationResult::NotRegistered {
                role: ServiceRole::LaravelListener
            }
        );
    }

    #[test]
    fn expected_port_mismatch_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![listener_on(100, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3308))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn listener_owner_mismatch_is_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![listener_on(999, 3307, true)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn non_loopback_listener_is_rejected() {
        let (registry, _, _) =
            registry_with(Ok(live(100)), Ok(vec![listener_on(100, 3307, false)]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
    }

    #[test]
    fn process_exit_during_verification_is_reported_stale() {
        let (registry, _, _) = registry_with(
            Err(InspectionError::NotFound),
            Ok(vec![listener_on(100, 3307, true)]),
        );
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Stale
        );
    }

    #[test]
    fn access_denied_and_ambiguous_inspection_fail_closed() {
        for error in [
            InspectionError::AccessDenied,
            InspectionError::InspectionFailed("read failed".to_string()),
        ] {
            let (registry, _, _) = registry_with(Err(error), Ok(vec![]));
            registry
                .register(identity(ServiceRole::MariaDbServer, 100, 3307))
                .expect("register");
            assert_eq!(
                registry
                    .verify_for_action(ServiceRole::MariaDbServer)
                    .state(),
                IdentityState::Ambiguous
            );
        }
    }

    #[test]
    fn listener_inspection_failure_fails_closed() {
        for error in [
            PortInspectionError::AccessDenied,
            PortInspectionError::InspectionFailed("table read failed".to_string()),
        ] {
            let (registry, _, _) = registry_with(Ok(live(100)), Err(error));
            registry
                .register(identity(ServiceRole::MariaDbServer, 100, 3307))
                .expect("register");
            assert_eq!(
                registry
                    .verify_for_action(ServiceRole::MariaDbServer)
                    .state(),
                IdentityState::Ambiguous
            );
        }
    }

    #[test]
    fn listener_disappearance_is_reported_stale() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![]));
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Stale
        );
    }

    struct SequenceProcessInspector {
        results: Mutex<VecDeque<Result<LiveIdentity, InspectionError>>>,
        calls: Arc<AtomicUsize>,
    }

    impl ProcessInspector for SequenceProcessInspector {
        fn inspect(&self, _pid: u32) -> Result<LiveIdentity, InspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.results
                .lock()
                .expect("sequence lock")
                .pop_front()
                .expect("sequence exhausted")
        }
    }

    #[test]
    fn verification_is_fresh_on_every_call() {
        let calls = Arc::new(AtomicUsize::new(0));
        let listeners = MockListenerInspector {
            result: Ok(vec![listener_on(100, 3307, true)]),
            calls: Arc::new(AtomicUsize::new(0)),
        };
        let registry = ProcessRegistry::new(
            SequenceProcessInspector {
                results: Mutex::new(VecDeque::from(vec![
                    Ok(live(100)),
                    Ok(live(200)),
                    Err(InspectionError::NotFound),
                ])),
                calls: Arc::clone(&calls),
            },
            listeners,
        );
        registry
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");

        assert!(registry
            .verify_for_action(ServiceRole::MariaDbServer)
            .is_verified());
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Mismatched
        );
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Stale
        );
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn unknown_and_stale_identity_are_rejected() {
        let (registry, _, _) = registry_with(Ok(live(100)), Ok(vec![listener_on(100, 3307, true)]));
        assert_eq!(
            registry.registration_state(&ServiceRole::MariaDbServer),
            RegistrationState::Unknown
        );
        assert_eq!(
            registry
                .verify_for_action(ServiceRole::MariaDbServer)
                .state(),
            IdentityState::Unknown
        );

        let (stale, _, _) = registry_with(
            Err(InspectionError::NotFound),
            Ok(vec![listener_on(100, 3307, true)]),
        );
        stale
            .register(identity(ServiceRole::MariaDbServer, 100, 3307))
            .expect("register");
        assert_eq!(
            stale.verify_for_action(ServiceRole::MariaDbServer).state(),
            IdentityState::Stale
        );
    }

    #[test]
    fn registry_does_not_own_lifecycle_or_reservation_state() {
        let (registry, process_calls, listener_calls) = fixture();
        // Registration only touches the private identity map.
        assert_eq!(process_calls.load(Ordering::SeqCst), 0);
        assert_eq!(listener_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            registry.registered_roles(),
            vec![ServiceRole::MariaDbServer]
        );
        assert_eq!(
            registry.registration_state(&ServiceRole::PythonWorker),
            RegistrationState::Unknown
        );

        // Only verification performs inspection, and the result is read-only.
        let result = registry.verify_for_action(ServiceRole::MariaDbServer);
        assert!(result.is_verified());
        assert_eq!(process_calls.load(Ordering::SeqCst), 1);
        assert_eq!(listener_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn exact_replacement_succeeds_and_implicit_overwrite_is_rejected() {
        let (registry, _, _) = fixture();
        let old = identity(ServiceRole::MariaDbServer, 100, 3307);
        let replacement = identity(ServiceRole::MariaDbServer, 101, 3307);

        // A plain registration of a different identity is still a conflict.
        assert_eq!(
            registry.register(replacement.clone()),
            Err(RegistrationError::Conflict(ServiceRole::MariaDbServer))
        );

        registry
            .replace(old.clone(), replacement.clone())
            .expect("exact replacement");
        assert_eq!(
            registry.registration_state(&ServiceRole::MariaDbServer),
            RegistrationState::Registered
        );
        // The replacement is now the only accepted identity for the role.
        assert_eq!(
            registry.remove(old),
            Err(RegistrationError::Stale(ServiceRole::MariaDbServer))
        );
        registry
            .remove(replacement)
            .expect("remove exact replacement");
        assert_eq!(
            registry.registration_state(&ServiceRole::MariaDbServer),
            RegistrationState::Unknown
        );
    }

    #[test]
    fn stale_identity_cannot_be_removed_by_an_unrelated_request() {
        let (registry, _, _) = fixture();
        let stored = identity(ServiceRole::MariaDbServer, 100, 3307);
        let unrelated_pid = identity(ServiceRole::MariaDbServer, 555, 3307);
        let unrelated_port = identity(ServiceRole::MariaDbServer, 100, 3308);
        let unrelated_role = identity(ServiceRole::LaravelListener, 100, 8080);

        assert_eq!(
            registry.remove(unrelated_pid.clone()),
            Err(RegistrationError::Stale(ServiceRole::MariaDbServer))
        );
        assert_eq!(
            registry.remove(unrelated_port),
            Err(RegistrationError::Stale(ServiceRole::MariaDbServer))
        );
        assert_eq!(
            registry.remove(unrelated_role.clone()),
            Err(RegistrationError::NotRegistered(
                ServiceRole::LaravelListener
            ))
        );
        assert_eq!(
            registry.replace(unrelated_pid.clone(), stored.clone()),
            Err(RegistrationError::Stale(ServiceRole::MariaDbServer))
        );
        assert_eq!(
            registry.replace(stored.clone(), unrelated_role.clone()),
            Err(RegistrationError::RoleMismatch {
                expected: ServiceRole::MariaDbServer,
                found: ServiceRole::LaravelListener,
            })
        );
        assert!(registry
            .verify_for_action(ServiceRole::MariaDbServer)
            .is_verified());
    }
}
