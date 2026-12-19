//! Stage 3C-5I-R1: containment for spawned children that could not be brought
//! under helper-owned Job Object control.
//!
//! A child that was successfully spawned but could not be assigned (or whose
//! live identity could not be captured) keeps running after its Rust `Child`
//! handle is dropped. This module keeps that handle alive for the helper's
//! lifetime, records the best available identity evidence, and blocks a second
//! Start from launching a duplicate of the same service while the child is
//! still alive.
//!
//! Quarantine is **not** managed state: the child is never registered in the
//! normal `ProcessRegistry`, never treated as Job Object-owned, never adopted,
//! never restarted, and never terminated. No auto-cleanup or retry exists.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::sync::Mutex;

use crate::identity::path_eq;
use crate::inspect::{InspectionError, LiveIdentity};
use crate::process_registry::ProcessInspector;

/// Fixed, secret-free quarantine classifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarantineState {
    /// Spawned, but `AssignProcessToJobObject` failed.
    UnmanagedChild,
    /// Spawned, but live identity evidence could not be captured.
    IdentityUnknown,
}

impl QuarantineState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnmanagedChild => "unmanaged_child",
            Self::IdentityUnknown => "identity_unknown",
        }
    }
}

/// Full retained record. `pid`/path/start time are kept for future owner
/// diagnosis; they are never serialized into IPC diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinedChild {
    pub service: &'static str,
    pub pid: u32,
    pub executable_path: String,
    pub start_filetime: u64,
    pub state: QuarantineState,
    pub code: &'static str,
    pub observed_unix_ms: u64,
}

/// Identifier-free view for IPC / logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineSnapshot {
    pub service: &'static str,
    pub state: QuarantineState,
    pub code: &'static str,
}

/// Fresh liveness seam. Implemented by the existing read-only process inspector.
pub trait ProcessLiveness {
    fn observe(&self, pid: u32) -> Result<LiveIdentity, InspectionError>;
}

impl<P: ProcessInspector> ProcessLiveness for P {
    fn observe(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
        self.inspect(pid)
    }
}

/// Injectable sink used by the Start coordinator.
pub trait QuarantineSink {
    fn quarantine(&self, record: QuarantinedChild, child: Option<Child>, handle: Option<usize>);
    fn blocks_service(&self, service: &str) -> bool;
    /// True when any retained quarantined child is still live. Stop must block
    /// while such a child exists and cannot be safely accounted for.
    fn has_live_any(&self) -> bool {
        ["mariadb", "laravel", "worker", "queue-worker", "scheduler"]
            .iter()
            .any(|service| self.blocks_service(service))
    }
    fn snapshot(&self) -> Vec<QuarantineSnapshot>;
}

/// Owns quarantined records and their child handles. Nothing here terminates a
/// process; dropping a `Child` handle never terminates the child either.
pub struct QuarantineRegistry<L: ProcessLiveness> {
    records: Mutex<Vec<QuarantinedChild>>,
    handles: Mutex<Vec<Child>>,
    liveness: L,
}

impl<L: ProcessLiveness> QuarantineRegistry<L> {
    pub fn new(liveness: L) -> Self {
        Self {
            records: Mutex::new(Vec::new()),
            handles: Mutex::new(Vec::new()),
            liveness,
        }
    }

    pub fn record_count(&self) -> usize {
        self.records.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    pub fn handle_count(&self) -> usize {
        self.handles.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    fn is_still_live(record: &QuarantinedChild, live: &LiveIdentity) -> bool {
        if live.pid != record.pid {
            return false;
        }
        // Unknown start time means no independent fingerprint is available;
        // fail closed and keep blocking rather than risk a duplicate launch.
        if record.start_filetime == 0 {
            return true;
        }
        live.start_filetime == record.start_filetime
            && (record.executable_path.is_empty()
                || path_eq(&live.executable_path, &record.executable_path))
    }
}

impl<T: QuarantineSink + ?Sized> QuarantineSink for std::sync::Arc<T> {
    fn quarantine(&self, record: QuarantinedChild, child: Option<Child>, handle: Option<usize>) {
        (**self).quarantine(record, child, handle)
    }
    fn blocks_service(&self, service: &str) -> bool {
        (**self).blocks_service(service)
    }
    fn has_live_any(&self) -> bool {
        (**self).has_live_any()
    }
    fn snapshot(&self) -> Vec<QuarantineSnapshot> {
        (**self).snapshot()
    }
}

impl<L: ProcessLiveness> QuarantineSink for QuarantineRegistry<L> {
    fn quarantine(&self, record: QuarantinedChild, child: Option<Child>, _handle: Option<usize>) {
        if let Some(child) = child {
            // Retain the exact spawn handle for the helper's lifetime.
            self.handles
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(child);
        }
        self.records
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(record);
    }

    fn blocks_service(&self, service: &str) -> bool {
        let records: Vec<QuarantinedChild> = self
            .records
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .filter(|record| record.service == service)
            .cloned()
            .collect();
        for record in records {
            match self.liveness.observe(record.pid) {
                Ok(live) => {
                    if Self::is_still_live(&record, &live) {
                        return true;
                    }
                }
                Err(InspectionError::NotFound) => continue,
                // Access denied or inspection failure: fail closed.
                Err(_) => return true,
            }
        }
        false
    }

    fn snapshot(&self) -> Vec<QuarantineSnapshot> {
        self.records
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .map(|record| QuarantineSnapshot {
                service: record.service,
                state: record.state,
                code: record.code,
            })
            .collect()
    }
}

/// Helper for callers that only have a raw spawn handle and want to assert it
/// is a real handle. Never used to identify ownership.
pub fn handle_value(child: &Child) -> usize {
    child.as_raw_handle() as *mut c_void as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";
    const START: u64 = 134_000_000_000_000_000;

    fn live(pid: u32, start: u64) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path: PATH.to_string(),
            start_filetime: start,
            command_line_hash: "ab".repeat(32),
            parent_pid: 1,
        }
    }

    struct ScriptedLiveness {
        results: Mutex<VecDeque<Result<LiveIdentity, InspectionError>>>,
        calls: Arc<AtomicUsize>,
    }

    impl ProcessLiveness for ScriptedLiveness {
        fn observe(&self, _pid: u32) -> Result<LiveIdentity, InspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.results
                .lock()
                .expect("results")
                .pop_front()
                .unwrap_or(Err(InspectionError::NotFound))
        }
    }

    fn registry_with(
        results: Vec<Result<LiveIdentity, InspectionError>>,
    ) -> (QuarantineRegistry<ScriptedLiveness>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let registry = QuarantineRegistry::new(ScriptedLiveness {
            results: Mutex::new(VecDeque::from(results)),
            calls: Arc::clone(&calls),
        });
        (registry, calls)
    }

    fn record() -> QuarantinedChild {
        QuarantinedChild {
            service: "mariadb",
            pid: 1234,
            executable_path: PATH.to_string(),
            start_filetime: START,
            state: QuarantineState::UnmanagedChild,
            code: "job_object_assignment_failed",
            observed_unix_ms: 42,
        }
    }

    #[test]
    fn live_quarantined_child_blocks_its_service() {
        let (registry, _) = registry_with(vec![Ok(live(1234, START))]);
        registry.quarantine(record(), None, None);
        assert!(registry.blocks_service("mariadb"));
        assert!(!registry.blocks_service("worker"));
        let snapshot = registry.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].state.as_str(), "unmanaged_child");
        assert_eq!(snapshot[0].code, "job_object_assignment_failed");
        assert!(!format!("{:?}", snapshot).contains("1234"));
    }

    #[test]
    fn exited_quarantined_child_does_not_block_but_record_is_retained() {
        let (registry, _) = registry_with(vec![Err(InspectionError::NotFound)]);
        registry.quarantine(record(), None, None);
        assert!(!registry.blocks_service("mariadb"));
        assert_eq!(registry.record_count(), 1);
        assert_eq!(registry.snapshot().len(), 1);
    }

    #[test]
    fn pid_reuse_does_not_block_a_different_process() {
        let (registry, _) = registry_with(vec![Ok(live(1234, START + 1))]);
        registry.quarantine(record(), None, None);
        assert!(!registry.blocks_service("mariadb"));
        assert_eq!(registry.record_count(), 1);
    }

    #[test]
    fn unknown_identity_fails_closed_and_keeps_blocking() {
        let (registry, _) = registry_with(vec![Ok(live(1234, 0))]);
        let mut unknown = record();
        unknown.start_filetime = 0;
        unknown.executable_path.clear();
        unknown.state = QuarantineState::IdentityUnknown;
        unknown.code = "identity_capture_failed";
        registry.quarantine(unknown, None, None);
        assert!(registry.blocks_service("mariadb"));
        assert_eq!(registry.snapshot()[0].state.as_str(), "identity_unknown");
    }

    #[test]
    fn inspection_uncertainty_fails_closed() {
        for error in [
            InspectionError::AccessDenied,
            InspectionError::InspectionFailed("x".to_string()),
        ] {
            let (registry, _) = registry_with(vec![Err(error)]);
            registry.quarantine(record(), None, None);
            assert!(registry.blocks_service("mariadb"));
        }
    }

    #[test]
    fn records_are_append_only_with_no_cleanup_or_termination_api() {
        let (registry, _) = registry_with(vec![]);
        registry.quarantine(record(), None, None);
        let mut second = record();
        second.pid = 5678;
        registry.quarantine(second, None, None);
        assert_eq!(registry.record_count(), 2);
        assert_eq!(registry.snapshot().len(), 2);
    }
}
