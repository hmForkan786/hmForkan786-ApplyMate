# Stage 3C-5X-P4-R8-R6 — Clean-State Final Runtime Acceptance

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R6
**Type:** Fresh-helper, clean-session lifecycle acceptance of the installed R4 Runtime Manager
**Verdict:** **PARTIAL** — preflight, Start, all three process identities, readiness, SPA admission, repeated/concurrent Laravel health, Worker health/activity, and Runtime Manager status/health all passed. The complete lifecycle did **not** pass because Runtime Manager `Stop` returned `STOP_BLOCKED / control_credential_or_plan_unavailable`, and the standalone Laravel-to-MariaDB CLI probe could not obtain runtime DB config. Services were then stopped gracefully through the authenticated control channels, not through Runtime Manager Stop.

---

## 1. Current-state gates (all PASS)

| Gate | Result |
|---|---|
| ApplyMate Runtime Manager processes | 0 before the run (PID 11236 retired in the prior authorized step) |
| Singleton mutex | Released before the run (`OpenMutexW` returned no handle, `err=2`) |
| Installed R4 executable | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe` |
| Installed R4 SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` — exact match; **no rebuild of the installed binary** |
| P3 v2 state dir / seven credentials | Intact; all seven SHA-256 digests match the R4/R5 records |
| Ports 3308 / 8080 / 8100 | All FREE before the run |
| XAMPP / P2 | PID 15184 (`mysqld.exe`), 5756 and 15444 (`php.exe`) alive and untouched |
| Wondershare / unrelated processes | None targeted; no unrelated process found |
| Git | 93 working-tree entries, 0 staged; unchanged |

Only the temporary acceptance clients in `%TEMP%\opencode\rm-client` were rebuilt to add two read-only checks. The installed R4 binary and canonical sources were not rebuilt or modified.

---

## 2. Clean runtime session initialization

### 2.1 Inspection before any change

- File: `C:\ApplyMate-Integration-Test\install\app\backend\storage\app\runtime-activity.json`
- Owner: `OFFICE-DESKTOP\Admin`
- Length before change: 47 bytes; content `{"state":"accepting","requests":[],"leases":[]}`
- Schema: `{"state": <accepting|draining|exit_requested>, "requests": <id→unix-time map>, "leases": <id→{kind,status,expires_at} map>}`
- Ownership/implementation: Laravel `App\Support\RuntimeActivity` under the installed backend, guarded by an exclusive `flock`; `runtime.activity_path` is unset, so `storage_path('app/runtime-activity.json')` is used.
- Documented initialization behavior (`RuntimeActivity::readLocked()`): a missing, empty or non-JSON file is treated as `{'state':'accepting','requests':[],'leases':[]}`; the first `beginRequest()` call persists it, and `endRequest()` removes the transient request id.
- Documented reset behavior: there is **no** reset API. `enterDrain()` → `requestExit()` is one-way (`accepting` → `draining` → `exit_requested`); a new session therefore requires a fresh file created by the application itself.

### 2.2 Preservation and fresh initialization

```text
OLD_CONTENT={"state":"accepting","requests":[],"leases":[]}
OLD_SHA256=85D7170E8C2CA4C50D8DFBE39A7974EDEC93585F4CC5CF6D6DB39D53C4108DCD
BACKUP_PATH=C:\ApplyMate-Integration-Test\install\app\backend\storage\app\runtime-activity.json.pre-R6-20261123-190938
BACKUP_EXISTS=True
REAL_PATH_ABSENT=True
```

The real file was moved (not deleted) to the backup above. No state directory, credential, or unrelated metadata was altered. The helper-launched Laravel application then initialized the new file through its own middleware/`RuntimeActivity` path on the first SPA request:

```text
LARAVEL_SPA_SHELL status=200 ok=true ms=595 no_draining=true
ACTIVITY_FILE_AFTER_INIT={"state":"accepting","requests":[],"leases":[]} fresh=true
LARAVEL_ACTIVITY status=200 body={"state":"accepting","active_requests":0,"dashboard_leases":0,"admission_open":true}
```

The new session did **not** inherit `exit_requested`. (After the graceful exit at the end, the file correctly returned to `exit_requested`.)

---

## 3. Preflight

Authenticated IPC preflight against the fresh helper PID 3564, using the established P3 v2 paths and the identity record's port 3308:

```text
PREFLIGHT_OK=true CODE=OK
overall="ready"  blocked_services=[]
service_eligibility: mariadb=true, laravel=true, worker=true
total_items=26, returned_items=8, next_offset=8
IPC timing = 1,532 ms
```

All eight returned required items were `ready`: MariaDB executable, version `10.11.20-MariaDB`, config, data dir, bind `127.0.0.1`, protected probe credential; PHP executable and version `8.4.28`. Worker eligibility was explicitly `true`.

---

## 4. Start and exact process identities

```text
START_OK=true CODE=START_OK  IPC timing = 18,329 ms
START_DATA={"status":"fully_started","lifecycle":"ready","running":3,
 "services":[{"service":"mariadb","role":"mariadb","port":3308,"state":"running","code":"ok"},
             {"service":"laravel","role":"laravel","port":8080,"state":"running","code":"ok"},
             {"service":"worker","role":"python-worker","port":8100,"state":"running","code":"ok"}],
 "quarantine":[]}
```

| Service | PID | Parent | Creation | Executable | Bind |
|---|---|---|---|---|---|
| MariaDB | 15920 | 3564 | 19:09:51 | `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe` | `127.0.0.1:3308` |
| Laravel | 17264 | 3564 | 19:09:56 | `C:\ApplyMate-Integration-Test\install\runtime\php\php.exe` | `127.0.0.1:8080` |
| Python Worker | 17732 | 3564 | 19:10:03 | `C:\ApplyMate-Integration-Test\install\runtime\python\python.exe` | `127.0.0.1:8100` |

All executables are under the isolated install root; no P2/XAMPP process was reparented or reused.

State-dir/token alignment:

```text
CHILD pid=15920 name=mysqld.exe   state_dir_match=False   (MariaDB uses config/data paths, expected)
CHILD pid=17264 name=php.exe      state_dir_match=False   (Laravel receives runtime config via pipe, expected)
CHILD pid=17732 name=python.exe   state_dir_match=True
WORKER_STATE_DIR_MATCH=true
```

The Worker command line contains the authoritative `--state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`. The authenticated probe used the worker token loaded from that same state dir's protected store: authenticated health `200`, unauthenticated health `401`, authenticated activity `200`.

Readiness snapshot (raw Runtime Manager IPC):

```text
runtime_state="ready" lifecycle_state="ready" ready=true
readiness: mariadb registered/verified/healthy/ready=true
           laravel registered/verified/healthy/ready=true
           python-worker registered/verified/healthy/ready=true
```

The harness printed `READINESS_CHECKS_THREE=[false,false,false]`; this is a **harness false negative**, not a product failure. Its `role_healthy()` matched the first `"role":"mariadb"` / `"laravel"` / `"python-worker"` occurrence, which is in the `startup_progress` array, and looked for `"health":"healthy"` within the next 300 characters; the health field appears later in the `readiness` array. The raw `STATUS_DATA`, `RM_STATUS_DATA` and `RM_HEALTH_OK=true` above show all three roles healthy.

---

## 5. Health and activity results

| Check | Result |
|---|---|
| Laravel SPA shell (no `runtime_draining`) | PASS — 200, HTML shell, `no_draining=true`, 595 ms |
| Laravel health (single) | PASS — 200, `"status":"healthy"`, 512 ms |
| Laravel health repeated ×6 | PASS — codes `[200,200,200,200,200,200]`, 3,006 ms total |
| Laravel health concurrent ×8 | PASS — 8×200, max 4,028 ms, total 4,029 ms |
| Worker authenticated health | PASS — 200, `"readiness":"ready"`, 3 ms |
| Worker unauthenticated health | PASS — 401 |
| Worker activity reporting | PASS — 200, `{"state":"accepting","in_flight":0,"admission_open":true,"ready":true,...}` |
| Laravel activity snapshot | PASS — 200, accepting, 0 requests, 0 leases |
| Runtime Manager status | PASS — ready, all three roles verified/healthy |
| Runtime Manager health | PASS — `RM_HEALTH_OK=true`, lifecycle `ready` |
| MariaDB readiness (helper protected probe credential) | PASS — registered, verified, healthy |
| Laravel → MariaDB `SELECT 1` | **NOT VERIFIED** in this run (see Section 7) |

No business record was created/modified and no pending queue job was processed.

---

## 6. Graceful Stop attempt and cleanup

### 6.1 Runtime Manager Stop (required gate) — FAILED

```text
IPC_TIMING command=stop ms=1,589
STOP_OK=false CODE=STOP_BLOCKED
STOP_DATA={"status":"stop_blocked","lifecycle":"ready","all_stopped":false,
           "services":[],"reasons":["control_credential_or_plan_unavailable"]}
```

Exact blocker, traced in the installed R4 source:

- `runtime-manager/src/server.rs:986` `stop_response()` requires `ports`, `layout`, `runtime_control_token`, `worker_control_token` and `db_shutdown_config`.
- `server.rs:147-162` builds the shutdown identity check with an `InstallLayout::from_args(&args)` where `args` contains **only** `--install-root` (`server.rs:152-158`). It omits `--user-data-root`, `--mariadb-runtime`, `--mariadb-config` and `--mariadb-data`.
- `runtime-manager/src/mariadb_identity.rs:169-176` `matches_paths()` requires `config_path == canonical(layout.mariadb_defaults_file())`. The identity record has the explicit `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`, while the reduced layout resolves the default path under the environment user-data root.
- Therefore `shutdown_identity` is filtered out, `db_shutdown_config` is `None`, and `server.rs:1012-1029` returns `STOP_BLOCKED / control_credential_or_plan_unavailable` before any service is touched.

This is a source-level defect in the Stop prerequisite path, reproduced with a fully ready three-service stack. No source was changed in this stage.

### 6.2 Graceful cleanup through authenticated control channels (completed)

No force-kill was used.

1. First cleanup client used a worker token read from the alternate `runtime-state` dir: `worker_drain=Err(Unauthorized)`, `worker_request_exit=Err(Unauthorized)`. Laravel drain/exit and MariaDB authenticated SQL shutdown succeeded; ports 3308 and 8080 were released.
2. The temporary cleanup client was corrected to load the worker token from the authoritative P3 v2 state dir and re-run idempotently:
   ```text
   worker_drain=Ok(Drained)
   worker_request_exit=Ok(())
   ```
3. Final process/port state: MariaDB 15920, Laravel 17264 and Worker 17732 all exited on their own; all three ports released:
   ```text
   PORT_3308_FREE
   PORT_8080_FREE
   PORT_8100_FREE
   ```

Helper PID 3564 remains alive: it has no supported shutdown command and no termination was authorized in this stage. It now holds the singleton mutex again.

---

## 7. Remaining verification limitation

`laravel_db_probe()` failed with `runtime_database_config_unavailable` because a standalone PHP CLI process is not the helper-launched Laravel process and cannot obtain the runtime DB config over the protected app-key pipe. A direct `RuntimeConfigClient::fetch()` from that CLI returned `CHALLENGE_INVALID`. Consequently the Laravel-to-MariaDB `SELECT 1` was not independently proven in this run. MariaDB readiness itself was proven by the helper's protected probe credential and repeated healthy status, but the explicit Laravel DB connectivity gate remains unverified. No credential was exposed or rotated while investigating this.

---

## 8. Timings

| Operation | Duration |
|---|---|
| Preflight IPC | 1,532 ms |
| Start IPC | 18,329 ms |
| Status IPC (first) | 1,633 ms |
| Repeated health ×6 | 3,006 ms |
| Concurrent health ×8 | 4,029 ms (max single 4,028 ms) |
| Stop IPC | 1,589 ms (blocked; no shutdown performed) |

No successful three-service graceful Stop timing was produced because the Runtime Manager Stop prerequisite check failed.

---

## 9. Safety checks

- Preserved the previous activity file; no deletion of file, backup, or state directory.
- Seven P3 credentials unchanged in size and SHA-256; no rotation or reprovisioning.
- No database content, queue job, or business record modified; the six pending queue jobs were untouched.
- XAMPP/P2 PIDs 15184, 5756, 15444 alive and untouched; Wondershare and unrelated processes untouched.
- No canonical source modified; no Git staging/commit/push/reset (93 entries, 0 staged).
- No forced termination of any process; cleanup used only authenticated Laravel/Worker control APIs and MariaDB authenticated SQL shutdown.
- Tauri integration was not started.

---

## 10. Final verdict

**PARTIAL.** The clean session and fresh helper removed the prior R5 blocker: preflight, full Start with exact identities, SPA admission, three-role readiness, repeated/concurrent Laravel health, Worker authenticated health/activity, and Runtime Manager status/health all passed. The lifecycle cannot be marked PASS because:

1. Runtime Manager `Stop` is blocked by the incomplete `InstallLayout` used for shutdown-identity validation (`server.rs:147-162`), so `db_shutdown_config` is unavailable.
2. Laravel-to-MariaDB `SELECT 1` was not independently verified from a standalone CLI probe.

Services were nevertheless stopped gracefully by the authenticated application control channels and all ports were released. Owner review is required; no Tauri work was started.

---

## 11. Post-acceptance controlled retirement of helper PID 3564

Section 9's "no forced termination" statement applies to the R6 lifecycle cleanup itself. Afterwards, under explicit owner authorization, the **idle** helper PID 3564 was retired by external termination. No service was running at that time and no lifecycle test was repeated.

### 11.1 Identity verification (WMI + exact handle)

| Check | Result |
|---|---|
| PID | 3564 |
| Name / exact path | `ApplyMate.RuntimeManager.R4.exe` / `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe` |
| SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` — exact R4 hash |
| Owner | `OFFICE-DESKTOP\Admin` |
| Creation | 2026-11-23 13:09:48 UTC (19:09:48 local) — matches the R6 fresh-helper start |
| Command line | `"...\ApplyMate.RuntimeManager.R4.exe" serve --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state --install-root C:\ApplyMate-Integration-Test\install --user-data-root C:\ApplyMate-Integration-Test\appdata\ApplyMate --mariadb-runtime C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2 --mariadb-config C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini --mariadb-data C:\ApplyMate-Integration-Test\data\mariadb-v2 --request-timeout-ms 10000 --response-timeout-ms 180000 --instances 8` |
| R6 identity | Confirmed: R4 hash, R6 creation time, P3 v2 state dir and all explicit overrides |
| Singleton mutex | Install id parsed as `a304d6e20cea167d`; `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` was openable before action, with PID 3564 the only Runtime Manager process |

The first guarded run aborted at handle re-verification because of an incorrect `GetProcessId` P/Invoke signature; it made **no termination call** and PID 3564 remained alive and unchanged. The verifier was corrected and the complete precheck sequence was rerun.

### 11.2 Managed-child safety before termination

```text
MANAGED_CHILDREN=0 (children of PID 3564)
MANAGED_RUNTIME_PROCESSES=0 (processes under install\runtime\*)
ONLY_RM_PROCESS=1 (PID 3564)
PORT_3308_FREE=true  PORT_8080_FREE=true  PORT_8100_FREE=true
```

No managed MariaDB, Laravel or Worker process remained, so the helper was idle.

### 11.3 Controlled termination method

- Opened the **exact process handle** with `SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE` (`0x101001`).
- Through that handle, rechecked PID `3564`, executable path, and creation time (delta 0 s versus WMI).
- Called `TerminateProcess(handle, 0)` on that handle only.
- No process tree was terminated; no process-name matching or broad cleanup command was used; no conhost or unrelated process was touched.

```text
TERMINATE_OK=True
WAIT_RESULT=0x00000000  EXIT_CODE_OK=True  EXIT_CODE=0
PID_EXITED=true
REMAINING_RM_PROCESSES=0
MUTEX_HANDLE_AFTER=NOT_OBTAINED ERR=2
PORT_3308=FREE  PORT_8080=FREE  PORT_8100=FREE
RESULT=RETIREMENT_SUCCESS
```

### 11.4 Post-action state and safety

| Check | Result |
|---|---|
| PID 3564 / Runtime Manager helpers | Exited / 0 remaining |
| Singleton mutex | Released (`OpenMutexW` returned no handle, `err=2`) |
| P3 state directory | Present; 13 files total; seven credential files with original SHA-256 hashes (all `MATCH=True`) |
| Ports | 3308, 8080, 8100 still free |
| Database / queue | Not modified: all managed services were already stopped, no SQL or queue command was issued, no database process was running before or after retirement |
| Bystanders | XAMPP/P2 PIDs 15184, 5756, 15444 alive; unrelated Wondershare PID 14456 (`WsToastNotification.exe`, started 08:56:58) alive and untouched |
| Binaries | R4 hash unchanged `9F96...46FD`; installed R8 hash unchanged `73CC...E9` |
| Git | 93 working-tree entries, 0 staged; no staging/commit/push/reset |

No R8 helper was launched and no lifecycle test was started after retirement.
