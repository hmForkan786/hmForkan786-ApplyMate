# Stage 3C-5X-P4-R8-R4 — Targeted Worker Readiness and Stop Plan Fix

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R4
**Type:** Targeted source fix, focused regressions, Release rebuild, controlled live attempts
**Verdict:** **PARTIAL / BLOCKED** — both proven source defects are fixed and focused tests pass. Live PASS is blocked by the isolated test environment, not by the two source defects.

---

## 1. Exact root causes

### 1.1 Worker readiness failure — state-directory split

`service_spec.rs` launched the Worker with:

```text
python.exe -m launcher --state-dir <layout.runtime_state_dir()> ...
```

while `server.rs` loaded the Worker token and built `HelperHealthProbe` from `<config.state_dir>` (`--state-dir`). Those paths are only equal in the packaged layout. In the R3 isolated harness they diverged:

- helper `--state-dir` = `appdata\ApplyMate\mariadb-v2-state`
- `layout.runtime_state_dir()` = `appdata\ApplyMate\runtime-state`

Evidence (no secret values printed):

- `worker_token.v1.bin` hashes in the two state dirs are **not equal**; `install.id` hashes are **not equal**.
- R3 cleanup: the Worker accepted the `runtime-state` credential (`worker_drain=Ok(Drained)`, `worker_request_exit=Ok(())`) but rejected the `mariadb-v2-state` credential (`Err(Unauthorized)`).
- The helper probe therefore sent the wrong token → Worker `401` → `Unhealthy("worker_http_401")` → `readiness_failed`.

### 1.2 Stop plan failure — identity binding

`stop_response` requires a five-part prerequisite tuple. `db_shutdown_config` is built only when the persisted MariaDB identity passes:

```rust
identity.user_data_root == canonical(layout.user_data_root())
```

The P3 v2 identity record stored `user_data_root = ...\appdata\ApplyMate\mariadb-v2-state`, while the helper was launched with `--user-data-root ...\appdata\ApplyMate`. The filter rejected the record, so `db_shutdown_config = None` and Stop failed closed with `control_credential_or_plan_unavailable`. The Worker token mismatch above contributed a second missing credential.

No credential was missing from disk and none was rotated: both state dirs already contained all P3 DPAPI-protected secrets.

---

## 2. Files changed

| File | Change |
|---|---|
| `runtime-manager/src/service_spec.rs` | Added `service_specs_from_ports_with_context(layout, ports, control_hash, state_dir)`. The Worker now receives the helper's authoritative `--state-dir`. Existing entry points delegate with `layout.runtime_state_dir()`, preserving packaged behavior. Added two focused tests. |
| `runtime-manager/src/start_lifecycle.rs` | Added `run_start_lifecycle_with_state_dir(...)`; the existing `run_start_lifecycle` delegates with the derived dir. Production dispatch now passes `config.state_dir`. |
| `runtime-manager/src/server.rs` | Production Start dispatch uses `run_start_lifecycle_with_state_dir(..., &config.state_dir)`. |
| `runtime-manager/src/mariadb_identity.rs` | Added `user_data_root_mismatch_disables_the_shutdown_plan` regression test. |

Isolated test-state metadata only (non-secret, no credential change): corrected `user_data_root` in `mariadb-v2-state\mariadb-identity.json`, and corrected `config_path`/`port` in `runtime-state\mariadb-identity.json` to the P3 v2 values. Install-only `runtime-state-path.php` pointers were switched to `runtime-state` for the alternate live attempt. All original credential files remain on disk and untouched.

Security preserved: DPAPI protection, SID/process identity checks, APPLYRM2 auth, loopback-only binding, `matches_paths`/`matches_layout` identity validation, fail-closed Stop, graceful drain/exit, preferred-port handling. No blind retries or timeout increases.

---

## 3. Focused tests and checks

| Check | Result |
|---|---|
| `cargo fmt --check` | Clean |
| `cargo check --offline --locked` | Passed (pre-existing warnings only) |
| `service_spec::tests` | **2 passed, 0 failed** |
| `mariadb_identity::tests` | **4 passed, 0 failed** (was 3; +1 new) |

New tests:
- `worker_uses_the_helper_authoritative_state_directory` — fails if the Worker reverts to the derived directory.
- `default_specs_keep_the_packaged_layout_state_directory` — protects packaged behavior.
- `user_data_root_mismatch_disables_the_shutdown_plan` — protects the identity binding that gates Stop.

Unrelated full suites were not rerun, per scope.

---

## 4. Release binary and backups

| Item | Value |
|---|---|
| New source build | `runtime-manager/target/release/appmate-runtime-manager.exe` |
| New installed binary | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe` |
| New SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` |
| Previous binary backup | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.pre-R4` |
| Backup SHA-256 | `0A2DFAB74AC59BA887512A3E53B84767893D70FA8A456649C26B3F518B84A3C8` |
| Earlier backups | `.pre-R3`, `.pre-R3b` (preserved) |

The original `ApplyMate.RuntimeManager.exe` could not be overwritten because the pre-existing idle diagnostic helper PID 2988 holds the file lock. For that reason the fixed binary was installed under the separate `ApplyMate.RuntimeManager.R4.exe` name in the same install root; all SHA-256 values match source. No backup was deleted.

---

## 5. Live validation — actual results

### Attempt A — `mariadb-v2-state` (correct P3 v2 DB credentials)

The new helper exited immediately:

```text
runtime-manager error: singleton_already_running
```

The singleton mutex `Local\ApplyMate.RuntimeManager.<install>` is held by the pre-existing idle diagnostic helper **PID 2988**. Per the stage constraint, PID 2988 was not terminated. This state dir also holds the correct v2 DB credentials, so it could not be used with a second helper.

### Attempt B — `runtime-state` (different install id, no singleton conflict)

```text
HELPER_PID=11036
PIPE_READY=true
HELLO_OK=true
PREFLIGHT_OK=true
START_OK=false CODE=START_FAILED
START_DATA={"status":"failed","lifecycle":"failed","running":0,"services":[{"service":"mariadb","role":"mariadb","port":3308,"state":"readiness_failed","code":"readiness_failed","failed_checks":[]}],"quarantine":[]}
CLEANUP_STOP_OK=false CODE=STOP_BLOCKED
CLEANUP_STOP_DATA={"status":"stop_blocked","lifecycle":"failed","all_stopped":false,"services":[],"reasons":["control_credential_or_plan_unavailable"]}
PORTS_CLOSED_AFTER_CLEANUP=false
LIVE VERDICT=PARTIAL
DONE
```

`runtime-state` contains DB probe/shutdown credentials for the earlier port-3307 instance, so MariaDB readiness failed on the v2 port-3308 instance. Start never reached Laravel or the Worker, so repeated/concurrent Laravel health, Worker health, and a successful graceful Stop were not exercised.

Stop after a failed Start remains fail-closed (`control_credential_or_plan_unavailable`) because no complete startup plan exists. This is expected behavior and does not contradict the identity/worker-token fixes, which address the successful-Start path.

### Cleanup evidence

- Orphaned test-owned MariaDB PID 3220: `mariadb_shutdown=Ok(())`, port 3308 released.
- Final listener check: ports 3308, 8080 and 8100 all closed.
- PID 2988 remains untouched, as instructed. It owns no managed ports or service children.
- XAMPP PIDs 15184/5756/15444, Wondershare, unrelated processes and the six pending queue jobs were not touched. No managed service was force-terminated.

---

## 6. Remaining limitations / exact blocker

**Live PASS is BLOCKED by the isolated environment, not by the two source defects:**

1. The state dir with correct P3 v2 DB credentials (`mariadb-v2-state`) cannot be served by the fixed helper because the singleton mutex is held by idle diagnostic helper PID 2988, which this stage forbids terminating and which has no graceful-exit command.
2. The available alternate state dir (`runtime-state`) has DB credentials for the earlier port-3307 instance, so MariaDB readiness fails before Laravel/Worker are launched.

To close this out in a later controlled session, start the fixed helper against `mariadb-v2-state` with no competing helper process, then verify all three readiness checks, repeated/concurrent health, and graceful Stop.

Git state unchanged: no staging, commit, push or reset. Working tree has 93 changed/untracked entries from prior stages; all source edits remain uncommitted. Tauri integration was not started.

---

## 7. Controlled retirement attempt — PID 2988 (STOPPED, not retired)

The owner authorised graceful shutdown of PID 2988 only. The retirement was **not performed** because no supported graceful shutdown mechanism exists. No forced termination of any kind was used.

### 7.1 PID identity verification (completed)

| Field | Verified value |
|---|---|
| Exists | Yes |
| Name | `ApplyMate.RuntimeManager.exe` |
| Executable | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| Start time | 2026-11-23 16:07:42 |
| Session | 1 (same as verification shell) |
| Owner | `OFFICE-DESKTOP\Admin` |
| Command line | `serve --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state --install-root C:\ApplyMate-Integration-Test\install --user-data-root C:\ApplyMate-Integration-Test\appdata\ApplyMate --mariadb-runtime C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2 --mariadb-config C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini --mariadb-data C:\ApplyMate-Integration-Test\data\mariadb-v2 --request-timeout-ms 10000 --response-timeout-ms 180000 --instances 8` |

The start time matches the R3 shutdown helper launch, the command line is `serve`-only against the P3 v2 state dir, and no token, key or password appears in the command line. It is the idle R3 diagnostic helper.

### 7.2 Idle / mutex evidence

- No listening TCP port is owned by PID 2988; no managed service children exist (only the expected `conhost.exe`).
- Launching the R4 helper against the same state dir returned `singleton_already_running`, proving PID 2988 holds `Local\ApplyMate.RuntimeManager.<install>`.
- A direct read-only `OpenMutexW` probe was inconclusive, so the behavioural evidence above is used.

### 7.3 Graceful shutdown method — NONE AVAILABLE

Source inspection of the running binary's stage:

- `protocol.rs` `ALLOWED_COMMANDS` has exactly 10 entries: `hello`, `ping`, `status`, `health`, `logs`, `preflight`, `start`, `stop`, `app_key`, `runtime_config`. There is no `quit`, `shutdown` or `exit` command; unknown commands return `UNSUPPORTED_COMMAND`.
- `server.rs` `dispatch()` has no self-termination branch; `stop` stops managed services only, never the helper.
- No `SetConsoleCtrlHandler`, `CTRL_C`/`CTRL_BREAK` handler, or signal handling exists in the helper.
- `server.rs` `run()` explicitly documents: *"This function blocks forever by design; the process is stopped only by an explicit external action (future stages) or test cleanup."*
- `serve_instance()` loops forever; `run()` joins all threads and never returns.

Therefore no supported graceful shutdown operation exists. Per the strict restriction, the process was **not** terminated by any means.

### 7.4 Exit and mutex release result

- **Exit result:** NOT PERFORMED — PID 2988 is still alive.
- **Mutex release:** NOT RELEASED — still held by PID 2988.
- No `taskkill`, `Stop-Process`, `TerminateProcess`, `GenerateConsoleCtrlEvent`, or other termination API was invoked.

### 7.5 Safety checks (all confirmed)

- No other PID was touched; PID 2988 remains the only `ApplyMate.RuntimeManager.exe` process.
- No state file was deleted or modified to release the mutex.
- No credential was rotated or reprovisioned; `mariadb-v2-state\secrets` still contains all seven P3 credential files with unchanged sizes and timestamps.
- No database content was modified; MariaDB port 3308 remains free.
- Ports 8080 and 8100 remain closed. No Git operation was performed.

**Outcome of that attempt: STOP as required** (no graceful mechanism existed at that time).

---

## 8. Controlled external retirement — PID 2988 (COMPLETED)

The owner subsequently authorised controlled external termination of the exact verified helper because no graceful shutdown path exists. This step was performed in isolation; no build or lifecycle test was started.

### 8.1 Exact identity verification immediately before action

All checks were re-run immediately before termination, first through WMI and then again through the opened process handle:

| Check | Result |
|---|---|
| PID still 2988 | Yes |
| Name | `ApplyMate.RuntimeManager.exe` |
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` (under the required install root) |
| Owner | `OFFICE-DESKTOP\Admin` |
| Start time (WMI) | 2026-11-23 16:07:42 |
| Start time (handle `GetProcessTimes`) | 2026-11-23 16:07:42 |
| Image (handle `QueryFullProcessImageNameW`) | Exact expected path |
| Command line | `serve` against `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` (no secrets present) |
| Mutex holder | Confirmed — earlier R4 helper attempt was rejected with `singleton_already_running` |

Every check passed; the handle was opened with `PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION` and identity/creation time were re-verified through that handle before any action.

### 8.2 Termination method

- An initial attempt used an incorrect access mask and failed with Win32 error 5 **before** any termination occurred; the process was re-verified and remained alive.
- The exact handle was then reopened with `0x1001` (`PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION`) and re-verified.
- `TerminateProcess(handle, 0)` was called on **only** that exact handle and returned success. No process tree, process-name match, or other PID was targeted.
- `taskkill`, `Stop-Process`, broad matching, and forced termination of any other process were not used.
- The follow-up `WaitForSingleObject` returned `WAIT_FAILED` only because the handle intentionally lacked `SYNCHRONIZE` access; process exit was verified independently (below).

### 8.3 Exit and mutex release confirmation

| Check | Result |
|---|---|
| `Get-CimInstance Win32_Process -Filter "ProcessId = 2988"` | No process — **PID 2988 has exited** |
| Remaining `ApplyMate.RuntimeManager` processes | **0** |
| `OpenMutexW(SYNCHRONIZE, "Local\ApplyMate.RuntimeManager.<install.id>")` | Handle not obtained — **singleton mutex released** |
| Port 3308 | **FREE** |
| Port 8080 | **FREE** |
| Port 8100 | **FREE** |

The helper's lone `conhost.exe` child (PID 1068) exited on its own when the parent exited; it was not terminated directly.

### 8.4 State and credential integrity

`C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` remains intact:

- Non-secret files unchanged in size and timestamp: `control.token` (138, 2026-11-21 12:45:07), `install.id` (28, 2026-11-21 12:45:07), `mariadb-identity.json` (346, 2026-11-23 16:19:43), `php-client-diag.log` (189, 2026-11-23 14:01:56), `runtime.json` (39, 2026-11-21 12:45:07).
- All **seven** P3 credential files remain present with unchanged sizes and SHA-256 digests:

| File | Size | SHA-256 |
|---|---|---|
| `app_db.v1.bin` | 484 | `E7111900D3186CFF5570B1E2269B22F0908E91FE3B55CD1D6965510C80AE0B34` |
| `app_key.v1.bin` | 469 | `47AE147DEF3CD7CAAC2B5021610EF53E2D8FD9265942E6077F1AB16EDECB5C77` |
| `db_admin.v1.bin` | 454 | `9EDF96F570AAFE10C054A00A406B33325EFF6002A279231A2F9547A405FA4B5D` |
| `db_probe.v1.bin` | 486 | `A4CD5D87AC036C2F29427E9DA9487C962FF2E5A564B267A63919CEB80D2B8DDF` |
| `db_shutdown.v1.bin` | 489 | `24A6F7725AE50A92AB498E8B347F36D7098ED3D65A52BCF865D68CB5AA0E2858` |
| `runtime_control.v1.bin` | 461 | `4B89866A7A8DC350DEC57C8B5CDDB9C3396BB97876A58DE678EB442966EEC7B9` |
| `worker_token.v1.bin` | 458 | `466F26F0A618A93072204D5AF8F23C64A38E61D528216F4C99B62DFBC857C1DD` |

No credential was rotated, reprovisioned, deleted, or modified. No state file was changed to release the mutex. No database content or queue job was touched (the retired helper had no service children and no listening ports; all managed service ports remain closed).

### 8.5 No unrelated process affected

- XAMPP/P2 MariaDB PID 15184 (`mysqld.exe`) — still alive.
- XAMPP PHP PIDs 5756 and 15444 — still alive.
- No Wondershare or other unrelated process was targeted; no ApplyMate helper remains.
- Git state unchanged: 93 working-tree entries as before, no staging/commit/push/reset.

**Retirement outcome: COMPLETE.** The singleton blocker is removed. Per instruction, the full lifecycle test was **not** started; owner review is required before retrying the fixed R4 Release against `mariadb-v2-state`.
