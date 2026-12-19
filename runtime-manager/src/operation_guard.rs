//! Shared, atomic Start/Stop operation guard (approved 3C-5J concurrency decision).
//!
//! One helper-scoped guard serializes all lifecycle transitions. It replaces
//! independent Start-only / Stop-only guards so a Start can never race a Stop
//! over process handles or lifecycle state.

use std::sync::atomic::{AtomicU8, Ordering};

/// Current lifecycle operation. Numeric values map directly to the atomic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Idle,
    Starting,
    Stopping,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Starting => "starting",
            Self::Stopping => "stopping",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Starting => 1,
            Self::Stopping => 2,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Starting,
            2 => Self::Stopping,
            _ => Self::Idle,
        }
    }
}

/// Atomic guard shared by all IPC worker threads.
#[derive(Debug)]
pub struct OperationGuard {
    state: AtomicU8,
}

impl Default for OperationGuard {
    fn default() -> Self {
        Self {
            state: AtomicU8::new(Operation::Idle.code()),
        }
    }
}

impl OperationGuard {
    /// Atomically acquires one operation. Returns the previous state on
    /// failure so callers can emit a structured conflict code.
    pub fn try_acquire(&self, operation: Operation) -> Result<(), Operation> {
        let current = Operation::from_code(self.state.load(Ordering::SeqCst));
        if current != Operation::Idle {
            return Err(current);
        }
        match self.state.compare_exchange(
            Operation::Idle.code(),
            operation.code(),
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => Ok(()),
            Err(code) => Err(Operation::from_code(code)),
        }
    }

    /// Releases the guard only from the matching operation, so a stale release
    /// cannot clear another operation's ownership.
    pub fn release(&self, operation: Operation) {
        let _ = self.state.compare_exchange(
            operation.code(),
            Operation::Idle.code(),
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    }

    pub fn current(&self) -> Operation {
        Operation::from_code(self.state.load(Ordering::SeqCst))
    }

    pub fn is_idle(&self) -> bool {
        self.current() == Operation::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn only_one_operation_can_be_active() {
        let guard = OperationGuard::default();
        assert_eq!(guard.current(), Operation::Idle);
        assert!(guard.try_acquire(Operation::Starting).is_ok());
        assert_eq!(
            guard.try_acquire(Operation::Stopping),
            Err(Operation::Starting)
        );
        assert_eq!(
            guard.try_acquire(Operation::Starting),
            Err(Operation::Starting)
        );
        guard.release(Operation::Stopping); // stale release cannot clear it
        assert_eq!(guard.current(), Operation::Starting);
        guard.release(Operation::Starting);
        assert!(guard.is_idle());
    }

    #[test]
    fn concurrent_acquisitions_have_exactly_one_winner() {
        let guard = Arc::new(OperationGuard::default());
        let mut handles = Vec::new();
        for index in 0..8 {
            let guard = Arc::clone(&guard);
            let operation = if index % 2 == 0 {
                Operation::Starting
            } else {
                Operation::Stopping
            };
            handles.push(thread::spawn(move || guard.try_acquire(operation).is_ok()));
        }
        let winners: usize = handles
            .into_iter()
            .map(|handle| handle.join().expect("thread"))
            .filter(|won| *won)
            .count();
        assert_eq!(winners, 1);
    }
}
