# Stage 3C-4A â€” Windows Process Lifecycle Safety Design Audit

Status: **DESIGN AND AUDIT ONLY â€” no process-control implementation is authorized by this document.**
Scope: `runtime-manager/` plus the existing isolated-runtime design artifacts in the repository.
This is a read-only audit. No source file was modified; this document is the only new file.

## 1. Source audit findings

### 1.1 Verified current source

| File | Current responsibility observed |
|---|---|
| `src/identity.rs` | `ProcessIdentity { schema_version, pid, executable_path, start_filetime, command_line_hash, role, expected_port, parent_pid, observed_unix_ms }`. `canonicalize_path_string`, `path_eq`, strict `new()`/`from_line()` validation. No live-process check. |
| `src/inspect.rs` | Read-only `inspect_process(pid) -> LiveIdentity { pid, executable_path, start_filetime, command_line_hash, parent_pid }` via `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION \| PROCESS_VM_READ)`, `QueryFullProcessImageNameW`, `GetProcessTimes`, `NtQueryInformationProcess`, `ReadProcessMemory`. No modify/terminate API. |
| `src/adoption.rs` | Pure classifier. `classify_identity_with_port()` checks schema version, role, port, exact PID + canonical path + start FILETIME + command-line hash, then live loopback listener ownership. Only `VerifiedRunning` is verified; parent PID is explicitly advisory. No process mutation. |
| `src/port.rs` | `inspect_listeners(port) -> Vec<ListenerInfo { port, address, owning_pid }>` via `GetExtendedTcpTable`; loopback predicate. Read-only. |
| `src/port_alloc.rs` | In-memory advisory reservations, fixed approved ranges (3307â€“3317, 8080â€“8090, 8100â€“8110), exact `ReservationId` release, foreign-ID rejection. Not OS ownership. |
| `src/startup_plan.rs` | `PlanManager`, `StartupPlan`, private `RecoveryId`/`QuarantineId`, checked insertion, quarantine retry, generation exhaustion. No process operations. |
| `src/lifecycle.rs` | 11-state `LifecycleState` and `LifecycleStateMachine`; explicit validated transitions; no automatic transition/restart. |
| `src/orchestration.rs` | `Orchestrator` is the **single canonical owner** of `LifecycleStateMachine`; owns plan/progress/cleanup; `StartupReadiness` trait and `NoReadiness`; `LifecycleStatus` snapshot; identifier-free status. No process operations. |
| `src/server.rs` | `HelperOrchestrator = Arc<Mutex<Orchestrator<SystemPortInspector, NoReadiness>>>` in `WorkerConfig`; `status`/`health` read a detached snapshot; `start`/`stop` return `NOT_IMPLEMENTED`; `logs` bounded/redacted. No duplicate lifecycle machine. |
| `src/protocol.rs` | `APPLYRM2` only; allowlist `hello, ping, status, health, logs, start, stop`; token/session format checks; 4096-byte bound. |
| `src/runtime_state.rs` | Versioned, secret-free state; helper currently reads it only for status/health. |

### 1.2 Verified absence of process-control primitives

Repository-wide source search found **no** `CreateProcess`, `TerminateProcess`, `AssignProcessToJobObject`, `CreateJobObject`, `SetInformationJobObject`, or equivalent. No code launches, stops, adopts, or terminates a process. `win.rs` uses `OpenProcessToken` only for DACL security, not control.

### 1.3 Existing design artifacts

- `phase-6.12C-R3C-specification.md`:
  - Â§G.4 **[APPROVED â€” mandatory]**: track PID + executable path + process start time; re-read all three before any termination; never terminate by PID alone, never kill unmanaged processes, never treat a port conflict as ownership.
  - Â§G.3 approved order MariaDB â†’ Laravel â†’ worker; stop in reverse; no automatic restart.
  - Â§C.5: manual startup only; no background startup, Windows auto-start, or automatic restart.
  - Â§E.3: pinned runtime tree under `C:\Program Files\ApplyMate\runtime\`, user data under `%APPDATA%\ApplyMate\runtime-state\`.
  - Â§G.5: report unexpected exit, no restart, redact secrets from logs.
  - Open decisions O-A1, O-B5, O-C2 constrain the design (Â§10).
- `scripts/start-dev.ps1`, `status-dev.ps1`, `stop-dev.ps1`: design-reference only. They record PID, executable, start time, command and parent PID, discover listener PIDs, check port availability, report identity mismatch/PID reuse as **unverified**, and do not kill unmanaged or mismatched processes. Their `%TEMP%` state location is explicitly **not** the packaged design.

### 1.4 Gap relevant to this stage

The identity record, live inspector, listener inspector, and classifier already exist as **read-only evidence** primitives, but there is no orchestration adapter that consumes them, no process registry, no readiness probes, and no process-control layer. Any future launch/termination must be added as a new, explicitly approved layer; it must not be assembled from the read-only primitives by implication.

## 2. Proposed process lifecycle architecture

```
Authenticated IPC (APPLYRM2, session + replay)
   |  read-only status/health/logs; start/stop remain NOT_IMPLEMENTED
   v
HelperOrchestrator  -- single canonical LifecycleStateMachine owner
   |  StartupPlan + progress + cleanup ownership
   |  LifecycleStatus snapshot (no private IDs)
   v
StartupReadiness adapter (future: evidence-backed)  <-- ProcessIdentityRegistry
   |                                                     |  inspect_process
   |                                                     |  inspect_listeners
   |                                                     |  adoption classifier
   v
StartupPlanManager / PortAllocator (advisory in-memory ports)
   |
   v
ProcessControl module (FUTURE, NOT IMPLEMENTED): pinned spawn, Job Object,
graceful request, bounded wait, no forced escalation without approval
```

Ownership boundaries:

- **HelperOrchestrator**: only writer of lifecycle state and only holder of plan/recovery/quarantine ownership. Server reads snapshots only.
- **StartupPlanManager/PortAllocator**: only source of port reservations; private recovery/quarantine IDs never leave the library.
- **ProcessIdentityRegistry** (future): stores `ProcessIdentity` records keyed by role, not by PID alone; never authorizes by itself.
- **ProcessControl** (future): the only component allowed to call OS spawn/signal APIs; receives a verified identity token from the registry, never a bare PID.
- **Runtime state persistence**: written only by an explicitly authorized future lifecycle command; unknown schemas refuse all adoption.

## 3. Startup safety design (no executable launched in this stage)

Approved order: **MariaDB â†’ Laravel â†’ Python Worker**. No queue/scheduler/worker-browser services are added here (see Â§10).

| Field | MariaDB | Laravel | Python Worker |
|---|---|---|---|
| Executable identity | Pinned absolute `runtime\mariadb\mysqld.exe`; SHA-256 pinned at packaging | Pinned absolute `runtime\php\php.exe`; SHA-256 pinned | Pinned absolute `runtime\python\python.exe`; SHA-256 pinned |
| Argument validation | Fixed `--defaults-file=<private config>` + `--datadir` under `%APPDATA%`; no user strings | Fixed `artisan serve --host=127.0.0.1 --port=<allocator port>` | Fixed `-m uvicorn main:app --host 127.0.0.1 --port=<allocator port>` |
| Working directory | Pinned MariaDB runtime dir | Pinned `app\backend` | Pinned `app\worker` |
| Environment handling | Minimal explicit env; no inherited PATH; no `.env` dump into logs or IPC | Manager never reads/secrets; child reads generated `.env` only | Minimal explicit env; no inherited PATH; no secrets in command line |
| Expected listener | Allocated loopback port; owner PID must equal recorded PID | Allocated loopback port | Allocated loopback port |
| Readiness evidence | Live DB probe (`SELECT 1`) **plus** listener + identity match | HTTP readiness on loopback origin **plus** listener + identity match | HTTP `/health` **plus** listener + identity match |
| Startup timeout | Proposed 30 s | Proposed 20 s | Proposed 20 s â€” values require approval |
| Failure classification | `ExecutableMismatch`, `PortConflict`, `ProcessExited`, `ReadinessTimeout`, `InspectionFailure` | same plus `HttpUnhealthy` | same plus `HttpUnhealthy` |
| Cleanup ownership | Orchestrator plan ID; on partial failure private `RecoveryId`/`QuarantineId` | same | same |

Hard rules:

1. `PortAllocator` reservation is **not** readiness. `LifecycleState::Ready` requires the readiness adapter plus all three `ServiceProgress::Ready` entries.
2. Every stage records a `ProcessIdentity` only after spawn and immediate reinspection; if reinspection fails, no identity is recorded and the attempt fails closed.
3. No automatic restart on crash or timeout; explicit user retry only.
4. No `.env`, `.qodo`, XAMPP, database data, or queue job is touched by this design stage.
5. The six preserved queue jobs are never read, retried, deleted, or processed.

## 4. Shutdown safety design

Order: **Python Worker â†’ Laravel â†’ MariaDB** (exact reverse of the approved startup order).

1. Classify the recorded service with `classify_service_with_port`. Only `VerifiedRunning` may proceed. `AlreadyExited` skips the signal; `IdentityMismatch`, `PortOwnershipMismatch`, `Ambiguous`, `AccessDenied`, `PortNotListening`, `NotRecorded` refuse action and report.
2. Re-run the full identity verification *immediately* before any graceful request (Â§5). Do not reuse a verification older than the operation.
3. Send a graceful, documented shutdown request using a pinned executable/control channel. **Windows PHP built-in server graceful connection draining is not assumed**; this is an open decision (Â§10).
4. Active connections: do not forcibly close. Wait a bounded drain timeout (proposed 5 s per service) while rechecking listener ownership; report partial drain as `Degraded` or `Failed`.
5. Revalidate after the request: confirm process exit and listener removal. Release only the manager's own reservations through `release_plan`/`retry_recovery`/`retry_quarantine`.
6. **No forced termination policy is implemented.** `TerminateProcess`, tree-kill, and Job Object termination remain unimplemented and require separate explicit approval. Never terminate by PID alone; never terminate an unmanaged or identity-mismatched process.
7. Independent process exit: treat as already stopped, skip signaling, still verify listener state, and finish cleanup. Never infer startup ownership from a live listener alone.
8. PID reuse or executable mismatch: refuse, flag `IdentityMismatch`, leave the process untouched, release only our reservations.
9. `Stopping â†’ Stopped` only after ownership cleanup completes; otherwise remain `Stopping` with cleanup pending reported accurately.

## 5. Process identity verification algorithm

Mandatory before **any** future process action:

1. Look up the future `ProcessIdentity` record by **role**, not by PID.
2. Require `schema_version == IDENTITY_SCHEMA_VERSION`; reject unknown/older schemas.
3. Require all fields present: non-zero PID, non-empty canonical executable path, non-zero `start_filetime`, 64-hex `command_line_hash`, known `role`, expected port where applicable.
4. Re-inspect the live process with `inspect::inspect_process(pid)` using least-privilege access.
5. Compare exact values:
   - `live.pid == recorded.pid`
   - `identity::path_eq(live.executable_path, recorded.executable_path)` (canonical Windows path, case-insensitive)
   - `live.start_filetime == recorded.start_filetime` (PID-reuse guard)
   - `live.command_line_hash.eq_ignore_ascii_case(&recorded.command_line_hash)` (UTF-16LE exact bytes)
   - role and expected port match the service record
   - `parent_pid` is advisory only and is **never** an authorization factor.
6. Verify listener evidence with `port::inspect_listeners(expected_port)`: at least one loopback listener owned by exactly that PID and no conflicting listener. A port conflict is never ownership.
7. Call `adoption::classify_identity_with_port(...)`. Only `VerifiedRunning` authorizes a graceful action. Any other class fails closed.
8. TOCTOU control: hold the inspected process handle for the operation where possible, recheck identity and listener immediately before signaling, and recheck after. Never cache a successful verification for a later operation.
9. Stale/unknown identity: `AlreadyExited`, `IdentityMismatch`, `Ambiguous`, `AccessDenied`, `PortOwnershipMismatch`, and unknown schema are all reported without mutation.

A PID alone authorizes nothing.

## 6. Crash recovery and adoption design

- Helper restart creates a fresh in-memory session; old IPC sessions are rejected even if the token is still valid.
- **Job Object handles are not persisted and must be assumed lost** when the helper terminates. No old Job Object grants ownership after restart.
- On restart: validate `RuntimeState` schema, generation, and every `ServiceRecord` before using any value. Missing/malformed/unsupported schema â†’ refuse adoption, no state mutation.
- Re-enumerate live processes only through evidence: `inspect_process`, `inspect_listeners`, and `classify_service_with_port`. A persisted PID is a hint for inspection, never an authority.
- `VerifiedRunning` permits **read-only** status recognition; controlling or terminating it still needs explicit user approval and a fresh verification (O-B5 is undecided).
- Listener ownership mismatch, non-loopback listener, unknown role, or executable mismatch â†’ treat as unmanaged; never adopt or stop.
- Partial startup: plan/recovery/quarantine ownership is private to the manager; cleanup via the existing exact-ID APIs only. No process is killed to "fix" a partial plan.
- Partial shutdown: keep `Stopping`, report `cleanup_pending`, require explicit retry; no automatic escalation.
- User-owned or unrelated processes are never adopted, signaled, or terminated. Port conflicts are reported for the user to resolve.
- No automatic restart of any service or helper.

## 7. Failure-state transition matrix

All transitions are explicit and validated by `LifecycleStateMachine`; none is automatic.

| From | Trigger / condition | To | Ownership effect |
|---|---|---|---|
| Stopped | authorized start request + plan created | Starting â†’ MariaDbStarting | Plan owned by orchestrator |
| Starting | identity/port/argument validation fails | Failed | No unowned reservations; recovery/quarantine if partial |
| MariaDbStarting | verified MariaDB readiness evidence | DatabaseReady | earlier progress retained |
| MariaDbStarting | probe failure / timeout / identity mismatch | Failed | plan retained for cleanup |
| DatabaseReady | Laravel stage begins | LaravelStarting | plan retained |
| LaravelStarting | verified Laravel readiness | LaravelHealthy | earlier evidence retained |
| LaravelStarting | failure | Failed | plan retained; earlier progress not discarded |
| LaravelHealthy | worker stage begins | WorkerStarting | plan retained |
| WorkerStarting | verified worker readiness | Ready | `ready=true` only with all evidence |
| WorkerStarting | failure | Failed | plan retained |
| Ready | evidence lost / service exits | Degraded or Failed | plan/ownership retained |
| Any starting stage | user cancel | Stopping â†’ Stopped after cleanup | exact-ID release/retry |
| Failed | explicit retry | Starting | prior recovery/quarantine preserved; no auto-restart |
| Failed | user cancel | Stopping â†’ Stopped | cleanup via existing ownership APIs |
| Degraded | evidence restored | Ready | requires verified evidence again |
| Stopping | cleanup incomplete | Stopping (cleanup pending reported) | recovery/quarantine retained |
| Unknown state / invalid pair | any | unchanged + `INVALID_TRANSITION` | no mutation |

`Degraded`, `Failed`, `Ready`, `Stopping` transitions follow `lifecycle.rs::allowed_transitions()` exactly; self-transitions are rejected.

## 8. Security threat analysis

| Threat | Mitigation |
|---|---|
| PID reuse | Exact `start_filetime` + canonical path + command hash revalidation immediately before action; PID never sufficient. |
| Binary replacement / path squatting | Pinned absolute paths, checksum manifest (Â§E.4), canonical `path_eq`, no PATH lookup. |
| Command-line ambiguity / shell injection | Fixed argument arrays; no shell string interpolation; exact UTF-16LE command-line hash. |
| Environment/secret leakage | Minimal explicit env; secrets never in command line, IPC, or logs; existing redaction retained. |
| Port hijack / false ownership | `inspect_listeners` requires loopback and owner PID match; port conflict never treated as ownership (Â§G.4). |
| TOCTOU between check and signal | Revalidate immediately before and after; hold inspected handle where feasible; no cached verification. |
| Unmanaged process termination | `VerifiedRunning` only; no PID-only/tree-kill; unmanaged and mismatched processes untouched. |
| Lost Job Object after helper crash | Assume loss; re-enumerate by evidence; never trust persisted PID. |
| Stale IPC session / replay | Existing APPLYRM2 session + nonce cache retained; no new command in this stage. |
| Log/secret disclosure | Bounded redacted logs unchanged; no env values in status. |
| Double helper / singleton conflict | Existing singleton mutex; O-B5 still unresolved â€” never kill the other instance. |
| Advisory port race | Reservations are in-memory only; bind race remains documented risk; readiness requires listener evidence. |
| Unauthorized queue job processing | Queue/scheduler services excluded; six preserved jobs never touched. |
| Downgraded state schema | Unknown schema refuses adoption and mutation. |

## 9. Exact files that would need changes in a future implementation

New files (proposed):

- `src/process_registry.rs` â€” role-keyed `ProcessIdentity` records, verification gate.
- `src/process_control.rs` â€” pinned spawn, Job Object ownership, graceful request; forced termination **only after separate approval**.
- `src/readiness.rs` â€” DB/HTTP readiness probes with bounded timeouts.
- `src/shutdown.rs` â€” reverse-order graceful coordinator (or fold into `process_control.rs`).

Modified files:

- `src/orchestration.rs` â€” replace `NoReadiness` with evidence-backed adapter; wire registry and failure classification.
- `src/server.rs` â€” typed authenticated `start`/`stop` dispatch only after approval; extend status with safe per-service evidence fields.
- `src/protocol.rs` â€” command schema changes only if explicitly approved; preserve APPLYRM2 compatibility.
- `src/adoption.rs` â€” reuse classifier as the verification gate; possibly expose a single `verify_for_action()` wrapper.
- `src/identity.rs` / `src/inspect.rs` â€” only if additional evidence fields are proven necessary.
- `src/runtime_state.rs` â€” controlled write path and schema migration rules.
- `src/lib.rs` â€” register new modules.
- New isolated integration tests using disposable mock adapters; no real services until explicitly authorized.

Must remain unchanged unless separately approved: `src/auth.rs`, `src/replay.rs`, IPC authentication/bounds, `start`/`stop` `NOT_IMPLEMENTED`, private recovery/quarantine visibility, one canonical lifecycle owner.

## 10. Unresolved decisions requiring user approval

1. **O-A1** (spec): Runtime Manager inside Tauri vs separate helper. Current code assumes a separate helper.
2. **O-B5**: second-instance behavior â€” adopt/read-only, block, or kill. Never kill unmanaged processes without approval.
3. **O-C2**: service behavior when the shell closes; no silent stop.
4. Whether queue worker/scheduler services are in scope beyond the three services in this stage.
5. Graceful shutdown mechanism for the Windows PHP built-in server; connection-drain support is **not** assumed.
6. Drain timeout and per-stage startup timeout values (proposed 5 s / 30 s / 20 s / 20 s).
7. Any forced-escalation policy (`TerminateProcess`, tree kill, Job Object termination) â€” requires separate explicit approval and is unimplemented.
8. MariaDB graceful shutdown authentication without exposing a password on the command line.
9. Job Object creation/assignment strategy and whether to keep handles for the helper lifetime.
10. Production `APP_ENV` and `.env` generation authority (spec blocker).
11. Readiness endpoint paths and exact success criteria for Laravel and Python Worker.
12. Runtime-state write authorization and schema-version policy after a helper crash.
13. Whether `VerifiedRunning` processes may be controlled after restart or only reported read-only.

## 11. Implementation sequence for the next stage (after approval)

1. Obtain explicit decisions for Â§10, especially graceful/escalation and O-A1/O-B5/O-C2.
2. Add `process_registry.rs` with role-keyed `ProcessIdentity` records and a `verify_for_action()` gate built from `inspect_process`, `inspect_listeners`, and `adoption::classify_identity_with_port`; unit-test all negative classes.
3. Add a mock process/readiness adapter trait and test-only simulator; keep production adapters unimplemented.
4. Wire the evidence-backed adapter into `HelperOrchestrator` while preserving its single canonical lifecycle ownership and private recovery/quarantine IDs.
5. Add per-stage readiness probes with bounded timeouts and explicit failure classification.
6. Add Job Object ownership module if approved; explicitly handle helper restart as handle loss.
7. Add graceful shutdown only, in reverse order, with revalidation and bounded drain; no forced termination.
8. Add typed authenticated IPC `start`/`stop` only after approval; keep APPLYRM2 session/replay/bounds unchanged.
9. Add controlled runtime-state write path with strict schema validation; never touch `.env`, `.qodo`, XAMPP, database data, or the six queue jobs.
10. Validate with offline fmt/check/clippy/test/release and isolated disposable process tests; never touch real services.
11. Do not begin packaging or later stages without a separate gate.

## 12. Audit-only confirmation

- No source file was modified; this document is the only created file.
- No process was launched, stopped, restarted, adopted, or terminated.
- No port was bound; no database, queue job, `.env`, `.qodo`, XAMPP configuration, or runtime-state file was accessed or modified.
- IPC permissions and authentication were not changed.
- Nothing was staged, committed, or pushed; no implementation stage was started.
