# Runtime Manager — Phase 2I Gate E Test Design (Design Only)

**Date:** 2026-12-02 (local)
**Status:** DESIGN ONLY — NOT EXECUTED
**Phase 2 status:** BLOCKED (Gate E NOT TESTED)
**Owner approval required before any execution.**

## 1. Scope and Safety Boundaries

This document is a design proposal only. No runtime service was started/stopped, no failure induced, no source/config modified, no live acceptance environment started, no destructive/recovery command run, no `.env`/global config touched, no port 3306/protected R16/R11/R8 accessed, no XAMPP Apache/MySQL/port 8000 touched, no unrelated process killed, no git stage/commit/push, no Stage H/later release gate started.

## 2. Existing Implementation Inspected

### Core lifecycle/orchestration
- `runtime-manager/src/start_lifecycle.rs` — controlled start, preflight, sequential launch, identity verification, bounded readiness; `StartTiming` default readiness timeout 30000ms.
- `runtime-manager/src/stop_lifecycle.rs` — reverse dependency shutdown, activity/identity rechecks, queue/scheduler command lane before core services, never-launched classification, fail-closed identity uncertainty handling.
- `runtime-manager/src/orchestration.rs` — `LifecycleState` coordination with `PlanManager`; `StartupReadiness` adapter seam; `Readiness` (Ready/Pending/Failed); identifier-free status/reporting; fail-closed `NoReadiness`.
- `runtime-manager/src/readiness.rs` — registry-backed readiness: fresh identity verification + service-specific health evidence required; port/listener alone never sufficient.

### Command supervision (queue/scheduler)
- `runtime-manager/src/command_supervision.rs`
  - `CommandRuntimeState`: Starting, Running, Restarting, UnexpectedExit, Degraded, Stopping, Stopped, Failed. `ready()` always false for command processes.
  - `CommandShutdownResult`: NotAttempted, Graceful, Forced, BlockedActivity, IdentityUnverified, Failed.
  - `CommandSupervisor::monitor_once` (L267): detects unexpected exit for Running commands, increments `unexpected_exits`, sets UnexpectedExit, attempts bounded restart if `restarts < max_restarts` else marks Degraded/`restart_limit_reached`.
  - `restart` (L300): launches via `ProcessLauncher`, requires identity capture, assigns Job Object, registers/replaces identity, verifies identity fresh; on failure quarantines/fails closed with fixed codes (`restart_launch_failed`, `identity_capture_failed`, `restart_job_assignment_failed`, `restart_identity_*`).
  - `stop_all` (L385): activity-gated, identity-verified graceful shutdown. Unknown/active queue/scheduler source blocks signal. No identity, no signal. Forced termination only after graceful window and only while exact recorded identity verifies. Reports BlockedActivity/IdentityUnverified/Graceful/Forced/Failed.
  - `monitor_loop` (L493): periodic monitor_once until stop flag.
  - Constants: `DEFAULT_MONITOR_INTERVAL_MS=1000`, `DEFAULT_STOP_TIMEOUT_MS=5000`, `DEFAULT_MAX_RESTARTS=2`.
- `runtime-manager/src/server.rs` — wires command supervisor/monitor_loop after START_OK/start with commands (L1194-L1231 imports/usage); stop command stops monitor (`stop_command_monitor`).

### Identity/ownership/fail-closed
- `runtime-manager/src/process_registry.rs` — registration, verification, registration state; used by readiness and command supervision.
- `runtime-manager/src/identity.rs` — `ProcessIdentity`, roles including LaravelQueue/LaravelScheduler.
- `runtime-manager/src/activity.rs` / `runtime-manager/src/quarantine.rs` — activity observations and quarantine sink used by command stop.

### Existing tests inspected (relevant)
- `command_supervision.rs` tests: activity-blocked real child shutdown (queue/scheduler), missing activity source never proves idle, identity-unverified stop not reported as success, status JSON exposes truthful auxiliary evidence and never claims application readiness.
- `stop_lifecycle.rs` tests: activity gates, never-launched exclusion, identity uncertainty, command stop behavior.
- `start_lifecycle.rs` tests: readiness timeout/failure, ordering, identity verification.

### Observed gap
No automatic health-monitor/restart loop was found for core HTTP services (MariaDB, Laravel, Python worker). Command supervision provides monitor/restart for queue/scheduler commands only. Recovery contracts in `recovery.rs` are offline datadir recovery design, not runtime service failure recovery.

## 3. Proposed Safe Failure Scenario (Owner Approval Required)

### Scenario: Managed Queue Worker Unexpected Exit with Bounded Identity-Verified Restart

**Target service:** `queue-worker` (`ServiceRole::QueueWorker`, `IdentityRole::LaravelQueue`), managed long-running command `php artisan queue:work database --sleep=3 --tries=3` in an isolated Phase 2 acceptance root.

**Why this scenario:** It uses an existing supported failure-detection and bounded recovery mechanism (`CommandSupervisor::monitor_once`/`monitor_loop` + `restart`) already wired in server. It affects only a disposable Phase 2-owned isolated command process. It does not touch MariaDB, Laravel HTTP, Python worker, port 3306, port 8000, XAMPP, or protected resources.

### Controlled induction method (safest feasible option)

**Primary proposal (identity-verified controlled termination, owner-approved):** After runtime is fully ready and queue-worker identity is verified, the test harness identifies the exact managed queue-worker child process using only recorded identity evidence: PID, executable path, start filetime, command-line hash/recorded command line, role, generation, and run-root command-line match. The harness confirms the process is within the isolated Phase 2 acceptance root and is the same recorded supervised child. Only then, with explicit owner approval, it terminates that single PID by a Windows process termination call. This is not arbitrary/unrelated process killing; it is a controlled, identity-verified termination of a known disposable managed child in an isolated test root.

**Safeguards required:**
1. New disposable isolated acceptance root; ports verified free; protected ports 3306/8000 observed unchanged.
2. Capture pre-failure status/snapshot showing queue-worker Running, identity verified, generation/restarts/unexpected_exits.
3. Resolve target only from supervised command identity + run-root command-line match. If any identity field mismatches or is ambiguous, **STOP_TEST / NOT TESTED**.
4. Record PID, executable, command line, parent, start time before action. Confirm command line contains run root and expected `queue:work` args.
5. Terminate only that single PID. Never use process-name kill. Never kill if multiple matches or if command line does not match.
6. If termination fails or identity cannot be re-established, stop and collect evidence; do not retry blindly.

**Alternative (lower-risk, requires small test-harness addition, not implemented in this phase):** Add a narrowly scoped acceptance-only queue job in the isolated staging backend that causes the worker process to exit cleanly from inside the worker (e.g., controlled self-exit). This avoids external termination but requires a small, owner-approved code change. Not proposed for implementation now.

## 4. Execution Sequence (Design Only)

1. **Preflight:** create new isolated root; verify binary hash; verify test ports free; record 3306/8000 owners; start detached helper.
2. **Healthy baseline:** START; wait ready; capture status showing mariadb/laravel/worker ready and queue-worker/scheduler Running, identity verified, restarts=0, unexpected_exits=0.
3. **Controlled failure:** identify queue-worker by recorded identity and run-root evidence; record evidence; perform owner-approved single-PID identity-verified termination.
4. **Detection:** poll status until queue-worker state becomes UnexpectedExit/Restarting/Running or Degraded. Monitor interval 1s; allow bounded window.
5. **Recovery:** expect bounded restart attempt (restarts increments, generation increments, identity re-verified, state returns Running). If restart limit exhausted, expect Degraded with `restart_limit_reached`.
6. **Post-recovery verification:** status shows Running, identity verified, ready remains false at command level (commands never claim app readiness), queue-worker functional if a synthetic queue probe is dispatched; no orphan.
7. **Graceful shutdown:** STOP; expect STOP_OK/all_stopped or documented safe failure; ports clear; no orphans; protected ports unchanged.

## 5. Measurable Acceptance Criteria

| # | Criterion | PASS | FAIL | NOT TESTED |
|---|---|---|---|---|
| 1 | Initial healthy runtime | START_OK, ready true, queue-worker Running/identity verified, restarts=0, unexpected_exits=0 | not ready or identity not verified | not executed |
| 2 | Controlled failure event | single owned PID identity-verified termination recorded with full evidence | wrong/no target, ambiguous identity, or unrelated process affected | not executed |
| 3 | Detection by Runtime Manager | status transitions to UnexpectedExit/Restarting/Degraded within bounded window; unexpected_exits increments | no detection; stale Running reported after exit | not executed |
| 4 | Accurate failure status/reason | status/reason codes reflect unexpected exit/restart/degraded as applicable; no false success | false STOP_OK/readiness claim or missing reason | not executed |
| 5 | Correct ownership/identity evidence | pre/post PID, exe, command line, start time, run-root match, role/generation recorded | missing/ambiguous identity | not executed |
| 6 | Recovery decision/bounded retry | restart attempted only within max_restarts; identity re-verified before Running; no unbounded loop | restart beyond limit, no identity verification, or unbounded retries | not executed |
| 7 | Successful recovery (if supported) | queue-worker returns Running with verified identity, generation incremented, restarts incremented appropriately | remains degraded/failed without evidence or false healthy | not executed |
| 8 | Final health/readiness | overall runtime remains ready/degraded accurately; command ready flag remains false; core services unaffected | core services broken or false overall ready | not executed |
| 9 | Graceful shutdown | STOP_OK/all_stopped, command shutdown graceful/verified | hang, orphan, or STOP_PENDING with unsafe state | not executed |
| 10 | No orphans / ports clear | 3313/8080/8100 free; no run-root managed orphans | orphan or occupied test port | not executed |
| 11 | Protected services unchanged | 3306/8000 owners unchanged | any protected service touched | not executed |

## 6. Recovery Expectations

- **Supported:** bounded restart of supervised command by `CommandSupervisor` (`DEFAULT_MAX_RESTARTS=2`), identity capture/registration/verification, Job Object assignment, quarantine on identity capture failure.
- **Not supported/claimed:** automatic core-service (MariaDB/Laravel/Python worker) restart; unbounded retries; recovery when identity is ambiguous/mismatched/unverifiable.
- **Fail-closed:** if restart identity cannot be captured/verified, command becomes Failed/Degraded with fixed code; no unverified process is treated as recovered.

## 7. Risks and Stop Conditions

Stop immediately and mark NOT TESTED/FAIL as appropriate if:
- Target identity is ambiguous, missing, or does not match run root.
- More than one candidate process matches.
- Termination affects unexpected PID or protected port owner changes.
- Monitor loop is not active / command status is unavailable.
- Restart produces unverified identity or repeated rapid crashes beyond expected bound.
- Any test port remains occupied by unknown process.
- 3306/8000 ownership changes.

Risks:
- External termination is intrusive even with identity checks; owner approval required.
- Queue worker restart may race with queue jobs; run with no active user jobs and use synthetic isolated data only.
- If monitor_loop is not wired in the active runtime build/config, detection will not occur; precheck command status/monitor behavior before induction.

## 8. Missing Implementation Capability / Design Gaps

- No dedicated "test failure injection" command exists; induction requires either identity-verified external termination (safeguarded, owner-approved) or a small acceptance-only self-exit mechanism (not implemented).
- There is no continuous health monitor/restart for core MariaDB/Laravel/Python worker services; Gate E as designed is limited to command supervision.
- Evidence should include command supervisor log events (`command_unexpected_exit`, `command_restarted`, `command_restart_exhausted`) if available in helper.log.

## 9. Recommendation

Recommend owner approve **Scenario A: Queue Worker unexpected exit with bounded identity-verified restart** in a new isolated acceptance root, using identity-verified single-PID termination only after all safeguards pass. If owner prefers zero external termination, approve a follow-up design for a narrow acceptance-only self-exit job before live execution.

**No execution performed. Stop for explicit owner approval.**
