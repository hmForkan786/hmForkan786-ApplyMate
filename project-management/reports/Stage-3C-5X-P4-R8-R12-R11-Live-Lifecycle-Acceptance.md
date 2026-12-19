# Stage 3C-5X-P4-R8-R12-R11 — Live Lifecycle Acceptance

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R12-R11  
**Type:** One bounded live acceptance attempt using the installed R11 Runtime Manager  
**Verdict:** **PARTIAL — not PASS.** Start, all three service readiness gates, the supported smoke checks, the authenticated graceful Stop, and `all_stopped=true` succeeded. The required database-backed authenticated HTTP round-trip failed at the CSRF gate (`login_status=419`), so `/api/v1/user` was never reached. No retry or second helper was started.

---

## 1. Objective, target and attempt boundary

The goal was a single controlled R12 run: Start → readiness → supported smoke checks → real database-backed authenticated HTTP operation → normal authenticated Graceful Stop, using only the installed R11 binary.

| Item | Value |
|---|---|
| Target binary | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Expected SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Observed SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — **MATCH** |
| PE identity | `MZ`, machine `0x8664` (x64) |
| State dir | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` |
| Attempt start | `2026-11-24T08:35:23.1814295Z` |
| Managed lifecycle complete | `2026-11-24T08:36:35.399Z` (Stop response sent) |
| Final evidence snapshot | `2026-11-24T08:47:02.2499848Z` |
| Attempts made | **1**; no retry, no second helper, no external termination |

R9 remains `PARTIAL / BLOCKED`; R10 remains the authoritative diagnosis of the R9 Laravel first-request timeout. R11’s readiness and Stop corrections were exercised live in this run, but this report does not claim PASS because the DB round-trip gate failed.

---

## 2. Phase 1 read-only preflight gates

All Phase 1 gates were checked before any R11 process was launched. The final immediate pre-relaunch check was at `2026-11-24T08:35:11.1346927Z`.

| Gate | Result |
|---|---|
| R11 executable hash / x64 | Expected hash matched; PE `MZ`, machine `0x8664` |
| Installed hash vs build hash | Equal (`22F085…BB51EC`) |
| R8 baseline hash | Unchanged: `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` |
| Singleton mutex | `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` available; `OpenMutexW` returned no handle, `err=2` |
| Runtime Manager processes | 0 |
| Ports 3308 / 8080 / 8100 | All free, 0 listeners each |
| Isolated MariaDB | `mysqld.exe` present; `Ver 10.11.20-MariaDB for Win64 on AMD64 (MariaDB Server)` |
| Isolated PHP | `PHP 8.4.28 (cli) … ZTS Visual C++ 2022 x64` |
| Worker runtime | `python.exe` present, `Python 3.12.10`; `app\worker\main.py` and `launcher.py` present; `fastapi=0.115.0`, `uvicorn=0.30.6`, `playwright=1.47.0`, `httpx=0.27.2`, `pydantic=2.9.2`, `python-dotenv=1.0.1` |
| MariaDB config | `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` present, SHA-256 `668251C406C99639416C602A5A21C3D625C70F229231CA104F78A337926A9A16` |
| Protected credentials | Seven DPAPI records present, owner `OFFICE-DESKTOP\Admin`, ACL `FullControl` only; all seven hashes matched the accepted R4/R5/R6/R11 baseline |
| XAMPP / unrelated processes | XAMPP `httpd.exe` PIDs 6984/2316, `mysqld.exe` PID 6948, source `artisan serve` PIDs 15868/18416/6584, and jcodemunch Python PIDs 3136/12956 were observed and left untouched |
| DB / queue baseline | Isolated MariaDB data directory present; no isolated DB process running; no DML or queue command issued before launch; accepted baseline records six pending queue jobs untouched |
| Git | 93 working-tree entries, 0 staged before launch |
| Source / rebuild / reinstall | No source edit, rebuild, reinstall, credential rotation, DPAPI change, or backup change |

No process was terminated or restarted to make preflight pass.

---

## 3. Authenticated IPC session and helper identity

The harness launched only the verified R11 binary with the established non-secret serve arguments (`--state-dir`, `--install-root`, `--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, `--mariadb-data`, timeouts, `--instances 8`). No token, password, `APP_KEY`, or protected config value was passed on the command line or printed.

| Evidence | Result |
|---|---|
| Helper PID | `15988` |
| Helper executable | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Helper creation | `2026-11-24 14:35:23` local (`08:35:23Z`) |
| Pipe ready | `true` |
| Authenticated `hello` | `HELLO_OK=true`; per-run session was extracted but never printed |
| IPC `preflight` | `PREFLIGHT_OK=true CODE=OK`, `ms=1320` |
| Preflight summary | `overall=ready`, `blocked_services=[]`, all three service eligible flags `true`, 26 items, 8 returned on first page |

The authenticated session was reused for Start, status, health and Stop. No helper was adopted from a previous run.

---

## 4. Start order, process identity, timing and readiness

Authenticated `start` returned in `41,784 ms`:

```text
START_OK=true CODE=START_OK
{"status":"fully_started","lifecycle":"ready","running":3,
 "services":[
  {"service":"mariadb","role":"mariadb","port":3308,"state":"running","code":"ok","failed_checks":[]},
  {"service":"laravel","role":"laravel","port":8080,"state":"running","code":"ok","failed_checks":[]},
  {"service":"worker","role":"python-worker","port":8100,"state":"running","code":"ok","failed_checks":[]}],
 "quarantine":[]}
```

Helper-log timeline (UTC):

| Time (UTC) | Event | Detail |
|---|---|---|
| `08:35:26.304` | MariaDB launch requested | — |
| `08:35:26.313` | MariaDB process created | port 3308 |
| `08:35:31.317` | MariaDB identity verified | verified |
| `08:35:32.247` | MariaDB readiness succeeded | `attempts=1` |
| `08:35:32.248` | Laravel launch requested | follows MariaDB Ready |
| `08:35:32.259` | Laravel process created | port 8080 |
| `08:35:37.262` | Laravel identity verified | verified |
| `08:35:40.279` – `08:35:56.586` | R11 readiness retries | six retry records, fixed detail `laravel_timeout`, attempts 1–6 |
| `08:36:01.855` | Laravel readiness succeeded | `attempts=7` |
| `08:36:01.856` | Worker launch requested | follows Laravel Ready |
| `08:36:01.868` | Worker process created | port 8100 |
| `08:36:06.870` | Worker identity verified | verified |
| `08:36:06.934` | Worker readiness succeeded | `attempts=1` |
| `08:36:06.934` | `startup_completed` | all services ready |

This confirms the required start order MariaDB → Laravel → Worker and confirms that no role was declared Ready merely because a process existed.

Read-only child inventory after Start:

| Role | PID | Executable | WMI creation (local) | Listener | Owner |
|---|---:|---|---|---|---|
| MariaDB | `18124` | `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe` | `2026-11-24 14:35:26` | `127.0.0.1:3308` | `OFFICE-DESKTOP\Admin` |
| Laravel | `17640` | `C:\ApplyMate-Integration-Test\install\runtime\php\php.exe` | `2026-11-24 14:35:32` | `127.0.0.1:8080` | `OFFICE-DESKTOP\Admin` |
| Worker | `3152` | `C:\ApplyMate-Integration-Test\install\runtime\python\python.exe` | `2026-11-24 14:36:01` | `127.0.0.1:8100` | `OFFICE-DESKTOP\Admin` |

Worker state-dir check: `WORKER_STATE_DIR_MATCH=true`. The Python child command line contained the helper’s authoritative state directory.

Authoritative IPC status after Start reported all three roles as `registered=true`, `verification=verified`, `health=healthy`, `ready=true`, with `startup_order=["mariadb","laravel","python-worker"]`. The harness’s secondary boolean line `READINESS_CHECKS_THREE=[false,false,false]` is a harness parsing artifact: its helper matched the first `"role"` occurrence in `startup_progress`, whose 300-character window does not contain the later `"health":"healthy"` field. It is not helper evidence and does not contradict `START_OK`, `STATUS_DATA`, or the helper log.

---

## 5. Supported smoke checks

All supported non-DB smoke checks passed after full readiness:

| Check | Result |
|---|---|
| SPA shell | `status=200`, `ok=true`, `ms=567`, `no_draining=true`, body begins `<!DOCTYPE html>` |
| Laravel-owned activity file before smoke | `{"state":"accepting","requests":[],"leases":[]}`, `fresh=true` |
| Laravel health, first request | `status=200`, `ok=true`, `ms=470` |
| Laravel health × 6 sequential | all `200`, `ok=true`, total `2,820 ms` |
| Laravel health × 8 concurrent | all `200`, `ok=true`, max `3,769 ms` |
| Worker authenticated `/health/ready` | `200`, `readiness=ready`, `ms=4` |
| Worker unauthenticated `/health/ready` | `401` — authentication still enforced |
| Worker `/control/status` | `200`, `state=accepting`, `in_flight=0`, `ready=true` |
| Laravel `/api/v1/runtime/activity` with protected control header | `200`, `state=accepting`, `active_requests=0`, `dashboard_leases=0` |
| Runtime Manager IPC `status` | `ok`, `runtime_state=ready`, `lifecycle_state=ready` |
| Runtime Manager IPC `health` | `RM_HEALTH_OK=true` |

A healthy `/api/v1/health` response confirms that the protected runtime configuration was delivered to the registered Laravel process; it is not treated as SQL proof.

---

## 6. Database-backed authenticated HTTP round-trip — failed gate

The harness attempted the supported same-origin Sanctum session-login path against the already provisioned test account. No account, token, secret, or application record was created by this step.

```text
GET  /sanctum/csrf-cookie   -> status=204, XSRF-TOKEN cookie present
POST /api/v1/auth/login     -> status=419, {"message":"CSRF token mismatch."}
GET  /api/v1/user           -> NOT REACHED
LARAVEL_DB_ROUNDTRIP_OK=false
```

Root cause of this failed gate is in the harness, not in the helper lifecycle: the CSRF exchange returned both `XSRF-TOKEN` and `applymate_session` cookies, but the login request echoed only `XSRF-TOKEN` while sending `X-XSRF-TOKEN`. Laravel’s CSRF middleware therefore rejected the request before `AuthController::login` ran. Because the controller was not reached, `/api/v1/user` could not be used as the SQL round-trip proof.

No retry was made: the R12 boundary permits one bounded attempt only. This failure prevents PASS even though MariaDB was Ready and all other smoke checks succeeded.

---

## 7. Authenticated Stop, reverse order, activity gate and `all_stopped`

Stop was issued through the same authenticated IPC session after the failed DB probe. No force-kill or external termination was used.

```text
IPC_TIMING command=stop ms=4853
STOP_OK=true CODE=STOP_OK ms=4853
STOP_DATA={"status":"stop_ok","lifecycle":"stopped","all_stopped":true,
 "services":[
  {"service":"worker","role":"python-worker","state":"stopped","code":"stopped"},
  {"service":"laravel","role":"laravel","state":"stopped","code":"stopped"},
  {"service":"mariadb","role":"mariadb","state":"stopped","code":"stopped"}],
 "reasons":[]}
```

Helper-log timeline (UTC) confirms reverse shutdown order and that the activity gate allowed the request instead of failing closed:

| Time (UTC) | Event |
|---|---|
| `08:36:30.546` | authenticated `stop` requested |
| `08:36:32.020` | Stop transition requested |
| `08:36:33.017` | Worker drain requested |
| `08:36:33.525` | Worker stopped |
| `08:36:35.392` | Laravel stopped |
| `08:36:35.397` | `startup_completed … transition=stopped` |
| `08:36:35.399` | `response_sent … code=STOP_OK` |

Graceful port release measured from Stop start:

| Listener | Release time |
|---|---:|
| Worker `8100` | `6,868 ms` |
| Laravel `8080` | `8,875 ms` |
| MariaDB `3308` | `10,899 ms` |

Post-Stop verification:

```text
AFTER_STOP_TREE CHILD_COUNT=0
PORTS_CLOSED_AFTER_STOP=true db3308=true laravel8080=true worker8100=true
```

The Laravel activity file ended in the expected terminal state `{"state":"exit_requested","requests":[],"leases":[]}` (SHA-256 `B1E37CDDD250F81969ED364A47522E945EA8B122356EEA64DFE895352A9FDDDF`). No `activity_unknown` bypass occurred, and no managed process or owned TCP listener remained. The helper process itself (`PID 15988`) was intentionally left alive because there is no supported shutdown CLI command; it was not terminated externally.

---

## 8. Preserved artifacts and diagnostics

| Artifact | Path / result |
|---|---|
| Harness output | `C:\Users\Admin\AppData\Local\Temp\opencode\r12-live-acceptance.out` (UTF-16, 15,298 bytes) |
| Harness stderr | `C:\Users\Admin\AppData\Local\Temp\opencode\r12-acceptance-stderr.txt` (9,156 bytes; contains Laravel dev-server and Worker shutdown logs) |
| Harness source | `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r12_acceptance.rs` |
| Harness binary | `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\target\release\r12_acceptance.exe` |
| Helper log | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state\helper.log` (1,653,856 bytes after run) |
| Activity backups | `runtime-activity.json.pre-R6-20261123-190938`, `runtime-activity.json.pre-R9-20261123-202115`, `runtime-activity.json.pre-R9-attempt1-20261124-130847` — all preserved |
| Helper process | `PID 15988` intentionally left running; no managed children, no TCP listeners |
| Shell wrapper | `PID 18280` remained alive with an inherited console/pipe after the harness printed `DONE`; left untouched, not treated as a managed service |

The harness redacts long hex-looking runs before printing. No password, token, `APP_KEY`, protected config value, or session identifier is reproduced in this report.

---

## 9. Data and safety confirmation

| Item | Result |
|---|---|
| Protected credential hashes | All seven still match the accepted baseline: `app_db`, `app_key`, `db_admin`, `db_probe`, `db_shutdown`, `runtime_control`, `worker_token` — `MATCH=True` for each |
| Credential values / DPAPI | Not read into output, rotated, replaced, or reprovisioned |
| R11 / R8 binaries | R11 hash unchanged after run; R8 hash unchanged |
| Source tree | No source edit in R12; no PHP, CSS or HTML change; no rebuild or reinstall |
| Git | 93 working-tree entries, 0 staged; no commit, push, reset or stash |
| XAMPP / unrelated processes | Observed but not touched; no process was stopped or restarted |
| Force termination | None issued by this stage |
| Activity state | Advanced normally from `accepting` to `exit_requested`; no direct file manipulation |
| Queue jobs | No queue command, no job processing; Worker reported `in_flight=0`; accepted six-job baseline not consumed or altered |
| Application records | No DML issued; no account, secret, application, or business record created by the harness |
| DB files | MariaDB engine wrote normal runtime/session files on Start/Stop (`sessions.ibd`, `ibdata1`, logs: newest mtime `08:36:35Z`). The failed CSRF request did not reach `AuthController::login`. Row counts were not recounted after Stop because that would require a second DB lifecycle, which the boundary forbids. |
| Tauri | Not started |

---

## 10. Final verdict and gate summary

| Required gate | Result |
|---|---|
| Phase 1 preflight | PASS |
| MariaDB Ready | PASS |
| Laravel Ready | PASS (R11 token-scoped retries exercised; six `laravel_timeout` retries, Ready on attempt 7) |
| Worker Ready | PASS |
| Supported smoke checks | PASS |
| Real database-backed authenticated HTTP operation | **FAIL** — `POST /api/v1/auth/login` returned `419`; `/api/v1/user` not reached |
| Authenticated graceful Stop | PASS |
| `all_stopped=true`, no owned listeners, no managed processes | PASS |
| One bounded attempt only | PASS — no retry, no second helper, no force-kill |

**Verdict: PARTIAL.**

R11 corrected the two R9/R10 blockers in a live run: Laravel became Ready after bounded, observable transport retries, and authenticated Stop succeeded with reverse order and `all_stopped=true`. However, the required SQL-backed authenticated request did not complete. Because PASS requires every gate including the DB round-trip, this stage cannot be marked PASS. No further live attempt was made.
