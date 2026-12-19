//! Aggregate runtime lifecycle state machine.
//!
//! Stage 3B adds a typed, in-memory lifecycle state machine and the IPC
//! contracts that expose it. This module never launches, stops, restarts,
//! adopts or terminates a process. Transitions are explicit and validated;
//! invalid transitions are rejected and leave the current state unchanged.
//!
//! No automatic restart or automatic transition after a crash is performed.

use std::fmt;

/// Approved Stage 3A aggregate lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LifecycleState {
    Stopped,
    Starting,
    MariaDbStarting,
    DatabaseReady,
    LaravelStarting,
    LaravelHealthy,
    WorkerStarting,
    Ready,
    Degraded,
    Failed,
    Stopping,
}

impl LifecycleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::MariaDbStarting => "mariadb_starting",
            Self::DatabaseReady => "database_ready",
            Self::LaravelStarting => "laravel_starting",
            Self::LaravelHealthy => "laravel_healthy",
            Self::WorkerStarting => "worker_starting",
            Self::Ready => "ready",
            Self::Degraded => "degraded",
            Self::Failed => "failed",
            Self::Stopping => "stopping",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "stopped" => Some(Self::Stopped),
            "starting" => Some(Self::Starting),
            "mariadb_starting" => Some(Self::MariaDbStarting),
            "database_ready" => Some(Self::DatabaseReady),
            "laravel_starting" => Some(Self::LaravelStarting),
            "laravel_healthy" => Some(Self::LaravelHealthy),
            "worker_starting" => Some(Self::WorkerStarting),
            "ready" => Some(Self::Ready),
            "degraded" => Some(Self::Degraded),
            "failed" => Some(Self::Failed),
            "stopping" => Some(Self::Stopping),
            _ => None,
        }
    }

    /// Returns the set of states that may legally follow this state.
    pub fn allowed_transitions(&self) -> &'static [LifecycleState] {
        match self {
            Self::Stopped => &[Self::Starting],
            Self::Starting => &[
                Self::MariaDbStarting,
                Self::Degraded,
                Self::Failed,
                Self::Stopping,
            ],
            Self::MariaDbStarting => &[
                Self::DatabaseReady,
                Self::Degraded,
                Self::Failed,
                Self::Stopping,
            ],
            Self::DatabaseReady => &[
                Self::LaravelStarting,
                Self::Degraded,
                Self::Failed,
                Self::Stopping,
            ],
            Self::LaravelStarting => &[
                Self::LaravelHealthy,
                Self::Degraded,
                Self::Failed,
                Self::Stopping,
            ],
            Self::LaravelHealthy => &[
                Self::WorkerStarting,
                Self::Degraded,
                Self::Failed,
                Self::Stopping,
            ],
            Self::WorkerStarting => &[Self::Ready, Self::Degraded, Self::Failed, Self::Stopping],
            Self::Ready => &[Self::Degraded, Self::Failed, Self::Stopping],
            Self::Degraded => &[Self::Ready, Self::Failed, Self::Stopping, Self::Starting],
            Self::Failed => &[Self::Starting, Self::Stopping, Self::Stopped],
            // An incomplete or uncertain shutdown is honestly classified as
            // Degraded (approved 3C-5J state-machine decision). It is never
            // silently reported as Stopped.
            Self::Stopping => &[Self::Stopped, Self::Degraded],
        }
    }

    pub fn can_transition_to(&self, next: &LifecycleState) -> bool {
        self.allowed_transitions().contains(next)
    }
}

impl fmt::Display for LifecycleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured error returned when a transition is rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleError {
    pub code: String,
    pub from: LifecycleState,
    pub to: LifecycleState,
    pub message: String,
}

impl LifecycleError {
    pub fn new(from: LifecycleState, to: LifecycleState) -> Self {
        Self {
            code: "INVALID_TRANSITION".to_string(),
            from,
            to,
            message: format!(
                "transition from {} to {} is not allowed",
                from.as_str(),
                to.as_str()
            ),
        }
    }
}

impl fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// Typed aggregate lifecycle state machine.
#[derive(Debug, Clone)]
pub struct LifecycleStateMachine {
    current: LifecycleState,
}

impl Default for LifecycleStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl LifecycleStateMachine {
    pub fn new() -> Self {
        Self {
            current: LifecycleState::Stopped,
        }
    }

    pub fn from_state(state: LifecycleState) -> Self {
        Self { current: state }
    }

    pub fn current(&self) -> LifecycleState {
        self.current
    }

    pub fn state(&self) -> LifecycleState {
        self.current
    }

    pub fn get_state(&self) -> LifecycleState {
        self.current
    }

    pub fn allowed_transitions(&self) -> &'static [LifecycleState] {
        self.current.allowed_transitions()
    }

    pub fn can_transition_to(&self, next: LifecycleState) -> bool {
        self.current.can_transition_to(&next)
    }

    pub fn is_transition_allowed(&self, next: LifecycleState) -> bool {
        self.can_transition_to(next)
    }

    pub fn transition(&mut self, next: LifecycleState) -> Result<(), LifecycleError> {
        if !self.current.can_transition_to(&next) {
            return Err(LifecycleError::new(self.current, next));
        }
        self.current = next;
        Ok(())
    }

    pub fn try_transition(&mut self, next: LifecycleState) -> Result<(), LifecycleError> {
        self.transition(next)
    }

    pub fn advance(&mut self, next: LifecycleState) -> Result<(), LifecycleError> {
        self.transition(next)
    }

    pub fn move_to(&mut self, next: LifecycleState) -> Result<(), LifecycleError> {
        self.transition(next)
    }

    pub fn set_state_unchecked(&mut self, next: LifecycleState) {
        self.current = next;
    }
}

/// Free helper: is a transition from `from` to `to` valid?
pub fn valid_transition(from: LifecycleState, to: LifecycleState) -> bool {
    from.can_transition_to(&to)
}

pub fn is_valid_transition(from: LifecycleState, to: LifecycleState) -> bool {
    valid_transition(from, to)
}

pub fn allowed_transitions_from(state: LifecycleState) -> &'static [LifecycleState] {
    state.allowed_transitions()
}

pub fn transitions_from(state: LifecycleState) -> &'static [LifecycleState] {
    state.allowed_transitions()
}

// Type aliases for compatibility with alternative naming.
pub type Lifecycle = LifecycleStateMachine;
pub type AggregateLifecycle = LifecycleStateMachine;
pub type AggregateLifecycleState = LifecycleState;
pub type ServiceLifecycleState = LifecycleState;
pub type LifecycleTransitionError = LifecycleError;
pub type StateTransitionError = LifecycleError;
pub type TransitionError = LifecycleError;

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_STATES: [LifecycleState; 11] = [
        LifecycleState::Stopped,
        LifecycleState::Starting,
        LifecycleState::MariaDbStarting,
        LifecycleState::DatabaseReady,
        LifecycleState::LaravelStarting,
        LifecycleState::LaravelHealthy,
        LifecycleState::WorkerStarting,
        LifecycleState::Ready,
        LifecycleState::Degraded,
        LifecycleState::Failed,
        LifecycleState::Stopping,
    ];

    #[test]
    fn initial_state_is_stopped() {
        let sm = LifecycleStateMachine::new();
        assert_eq!(sm.current(), LifecycleState::Stopped);
    }

    #[test]
    fn every_allowed_transition_succeeds_and_changes_state() {
        for from in ALL_STATES {
            for &to in from.allowed_transitions() {
                let mut sm = LifecycleStateMachine::from_state(from);
                assert!(sm.transition(to).is_ok(), "{:?} -> {:?}", from, to);
                assert_eq!(sm.current(), to);
            }
        }
    }

    #[test]
    fn every_rejected_transition_is_rejected_and_preserves_state() {
        let mut rejected = 0usize;
        let mut allowed = 0usize;
        for from in ALL_STATES {
            for to in ALL_STATES {
                if from.can_transition_to(&to) {
                    allowed += 1;
                    continue;
                }
                rejected += 1;

                let mut sm = LifecycleStateMachine::from_state(from);
                let before = sm.current();
                let err = sm
                    .transition(to)
                    .expect_err("rejected transition must return an error");
                assert_eq!(err.code, "INVALID_TRANSITION", "{:?} -> {:?}", from, to);
                assert_eq!(err.from, from, "{:?} -> {:?}", from, to);
                assert_eq!(err.to, to, "{:?} -> {:?}", from, to);
                assert_eq!(sm.current(), before, "{:?} -> {:?}", from, to);
            }
        }

        // Every state pair is covered by exactly one of the two outcomes.
        assert_eq!(rejected + allowed, ALL_STATES.len() * ALL_STATES.len());
        assert!(rejected > 0, "there must be rejected transitions");
    }

    #[test]
    fn no_automatic_restart_or_crash_transition_exists() {
        // Reading state or querying transitions must never advance the machine.
        let mut sm = LifecycleStateMachine::from_state(LifecycleState::Ready);
        for _ in 0..1_000 {
            assert_eq!(sm.current(), LifecycleState::Ready);
            assert_eq!(sm.state(), LifecycleState::Ready);
            assert_eq!(sm.get_state(), LifecycleState::Ready);
            let _ = sm.allowed_transitions();
        }
        assert_eq!(sm.current(), LifecycleState::Ready);

        // A crash recorded as `failed` is terminal until the caller explicitly
        // transitions; nothing recovers automatically to a healthy state.
        assert!(sm.transition(LifecycleState::Failed).is_ok());
        for _ in 0..1_000 {
            assert_eq!(sm.current(), LifecycleState::Failed);
        }
        assert!(!sm.can_transition_to(LifecycleState::Ready));
        assert!(!sm.can_transition_to(LifecycleState::LaravelHealthy));
        assert!(!sm.can_transition_to(LifecycleState::WorkerStarting));
        assert_eq!(sm.current(), LifecycleState::Failed);

        // Recovery is an explicit, caller-issued transition.
        assert!(sm.transition(LifecycleState::Stopped).is_ok());
        assert_eq!(sm.current(), LifecycleState::Stopped);
    }

    #[test]
    fn invalid_transition_preserves_state() {
        let mut sm = LifecycleStateMachine::from_state(LifecycleState::Stopped);
        let before = sm.current();
        let err = sm.transition(LifecycleState::Ready).unwrap_err();
        assert_eq!(err.from, LifecycleState::Stopped);
        assert_eq!(err.to, LifecycleState::Ready);
        assert_eq!(err.code, "INVALID_TRANSITION");
        assert_eq!(sm.current(), before);
    }

    #[test]
    fn self_transition_is_rejected() {
        let mut sm = LifecycleStateMachine::from_state(LifecycleState::Ready);
        assert!(sm.transition(LifecycleState::Ready).is_err());
        assert_eq!(sm.current(), LifecycleState::Ready);
    }

    #[test]
    fn aliases_work() {
        let mut sm = Lifecycle::default();
        assert_eq!(sm.state(), LifecycleState::Stopped);
        assert!(sm.advance(LifecycleState::Starting).is_ok());
        assert_eq!(sm.get_state(), LifecycleState::Starting);
    }
}
