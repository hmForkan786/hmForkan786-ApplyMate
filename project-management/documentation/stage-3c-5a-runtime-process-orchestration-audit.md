# Stage 3C-5A — Runtime Process Orchestration Integration Audit

Status: **STRICTLY READ-ONLY**. No process was launched/stopped, no database contacted, no secret accessed, no source/config changed. This document is the only new file.

## 1. Current implementation inventory

### Existing and relevant

| Component | Current state |
|---|---|
| `orchestration.rs` | `Orchestrator` with validated lifecycle transitions, plan ownership, progress, cleanup, `begin_startup`/`advance_startup`/`cancel_startup`/`retry_cleanup`, `status_snapshot`. Explicitly performs **no process operations**. |
| `lifecycle.rs` | 11-state validated machine; no automatic transitions/restart. |
| `startup_plan.rs` | Typed plans for MariaDB → Laravel → Python Worker, generation-monotonic `PlanId`, private recovery/quarantine, exact `ReservationId` release. |
| `port_alloc.rs` | In-memory advisory reservations, approved ranges, `SystemPortInspector` listener read. |
| `identity.rs` + `inspect.rs` + `adoption.rs` | Full `ProcessIdentity` (pid, canonical path, start FILETIME, command hash, role, port, parent advisory), live inspection, strict classification including listener ownership. |
| `process_registry.rs` | Role-keyed registry, duplicate/conflict rejection, fresh `verify_for_action()` with exact identity + listener owner checks. |
| `readiness.rs` + three probes | Registry verification before health; Worker/MariaDB/Laravel probes with strict sanitized evidence; no health-only readiness. |
| `server.rs` | APPLYRM2 authenticated dispatch; `start`/`stop` return `NOT_IMPLEMENTED`; status/health read-only and identifier-free. |
| `state.rs` / `runtime_state.rs` | Explicit state-dir resolution; schema v2 secret-free runtime state read; install id from configured state dir. |
| `win.rs` | DACL/private files, CSPRNG, SHA-256, singleton, named-pipe I/O, DPAPI CurrentUser wrappers. **No process-launch, console-signal, or Job Object API.** |
| `protected_secret.rs` / `runtime_secrets.rs` / providers / `provisioning.rs` | DPAPI CurrentUser envelope storage, typed Worker/DB providers, explicit synthetic-testable provisioning. No production secret exists yet. |
| `worker/protected_token.py` | Python reads the same DPAPI record under a non-secret `--state-dir`. |

### Files named in the request that do not exist

- `runtime-manager/src/process_identity.rs` — **absent**. Identity lives in `identity.rs` + `inspect.rs` + `adoption.rs` + `process_registry.rs`. Do not create a duplicate identity type.

### Confirmed missing functionality

- No `CreateProcess*`, `TerminateProcess`, `GenerateConsoleCtrlEvent`, `CreateJobObject`, `AssignProcessToJobObject`, `SetInformationJobObject`, or equivalent Win32 binding.
- No process launcher/supervisor, no per-service process handle ownership, no shutdown coordinator.
- No runtime package layout in this repository: `runtime/`, `runtime-manager/runtime/`, and `packaging/` do not exist. Only dev `worker/.venv` and `backend/` source exist.
- No MariaDB binary/config, PHP runtime, or Python packaged runtime is present. The R3C spec §E.3 layout is **[RECOMMENDED]**, not implemented; it must not be treated as an existing path.
- No IPC command for start/stop; `start`/`stop` remain `NOT_IMPLEMENTED`.
- No user-confirmation flow for stopping services needed by the Browser Dashboard.
- No stale-process adoption policy beyond read-only classification.
- No Job Object ownership or helper-crash process-containment model.

## 2. Process launch design

All paths below are **policy proposals derived from spec §E.3**, not existing installed paths. An `InstallLayout` resolver must derive them from a configured install root; absolute hardcoding is prohibited.

### MariaDB

- Executable: `<install>\runtime\mariadb\bin\mysqld.exe` (planned only).
- Arguments: `--defaults-file=<protected non-secret config>`; no password in argv; data dir from user data root.
- Working directory: `<install>\runtime\mariadb`.
- Environment: minimal explicit block; no inherited secrets; no credentials in env.
- Port: allocator-selected from `MARIADB_PORTS` (3307–3317); passed via config, not guessed.
- Identity capture after spawn: PID, `QueryFullProcessImageNameW` canonical path, `GetProcessTimes` start FILETIME, exact UTF-16LE command-line hash, role `MariaDbServer`, expected port; register in `ProcessRegistry`.
- Readiness: fresh registry verification first, then existing MariaDB probe (loopback TCP, `SELECT 1`, USAGE-only grant check).
- Failure: no readiness, preserve plan/ownership, cleanup via existing APIs; never assume a listener is ours without verification.

### Laravel

- Executable: `<install>\runtime\php\php.exe`; script `artisan serve` under `<install>\app\backend` (planned only).
- Arguments: `artisan serve --host=127.0.0.1 --port=<allocator port>`; no secret arguments.
- Working directory: `<install>\app\backend`.
- Environment: minimal explicit non-secret settings; no `.env` dumping by the helper; .env provisioning remains separate.
- Port: `LARAVEL_PORTS` (8080–8090).
- Identity: role `LaravelListener`, exact path/time/hash/port verification.
- Readiness: registry verification then Laravel probe (`/up`, `/api/v1/health`, SPA shell, manifest assets). PHP built-in server connection draining is **not assumed**.
- Failure: preserve plan; do not stop MariaDB automatically unless explicit user-approved rollback.

### Python Worker

- Executable: `<install>\runtime\python\python.exe` (planned only); module `main:app` under uvicorn from `<install>\app\worker`.
- Arguments: `-m uvicorn main:app --host 127.0.0.1 --port <port>` plus non-secret `--state-dir <configured state dir>`; the Python reader ignores other CLI args.
- Working directory: `<install>\app\worker`.
- Environment: minimal; **no `WORKER_TOKEN`**, no secret env var.
- Port: `PYTHON_WORKER_PORTS` (8100–8110).
- Secret delivery: Worker resolves `install.id` and `secrets/worker_token.v1.bin` from the same `--state-dir` and unprotects with DPAPI CurrentUser.
- Identity: role `PythonWorker`, exact verification.
- Readiness: registry verification then Worker `/health/ready` with provider token in `X-WORKER-TOKEN`.
- Failure: no readiness; preserve ownership.

## 3. Protected secret delivery

- Worker receives only the non-secret `--state-dir`; install id is read from that directory; DPAPI token file is read by the Worker. No token in argv/env/logs/status.
- MariaDB probe password comes from `ProtectedDbSecrets` → `DbProbeSecret`; passed to the MySQL client API at connection time only. Never in argv, env, IPC, logs, or state status.
- Provisioning remains explicit and out of scope here; production secrets still do not exist.

## 4. Lifecycle integration

- Explicit manual Start: `Stopped → Starting → MariaDbStarting → DatabaseReady → LaravelStarting → LaravelHealthy → WorkerStarting → Ready`, gated by the existing readiness probes.
- Explicit manual Stop: reverse order Worker → Laravel → MariaDB, each step preceded by fresh identity verification; graceful request only; no forced termination.
- Active Laravel requests: design needs a bounded drain window and explicit classification; no proof exists that PHP built-in server drains. Do not claim graceful draining.
- Worker tasks: define a "no new tasks, wait bounded in-flight completion" policy; no kill by PID.
- Partial startup: keep plan/recovery/quarantine ownership; cleanup only through existing APIs; no automatic rollback of already-started services without explicit user action.
- Helper crash recovery: assume all in-memory handles and Job Objects lost; re-enumerate evidence via `ProcessRegistry`/adoption classification; never trust persisted PID alone; no automatic restart.
- Stale process classification: `Mismatched`, `PortOwnershipMismatch`, `Ambiguous`, `AlreadyExited` are reportable but never authorize stop/termination.
- Desktop close: preserve approved **Keep Running** default; stopping services needed by Browser Dashboard requires explicit user confirmation (O-C2 still open). No automatic stop on shell close.
- No automatic startup or restart at any layer.

## 5. Process safety invariants

- Never terminate by PID alone; require fresh PID + canonical path + start FILETIME + command hash + role + listener owner immediately before any stop action.
- No forced termination of active requests; no tree-kill; no unmanaged process termination.
- All process handles must be owned by the helper process; Job Object handles are not persisted and must be assumed lost after crash.
- Every launch must register a full `ProcessIdentity` before readiness is consulted.
- Keep `HelperOrchestrator` as sole lifecycle owner; new supervisor is an owned subsystem, not a second state machine.
- Preserve APPLYRM2 token/session/replay/frame bounds; any new start/stop commands need explicit approval.
- Status/health remain read-only and secret/identifier-free.

## 6. Security threat analysis

Platform mismatch / wrong binary (mitigated by exact path+hash), PID reuse (start FILETIME+path+hash), port hijack (listener owner check), secret leakage (DPAPI file, no argv/env), stale ownership after crash (no Job Object assumption), partial shutdown (manual cleanup), hostile Host/redirect (existing probes), unmanaged process termination (identity gate), forced termination of active request (explicitly prohibited), TOCTOU between verification and stop (revalidation immediately before action; irreducible residual window).

## 7. Exact proposed files and narrow stages

### Stage 1 — non-secret install layout and service specs (approval required)

New: `src/install_layout.rs`, `src/service_spec.rs`.
Interfaces: resolve executable/args/cwd/env from configured install root; no launch.
Invariants: no hardcoded installed paths; no secret values.
Excluded: process creation.

### Stage 2 — process launch + identity capture (approval required)

New: `src/process_launcher.rs`.
Modify: `src/win.rs` (CreateProcess/Job Object bindings; requires `Win32_System_JobObjects` feature — Cargo change needs approval), `src/lib.rs`.
Interfaces: `launch(spec) -> ProcessHandle + ProcessIdentity`.
Invariants: full identity captured before readiness; no secret argv/env; handle ownership explicit.
Excluded: lifecycle dispatch, stop.

### Stage 3 — supervisor and graceful stop (approval required)

New: `src/process_supervisor.rs`.
Modify: `src/orchestration.rs` (own supervisor, no new lifecycle owner), `src/lib.rs`, tests.
Interfaces: start ordered, stop reverse ordered, revalidate-before-stop, bounded drain, no forced kill.
Invariants: no PID-only stop; no automatic restart; rollback through existing plan APIs.
Excluded: IPC command wiring.

### Stage 4 — explicit IPC + status (approval required)

Modify: `src/protocol.rs` allowlist, `src/server.rs` dispatch/status, `tests/ipc.rs`.
Interfaces: explicit manual start/stop only; status reports per-service process/verification/readiness classifications without IDs/secrets.
Invariants: APPLYRM2 auth/session/replay/bounds unchanged; `start`/`stop` no longer `NOT_IMPLEMENTED` only after approval.
Excluded: desktop shell changes, packaging.

### Stage 5 — crash recovery and stale classification (approval required)

Modify: `src/process_supervisor.rs`, `src/adoption.rs` (read-only policy reuse), `src/runtime_state.rs` only if schema extension is approved.
Invariants: never trust persisted PID; no old Job Object assumption; fail closed.
Excluded: automatic adoption/termination.

### Stage 6 — packaging/layout (separate approval)

External: installer/runtime payloads per §E.3; not present in this repository.

## 8. Decisions requiring explicit approval

1. Approve real Windows process launch implementation and Win32 feature additions.
2. Approve install-root configuration source and runtime package layout.
3. Approve MariaDB config-file generation and credential provisioning flow.
4. Approve graceful-stop semantics for PHP built-in server and Worker in-flight tasks.
5. Approve user-confirmation UI/protocol for stopping dashboard services (O-C2).
6. Approve Job Object strategy and helper-crash containment policy.
7. Approve new IPC start/stop commands and any status-schema additions.
8. Approve second-helper/singleton behavior (O-B5).
9. Approve runtime-state schema extension, if needed.
10. Approve packaging/licensing work separately.

## 9. Audit-only confirmation

No source/config/dependency modified; no process launched/stopped; no DB/queue/XAMPP/runtime-state/secret accessed; no Windows setting changed; nothing staged/committed/pushed.
