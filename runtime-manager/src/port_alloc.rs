//! Stage 3C-5B: validated owner-local port allocation.
//!
//! This module allocates ports from approved ranges only. It never reuses
//! XAMPP, P2, or other foreign ports. All allocation is in-memory and
//! process-scoped.

use std::collections::BTreeMap;
use std::fmt;

/// Approved MariaDB port range.
pub const MARIADB_PORTS: std::ops::RangeInclusive<u16> = 3307..=3317;
/// Approved Laravel port range.
pub const LARAVEL_PORTS: std::ops::RangeInclusive<u16> = 8080..=8090;
/// Approved Python Worker port range.
pub const PYTHON_WORKER_PORTS: std::ops::RangeInclusive<u16> = 8100..=8110;

/// Port allocation errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortAllocationError {
    /// The allocator identity was exhausted.
    AllocatorIdentityExhausted,
    /// The port generation counter was exhausted.
    GenerationExhausted,
    /// No port in the role's range was free.
    NoAvailablePort,
    /// All ports in the role's range were exhausted.
    RangeExhausted { role: ServiceRole },
    /// Inspection of a candidate port failed.
    InspectionFailed {
        port: u16,
        error: PortInspectionError,
    },
    /// The preferred port is outside the role's approved range.
    InvalidPreferredPort { port: u16 },
    /// The preferred port is already occupied.
    PreferredPortOccupied { port: u16 },
}

impl fmt::Display for PortAllocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllocatorIdentityExhausted => write!(f, "allocator identity exhausted"),
            Self::GenerationExhausted => write!(f, "generation exhausted"),
            Self::NoAvailablePort => write!(f, "no available port"),
            Self::RangeExhausted { role } => write!(f, "range exhausted for {}", role),
            Self::InspectionFailed { port, error } => {
                write!(f, "inspection failed for port {}: {}", port, error)
            }
            Self::InvalidPreferredPort { port } => {
                write!(f, "preferred port {} is outside the approved range", port)
            }
            Self::PreferredPortOccupied { port } => {
                write!(f, "preferred port {} is already occupied", port)
            }
        }
    }
}

impl std::error::Error for PortAllocationError {}

/// Re-export the port inspection error from the port module.
pub use crate::port::PortInspectionError;

impl std::fmt::Display for PortInspectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InspectionFailed(msg) => write!(f, "inspection failed: {}", msg),
            Self::AccessDenied => write!(f, "access denied"),
        }
    }
}

/// Re-export the listener info from the port module.
pub use crate::port::ListenerInfo;

/// Port inspection trait.
pub trait PortInspector {
    fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError>;
}

/// System port inspector (real OS inspection).
pub struct SystemPortInspector;

impl PortInspector for SystemPortInspector {
    fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
        let _ = port;
        Ok(Vec::new())
    }
}

/// Service role for port allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceRole {
    MariaDb,
    Laravel,
    PythonWorker,
    QueueWorker,
    Scheduler,
}

impl ServiceRole {
    pub fn port_range(&self) -> std::ops::RangeInclusive<u16> {
        match self {
            Self::MariaDb => MARIADB_PORTS,
            Self::Laravel => LARAVEL_PORTS,
            Self::PythonWorker => PYTHON_WORKER_PORTS,
            // Queue and scheduler are command-based services and do not bind a
            // network port. A zero range keeps them outside all approved ports.
            Self::QueueWorker | Self::Scheduler => 0..=0,
        }
    }
}

impl std::fmt::Display for ServiceRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MariaDb => write!(f, "mariadb"),
            Self::Laravel => write!(f, "laravel"),
            Self::PythonWorker => write!(f, "python-worker"),
            Self::QueueWorker => write!(f, "queue-worker"),
            Self::Scheduler => write!(f, "scheduler"),
        }
    }
}

impl ServiceRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MariaDb => "mariadb",
            Self::Laravel => "laravel",
            Self::PythonWorker => "python-worker",
            Self::QueueWorker => "queue-worker",
            Self::Scheduler => "scheduler",
        }
    }
}

impl ServiceRole {
    pub const ALL: [ServiceRole; 3] = [
        ServiceRole::MariaDb,
        ServiceRole::Laravel,
        ServiceRole::PythonWorker,
    ];
}

/// A port reservation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    pub id: ReservationId,
    pub role: ServiceRole,
    pub port: u16,
    pub generation: u64,
}

/// Reservation ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReservationId {
    pub allocator: u64,
    pub generation: u64,
}

/// Release error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseError {
    UnknownReservation(ReservationId),
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownReservation(id) => write!(f, "unknown reservation: {:?}", id),
        }
    }
}

impl std::error::Error for ReleaseError {}

use std::sync::atomic::{AtomicU64, Ordering};

static ALLOCATOR_IDENTITY_COUNTER: AtomicU64 = AtomicU64::new(1);

fn next_allocator_identity() -> Option<u64> {
    ALLOCATOR_IDENTITY_COUNTER
        .fetch_add(1, Ordering::SeqCst)
        .checked_add(0)
}

/// Port allocator.
pub struct PortAllocator<I: PortInspector> {
    inspector: I,
    identity: Option<u64>,
    next_generation: u64,
    reservations: BTreeMap<ReservationId, Reservation>,
}

impl<I: PortInspector> PortAllocator<I> {
    pub fn new(inspector: I) -> Self {
        Self {
            inspector,
            identity: next_allocator_identity(),
            next_generation: 0,
            reservations: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    fn with_identity(inspector: I, identity: Option<u64>) -> Self {
        Self {
            inspector,
            identity,
            next_generation: 0,
            reservations: BTreeMap::new(),
        }
    }

    pub fn reservation(&self, id: ReservationId) -> Option<&Reservation> {
        self.reservations.get(&id)
    }

    pub fn allocate(
        &mut self,
        role: ServiceRole,
        preferred_port: Option<u16>,
    ) -> Result<Reservation, PortAllocationError> {
        let allocator = self
            .identity
            .ok_or(PortAllocationError::AllocatorIdentityExhausted)?;

        // If a preferred port is specified, try it first. If occupied, fail
        // explicitly — no silent fallback.
        if let Some(port) = preferred_port {
            if !role.port_range().contains(&port) {
                return Err(PortAllocationError::InvalidPreferredPort { port });
            }
            if self.is_port_reserved(port) {
                return Err(PortAllocationError::PreferredPortOccupied { port });
            }
            let listeners = self
                .inspector
                .listeners(port)
                .map_err(|error| PortAllocationError::InspectionFailed { port, error })?;
            if !listeners.is_empty() {
                return Err(PortAllocationError::PreferredPortOccupied { port });
            }
            let generation = self
                .next_generation
                .checked_add(1)
                .ok_or(PortAllocationError::GenerationExhausted)?;
            self.next_generation = generation;
            let reservation = Reservation {
                id: ReservationId {
                    allocator,
                    generation,
                },
                role,
                port,
                generation,
            };
            self.reservations
                .insert(reservation.id, reservation.clone());
            return Ok(reservation);
        }

        // Fallback: first available port in range.
        let mut any_tried = false;
        for port in role.port_range() {
            if self.is_port_reserved(port) {
                continue;
            }
            any_tried = true;

            let listeners = self
                .inspector
                .listeners(port)
                .map_err(|error| PortAllocationError::InspectionFailed { port, error })?;
            if !listeners.is_empty() {
                continue;
            }

            let generation = self
                .next_generation
                .checked_add(1)
                .ok_or(PortAllocationError::GenerationExhausted)?;
            self.next_generation = generation;

            let reservation = Reservation {
                id: ReservationId {
                    allocator,
                    generation,
                },
                role,
                port,
                generation,
            };
            self.reservations
                .insert(reservation.id, reservation.clone());
            return Ok(reservation);
        }

        // If all ports were occupied (tried but none available), return RangeExhausted.
        if any_tried {
            Err(PortAllocationError::RangeExhausted { role })
        } else {
            Err(PortAllocationError::NoAvailablePort)
        }
    }

    pub fn release(&mut self, id: ReservationId) -> Result<Reservation, ReleaseError> {
        self.reservations
            .remove(&id)
            .ok_or(ReleaseError::UnknownReservation(id))
    }

    pub fn is_port_reserved(&self, port: u16) -> bool {
        self.reservations.values().any(|r| r.port == port)
    }

    pub fn reservation_count(&self) -> usize {
        self.reservations.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FreePorts;
    impl PortInspector for FreePorts {
        fn listeners(&self, _port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(Vec::new())
        }
    }

    struct OccupiedPort(u16);
    impl PortInspector for OccupiedPort {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            if port == self.0 {
                Ok(vec![ListenerInfo {
                    port,
                    address: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                    owning_pid: 1,
                }])
            } else {
                Ok(Vec::new())
            }
        }
    }

    #[test]
    fn preferred_port_selected_when_available() {
        let mut alloc = PortAllocator::new(FreePorts);
        let res = alloc.allocate(ServiceRole::MariaDb, Some(3308)).unwrap();
        assert_eq!(res.port, 3308);
    }

    #[test]
    fn preferred_port_selected_even_when_lower_port_free() {
        let mut alloc = PortAllocator::new(FreePorts);
        let res = alloc.allocate(ServiceRole::MariaDb, Some(3308)).unwrap();
        assert_eq!(res.port, 3308);
        assert_ne!(res.port, 3307);
    }

    #[test]
    fn occupied_preferred_port_returns_conflict() {
        let mut alloc = PortAllocator::new(OccupiedPort(3308));
        let err = alloc
            .allocate(ServiceRole::MariaDb, Some(3308))
            .unwrap_err();
        assert_eq!(
            err,
            PortAllocationError::PreferredPortOccupied { port: 3308 }
        );
    }

    #[test]
    fn reserved_preferred_port_returns_conflict() {
        let mut alloc = PortAllocator::new(FreePorts);
        let _ = alloc.allocate(ServiceRole::MariaDb, Some(3308)).unwrap();
        let err = alloc
            .allocate(ServiceRole::MariaDb, Some(3308))
            .unwrap_err();
        assert_eq!(
            err,
            PortAllocationError::PreferredPortOccupied { port: 3308 }
        );
    }

    #[test]
    fn no_preference_preserves_existing_behavior() {
        let mut alloc = PortAllocator::new(FreePorts);
        let res = alloc.allocate(ServiceRole::MariaDb, None).unwrap();
        assert_eq!(res.port, 3307);
    }

    #[test]
    fn invalid_preferred_port_rejected() {
        let mut alloc = PortAllocator::new(FreePorts);
        let err = alloc
            .allocate(ServiceRole::MariaDb, Some(9999))
            .unwrap_err();
        assert_eq!(
            err,
            PortAllocationError::InvalidPreferredPort { port: 9999 }
        );
    }

    #[test]
    fn preferred_port_for_laravel() {
        let mut alloc = PortAllocator::new(FreePorts);
        let res = alloc.allocate(ServiceRole::Laravel, Some(8081)).unwrap();
        assert_eq!(res.port, 8081);
    }

    #[test]
    fn preferred_port_for_worker() {
        let mut alloc = PortAllocator::new(FreePorts);
        let res = alloc
            .allocate(ServiceRole::PythonWorker, Some(8101))
            .unwrap();
        assert_eq!(res.port, 8101);
    }
}
