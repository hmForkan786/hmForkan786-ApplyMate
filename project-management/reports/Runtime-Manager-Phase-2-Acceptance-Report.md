# Runtime Manager — Phase 2 Acceptance Report

**Date:** 2026-12-02  
**Scope:** Isolated Phase 2 live runtime lifecycle/workload acceptance only. No Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E/final release approval.  
**Project root:** `C:\xampp\htdocs\Laravel\ApplyMate` (HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, no commit/reset/stage performed)  
**Verdict:** **PHASE 2 FAILED**

## Gate Summary

| Gate | Status | Evidence / Notes |
|---|---:|---|
| Real startup/readiness | **PASS** | Multiple clean `START_OK` responses with all five services running/ready on isolated ports (MariaDB 3313, Laravel 8080, Python worker 8100). `/up`, `/api/v1/health`, `/` (SPA), worker `/health` returned 200 on clean starts. Evidence: `Phase2-Run-20261202-03\evidence\start-05.txt`, `start-06.txt`, `start-07.txt`, `start-08.txt`, `preflight-*.txt`. |
| Graceful shutdown | **PASS** | After stop-lifecycle fix, `STOP_OK` with all five services stopped and no residual 3313/8080/8100 listeners. Evidence: `stop-06.txt`, `stop-07.txt`. |
| Synthetic queue job | **PASS** | Payload-only `AcceptanceProbeJob` dispatched through managed web process; executed by managed queue worker. Marker: `queue-q2-120915.json` (`pid:20200`, `at:2026-12-02T05:09:17+00:00` local marker captured as `2026-12-02T06:09:17+00:00` in file). Evidence: `queue-job-evidence-2.json`. |
| Synthetic scheduler task | **PASS** | Payload-only console schedule task `acceptance-probe` executed by managed scheduler child. Marker: `scheduler-probe.json` (`pid:18896`, `at:2026-12-02T06:45:01+00:00`). Evidence: `scheduler-task-evidence.json`, `serve-03.out.log` shows repeated `acceptance-probe ... DONE`. |
| Python worker required check | **PASS** | Worker reported running/ready in start responses; `GET http://127.0.0.1:8100/health` returned 200 `{"status":"ok","worker":"applymate-browser","version":"1.1.0",...}` during live runs. |
| Five start/stop cycles | **FAIL** | Not completed as a clean, post-fix, fully evidenced five-cycle gate. Several starts/stops were executed during diagnosis/fixes, but the runtime suffered an unexpected full shutdown after the final verified start (all listeners/helper/processes absent; scheduler output ended at 06:45:01, serve err ends with `^C`). No formal five-cycle matrix completed after final fixes. |
| Induced failure detection/recovery | **FAIL** | Not executed. The session ended after diagnosing the unexpected runtime shutdown and capturing scheduler evidence; no controlled induced-failure/recovery gate was run. |

## Defects Found and Narrow Fixes Applied

### 1) Stop lifecycle false `STOP_PENDING` for supervised command workers (fixed, regression-covered)
- **Symptom:** First managed stop returned `STOP_PENDING` with `activity_queue_unknown`/`activity_scheduler_unknown`/`activity_at_boundary`; MariaDB left running. Retry became `STOP_BLOCKED` `activity_laravel_unknown`.
- **Root cause:** Queue/scheduler command exits were verified by supervisor but not excluded from initial activity gate.
- **Fix:** `runtime-manager/src/start_lifecycle.rs` and `server.rs` now pass supervisor-verified stopped command roles into `run_stop_lifecycle`; lifecycle seeds `verified_stopped` only for QueueWorker/Scheduler that are fresh and `Stale`, combines them into initial gate, and checks the three core roles.
- **Tests:** 3 regression tests added in `start_lifecycle.rs`. Full Rust suite after fix: **589 passed**.

### 2) Stale Laravel admission blocks clean restart after partial stop (fixed, regression-covered)
- **Symptom:** After partial stop, `runtime-activity.json` remained `exit_requested`; `/` returned 503 `runtime_draining` while `/up` and `/api/v1/health` returned 200, causing probe failure/START_PARTIAL.
- **Fix:** Added `APPLYMATE_RUNTIME_START_GENERATION` per-start env var (`service_spec.rs`, `start_lifecycle.rs`), config key (`backend/config/runtime.php`), and atomic generation reset in `RuntimeActivity::refreshStartGeneration()` called by `TrackRuntimeActivity` before admission check. Stale drain/exit/request/lease/command evidence is cleared only when generation changes.
- **Tests:** `backend/tests/Feature/Api/V1/RuntimeActivityGenerationTest.php` (3 tests, 17 assertions). Rust service spec test for generation scoping. Full Rust suite: **590 passed**.

### 3) Laravel probe misclassified HTTP 4xx/5xx as connect failure (fixed)
- **Symptom:** `ureq` default `http_status_as_error` caused 503 to surface as `ConnectFailed`/`laravel_connect_failed`.
- **Fix:** `UreqLaravelTransport` sets `.http_status_as_error(false)`. Added regression test `http_error_status_is_reported_as_response_not_connect_failure`.
- **Suite:** included in later runs (**592+ passed** total as suite grew).

### 4) MariaDB isolation verifier rejected approved separated install/user-data layout (fixed, regression-covered)
- **Symptom:** Stop after Start-06 failed `STOP_PENDING` `mariadb_isolation_failed` because verifier required user data under install parent.
- **Fix:** `db_shutdown.rs` now accepts either co-located isolated root or the approved per-user `%APPDATA%\ApplyMate` root; containment uses boundary-aware `path_within`. Added tests for approved Program Files+APPDATA layout and prefix-trap rejection.
- **Tests:** `db_shutdown` tests: 21 passed; full suite **592 passed**.

### 5) Runtime config pipe rejected scheduler `schedule:run` descendants (fixed, regression-covered)
- **Symptom:** Managed scheduler ran, but per-minute `schedule:run` child could not fetch runtime DB config (`runtime_database_config_unavailable`).
- **Fix:** `app_key_auth.rs` adds `authorize_descendant` with SID validation, registered-ancestor PID/image/start/cmdline verification, same-PHP-image constraint, bounded parent walk. `server.rs` uses descendant fallback only after exact identity candidates fail. Added 6 descendant-focused tests.
- **Suite:** **598 passed** after fix.

### 6) PHP children missing packaged ini/mbstring (fixed, regression-covered)
- **Symptom:** Scheduler children booted but failed with `Call to undefined function Illuminate\Support\mb_split()`; packaged PHP does not autoload ini for spawned children.
- **Fix:** Export `PHPRC` to packaged php config directory for Laravel, queue-worker, and scheduler service specs. Added `php_services_export_packaged_config_for_child_processes` test.
- **Suite:** **599 passed**, release binary rebuilt.

## Final Build / Evidence

- **Release binary:** `runtime-manager\target\release\applymate-runtime-manager.exe`  
  SHA-256: `B175E303618BB432657839054DA38B5ECC13C73FA081181AC2EA40A3DA61C398`
- **Rust tests:** `cargo test --release --lib` = **599 passed, 0 failed, 0 ignored** (final run).
- **Backend runtime tests:** `php artisan test --filter=Runtime` = **39 passed** (after generation fix; run in isolated test env with local fallback enabled for sqlite test harness). `RuntimeActivityGenerationTest` = **3 passed, 17 assertions**.
- **Isolated roots:** `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2-Run-20261202-03\payload\staging` and `...\payload\userdata` (co-located for isolation verifier acceptance). Ports used: 3313/8080/8100 only.
- **Protected resources:** no changes/connections to 3306, 8000, XAMPP services; no `.env` edits; no secrets disclosed.

## Unexpected Shutdown / Open Issue

After Start-08 and successful scheduler evidence capture, the isolated runtime was observed fully down (no helper, no phase listeners, no phase processes). `serve-03.err.log` ends with `^C`; `serve-03.out.log` shows scheduler tasks through 06:45:01. Cause is **not yet diagnosed**. This blocks confidence in the five-cycle and induced-failure gates and is treated as Phase 2 blocking until explained/reproduced and resolved.

## Required Follow-up Before Phase 2 Can Pass

1. Diagnose the unexpected post-Start-08 shutdown (confirm signal/source; rule out harness-induced console control event vs product crash/stop path). Add regression coverage if product-caused.
2. Re-run clean Start/Stop five-cycle gate on the final fixed binary with evidence matrix.
3. Run controlled induced-failure/recovery gate (identity-checked, isolated) with evidence.
4. Rebuild installer/final artifacts from accepted HEAD before any Stage H/final-artifact acceptance.
5. Keep Stage G/Stage H, signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E as separate release gates.

## Owner Review

Phase 2 is **not accepted**. Work stopped at report stage per authorization. No Stage H, no installer rebuild, no signing/trust/E2E actions were started.
