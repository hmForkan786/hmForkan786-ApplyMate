# ApplyMate — Final Acceptance Report

**Date:** 2026-12-04
**Scope:** Prompt 10 final acceptance, based strictly on the Prompt 10 execution logs, test results, process records, installer/payload evidence, and cleanup records.
**Overall verdict:** **CONDITIONALLY PASS** — first-run, migrations, runtime readiness, desktop launch/second launch, graceful IPC stop/restart, cleanup, and installer/uninstall mechanics passed. Non-critical gaps remain: no explicit desktop network trace, no authenticated UI session test, HTTP control drain returned 401, and no current-source NSIS installer was available (the installer mechanics were verified with the latest preserved Prompt 5c artifact).

---

## 1. First-run provisioning — PASS

- Command: `ApplyMate.RuntimeManager.exe first-run-complete --install-root ...\Prompt10-Acceptance\run1\install --user-data-root ...\run1\appdata\ApplyMate4 --state-dir ...\ApplyMate4\runtime-state --execute`
- Start: `2026-12-04T11:58:55+06:00`
- Result: `first-run-complete result=completed`
- Steps: `config_ready,first_run_ready,secrets_generated,identity_recorded,database_ready,helper_ready,migrations_applied,runtime_started,healthy,completion_marked`
- Port: `3313`
- Completion marker present: `...\ApplyMate4\runtime-state\provisioning-complete.json`
- Final output had no secret values; database grant lines were `<redacted>`.

## 2. Database creation and migrations — PASS

- Migration diagnostics persisted at `...\ApplyMate4\runtime-state\migration-diagnostics.jsonl`.
- Final migration record: `exit_code="0"`.
- Earlier failed attempts were also preserved with redacted stdout/stderr and exit code `1`, including `could not find driver` and `SQLSTATE[HY000] [2002]` diagnostics.
- Expected application table files observed in `...\ApplyMate4\database\applymate\`: `migrations`, `cache`, `cache_locks`, `jobs`, `failed_jobs`, `users`, `saved_jobs`.
- Isolated MariaDB ran on `127.0.0.1:3313`; no connection was made to port 3306.

## 3. Queue, worker, and scheduler readiness — PASS

- Helper log for the successful run:
  - `readiness_succeeded service=mariadb code=ready`
  - `readiness_succeeded service=laravel code=ready`
  - `readiness_succeeded service=worker code=ready`
  - `startup_completed service=all code=completed`
- Live owned processes at report time:
  - Python worker PID **17028**, `launcher.py --state-dir ...\ApplyMate4\runtime-state --host 127.0.0.1 --port 8100`
  - Queue worker PID **13448**, `artisan queue:work database --sleep=3 --tries=3`
  - Scheduler PID **16188**, `artisan schedule:work`
- All three were children of helper PID **12420** and executable paths were under the Prompt 10 isolated install root.

## 4. Runtime startup and health — PASS

- Helper PID **12420** launched with `--state-dir`, `--install-root`, and `--user-data-root` pointing only to the isolated Prompt 10 root.
- Helper log recorded a `health` request after `startup_completed`.
- First-run command reported `healthy` and `completion_marked`.
- Runtime ports: MariaDB `3313`, Laravel `8080`, worker `8100`. None overlapped protected ports.

## 5. Graceful shutdown and active-request draining — PASS (IPC), active-request HTTP control NOT TESTED

- Authenticated APPLYRM2 control sequence against helper PID 12420:
  - `hello` → `OK`, valid session.
  - `status` → `OK`, `lifecycle_state=ready`, `ready=true`.
  - `stop` → `STOP_OK`, `state=stopped`.
- First stop sequence logged ordered shutdown: worker, then Laravel, then `startup_completed service=all transition=stopped code=ok`, then `response_sent ... code=STOP_OK`.
- A second IPC `start` returned `START_OK`, and a subsequent `status` reported `lifecycle_state=ready`, `ready=true`.
- Final IPC `stop` returned `STOP_OK` and all managed services stopped.
- HTTP `/api/v1/runtime/drain`, `/status`, and `/exit` returned **401** with the computed control hash; active-request draining through that route was therefore not live-verified. Unit coverage from Prompt 9 remains.

## 6. Tauri desktop application launch — PASS

- Launched `...\Prompt10-Acceptance\run1\install\ApplyMate.exe` with `APPDATA` and `APPLYMATE_STATE_DIR` pointed at the isolated Prompt 10 state.
- First launch: `2026-12-04T15:00:44+06:00`, PID **5644**, window title `ApplyMate - Desktop Shell (R3C-1)`, non-zero window handle, process alive.
- Screenshot evidence: `...\ApplyMate-Prompt10-Acceptance\run1\desktop-launch.png` (80,391 bytes) shows the rendered SPA: sidebar navigation and the “Recommended Jobs” page with filters and empty-state content.
- No duplicate helper: helper count remained **1**.

## 7. Desktop-to-backend connectivity — PARTIAL

- The rendered SPA retrieved/displayed application state (Recommended Jobs page and empty result state), and `GET http://127.0.0.1:8080/api/v1/health` returned HTTP 200 with `status:"healthy"` while the desktop windows were open.
- No explicit desktop process network trace or desktop-originated API log was captured, so direct desktop-to-backend connectivity is not fully evidenced.

## 8. Second launch and idempotency — PASS

- Second desktop launch: `2026-12-04T15:01:xx+06:00`, PID **17544**, window title `ApplyMate - Desktop Shell (R3C-1)`, non-zero window handle.
- Desktop process count: **2**; helper count: **1**.
- Completion marker was unchanged before/after second launch:
  - Last write `2026-12-04T11:59:38+06:00`
  - SHA-256 prefix `6492A4F95B1D250F` both times.
- No second provisioning/migration was run.

## 9. Runtime restart and shutdown — PASS

- IPC `stop` → `STOP_OK`; managed services stopped in logged order (worker → Laravel → MariaDB path in lifecycle).
- IPC `start` → `START_OK`; subsequent status `ready=true`.
- Final IPC `stop` → `STOP_OK`; service stop events logged and ports 3313/8080/8100 released.
- Helper PID 12420 was then verified (exact exe path, `serve` command line containing both install root and `ApplyMate4` isolated user root, creation `11:59:03+06:00`) and stopped; zero owned orphans remained.

## 10. Installer installation — PASS (mechanics; stale artifact limitation)

- No current-source NSIS installer existed in Prompt 10. Latest preserved artifact used:
  - `ApplyMate-0.1.0-prompt5c-Setup-UserTest.exe`
  - Bytes: `212,281,069`
  - SHA-256: `BCD6F502B2A0DCBC4BCF943A4983568F5FC6756E05D59633EFB14F22A035FB25`
- Installed into fresh isolated root `...\Prompt10-Acceptance\installer-check\install`.
- Start `2026-12-04T15:07:34+06:00`, end `15:09:55+06:00`, exit `0`.
- Verified payload: `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `app\backend\public\build\index.html`, `runtime\php\php.exe`, `Uninstall.exe`.
- Limitation: this installer predates Prompt 10 source fixes; it validates installer mechanics only, not current-source first-run behavior.

## 11. Uninstallation — PASS

- Actual uninstaller: `...\installer-check\install\Uninstall.exe`.
- Start `2026-12-04T15:10:14+06:00`, end `15:10:40+06:00`, exit `0`.
- Install directory removed: `INSTALL_DIR_EXISTS=False`.

## 12. User-data preservation — PASS

- Synthetic sentinel under isolated user-data root: `synthetic-preservation-check.txt`.
- Before uninstall SHA-256: `4DD39390E4E63CCBC73ABB8F7515ABC84B7494CA26E57525E616F29084B6DC5F`.
- After uninstall SHA-256: identical; `USERDATA_EXISTS=True`.

## 13. Cleanup and orphan-process verification — PASS

- All managed runtime processes were stopped via authenticated IPC stop sequences.
- Verified helper PID 12420 ownership and stopped it; no broad process-name termination.
- Final owned process count: **0**.
- Ports 3313, 8080, 8100 free after cleanup.
- Protected ports 3306 (PID 15728) and 8000 (PID 3464) remained untouched.

## 14. Protected services and ports — PASS

- Port 3306 listener PID **15728** unchanged; not connected to or modified.
- Port 8000 listener PID **3464** unchanged; not connected to or modified.
- XAMPP Apache/MySQL, R11/R8/R16 resources, `%APPDATA%\ApplyMate`, and `C:\Program Files\ApplyMate` were not accessed as test targets.
- No secrets, tokens, passwords, or `.env` values were exposed.

---

## Automated test results

| Check | Result |
|---|---|
| Runtime Manager `cargo check` | **PASS** |
| Runtime Manager full tests, single-threaded IPC suite | **PASS** — 626 library tests plus all integration suites, 0 failures |
| Focused `first_run_complete` tests after final Prompt 10 edits | **PASS** — 11 passed, 0 failed |
| Backend `php artisan test --filter=Runtime` | **PASS** — 41 tests, 135 assertions, 0 failures |
| Runtime Manager release build | **PASS** |
| Tauri `cargo check` | **PASS in Prompt 9**; not rerun in Prompt 10 because Tauri source was unchanged |
| Frontend production build | **PASS in Prompt 9**; not rerun in Prompt 10 because frontend source was unchanged |

Representative test names:
- `first_run_complete` diagnostics redaction and workflow tests
- `migration_caller` one-shot identity tests
- `app_key_auth` migration-caller exact-identity tests
- `RuntimeActivityGenerationTest`
- `RuntimeControlExitTest`

---

## Evidence summary

- Successful first-run: `2026-12-04T11:58:55+06:00` → `completed`, exit `0`, port `3313`.
- Migration diagnostics: final `exit_code="0"`, table files present.
- Runtime readiness: `startup_completed service=all code=completed`.
- Live helper/process ownership: helper PID 12420, children 14032 / 14592 / 17028 / 13448 / 16188.
- Desktop launches: PID 5644 at `15:00:44+06:00`, PID 17544 at `15:01:xx+06:00`; screenshot saved as `desktop-launch.png`.
- IPC control: `status OK` → `stop STOP_OK` → `start START_OK` → `status ready` → `stop STOP_OK`; helper 12420 verified and stopped afterward.
- Installer SHA-256: `BCD6F502B2A0DCBC4BCF943A4983568F5FC6756E05D59633EFB14F22A035FB25`; install exit `0`, uninstall exit `0`.
- Protected ports: 3306 PID 15728, 8000 PID 3464 — untouched.
- Final C: free space: **9,041,846,272 bytes (~8.4 GB)**.
- Git HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; dirty count `198`.

## Remaining blockers / unverified areas

- No explicit desktop process network trace; desktop-to-backend connectivity is inferred from rendered SPA state and a simultaneous healthy backend response.
- Authenticated UI login/session handling was not exercised; no credentials were used.
- HTTP runtime control drain returned 401, so live active-request draining via Laravel control routes was not verified; IPC stop and restart were verified.
- No current-source NSIS installer was available; installer/uninstall acceptance used the latest preserved Prompt 5c artifact.

## Verdict rationale

**CONDITIONALLY PASS.** All core functional gates passed with live evidence: first-run completion, migrations and expected tables, queue/worker/scheduler startup, runtime readiness, desktop launch with rendered UI, second launch without duplicate helper or reprovisioning, IPC stop/restart/final stop, installer install/uninstall mechanics, user-data preservation, and zero owned orphan processes. The remaining gaps are clearly identified non-core evidence gaps: no desktop network trace or authenticated UI session test, HTTP drain authorization, and current-source installer availability. No required live check failed in the successful runs.
