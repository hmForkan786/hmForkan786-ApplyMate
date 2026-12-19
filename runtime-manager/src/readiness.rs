//! Registry-backed, evidence-based readiness adapter.
//!
//! This module connects the single `ProcessRegistry` to the canonical
//! orchestrator through the existing `StartupReadiness` seam. It performs no
//! process control and no real network or database access: health evidence is
//! supplied by a testable [`HealthProbe`], whose production implementation is
//! deliberately unavailable.
//!
//! A service is ready only when a fresh process identity verification passes
//! **and** service-specific health evidence is healthy. A port reservation,
//! a live PID, or a listener alone is never sufficient. Every call performs a
//! fresh registry verification; nothing is cached as authorization.

use std::sync::Arc;

use crate::identity::ServiceRole as IdentityRole;
use crate::orchestration::{
    HealthClass, Readiness, ReadinessReport, ServiceReadiness, StartupReadiness, VerificationClass,
};
use crate::port_alloc::ServiceRole;
use crate::process_registry::{
    ListenerInspector, ProcessInspector, ProcessRegistry, RegistrationState,
    SystemListenerInspector, SystemProcessInspector, VerificationResult,
};
use crate::startup_plan::STARTUP_ROLE_ORDER;

/// Service-specific health evidence. The string is a classification token,
/// never a secret or an identity detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthEvidence {
    Healthy,
    Unhealthy(String),
}

/// Testable health-evidence seam. No implementation here performs I/O.
pub trait HealthProbe {
    fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence;
}

/// Health adapter for callers with no real health source. It fails closed.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoHealthProbe;

impl HealthProbe for NoHealthProbe {
    fn probe(&self, _role: ServiceRole, _port: u16) -> HealthEvidence {
        HealthEvidence::Unhealthy("health_probe_unavailable".to_string())
    }
}

fn identity_role(role: ServiceRole) -> IdentityRole {
    match role {
        ServiceRole::MariaDb => IdentityRole::MariaDbServer,
        ServiceRole::Laravel => IdentityRole::LaravelListener,
        ServiceRole::PythonWorker => IdentityRole::PythonWorker,
        ServiceRole::QueueWorker => IdentityRole::LaravelQueue,
        ServiceRole::Scheduler => IdentityRole::LaravelScheduler,
    }
}

/// Readiness adapter backed by the one process identity registry.
pub struct RegistryReadiness<P: ProcessInspector, L: ListenerInspector, H: HealthProbe> {
    registry: Arc<ProcessRegistry<P, L>>,
    health: H,
}

impl<P: ProcessInspector, L: ListenerInspector, H: HealthProbe> RegistryReadiness<P, L, H> {
    pub fn new(registry: Arc<ProcessRegistry<P, L>>, health: H) -> Self {
        Self { registry, health }
    }

    /// Classifies one service while retaining the fixed, non-secret health
    /// token. The public report stays identifier-free; only `probe()` uses the
    /// token to distinguish a transient timeout from a real health failure.
    fn classify_with_detail(
        &self,
        role: ServiceRole,
        port: u16,
    ) -> (ServiceReadiness, Option<String>) {
        let recorded_role = identity_role(role);
        let registered = matches!(
            self.registry.registration_state(&recorded_role),
            RegistrationState::Registered
        );
        let verification = self.registry.verify_for_action(recorded_role);

        let (verification_class, verified_port) = match verification {
            VerificationResult::Verified { port, .. } => (VerificationClass::Verified, Some(port)),
            VerificationResult::NotRegistered { .. } => (VerificationClass::NotRegistered, None),
            VerificationResult::Stale { .. } => (VerificationClass::Stale, None),
            VerificationResult::Mismatched { .. } => (VerificationClass::Mismatched, None),
            VerificationResult::Ambiguous { .. } => (VerificationClass::Ambiguous, None),
        };
        // A verified identity for a different port is a mismatch, never readiness.
        let verification_class =
            if verification_class == VerificationClass::Verified && verified_port != Some(port) {
                VerificationClass::Mismatched
            } else {
                verification_class
            };

        // Health evidence is consulted only for a verified identity, and the
        // result is reduced to an identifier-free class. The detail is a fixed
        // probe token (for example `laravel_timeout`), never a credential or
        // response body, so it can be retained for bounded retry decisions.
        let health_evidence = if verification_class == VerificationClass::Verified {
            Some(self.health.probe(role, port))
        } else {
            None
        };
        let health = match &health_evidence {
            Some(HealthEvidence::Healthy) => HealthClass::Healthy,
            Some(HealthEvidence::Unhealthy(_)) => HealthClass::Unhealthy,
            None => HealthClass::Unknown,
        };
        let health_detail = match health_evidence {
            Some(HealthEvidence::Unhealthy(detail)) => Some(detail),
            _ => None,
        };
        let ready =
            verification_class == VerificationClass::Verified && health == HealthClass::Healthy;

        let entry = ServiceReadiness {
            role,
            port,
            registered,
            verification: verification_class,
            health,
            ready,
        };
        (entry, health_detail)
    }

    fn classify(&self, role: ServiceRole, port: u16) -> ServiceReadiness {
        self.classify_with_detail(role, port).0
    }
}

impl<P: ProcessInspector, L: ListenerInspector, H: HealthProbe> StartupReadiness
    for RegistryReadiness<P, L, H>
{
    fn probe(&self, role: ServiceRole, port: u16) -> Readiness {
        let (entry, health_detail) = self.classify_with_detail(role, port);
        if entry.ready {
            Readiness::Ready
        } else {
            let mut detail = format!(
                "identity_{}_health_{}",
                entry.verification.as_str(),
                entry.health.as_str()
            );
            if let Some(token) = health_detail {
                detail.push_str(" detail=");
                detail.push_str(&token);
            }
            Readiness::Failed(detail)
        }
    }

    fn report(&self, ports: Option<&[u16; 3]>) -> ReadinessReport {
        let services = STARTUP_ROLE_ORDER
            .iter()
            .enumerate()
            .map(|(index, role)| {
                let port = match ports {
                    Some(ports) => ports[index],
                    None => {
                        let range = role.port_range();
                        *range.start()
                    }
                };
                self.classify(*role, port)
            })
            .collect();
        ReadinessReport { services }
    }
}

/// Production helper readiness adapter. No real health probe is available, so
/// it can never claim a service is healthy in this stage.
pub type HelperReadiness = RegistryReadiness<
    SystemProcessInspector,
    SystemListenerInspector,
    crate::worker_probe::HelperHealthProbe<
        crate::worker_probe::UreqWorkerTransport,
        crate::worker_secret_provider::ProtectedWorkerSecrets,
        crate::db_probe::MysqlDbTransport,
        crate::db_secret_provider::ProtectedDbSecrets,
        crate::laravel_probe::UreqLaravelTransport,
        crate::laravel_probe::FileManifestProvider,
    >,
>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{ProcessIdentity, ServiceRole as IdentityRole, IDENTITY_SCHEMA_VERSION};
    use crate::inspect::{InspectionError, LiveIdentity};
    use crate::lifecycle::LifecycleState;
    use crate::orchestration::Orchestrator;
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::{ListenerInspector, ProcessInspector};
    use crate::startup_plan::PlanManager;
    use std::collections::BTreeMap;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";
    const START: u64 = 134_000_000_000_000_000;
    const HASH: &str = "abababababababababababababababababababababababababababababababab";

    fn identity(role: IdentityRole, pid: u32, port: u16) -> ProcessIdentity {
        ProcessIdentity {
            schema_version: IDENTITY_SCHEMA_VERSION,
            pid,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            role,
            expected_port: Some(port),
            parent_pid: 12,
            observed_unix_ms: 42,
        }
    }

    fn live(pid: u32) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            parent_pid: 12,
        }
    }

    fn listener(pid: u32, port: u16) -> ListenerInfo {
        ListenerInfo {
            port,
            address: IpAddr::V4(Ipv4Addr::LOCALHOST),
            owning_pid: pid,
        }
    }

    enum ProcessOutcome {
        /// Report a live identity matching the requested PID.
        Live,
        /// Report a different PID while keeping the other fields identical.
        Pid(u32),
        /// Report an inspection failure.
        Failure(InspectionError),
    }

    struct MockProcessInspector {
        outcome: ProcessOutcome,
        calls: Arc<AtomicUsize>,
    }

    impl ProcessInspector for MockProcessInspector {
        fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.outcome {
                ProcessOutcome::Live => Ok(live(pid)),
                ProcessOutcome::Pid(other) => Ok(live(*other)),
                ProcessOutcome::Failure(error) => Err(error.clone()),
            }
        }
    }

    struct MockListenerInspector {
        owners: Vec<(u16, u32)>,
    }

    impl ListenerInspector for MockListenerInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(self
                .owners
                .iter()
                .filter(|(observed_port, _)| *observed_port == port)
                .map(|(observed_port, pid)| listener(*pid, *observed_port))
                .collect())
        }
    }

    struct ScriptedHealth {
        answers: BTreeMap<&'static str, bool>,
        calls: Arc<AtomicUsize>,
    }

    impl HealthProbe for ScriptedHealth {
        fn probe(&self, role: ServiceRole, _port: u16) -> HealthEvidence {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.answers.get(role.as_str()).copied().unwrap_or(false) {
                HealthEvidence::Healthy
            } else {
                HealthEvidence::Unhealthy(format!("mock_{}_unhealthy", role.as_str()))
            }
        }
    }

    fn health(answers: [(&'static str, bool); 3]) -> (ScriptedHealth, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        (
            ScriptedHealth {
                answers: answers.into_iter().collect(),
                calls: Arc::clone(&calls),
            },
            calls,
        )
    }

    type TestReadiness =
        RegistryReadiness<MockProcessInspector, MockListenerInspector, ScriptedHealth>;

    fn fixture(
        process: ProcessOutcome,
        owners: Vec<(u16, u32)>,
        answers: [(&'static str, bool); 3],
        register: bool,
    ) -> (
        Arc<crate::process_registry::ProcessRegistry<MockProcessInspector, MockListenerInspector>>,
        TestReadiness,
        Arc<AtomicUsize>,
    ) {
        let calls = Arc::new(AtomicUsize::new(0));
        let registry = Arc::new(crate::process_registry::ProcessRegistry::new(
            MockProcessInspector {
                outcome: process,
                calls: Arc::clone(&calls),
            },
            MockListenerInspector { owners },
        ));
        if register {
            registry
                .register(identity(IdentityRole::MariaDbServer, 100, 3307))
                .expect("register mariadb");
            registry
                .register(identity(IdentityRole::LaravelListener, 101, 8080))
                .expect("register laravel");
            registry
                .register(identity(IdentityRole::PythonWorker, 102, 8100))
                .expect("register worker");
        }
        let (probe, _) = health(answers);
        let adapter = RegistryReadiness::new(Arc::clone(&registry), probe);
        (registry, adapter, calls)
    }

    fn all_healthy() -> [(&'static str, bool); 3] {
        [
            ("mariadb", true),
            ("laravel", true),
            ("python-worker", true),
        ]
    }

    #[test]
    fn missing_identity_prevents_readiness() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100)],
            all_healthy(),
            false,
        );
        let result = adapter.probe(ServiceRole::MariaDb, 3307);
        assert!(matches!(result, Readiness::Failed(_)));
        let report = adapter.report(None);
        assert_eq!(report.services.len(), 3);
        assert!(report.services.iter().all(|entry| !entry.ready));
        assert_eq!(
            report.services[0].verification,
            VerificationClass::NotRegistered
        );
    }

    #[test]
    fn verified_identity_without_health_evidence_prevents_readiness() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100)],
            [
                ("mariadb", false),
                ("laravel", true),
                ("python-worker", true),
            ],
            true,
        );
        assert!(matches!(
            adapter.probe(ServiceRole::MariaDb, 3307),
            Readiness::Failed(_)
        ));
        let entry = &adapter.report(None).services[0];
        assert_eq!(entry.verification, VerificationClass::Verified);
        assert_eq!(entry.health, HealthClass::Unhealthy);
        assert!(!entry.ready);
    }

    #[test]
    fn health_evidence_without_verified_identity_prevents_readiness() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100)],
            all_healthy(),
            false,
        );
        let entry = &adapter.report(None).services[0];
        assert!(!entry.registered);
        assert_eq!(entry.verification, VerificationClass::NotRegistered);
        assert_eq!(entry.health, HealthClass::Unknown);
        assert!(!entry.ready);
    }

    #[test]
    fn verified_identity_and_health_evidence_permit_readiness() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100), (8080, 101), (8100, 102)],
            all_healthy(),
            true,
        );
        assert_eq!(adapter.probe(ServiceRole::MariaDb, 3307), Readiness::Ready);
        let report = adapter.report(None);
        assert!(report.services.iter().all(|entry| entry.ready));
        assert!(report
            .services
            .iter()
            .all(|entry| entry.health == HealthClass::Healthy));
    }

    #[test]
    fn each_service_requires_its_own_health_evidence() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100), (8080, 101), (8100, 102)],
            [
                ("mariadb", true),
                ("laravel", false),
                ("python-worker", true),
            ],
            true,
        );
        let report = adapter.report(None);
        assert!(report.services[0].ready);
        assert!(!report.services[1].ready);
        assert!(report.services[2].ready);
        assert_eq!(report.services[1].health, HealthClass::Unhealthy);
    }

    #[test]
    fn failure_in_one_service_prevents_overall_ready() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Live,
            vec![(3307, 100), (8080, 101), (8100, 102)],
            [
                ("mariadb", true),
                ("laravel", true),
                ("python-worker", false),
            ],
            true,
        );
        let report = adapter.report(None);
        assert!(!report.services.iter().all(|entry| entry.ready));
        let ready = report.services.len() == 3 && report.services.iter().all(|entry| entry.ready);
        assert!(!ready);
    }

    #[test]
    fn ambiguous_verification_fails_closed() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Failure(InspectionError::AccessDenied),
            vec![],
            all_healthy(),
            true,
        );
        let entry = &adapter.report(None).services[0];
        assert_eq!(entry.verification, VerificationClass::Ambiguous);
        assert_eq!(entry.health, HealthClass::Unknown);
        assert!(!entry.ready);
    }

    #[test]
    fn pid_reuse_fails_closed() {
        let (_, adapter, _) = fixture(
            ProcessOutcome::Pid(999),
            vec![(3307, 100)],
            all_healthy(),
            true,
        );
        let entry = &adapter.report(None).services[0];
        assert_eq!(entry.verification, VerificationClass::Mismatched);
        assert!(!entry.ready);
    }

    #[test]
    fn listener_ownership_mismatch_fails_closed() {
        let (_, adapter, _) = fixture(ProcessOutcome::Live, vec![(3307, 999)], all_healthy(), true);
        let entry = &adapter.report(None).services[0];
        assert_eq!(entry.verification, VerificationClass::Mismatched);
        assert!(!entry.ready);
    }

    #[test]
    fn repeated_verification_performs_fresh_inspection() {
        let calls = Arc::new(AtomicUsize::new(0));
        let results = Mutex::new(vec![Ok(live(100)), Ok(live(777))].into_iter());
        struct Sequence {
            results: Mutex<std::vec::IntoIter<Result<LiveIdentity, InspectionError>>>,
            calls: Arc<AtomicUsize>,
        }
        impl ProcessInspector for Sequence {
            fn inspect(&self, _pid: u32) -> Result<LiveIdentity, InspectionError> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.results.lock().expect("sequence").next().expect("next")
            }
        }
        let registry = Arc::new(crate::process_registry::ProcessRegistry::new(
            Sequence {
                results,
                calls: Arc::clone(&calls),
            },
            MockListenerInspector {
                owners: vec![(3307, 100)],
            },
        ));
        registry
            .register(identity(IdentityRole::MariaDbServer, 100, 3307))
            .expect("register");
        let (probe, _) = health(all_healthy());
        let adapter = RegistryReadiness::new(registry, probe);

        assert_eq!(
            adapter.report(None).services[0].verification,
            VerificationClass::Verified
        );
        assert_eq!(
            adapter.report(None).services[0].verification,
            VerificationClass::Mismatched
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn readiness_report_is_reflected_in_canonical_lifecycle_status() {
        let (_, adapter, _) = fixture(ProcessOutcome::Live, vec![(3307, 100)], all_healthy(), true);
        let orchestrator = Orchestrator::new(PlanManager::system(), adapter);
        let snapshot = orchestrator.status_snapshot();
        assert_eq!(snapshot.state, LifecycleState::Stopped);
        assert_eq!(snapshot.readiness.services.len(), 3);
        assert!(!snapshot.ready, "stopped runtime must never report ready");

        let before = orchestrator.status_snapshot();
        let after = orchestrator.status_snapshot();
        assert_eq!(before.state, after.state);
        assert_eq!(before.readiness, after.readiness);
    }
}
