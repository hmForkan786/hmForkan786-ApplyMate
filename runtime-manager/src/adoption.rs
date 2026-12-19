//! Read-only adoption classification.
//!
//! This module never launches, terminates, adopts into a Job Object or
//! otherwise modifies a process. It only classifies observed evidence.
//! `VerifiedRunning` now requires independent live port-ownership evidence
//! whenever an expected service port is recorded.

use crate::identity::{path_eq, ProcessIdentity, ServiceRole};
use crate::inspect::{InspectionError, LiveIdentity};
use crate::port::{ListenerInfo, PortInspectionError};
use crate::runtime_state::ServiceRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdoptionClass {
    VerifiedRunning,
    AlreadyExited,
    IdentityMismatch,
    AccessDenied,
    Ambiguous,
    NotRecorded,
    /// No live listener was observed on the expected port.
    PortNotListening,
    /// Listener exists but is owned by another PID or is not loopback-only.
    PortOwnershipMismatch,
}

/// Legacy four-argument classifier. When an expected port is supplied but no
/// live socket evidence is provided, the result is explicitly non-verified.
pub fn classify_identity(
    recorded: &ProcessIdentity,
    expected_role: Option<&ServiceRole>,
    expected_port: Option<u16>,
    inspection: Result<LiveIdentity, InspectionError>,
) -> AdoptionClass {
    let listeners = if expected_port.is_some() {
        Err(PortInspectionError::InspectionFailed(
            "live port evidence not supplied".to_string(),
        ))
    } else {
        Ok(Vec::new())
    };
    classify_identity_with_port(
        recorded,
        expected_role,
        expected_port,
        inspection,
        listeners,
    )
}

/// Classifies a service using live process and live socket evidence.
pub fn classify_service_with_port(
    service: &ServiceRecord,
    inspection: Result<LiveIdentity, InspectionError>,
    listeners: Result<Vec<ListenerInfo>, PortInspectionError>,
) -> AdoptionClass {
    let identity = match &service.identity {
        Some(identity) => identity,
        None => return AdoptionClass::NotRecorded,
    };
    classify_identity_with_port(
        identity,
        Some(&service.role),
        service.expected_port,
        inspection,
        listeners,
    )
}

/// Legacy service classifier without socket evidence; non-verified if a port
/// is expected.
pub fn classify_service(
    service: &ServiceRecord,
    inspection: Result<LiveIdentity, InspectionError>,
) -> AdoptionClass {
    let listeners = if service.expected_port.is_some() {
        Err(PortInspectionError::InspectionFailed(
            "live port evidence not supplied".to_string(),
        ))
    } else {
        Ok(Vec::new())
    };
    classify_service_with_port(service, inspection, listeners)
}

/// Classifies one recorded identity against live process and socket evidence.
///
/// `expected_role` and `expected_port` allow the caller to require agreement
/// with the owning service record. Parent PID is deliberately ignored.
pub fn classify_identity_with_port(
    recorded: &ProcessIdentity,
    expected_role: Option<&ServiceRole>,
    expected_port: Option<u16>,
    inspection: Result<LiveIdentity, InspectionError>,
    listeners: Result<Vec<ListenerInfo>, PortInspectionError>,
) -> AdoptionClass {
    if recorded.schema_version != crate::identity::IDENTITY_SCHEMA_VERSION {
        return AdoptionClass::Ambiguous;
    }
    if recorded.executable_path.is_empty() || recorded.command_line_hash.is_empty() {
        return AdoptionClass::Ambiguous;
    }
    if expected_role.is_some_and(|role| role != &recorded.role) {
        return AdoptionClass::IdentityMismatch;
    }
    if expected_port.is_some_and(|port| Some(port) != recorded.expected_port) {
        return AdoptionClass::IdentityMismatch;
    }

    let live = match inspection {
        Ok(live) => live,
        Err(InspectionError::NotFound) => return AdoptionClass::AlreadyExited,
        Err(InspectionError::AccessDenied) => return AdoptionClass::AccessDenied,
        Err(InspectionError::InspectionFailed(_)) => return AdoptionClass::Ambiguous,
    };

    if live.pid != recorded.pid
        || !path_eq(&live.executable_path, &recorded.executable_path)
        || live.start_filetime != recorded.start_filetime
        || !live
            .command_line_hash
            .eq_ignore_ascii_case(&recorded.command_line_hash)
    {
        return AdoptionClass::IdentityMismatch;
    }

    if let Some(port) = expected_port {
        match listeners {
            Err(PortInspectionError::AccessDenied)
            | Err(PortInspectionError::InspectionFailed(_)) => return AdoptionClass::Ambiguous,
            Ok(observations) if observations.is_empty() => return AdoptionClass::PortNotListening,
            Ok(observations) => {
                let conflicting = observations.iter().any(|listener| {
                    listener.port != port
                        || !listener.is_loopback()
                        || listener.owning_pid != live.pid
                });
                if conflicting {
                    return AdoptionClass::PortOwnershipMismatch;
                }
            }
        }
    }

    // Parent PID is advisory: wrappers may exit and PIDs may be reparented.
    AdoptionClass::VerifiedRunning
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    fn recorded() -> ProcessIdentity {
        ProcessIdentity::new(
            100,
            r"C:\Program Files\ApplyMate\runtime\php\php.exe",
            134_000_000_000_000_000,
            &"ab".repeat(32),
            ServiceRole::LaravelListener,
            Some(8080),
            7,
            1_700_000_000_000,
        )
        .expect("identity")
    }

    fn live() -> LiveIdentity {
        LiveIdentity {
            pid: 100,
            executable_path: r"c:\program files\applymate\runtime\php\php.exe".to_string(),
            start_filetime: 134_000_000_000_000_000,
            command_line_hash: "AB".repeat(32),
            parent_pid: 999,
        }
    }

    fn listener(pid: u32, loopback: bool) -> ListenerInfo {
        ListenerInfo {
            port: 8080,
            address: if loopback {
                IpAddr::V4(Ipv4Addr::LOCALHOST)
            } else {
                IpAddr::V4(Ipv4Addr::UNSPECIFIED)
            },
            owning_pid: pid,
        }
    }

    #[test]
    fn verified_running_requires_matching_port_owner() {
        let result = classify_identity_with_port(
            &recorded(),
            Some(&ServiceRole::LaravelListener),
            Some(8080),
            Ok(live()),
            Ok(vec![listener(100, true)]),
        );
        assert_eq!(result, AdoptionClass::VerifiedRunning);
    }

    #[test]
    fn different_port_owner_is_not_verified() {
        let result = classify_identity_with_port(
            &recorded(),
            None,
            Some(8080),
            Ok(live()),
            Ok(vec![listener(999, true)]),
        );
        assert_eq!(result, AdoptionClass::PortOwnershipMismatch);
    }

    #[test]
    fn missing_or_non_loopback_listener_is_not_verified() {
        assert_eq!(
            classify_identity_with_port(&recorded(), None, Some(8080), Ok(live()), Ok(Vec::new())),
            AdoptionClass::PortNotListening
        );
        assert_eq!(
            classify_identity_with_port(
                &recorded(),
                None,
                Some(8080),
                Ok(live()),
                Ok(vec![listener(100, false)])
            ),
            AdoptionClass::PortOwnershipMismatch
        );
    }

    #[test]
    fn inaccessible_socket_inspection_is_not_verified() {
        assert_eq!(
            classify_identity_with_port(
                &recorded(),
                None,
                Some(8080),
                Ok(live()),
                Err(PortInspectionError::AccessDenied)
            ),
            AdoptionClass::Ambiguous
        );
        assert_eq!(
            classify_identity_with_port(
                &recorded(),
                None,
                Some(8080),
                Ok(live()),
                Err(PortInspectionError::InspectionFailed("x".to_string()))
            ),
            AdoptionClass::Ambiguous
        );
        // IPv6 loopback is equally acceptable as evidence.
        let ipv6 = ListenerInfo {
            port: 8080,
            address: IpAddr::V6(Ipv6Addr::LOCALHOST),
            owning_pid: 100,
        };
        assert_eq!(
            classify_identity_with_port(&recorded(), None, Some(8080), Ok(live()), Ok(vec![ipv6])),
            AdoptionClass::VerifiedRunning
        );
    }

    #[test]
    fn legacy_classifier_without_port_evidence_is_not_verified() {
        assert_eq!(
            classify_identity(&recorded(), None, Some(8080), Ok(live())),
            AdoptionClass::Ambiguous
        );
    }

    #[test]
    fn mismatches_are_reported() {
        let mut changed = live();
        changed.start_filetime += 1;
        let result = classify_identity(&recorded(), None, None, Ok(changed));
        assert_eq!(result, AdoptionClass::IdentityMismatch);
    }

    #[test]
    fn error_outcomes_are_classified() {
        assert_eq!(
            classify_identity(&recorded(), None, None, Err(InspectionError::NotFound)),
            AdoptionClass::AlreadyExited
        );
        assert_eq!(
            classify_identity(&recorded(), None, None, Err(InspectionError::AccessDenied)),
            AdoptionClass::AccessDenied
        );
        assert_eq!(
            classify_identity(
                &recorded(),
                None,
                None,
                Err(InspectionError::InspectionFailed("x".to_string()))
            ),
            AdoptionClass::Ambiguous
        );
    }

    #[test]
    fn missing_identity_is_not_recorded() {
        let service = ServiceRecord {
            role: ServiceRole::LaravelListener,
            state: crate::runtime_state::ServiceState::Stopped,
            expected_port: Some(8080),
            identity: None,
        };
        assert_eq!(
            classify_service(&service, Ok(live())),
            AdoptionClass::NotRecorded
        );
    }
}
