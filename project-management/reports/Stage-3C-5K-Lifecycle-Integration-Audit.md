# Stage 3C-5K — Runtime Manager Lifecycle Integration Audit

**Status: READ-ONLY AUDIT — no source, test, configuration or process change**
**Date:** 2026-11-20
**Scope:** combined Start/Stop lifecycle delivered by 3C-5H, 3C-5I, 3C-5I-R1, 3C-5J and 3C-5J-R1.

**Legend:** **[VERIFIED]** = read from current source; **[ASSUMPTION]** = not verified; **[UNTESTED]** = implemented but not exercised against real services.

---

## 1. Full lifecycle consistency

### 1.1 Start path — verified

`server.rs:429 start_response()` acquires `OperationGuard::Starting` (`server.rs:631`), evaluates a **fresh** preflight (`runtime_preflight::evaluate_preflight`, `server.rs:640-645`) and calls `run_start_lifecycle()` (`start_lifecycle.rs:~610`).

Order is fixed by `STARTUP_ROLE_ORDER` (`startup_plan.rs:89-93`) and asserted by test `services_start_in_mariadb_laravel_worker_order`:

1. MariaDB — `start_lifecycle.rs` stage 0: launch via `SystemProcessLauncher`, live identity capture, Job Object assignment, `ProcessRegistry::register`/`verify`, readiness via existing `HelperHealthProbe` DB probe.
2. Laravel — stage 1: same sequence; only after MariaDB readiness and a fresh dependency identity recheck.
3. Python Worker — stage 2: same sequence; only after Laravel readiness.

Ports come from the one canonical plan (`orchestrator.progress()`), specs from `service_specs_from_ports_with_control_hash()` (`service_spec.rs`). A service is set `Running` only after `advance_startup()` succeeds (`start_lifecycle.rs` readiness loop). `status_snapshot()` (`orchestration.rs:340`) requires lifecycle `Ready` **and** all progress entries `Ready` **and** all readiness-report entries ready, so a port reservation alone never produces `ready:true`.

Partial Start: a failed later stage transitions to `Degraded`/`Failed`, retains earlier `Running` records, does not stop them, and returns `START_PARTIAL` (`server.rs` outcome mapping). Quarantine records are appended to the result and forbid full success.

### 1.2 Stop path — verified

`server.rs:425 stop_response()` acquires `OperationGuard::Stopping`, requires ports + control/Worker tokens + shutdown config, builds `HttpControlClient` (`control_client.rs`) and calls `run_stop_lifecycle()` (`stop_lifecycle.rs:~300`).

Sequence (`stop_lifecycle.rs:373-540`):

1. Preconditions: no live quarantine (`quarantine.has_live_any()`), activity snapshot clear, all three identities verified fresh.
2. Worker: `drain()` → bounded status polling (5 min) → `request_exit()` only at `drained` → `wait_for_exit()` via `ProcessRegistry`.
3. Laravel: `enter_drain()` → bounded polling (30 s) → `request_exit()` → `wait_for_exit()`.
4. MariaDB: isolation check → `MysqlShutdownTransport::shutdown()` (fixed `SHUTDOWN` SQL) → `wait_for_exit()`.

`Stopping → Degraded` is explicitly allowed (`lifecycle.rs:~96`) and used by `finish_incomplete()` (`stop_lifecycle.rs:283-294`). `STOP_OK` requires `all_stopped()` (`stop_lifecycle.rs:147`) and lifecycle `Stopped`.

### 1.3 Finding: reported state vs evidence

**[VERIFIED]** Identity and readiness evidence are fresh and independent for Start; Stop re-verifies identity before every step and after every exit request. No path reports a service Running/Stopped without that evidence. **No finding.**

---

## 2. Start/Stop concurrency — verified

- One `OperationGuard` (`operation_guard.rs`) with atomic `compare_exchange`; `start` acquires `Starting`, `stop` acquires `Stopping`; duplicates/cross-conflicts are rejected (`server.rs:631`, `server.rs:724`; server tests `concurrent_start_requests_are_guarded_at_dispatch`, `shared_guard_rejects_start_while_stop_is_running`).
- Release is operation-scoped (`OperationGuard::release` uses `compare_exchange`), so a stale release cannot clear another operation.
- Start child handles are moved out of the outcome into `managed_children` before the response is delivered (`server.rs:689-696`), and assignment-failure children are moved into quarantine (`start_lifecycle.rs:889-950`). An IPC disconnect after that cannot lose handles.
- Helper singleton (`win::acquire_singleton`) unchanged; second helper exits with `singleton_already_running` (IPC test `singleton_helper_protection_rejects_second_instance`). **No finding.**

---

## 3. Process ownership and safety — verified

- One unnamed helper-owned Job Object; `JobConfiguration::helper_owned()` sets `limit_flags = 0`; `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` is referenced only by a negative assertion (`job_object.rs`). No kill-on-helper-exit.
- Assignment happens immediately after spawn and **before** identity registration (`start_lifecycle.rs:~880-980`); failure quarantines the exact child handle.
- `ProcessRegistry::verify_for_action()` compares PID + canonical executable path + start FILETIME + exact command hash + loopback listener owner (`identity.rs`, `process_registry.rs`). PID alone is never proof.
- Quarantine retains `Child` handles for the helper lifetime, has no termination/adoption API, and exposes only service/state/code in diagnostics (`quarantine.rs`). PID reuse is handled by start-time comparison when known; identity-unknown records fail closed (`quarantine.rs:118-166`).
- Helper restart loses in-memory ownership; no persisted PID is trusted (D-10). Stop then fails closed because registry verification is not verified. **No finding.**

---

## 4. Worker integration — verified

- `worker/main.py:234-248`: `run_task` checks state, rejects with `503 draining`, increments `_IN_FLIGHT`, and decrements in `finally` for every outcome. No path can leave the counter negative; all early returns in `_execute_task` are inside the wrapped call.
- `control_drain` is idempotent and moves to `drained` when `_IN_FLIGHT == 0` (`main.py:205-216`).
- `control_exit` requires `drained` **and** `in_flight == 0`, else `409` (`main.py:219-230`).
- `launcher.py:57-62` uses programmatic `uvicorn.Server`; `should_exit` is set from a `BackgroundTasks` callback after the response is sent (`main.py:103-107`).
- `stop_lifecycle.rs:392-453` polls status and calls `request_exit()` only on `drained`, then verifies actual exit through the identity gate. **No finding.**

**Low — repeated exit misclassification:** a second `/control/exit` after `exit_requested` returns `409`; the coordinator maps any error to `worker_exit_request_failed` → `STOP_PENDING`. Safe, but a retry after a successful exit request is reported as a failure rather than idempotent success.

---

## 5. Laravel integration — verified

- `TrackRuntimeActivity` counts ordinary requests and releases them in `terminate()` **and** `__destruct()` (`app/Http/Middleware/TrackRuntimeActivity.php`); control and health routes are excluded.
- Stale dashboard leases are never removed; `RuntimeActivity::snapshot()` maps any expired lease to `state=unknown`, which blocks Stop (`app/Support/RuntimeActivity.php:139-158`). No user session is invalidated.
- Control credential: plaintext held only in helper memory; Laravel stores only SHA-256 digest via `config('runtime.control_hash')`; child receives only the digest as `APPLYMATE_RUNTIME_CONTROL_HASH` (`service_spec.rs`). Never in argv/response/logs.
- Drain rejects ordinary requests with `503 runtime_draining` (`TrackRuntimeActivity::handle`).
- `PhpSelfExit::schedule()` runs only after `exit_requested`; the CTRL_BREAK event is scheduled in a shutdown function after buffer flush, never in the response path (`app/Support/PhpSelfExit.php`).
- `process_creation_flags(ServiceKind::Laravel) == CREATE_NEW_PROCESS_GROUP (512)` places PHP in its own group (`start_lifecycle.rs`, test `only_laravel_child_uses_its_own_process_group`).
- Helper verifies PHP exit via `ProcessRegistry` (`stop_lifecycle.rs:490-508`). **No finding on the implemented mechanism.**

### Finding 5.1 — High: no producer for dashboard session leases

**[VERIFIED]** The authenticated lease endpoints exist (`routes/api.php`, `RuntimeControlController::registerSession/heartbeatSession/releaseSession`), but no Browser Dashboard or Desktop client in `resources/js` / `frontend/src` calls them. Searches for `session/register`, `session/heartbeat`, `client_id` in frontend sources return no matches. Consequently `dashboard_leases` is structurally `0` in production even with open dashboard tabs, so the D-07 source of truth is incomplete and Stop may be authorized while the Browser Dashboard is active. Prior reports explicitly deferred the frontend lease client; the audit records this as a genuine integration gap, not a new architecture demand.

---

## 6. MariaDB integration — verified, with blocking wiring defect

- `db_probe.rs:305-334` still requires exactly `GRANT USAGE ON *.*`; shutdown uses a **distinct** `db_shutdown` DPAPI kind (`protected_secret.rs:65-91`) and username policy rejects `applymate_probe`/admin names (`db_shutdown.rs`).
- `account_statements()` emits only `CREATE USER IF NOT EXISTS` and `GRANT SHUTDOWN ON *.*` (`db_shutdown.rs`); test `shutdown_account_is_least_privilege_and_validated` passes.
- `SystemIsolationVerifier` rejects `\xampp\` paths, port 3306 and unconfigured identities (`db_shutdown.rs:90-115`); tests pass.
- `MysqlShutdownTransport` verifies `SELECT VERSION()` equals expected identity before fixed `SHUTDOWN` SQL (`db_shutdown.rs`).
- Credentials are absent from `Debug`, logs and IPC (`db_shutdown.rs:41-60`).

### Finding 6.1 — High: shutdown identity/username never wired into production config

**[VERIFIED]** `server.rs:130-138` builds `DbShutdownConfig` with `expected_server_identity: "unconfigured".to_string()` (and hardcoded `applymate_shutdown`). `provision_db_shutdown()` (`provisioning.rs`) validates `--server-identity` but never persists it anywhere. `SystemIsolationVerifier::verify()` returns `UnconfiguredIdentity` for that value (`db_shutdown.rs:108-111`), so `stop_lifecycle.rs:516-522` fails with `mariadb_isolation_failed` **before** any SQL is attempted. Therefore the MariaDB shutdown step can never reach successful `SHUTDOWN` in the current production wiring. This is a lifecycle-correctness blocker (not a security vulnerability): Stop degrades to `STOP_PENDING` after Worker/Laravel are already stopped.

### Finding 6.2 — Medium: no production account-provisioning executor

**[VERIFIED]** `IsolatedAccountProvisioner` (`db_shutdown.rs`) is gated on isolation verification but no production `ShutdownSqlExecutor` implementation is wired to any CLI path. `provision-db-shutdown` stores only the DPAPI password. Without an executor, the required account/grant cannot be created from the delivered code, so even after finding 6.1 is fixed the shutdown credential may lack `SHUTDOWN` privilege. Mock tests cover the logic only.

---

## 7. Protocol and diagnostics — verified

- `protocol.rs` still uses `APPLYRM2` with 4096-byte bound; token → session → replay order unchanged (`server.rs:280-360`). No protocol version change, no new command, no new field.
- Start/Stop responses are structured (`StartOutcome::to_json`, `StopOutcome::to_json`) and bounded.
- `STOP_OK` requires `all_stopped()`; `StartOutcome` full success requires quarantine empty.
- Quarantine snapshots expose only service/state/code; Stop reasons are fixed codes. No PID/path/token in IPC or logs (`logging::redact`, `lifecycle_log_fields`).
- Preflight pagination/snapshot modules were not modified; existing 48 `runtime_preflight` tests remain valid.

**No finding**, with the caveat that Finding 5.1 means the activity "known" value is not a reliable representation of real dashboard usage.

---

## 8. Test evidence and coverage gaps

**Targeted tests executed in this audit (read-only/mock-based):**
- `cargo test --offline --lib server::` → 11 passed
- `cargo test --offline --lib stop_lifecycle::` → 4 passed
- `cargo test --offline --lib db_shutdown::` → 5 passed
- `vendor\bin\phpunit --filter RuntimeControlExitTest` → OK (4 tests, 10 assertions)

No unrelated historical suite was re-run. No service was launched, signalled or terminated.

**Missing integration cases (not executed by design):**
- Real PHP `sapi_windows_generate_ctrl_event` delivery and built-in-server reaction.
- Real Uvicorn `should_exit` after a FastAPI `BackgroundTasks` callback.
- Real MariaDB `SHUTDOWN` with the dedicated account.
- Real `CREATE_NEW_PROCESS_GROUP` effect on the spawned PHP process.
- End-to-end dashboard lease registration from a browser client.
- A Stop that discovers a new lease after the initial activity gate (Finding 3.1 below).

### Finding 3.1 — High: activity is sampled once per Stop

**[VERIFIED]** `run_stop_lifecycle()` calls `activity.observe()` once before entering `Stopping` (`stop_lifecycle.rs:337-360`) and never rechecks. Lease routes are excluded from the drain middleware (`TrackRuntimeActivity.php`), so a lease can be registered after the gate and before MariaDB shutdown; Stop still returns `STOP_OK`. The approved requirement says any Unknown/stale source must block Stop or return `STOP_PENDING` as appropriate, and shutdown must not proceed while sessions remain. This is a correctness gap even with a working frontend lease client.

---

## 9. Findings summary

| ID | Severity | Finding | Status |
|---|---|---|---|
| 6.1 | **High** | MariaDB shutdown identity hardcoded `"unconfigured"`; provisioning identity not persisted → isolation check always rejects → MariaDB step unreachable | Confirmed by source |
| 5.1 | **High** | No frontend/desktop producer for dashboard session leases → Stop may be authorized with active dashboard | Confirmed by source search |
| 3.1 | **High** | Activity snapshot taken once; new activity during Stop is not rechecked | Confirmed by source |
| 6.2 | Medium | No production shutdown-account provisioning executor wired to CLI | Confirmed by source |
| 4.1 | Low | Repeated Worker exit request (409) reported as failure instead of idempotent success | Confirmed by source |
| A.1 | Low | `RuntimeActivity::readLocked()` failure omits handle key; unwritable storage would cause a TypeError rather than a clean Unknown | Confirmed by source |
| L.1 | Low | PHP self-exit event delivery and Uvicorn exit path are untested against real runtimes | Untested, documented |

**Critical findings: none.** No forced termination, data-loss path, secret exposure, PID-only ownership action or protocol/authentication regression was found.

---

## 10. Genuine blockers

1. **MariaDB shutdown cannot complete** until `DbShutdownConfig.expected_server_identity` is sourced from provisioned metadata (and the username is matched) rather than hardcoded `"unconfigured"`, and a production provisioning executor is available. This is a real functional blocker for `STOP_OK`.
2. **D-07 is not fully integrated** until a client registers/heartbeats/releases dashboard leases and Stop rechecks activity before each shutdown step. Without this, `STOP_OK` can coexist with an active Browser Dashboard.

These are reported, not fixed, per audit scope.

---

## 11. Scope compliance

No source, test, Cargo, database, queue, secret, `.env`, `.qodo`, Windows, Git or POC file was modified. No process was launched, signalled or terminated. Only targeted mock-based tests were executed. Git: staged 0, tracked modified 14, untracked 38,882; 0 `*applymate*` processes.

**Stop point:** audit complete. Awaiting owner approval before any correction stage.

---

## Corrections applied — see `Stage-3C-5K-R1-Lifecycle-Corrections.md`

All three High findings, the Medium finding and both actionable Low findings were corrected in Stage 3C-5K-R1. The finding descriptions above are retained as the original audit record; the correction report documents the fixes, files and test results. No audit finding was reclassified as invalid.
