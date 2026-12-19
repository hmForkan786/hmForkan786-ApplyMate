# Stage 3C-5X-P4-R8-R5 — Final Runtime Lifecycle Acceptance

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R5
**Type:** Controlled live acceptance of the installed R4 Runtime Manager
**Verdict:** **PARTIAL / BLOCKED** (lifecycle acceptance) / **COMPLETE** (owner-authorized retirement of PID 11236). All pre-execution gates and preflight passed; a clean full lifecycle could not be completed because of stale test-runtime state and the helper's inability to restart from a failed lifecycle or be shut down through a supported path. No product source defect was demonstrated in this stage. The singleton blocker was subsequently removed by controlled retirement of the exact verified helper (Section 9); no retry was performed.

---

## 1. Pre-execution gate verification

| Gate | Result |
|---|---|
| Old diagnostic helper PID 2988 | Absent — retired in the preceding controlled step |
| Any `ApplyMate.RuntimeManager` process before run | None |
| Singleton mutex for P3 v2 install | Available (`OpenMutexW` could not obtain a handle) |
| Installed R4 executable | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe` (4,005,888 bytes) |
| Installed R4 SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` |
| Source Release build SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` — exact match |
| Original pre-R3 executable | Preserved, `0A2DFAB7…B8429`; not used |
| P3 v2 state dir / seven credentials | Intact; sizes and SHA-256 digests match the R4 retirement record |
| Ports 3308 / 8080 / 8100 | All free |
| XAMPP / P2 MariaDB / unrelated processes | PIDs 15184 (`mysqld.exe`), 5756, 15444 (PHP) alive and untouched; no Wondershare or other process targeted |

Install-only PHP state pointers were restored from the R4 alternate attempt back to the P3 v2 state dir before execution:

```text
C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state
```

No credential, database record, Git state, or canonical source was modified for this restoration.

---

## 2. Read-only preflight

Run through the installed R4 helper over authenticated IPC, using the P3 v2 paths and the identity record's port (3308).

```text
PREFLIGHT_OK=true CODE=OK
overall="ready"
blocked_services=[]
service_eligibility: mariadb=true, laravel=true, worker=true
total_items=26, returned_items=8, next_offset=8
```

All eight returned required items were `status:"ready"`:

- MariaDB executable, version `10.11.20-MariaDB` (`runtime\mariadb-v2\bin\mysqld.exe`)
- MariaDB config, data dir, bind address `127.0.0.1`
- MariaDB DPAPI-protected probe credential present
- PHP executable, version `8.4.28`

Overall readiness plus `service_eligibility.worker=true` covers the Worker payload/manifest and protected-credential gates; no check was bypassed. Preflight was re-run on the attached helper with the same result.

---

## 3. Start attempt 1 — through Runtime Manager IPC

Installed helper launched as **PID 11236** (`ApplyMate.RuntimeManager.R4.exe`, start 18:23:15) with `--state-dir` = P3 v2 state dir, the recorded MariaDB v2 runtime/config/data paths, and `--instances 8`.

```text
START_OK=false CODE=START_PARTIAL
{"status":"partially_started","lifecycle":"failed","running":1,
 "services":[
   {"service":"mariadb","role":"mariadb","port":3308,"state":"running","code":"ok","failed_checks":[]},
   {"service":"laravel","role":"laravel","port":8080,"state":"readiness_failed","code":"readiness_failed","failed_checks":[]}
 ],"quarantine":[]}
IPC start duration = 13,400 ms
```

### 3.1 Started process identities (WMI, helper parent = 11236)

| Service | PID | Start | Executable | Bind | Readiness |
|---|---|---|---|---|---|
| MariaDB | 3788 | 18:23:18 | `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe` | `127.0.0.1:3308` | Verified and ready (helper log: `readiness_succeeded service=mariadb attempts=1`) |
| Laravel | 3416 | 18:23:23 | `C:\ApplyMate-Integration-Test\install\runtime\php\php.exe` | `127.0.0.1:8080` | Process identity verified; HTTP readiness failed |
| Python Worker | — | — | — | — | Not launched (start stopped after Laravel) |

Helper log evidence:

```text
service_launch_requested service=mariadb
process_identity_verified service=mariadb code=verified
readiness_succeeded service=mariadb code=ready detail=attempts=1
service_launch_requested service=laravel
process_identity_verified service=laravel code=verified
readiness_failed service=laravel code=readiness_failed detail=attempts=1
startup_partially_completed running=1
```

### 3.2 Exact root cause of Laravel readiness failure

The Laravel SPA shell returned HTTP 503:

```json
{"success":false,"error":"runtime_draining","retry_after":1}
```

The install's runtime-activity file still contained `{"state":"exit_requested","requests":[],"leases":[]}` from the R3 cleanup/retirement sequence. `RuntimeActivity::isDraining()` fails closed for any non-`accepting` state, so the SPA route returned 503 and the readiness probe's SPA-shell lane rejected Laravel. The API health route itself was healthy:

```text
GET http://127.0.0.1:8080/api/v1/health → 200
{"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy",...}
```

This is stale **test-runtime state**, not a credential, database, or source defect. No asset, APP_KEY, or PHP runtime problem was found: manifest assets were present (including the repaired 28,078-byte `app-tn0RQdqM.css`), and the helper reported Laravel process identity verified.

### 3.3 Stop after failed start

```text
STOP_BLOCKED
{"status":"stop_blocked","all_stopped":false,
 "reasons":["control_credential_or_plan_unavailable"]}
```

Expected fail-closed behavior: no complete three-service startup plan existed because the Worker was never launched.

---

## 4. Health/concurrency smoke tests

Because Start never reached Ready, the full smoke sequence could not be executed against a ready stack:

| Check | Result |
|---|---|
| Laravel health (single, manual) | PASS — 200, `status:"healthy"` |
| Laravel repeated ×6 | Not run (prerequisite Start failed) |
| Laravel concurrent ×8 | Not run |
| Worker authenticated health | Not run (Worker not launched) |
| Worker activity reporting | Not run |
| Laravel activity snapshot | Not run |
| Runtime Manager status/activity snapshot | Captured from attached helper after failure: `runtime_state:"failed"`, `lifecycle_state:"failed"`, MariaDB `health:"healthy"`, Laravel `health:"unhealthy"`, Worker `not_registered` |
| Laravel-to-MariaDB `SELECT 1` | Not run (prerequisite Start failed) |

No business record was created or modified, no queued job was processed, and no external message was sent.

---

## 5. Graceful cleanup of attempt 1

Only approved control channels were used; no forced termination.

1. Reset the non-secret runtime-activity file to `{"state":"accepting","requests":[],"leases":[]}`.
2. Authenticated Laravel control API: `laravel_enter_drain=Ok(Draining)`, `laravel_request_exit=Ok(())`.
3. Authenticated MariaDB SQL shutdown: `mariadb_shutdown=Ok(())`.

Result: PHP PID 3416 and mysqld PID 3788 exited on their own; ports 3308, 8080 and 8100 were released. The activity file returned to `exit_requested` after the exit request and was reset to `accepting` again for handoff.

---

## 6. Start attempt 2 — attached to the same helper

To avoid spawning a second helper (singleton), the acceptance harness was switched to attach mode against the still-running helper PID 11236. The stale activity state was reset to `accepting` first.

```text
ATTACHED_HELPER_PID=11236
PREFLIGHT_OK=true CODE=OK
START_OK=false CODE=START_FAILED
{"status":"failed","lifecycle":"failed","running":0,"services":[],"quarantine":[]}
STOP_BLOCKED (control_credential_or_plan_unavailable)
```

Helper log:

```text
start_requested cmd=start
preflight_completed code=eligible
startup_blocked service=all code=plan_failed
response_sent code=START_FAILED
```

The helper's orchestrator cannot begin a new plan from its persisted `Failed` lifecycle state, and no IPC command exists to reset it. A fresh helper process is required for a clean acceptance run.

---

## 7. Graceful Exit Timings, Port Release, and Safety

### 7.1 Timings recorded

| Operation | Duration |
|---|---|
| Preflight IPC (attempt 1) | 1,590 ms |
| Start IPC (attempt 1) | 13,400 ms |
| Stop IPC after failed start | 1,573 ms |
| Preflight IPC (attached attempt 2) | 1,309 ms |
| Start IPC (attached attempt 2) | 1,208 ms |
| Stop IPC (attached attempt 2) | 4 ms |

No successful three-service graceful Stop timing was produced.

### 7.2 Final port release

```text
PORT_3308_FREE
PORT_8080_FREE
PORT_8100_FREE
```

### 7.3 Final processes

At the end of the lifecycle stage, only the R4 helper PID 11236 remained, plus the pre-existing XAMPP/P2 processes 15184, 5756, 15444. No helper-owned service child remains. PID 11236 was intentionally left alive at that point because it has no supported shutdown command and termination was not then authorized; its owner-authorized retirement is recorded in Section 9.

### 7.4 State and safety

- All seven P3 credential files unchanged (sizes and SHA-256 digests match the R4 retirement record).
- No credential rotated or reprovisioned; no database content or queue job modified; the six pending queue jobs were not touched.
- No file or backup deleted; no Git operation performed (93 working-tree entries, unchanged).
- No canonical source modified. No forced termination of any process.
- P2 MariaDB, XAMPP, Wondershare, and unrelated processes untouched.

---

## 8. Limitation identified during the lifecycle stage

A clean full-lifecycle acceptance requires a **fresh R4 helper process**. The helper (PID 11236) could not restart from `Failed` (`plan_failed`) and has no supported shutdown command:

- `protocol.rs` `ALLOWED_COMMANDS` has no quit/shutdown/exit entry.
- `server.rs::run()` blocks forever by design; no console control handler exists.
- At that point, prior stage authorization covered external termination of PID 2988 only, not PID 11236.

This limitation was subsequently resolved by the owner-authorized retirement in Section 9. **No lifecycle retry was performed in that step.**

---

## 9. Controlled external retirement — PID 11236 (COMPLETED)

The owner explicitly authorized controlled external termination of PID 11236 only, following the verified procedure used for PID 2988. Per instruction, this was done in isolation: no build, no new helper, no runtime-state reset, and no lifecycle retry.

### 9.1 Exact identity verification immediately before action

All checks were re-run immediately before termination, first through WMI and then again through the opened process handle:

| Check | Result |
|---|---|
| PID | 11236 — alive, single match |
| Process name | `ApplyMate.RuntimeManager.R4.exe` (the R4-named installed helper used in R5) |
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe` — exact isolated install root |
| SHA-256 | `9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD` — matches installed and source Release builds |
| Owner | `OFFICE-DESKTOP\Admin` |
| Start time (WMI) | 2026-11-23 18:23:15 |
| Start time (handle `GetProcessTimes`) | 2026-11-23 18:23:15 (delta 3e-07 s) |
| Image (handle `QueryFullProcessImageNameW`) | Exact expected path |
| Command line | `serve --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state --install-root C:\ApplyMate-Integration-Test\install … --instances 8` — P3 v2 state dir confirmed, no secrets present |
| Singleton mutex holder | Confirmed: install id parsed as `a304d6e20cea167d`; `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` existed before the action, and it was released when this PID exited. PID 11236 was the only Runtime Manager process. |
| Managed children | 0 |
| Ports 3308 / 8080 / 8100 | All free before action |

A first precheck run aborted **before any handle or termination action**: the mutex probe used the raw `install.id` line (`install_id=a304d6e20cea167d`) instead of the parsed 16-hex id. The probe was corrected to parse the `install_id=` field (matching `state.rs`), and the full precheck then passed. No process was terminated in the aborted attempt.

### 9.2 Termination method

- The exact handle was opened with only `0x1001` (`PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION`); owner, image path, and creation time were re-verified through that handle first.
- `TerminateProcess(handle, 0)` was called on **only** that verified handle for PID 11236 and returned success.
- No process tree, process-name match, other PID, `conhost.exe`, `taskkill`, or `Stop-Process` was used. No managed service was force-terminated (there were none).
- Process exit was verified independently (no `SYNCHRONIZE` right was requested).

### 9.3 Exit and mutex release confirmation

| Check | Result |
|---|---|
| `Get-CimInstance Win32_Process -Filter "ProcessId = 11236"` | No process — **PID 11236 has exited** |
| Remaining Runtime Manager processes | **0** |
| `OpenMutexW(SYNCHRONIZE, "Local\ApplyMate.RuntimeManager.a304d6e20cea167d")` after exit | Handle not obtained (`err=2`) — **singleton mutex released** |
| Port 3308 | FREE |
| Port 8080 | FREE |
| Port 8100 | FREE |

### 9.4 State and credential integrity

`C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` remains intact. Non-secret files unchanged in size and timestamp: `control.token` (138, 2026-11-21 12:45:07), `install.id` (28, 2026-11-21 12:45:07), `mariadb-identity.json` (346, 2026-11-23 16:19:43), `php-client-diag.log` (189, 2026-11-23 14:01:56), `runtime.json` (39, 2026-11-21 12:45:07).

All **seven** P3 credential files remain present with unchanged sizes and SHA-256 digests:

| File | Size | SHA-256 |
|---|---|---|
| `app_db.v1.bin` | 484 | `E7111900D3186CFF5570B1E2269B22F0908E91FE3B55CD1D6965510C80AE0B34` |
| `app_key.v1.bin` | 469 | `47AE147DEF3CD7CAAC2B5021610EF53E2D8FD9265942E6077F1AB16EDECB5C77` |
| `db_admin.v1.bin` | 454 | `9EDF96F570AAFE10C054A00A406B33325EFF6002A279231A2F9547A405FA4B5D` |
| `db_probe.v1.bin` | 486 | `A4CD5D87AC036C2F29427E9DA9487C962FF2E5A564B267A63919CEB80D2B8DDF` |
| `db_shutdown.v1.bin` | 489 | `24A6F7725AE50A92AB498E8B347F36D7098ED3D65A52BCF865D68CB5AA0E2858` |
| `runtime_control.v1.bin` | 461 | `4B89866A7A8DC350DEC57C8B5CDDB9C3396BB97876A58DE678EB442966EEC7B9` |
| `worker_token.v1.bin` | 458 | `466F26F0A618A93072204D5AF8F23C64A38E61D528216F4C99B62DFBC857C1DD` |

No credential was rotated, reprovisioned, deleted, or modified. No state file was changed to release the mutex. The install-local activity file was left as-is at `{"state":"accepting","requests":[],"leases":[]}` from the prior cleanup handoff. No database connection or queue access was made in this step; the six pending queue jobs and all business data were untouched.

### 9.5 Safety results

- XAMPP/P2 MariaDB PID 15184 (`mysqld.exe`) — still alive.
- XAMPP PHP PIDs 5756 and 15444 — still alive.
- No Wondershare processes present; no unrelated process targeted.
- Git state unchanged: 93 working-tree entries, 0 staged changes; no commit, push, reset, or staging operation.
- No build was run, no helper was started, no runtime state was reset, and the lifecycle test was not retried.

**Retirement outcome: COMPLETE.** The singleton blocker is removed. Owner review is required before any fresh lifecycle run.

---

## 10. Final verdict

**R5 lifecycle acceptance: PARTIAL / BLOCKED. Retirement of PID 11236: COMPLETE.**

- PASS criteria for a full lifecycle were not met: Preflight passed, but MariaDB + Laravel + Worker did not all reach Ready; repeated/concurrent Laravel health, Worker authenticated health, activity reporting, Laravel-to-MariaDB query, and graceful Stop were not exercised on a ready stack.
- The observed failure was a stale install-local runtime-activity state (`exit_requested`) inherited from earlier cleanup, not a defect in the R4 source changes. After cleanup and reset, the same helper could not start a new plan, which is an existing orchestrator limitation with no supported recovery IPC.
- All safety gates held in both steps: only the explicitly authorized PID was terminated, and no credential change, data change, Git change, or unrelated process effect occurred. Tauri integration was not started.
