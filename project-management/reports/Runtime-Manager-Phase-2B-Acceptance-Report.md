# Runtime Manager — Phase 2B Detached-Harness Acceptance Report

**Date:** 2026-12-02 (local)  
**Source revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (worktree dirty; no commit/stage/push performed)  
**Scope:** Phase 2B isolated live runtime acceptance rerun with detached harness. No Stage H, signing, WebView2, vendor cache, Ed25519 trust, elevated install, desktop E2E, or final release approval.

## Verdict

**PHASE 2 FAILED**

Phase 2B did not complete required acceptance gates. A stability start/stop passed on the fixed detached harness, but the required five consecutive start/stop cycles were not completed after two reproducible live failures on the fixed binary. Remaining workload/failure-recovery gates were not executed.

## Fixed Binary / Harness

| Item | Value |
|---|---|
| Fixed binary | `runtime-manager\target\release\applymate-runtime-manager.exe` |
| Binary SHA-256 | `EDBEDA08426AF1C678B0D0A4B5A812EA5B1D6C5AB52F40CB314E728981A0EC9E` |
| Previous Phase 2B build (stability run) | `627DDF402532FBF55614384DE494A4D5401D3825060DF7DF864BF0D35B09AFF9` |
| Previous accepted Phase 2A diagnosis binary | `B175E303618BB432657839054DA38B5ECC13C73FA081181AC2EA40A3DA61C398` (historical) |
| Isolated run root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2B-Run-20261202-130028` |
| State dir / user data | `...\payload\userdata` |
| Install root / staging | `...\payload\staging` |
| Evidence dir | `...\evidence\phase2b-live-20261202-1400\` |
| Launcher | `...\launch-detached.ps1` (WMI `Win32_Process.Create`, `CreateFlags=0x00000208`, `DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP`, `CREATE_NO_WINDOW=false`, `ShowWindow=0`) |
| IPC harness | `...\phase2-ipc.ps1` |

## Isolation / Safety Evidence

- Acceptance used isolated disposable root under `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2B-Run-20261202-130028` with synthetic/prepared app DB and packaged staging runtime; no real user data/email/Gmail/browser submission/external application submission/external network workload calls.
- Ports checked before runs: 3313/8080/8100 free; 3306 and 8000 remained listening on protected existing PIDs 2684/2772 and were not touched.
- All process stops were identity-checked before termination (our isolated Phase 2B helper/mysqld PIDs only). No unrelated process was killed by name.
- No `.env`, global PHP, Windows env, Apache/XAMPP config changes. No port 3306/8000/XAMPP Apache/MySQL actions.
- Final cleanup: no Phase 2B `applymate-runtime-manager.exe` running; 3313/8080/8100 free; 3306/8000 still protected (`evidence/phase2b-live-20261202-1400/cleanup-final.json`).

## Product Defects Found / Fixes

### D1 — Clean stop did not release startup plan for next start (reproduced, fixed)
- **Symptom:** after clean STOP_OK, next START on same helper failed with `Plan(AllocationFailed { failed_role: MariaDb, error: PreferredPortOccupied { port: 3313 }, rollback_failures: [], recovery: None })`.
- **Evidence:** `payload/userdata/helper.log` (pre-reset archive) and cycle-fail archive `evidence/phase2b-live-20261202-1400/helper-after-cycle-fail.log`; prior debug evidence recorded in checkpoint.
- **Fix:** `runtime-manager/src/stop_lifecycle.rs` calls `orchestrator.retry_cleanup()` after verified clean stop; `runtime-manager/src/orchestration.rs` adds `has_ownership()`.
- **Regression test:** `stop_lifecycle::tests::clean_stop_releases_plan_for_next_start` — PASS.

### D2 — Clean stop did not clear process registry registrations (reproduced, fixed in code)
- **Symptom:** live cycle 1 on old helper failed at start with `START_FAILED identity_conflict` / `readiness_failed service=mariadb code=identity_conflict detail=register`, leaving orphan mysqld on 3313 (identity-confirmed isolated staging mysqld, parent helper 12836). Stop then blocked with `activity_laravel_unknown`.
- **Evidence:** `evidence/phase2b-live-20261202-1400/cycle-01-start.txt`, `cycle-01-stop.txt`, `cycle-01-status.txt`, `orphan-kill-17132.json`, `helper-after-cycle-fail.log`.
- **Fix:** extended `IdentityGate` with `remove(ProcessIdentity)` default/Arc/ProcessRegistry impl (`start_lifecycle.rs`) and clear core-role registrations on clean stop (`stop_lifecycle.rs`).
- **Status:** unit-level fix present; live acceptance still blocked by subsequent start/stop instability (see D3/gates).

### D3 — Live rerun cycle 1 on fixed binary failed (unresolved)
- **Symptom:** on fixed binary EDBEDA..., detached helper 3336 started cycle 1 with `START_PARTIAL` (`mariadb` running, `laravel` running, `worker` `identity_verification_failed`/`identity_failed`). Subsequent stop returned `STOP_PENDING` with reasons `activity_queue_unknown, activity_scheduler_unknown, activity_at_boundary`; mariadb remained listening on 3313 (identity-confirmed isolated mysqld pid 17356, parent helper 3336).
- **Evidence:** `evidence/phase2b-live-20261202-1400/launcher-rerun.json`, `hello-rerun.txt`, `cycle-01-start.txt` (rerun), `cycle-01-status.txt` (rerun), `cycle-01-stop.txt` (rerun), `orphan-kill-17356.json`, `cleanup-final.json`.
- **Disposition:** not fixed in this session; requires diagnosis. No product source change was made solely to pass tests after this observation.

## Test / Build Evidence

| Check | Result | Notes |
|---|---:|---|
| `cargo test --release --lib clean_stop_releases_plan_for_next_start -- --nocapture` | PASS | Focused regression test for D1. |
| `cargo test --release --lib -- --nocapture` | 600 PASS / 1 FAIL | Only failure: `laravel_probe::tests::http_error_status_is_reported_as_response_not_connect_failure` (`ConnectFailed` expecting HTTP 503). Not in files changed by this fix; treated as unrelated/pre-existing, not caused by D1/D2 changes. |
| `cargo build --release` | PASS | Rebuilt fixed binary; SHA-256 `EDBEDA08426AF1C678B0D0A4B5A812EA5B1D6C5AB52F40CB314E728981A0EC9E`. |

## Gate Results

| Gate | Status | Evidence | Notes |
|---|---|---|---|
| Initial detached stability (preflight/start/status/liveness/console-independence/graceful stop) | **PASS** | `launcher-stability.json`, `hello-stability.txt`, `preflight-stability.txt`, `start-stability.txt`, `status-stability.txt`, `logs-stability.txt`, `proc-stability.json`, `status-liveness-stability.txt`, `stop-stability.txt`, `post-stop-stability.json` | Detached WMI launch flags `0x00000208` (DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP, no CREATE_NO_WINDOW). START_OK with 5 services running (mariadb 3313, laravel 8080, worker 8100, queue-worker/scheduler running+identity_verified). Liveness recheck remained ready. STOP_OK all_stopped, commands graceful. Ports 3313/8080/8100 freed after stop; 3306/8000 untouched. |
| Five consecutive start/stop cycles | **FAIL** | `cycles-summary.json`, `cycle-01-*.txt`, `orphan-kill-17132.json`, `helper-after-cycle-fail.log`, rerun `launcher-rerun.json`, rerun `cycle-01-*.txt`, `orphan-kill-17356.json` | Cycle 1 failed twice: first on old helper with `START_FAILED identity_conflict` (D2), second on fixed binary with `START_PARTIAL` worker identity verification failure and `STOP_PENDING` (D3). Required five clean consecutive cycles not completed. |
| Synthetic queue workload | **NOT TESTED** | — | Blocked by cycle/start stability failure. |
| Synthetic scheduler workload | **NOT TESTED** | — | Blocked; scheduler was observed running/identity_verified in stability gate but no synthetic scheduler workload gate executed. |
| Python worker revalidation | **NOT TESTED** | — | Blocked; rerun cycle 1 reported worker identity verification failure. |
| Induced failure detection/recovery (supported/safe only) | **NOT TESTED** | — | Blocked by incomplete start/stop cycle gate. |

## Console-Independence / Process Evidence

- Detached launch evidence: `launcher-stability.json` and `launcher-rerun.json` show WMI `Win32_Process.Create`, `CreateFlagsHex=0x00000208`, `DETACHED_PROCESS=true`, `CREATE_NEW_PROCESS_GROUP=true`, `CREATE_NO_WINDOW=false`, helper/cmd PIDs and command lines.
- Helper remained responsive to IPC after launcher returned; liveness status captured after start.
- `proc-stability.json` captured helper/cmd process details and listening ports during stability run. Protected ports 3306/8000 remained owned by pre-existing PIDs 2684/2772.

## Blockers / Required Next Actions

1. Diagnose and fix D3: START_PARTIAL worker identity verification failure on isolated fresh helper/start; ensure stop can reach a clean state or report actionable blocked reason without leaving owned mariadb running.
2. Diagnose whether D2 fix fully covers all registration/ownership release paths on clean stop and failed-start cleanup.
3. Rebuild, rerun focused/full relevant tests, record SHA-256, and rerun Phase 2B gates from clean detached helper: initial stability on fixed binary, 5 consecutive start/stop cycles, synthetic queue workload, synthetic scheduler workload, Python worker revalidation, and supported/safe induced failure detection/recovery.
4. Do not start Stage H, signing, WebView2, vendor cache, Ed25519 trust, elevated install, desktop E2E, or final release approval. Stop for owner review after updated Phase 2B report/verdict.

## Final Verdict

**PHASE 2 FAILED** — detached harness stability start/stop passed, but required five-cycle and downstream live workload/recovery gates are incomplete due to reproducible start/stop defects. Phase 2 remains unaccepted.
