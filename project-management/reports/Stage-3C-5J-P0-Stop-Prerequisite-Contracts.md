# Stage 3C-5J-P0 — Stop Lifecycle Prerequisite Contract Design

**Status: DESIGN ONLY — no implementation, no process action, no source change**
**Date:** 2026-11-20
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Predecessor:** `Stage-3C-5J-Stop-Lifecycle-Integration.md` (blocked report)

**Legend:** **[VERIFIED]** = read directly from current source/config/docs; **[ASSUMPTION]** = not verified, must not be treated as fact; **[RECOMMENDED]** = design proposal requiring owner approval; **[OWNER DECISION]** = must be explicitly approved before Stage 3C-5J can proceed.

---

## 1. Verified source baseline

### 1.1 Current runtime launch and stop state

| Fact | Source |
|---|---|
| Laravel is launched as `php.exe -c <php.ini> artisan serve --host=127.0.0.1 --port=<allocator port>` with working directory `<root>\app\backend`; no `PHP_CLI_SERVER_WORKERS` or other concurrency setting is supplied. | `runtime-manager/src/service_spec.rs` (`laravel` spec, lines ~249–267) |
| Python Worker is launched as `python.exe -m launcher --state-dir <state> --host 127.0.0.1 --port <port>`; `launcher.py` calls `uvicorn.run("main:app", ...)`. | `service_spec.rs` (~268–289); `worker/launcher.py` lines 45–57 |
| MariaDB is launched with a non-secret `--defaults-file=<my.ini>`; no password appears in argv, env or config. | `service_spec.rs` (~233–248); `mariadb_config.rs` lines 1–9, 165–173 |
| `stop` is allowlisted but still returns `NOT_IMPLEMENTED`. | `protocol.rs` lines 32–45; `server.rs` line 395 |
| Lifecycle state machine allows `Ready -> Stopping`, but `Stopping -> [Stopped]` **only**. There is no `Stopping -> Degraded` / `Stopping -> Failed` transition. | `lifecycle.rs` lines 72–102 |
| One helper-owned unnamed Job Object with `LimitFlags = 0`; `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` is never set. | `job_object.rs` (`JobConfiguration::helper_owned`, `SystemJobObjectApi::configure`) |
| Quarantine retains spawned children that could not be assigned, with fixed `unmanaged_child` / `identity_unknown` states and per-service liveness blocking. There is no global "any live quarantined child" query today. | `quarantine.rs`, `start_lifecycle.rs` R1 changes |
| One `StartGuard` atomic exists; no Stop guard or shared Start/Stop operation guard exists. | `server.rs` lines 76, 143, 602–652 |
| Identity verification requires exact PID + canonical executable path + start FILETIME + command-line hash + loopback listener owner. No PID-only authorization. | `identity.rs`, `process_registry.rs` (`verify_for_action`), `adoption.rs` |
| Helper restart has no persisted lifecycle/ownership state (D-10 keeps schema v2); stale processes are classified by adoption, never forcibly reclaimed. | `runtime_state.rs`, D-10 in `stage-3c-5a-1-implementation-decisions.md` |

### 1.2 Verified Worker current contract

- `worker/main.py` exposes only `GET /health` (line 132), `GET /health/ready` (line 142) and `POST /tasks` (line 158).
- There is **no** drain endpoint, draining flag, admission gate, in-flight counter, task-status endpoint or graceful-exit endpoint. Search of all `worker/*.py` for `drain`, `shutdown`, `in_flight`, `admission`, `/control` returns nothing.
- `/health/ready` requires `X-WORKER-TOKEN`, uses `hmac.compare_digest`, and returns `readiness: ready|not_ready` based only on initialization success (`_INITIALIZATION_OK`), not on task load.
- The token is loaded from the DPAPI-protected record via `protected_token.py`; no environment or URL token exists.
- Pinned runtime: `uvicorn==0.30.6`, `fastapi==0.115.0`, `playwright==1.47.0` (`worker/requirements.txt`).

### 1.3 Verified Laravel / PHP current contract

- Health endpoints: Laravel health probe checks `/up`, `/api/v1/health`, SPA `/` and Vite manifest (`laravel_probe.rs` lines 16–27). `HealthController::__invoke()` returns only static `app`, `version`, `status`, `timestamp`; no activity data.
- `bootstrap/app.php` registers `health: '/up'` and `statefulApi()`; Sanctum stateful SPA cookies are enabled.
- `config/session.php`: `driver=database`, `lifetime=120`, `expire_on_close=false`. No heartbeat, lease or active-session table exists.
- `app/Http/Controllers/Api/V1/AuthController.php` only creates/regenerates sessions on register/login; no session registry or activity tracker.
- No frontend heartbeat, `beforeunload`, `visibilitychange` or session-lease client exists in `resources/js` or `frontend/src`.
- No packaged PHP runtime exists at the install layout's `<root>\runtime\php\php.exe`. File metadata only (no execution): POC PHP binaries are 8.4.24 (`ApplyMate-Runtime-POC`) and 8.4.27 (POC2/5/6/7); XAMPP `php.exe` is 8.4.24 CLI. `php_config.rs` targets `8.4.x` (`matches_packaged_target`). **[ASSUMPTION]** the final packaged build is not pinned, so console-handler behavior cannot be assumed from a specific build.

### 1.4 Verified MariaDB / credential contract

- Probe account policy is `applymate_probe` / `applymate` / expected server identity, password only from DPAPI (`db_secret_provider.rs` lines 115–180).
- `db_probe.rs` `verify_grants()` requires exactly one grant: `GRANT USAGE ON *.* TO '<user>'@'<host>'`; `USAGE` grants no privileges (lines 305–334). The probe account cannot issue `SHUTDOWN`.
- Only two secret kinds exist: `worker_token` and `db_probe` (`protected_secret.rs` lines 65–91). There is no shutdown credential kind.
- Password provisioning accepts input only through echo-suppressed stdin, never argv/env (`provisioning.rs` lines 97–209).
- 4A safety audit line 223 lists *"MariaDB graceful shutdown authentication without exposing a password on the command line"* as unresolved.

---

## 2. D-06 — Worker drain and graceful exit

### 2.1 Required Worker source changes (owner approval required)

1. Add process-local state: `Running -> Draining -> Drained -> Exiting -> Stopped`, plus `Failed` if drain cannot be established. Guard state with a lock.
2. Add an in-flight task counter incremented immediately before task execution and decremented in a `finally`-equivalent path for **all** outcomes (success, failure, timeout, cancellation). A task failure is a completed task for drain purposes.
3. Replace `uvicorn.run()` in `launcher.py` with an explicit `uvicorn.Config` + `uvicorn.Server` instance so the control layer can set `server.should_exit = True` to request graceful exit. Keep loopback-only bind and the existing `--state-dir` argv contract.
4. Add token-authenticated loopback control endpoints (same `X-WORKER-TOKEN`, same `hmac.compare_digest` policy, same DPAPI token load).

### 2.2 Proposed endpoints (exact contract)

| Endpoint | Method | Auth | Request | Response (bounded, non-secret) |
|---|---|---|---|---|
| `/control/drain` | POST | `X-WORKER-TOKEN` | empty body | `200 {"status":"draining","accepted":true,"in_flight":<n>,"ready":false,"state":"draining","version":"1.1.0"}`. Repeated call is idempotent. Wrong token → `401`. |
| `/control/status` | GET | `X-WORKER-TOKEN` | — | `200 {"state":"running|draining|drained|exiting","in_flight":<n>,"admission_open":<bool>,"ready":<bool>,"version":"1.1.0"}`. Body limit 2048 bytes. |
| `/control/exit` | POST | `X-WORKER-TOKEN` | empty body | `200 {"status":"exiting","in_flight":<n>}` only when state is `drained` and `in_flight == 0`; otherwise `409` with fixed code `tasks_in_flight`. Sets `server.should_exit = True`; Uvicorn completes graceful shutdown. |

Admission rule: once `draining`, `POST /tasks` must return `503` with `{"status":"rejected","error_category":"draining"}` **before** any URL parsing, browser launch or queue interaction. `/health/ready` must report `readiness: not_ready` while draining.

### 2.3 State transitions and timeout

1. Helper verifies worker identity via `ProcessRegistry::verify_for_action()`.
2. Helper calls `/control/drain`; `accepted=true` moves the tracked service state to `Draining`.
3. Helper polls `/control/status` at a typed interval (recommended 500 ms, configurable constant) up to **5 minutes** (owner-specified in 3C-5J §4). Each poll re-verifies process identity.
4. `in_flight == 0` and `state == drained` → helper calls `/control/exit`; process exit is confirmed by fresh identity inspection (NotFound) and listener disappearance. Mark worker stopped only then.
5. Deadline expiry, `state` unknown, unreadable response, identity mismatch or listener owner change → `STOP_PENDING`; no exit request, no termination, no retry storm.

### 2.4 Failure behavior

| Condition | Result |
|---|---|
| Task fails/times out internally | Counter decremented; still counts as finished; drain continues. |
| Worker unresponsive during drain | `STOP_PENDING`; retain last known state; do not terminate; re-verify identity before any later Stop. |
| Helper loses contact mid-drain | Worker remains in `draining` with admission closed; focused, safe state. On helper restart there is no persisted drain state (D-10), so a later Stop must re-query `/control/status` and fail closed if state cannot be established. No adoption of tasks. |
| `/control/exit` refused (`409`) | `STOP_PENDING`; keep polling until deadline. |
| Token missing/corrupt in DPAPI | Worker cannot become ready earlier (preflight blocks Start); Stop reports `STOP_PENDING`. |

**[OWNER DECISION]** Approve the control endpoints, exact paths/schema, 5-minute deadline, in-flight tracking rules and worker source change. D-06 explicitly marked worker source change as requiring separate approval.

---

## 3. D-05 — Laravel/PHP graceful shutdown

### 3.1 Options evaluated

| Option | Supported by selected build? | Correct target process? | Active requests finish? | Safe delivery via verified handle? | Risks / API needs | Verdict |
|---|---|---|---|---|---|---|
| **A. Runtime Manager sends Windows console control event** (`GenerateConsoleCtrlEvent(CTRL_C_EVENT` or `CTRL_BREAK_EVENT`) | **[ASSUMPTION]** PHP 8.4 CLI on Windows has a CTRL handler (docs: `sapi_windows_set_ctrl_handler` exists since 7.4), but no evidence that the built-in server drains requests on it. PHP manual only says "Press Ctrl-C to quit"; no drain guarantee. Build not pinned. | **Conditional** — requires delivery to the exact PHP process/group. `CTRL_C_EVENT` to process group 0 can signal the helper too. Current spawn does not use `CREATE_NEW_PROCESS_GROUP`. | **Not proven**; PHP Windows handler runs on a separate thread and, per manual user note, may execute only when a request completes/times out. | **Weak** — helper may have no console (Tauri/GUI launch); `GenerateConsoleCtrlEvent` requires console attachment and correct process group. | Requires `Win32_System_Console` Cargo feature, process-group change at spawn, and proof of handler behavior. Risk of interrupting active requests or signalling helper. | **Not recommended without a tested, approved signal contract.** |
| **B. PHP-side authenticated control endpoint in the Laravel app** | Yes in principle (normal HTTP route + middleware), but **not present**; D-05 option 3 explicitly says "not present". | Yes — same Laravel process/endpoint the probe already verifies. | Yes, if the endpoint first drains using the D-07 activity source and only then requests exit. | Yes — no signal delivery; helper verifies identity and calls loopback endpoint. | New PHP code (route/controller/middleware/flag) and a way for PHP to request its own graceful exit. `sapi_windows_generate_ctrl_event` sends only within the same process group and is likewise unverified; a tiny PHP-side lifecycle component would be a new runtime component. | **Recommended direction**, but requires owner approval and a defined exit mechanism. |
| **C. Replace `artisan serve` with a server that has a documented graceful-stop API** | No approved/packaged alternative exists; changes install layout and service spec. | Yes if re-launched, but new payload. | Unknown. | Would need new launch contract. | Large scope, new dependency/packaging decision. | **Deferred.** |
| **D. Keep Laravel running / manual stop only** | Always safe. | n/a | Yes. | n/a | No automated Stop for Laravel; partial runtime Stop only. | **Fallback** if no mechanism is approved. |

### 3.2 Recommendation and required decision

**[RECOMMENDED]** Option B with an explicit PHP-side drain/exit component, because it is the only option that can observe and drain active Laravel requests (D-07) and does not rely on unverified console-signal delivery to a GUI-launched helper. It must include:

- loopback-only, protected control route authenticated by a non-secret local control token or a Loopback-only protected channel (channel design needs owner approval — **do not reuse the Laravel user session or expose it over IPC**);
- request draining driven by the D-07 activity source;
- 30-second bounded wait (owner-specified in 3C-5J §5);
- observable states `running | draining | drained | exiting | stopped | unknown`;
- process exit only via an approved PHP mechanism; if none is approved, the endpoint reports `drained` and the helper returns `STOP_PENDING` rather than killing PHP.

**[OWNER DECISION]** Choose Option A or B (or fallback D), approve 30-second timeout, approve any `Win32_System_Console` feature/process-group change if A is chosen, and approve the PHP-side component if B is chosen. No signal may be sent until that decision exists.

---

## 4. D-07 — Reliable activity tracking

### 4.1 Options evaluated

| Option | Register / release | Crash & disconnect handling | Stale vs active | Tabs/clients | Reliable enough to authorize Stop? |
|---|---|---|---|---|---|
| **Laravel middleware request counter** | A global middleware increments on request entry and decrements in `terminate()` and on exceptions; store count + request IDs in a bounded registry (file under state dir or a dedicated DB table). | Process crash loses counter → must be treated as **Unknown**, not zero. Client disconnect may not be visible until response/terminate; PHP built-in server is single-threaded by default, so a hung request blocks health too. | Active = registered and not terminated; stale only after explicit recovery by helper with identity verification. | Counts requests, not clients. | **Necessary but insufficient** — counts in-flight work, not open dashboards. |
| **Dashboard session leases** | Frontend registers an opaque `client_id` (per tab/Desktop instance) and heartbeats; explicit `release` on unload/close. | Missed heartbeat → **[OWNER DECISION]** needed to define stale policy; current D-07 forbids automatic expiration without explicit approval. Until then, missed heartbeat = Unknown → block Stop. | Active = lease with fresh heartbeat; stale = lease whose approved expiry has passed; unknown = cannot refresh/query. | One lease per tab/desktop instance; multiple tabs counted separately. | **Necessary for dashboard protection** once stale policy is approved. |
| **Server-side Laravel session table** | Existing DB sessions persist logins, but no activity timestamp is updated per request by default. | Survives process restart, but cannot prove a live client. | Session existence ≠ active client. | Per user/session, not per tab. | **Not sufficient alone.** |
| **Combination: request counter + dashboard leases + worker in-flight** | Union of all three sources; any Unknown ⇒ block. | Crashes produce Unknown, not "no activity". | Explicit states: active / draining / stale / unknown. | Represented separately. | **Yes** — recommended, provided stale-lease policy is approved. |

### 4.2 Proposed activity contract (injectable)

```text
ActivitySnapshot {
  laravel_requests_active: u64,
  laravel_requests_draining: u64,
  dashboard_leases_active: u64,
  worker_in_flight: u64,
  state: "known" | "unknown",
  unknown_sources: [string]   // source IDs only, no client data/tokens
}
```

Rules:

- `state == "unknown"` or any unknown source ⇒ `STOP_BLOCKED` with reason `activity_unknown`.
- Any active request/lease ⇒ `STOP_BLOCKED` with reasons `laravel_requests_active` / `dashboard_sessions_active` / `worker_tasks_active`.
- Only an explicit user-confirmed stop request (D-07) may proceed once all counts are zero and state is known.
- No session is invalidated, expired or dropped to make Stop succeed.
- Desktop close default is Keep Running: no `stop` IPC call is made on window close; Tauri event handlers remain out of scope.

**[OWNER DECISION]** Approve the activity source implementation, heartbeat interval, stale-lease definition and whether a missed heartbeat may ever be treated as stale. Without approval, Stop must remain blocked whenever leases cannot be confirmed.

---

## 5. MariaDB graceful shutdown

| Option | Privileges | Credential storage / exposure | Identity verification | Stop confirmation | Failure behavior | Verdict |
|---|---|---|---|---|---|---|
| **A. Dedicated shutdown account + SQL `SHUTDOWN` over loopback via existing `mysql` crate** | New account with only `SHUTDOWN` (plus minimum connect privilege) on localhost; **not** the USAGE-only probe account. | New DPAPI secret kind (e.g. `db_shutdown`) under `%APPDATA%`; read through `RuntimeSecrets`; never argv/env/config/log. Provisioning via echo-suppressed stdin. | `ProcessRegistry::verify_for_action(MariaDbServer)` immediately before connect; loopback host + allocated port; expected server identity check as in `DbProbeSecret`. | Re-inspect identity (NotFound), listener absent, connect attempt fails; mark stopped only then. | Bounded timeout; `STOP_PENDING`; leave process running; no force. | **Recommended**, pending account/grant/secret-kind approval. |
| **B. `mysqladmin shutdown` / `mariadb-admin` with `--defaults-extra-file`** | Same SHUTDOWN privilege. | Password would be in a config file — violates the established "no password in config/argv/env" rule. | Could still verify identity, but credential path is unsafe. | Same. | Same. | **Rejected.** |
| **C. Reuse probe account** | USAGE only — insufficient. | Existing DPAPI probe secret. | N/A | N/A | Always fail. | **Rejected** (verified `verify_grants`). |
| **D. Windows service stop / XAMPP control** | Requires service install or XAMPP modification. | N/A | N/A | N/A | Outside scope; excluded. | **Rejected.** |

Required Runtime Manager changes for Option A: a new `SecretKind`, a `ProtectedDbSecrets`-analog provider for the shutdown credential, provisioning CLI support, a `DbShutdown` transport using the already-cached `mysql` crate, and a shutdown-step interface in the Stop coordinator. No new Cargo dependency is needed; no password is ever passed as an argument.

**[OWNER DECISION]** Approve creation/grant of the dedicated shutdown account, its password provisioning flow and the new secret kind. No account or privilege may be created by this project without that approval.

---

## 6. Cross-service Stop state machine (proposed)

### 6.1 Preconditions (all must pass)

1. `stop` IPC request authenticated under APPLYRM2 (token → session → replay → frame bound unchanged).
2. Atomic operation guard acquired; no Start in progress.
3. `ActivitySnapshot.state == known`, all counts zero.
4. No live quarantined child that cannot be accounted for.
5. All three managed identities verified fresh; registry records exist (no adoption by PID).

### 6.2 Order and transitions

```text
Ready | Degraded -> Stopping
Stopping -> [ WorkerDraining ] -> [ WorkerStopped ]
          -> [ LaravelDraining ] -> [ LaravelStopped ]
          -> [ MariaDbStopping ] -> [ MariaDbStopped ]
          -> Stopped
```

- Reverse dependency order: **Worker → Laravel → MariaDB**.
- Each transition requires the previous service to be confirmed stopped; an uncertain state blocks the next step.
- Partial stop: keep lifecycle in `Stopping` (current machine's only non-terminal option) and expose per-service states with overall `STOP_PENDING`. **[OWNER DECISION]** whether to extend `lifecycle.rs` so `Stopping -> Degraded` / `Stopping -> Failed` is allowed for honest partial classification and later explicit retry.
- Identity uncertainty at any step ⇒ `STOP_PENDING`; never `STOP_OK`.
- No automatic retry, no termination, no queue job access.

### 6.3 Results

| Result | Meaning |
|---|---|
| `STOP_OK` | All three services confirmed stopped; no live quarantine; lifecycle `Stopped`. |
| `STOP_BLOCKED` | Preconditions failed (activity, quarantine, auth state, no registry identity). Nothing stopped. |
| `STOP_PENDING` | One or more steps did not complete within bound or state became uncertain; earlier services may be stopped. Never full success. |
| `STOP_FAILED` | Stop operation itself could not start (e.g. guard conflict, required interface unavailable). |
| `STOP_CANCELLED` | Cooperative cancellation / client disconnect observed; preserve accurate per-service state. |

Per-service records: `not_started | draining | stopping | stopped | pending | blocked`, with fixed reason codes. Secret-free logging only (reuse `logging::log` / `redact`).

### 6.4 Concurrency

- Replace the single `StartGuard` concept with one `LifecycleOperationGuard` (`Idle | Starting | Stopping`) or keep `StartGuard` plus a new `StopGuard` and a shared lifecycle mutex; either way, `start` while `Stopping` and `stop` while `Starting` must be rejected safely (`START_BLOCKED` / `STOP_BLOCKED`, reason `operation_in_progress`).
- The canonical `HelperOrchestrator` remains the only lifecycle owner; no second state machine.
- APPLYRM2 command names and field set stay unchanged; no protocol version bump. Response `data` must stay under 4096 bytes.

### 6.5 Quarantine, Job Object and helper restart

- Add `QuarantineRegistry::has_live_any()` (new read-only query) so Stop can block when a live unmanaged child exists and cannot be accounted for. Never terminate or adopt it.
- Keep `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` unset; never close a handle in a way that terminates a child. Helper exit/crash does not terminate children.
- On helper restart, in-memory registry/quarantine/activity state is empty; Stop must fail closed (`STOP_BLOCKED`/`STOP_PENDING`) until identities and activity are re-established. No PID-only action.

---

## 7. Decision matrix and owner approvals

| ID | Recommended option | Advantages | Risks | Required changes | New deps/features | Scope estimate | Approval required |
|---|---|---|---|---|---|---|---|
| D-06 | Token-authenticated `/control/drain`, `/control/status`, `/control/exit`; 5 min bound | Proves admission closure + in-flight; no forced kill | Worker source change; interrupted drain leaves stale state | Worker state machine, counter, `uvicorn.Server` refactor, 3 endpoints; Runtime Manager drain adapter | None | Medium | **Yes** |
| D-05 | PHP-side drain/control component (Option B), 30 s bound | Observable active requests; no unverified console signal | New PHP runtime component; exit mechanism still to define | Laravel route/middleware/flag, activity integration, helper shutdown adapter | None if no console event; `Win32_System_Console` if Option A chosen | Medium–Large | **Yes** |
| D-07 | Request counter + dashboard leases + worker in-flight; unknown ⇒ block | Only combination that can authorize Stop safely | Needs frontend lease client and stale policy | Laravel middleware/table, frontend heartbeat/release, Rust activity provider, DB migration possibly | None | Medium–Large | **Yes** (stale policy especially) |
| MariaDB | Dedicated SHUTDOWN account + DPAPI secret + SQL `SHUTDOWN` | Least privilege; no password in argv/env/config | New account/grant/secret kind | Provisioning, `SecretKind`, provider, shutdown transport, confirmation logic | None (`mysql` already present) | Medium | **Yes** |
| State machine | Either keep `Stopping` for partial or extend `Stopping -> Degraded/Failed` | Honest partial-stop reporting | Schema/behavior change if extended | `lifecycle.rs` transition table | None | Small | **Yes** if extended |
| Concurrency | One shared operation guard | Prevents Start/Stop races | Replaces/extends existing guard | `server.rs`, focused tests | None | Small | No new protocol decision, but confirm `start`/`stop` reuse |

**Recommendation is not approval.** Stage 3C-5J must not begin until each **[OWNER DECISION]** above is explicitly granted.

---

## 8. Unresolved questions

1. Which PHP 8.4.x build will be packaged, and has its Windows CTRL handler been empirically verified to drain the built-in server? (No process may be launched in this stage.)
2. Can `uvicorn.Server.should_exit` be reached reliably from a FastAPI endpoint in the chosen 0.30.6 build without a second listener thread?
3. What is the approved stale-lease definition for dashboard sessions, given D-07 forbids automatic expiration without approval?
4. What exact SQL privilege set and host pattern will the MariaDB shutdown account use, and who provisions it?
5. Will partial stop be represented by remaining in `Stopping` or by extending the lifecycle transition table?
6. Is a DB migration acceptable for request/activity tracking, or must activity state live only in the local state directory?

---

## 9. Scope compliance

Read-only: no source, test, Cargo feature, endpoint, middleware, account, secret, database, queue, Windows setting, Git config, `.gitignore` or POC file was modified. No process was launched, signalled or terminated. No MariaDB privilege was granted. No Stage 3C-5J implementation was started.

**Stop point:** design report produced. Await explicit owner decisions on the items in §7 before any implementation.
