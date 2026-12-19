//! D-07: aggregated, fail-closed activity evidence for Stop authorization.
//!
//! Three independent sources are combined: Laravel active HTTP requests,
//! Browser Dashboard session leases, and Worker in-flight tasks. An unknown,
//! stale or unreachable source is never treated as "no activity".

/// Freshness/classification of one activity source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityState {
    Known,
    Unknown,
    Stale,
}

impl ActivityState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Known => "known",
            Self::Unknown => "unknown",
            Self::Stale => "stale",
        }
    }
}

/// One source observation. Counts are non-secret; no client IDs or tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityObservation {
    pub source: &'static str,
    pub state: ActivityState,
    pub active_requests: u64,
    pub dashboard_leases: u64,
    pub worker_in_flight: u64,
    /// Active Laravel queue jobs observed for the managed Queue Worker.
    pub queue_in_flight: u64,
    /// Active schedule execution observed for the managed Scheduler.
    pub scheduler_in_flight: u64,
}

impl ActivityObservation {
    /// A fresh zero-count observation for one known source.
    pub fn known(source: &'static str) -> Self {
        Self {
            source,
            state: ActivityState::Known,
            active_requests: 0,
            dashboard_leases: 0,
            worker_in_flight: 0,
            queue_in_flight: 0,
            scheduler_in_flight: 0,
        }
    }

    /// A fresh Queue Worker observation. A zero count is only meaningful when
    /// the source is Known; an unknown source never proves an idle queue.
    pub fn queue(source: &'static str, in_flight: u64) -> Self {
        Self {
            queue_in_flight: in_flight,
            ..Self::known(source)
        }
    }

    /// A fresh Scheduler observation with the same fail-closed semantics.
    pub fn scheduler(source: &'static str, in_flight: u64) -> Self {
        Self {
            scheduler_in_flight: in_flight,
            ..Self::known(source)
        }
    }
}

/// Aggregated snapshot. Empty observations means "unknown", never "clear".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivitySnapshot {
    pub observations: Vec<ActivityObservation>,
}

impl ActivitySnapshot {
    pub fn unknown_sources(&self) -> Vec<&'static str> {
        self.observations
            .iter()
            .filter(|entry| entry.state != ActivityState::Known)
            .map(|entry| entry.source)
            .collect()
    }

    pub fn active_requests(&self) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.state == ActivityState::Known)
            .map(|entry| entry.active_requests)
            .sum()
    }

    pub fn dashboard_leases(&self) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.state == ActivityState::Known)
            .map(|entry| entry.dashboard_leases)
            .sum()
    }

    pub fn worker_in_flight(&self) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.state == ActivityState::Known)
            .map(|entry| entry.worker_in_flight)
            .sum()
    }

    pub fn queue_in_flight(&self) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.state == ActivityState::Known)
            .map(|entry| entry.queue_in_flight)
            .sum()
    }

    pub fn scheduler_in_flight(&self) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.state == ActivityState::Known)
            .map(|entry| entry.scheduler_in_flight)
            .sum()
    }

    /// Raw command count for one source, including stale observations. Stale
    /// evidence cannot prove activity is clear, and a stale non-zero count is
    /// still reported as active rather than silently becoming idle.
    fn command_activity_count(&self, source: &str) -> u64 {
        self.observations
            .iter()
            .filter(|entry| entry.source == source)
            .map(|entry| match source {
                "queue" => entry.queue_in_flight,
                "scheduler" => entry.scheduler_in_flight,
                _ => 0,
            })
            .sum()
    }

    /// Command shutdown authorization is separate from the three core-service
    /// gates. A missing or stale command source is never equivalent to zero
    /// activity: the corresponding command is not signalled.
    pub fn command_activity_clear(
        &self,
        role: crate::port_alloc::ServiceRole,
    ) -> Result<(), Vec<&'static str>> {
        use crate::port_alloc::ServiceRole;

        let (source, unknown_code, active_code) = match role {
            ServiceRole::QueueWorker => ("queue", "activity_queue_unknown", "queue_jobs_active"),
            ServiceRole::Scheduler => (
                "scheduler",
                "activity_scheduler_unknown",
                "scheduler_active",
            ),
            _ => return Ok(()),
        };
        let known = self
            .observations
            .iter()
            .any(|entry| entry.source == source && entry.state == ActivityState::Known);
        let count = self.command_activity_count(source);
        let mut problems = Vec::new();
        if !known {
            problems.push(unknown_code);
        }
        if count > 0 {
            problems.push(active_code);
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }

    /// Stop is authorized only when every source is fresh and all counts zero.
    pub fn is_clear(&self) -> bool {
        !self.observations.is_empty()
            && self.unknown_sources().is_empty()
            && self.active_requests() == 0
            && self.dashboard_leases() == 0
            && self.worker_in_flight() == 0
    }

    /// Safe reason codes for blocked/pending results.
    pub fn reason_codes(&self) -> Vec<&'static str> {
        let mut codes = Vec::new();
        for source in self.unknown_sources() {
            codes.push(match source {
                "laravel" => "activity_laravel_unknown",
                "dashboard" => "activity_dashboard_unknown",
                "worker" => "activity_worker_unknown",
                "queue" => "activity_queue_unknown",
                "scheduler" => "activity_scheduler_unknown",
                _ => "activity_unknown",
            });
        }
        if self.active_requests() > 0 {
            codes.push("laravel_requests_active");
        }
        if self.dashboard_leases() > 0 {
            codes.push("dashboard_sessions_active");
        }
        if self.worker_in_flight() > 0 {
            codes.push("worker_tasks_active");
        }
        if self.queue_in_flight() > 0 {
            codes.push("queue_jobs_active");
        }
        if self.scheduler_in_flight() > 0 {
            codes.push("scheduler_active");
        }
        codes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityError {
    Unknown,
    Stale,
    Unavailable,
    /// The Laravel activity endpoint could not be observed. Kept distinct so a
    /// Stop diagnosis names the failing source without exposing any address or
    /// token.
    LaravelUnknown,
    /// The Worker control endpoint could not be observed. This is fail-closed
    /// evidence of an unknown source, never evidence of an idle Worker.
    WorkerUnknown,
}

impl ActivityError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unknown => "activity_unknown",
            Self::Stale => "activity_stale",
            Self::Unavailable => "activity_unavailable",
            Self::LaravelUnknown => "activity_laravel_unknown",
            Self::WorkerUnknown => "activity_worker_unknown",
        }
    }
}

/// Injectable activity source. Production adapters query the Laravel control
/// endpoint and the Worker control endpoint; tests supply canned observations.
pub trait ActivitySource {
    /// Full observation used by the initial Stop gate: every required source.
    fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError>;

    /// Observation after specific services have been independently confirmed
    /// stopped through the process identity gate. Their HTTP endpoints may be
    /// gone; those services contribute a Known/zero observation instead of an
    /// availability failure. This never treats endpoint loss alone as exit
    /// evidence — callers must pass only independently verified roles.
    fn observe_excluding(
        &self,
        _verified_stopped: &[crate::port_alloc::ServiceRole],
    ) -> Result<Vec<ActivityObservation>, ActivityError> {
        self.observe()
    }
}

/// A detached observation that can be handed to a second consumer without
/// issuing another network request. Used when one authenticated Stop must gate
/// both command shutdown and the core reverse-order lifecycle.
#[derive(Debug, Clone)]
pub struct ObservedActivitySource {
    observations: Vec<ActivityObservation>,
}

impl ObservedActivitySource {
    pub fn new(observations: Vec<ActivityObservation>) -> Self {
        Self { observations }
    }

    pub fn snapshot(&self) -> ActivitySnapshot {
        ActivitySnapshot {
            observations: self.observations.clone(),
        }
    }
}

impl ActivitySource for ObservedActivitySource {
    fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
        Ok(self.observations.clone())
    }
}

/// Fail-closed source for callers with no reliable activity information.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoActivitySource;

impl ActivitySource for NoActivitySource {
    fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
        Err(ActivityError::Unknown)
    }
}

/// Combines sources. A single failing source makes the whole snapshot unknown.
pub struct CompositeActivitySource {
    sources: Vec<Box<dyn ActivitySource + Send + Sync>>,
}

impl CompositeActivitySource {
    pub fn new(sources: Vec<Box<dyn ActivitySource + Send + Sync>>) -> Self {
        Self { sources }
    }
}

impl ActivitySource for CompositeActivitySource {
    fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
        let mut all = Vec::new();
        for source in &self.sources {
            match source.observe() {
                Ok(mut observations) => all.append(&mut observations),
                Err(ActivityError::Stale) => all.push(ActivityObservation {
                    source: "laravel",
                    state: ActivityState::Stale,
                    active_requests: 0,
                    dashboard_leases: 0,
                    worker_in_flight: 0,
                    ..ActivityObservation::known("laravel")
                }),
                Err(_) => all.push(ActivityObservation {
                    source: "laravel",
                    state: ActivityState::Unknown,
                    active_requests: 0,
                    dashboard_leases: 0,
                    worker_in_flight: 0,
                    ..ActivityObservation::known("laravel")
                }),
            }
        }
        Ok(ActivitySnapshot { observations: all }.observations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticSource(Vec<ActivityObservation>);

    impl ActivitySource for StaticSource {
        fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
            Ok(self.0.clone())
        }
    }

    fn known(source: &'static str, requests: u64, leases: u64, tasks: u64) -> ActivityObservation {
        ActivityObservation {
            active_requests: requests,
            dashboard_leases: leases,
            worker_in_flight: tasks,
            ..ActivityObservation::known(source)
        }
    }

    #[test]
    fn all_sources_clear_authorizes_stop() {
        let source = CompositeActivitySource::new(vec![Box::new(StaticSource(vec![
            known("laravel", 0, 0, 0),
            known("dashboard", 0, 0, 0),
            known("worker", 0, 0, 0),
        ]))]);
        let snapshot = ActivitySnapshot {
            observations: source.observe().expect("observe"),
        };
        assert!(snapshot.is_clear());
        assert!(snapshot.reason_codes().is_empty());
    }

    #[test]
    fn unknown_or_active_sources_block_stop() {
        let source = CompositeActivitySource::new(vec![Box::new(StaticSource(vec![
            known("laravel", 1, 0, 0),
            known("dashboard", 0, 2, 0),
            ActivityObservation {
                source: "worker",
                state: ActivityState::Unknown,
                active_requests: 0,
                dashboard_leases: 0,
                worker_in_flight: 0,
                ..ActivityObservation::known("worker")
            },
        ]))]);
        let snapshot = ActivitySnapshot {
            observations: source.observe().expect("observe"),
        };
        assert!(!snapshot.is_clear());
        let reasons = snapshot.reason_codes();
        assert!(reasons.contains(&"laravel_requests_active"));
        assert!(reasons.contains(&"dashboard_sessions_active"));
        assert!(reasons.contains(&"activity_worker_unknown"));
    }

    #[test]
    fn command_activity_requires_an_explicit_fresh_source() {
        let snapshot = ActivitySnapshot::default();
        assert_eq!(
            snapshot.command_activity_clear(crate::port_alloc::ServiceRole::QueueWorker),
            Err(vec!["activity_queue_unknown"])
        );
        assert_eq!(
            snapshot.command_activity_clear(crate::port_alloc::ServiceRole::Scheduler),
            Err(vec!["activity_scheduler_unknown"])
        );

        let mut snapshot = ActivitySnapshot {
            observations: vec![
                ActivityObservation::queue("queue", 0),
                ActivityObservation::scheduler("scheduler", 1),
            ],
        };
        assert_eq!(
            snapshot.command_activity_clear(crate::port_alloc::ServiceRole::QueueWorker),
            Ok(())
        );
        assert_eq!(
            snapshot.command_activity_clear(crate::port_alloc::ServiceRole::Scheduler),
            Err(vec!["scheduler_active"])
        );
        snapshot.observations[1].state = ActivityState::Stale;
        assert_eq!(
            snapshot.command_activity_clear(crate::port_alloc::ServiceRole::Scheduler),
            Err(vec!["activity_scheduler_unknown", "scheduler_active"])
        );
    }

    #[test]
    fn empty_snapshot_is_never_clear() {
        assert!(!ActivitySnapshot::default().is_clear());
        assert_eq!(
            NoActivitySource.observe().unwrap_err().code(),
            "activity_unknown"
        );
    }

    #[test]
    fn transport_errors_report_the_failing_source_without_secrets() {
        // R11: source-specific codes replace the single generic token for
        // direct HTTP observation failures. No address, token or response body
        // is retained.
        assert_eq!(
            ActivityError::LaravelUnknown.code(),
            "activity_laravel_unknown"
        );
        assert_eq!(
            ActivityError::WorkerUnknown.code(),
            "activity_worker_unknown"
        );
        assert_eq!(ActivityError::Unknown.code(), "activity_unknown");
    }
}
