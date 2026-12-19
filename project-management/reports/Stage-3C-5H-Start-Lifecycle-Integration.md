# Stage 3C-5H — Runtime Manager Start Lifecycle Integration

**Date:** 2026-11-20
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Start orchestration only. Read-only audit work from W-03, all POC directories, documentation, Git configuration and Windows settings were untouched.
**Runtime execution:** none. No MariaDB, PHP, Python, uvicorn, browser or helper service was launched by this stage (the IPC integration test launches the existing test helper binary only, with an invalid install root, so every Start request is blocked before any service launch).

---

## 1. Actual implementation files

| File | Change |
|---|---|
| `runtime-manager/src/start_lifecycle.rs` | **New.** Start coordinator, injectable launch/identity/eligibility/cancellation seams, bounded timing, structured secret-free result and 14 focused unit tests. |
| `runtime-manager/src/service_spec.rs` | Added `service_specs_from_ports()`; `build_service_specs()` now delegates to it. No new spec abstraction — the same validated `ServiceSpec` / `ServiceSpecs` types are used. |
| `runtime-manager/src/orchestration.rs` | Added one explicit production transition entry point, `Orchestrator::transition_for_lifecycle()`, used only by the Start coordinator. No new state machine or duplicate lifecycle owner. |
| `runtime-manager/src/lib.rs` | Registered the new module (`pub mod start_lifecycle;`). |
| `runtime-manager/src/server.rs` | Shared `ProcessRegistry` between readiness and Start; added atomic `StartGuard`, production launcher, helper-owned child-handle store; wired authenticated IPC `start` to the coordinator; `stop` still returns `NOT_IMPLEMENTED`. Updated/added server unit tests. |
| `runtime-manager/tests/ipc.rs` | Updated the one directly affected regression test: `start` now returns `START_BLOCKED` without a valid install root; `stop` stays `NOT_IMPLEMENTED`; no state/process side effects. No protocol/security test was weakened. |
| `project-management/reports/Stage-3C-5H-Start-Lifecycle-Integration.md` | This report. |

No Cargo dependency, feature, `Cargo.toml`, `.env`, `.qodo`, database, queue job, secret, runtime-state, Windows setting, Git config or `.gitignore` change was made.

---

## 2. Startup sequence and dependency rules

The approved contract already exists as `STARTUP_ROLE_ORDER` in `src/startup_plan.rs`:

1. **MariaDB** (`ServiceRole::MariaDb` → registry role `MariaDbServer`)
2. **Laravel** (`ServiceRole::Laravel` → registry role `LaravelListener`)
3. **Python Worker** (`ServiceRole::PythonWorker` → registry role `PythonWorker`)

Mapping to the stage's named order is exact: `MariaDB → Laravel → Worker`. No new order was invented.

Services are launched **strictly sequentially** by `run_start_lifecycle()`. For each service the coordinator:

1. checks the cooperative cancellation seam,
2. checks fresh preflight eligibility,
3. re-verifies the previously started service's identity (dependency loss guard),
4. advances the canonical orchestrator from the previous `DatabaseReady` / `LaravelHealthy` stage into the next `*Starting` stage,
5. launches the service through the injectable launcher,
6. registers and freshly verifies the process identity,
7. polls readiness with bounded deadline and attempt cap.

A dependent service is never launched unless its dependency's readiness probe succeeded **and** its identity still verifies at the pre-launch recheck. Verified by tests `services_start_in_mariadb_laravel_worker_order`, `laravel_cannot_start_when_mariadb_readiness_fails`, `worker_cannot_start_when_laravel_readiness_fails`, `dependency_loss_during_startup_stops_the_sequence`.

The canonical lifecycle owner remains `HelperOrchestrator`. Its state path is:

`Stopped/Failed/Degraded → Starting → MariaDbStarting → DatabaseReady → LaravelStarting → LaravelHealthy → WorkerStarting → Ready`

with `Failed` / `Degraded` used for partial starts. Read-only `status` still takes a snapshot through the one orchestrator; no second state machine was added.

---

## 3. Preflight gate

- IPC `start` calls `runtime_preflight::evaluate_preflight()` **fresh** on every request. An existing snapshot ID is never used as launch authorization; the existing `preflight` snapshot store remains diagnostics-only and was not modified.
- Eligibility uses the canonical `RuntimePreflight::service_eligible()` / `blocked_services()`. A required item with `Missing`, `VersionMismatch` or `Unknown` blocks only the services named in its `depends_on` set. `NotApplicable` and optional failures are non-blocking.
- If the install layout or preflight cannot be evaluated at all, all three services are recorded as `blocked` with code `preflight_unavailable` and `START_BLOCKED` is returned **before** any plan or process is created.
- The IPC response reports the exact service and the failing **component IDs** (e.g. `php.executable`, `worker.protected_token`). No expected/detected values, credentials, secrets or environment contents are returned.
- No dependency is installed, repaired or provisioned by Start.

`StartEligibility` is an injectable trait; the real implementation is `RuntimePreflight`. A separate test proves an empty/all-optional report leaves all three services eligible and that an empty report's `failed_checks` is empty.

---

## 4. Process launch and identity safety

- `SystemProcessLauncher` builds `std::process::Command::new(spec.executable)` with `current_dir(spec.working_directory)` and `args(spec.arguments)`. There is **no shell**, no string command line, no wildcard/PATH lookup, and no added environment entry.
- Executable and working directory are absolute and derived from the validated `InstallLayout` / `ServiceSpec`; `service_specs_from_ports()` revalidates all three specs against the layout and the allocator-owned plan ports.
- Immediately after `spawn()`, the helper calls the existing `inspect_process(pid)` and captures the **live** executable path, start FILETIME, exact UTF-16 command-line hash and parent PID. A path mismatch or failed inspection fails closed with `identity_capture_failed`.
- A `ProcessIdentity` is built with the existing `ProcessIdentity::new()` (schema v3) and registered in the existing `ProcessRegistry`. Registration rejects duplicates/conflicts and never silently replaces a record.
- Before readiness, `ProcessRegistry::verify_for_action()` performs a fresh inspection and loopback listener-ownership check. PID alone is never accepted; executable path, start time, command hash, role, port and listener owner must all match. Any uncertainty fails closed.
- Each launched service's identity is re-verified before the next service is launched (dependency-loss guard).
- Child handles are retained in memory by the helper. Dropping a handle never terminates a child; no process is killed, adopted or terminated anywhere in this stage.

**D-04 note:** Job Object containment is **not** implemented. The approved decision package requires explicit owner approval for the `Win32_System_JobObjects` Cargo feature and containment policy, and this stage explicitly prohibits new dependencies/features. The implementation therefore follows handle ownership plus exact identity re-inspection only. This is a documented deferred item, not a silent design change.

---

## 5. Service-specific readiness checks

Readiness is supplied only by the existing `StartupReadiness` adapter (`RegistryReadiness`) and the existing `HelperHealthProbe`; this stage did not modify any probe module.

| Service | Identity requirement | Health requirement (existing probe) |
|---|---|---|
| MariaDB | `MariaDbServer` identity, loopback listener on the allocated port owned by that exact PID | `DbHealthProbe` using `ProtectedDbSecrets`, least-privilege probe account, loopback config, grant verification. No account/database is created, altered or granted during Start. |
| Laravel | `LaravelListener` identity, loopback HTTP endpoint on the allocated port | `LaravelHealthProbe` calls `/api/v1/health` and validates the SPA build manifest and required assets. An open port alone is never readiness. |
| Python Worker | `PythonWorker` identity, loopback endpoint on the allocated port | `WorkerHealthProbe` calls `/health/ready` with the protected `X-WORKER-TOKEN` from `ProtectedWorkerSecrets`. The token is never returned in logs or IPC. |

Polling uses typed `StartTiming` constants: default timeout 12,000 ms, retry 250 ms, at most 48 attempts, identity settle 50 ms. `StartTiming::validate()` rejects zero/unbounded configuration before any launch. Both the wall-clock deadline and the attempt cap are enforced; tests use a 30 ms / 1 ms / 3-attempt configuration and prove termination in under 5 seconds.

---

## 6. Failure and partial-start behavior

| Case | Result |
|---|---|
| Preflight rejection | `START_BLOCKED`; exact failing service/component IDs; no plan/process for blocked services; unrelated eligible services may still start. |
| All services blocked | `START_BLOCKED` with no plan created and no lifecycle change. |
| Invalid install layout / preflight unavailable | `START_BLOCKED` with `preflight_unavailable`; no process launched. |
| Executable missing after preflight | `executable_missing`, service `launch_failed`, no dependent launched. |
| Process creation failure | `process_creation_failed`; earlier running services retained; `START_PARTIAL` / `Degraded`. |
| Immediate process exit / stale identity | Fresh verification returns `Stale` → `identity_verification_failed`; no dependent launched. |
| PID/path/start-time mismatch | `Mismatched` → `identity_verification_failed`; fail closed. |
| Duplicate/conflict registration | `duplicate_identity` / `identity_conflict`; fail closed. |
| Readiness timeout | `readiness_timeout` after bounded attempts; no dependent launched. |
| Dependency loss during startup | `dependency_unavailable` at the pre-launch recheck; sequence stops; earlier services stay accurate. |
| IPC client disconnect | Cooperative `StartCancellation` seam checked before each service and each readiness retry; cancellation records `cancelled` / `client_disconnected` and preserves earlier `Running` services with `Degraded`. The current pipe worker uses `NeverCancelled`; existing bounded write/flush already handles a disconnected client without stalling. |
| Duplicate Start | Atomic `StartGuard` (`compare_exchange`) returns `START_IN_PROGRESS`; no duplicate launch. |
| Second helper | Existing `win::acquire_singleton` blocks it with `singleton_already_running` / `SINGLETON_CONFLICT` behavior; no kill/adopt/replace. Verified by a new non-destructive test and the existing IPC singleton test. |
| Launch finished | `START_OK` only when all three services are Running; otherwise `START_PARTIAL`. No silent overall success. |

Services that started before a later failure are **not** stopped. There is no automatic retry loop, no forced termination, and no Stop/restart behavior. Queue jobs are never read, consumed, retried, deleted or altered.

---

## 7. Concurrency protection

- `StartGuard` is an `AtomicBool` with `try_acquire()` / `release()`, shared by all IPC worker threads through `Arc`. It is acquired before any preflight or plan work and released after the outcome is built.
- Concurrent Start requests are rejected with `START_IN_PROGRESS`; test `duplicate_concurrent_start_requests_are_rejected` proves exactly one of eight simultaneous acquisitions succeeds, and a server test proves dispatch-level rejection.
- The canonical `orchestrator` mutex is held only for the bounded coordinator call, so read-only status snapshots cannot observe a partially mutated lifecycle.
- Helper ownership conflict remains the existing per-install named mutex; no change was needed and none was made.

---

## 8. IPC compatibility

- No protocol schema version change, no new command, and no new request field. The existing allowlisted `start` command is used with the existing `token`, `session`, `command`, `nonce`, `O:`, `L:`, `P:` fields.
- Authentication order (token → session → replay), 4096-byte frame limit, session binding and all error codes are unchanged. `MAX_MESSAGE_BYTES` remains 4096.
- `start` now returns a structured, secret-free JSON body (`status`, `lifecycle`, `running`, per-service `service`/`role`/`port`/`state`/`code`/`failed_checks`). It contains no PID, executable path, command hash, token, password, connection string or environment value. `stop` is unchanged (`NOT_IMPLEMENTED`).
- Explicit D-08 extension (`A:` service-selection field) was **not** added: no owner approval exists and the stage did not require it. All three services always start in the approved order.

Regression evidence: all 30 `tests/ipc.rs` tests pass, including APPLYRM1 rejection, missing/invalid/stale session, replay detection, oversized frames, token/session log redaction, singleton conflict and client-disconnect recovery.

---

## 9. Focused test commands and exact results

Build environment: VS 2026 Build Tools MSVC `vcvars64.bat` was sourced only to provide `link.exe`/`LIB` for the test binaries. No toolchain or dependency was installed. `--offline` was used throughout.

```text
cmd /c "vcvars64.bat && cd /d ...\runtime-manager && cargo test --offline --lib start_lifecycle"
  -> 14 passed; 0 failed

cargo test --offline --lib server::
  -> 10 passed; 0 failed

cargo test --offline --lib protocol::
  -> (pass; included in full run below)

cargo test --offline --lib orchestration::
  -> 16 passed; 0 failed

cargo test --offline --test ipc
  -> 30 passed; 0 failed

cargo test --offline
  -> lib 344 passed
  -> main 1 passed
  -> identity 15 passed
  -> install_layout 19 passed
  -> ipc 30 passed
  -> mariadb_config 11 passed
  -> php_config 13 passed
  -> protected_secret_e2e 1 passed
  -> python_config 17 passed
  -> runtime_preflight 48 passed
  -> doc-tests 0
  -> TOTAL 499 passed; 0 failed

cargo check --offline --tests
  -> Finished, no warnings/errors
```

New tests cover every item in the stage's test list: order (1), MariaDB readiness failure blocks Laravel (2), Laravel readiness failure blocks Worker (3), required preflight block (4), optional non-blocking (5), process creation failure (6), immediate exit (7), PID/path/start-time mismatch (8), bounded timeout (9), dependency loss (10), duplicate concurrent Start (11), helper ownership conflict (12), partial-state accuracy (13), IPC disconnect/cancellation seam (14), secret-free logging (15), and APPLYRM2 compatibility/security regression (16 — existing protocol/IPC suites, all passing).

**No real service was spawned in any test.** All launch, identity, eligibility and readiness behavior uses mocks.

---

## 10. Git and system state

| | Staged | Modified (tracked) | Untracked |
|---|---|---|---|
| Before | 0 | 13 | 38,863 |
| After | 0 | 13 | 38,865 (+2 = `src/start_lifecycle.rs` and this report) |

The 13 tracked modifications are the pre-existing out-of-scope set; all edited Runtime Manager files are themselves untracked, so tracked diff is byte-for-byte unchanged. Nothing was staged, committed, pushed, reset, stashed or discarded. No `*applymate*` processes existed before or after. No W-03 audit, POC directory, documentation artifact, `.gitignore`, Git config, registry, group policy or environment variable was changed.

---

## 11. Known limitations, implemented vs tested vs not tested

**Implemented and tested (mock-driven):**
- Sequential MariaDB → Laravel → Worker orchestration, preflight gate, identity registration/verification, dependency recheck, bounded readiness, partial/failure/blocked/cancelled outcomes, duplicate guard, secret-free logging and JSON, helper conflict.
- IPC `start` dispatch fail-closed behavior with no install payload.

**Implemented but not exercised against real services (by design):**
- `SystemProcessLauncher` using `std::process::Command`, live identity capture through `inspect_process`, and the real `HelperHealthProbe` readiness chain. No runtime payload exists on this development machine, and runtime execution is prohibited in this stage.
- Production wiring of `NeverCancelled`; the current named-pipe worker cannot observe a client disconnect mid-Start without a transport change. The cancellation seam and existing bounded response delivery cover the failure safely; a real disconnect signal is deferred.

**Not implemented / deferred:**
- Stop, restart, graceful shutdown, forced termination, Job Objects (D-04 approval pending), Windows service/task changes, installer integration, Tauri UI, queue/scheduler services, runtime-state schema changes (D-10 keeps schema v2), and the D-08 optional `A:` IPC argument.
- PHP graceful drain (D-05), Worker drain endpoint (D-06), Desktop close behavior (D-07) and owner-local install approval (D-01/D-03/D-11) remain separate decisions.

**Safety notes:**
- A future Start on a correctly provisioned install will create real child processes. That path was deliberately not executed here. Before enabling it operationally, the owner must approve D-01/D-03/D-04/D-11 and provide the packaged runtime payload and protected credentials.
- The Start guard is in-memory per helper; helper-restart duplicate ownership is still governed by the existing singleton, not by persisted ownership state.

**Stop point:** implementation and focused verification are complete. No further stage was started.
