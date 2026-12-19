# Stage 3C-5J — Runtime Manager Stop Lifecycle Integration

**Date:** 2026-11-20
**Status:** IMPLEMENTED (focused tests pass). No real service was launched, drained, signalled, stopped or terminated.

This report supersedes the earlier blocked report of the same name. The six owner decisions (D-06, D-05, D-07, dedicated MariaDB shutdown credential, `Stopping → Degraded`, shared Start/Stop guard) were explicitly approved in the stage request.

---

## 1. Exact implementation files

### Runtime Manager (Rust)
| File | Change |
|---|---|
| `runtime-manager/src/activity.rs` | **New** — `ActivitySnapshot`, per-source observations, fail-closed rules, composite source. |
| `runtime-manager/src/operation_guard.rs` | **New** — shared atomic `OperationGuard` (`Idle/Starting/Stopping`). |
| `runtime-manager/src/control_client.rs` | **New** — loopback HTTP adapters implementing `WorkerControl`, `LaravelControl` and `ActivitySource`; protected-token headers, bounded timeouts, no credential logging. |
| `runtime-manager/src/db_shutdown.rs` | **New** — dedicated shutdown secret config, `SHUTDOWN` transport, isolation verifier, least-privilege account statements, isolation-gated provisioner. |
| `runtime-manager/src/stop_lifecycle.rs` | **New** — reverse-order Stop coordinator, bounded waits, per-service states, `STOP_*` outcomes, `Degraded` handling. |
| `runtime-manager/src/protected_secret.rs` | Added `RuntimeControl` and `DbShutdown` DPAPI secret kinds. |
| `runtime-manager/src/runtime_secrets.rs` | Load/create methods for the two new secret kinds. |
| `runtime-manager/src/provisioning.rs` | Added `provision-runtime-control` and `provision-db-shutdown` (password via echo-suppressed stdin), status fields and secret-free output. |
| `runtime-manager/src/main.rs` | Wired the two provisioning commands into CLI dispatch/help. |
| `runtime-manager/src/service_spec.rs` | Added `service_specs_from_ports_with_control_hash`; Laravel receives only the non-secret SHA-256 digest via `APPLYMATE_RUNTIME_CONTROL_HASH`. |
| `runtime-manager/src/start_lifecycle.rs` | Accepts the optional control hash; no change to ordering or quarantine. |
| `runtime-manager/src/quarantine.rs` | Added `has_live_any()` used as a Stop precondition. |
| `runtime-manager/src/lifecycle.rs` | Approved `Stopping → Degraded` transition. |
| `runtime-manager/src/server.rs` | Shared `OperationGuard`, protected credentials loaded from DPAPI, `stop` dispatch wired, current ports supplied to control client, new server tests. |
| `runtime-manager/src/lib.rs` | Registered new modules. |
| `runtime-manager/tests/ipc.rs` | Updated the one directly affected expectation: `stop` now returns `STOP_BLOCKED` without prerequisites. |

### Worker (Python)
| File | Change |
|---|---|
| `worker/main.py` | Added `accepting/draining/drained/exit_requested` state, in-flight counter, token-authenticated `/control/status`, `/control/drain`, `/control/exit`; drain admission rejection (`503`), in-flight decrement in `finally`, graceful exit through `uvicorn.Server.should_exit` via `BackgroundTasks` after response. |
| `worker/launcher.py` | Replaced `uvicorn.run()` with programmatic `uvicorn.Config`/`Server`; attaches server to the control module. No console signal or new process. |

### Laravel backend (PHP)
| File | Change |
|---|---|
| `app/Support/RuntimeActivity.php` | **New** — locked JSON activity store; request registration/cleanup, drain state, dashboard lease register/heartbeat/release, expired leases reported as Unknown (never silently invalidated). |
| `app/Http/Middleware/TrackRuntimeActivity.php` | **New** — counts ordinary requests, releases on terminate/destructor, excludes control/health routes, rejects new requests with `503` during drain. |
| `app/Http/Controllers/Api\V1\RuntimeControlController.php` | **New** — loopback control endpoints, hash-based control credential check, Sanctum-protected lease endpoints. |
| `config/runtime.php` | **New** — control hash and typed lease TTL configuration. |
| `routes/api.php` | Added `/api/v1/runtime/*` control and lease routes. |
| `bootstrap/app.php` | Registered the activity middleware globally. |

---

## 2. Worker control API contract

| Endpoint | Auth | Result |
|---|---|---|
| `GET /control/status` | `X-WORKER-TOKEN` (constant-time, existing DPAPI token) | `state`, `in_flight`, `admission_open`, `ready`, `version` |
| `POST /control/drain` | same | Idempotent transition to `draining`/`drained`; `accepted=true` |
| `POST /control/exit` | same | `409 tasks_in_flight` unless `drained` and `in_flight == 0`; otherwise `exit_requested` and schedules `server.should_exit = True` after the response is sent |

`POST /tasks` now rejects new work with `503 draining` immediately after drain begins; in-flight tasks continue and decrement in `finally` on success, failure or timeout. The Runtime Manager polls status at a typed 500 ms interval up to **5 minutes**, re-verifying process identity each poll, requests exit only after `drained`, then verifies exit via `ProcessRegistry`. Timeout/identity uncertainty ⇒ `STOP_PENDING` + `Degraded`.

---

## 3. Laravel drain/control contract

| Endpoint | Purpose |
|---|---|
| `GET /api/v1/runtime/activity` | Activity snapshot (control credential required) |
| `GET /api/v1/runtime/status` | Same state view used by the coordinator |
| `POST /api/v1/runtime/drain` | Enter drain, close admission, allow existing requests to finish |
| `POST /api/v1/runtime/exit` | `409 not_drained` while requests/leases remain; otherwise `exit_requested` |
| `POST /api/v1/runtime/session/{register,heartbeat,release}` | Browser Dashboard / Desktop leases (Sanctum-authenticated, opaque `client_id`) |

Authentication: the helper proves possession of the DPAPI-protected runtime control credential via `X-Runtime-Control`; Laravel stores only its SHA-256 digest in `config('runtime.control_hash')` (supplied as a non-secret env value to the child). The plaintext credential is never given to the browser, argv, logs or diagnostics. Health probes and `/up` are excluded from activity counting.

**Important limitation (not tested):** the approved PHP-side control records `exit_requested` and stops admission, but deliberately does **not** send any Windows console control event (excluded by the stage). If the PHP process does not exit on its own, the helper reports `STOP_PENDING` after the 30-second bound rather than forcing termination. This is honest and safe; actual PHP self-exit behavior remains unverified in this environment.

---

## 4. Activity tracking design

`ActivitySnapshot` requires every source to be `Known` and all counts zero before Stop may proceed. Sources:

1. Laravel request count from the locked activity file (exceptions/early responses release via middleware `terminate()` + destructor).
2. Dashboard/desktop leases keyed by opaque client IDs with a typed TTL (`config('runtime.lease_ttl_seconds')`). An expired lease is reported as `state=unknown`, **not** removed, and blocks Stop; no session is invalidated or logged out.
3. Worker in-flight count from `/control/status`.

Health endpoint success alone is never sufficient. Unknown or stale sources produce `STOP_BLOCKED` with codes such as `activity_worker_unknown`, `dashboard_sessions_active`, `laravel_requests_active`.

---

## 5. MariaDB shutdown credential, privileges and isolation

- New DPAPI secret kind `db_shutdown` (distinct from USAGE-only `db_probe`), provisioned by `provision-db-shutdown` with echo-suppressed stdin.
- `account_statements()` builds exactly `CREATE USER IF NOT EXISTS '<validated>'@'localhost'` and `GRANT SHUTDOWN ON *.* TO '<validated>'@'localhost'`; no ALL PRIVILEGES, no user-supplied SQL.
- `IsolatedAccountProvisioner` calls `SystemIsolationVerifier::verify()` **before** any SQL. Verification requires: executable under the packaged install root, config under `%APPDATA%\ApplyMate\`, no `\xampp\` path, port inside 3307–3317 (never 3306), and a configured expected server identity. XAMPP/development targets are explicitly rejected.
- Shutdown uses `SELECT VERSION()` equality before fixed SQL `SHUTDOWN` over loopback with bounded timeouts. No password appears in argv, config, logs, IPC or `Debug` output (verified by test).
- Provisioning against a live database was **not** performed; only mock/structural tests ran.

---

## 6. Stop state machine and Degraded behavior

Order: Worker → Laravel → MariaDB. Transitions: `Ready|Degraded|Failed → Stopping → Stopped` on full success; `Stopping → Degraded` on any incomplete/uncertain step (approved decision). Per-service states (`not_started`, `draining`, `stopping`, `stopped`, `blocked`, `pending`) and safe reason codes are preserved. Outcomes: `STOP_OK`, `STOP_BLOCKED`, `STOP_PENDING`, `STOP_FAILED`, `STOP_CANCELLED`. A partially stopped runtime is never reported as fully stopped (`all_stopped` is computed from confirmed states).

---

## 7. Shared guard, quarantine and Job Object safety

- `OperationGuard` replaces the Start-only guard. `start` while stopping ⇒ `START_IN_PROGRESS`; `stop` while starting ⇒ `STOP_BLOCKED` (`operation_in_progress`); duplicates are rejected atomically.
- Quarantine: `has_live_any()` is a Stop precondition; live unmanaged children block Stop (`unmanaged_child_present`). They are never terminated, adopted or cleaned up.
- Job Object: unchanged `LimitFlags = 0`; no `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; helper exit does not terminate children. No `TerminateProcess`, `taskkill` or equivalent exists anywhere in the new code.

---

## 8. Focused test commands and exact results

Environment: `vcvars64.bat` sourced only to provide the MSVC linker; `--offline` throughout.

```text
cargo test --offline --lib operation_guard::  -> 2 passed; 0 failed
cargo test --offline --lib db_shutdown::      -> 5 passed; 0 failed
cargo test --offline --lib activity::         -> 3 passed; 0 failed
cargo test --offline --lib stop_lifecycle::   -> 4 passed; 0 failed
cargo test --offline --lib provisioning::     -> 14 passed; 0 failed
cargo test --offline --lib server::           -> 11 passed; 0 failed
cargo test --offline --test ipc               -> 30 passed; 0 failed
cargo test --offline                          -> 539 passed; 0 failed
cargo check --offline --tests                 -> Finished, no warnings/errors
php -l (6 touched PHP files)                  -> No syntax errors detected
python -m py_compile worker/main.py worker/launcher.py -> exit 0
```

Focused tests cover: reverse order and full success, activity blocks, quarantine blocks, unverified exit ⇒ `Degraded`, guard conflicts, isolation rejection of XAMPP/development targets, least-privilege account statements, DPAPI secret kind separation (via provisioning), secret-free `Debug`/logs/IPC, APPLYRM2 regression and no side effects on blocked requests.

---

## 9. Implemented / tested / not tested

**Implemented and tested (mocks):** full Stop orchestration, activity aggregation, guard, isolation gating, account-statement generation, provisioning storage, per-service outcomes, Degraded behavior, APPLYRM2/IPC behavior.

**Implemented but not exercised on real services:** Worker `/control/*` endpoints (FastAPI/uvicorn not installed in this environment), Laravel control endpoints/leases, HTTP control client against real sockets, MariaDB `SHUTDOWN` SQL and real DPAPI provisioning, PHP/Python graceful self-exit. PHP and Python were syntax-checked only.

**Not tested / limitations:** real five-minute/30-second waits (tests use fast typed timings); actual Uvicorn `should_exit` delivery after a background task; PHP exit behavior (no console event is used, so `STOP_PENDING` is the honest outcome if PHP stays alive); live dashboard lease heartbeats from the frontend (frontend lease client is not part of this stage's listed files; leases can be registered through the authenticated API). No queue job was read, consumed or modified. No Windows setting, XAMPP configuration, `.env`, secret, database account or privilege was changed.

---

## 10. Git and process state

| | Staged | Modified (tracked) | Untracked |
|---|---|---|---|
| Before | 0 | 13 | 38,870 |
| After | 0 | 14 (+`bootstrap/app.php`) | 38,880 (+10 new files) |

Nothing staged, committed, pushed, reset, stashed or discarded. POC directories, W-03 audit and prior reports were untouched. 0 `*applymate*` processes before and after.

**Stopped — awaiting review. No next stage was started.**

---

# R1 — Laravel/PHP Graceful Self-Exit Completion

## Gap

The original 3C-5J implementation recorded `exit_requested` in `RuntimeActivity` but never caused the PHP process to exit. The helper therefore verified identity again, saw the process still running, and returned `STOP_PENDING` after the 30-second bound. That was safe but incomplete.

## Verified evidence and selected mechanism

- `php -r` on the installed PHP 8.4.24 CLI (no service launched) reported:
  - `sapi_windows_generate_ctrl_event` = **true**
  - `sapi_windows_set_ctrl_handler` = **true**
  - `PHP_WINDOWS_EVENT_CTRL_BREAK` = **true**
  - `posix_kill` = **false**, `fastcgi_finish_request` = **false**
- `windows-sys 0.61.2` (`Win32_System_Threading`, already enabled) exposes `CREATE_NEW_PROCESS_GROUP = 512`.
- PHP manual documents `sapi_windows_generate_ctrl_event()` as sending a CTRL event to a process in the same process group. This is a supported PHP API, **not an external/unverified console signal sent by the helper**.

Selected mechanism:

1. `SystemProcessLauncher` applies `CREATE_NEW_PROCESS_GROUP` **only** to the Laravel/PHP child (`process_creation_flags(ServiceKind::Laravel) == 512`; Worker/MariaDB remain 0). The PHP process is therefore its own console group leader.
2. `POST /api/v1/runtime/exit` still requires the protected control credential and still refuses exit unless `RuntimeActivity::snapshot()['state'] === 'drained'` (drain active, zero active requests, no live leases).
3. `App\Support\PhpSelfExit::schedule()` registers a PHP shutdown function. It does **not** call `exit()` in the response path. The shutdown function flushes output buffers, calls `flush()`, then targets its own process group with `sapi_windows_generate_ctrl_event(PHP_WINDOWS_EVENT_CTRL_BREAK, getmypid())`.
4. `config('runtime.self_exit_enabled')` (default true; tests disable it) prevents the shutdown function signalling non-runtime processes.

No `TerminateProcess`, `taskkill`, forced kill, `posix_kill` or `fastcgi_finish_request` is used.

## Response-delivery safety

The exit response is generated normally and returned before the shutdown function runs. `ignore_user_abort(true)`, `ob_end_flush()` and `flush()` ensure buffered output is delivered. The event is delivered only from the shutdown phase, so it cannot truncate the JSON response. PHPUnit tests assert the 200 response body is received with `status=exit_requested`.

## Process identity / exit verification

Unchanged from 3C-5J: before the exit request the helper calls `ProcessRegistry::verify_for_action(LaravelListener)`; after the request it polls the same exact identity gate (PID + path + start FILETIME + command hash + loopback listener owner). A `Stale` observation is the only proof of exit accepted. Timeout or identity uncertainty still returns `STOP_PENDING` and transitions `Stopping → Degraded`. The 30-second deadline is unchanged.

## Files changed in R1

| File | Change |
|---|---|
| `app\Support\PhpSelfExit.php` | **New** — shutdown-scheduled, self-targeted CTRL_BREAK request; no response-path `exit()`. |
| `app\Http\Controllers\Api\V1\RuntimeControlController.php` | Schedules self-exit only when the activity store actually transitioned to `exit_requested`. |
| `config/runtime.php` | Added typed `self_exit_enabled` flag (test safety). |
| `runtime-manager/src/start_lifecycle.rs` | `process_creation_flags()` — Laravel-only `CREATE_NEW_PROCESS_GROUP`; applied to `Command`; new focused test. |
| `tests/Feature/Api/V1/RuntimeControlExitTest.php` | **New** — 4 focused PHPUnit tests. |

Worker drain, activity aggregation, MariaDB shutdown, shared operation guard, quarantine and Job Object behavior were not modified.

## Focused tests and exact results

```text
vendor\bin\phpunit --filter RuntimeControlExitTest
  -> OK (4 tests, 10 assertions)

cargo test --offline --lib start_lifecycle::
  -> 24 passed; 0 failed  (includes only_laravel_child_uses_its_own_process_group)

cargo test --offline --lib stop_lifecycle::
  -> 4 passed; 0 failed

cargo check --offline --tests
  -> Finished, no warnings/errors

php -l (PhpSelfExit, controller, config, test)
  -> No syntax errors detected
```

PHP tests cover: exit rejected before drain, exit rejected with active requests, unauthorized exit rejected, and the 200 response delivered with `exit_requested` state. Rust tests cover the Laravel-only process-group flag and all existing Stop behavior (order, pending/Degraded, quarantine, activity).

## Remaining limitations

- The actual CTRL_BREAK delivery and PHP built-in server response to it were **not executed** (no service process was launched). Compatibility is evidenced by the local PHP build's function/constant availability and the PHP manual, not by an end-to-end run.
- If the packaged PHP build differs from 8.4.24/8.4.27 and lacks these functions, `PhpSelfExit` silently skips the event and the helper reports `STOP_PENDING` after 30 seconds — still safe, never forced.
- No process is killed or adopted; no queue or runtime-state data was touched.

**Final stop point:** R1 correction complete. No further stage started.
