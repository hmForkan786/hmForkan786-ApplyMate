# Stage 3C-5I — Windows Job Object Ownership Integration

**Date:** 2026-11-20
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** closes the D-04 deferral recorded in `Stage-3C-5H-Start-Lifecycle-Integration.md`. One helper-owned, unnamed Windows Job Object; no termination, no Stop/restart, no protocol change.

---

## 1. Windows API and Cargo feature details

No new crate was added. The already-cached `windows-sys = 0.61.2` dependency gained exactly one feature:

```toml
"Win32_System_JobObjects"
```

**Exact API requirement:** the Job Object functions and structures live in `windows_sys::Win32::System::JobObjects`, which is gated by that feature. It is not available through the previously enabled `Win32_System_Threading` or `Win32_Foundation` features. APIs used:

| API / type | Purpose |
|---|---|
| `CreateJobObjectW` | Create one **unnamed** Job Object owned by this helper (`NULL` security attributes and `NULL` name). |
| `SetInformationJobObject` | Apply `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` with `JobObjectExtendedLimitInformation` (class 9). |
| `AssignProcessToJobObject` | Add a freshly spawned child, using the exact handle returned by `spawn()`. |
| `CloseHandle` | Deterministic cleanup on initialization failure and on owner drop. |
| `GetLastError` | Convert failures into numeric, non-secret diagnostics. |
| `JOBOBJECT_BASIC_LIMIT_INFORMATION` / `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` | Configuration structures. |
| `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` (`0x2000`) | Referenced **only** by an assertion helper to prove the bit is never set. |

`Win32_Foundation` was already enabled and supplies `HANDLE`, `BOOL`, `GetLastError` and `CloseHandle`. `Win32_Security` was already enabled and supplies `SECURITY_ATTRIBUTES`.

---

## 2. Implementation files

| File | Change |
|---|---|
| `runtime-manager/Cargo.toml` | Enabled `Win32_System_JobObjects` only. |
| `runtime-manager/src/job_object.rs` | **New.** `JobHandle`, `JobConfiguration`, `JobObjectError`, `JobObjectApi` seam, `SystemJobObjectApi`, `JobAssigner` seam, `JobObjectOwner` (create/configure/assign/drop-cleanup), 10 focused tests. |
| `runtime-manager/src/lib.rs` | Registered `pub mod job_object;`. |
| `runtime-manager/src/start_lifecycle.rs` | Added `JobAssigner` parameter to `run_start_lifecycle`; assignment between launch and identity registration; new `JobAssignmentFailed` state and `job_assignment_failed` log event; `LaunchedProcess::process_handle()` using `AsRawHandle` plus an explicit test-only synthetic-handle field; 4 new focused tests. |
| `runtime-manager/src/server.rs` | Creates one `JobObjectOwner` during helper startup before any service can launch; stores it in `WorkerConfig`; passes it to the Start coordinator; test worker uses a mock backend that creates no kernel object. |
| `project-management/reports/Stage-3C-5I-Job-Object-Ownership.md` | This report. |

No other Runtime Manager module, protocol constant, probe, preflight item, service spec, registry, identity type, queue, secret, `.env`, `.qodo`, Windows registry, Group Policy, Git config or `.gitignore` was changed.

---

## 3. Job Object creation and configuration

`JobObjectOwner::initialize(Arc<dyn JobObjectApi>)`:

1. `create()` → `CreateJobObjectW(NULL, NULL)`. A null/`INVALID_HANDLE_VALUE` result becomes `job_object_creation_failed` with the numeric OS error.
2. `configure(job, JobConfiguration::helper_owned())`. The approved configuration has `LimitFlags = 0`: **no** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, no active-process limit, no affinity, no memory or time limit.
3. If configuration fails, the freshly created handle is closed immediately and `job_object_configuration_failed` is returned. There is no fallback to handle-only ownership.
4. The owner is stored once in `WorkerConfig` and shared by all IPC worker threads through `Arc`.

`Drop for JobObjectOwner` closes the handle exactly once. The Job Object is unnamed, so a second helper cannot accidentally attach to or replace the first helper's Job Object.

The helper calls `initialize()` in `server::run()` **after** the existing per-install singleton mutex is acquired and **before** the named-pipe workers start. If initialization fails, `run()` returns `job_object_init_<code>` and the helper does not serve requests.

---

## 4. Process assignment sequence

For each service, in the already approved MariaDB → Laravel → Worker order:

1. existing fresh preflight eligibility check;
2. existing dependency pre-launch identity recheck;
3. `ProcessLauncher::launch(&ServiceSpec)` → `Command` with absolute executable/workdir and structured args, no shell;
4. `LaunchedProcess::process_handle()` returns the **exact handle from `Child::spawn()`** via `AsRawHandle`. There is no PID-based assignment path;
5. `JobAssigner::assign_process(handle)` on the helper's single Job Object;
6. only after successful assignment: build `ProcessIdentity` from live inspection and call `ProcessRegistry::register()`;
7. fresh `verify_for_action()` (PID + executable path + start FILETIME + command hash + loopback listener owner);
8. bounded readiness probe via the existing `StartupReadiness` / `HelperHealthProbe` chain.

A service whose assignment fails is recorded as `job_assignment_failed` and **never** registered or reported as Running. Its child handle is retained (not killed) and no dependent service is launched. A missing handle fails closed with `invalid_process_handle` and performs no assignment at all. A preflight-blocked service performs no assignment.

All three services call the same `JobObjectOwner`, verified by a mock backend recording one `create`, one `configure`, and three `assign` calls against the same job handle. No unrelated process can be assigned because the only accepted input is a handle owned by the helper's own spawned `Child`.

---

## 5. Identity verification integration

Job membership is treated strictly as ownership metadata. It is never an authorization or identity signal:

- `ProcessRegistry` remains the sole identity verifier. Its exact-match gate (PID, canonical executable path, start FILETIME, exact UTF-16 command-line hash, role, expected loopback port and listener PID) is unchanged.
- A successful assignment followed by a stale/mismatched identity still fails the service with `identity_verification_failed`, and the service is not reported as managed. This is covered by test `identity_verification_remains_mandatory_after_successful_assignment`.
- The dependency recheck before Laravel and Worker also continues to use identity verification, not Job membership.
- No adoption of an existing/foreign process is introduced.

---

## 6. Helper-exit behavior

`JobConfiguration::helper_owned()` sets `limit_flags = 0`. `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` is deliberately never included; the production backend writes this zero value through `SetInformationJobObject`. Therefore closing the Job Object when the helper exits or crashes does **not** terminate any child. This preserves the approved Keep Running default and Stage 3C-5H behavior.

The constant `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` is referenced solely in a negative assertion (`helper_exit_policy_never_sets_kill_on_close`), so a future accidental addition would fail a test.

No Stop, graceful shutdown, termination, console control event or forced kill code was added.

---

## 7. Error handling

| Failure | Result |
|---|---|
| `CreateJobObjectW` fails | `job_object_creation_failed`; helper does not start serving (numeric OS error only in internal result, never in IPC). |
| `SetInformationJobObject` fails | `job_object_configuration_failed`; freshly created handle closed before returning. |
| `AssignProcessToJobObject` fails | `job_object_assignment_failed`; service state `job_assignment_failed`; no identity registration; no dependent launched; earlier services preserved as `PartiallyStarted` / `Degraded`. |
| No child handle available | `invalid_process_handle`; no assignment attempted. |
| Owner not initialized | `job_object_unavailable`; fail closed. |
| Identity mismatch after assignment | `identity_verification_failed`; not managed. |
| Close failure | `job_object_close_failed` from the backend; never causes a retry or process action. |
| Duplicate helper | Existing named-mutex singleton still blocks the second helper; no kill/adopt/replace. |
| IPC client disconnect | Existing cooperative cancellation seam and bounded response delivery unchanged. |

No process is killed to recover from any of these errors. Codes are fixed ASCII tokens; no path, command line, token, secret or connection string is included in logs or IPC. The existing APPLYRM2 allowlist, version (`APPLYRM2`), session/replay/framing protections and 4096-byte limit are unchanged. Startup order, preflight and readiness contracts are unchanged.

---

## 8. Focused test commands and exact results

`--offline` throughout; `vcvars64.bat` sourced only to provide the MSVC linker for the test binaries. No toolchain or dependency was installed.

```text
cargo test --offline --lib job_object::
  -> 10 passed; 0 failed

cargo test --offline --lib start_lifecycle::
  -> 18 passed; 0 failed

cargo test --offline --lib server::
  -> 10 passed; 0 failed

cargo test --offline --test ipc
  -> 30 passed; 0 failed

cargo test --offline
  -> lib 358 passed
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
  -> TOTAL 513 passed; 0 failed

cargo check --offline --tests
  -> Finished, no warnings or errors
```

Coverage of the requested test list:

1. creation success/failure — `creation_and_initialization_succeed`, `creation_failure_is_reported_without_configuration`, `job_object_init` handling in `server::run()`.
2. configuration success/failure — `configuration_failure_closes_the_new_handle`, `helper_exit_policy_never_sets_kill_on_close`.
3. successful assignment — `successful_assignment_records_the_owned_job_and_process_handle`, `all_runtime_children_share_one_helper_owned_job`.
4. assignment failure — `assignment_failure_is_reported_and_not_suppressed`, `job_assignment_failure_never_marks_a_service_as_managed`.
5. identity verification mandatory — `identity_verification_remains_mandatory_after_successful_assignment`.
6. no unrelated process assignable — `missing_process_handle_fails_closed_without_assignment`, `blocked_service_is_never_assigned`; production path accepts only a handle from its own `spawn()`.
7. one shared Job Object — `all_runtime_children_share_one_helper_owned_job`.
8. no auto-termination on helper exit — `helper_exit_policy_never_sets_kill_on_close`.
9. handle cleanup on initialization failure — `configuration_failure_closes_the_new_handle`, `multiple_owners_are_independent_and_close_exactly_once`.
10. duplicate helper ownership — existing `singleton_helper_protection_rejects_second_instance` and `existing_helper_conflict_is_blocking_and_non_destructive`, both still passing.
11. Start lifecycle regression — all 18 `start_lifecycle` tests plus 30 IPC tests and the full suite pass.

**No real MariaDB, PHP, Python, uvicorn, browser or runtime service was launched, and no process was terminated or modified in any test.**

---

## 9. Tested vs not exercised on Windows

**Tested (injectable backend / mocks):**
- create/configure/assign failure classification, handle cleanup, shared-job invariant, no kill-on-close policy, fail-closed coordinator behavior, and all prior Start lifecycle and APPLYRM2 security tests.

**Exercised on real Windows in this environment:**
- The IPC integration tests start the existing helper binary; it now creates and closes a real **unnamed** Job Object at startup (one per helper). No service is assigned because those requests are blocked by preflight. All 30 IPC tests pass, so creation, configuration and teardown of the real object are compatible with this Windows 11 build.
- `cargo check` / full compilation against `windows-sys 0.61.2` with the new feature succeeds offline.

**Not exercised (by design):**
- Real `AssignProcessToJobObject` against a spawned MariaDB/PHP/Python child — no runtime payload exists and runtime execution is prohibited in this stage.
- Actual post-helper-exit child survival — testing it would require launching and then terminating a helper, which is excluded. The no-kill configuration is verified structurally and by mock assertions instead.
- `QueryInformationJobObject` membership enumeration — not implemented; membership is trusted from the successful assign call, while identity remains independently verified.

**Limitations / deferred:**
- Assignment has the usual Win32 TOCTOU window between `spawn()` and `AssignProcessToJobObject`. It is narrowed by using the child's own handle (not a PID), and any identity uncertainty still fails closed; it is not eliminated.
- If a child is already in another Job Object that disallows nesting, assignment fails and is reported; no process is killed or adopted. No breakaway policy is configured.
- Job Object state is in-memory and per-helper; it is not persisted and does not survive a helper restart. Existing singleton and registry adoption classification remain the authority for stale processes.
- Stop/restart, graceful shutdown, Windows services/tasks, Tauri UI, queue work and runtime-state schema changes are out of scope and unchanged.

---

## 10. Git and system state

| | Staged | Modified (tracked) | Untracked |
|---|---|---|---|
| Before this stage | 0 | 13 | 38,865 |
| After this stage | 0 | 13 | 38,867 (+2 = `src/job_object.rs` and this report) |

All edited Runtime Manager files are untracked, so tracked diff remains byte-for-byte unchanged. Nothing staged, committed, pushed, reset, stashed or discarded. No POC directory, W-03 audit, prior report, `.gitignore`, Git config, registry, group policy, environment variable, `.env`, `.qodo`, database, secret or queue job was modified. 0 `*applymate*` processes remained after verification.

**Stop point for the original stage:** report produced. No further stage was started.

---

# R1 — Job Assignment Failure Containment

**Date:** 2026-11-20
**Purpose:** close the containment gap found in the original stage's assignment-failure path. No Job Object configuration, kill-on-close policy, protocol version, singleton behavior or Start ordering was changed.

## R1.1 Confirmed failure path before correction

Inspection of `start_lifecycle.rs`, `job_object.rs`, `server.rs` and the existing handle-retention code confirmed:

- On `AssignProcessToJobObject` failure the coordinator recorded `job_assignment_failed`, but the spawned `Child` handle had already been moved into `StartOutcome::handles`, which `server::start_response` appends to the generic `managed_children` vector. There was **no distinct quarantine record**, no PID/path/start-time evidence, and no check preventing another Start from launching a duplicate of that service.
- In `SystemProcessLauncher`, a failed `inspect_process(pid)` (or executable mismatch) returned `LaunchFailure::IdentityCaptureFailed` **after `spawn()`**, dropping the local `Child`. The process would keep running (dropping a Rust `Child` does not terminate it), but its handle and evidence were lost.
- Identity evidence was captured in the launcher before assignment, but was not retained anywhere on the failure path.
- No process was ever terminated; the gap was invisibility and duplicate-launch exposure, not data loss.

## R1.2 Containment implemented

New module `runtime-manager/src/quarantine.rs`:

- `QuarantinedChild` retains `service`, `pid`, `executable_path`, `start_filetime`, fixed `QuarantineState` (`UnmanagedChild` / `IdentityUnknown`), safe `code` and observation time.
- `QuarantineRegistry<L: ProcessLiveness>` stores records **and the exact `Child` handle** for the helper's lifetime. It has no termination, retry, adoption or cleanup API.
- `blocks_service()` uses a fresh, injectable liveness observation. A live process with matching PID + start FILETIME (and path when known) blocks another launch of that service. An exited record stops blocking but is retained. PID reuse does not block a different process. Inspection uncertainty fails closed.
- `snapshot()` returns only service + state + code, never PID, path or secrets.
- Production liveness reuses the existing `SystemProcessInspector` through the `ProcessLiveness` blanket implementation.

Changes to `start_lifecycle.rs`:

- `LaunchedProcess` now carries `identity_captured` and `identity_failure`. `SystemProcessLauncher` **never drops a spawned child**: inspection failure yields a `LaunchedProcess` with `child: Some(child)`, no valid start time and an `identity_failure` reason.
- Coordinator order is now: launch → capture/retain evidence → quarantine on identity-capture failure → Job assignment → quarantine on assignment failure → only then register and verify identity.
- On either failure the exact `Child` handle is moved into the quarantine sink, **not** into `StartOutcome::handles`, and the service state is `Quarantined` with the fixed code (`job_object_assignment_failed` or the identity reason). No normal `ProcessRegistry` registration occurs.
- Before launching any service, `quarantine.blocks_service(service)` is checked; a live quarantined child produces `unmanaged_child_present` and no launch.
- `StartOutcome` includes `quarantine: [...]` (service/state/code). Full success now requires all three services running **and** an empty quarantine; if all services run but an old record remains, the result is `PartiallyStarted`, never `START_OK`.

Changes to `server.rs` / `lib.rs`:

- One `Arc<QuarantineRegistry<SystemProcessInspector>>` is created per helper and shared with the Start coordinator. Existing `StartGuard` and singleton behavior are unchanged.

## R1.3 Required behaviors

| Requirement | Result |
|---|---|
| Do not terminate the child | No terminate/kill call exists on the failure path; the handle is retained in quarantine. |
| Not a normally managed process | No `ProcessRegistry::register()` call; handle not added to normal managed handles. |
| Preserve handle for helper lifetime | `QuarantineRegistry` owns it; no Drop-time termination. |
| Retain PID/path/start time when available | Stored in `QuarantinedChild` on assignment failure; identity-unknown uses zero start time. |
| Distinct quarantine registry | `QuarantineRegistry`, separate from `ProcessRegistry` and `managed_children`. |
| Block duplicate launch while child alive | `blocks_service()` checked before every service launch. |
| Fixed secret-free diagnostic | `unmanaged_child` / `identity_unknown`, codes `job_object_assignment_failed` / identity reason. |
| No full success | Explicit guard in final outcome classification. |
| Identity capture failure | Child retained, `IdentityUnknown` quarantine, no assignment attempted. |
| No PID-only ownership | Liveness is not ownership; start FILETIME/path fingerprint is required when available; fail closed when unknown. |
| No new termination/retry/adoption/cleanup | None added; D-04 no-kill-on-helper-exit unchanged. |

## R1.4 Focused tests and exact results

```text
cargo test --offline --lib quarantine::
  -> 6 passed; 0 failed

cargo test --offline --lib start_lifecycle::
  -> 23 passed; 0 failed

cargo test --offline --lib server::
  -> 10 passed; 0 failed

cargo test --offline --test ipc
  -> 30 passed; 0 failed

cargo check --offline --tests
  -> Finished, no warnings or errors
```

New/updated tests cover all eight requested cases: handle retention on assignment failure, no normal registration, live quarantine blocks duplicate launch, exited quarantine stops blocking while its record is retained, identity-capture failure yields `identity_unknown` with retained handle, no termination/adoption, no full success, and unchanged successful-assignment/Start behavior. The full prior suite was not repeated because only the Start dispatch and IPC `start` response were directly affected; the IPC regression suite was run and passed.

No real service process was launched or terminated in any R1 test.

## R1.5 Limitations

- Quarantine state is in-memory and per-helper; it is not persisted and does not survive a helper restart. The existing singleton and adoption classification remain the authorities for stale processes.
- A quarantined child whose identity was never captured is tracked by PID only for liveness and therefore fails closed (may block longer). It is never treated as owned.
- No operator UI or IPC command is provided to inspect or release quarantine records; this is intentionally minimal containment, not cleanup.
- Real Windows `AssignProcessToJobObject` failure with a live spawned service was not exercised, because launching runtime services is prohibited in this project stage. Mocked seams prove the containment logic; production handle retention is the same `Child` object moved into the registry.

**Final stop point:** R1 correction complete. No further stage was started.
