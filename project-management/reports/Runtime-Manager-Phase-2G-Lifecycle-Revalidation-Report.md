# Runtime Manager — Phase 2G Lifecycle Revalidation Report

**Date:** 2026-12-02 (local)
**Git revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Dirty/untracked status:** 197 entries (no stage/commit/push)
**Binary:** `runtime-manager\target\release\applymate-runtime-manager.exe`
**Binary SHA-256 (actual):** `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E`
**Phase 2F expected SHA-256:** `A7E33DEEE3667F379EB3F5BCCA48BB8DC29F1E2DC71192A82B8A1CF02C4899C8`
**Hash note:** differs from Phase 2F because `cargo fmt` required formatting changes in untracked runtime-manager tests (`tests/generic_first_run.rs`, `tests/install_layout.rs`) before preflight; rebuilt and full Rust lib suite rerun. No functional product change beyond Phase 2F.
**Run root:** `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500`

## Verdict

**PHASE 2G BLOCKED**

Gate D live revalidation core criteria **PASS** (STOP_OK/all_stopped, never-launched evidence, no orphan managed services, ports clear, protected ports untouched). The harness `pass=false` flag was caused by an overly strict check counting the controlled serve helper as a run-root process; evidence confirms no managed service orphans. Five-cycle lifecycle regression **FAIL/NOT ACCEPTED** due to START_FAILED (mariadb readiness_failed) in cycle 1 on the restored Phase 2D baseline; subsequent diagnostic showed mariadb ready but laravel readiness_timeout. Gate C synthetic diagnostic endpoint implemented with focused automated tests, but **live Gate C NOT TESTED** because no clean ready cycle was achieved. Gate E NOT TESTED. Phase 2 remains BLOCKED.

## Gate Summary

| Gate | Automated | Live | Status | Notes |
|---|---:|---:|---:|---|
| Preflight/hash/fmt | PASS | PASS | PASS | fmt applied to 2 test files; rebuilt; hash recorded |
| Full Rust lib suite | PASS | n/a | PASS | 605 passed, 0 failed, 0 ignored |
| Gate D partial-start revalidation | PASS (Phase 2F regression) | PASS (core criteria) | **PASS** | START_PARTIAL, never_launched evidence, STOP_OK, all_stopped, ports clear |
| Five consecutive cycles | n/a | FAIL | **FAIL** | cycle 1 START_FAILED mariadb readiness_failed; STOP_OK; no 5-cycle completion |
| Gate C synthetic workload | PASS (worker unit tests) | NOT TESTED | **NOT TESTED/BLOCKED** | endpoint implemented; live acceptance not run on clean ready runtime |
| Gate E failure detection/recovery | n/a | NOT TESTED | **NOT TESTED** | not started per instruction |

## 1. Safety Boundaries

- New disposable isolated root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500` (staging/userdata under payload; no real project entrypoint modified).
- No port 3306 use/modification; observed 3306 owner PID 2684 mysqld before/after. No XAMPP Apache/MySQL touched.
- No port 8000 service touched; observed 8000 owner PID 2772 php before/after.
- No protected R16/R11/R8 access. No `.env`/global config/Apache/PHP config changes.
- No unrelated process kills. Cleanup used identity verification (run-root command line match, excluded own process tree).
- No git stage/commit/push/reset/clean/checkout. No historical evidence deleted.
- Gate E / Stage H / signing / WebView2 / vendor cache / Ed25519 trust / elevated install / desktop E2E / final release not started.

## 2. Preflight

- Binary SHA-256 actual: `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E`. Expected Phase 2F: `A7E33DEEE3667F379EB3F5BCCA48BB8DC29F1E2DC71192A82B8A1CF02C4899C8`. Mismatch due to required `cargo fmt` formatting changes in `runtime-manager/tests/generic_first_run.rs`, `runtime-manager/tests/install_layout.rs`; rebuilt release binary and reran full Rust lib suite.
- Git: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, dirty/untracked 197.
- `cargo fmt --check` initially failed; `cargo fmt` applied necessary formatting changes; rebuild completed.
- Full Rust lib suite: **605 passed, 0 failed, 0 ignored**.
- Protected services observed: 3306->2684 mysqld, 8000->2772 php. Test ports 3313/8080/8100 free before runs.

## 3. Gate D — Live Partial-Start Revalidation (PASS core criteria)

**Procedure:** New isolated run root. Restored Phase 2D-provisioned baseline userdata (paths patched to Phase2G root). Renamed staged `payload\staging\app\backend\artisan` to `artisan.phase2g_bak` (isolated staging only; real project untouched). Launched detached helper with WMI.Create + DETACHED_PROCESS/CREATE_NEW_PROCESS_GROUP. Sent hello/start/status/stop over IPC.

**Start evidence:** `gate-d-start.json` code `START_PARTIAL`, status `partially_started`; mariadb running/ok/ready port 3313; laravel blocked preflight `laravel.backend`. Queue/scheduler never launched.

**Status evidence:** `gate-d-status.json` shows degraded, mariadb ready/verified/healthy, laravel/worker not_registered/unknown, queue-worker/scheduler pending.

**Never-launched evidence:** `gate-d-helper-after-stop.log` contains `activity_exclusion ... known_never_launched code=python-worker,laravel,queue-worker,scheduler`, `service_stop_skipped worker never_launched identity_evidence`, `service_stop_skipped laravel never_launched identity_evidence`, `STOP_OK`.

**Stop evidence:** `gate-d-stop.json` code `STOP_OK`, `all_stopped=true`, no reasons.

**Ports after:** 3313/8080/8100 free; 3306/8000 protected unchanged. `ports-gate-d-after.json`.

**Process evidence:** `processes-gate-d-after.json` shows no managed mariadb/php/python-worker children with run-root command line; only controlled serve helper/cmd wrapper and harness powershell remained. No orphan managed service process. Helper serve process is expected controlled process.

**Artisan restored:** `gate-d-artisan-restored.json`.

**Assessment:** PASS for Phase 2F fix behavior. Harness result flag was `false` due to overly strict "no run-root processes" check; this is a harness criterion defect, not a runtime defect. Evidence supports STOP_OK/all_stopped/never-launched/ports clear.

## 4. Five Consecutive Cycles (FAIL / NOT ACCEPTED)

**Procedure:** Same isolated root, fresh baseline userdata, detached helper. Intended 5 start/status/stop cycles with Gate C in cycle 1 if ready.

**Cycle 1:** START_FAILED `{"status":"failed","lifecycle":"failed","running":0,"services":[{"service":"mariadb","role":"mariadb","port":3313,"state":"readiness_failed","code":"readiness_failed","ready":false,"failed_checks":[]}],"quarantine":[]}`. STOP returned STOP_OK/all_stopped=true. No ready state; Gate C not executed. Harness stopped at cycle 1.

**Diagnostic rerun:** after cleanup, a single diagnostic start produced START_PARTIAL with mariadb ready but laravel readiness_timeout (code readiness_timeout). STOP_OK/all_stopped=true. Mariadb error log showed normal InnoDB recovery/ready on 3313.

**Assessment:** 5-cycle not accepted. Failure appears related to baseline/environment readiness, not to Phase 2F stop-lifecycle fix (STOP_OK observed). Requires investigation and a clean rerun from a known-good provisioned baseline.

## 5. Gate C — Python Synthetic Acceptance Task (Implemented/Automated, Live NOT TESTED)

**Design (narrow, per Phase 2F proposal):** Added authenticated `POST /diagnostic/echo` in `worker/main.py`. Requires `X-Worker-Token`. Validates `marker`/`nonce` as short strings (max 128, `[A-Za-z0-9-_: .]` not allowed except safe chars; implemented allowed set alnum, `-`, `_`, `:`, `.`). Returns `{status:"ok", marker, nonce, pid, ts, worker, version}`. No browser launch, no network requests, no SSRF, no file access, no command execution. Does not affect drain/in-flight task admission.

**Automated tests:** `worker/test_control.py` - 15 tests passed, including diagnostic auth required, invalid marker rejected, validated echo, drain-state unchanged.

**Other Python tests:** `worker/tests/test_protected_token.py` passed in system python run; `worker/tests/test_health_ready.py` had import error due missing `dotenv` in system python (environment, not caused by change).

**Live acceptance:** NOT TESTED - no clean ready runtime achieved in Phase 2G run.

## 6. Gate E — Failure Detection/Recovery

NOT TESTED. Not started.

## 7. Evidence

- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\preflight.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\baseline-restored.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\hello-main.json`, `launcher-main.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\cycle-1.json`, `five-cycles.json`, `five-cycles-summary.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\gate-d-setup.json`, `gate-d-hello.json`, `gate-d-start.json`, `gate-d-status.json`, `gate-d-stop.json`, `gate-d-final-status.json`, `gate-d-result.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\gate-d-helper.log`, `gate-d-helper-after-stop.log`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\processes-gate-d-running.json`, `processes-gate-d-after.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\ports-gate-d-running.json`, `ports-gate-d-after.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\gate-d-artisan-restored.json`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2G-Run-20261202-180500\evidence\harness.log`, `harness-stdout.log`
- Diagnostic: `diag-launcher.json`, `diag-serve.out.log`, `diag-serve.err.log` (in evidence)

## 8. Exact Source Changes (Phase 2G)

- `worker/main.py` - added `DiagnosticEchoRequest`, `_validate_diagnostic_value`, `POST /diagnostic/echo` authenticated local diagnostic endpoint; no browser/network/file/command behavior.
- `worker/test_control.py` - added 4 focused tests for diagnostic endpoint.
- `runtime-manager/tests/generic_first_run.rs`, `runtime-manager/tests/install_layout.rs` - `cargo fmt` formatting only.
- Phase 2F change already present: `runtime-manager/src/stop_lifecycle.rs` (never-launched core-role handling + regression). No additional functional Rust change in Phase 2G.

## 9. Protected-Boundary Confirmation

- 3306 observed as PID 2684 mysqld before/after; not touched.
- 8000 observed as PID 2772 php before/after; not touched.
- No XAMPP Apache/MySQL stop/restart/modify. No R16/R11/R8. No `.env`/global/Apache/PHP config changes.
- No unrelated process kills. Identity-verified cleanup limited to run-root command-line-matched processes.
- No git destructive ops, no stage/commit/push.
- Historical evidence preserved.

## 10. Remaining Phase 2 Blockers

- **Five-cycle live regression**: FAIL/NOT ACCEPTED - rerun on clean provisioned baseline; diagnose mariadb readiness_failed / laravel readiness_timeout in isolated environment.
- **Gate C live acceptance**: NOT TESTED - run diagnostic echo against ready worker in clean cycle; confirm auth, marker/nonce/pid/ts, no network, graceful shutdown.
- **Gate E failure detection/recovery**: NOT TESTED - separate approved safe scenario after C/D/cycles accepted.
- Reconfirm Phase 2D 5-cycle evidence after Phase 2F stop-lifecycle change (now partially addressed but not cleanly accepted).
- Do not begin Stage H or later release gates.
