# Runtime Manager — Phase 2E Workload Acceptance Report

**Run ID:** Phase2E-Run-20261202-165555  
**Date:** 2026-12-02 (local)  
**Git revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (worktree dirty; 197 entries; no stage/commit/push)  
**Binary:** `runtime-manager\target\release\applymate-runtime-manager.exe`  
**Actual SHA-256:** `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`  
**Expected SHA-256 (Phase 2D post-fix):** `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8` — **MATCH**  
**Scope:** Phase 2E only. No Stage H/signing/WebView2/vendor cache/Ed25519 trust/elevated install/desktop E2E/final release work.

## Verdict

**PHASE 2E BLOCKED**

Queue and scheduler synthetic workload execution gates passed with unique markers and graceful shutdown evidence. Python worker synthetic task execution, partial-start safe shutdown, and induced failure/recovery gates were not fully accepted: worker has no safe synthetic task mode under safety boundaries; partial-start gate D exposed STOP_PENDING/worker_identity_uncertain leaving MariaDB running until identity-verified cleanup. No protected resources touched.

## Gate Summary

| Gate | Status | Evidence |
|---|---:|---|
| Binary verification | PASS | `binary-sha256.txt`, hash match |
| A. Synthetic queue workload | PASS | `queue-workload.json`, dispatch HTTP 200, marker file, graceful STOP_OK |
| B. Synthetic scheduler workload | PASS | `scheduler-workload.json`, unique marker in scheduler-probe.json, graceful STOP_OK |
| C. Python worker workload | NOT TESTED / BLOCKED | Worker supports only browser extract/analyze tasks against public URLs; SSRF blocks loopback; external network forbidden by safety boundary; no harmless synthetic task mode |
| D. Partial-start never-launched handling | FAIL | START_PARTIAL with laravel preflight blocked; queue/scheduler never launched; stop returned STOP_PENDING `worker_identity_uncertain`, MariaDB 14972 left running on 3313; identity-verified cleanup required |
| E. Failure detection and recovery | NOT TESTED | No safe supported induced-failure/recovery scenario executed; gate D failure consumed isolation window; not fabricated |

## 1. Safety Boundaries

- New disposable root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2E-Run-20261202-165555`
- No port 3306 use/modification; no XAMPP Apache/MySQL touched; no port 8000 service touched.
- No protected R16/R11/R8 access. No `%APPDATA%\ApplyMate` / `C:\Program Files\ApplyMate` test target.
- No `.env`/global config/Apache/PHP config changes. No unrelated process kills.
- Identity-verified cleanup only for Phase2E-owned processes (recorded in `cleanup-failed-start.json`, `cleanup-partial-d.json`).
- No git stage/commit/push/reset/clean/checkout. No Stage H.

## 2. Binary Verification

- Expected: `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`
- Actual: `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8` — MATCH. No relevant source changes since Phase 2D post-fix; full Rust lib suite not rerun (per instruction: do not repeat unless relevant source changed).

## 3. Gate A — Synthetic Queue Workload (PASS)

- **Procedure:** Started isolated runtime (START_OK). Dispatched synthetic job via loopback-only staged acceptance route `GET /__acceptance/dispatch/{probeId}` (route exists in staged backend web.php; no external network). Queue worker running as managed `php artisan queue:work database --sleep=3 --tries=3`.
- **Unique marker:** `phase2e-queue-59795de704ba`
- **Dispatch timestamp:** `2026-12-02T17:16:34.142866`
- **HTTP:** 200 body `{"dispatched":"phase2e-queue-59795de704ba"}`
- **Execution evidence:** marker file `storage/app/acceptance/queue-phase2e-queue-59795de704ba.json` found=True at 2026-12-02T17:16:39.421096 with content `{"probe_id": "phase2e-queue-59795de704ba", "pid": 13580, "at": "2026-12-02T11:16:38+00:00"}`
- **Execution verified by:** marker file written by `AcceptanceProbeJob` contains matching probe_id, pid, timestamp.
- **Process identity:** queue worker managed process identity verified in status; processed by php pid 13580.
- **Graceful shutdown:** STOP_OK; queue-worker shutdown_result=graceful (`stop-after-workloads.txt`).
- **Ports before/after:** 3313/8080/8100 free after stop; 3306/8000 protected unchanged.
- **Evidence:** `queue-dispatch.json`? (dispatch embedded in queue-workload.json), `queue-workload.json`, `status-workloads.txt`, `stop-after-workloads.txt`.

## 4. Gate B — Synthetic Scheduler Workload (PASS)

- **Procedure:** Set unique marker in `storage/app/acceptance/scheduler-probe-marker.txt` before scheduler tick. Managed scheduler is `php artisan schedule:work` (identity verified). Staged console.php acceptance-probe task (everyMinute, no DB/network/user data) reads marker and writes `scheduler-probe.json`.
- **Unique marker:** `phase2e-sched-d90b2b3e542f`
- **Start wait:** 2026-12-02T17:16:59.901484
- **Execution evidence:** found=True at 2026-12-02T17:16:59.902009 marker_data `{"task": "acceptance-probe", "marker": "phase2e-sched-d90b2b3e542f", "pid": 17992, "at": "2026-12-02T11:16:01+00:00"}`
- **Verification:** marker in output matches expected unique marker; file written by scheduler-triggered task.
- **Graceful shutdown:** STOP_OK; scheduler shutdown_result=graceful (`stop-after-workloads.txt`).
- **Evidence:** `scheduler-workload.json`, `status-workloads.txt`, `stop-after-workloads.txt`.

## 5. Gate C — Python Worker Workload (NOT TESTED / BLOCKED)

- **Procedure attempted/planned:** inspected worker (`main.py`) endpoints: /health, /health/ready (token), /control/*, POST /tasks.
- **Blocker:** POST /tasks supports only `extract_job` and `analyze_apply_form` browser tasks; `_safe_url` rejects localhost/private/reserved addresses; safety boundary forbids external network calls for synthetic workloads. No harmless synthetic/noop task endpoint with unique marker exists. Readiness/identity were observed during start/status, but that is not synthetic task execution per gate requirement.
- **Status:** NOT TESTED/BLOCKED. No production behavior invented.

## 6. Gate D — Partial-Start Never-Launched Handling (FAIL)

- **Procedure:** In isolated Phase2E staging copy, temporarily renamed `backend/artisan` to force a supported controlled startup failure. Issued start. Observed START_PARTIAL: mariadb running/ready, laravel blocked `preflight_blocked` with `laravel.backend`; queue-worker/scheduler never launched in this start. Issued stop.
- **Expected:** never-launched queue/scheduler identified as never launched (not unknown active); shutdown completes safely; no unrelated/unowned process terminated.
- **Actual:** stop returned `STOP_PENDING`, lifecycle degraded, `all_stopped=false`, reason `worker_identity_uncertain`; service worker state pending. MariaDB pid 14972 (Phase2E identity-verified) remained listening on 3313. Required identity-verified cleanup recorded in `cleanup-partial-d.json`; artisan restored.
- **Evidence:** `start-partial-d.txt`, `status-partial-d.txt`, `stop-partial-d.txt`, `cleanup-partial-d.json`, `helper.log`.
- **Assessment:** FAIL — shutdown not safe/complete; orphaned managed MariaDB required manual identity-verified cleanup.

## 7. Gate E — Failure Detection and Recovery (NOT TESTED)

- **Reason:** No safe supported induced-failure/recovery scenario executed. Gate D consumed the isolation window and exposed a stop-safety issue; fabricating unsafe process termination or weakening fail-closed behavior is prohibited. 
- **Status:** NOT TESTED.

## 8. Additional Observed Issue

Initial Phase2E start attempt failed with mariadb `db_connect_failed` after 1 attempt (`helper-failed-start.log`, `start.txt`), then STOP returned STOP_PENDING/worker_identity_uncertain leaving MariaDB 18108 running; identity-verified cleanup performed (`cleanup-failed-start.json`). Second start succeeded. This is recorded as evidence; not claimed as a passed gate.

## 9. Evidence Index

Run root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2E-Run-20261202-165555`
- `evidence/phase2e-live/binary-sha256.txt`
- `evidence/phase2e-live/run-meta.json`
- `evidence/phase2e-live/launcher3.json`, `hello3.txt`, `preflight3.txt`, `start3.txt`
- `evidence/phase2e-live/queue-workload.json`
- `evidence/phase2e-live/scheduler-workload.json`
- `evidence/phase2e-live/status-workloads.txt`
- `evidence/phase2e-live/stop-after-workloads.txt`
- `evidence/phase2e-live/start-partial-d.txt`, `status-partial-d.txt`, `stop-partial-d.txt`
- `evidence/phase2e-live/cleanup-failed-start.json`, `cleanup-partial-d.json`
- `evidence/phase2e-live/helper-failed-start.log`, `payload/userdata/helper.log`

## 10. Final Verdict

**PHASE 2E BLOCKED** — Gates A/B pass with synthetic execution markers and graceful shutdown evidence. Gate C blocked by lack of safe synthetic worker task mode under no-external-network/SSRF constraints. Gate D fails due to STOP_PENDING worker_identity_uncertain leaving managed MariaDB running. Gate E not tested. No Stage H/release work started.
