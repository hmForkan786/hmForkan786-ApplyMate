# Runtime Manager — Phase 2C D3 Diagnosis Report

**Date:** 2026-12-02 (local)  
**Source revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (worktree dirty; no commit/stage/push performed)  
**Runtime binary SHA-256:** `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635` (`runtime-manager\target\release\applymate-runtime-manager.exe`)  
**Scope:** Read-only diagnosis of Phase 2B D3, plus targeted remediation after root-cause confirmation. No five-cycle matrix, no induced failure/recovery acceptance, no Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E/final release approval.

## Verdict

**PHASE 2C DIAGNOSIS COMPLETE — ROOT CAUSE CONFIRMED**

D3 root causes were confirmed from preserved Phase 2B evidence and source tracing. Targeted fixes and regression tests were added; full Rust lib suite passes (603/0). Phase 2 remains unaccepted pending rerun of Phase 2B acceptance gates on the fixed binary.

## Evidence Reviewed (read-only, preserved)

- `project-management/reports/Runtime-Manager-Phase-2B-Acceptance-Report.md`
- `project-management/reports/Runtime-Manager-Phase-2A-Diagnosis-Report.md`
- `project-management/reports/Runtime-Manager-Remediation-Report.md`
- Phase 2B evidence: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2B-Run-20261202-130028\evidence\phase2b-live-20261202-1400\`
  - `cycles-summary.json`, `cycle-01-start.txt`, `cycle-01-status.txt`, `cycle-01-stop.txt`
  - `orphan-kill-17132.json`, `orphan-kill-17356.json`, `launcher-rerun.json`
  - `proc-stability.json`, `logs-stability.txt`, `helper-after-cycle-fail.log`
  - `cleanup-final.json`, binary hash / launcher / serve logs
- Current Phase 2B userdata helper log (read-only): `...\payload\userdata\helper.log`
- Runtime Manager source: `start_lifecycle.rs`, `stop_lifecycle.rs`, `process_registry.rs`, `adoption.rs`, `activity.rs`, `control_client.rs`, `server.rs`, `laravel_probe.rs`, `orchestration.rs`
- Laravel activity source: `backend/app/Support/RuntimeActivity.php`

No historical evidence artifacts were modified or deleted. No cleanup/kill actions were performed on historical acceptance roots during diagnosis.

## D3 Timeline (rerun cycle 1, fixed-binary EDBEDA... helper 3336)

Source: `launcher-rerun.json`, `cycles-summary.json`, `cycle-01-*.txt`, `payload/userdata/helper.log`.

| Time (ts_ms local epoch) | Event | Evidence |
|---:|---|---|
| 1796199811482 | `start_requested` | helper.log |
| 1796199812869-1796199817918 | MariaDB created/job_assigned/verified; Laravel launched/verified | helper.log |
| 1796199825148 | Worker created `port=8100`, identity job_assigned | helper.log |
| 1796199830151 | `readiness_failed service=worker code=identity_verification_failed detail=verify` (~5003ms after create) | helper.log |
| 1796199830189 | `START_PARTIAL` returned | helper.log, `cycle-01-start.txt` |
| post-start status | Status showed worker `registered:true, verification:verified, health:healthy, ready:true` while startup result reported worker identity_failed; queue/scheduler pending; mid ports 3313->17356, 8080->18564, 8100->20044 | `cycle-01-status.txt`, `cycles-summary.json` |
| 1796199848509/1796199850800 | stop requested | helper.log |
| 1796199851790-1796199852301 | worker drain/stopped | helper.log |
| 1796199854369 | laravel stopped | helper.log |
| 1796199854370 | `stop_activity_recheck_failed ... before_mariadb_shutdown code=activity_not_clear`; `stop_pending ... code=activity_at_boundary` | helper.log |
| 1796199854395 | `STOP_PENDING` returned; reasons `activity_queue_unknown, activity_scheduler_unknown, activity_at_boundary`; services stopped worker+laravel only; mariadb still listening 3313 pid 17356 | helper.log, `cycle-01-stop.txt`, `cycles-summary.json` |

## Root Cause 1 — Worker identity verification race (confirmed)

**Cause:** `start_lifecycle.rs` performed a single identity verification after `identity_settle_ms` (default 5000ms). For port-bound services, `ProcessRegistry::verify_for_action` requires process identity match and port ownership/listener classification (`adoption.rs`). If the worker process was alive but had not yet bound/listened on 8100 at the single verify point, classification returned `PortNotListening` mapped to `VerificationResult::Stale`, causing `identity_verification_failed` before readiness probing.

**Why confirmed:** 5s gap between worker create and failure; worker later verified/healthy in status snapshot; mid ports showed 8100 owned by worker PID 20044. This is a startup timing/race, not a process-identity mismatch.

**Fix (targeted, fail-closed preserved):** `start_lifecycle.rs` now retries identity verification within the existing bounded readiness window (`readiness_timeout_ms`/`readiness_retry_ms`/`max_readiness_attempts`). Retries only transient `Stale`/`NotRegistered`; fails fast on `Mismatched`/`Ambiguous`; respects cancellation. No identity fields weakened; PID-only/name-only verification not accepted.

**Regression test:** `start_lifecycle::tests::transient_identity_verification_is_retried_before_failing` — PASS.

## Root Cause 2 — Never-launched queue/scheduler excluded only for core 3 roles, causing STOP_PENDING and MariaDB orphan (confirmed)

**Cause:** `stop_lifecycle::never_launched_roles()` only considered `PythonWorker,Laravel,MariaDb`. QueueWorker/Scheduler were not treated as positively never-launched even when registry evidence proved `registration_state==Unknown` and `verify==NotRegistered`. In D3, startup failed before queue/scheduler launch, so they were never launched.

`server.rs` passes live `HttpControlClient` as activity source to `run_stop_lifecycle`. Initial gate passed because Laravel was still running and its `/api/v1/runtime/activity` snapshot provided `queue_in_flight`/`scheduler_in_flight` as Known. After worker and laravel were stopped, recheck before MariaDB shutdown queried live activity again. Laravel was verified stopped, so client had no laravel body; queue/scheduler were not in verified_stopped and not excluded as never-launched, so client returned queue/scheduler `Unknown`. Recheck pushed `activity_queue_unknown, activity_scheduler_unknown, activity_at_boundary` and returned `STOP_PENDING`. MariaDB shutdown was not attempted, leaving mysqld pid 17356 listening on 3313.

**Why correct fail-closed:** Runtime Manager correctly refused to report STOP_OK when it could not prove command activity was clear. The defect was missing positive never-launched evidence handling for queue/scheduler, not an over-strict stop decision.

**Fix (targeted, fail-closed preserved):** `never_launched_roles()` now includes `QueueWorker` and `Scheduler`, using the same `known_never_launched` proof (registration_state Unknown + verify NotRegistered). Never-launched exclusion remains identity/lifecycle evidence, not inferred idle.

**Regression test:** `stop_lifecycle::tests::never_launched_roles_include_queue_and_scheduler_when_never_registered` — PASS.

## Worker Identity Verification Timeline / Expected vs Actual

| Field | Expected | Actual (D3) | Finding |
|---|---|---|---|
| Role | PythonWorker | PythonWorker | match |
| Expected port | 8100 (PYTHON_WORKER_PORTS) | 8100 | match |
| Process launched | isolated staged worker | pid 20044 listening 8100 at mid_ports | launched |
| Identity registration | registered before/for verification | `process_identity_verified ... job_assigned` logged | registered |
| Verify at settle+5s | Verified | `readiness_failed ... identity_verification_failed detail=verify` | transient Stale/PortNotListening race |
| Later status | n/a | `registered:true, verification:verified, health:healthy, ready:true` | became verified after failure |
| Parent/ownership | helper-owned | helper 3336; worker process in isolated run root | no ownership mismatch evidence |
| Registry stale entries | none expected in fresh helper | fresh helper 3336; D2 clear logic not implicated as cause of this race | no stale-registry evidence for D3 |

No evidence of executable path/PID/creation-time mismatch, re-parenting, replacement, or helper/Runtime Manager ownership disagreement. No weakening of identity checks performed.

## Process Registry / Ownership Findings

- D1 fix (plan ownership release) and D2 fix (registration removal on clean stop) remain in place and were not reverted.
- D3 was not caused by stale registry from D2. It occurred on fresh helper 3336.
- `never_launched_roles` lacked QueueWorker/Scheduler; this was a stop-gating evidence gap, fixed.
- ProcessRegistry verification remains fail-closed: exact PID, executable path, start filetime, command-line hash, and port ownership/listener checks required for port-bound roles.

## STOP_PENDING / Activity Evidence Analysis

- Reasons: `activity_queue_unknown, activity_scheduler_unknown, activity_at_boundary`.
- `activity_at_boundary` and STOP_PENDING were produced by recheck before MariaDB shutdown when activity snapshot was not clear.
- Unknowns were caused by live client losing laravel endpoint after laravel stopped while queue/scheduler had no never-launched exclusion and were not verified stopped.
- Runtime Manager correctly refused STOP_OK/all_stopped. This was fail-closed and appropriate given evidence at the time; fix supplies positive never-launched evidence.

## MariaDB Orphan Root Cause

- Orphan: mysqld pid 17356 on 3313, `C:\...\Phase2B-Run-20261202-130028\payload\staging\runtime\mariadb\bin\mysqld.exe`, `--defaults-file=.../payload/userdata/mariadb/my.ini`, parent helper 3336. Identity confirmed by preserved `orphan-kill-17356.json` and cycles/proc evidence.
- Cause: STOP_PENDING before MariaDB shutdown due to activity not clear; no MariaDB shutdown was issued. Not a MariaDB shutdown-mechanism failure, not an identity-mismatch removal, not a harness kill during diagnosis.
- Historical cleanup records inspected only; no cleanup repeated.

## 600-pass / 1-fail Investigation

**Test:** `laravel_probe::tests::http_error_status_is_reported_as_response_not_connect_failure`

- **Observed:** deterministic failure in this environment before fix: `LaravelHttpObservation::ConnectFailed`; debug showed `ureq::Error::Io(Os { code: 10053, kind: ConnectionAborted, message: "An established connection was aborted by the software in your host machine." })`.
- **Cause:** raw local test server wrote response then dropped socket immediately; Windows aborted connection during ureq read, transport mapped non-timeout error to `ConnectFailed`. Not caused by D1/D2/D3 fixes and not related to worker identity/stop lifecycle.
- **Fix:** made fixture deterministic by reading request, writing response, flushing, and shutting down socket. Assertion unchanged (503 must be Response, not ConnectFailed). No weakening/removal/skip.

## Source / Test / Build Results

### Files changed on disk (this phase)

`runtime-manager/` is untracked in the main git repo (`git status --short -- runtime-manager/` => `?? runtime-manager/`). Files modified on disk during Phase 2C remediation:

- `runtime-manager/src/start_lifecycle.rs` — bounded identity verification retry; regression test.
- `runtime-manager/src/stop_lifecycle.rs` — include QueueWorker/Scheduler in never_launched_roles; regression test.
- `runtime-manager/src/laravel_probe.rs` — deterministic local fixture for 503 test.

Prior Phase 2B fixes retained (not reverted): `runtime-manager/src/orchestration.rs` (`has_ownership`), `runtime-manager/src/stop_lifecycle.rs` (retry_cleanup on clean stop, registration removal on clean stop).

### Focused tests

| Test | Result |
|---|---:|
| `start_lifecycle::tests::transient_identity_verification_is_retried_before_failing` | PASS |
| `stop_lifecycle::tests::never_launched_roles_include_queue_and_scheduler_when_never_registered` | PASS |
| `stop_lifecycle::tests::clean_stop_releases_plan_for_next_start` | PASS (prior D1 regression, rerun earlier in Phase 2B cycle) |
| `laravel_probe::tests::http_error_status_is_reported_as_response_not_connect_failure` | PASS (after deterministic fixture) |

### Full suite

| Command | Result |
|---|---:|
| `cargo test --release --lib -- --nocapture` | **603 passed; 0 failed; 0 ignored** |

### Build

- `cargo build --release` — PASS
- Binary SHA-256: `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635`

## Remaining Blockers

1. Phase 2B live acceptance gates remain incomplete: five consecutive start/stop cycles, synthetic queue workload, synthetic scheduler workload, Python worker revalidation, supported/safe induced failure detection/recovery.
2. D3 fixes are unit-tested and compiled into new binary, but no Phase 2B live rerun was executed (stop boundary for this phase).
3. Runtime-manager source is untracked in main git repo; worktree dirty; no commit/stage/push.

## Tests Not Run / Not Performed

- No five-cycle live acceptance matrix.
- No induced failure/recovery acceptance.
- No synthetic queue/scheduler workload acceptance.
- No new live runtime start/stop beyond evidence already collected in Phase 2B.
- No Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E/final release approval.
- No backend test suite (no backend code changed).
- No destructive cleanup on historical acceptance roots.

## Final Verdict

**PHASE 2C DIAGNOSIS COMPLETE — ROOT CAUSE CONFIRMED**

D3 was caused by (1) single-shot worker identity verification failing on transient PortNotListening/Stale during slow bind and (2) stop-lifecycle never-launched exclusion omitting QueueWorker/Scheduler, causing activity unknown after laravel stop and STOP_PENDING before MariaDB shutdown. Targeted fail-closed-preserving fixes and regressions were added; full Rust lib suite passes 603/0. Phase 2 remains unaccepted pending Phase 2B live rerun on binary `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635`.
