# Stage 3C-5A-1 â€” Runtime Orchestration Implementation Decision Package

Status: **DESIGN AND DOCUMENTATION ONLY**. No implementation, process operation, dependency change, secret access, or runtime-state mutation is authorized by this document.

Labels used throughout: **[VERIFIED]** = confirmed in current source/approved spec; **[RECOMMENDED]** = decision proposal; **[ASSUMPTION]** = not yet verified and must not be treated as fact.

Baseline: `stage-3c-5a-runtime-process-orchestration-audit.md`. This package does not repeat that audit.

## Personal-Use-First Scope

**[RECOMMENDED â€” product scope correction]** ApplyMate is being completed first as a personal application for the project owner: one primary user, one Windows 11 computer, local-first data under `%APPDATA%\ApplyMate\`, with both the Tauri Desktop App and the Browser Dashboard in scope. Personal job discovery, job tracking, resume management, AI assistance, application workflow, interview preparation, and related personal features remain in scope.

**[RETAINED â€” security and reliability]** Authentication and all approved protections are unchanged: APPLYRM2 session/replay protection, protected DPAPI secrets, process identity verification, safe runtime lifecycle, port ownership checks, and data-safety rules remain mandatory. Personal-use scope does **not** mean weaker security.

**[DEFERRED â€” not current requirements]** Public product release; multi-user or multi-tenant architecture; customer, organization, or team management; SaaS subscriptions and billing; public installer distribution and general customer support; commercial licensing and redistribution preparation beyond what is necessary for the owner's own installation. These may be planned separately after the personal application is reliable.

**Application to D-01â€¦D-11:** every technically necessary security and reliability measure below is retained. Requirements that exist only for hypothetical customers or public distribution are removed from the immediate decision set or explicitly marked deferred. No already approved architecture decision is silently discarded.

---

## D-01 â€” Install layout and root resolution

**Current verified state [VERIFIED]**
- Spec Â§A.3 approves installer target `C:\Program Files\ApplyMate\`.
- Spec Â§H.1 approves all user data under `%APPDATA%\ApplyMate\`; program files must never hold mutable state.
- Spec Â§E.3 describes a `[RECOMMENDED]` runtime layout (`runtime\php`, `runtime\mariadb`, `runtime\python`, `app\backend`, `app\worker`, `config`) that is **not implemented**.
- Repository has no `runtime/`, `packaging/`, MariaDB binary, PHP runtime, or packaged Python runtime. Only dev `worker/.venv` and `backend/` source exist.
- `state::default_state_dir()` already resolves `%APPDATA%\ApplyMate\runtime-state`.

**Available options**
1. Derive install root from the helper executable's parent, with an explicit non-secret `--install-root` override; validate that the resolved root contains the expected immutable payload.
2. Hardcode `C:\Program Files\ApplyMate\` as the only valid root.
3. Read install root from an environment variable or external config file with no executable-relative validation.

**Recommended option [RECOMMENDED]**
Option 1. `InstallLayout` derives the root from the running helper path, allows an explicit override for tests/installers, and resolves every runtime path from that root. User data remains strictly from `%APPDATA%\ApplyMate\`.

**Reason**
Preserves the approved install and user-data paths, avoids hardcoded assumptions about an unimplemented layout, and gives tests a safe injection point without secrets.

**Security / data-safety implications**
Immutable payload root is never used for mutable state. Invalid roots fail closed before any launch. No XAMPP or legacy root Laravel tree is read.

**Dependencies / unresolved questions**
- O-A1 (helper placement inside Tauri vs separate helper) is still formally open in the R3C spec; current implementation assumes a separate helper.
- Exact runtime payload directory names require owner-local install approval.

**Personal-use interpretation [RECOMMENDED]**
Immediate: confirm one local install root on the owner's PC (default `C:\Program Files\ApplyMate\`) and the user-data root `%APPDATA%\ApplyMate\`. Executable-relative resolution with an explicit override remains the safe mechanism. Deferred: generic installer payload layout for public distribution.

**Explicit user approval required:** Yes â€” owner-local install root and user-data location.

---

## D-02 â€” Service specifications

**Current verified state [VERIFIED]**
- Approved startup order is MariaDB â†’ Laravel â†’ Python Worker for this implementation; spec Â§G.3 includes queue/scheduler but those are not in runtime-manager scope without separate authorization.
- `port_alloc.rs` ranges: MariaDB 3307â€“3317, Laravel 8080â€“8090, Worker 8100â€“8110.
- All planned executable paths below come from unimplemented spec Â§E.3; none exists in this repository.
- Secrets are already delivered through DPAPI/protected store, not argv/env.

**Available options**
1. Typed `ServiceSpec` records produced from `InstallLayout`, containing executable, args, working directory, non-secret env, role, and expected port source.
2. Inline hardcoded launch strings in the supervisor.
3. External JSON service config editable by users at runtime.

**Recommended option [RECOMMENDED]**
Option 1. Proposed specs:

| Service | Executable (planned) | Arguments (planned) | Working dir | Non-secret env | Port |
|---|---|---|---|---|---|
| MariaDB | `<root>\runtime\mariadb\bin\mysqld.exe` | `--defaults-file=<protected non-secret config>` | `<root>\runtime\mariadb` | minimal; no credentials | allocator |
| Laravel | `<root>\runtime\php\php.exe` | `artisan serve --host=127.0.0.1 --port=<port>` | `<root>\app\backend` | minimal; no `.env` dump by helper | allocator |
| Worker | `<root>\runtime\python\python.exe` | `-m uvicorn main:app --host 127.0.0.1 --port <port> --state-dir <user state dir>` | `<root>\app\worker` | minimal; no `WORKER_TOKEN` | allocator |

**Reason**
One typed policy object centralizes path/arg/env validation and keeps secrets out of process arguments and environment blocks.

**Security / data-safety implications**
Argument and environment values are non-secret only. Each launched process must register full `ProcessIdentity` before readiness. No wildcard paths or PATH lookup.

**Dependencies / unresolved questions**
- Exact MySQL config flag set and Laravel serve invocation need owner-local runtime approval/testing.
- Uvicorn argument ordering with `--state-dir` must be verified in the Worker.
- PHP built-in server suitability for the owner's local runtime remains unresolved (D-05).

**Personal-use interpretation [RECOMMENDED]**
Immediate: exactly three loopback services (MariaDB, Laravel, Python Worker) on the owner's machine; no queue, scheduler, team, or tenant service variants. All secret-exclusion rules remain.

**Explicit user approval required:** Yes â€” exact owner-local executable/argument/environment policy.

---

## D-03 â€” MariaDB configuration

**Current verified state [VERIFIED]**
- No MariaDB binary, config file, data directory, account, or database exists in this repository.
- `DbProbeSecret` validates a dedicated probe username and rejects root/app/admin names.
- The probe enforces exactly one `GRANT USAGE ON *.*` row and never connects in tests.
- Spec Â§F mandates a dedicated DB account with a strong generated password and never inheriting XAMPP's empty-password root.

**Available options**
1. Generate a non-secret runtime config file under `%APPDATA%\ApplyMate\` containing datadir, loopback bind address, and allocated port; keep password in DPAPI store only.
2. Pass all settings via command-line arguments.
3. Use environment variables for port/datadir/password.

**Recommended option [RECOMMENDED]**
Option 1. Config file contains only non-secret settings: datadir `<APPDATA>\ApplyMate\database`, `bind-address=127.0.0.1`, allocated port, and no password. Password is supplied only through `ProtectedDbSecrets` at connection time.

**Reason**
Matches USAGE-only least privilege, avoids credential exposure, and keeps mutable state out of program files.

**Security / data-safety implications**
No account, database, file, or credential is created in this stage. Future provisioning must be idempotent and never touch XAMPP or the six preserved queue jobs.

**Dependencies / unresolved questions**
- Exact config key names for the chosen MariaDB build.
- The owner performs DB-side account creation/password changes with a transient admin credential; the helper never stores that admin credential.
- Whether a Windows named pipe is disabled by config.

**Personal-use interpretation [RECOMMENDED]**
Immediate: one dedicated probe account in the owner's local MariaDB; never inherit XAMPP's empty-password root. Deferred: multi-account, customer, or managed-database provisioning.

**Explicit user approval required:** Yes â€” owner-local MariaDB config and credential flow.

---

## D-04 â€” Process ownership and Job Objects

**Current verified state [VERIFIED]**
- `win.rs` has no process-launch, console-signal, or Job Object API.
- `ProcessRegistry` requires exact PID + canonical path + start FILETIME + command hash + role + listener owner for verification.
- No persisted PID or process handle is currently trusted as ownership.

**Available options**
1. One helper-owned Job Object for all managed children, no kill-on-close by default; handles owned for the helper's lifetime.
2. Per-service Job Objects with explicit per-service containment.
3. No Job Object; rely only on process handles and identity re-inspection.

**Recommended option [RECOMMENDED]**
Option 1 initially: a single helper-owned Job Object for grouping/liveness observation, **without** automatic kill-on-helper-crash unless separately approved. All process handles remain helper-owned. On helper crash, assume handles and Job Object are lost; re-enumerate via `ProcessRegistry`/adoption classification and report stale processes without terminating them.

**Reason**
Avoids destructive automatic termination on helper crash, preserves Keep Running behavior, and still gives a future containment point if explicitly approved.

**Security / data-safety implications**
Persisted PID values and old Job Object handles are never proof of ownership. No unknown process is ever terminated. Any kill-on-close policy requires explicit approval.

**Dependencies / unresolved questions**
- Adding `Win32_System_JobObjects` and process-control bindings requires a Cargo feature change.
- Whether kill-on-helper-exit is desired for the owner's local install is a user policy decision.

**Personal-use interpretation [RECOMMENDED]**
Immediate: one helper process on the owner's PC owns all three children. Deferred: cross-machine, multi-helper, or multi-user containment models. "Never trust persisted PID or old Job Object handle" remains mandatory.

**Explicit user approval required:** Yes â€” process-control API/feature additions and owner-local containment policy.

---

## D-05 â€” PHP server shutdown

**Current verified state [VERIFIED]**
- PHP built-in server graceful connection draining is not guaranteed.
- Current code has no console-signal or graceful-stop implementation.
- Forced termination of active requests is prohibited by the approved audit.

**Available options**
1. Attempt a graceful console control event, wait a bounded drain interval, then report unresolved stop for manual handling; never force-kill.
2. Treat the PHP built-in server as non-stoppable while any request is active and disable Stop.
3. Add a custom PHP-side shutdown endpoint (new runtime component, not present).

**Recommended option [RECOMMENDED]**
Option 1. Mark lifecycle Stopping, send a graceful console control signal, wait a bounded interval, revalidate identity, and if still running classify as `stop_pending` with a clear user-facing reason. No forced termination.

**Reason**
Honest behavior for a server with no drain guarantee; preserves request safety and avoids false success.

**Security / data-safety implications**
Active requests are never killed. Stop may fail closed; user data is not discarded.

**Dependencies / unresolved questions**
- Exact console signal supported by the chosen PHP build.
- Bounded drain duration requires owner approval.

**Personal-use interpretation [RECOMMENDED]**
Immediate: safe stop behavior for the owner's local PHP built-in server; no forced termination of active personal requests. Deferred: hosted PHP-FPM or multi-request production server strategies.

**Explicit user approval required:** Yes â€” owner-local graceful-stop semantics and timeout.

---

## D-06 â€” Worker shutdown

**Current verified state [VERIFIED]**
- Worker has `/health/ready`, token authentication, and DPAPI token loading.
- No drain endpoint, task-admission flag, or in-flight task counter exists.
- Existing task behavior is HTTP POST `/tasks` with `X-WORKER-TOKEN`.

**Available options**
1. Add a token-authenticated Worker control endpoint to set a draining flag; `/health/ready` returns not_ready, `/tasks` rejects new work, wait bounded for in-flight tasks, then exit gracefully.
2. Send a console signal to uvicorn and rely on framework graceful shutdown without an explicit drain flag.
3. Wait for external task count from storage; no Worker change.

**Recommended option [RECOMMENDED]**
Option 1, subject to explicit approval. The control endpoint is local-only, token-authenticated, and carries no secret in URLs or logs. Drain steps: remove readiness â†’ close task admission â†’ bounded drain â†’ graceful exit â†’ report. Interrupted drain leaves stale classification, not adoption or forced kill.

**Reason**
Provides explicit readiness removal and task-admission closure, which option 2 cannot prove and option 3 cannot observe.

**Security / data-safety implications**
No secret delivery endpoint is added; the same DPAPI token authenticates control. No in-flight task is killed. No forced termination.

**Dependencies / unresolved questions**
- Worker source change required (separate approval).
- In-flight personal task tracking implementation and drain timeout.

**Personal-use interpretation [RECOMMENDED]**
Immediate: safe shutdown of the owner's personal browser tasks; no per-user or tenant task isolation is needed. Readiness removal, admission closure, bounded drain, and no forced kill remain mandatory.

**Explicit user approval required:** Yes â€” Worker drain endpoint and owner-local behavior.

---

## D-07 â€” Browser Dashboard and Desktop close behavior

**Current verified state [VERIFIED]**
- Spec Â§C.5: dashboard and Desktop share one Laravel backend and database; dashboard exists only while local runtime runs.
- Spec Â§C.5 approves manual startup only; no auto-start/restart.
- O-C2 remains open in the generic spec; the owner's scope correction sets Keep Running as the default for personal use when Desktop closes.

**Available options**
1. Keep Running default; on Desktop close prompt only if Stop is requested; disable Stop while Laravel requests or Browser Dashboard sessions are active unless user explicitly confirms override.
2. Always stop services when Desktop closes.
3. Stop only when shell is sole consumer (requires last-consumer tracking not implemented).

**Recommended option [RECOMMENDED]**
Option 1. Default Keep Running. Stop is disabled or confirmation-gated when active Laravel requests or Browser Dashboard sessions exist. Explicit user confirmation is required before stopping services needed by the dashboard.

**Reason**
Preserves user intent and dashboard availability; avoids introducing unimplemented last-consumer tracking.

**Security / data-safety implications**
No silent service stop. No data discarded. Active request/session detection must not expose secrets.

**Dependencies / unresolved questions**
- Reliable active-session/request source is not identified in current code.
- Desktop shell confirmation UI is outside runtime-manager source.

**Personal-use interpretation [RECOMMENDED]**
O-C2 is resolved for personal use by the owner's Keep Running default. Immediate: prompt only when the owner explicitly requests Stop while dashboard services are active; no last-consumer tracking is required. Deferred: multi-user session tracking or customer-facing close policy.

**Explicit user approval required:** Yes â€” owner confirmation flow for stopping dashboard services.

---

## D-08 â€” IPC lifecycle commands

**Current verified state [VERIFIED]**
- APPLYRM2 allowlist has 7 commands; `start` and `stop` return `NOT_IMPLEMENTED`.
- Authentication, session validation, nonce replay, and 4096-byte frame bounds are implemented and must remain unchanged.
- Request fields are `token`, `session`, `command`, `nonce`; no argument field currently exists.

**Available options**
1. Reuse `start`/`stop` names with an optional non-secret argument field for service selection; extend `status` output with process/readiness classifications.
2. Add service-specific command names (`start-mariadb`, etc.).
3. Keep IPC unchanged and use a separate control channel.

**Recommended option [RECOMMENDED]**
Option 1 with a strict bounded optional argument field (e.g. `A:`) added to the existing parser. Preserve all existing fields, auth order, replay behavior, and frame limits. Status remains read-only and secret-free; process identity fields are exposed only if explicitly approved.

**Reason**
Minimal protocol change; preserves the approved contract names and security pipeline.

**Security / data-safety implications**
No secret in command fields. No private reservation/recovery/quarantine IDs in status. Unknown commands/arguments rejected.

**Dependencies / unresolved questions**
- Exact status fields and whether PID/path/start time are exposed (spec Â§G.2 suggests them; current status is identifier-free).
- Argument grammar and maximum length.

**Personal-use interpretation [RECOMMENDED]**
Immediate: explicit Start, Stop, and Status for the owner's local runtime only; no tenant, organization, or public-client authorization model. All APPLYRM2 protections remain unchanged.

**Explicit user approval required:** Yes â€” owner-local protocol field addition and status schema.

---

## D-09 â€” Singleton behavior

**Current verified state [VERIFIED]**
- `win::acquire_singleton` already provides a per-install named mutex.
- Spec O-B5 is open: adopt/read-only status, block, or kill existing.
- Never terminate an unknown process to enforce singleton behavior.

**Available options**
1. Block: second helper refuses to start with fixed conflict code; existing helper remains owner.
2. Adopt/read-only: second helper connects to existing helper and exposes read-only status.
3. Kill existing helper (prohibited).

**Recommended option [RECOMMENDED]**
Option 1. Second helper exits with a fixed `SINGLETON_CONFLICT` style failure. Desktop clients may query the existing helper via normal authenticated status if the helper is responsive. No termination or adoption of unknown processes.

**Reason**
Simplest safe behavior; avoids process termination and new ownership transfer logic.

**Security / data-safety implications**
No process is killed; no unmanaged process is adopted. Helper ownership stays unambiguous.

**Dependencies / unresolved questions**
- Recovery from an unresponsive helper requires an owner-visible decision, not automatic kill.
- Multiple Desktop launches behavior must align with O-A1.

**Personal-use interpretation [RECOMMENDED]**
Immediate: one helper per install on one PC; Browser Dashboard does not spawn a helper. Second-helper attempts block with a fixed conflict; no termination or adoption. Deferred: multi-machine or multi-owner helper ownership.

**Explicit user approval required:** Yes â€” owner-local singleton behavior (O-B5).

---

## D-10 â€” Runtime state schema

**Current verified state [VERIFIED]**
- `runtime_state.rs` schema is v2 and read-only from the helper.
- `ServiceRecord` already carries `expected_port` and optional `ProcessIdentity`.
- No migration framework exists; unknown schema versions are rejected.

**Available options**
1. No schema change for runtime orchestration; keep process handles/lifecycle phase in memory.
2. Add schema v3 with lifecycle phase and process containment fields; forward-only migration.
3. Store raw handles/PIDs as ownership proof (rejected).

**Recommended option [RECOMMENDED]**
Option 1 for Stage 3C-5. If persisted lifecycle phase becomes necessary, introduce v3 in a separately approved migration that preserves v2 data and never treats stale PID/handle as ownership.

**Reason**
Existing schema already carries identity fields; no evidence requires persistence for correct startup/shutdown. Avoids migration risk.

**Security / data-safety implications**
No state file mutation in this stage. No stale process data becomes authoritative.

**Dependencies / unresolved questions**
- Future crash-recovery UX may need persisted phase; decision deferred.

**Personal-use interpretation [RECOMMENDED]**
Immediate: keep schema v2 and in-memory orchestration state for the owner's local install. Deferred: any v3 migration for richer crash-recovery UX; public or multi-user schema concerns are not current requirements.

**Explicit user approval required:** No for this stage; yes if schema v3 is later proposed.

---

## D-11 â€” Local install layout; public packaging deferred

**Current verified state [VERIFIED]**
- Spec Â§A.3 approves an installer target of `C:\Program Files\ApplyMate\`; Â§E.4 defines version pinning/checksums for redistribution; Â§J records signing/licensing blockers.
- The scope correction defers public installer distribution and commercial licensing/redistribution preparation beyond the owner's own installation.
- No runtime binaries are present in this repository.
- PHP, MariaDB, Python, Playwright/Chromium, WebView2, and Inno Setup redistribution obligations are not verified here and are not required for the owner's own installation now.

**Available options**
1. Define only the owner-local install layout under the approved path, with non-destructive user-data preservation; defer public installer, checksum manifests, signing, and licence review.
2. Prepare public redistribution manifests now without binaries.
3. Download or bundle runtimes now for public distribution (out of scope and prohibited).

**Recommended option [RECOMMENDED]**
Option 1. Keep the approved install/user-data path split and define the minimal owner-local payload layout needed to run ApplyMate on the owner's PC. Public packaging, signing, redistribution licensing, and general customer support remain deferred and are not in the immediate approval checklist.

**Reason**
ApplyMate must first work reliably for one person. Owner-local installation needs a safe layout and user-data preservation, but does not need customer-facing distribution machinery.

**Security / data-safety implications**
No installer or runtime binary is changed now. No download, bundling, or redistribution occurs. User data under `%APPDATA%\ApplyMate\` must be preserved by any local install or uninstall path.

**Dependencies / unresolved questions**
- Exact owner-local runtime payload placement must be confirmed.
- Public licensing/signing blockers remain recorded but deferred, not resolved.

**Personal-use interpretation [RECOMMENDED]**
Immediate: owner-local installation layout only. Deferred: public installer distribution, commercial licensing/review, signing certificate, general support, and multi-customer packaging.

**Explicit user approval required:** Yes â€” owner-local install layout only. Public packaging/licensing is deferred and not requested now.

---

## Consolidated personal-use recommendation summary

| ID | Immediate personal-use direction | Deferred future-product consideration | Approval needed now |
|---|---|---|---|
| D-01 | Owner-local install root with executable-relative resolution and fixed user-data root | Generic public installer payload layout | Yes |
| D-02 | Three loopback services only; typed specs; no secrets in argv/env | Multi-user/tenant service variants | Yes |
| D-03 | One dedicated local MariaDB probe account; DPAPI password only | Managed/multi-account database provisioning | Yes |
| D-04 | One helper owns all children; no kill-on-crash by default | Multi-helper/cross-machine containment | Yes |
| D-05 | Graceful local PHP stop with bounded wait; no forced kill | Hosted PHP-FPM strategies | Yes |
| D-06 | Authenticated Worker drain for personal tasks; no forced kill | Multi-user task isolation | Yes |
| D-07 | Keep Running default; prompt only on explicit Stop | Last-consumer/session tracking for many users | Yes |
| D-08 | Local Start/Stop/Status; APPLYRM2 unchanged | Tenant/organization authorization model | Yes |
| D-09 | One helper per PC; block second helper | Multi-owner helper adoption | Yes |
| D-10 | Keep schema v2; in-memory orchestration state | v3 crash-recovery schema | No |
| D-11 | Owner-local install layout only | Public packaging, licensing, signing, support | Yes (local layout only) |

## Approval checklist â€” personal-use build

Only these owner decisions are needed to build and operate the personal application:

- [ ] D-01 owner-local install root and user-data location
- [ ] D-02 exact local executable/argument/environment policy
- [ ] D-03 local MariaDB config and protected credential flow
- [ ] D-04 Win32 process/Job Object feature addition and local containment policy
- [ ] D-05 owner-local PHP graceful-stop semantics and drain timeout
- [ ] D-06 Worker drain endpoint and timeout for personal tasks
- [ ] D-07 confirmation flow when stopping dashboard services
- [ ] D-08 local IPC argument field and status schema
- [ ] D-09 local singleton behavior (O-B5)
- [ ] D-11 owner-local install layout (public packaging/licensing deferred)

Deferred decisions are intentionally **not** in this checklist. No public release, tenant, subscription, organization, or general customer-support decision is requested now.

Stop and wait for review. Do not begin implementation.
