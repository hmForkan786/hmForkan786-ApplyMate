# Runtime Manager — Phase 2J Gate E Live Failure-Recovery Acceptance Report

**Date:** 2026-12-02 (local)  
**Phase:** 2J — Gate E Controlled Live Failure-Recovery Acceptance  
**Status:** COMPLETE (single approved scenario executed)  
**Overall Gate E result:** **PASS (Scenario A only, controlled live evidence)**  
**Phase 2 status:** **NOT COMPLETE / NOT ACCEPTED** — owner must separately review and accept this evidence; no later release gate started.

## 1. Authorization and Scope

**Explicit owner approval recorded in session:**  
1. Scenario A: Managed Queue Worker unexpected exit with bounded identity-verified restart.  
2. Induction method: Terminate exactly one supervised queue-worker child, but only after complete verification of PID, executable, start time, command line, role, generation, and isolated run-root ownership.

**Execution boundaries honored:** isolated disposable root only; no protected resource access/modification; no XAMPP Apache/MySQL/port 3306/port 8000 touched; no `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\`; no `%APPDATA%\ApplyMate` or `C:\Program Files\ApplyMate` test data; no `.env`/global env/Apache/PHP/XAMPP/production config changes; no process kill by name/broad termination; single PID terminated only after full identity verification; no product source/config changes; no git stage/commit/push/reset/clean/checkout; no silent elevation; no Stage H/later release gate.

## 2. Preflight Evidence

| Item | Evidence |
|---|---|
| Isolated run root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2J-Run-20261202-200500` |
| Runtime binary | `runtime-manager\target\release\applymate-runtime-manager.exe` |
| Runtime binary SHA-256 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| Git baseline | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (dirty entries at preflight: 197; no git actions taken) |
| Protected ports before | 3306 LISTEN OwningProcess 2684 (mysqld, preflight record); 8000 LISTEN OwningProcess 2772 (php) — unchanged throughout |
| Test ports before | 3313/8080/8100 free |
| Isolated data | Fresh disposable `payload/userdata` restored from baseline payload, run-root paths rewritten; no user data/email/Gmail/browser submission/external calls |
| Supervisor constants (source inspection) | `DEFAULT_MONITOR_INTERVAL_MS=1000`, `DEFAULT_STOP_TIMEOUT_MS=5000`, `DEFAULT_MAX_RESTARTS=2` (`runtime-manager/src/command_supervision.rs`) |

Preflight artifacts: `evidence/preflight.json`, `evidence/launcher.json`, `evidence/hello.json`.

## 3. Controlled Failure Scenario

- **Scenario:** A — Managed Queue Worker unexpected exit with bounded identity-verified restart.
- **Target role/service:** `queue-worker` / `queue-worker` (command-supervised Laravel queue worker).
- **Expected command:** isolated PHP runtime + isolated php.ini + `artisan queue:work database --sleep=3 --tries=3`.
- **Induction:** single identity-verified `Stop-Process -Id <PID> -Force` only after exact PID/executable/start time/command line/role/generation/run-root ownership checks passed and immediate pre-kill identity recheck matched.

## 4. Process Identity Evidence (no secrets)

### Before induction (`evidence/identity-checks.json`, `evidence/queue-status-before.json`)

| Field | Value |
|---|---|
| PID | 11048 |
| Executable | `...\Phase2J-Run-20261202-200500\payload\staging\runtime\php\php.exe` |
| Start time | `/Date(1796226000474)/` (CIM CreationDate) |
| Parent PID | 19256 |
| Command line | `"...\payload\staging\runtime\php\php.exe" -c ...\payload\userdata\php\php.ini artisan queue:work database --sleep=3 --tries=3` (all within isolated run root) |
| Role / service | `queue-worker` / `queue-worker` |
| Generation | 1 |
| Restarts | 0 |
| Unexpected exits | 0 |
| State | `running` |
| Identity verification | `verified` |
| Ready (command) | `false` (expected; command processes do not claim app readiness) |
| Startup failure | `null` |
| Shutdown result/reason | `not_attempted` / `null` |

Identity checks all passed: `pid_int`, `run_root_in_cmd`, `artisan`, `queue_work`, `exe_php`, `start_time_present`, `role_queue`, `generation_present`. Pre-kill recheck (`evidence/prekill-verify.json`) confirmed same PID and identical command line immediately before termination. Process scan found exactly 1 matching queue-worker candidate (`evidence/queue-procs-before.json`).

## 5. Failure Event and Detection

| Event | Timestamp (local ISO) | Evidence |
|---|---|---|
| Induction requested | 2026-12-02T21:40:17.663560+06:00 | `harness.log` |
| Identity-verified termination recorded | 2026-12-02T21:40:17.664250+06:00 | `evidence/induction.json` |
| Termination result | `terminated` (2026-12-02T21:40:19.024511+06:00) | `evidence/induction.json`, `harness.log` |
| First post-induction status sample | 2026-12-02T21:40:21.492701+06:00 — queue-worker `running`, `restarts=1`, `unexpected_exits=1`, `generation=2`, `identity_verification=verified` | `evidence/transitions.json` |
| Follow-up samples | 21:40:24.947076 and 21:40:28.375774 — stable running, same counters | `evidence/transitions.json` |
| Final recovery status | 2026-12-02T21:40:28+ — runtime ready, queue-worker running/restarts 1/unexpected_exits 1/generation 2/verified | `evidence/status-after-recovery.json`, `evidence/queue-status-after.json` |

**Detection observation:** the 1s polling harness did not capture an intermediate `UnexpectedExit`/`Restarting` sample; first observed post-induction state already reflected completed bounded restart. Detection is evidenced by counter transitions (`unexpected_exits 0->1`, `restarts 0->1`, `generation 1->2`) and restored verified running state within ~4s of induction. This is recorded as a polling-observation limitation, not a missing recovery outcome.

## 6. Recovery Outcome

- **Recovered:** Yes.
- **Restart count:** 1 (before: 0).  
- **Restart limit:** 2 (`DEFAULT_MAX_RESTARTS=2`, source inspection). Limit respected.
- **Unexpected exits:** 1 (before: 0).
- **Generation:** 2 (before: 1).
- **Identity re-verification:** `verified` after restart.
- **Command ready flag:** `false` before and after (correct; command readiness not misreported as application readiness).
- **Core services after recovery:** MariaDB/Laravel/Python worker all `ready/verified/healthy`; scheduler unaffected (`restarts=0`, `unexpected_exits=0`, `generation=1`, running/verified).
- **Overall runtime:** `ready`.

## 7. Graceful Shutdown and Cleanup

| Check | Result | Evidence |
|---|---|---|
| Stop command | `STOP_OK`, `all_stopped=true`, lifecycle `stopped` | `evidence/stop.json` |
| Queue worker shutdown | `state=stopped`, `shutdown_result=graceful`, `identity_verification=verified`, `restarts=1`, `unexpected_exits=1`, `generation=2` | `evidence/stop.json` |
| Scheduler shutdown | `state=stopped`, `shutdown_result=graceful` | `evidence/stop.json` |
| Core services shutdown | mariadb/laravel/worker stopped | `evidence/stop.json` |
| Test ports after stop | 3313/8080/8100 free | `evidence/ports-after-stop.json`, `evidence/ports-final.json` |
| Orphan processes (run-root managed, excluding helper/cmd wrapper/harness PS) | none | `evidence/procs-after-stop.json`, `summary.json` |
| Protected ports after | 3306 OwningProcess 2684, 8000 OwningProcess 2772 — unchanged | `evidence/ports-after-stop.json`, `evidence/ports-final.json`, `summary.json` |

## 8. Acceptance Criteria

| # | Criterion | Status | Evidence / Notes |
|---|---|---|---|
| 1 | Explicit owner approval for Scenario A and exact-PID induction method | **PASS** | Recorded in session before execution. |
| 2 | Isolated disposable root; test ports free; protected ports unchanged preflight | **PASS** | `preflight.json`; run root `Phase2J-Run-20261202-200500`; 3313/8080/8100 free; 3306/8000 unchanged. |
| 3 | Runtime binary hash and Git baseline recorded | **PASS** | SHA-256 `40E866...CE0E`; git `a5c885b...`; dirty 197. |
| 4 | Initial healthy runtime state | **PASS** | `start.json` START_OK; `status-healthy.json` ready=true; mariadb/laravel/python-worker ready/verified/healthy; queue-worker & scheduler running/verified/restarts 0/unexpected_exits 0. |
| 5 | Queue-worker identity/ownership verified before induction | **PASS** | `identity-checks.json` all checks pass; single candidate; pre-kill recheck matched same PID/cmdline. |
| 6 | Exactly one controlled unexpected exit by approved exact-PID method | **PASS** | Single PID 11048 terminated after identity checks; `term_out=terminated`; no repeat induction. |
| 7 | Supervisor detection observed | **PASS (with observation limitation)** | No intermediate UnexpectedExit/Restarting sample captured by 1s polling; counters prove detection/restart: unexpected_exits 0->1, restarts 0->1, generation 1->2 within ~4s. |
| 8 | Bounded restart, identity re-verified, restart limit respected | **PASS** | restarts 1 of max 2; generation incremented; `identity_verification=verified` post-recovery. |
| 9 | Queue-worker returned to Running / accurate final state | **PASS** | Final state `running`, verified, no startup failure. |
| 10 | Command readiness not misreported as application readiness | **PASS** | `ready=false` on queue-worker command before and after recovery; overall runtime readiness reported separately. |
| 11 | Graceful stop, STOP_OK, all_stopped, no orphans, test ports released | **PASS** | `stop.json` STOP_OK/all_stopped; queue-worker graceful shutdown; 3313/8080/8100 free; no managed orphans. |
| 12 | Protected ports/services unchanged | **PASS** | 3306 pid 2684, 8000 pid 2772 unchanged before/after. |
| 13 | No source/config/git/release-gate actions | **PASS** | No product source/config modified; no git actions; no Stage H/later gates started. |

## 9. Limitations and Deviations

- **Polling granularity limitation:** The acceptance harness polled status every ~1s after induction. It did not capture an intermediate `UnexpectedExit` or `Restarting` status sample; the first sample already showed recovered `running` with incremented counters. This does not contradict detection/restart but means transient state visibility was not directly observed. Evidence is counter/outcome-based.
- **Single scenario only:** Only approved Scenario A was executed. No other failure modes were induced.
- **No command-level functional queue job proof:** Recovery was validated by supervisor state/counters/identity and stable running state; no synthetic queue job was dispatched post-recovery in this run. This is a minor evidence gap; core supervised recovery behavior passed.
- **Scope boundary:** Result applies to supervised queue-worker command recovery only. It does not prove core MariaDB/Laravel/Python worker auto-recovery, which is out of current implementation scope.

## 10. Evidence Index

All evidence under: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2J-Run-20261202-200500\evidence\`

- `preflight.json`, `launcher.json`, `hello.json`, `start.json`, `ready.json`
- `status-healthy.json`, `queue-status-before.json`, `queue-procs-before.json`
- `identity-checks.json`, `prekill-verify.json`, `induction.json`
- `transitions.json`, `status-after-recovery.json`, `queue-status-after.json`
- `stop.json`, `ports-after-stop.json`, `ports-final.json`, `procs-after-stop.json`
- `summary.json`, `harness.log`, `stdout.log`

## 11. Final Statement

Phase 2J Gate E Scenario A controlled live failure-recovery acceptance **PASS**ed under the approved safety boundaries. **Phase 2 is not complete** until the owner separately reviews and accepts this evidence and any remaining Phase 2 acceptance criteria are satisfied. No Stage H, installer revalidation, signing, WebView2 work, elevated installation, desktop E2E, or later release gate was started.
