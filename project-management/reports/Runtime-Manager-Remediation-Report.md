# Runtime Manager Remediation Report (2026-12-01)

## Scope

Phase 1 investigation and controlled remediation for the Runtime Manager,
startup, readiness, graceful shutdown, queue worker, scheduler, Python worker
and service failure detection.

No final installer acceptance, Stage H revalidation or final release decision
was performed in this phase.

## Method

Reviewed:

- `project-management/reports/Desktop-Release-Completion-Baseline.md`
- `project-management/reports/Stage-G-Blocker-Root-Cause-Analysis.md`
- `project-management/reports/Stage-G-Final-Reacceptance.md`
- current Runtime Manager source under `runtime-manager/src/`
- current Rust unit test suite

Focused automated verification:

```text
cargo test --release --lib
```

Result:

```text
586 passed, 0 failed, 0 ignored
```

No source code was changed during this phase. No speculative remediation was
applied.

## Source areas inspected

- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/stop_lifecycle.rs`
- `runtime-manager/src/server.rs`
- `runtime-manager/src/process_registry.rs`
- `runtime-manager/src/service_spec.rs`
- `runtime-manager/src/activity.rs`
- `runtime-manager/src/control_client.rs`
- `runtime-manager/src/readiness.rs`
- `runtime-manager/src/worker_probe.rs`
- `runtime-manager/src/command_supervision.rs`
- `runtime-manager/src/recovery.rs`
- `runtime-manager/src/quarantine.rs`
- `runtime-manager/tests/*`

## Investigation findings

### 1. Startup and readiness

The current source retains the previously identified lock-contention correction:
worker URL resolution uses `ProcessRegistry` rather than holding the orchestrator
lock. Startup ordering and readiness are represented as explicit dependency
progression: MariaDB, Laravel, then Python worker. The unit suite contains
coverage for startup order, readiness timeout, retry behavior, identity
verification, quarantine and partial startup.

No new startup defect was confirmed from static inspection or the focused Rust
test suite.

### 2. Shutdown and activity evidence

The stop path is fail-closed and dependency-ordered:

1. Python worker drain and exit.
2. Laravel drain and exit.
3. MariaDB shutdown.
4. Final activity recheck.
5. Lifecycle transition to `Stopped` only when all verified exits and quarantine
   conditions are satisfied.

Activity sources are combined fail-closed. Unknown, stale or unreachable
sources are never treated as idle. Independently verified exits are excluded from
later activity checks. This directly addresses the historical
`activity_laravel_unknown` / `STOP_BLOCKED` condition.

No new shutdown defect was confirmed from static inspection or the focused Rust
test suite. The remaining uncertainty is live process behavior, not a confirmed
unit-level defect.

### 3. PID ownership and child-process tracking

The process registry and identity gate require verified process identity, port
ownership and PID/start-time consistency. Quarantine and command supervision are
append-only and fail closed. No broad process-name termination is used.

No new ownership or child-tracking defect was confirmed from static inspection or
the focused Rust test suite.

### 4. Queue worker and scheduler

Runtime Manager has distinct `QueueWorker` and `Scheduler` service/command roles.
Queue and scheduler command activity are tracked separately and fail closed when
their sources are unknown. Service specs use the packaged layout and authoritative
state directory.

The Rust unit suite covers command supervision, unexpected exits, restart
bounds, active queue/scheduler blocking and graceful command stop. However, no
live synthetic queue job or scheduler task was executed in this phase.

### 5. Python worker

The Python worker is modeled as a required service in the startup plan. Runtime
Manager discovers the configured Python executable and launcher path and tracks
the worker through identity verification and readiness. Missing or unsafe runtime
configuration fails closed.

No new Python worker defect was confirmed from static inspection or the focused
Rust test suite. Live Python availability and dependency behavior remain
unverified.

### 6. Service failure detection and recovery

Recovery and quarantine modules are present and fail closed. The unit suite
covers quarantine, recovery, retry and restart bounds. No infinite restart loop
was identified in the inspected source.

## Confirmed root causes

No additional confirmed root cause was identified in Phase 1.

The historical root causes previously identified remain the relevant context:

1. Lifecycle-lock contention during cold start, amplified by unbounded PHP pipe
   reads.
2. Missing migrations as an independent prerequisite gap, not the readiness
   timeout cause.
3. `STOP_BLOCKED` as a fail-closed consequence of failed readiness/activity
   evidence.
4. Queue/scheduler/Python lifecycle and workload execution not yet proven live.

Those historical corrections are present in the current source and covered by the
focused Rust test suite.

## Changes made

No source code changes were made in Phase 1.

Reason: no confirmed defect was identified from static inspection or the focused
unit-test suite. Speculative changes were deliberately avoided.

## Remaining blockers

1. Graceful shutdown is not proven in a live runtime.
2. Queue worker synthetic workload is not proven.
3. Scheduler synthetic workload is not proven.
4. Python worker availability and dependency behavior are not proven live.
5. Five consecutive start/stop cycles are not verified.
6. Service failure detection and recovery are not proven live.
7. The final installer differs from the historical installer and must be
   revalidated.
8. Stage H must be revalidated against the final corrected installer.

## What has not yet been tested

- Live Stage G lifecycle matrix.
- Five-cycle start/stop acceptance.
- Queue job execution and result verification.
- Scheduler task execution and result verification.
- Python worker lifecycle in an installed runtime.
- Service failure detection and recovery in a live runtime.
- Installed Desktop runtime acceptance.
- Update and rollback compatibility.
- Final Stage H revalidation.

## Phase 1 verdict

**BLOCKED for final release purposes, but no new code defect was confirmed in
Phase 1.**

The Runtime Manager unit suite passes. The remaining blockers are live and
installed-runtime acceptance gaps, not a confirmed unit-level defect. Phase 1 did
not change code or historical evidence.

## Next phase

Phase 2 should execute focused integration and isolated live lifecycle tests in
disposable roots, beginning with:

1. single cold start and graceful stop,
2. repeated start/stop cycles,
3. queue worker synthetic workload,
4. scheduler synthetic workload,
5. Python worker lifecycle where required.

No final release decision should be made until those tests pass.
