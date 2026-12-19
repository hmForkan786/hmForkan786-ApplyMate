# Stage 3C-5M — Controlled Runtime Integration Test Plan

**Status: PLAN ONLY — no integration test executed, no process launched**
**Date:** 2026-11-20
**Authority:** current source files under `runtime-manager/src`, `worker/`, Laravel `app/`, `routes/`, `config/`, and the approved contracts in `project-management/documentation/` and prior stage reports.

---

## 1. Purpose and scope

Define a bounded, owner-approved integration test plan for the completed ApplyMate Runtime Manager lifecycle: Start (3C-5H), Job Object ownership (3C-5I), quarantine (3C-5I-R1), Stop (3C-5J/3C-5J-R1), and the 3C-5K/3C-5L corrections.

This stage performed read-only inspection and file-existence checks only. No service, database, browser, queue, process, secret or configuration was created, launched, changed or terminated.

---

## 2. Current source authority (key references)

| Area | Source |
|---|---|
| Install root / payload layout | `runtime-manager/src/install_layout.rs:21-62` (`DEFAULT_INSTALL_ROOT = C:\Program Files\ApplyMate`, `runtime\mariadb\bin\mysqld.exe`, `runtime\php\php.exe`, `runtime\python\python.exe`, `app\backend`, `app\worker`), validation at `:338-380` |
| User data / state | `install_layout.rs:150-157` (`%APPDATA%\ApplyMate`), `state.rs:25-30` (`<APPDATA>\ApplyMate\runtime-state`); `--state-dir` CLI override exists for `serve` and provisioning |
| Service launch specs | `service_spec.rs:238-305` — MariaDB `--defaults-file`, Laravel `php -c <php.ini> artisan serve --host 127.0.0.1 --port <port>`, Worker `python -m launcher --state-dir … --host 127.0.0.1 --port …`; Laravel receives only `APPLYMATE_RUNTIME_CONTROL_HASH` (digest, not credential) |
| Ports | `port_alloc.rs:51-55` — MariaDB 3307–3317, Laravel 8080–8090, Worker 8100–8110 |
| Preflight | `runtime_preflight.rs:189+` — fresh, fail-closed, consolidated items; `laravel.runtime_control_credential` is Required; pagination/snapshot in `:260+` |
| IPC | `protocol.rs:14-45,94-155,190-384` — `APPLYRM2`, 4096-byte bound, `O:`/`L:`/`P:` fields, allowlist incl. `start`/`stop` |
| Start / Stop | `server.rs:629+`, `:725+`; `start_lifecycle.rs`, `stop_lifecycle.rs` |
| Identity / ownership | `identity.rs`, `process_registry.rs`, `adoption.rs`, `inspect.rs`, `job_object.rs`, `quarantine.rs` |
| MariaDB identity/shutdown | `mariadb_identity.rs`, `db_shutdown.rs` (fixed `SHUTDOWN` SQL, `PortMismatch`, isolation gate) |
| Secrets / provisioning | `protected_secret.rs:65-95` (4 kinds), `provisioning.rs:105-112` (`provision-worker-token`, `provision-db-probe`, `provision-runtime-control`, `provision-db-shutdown`, `provision-db-shutdown-account`, `provision-status`) |
| Worker contracts | `worker/main.py` — `/health`, `/health/ready`, `/tasks`, `/control/status|drain|exit`; `worker/launcher.py` — programmatic Uvicorn; `worker/requirements.txt` pins |
| Laravel contracts | `routes/api.php` — `/api/v1/health`, `/up`, `/api/v1/runtime/*`; `app/Http/Middleware/TrackRuntimeActivity.php`; `app/Support/RuntimeActivity.php`; `app/Support/PhpSelfExit.php`; `resources/js/services/runtimeLease.ts` |
| Requirements reference | `project-management/documentation/system-requirements-and-diagnostics.md` |

---

## 3. Isolated test environment

### 3.1 Required isolation properties

| Property | Requirement |
|---|---|
| Install root | Disposable, short path outside the repository and outside `C:\Program Files\ApplyMate` unless owner provides a dedicated test root; no reparse points; must contain the 8 required directories and 3 executables (`install_layout.rs:45-62`). |
| User data | Disposable `APPDATA` for the helper process only, so `%APPDATA%\ApplyMate\` resolves to the test data tree. This is a **process-scoped environment override** requiring explicit approval; do not change system/user environment globally. |
| State dir | Pass `--state-dir <test>\runtime-state` to `serve` and every provisioning command; never use the real user's state. |
| MariaDB | Packaged MariaDB 10.11 instance under the test install root, dedicated data dir under test user data, loopback port from 3307–3317, **never port 3306**, verified identity record matching the isolated instance. No XAMPP process or socket. |
| Database | A database inside the isolated instance (e.g. `applymate`) is acceptable only because the instance is isolated; the existing development `applymate` database must not be contacted. Prove separation by executable path, config path, port and `SELECT VERSION()` identity before any provisioning. |
| Laravel | Packaged PHP 8.4 CLI + required extensions + `artisan`, `vendor/autoload.php`, `public/index.php`, built SPA manifest under the test install root. |
| Worker | Packaged Python 3.12 + pinned venv (`fastapi 0.115.0`, `uvicorn 0.30.6`, `playwright 1.47.0`, `httpx 0.27.2`, `pydantic 2.9.2`, `python-dotenv 1.0.1`) under the test install root; `main.py`/`launcher.py`/`protected_token.py`. |
| Browser | Matching Playwright Chromium payload if `/tasks` is exercised; otherwise skip browser tasks and use readiness/control endpoints only. |
| Secrets | Fresh `install.id` + control token in the test state dir; DPAPI-protected `worker_token.v1.bin`, `runtime_control.v1.bin`, `db_probe.v1.bin`, `db_shutdown.v1.bin`; DB probe account strictly USAGE-only; shutdown account only `SHUTDOWN`. |
| Queue jobs | The six pending jobs in the existing development database are out of scope and must not be read, retried, deleted or altered. The isolated database starts empty except for owner-approved schema. |

### 3.2 Missing prerequisites verified in this stage

| Prerequisite | Current state |
|---|---|
| `C:\Program Files\ApplyMate` | **Absent** |
| `%APPDATA%\ApplyMate` (`C:\Users\Admin\AppData\Roaming\ApplyMate`) | **Absent** |
| Packaged `mysqld.exe`, `php.exe`, `python.exe` at canonical paths | **Absent** |
| `app/backend/artisan`, `vendor/autoload.php`, `public/index.php`, built SPA manifest at canonical path | **Absent** |
| `app/worker/main.py`, `launcher.py`, pinned venv at canonical path | **Absent** |
| DPAPI secrets / install id / control token | **Absent** in a dedicated test state dir |
| `my.ini`, `php.ini`, MariaDB identity record | **Absent** |
| Playwright Chromium payload | **Absent** at canonical path |
| POC directories | Partial payloads exist under `project-management/poc/runtime/` (PHP/MariaDB in POC1, Python in POC4/6/7), but are **not** an approved canonical install layout; do not move, copy or modify them without separate owner approval. |

**Conclusion:** no integration test can begin until the owner supplies an approved isolated payload tree and credentials. No installation/download is authorized by this plan.

---

## 4. Start test plan

All Start tests use a freshly authenticated APPLYRM2 session (`hello`), fresh `preflight`, then `start`. Expected result JSON is bounded and secret-free; `START_OK` requires every service ready.

| # | Test | Preconditions | Action | Expected / safe failure | Evidence | Cleanup | Approval class |
|---|---|---|---|---|---|---|---|
| S1 | Fresh preflight | Helper serving with test install root/state; no cached snapshot | `preflight` with `O:0,L:8`, follow `next_offset`/snapshot pages | All Required items Ready; `overall=ready`; no service blocked; no secrets; snapshot IDs session-bound | paged JSON, snapshot IDs, component IDs | None | Read-only |
| S2 | MariaDB isolated startup | S1 Ready; identity record present; probe credential valid | `start` | MariaDB launched from `<root>\runtime\mariadb\bin\mysqld.exe`, loopback allocated port, exact identity verified, Job Object assigned, readiness DB probe healthy | helper log `process_created`, `process_identity_verified`, `readiness_succeeded`; registry verification; listener owner | Graceful Stop (owner-approved) | Runtime launch |
| S3 | Laravel startup | MariaDB ready | same Start sequence after S2 | PHP launched with `-c <test>\php\php.ini artisan serve --host 127.0.0.1 --port <port>`; `/up`, `/api/v1/health`, SPA assets pass; control hash env present (digest only) | health probe result, process identity, listener owner | Graceful Stop | Runtime launch |
| S4 | Worker startup | Laravel ready | same Start sequence | Python launched with `-m launcher --state-dir …`; `/health/ready` with protected token returns `ready`; in-flight 0 | readiness result, process identity | Graceful Stop | Runtime launch |
| S5 | Dependency ordering | Fresh runtime | single `start` | order MariaDB → Laravel → Worker; no dependent launched before dependency readiness | log event order + per-service records | Graceful Stop | Runtime launch |
| S6 | Identity + Job Object | S2–S4 | inspect evidence after each launch | PID+path+start FILETIME+command hash+listener owner match; all three in one helper Job Object; `LimitFlags=0` no kill-on-close | process registry snapshots, Job Object config evidence, log | None | Read-only |
| S7 | Shared Start/Stop guard | Runtime Running | issue two concurrent `start`; then `start` during `stop` | second Start `START_IN_PROGRESS`; Start during Stop `START_IN_PROGRESS`; no duplicate processes | IPC responses, process count | None | Read-only/controlled |
| S8 | Dashboard lease registration | Authenticated browser session on test Laravel | open dashboard in two tabs | two opaque leases registered via `/api/v1/runtime/session/register`; heartbeats refresh; activity snapshot reports leases; no Sanctum ID in logs | backend activity file/status JSON, browser network log (no tokens) | release via endpoint on logout | User/browser action |

**Failure behavior:** any Required preflight failure blocks its service; a missing runtime-control credential blocks Laravel and its dependent Worker (`runtime_preflight.rs` control item); partial start returns `START_PARTIAL` with accurate per-service states; no process is killed or auto-retried.

---

## 5. Stop test plan

Bounded expectations: Worker drain ≤ **5 min**, Laravel drain ≤ **30 s**, MariaDB SQL shutdown bounded by connect/read timeout plus exit-verification window. All Stop tests require Stop control credential provisioned and an explicit owner-confirmed request (D-07 Keep Running default).

| # | Test | Preconditions | Action | Expected | Evidence | Cleanup | Approval class |
|---|---|---|---|---|---|---|---|
| T1 | Initial activity gate | Running with zero active requests/leases/tasks | `stop` | full activity observation clear; proceeds to Worker drain | activity snapshot in log | n/a | Graceful shutdown |
| T2 | Active HTTP request blocks | one long ordinary Laravel request in flight | `stop` | `STOP_BLOCKED` reason `laravel_requests_active`; no service stopped | request id/count (no body), IPC result | finish request normally | Graceful shutdown |
| T3 | Active Dashboard lease blocks | one live lease | `stop` | `STOP_BLOCKED` reason `dashboard_sessions_active` | activity snapshot | release lease | Graceful shutdown |
| T4 | Worker drain + in-flight completion | one accepted `/tasks` task | `stop` | `/control/drain` closes admission; task completes; `in_flight→0`; state `drained` | worker status JSON, task completion log | none | Graceful shutdown |
| T5 | Worker graceful exit | Worker drained | continue Stop | `/control/exit` accepted; Uvicorn `should_exit`; process exit verified by identity gate; no kill | exit response, registry Stale evidence | none | Graceful shutdown |
| T6 | Laravel drain + self-exit | Worker verified stopped | continue Stop | Laravel drain returns `drained`; requests zero; `/exit` response delivered before scheduled CTRL_BREAK; PHP exit verified | response body, registry Stale evidence | none | Graceful shutdown |
| T7 | MariaDB SQL shutdown | Worker+Laravel verified stopped, activity clear, identity/port match | continue Stop | `SHUTDOWN` over loopback with dedicated credential; process exit verified; no password in logs | SQL path evidence (no password), registry Stale | none | Graceful shutdown |
| T8 | Independent exit verification | after each exit request | observe `status`/registry | no service reported stopped until exact identity verification returns Stale | status JSON, identity evidence | none | Read-only |
| T9 | Activity rechecks after exits | after Worker/Laravel exits | continue Stop | recheck excludes only independently stopped services; still-running service activity still checked; changed activity blocks next step | `stop_activity_recheck_failed` logs, reasons | n/a | Read-only |
| T10 | Final STOP_OK consistency | all three verified stopped, no quarantine | complete Stop | `STOP_OK`, lifecycle `Stopped`, `all_stopped:true`, empty quarantine | IPC result JSON, status JSON | none | Graceful shutdown |

---

## 6. Failure and recovery scenarios (isolated only)

Never simulate failure with termination or forced kill. Use injected faults/disposable fixtures only.

| Scenario | Method (no kill) | Expected result | Evidence |
|---|---|---|---|
| Worker drain timeout | Withhold task completion in test task until bound expires | `STOP_PENDING` + `Degraded`; no exit request; no kill | timing log, reason `worker_drain_timeout` |
| Laravel self-exit timeout | Withhold activity drain (keep zero real work but suspend exit acknowledgment via test fixture) | `STOP_PENDING` + `Degraded`; MariaDB not stopped | reason `laravel_drain_timeout` / `laravel_exit_unverified` |
| MariaDB shutdown failure | Wrong shutdown credential in **isolated** instance or identity mismatch fixture | `STOP_PENDING` + `Degraded`; process left running | reason `mariadb_shutdown_failed` / identity codes |
| PID identity mismatch | Replace process identity record in test registry with stale start time | action rejected; no shutdown/assignment | `identity_verification_failed` |
| Job Object assignment failure | Inject assignment failure at launcher seam | child quarantined, handle retained, service not managed | quarantine record, `unmanaged_child` |
| Quarantined live child | Create via assignment-failure fixture | Stop blocked `unmanaged_child_present`; Start for that service blocked | quarantine snapshot |
| Helper IPC disconnect | Close client mid-Start/Stop | guard released, handles retained, lifecycle state preserved; no orphaned duplicate | server logs, process count |
| Helper crash/restart | Stop/start helper process in test (owner-approved) | no persisted PID trusted; Stop fails closed; stale processes not adopted/killed | singleton conflict evidence, registry empty |
| Unknown activity | Make activity source return Unknown | Stop blocked/pending; never zero activity | reason `activity_unknown` |
| Duplicate Start/Stop | concurrent duplicate IPC requests | `START_IN_PROGRESS` / `STOP_BLOCKED operation_in_progress` | IPC responses |
| Partial startup | Missing Worker payload in isolated root | `START_PARTIAL`; MariaDB/Laravel retained, no auto-stop | per-service result |
| Partial shutdown | Laravel exit timeout after Worker stopped | `STOP_PENDING` + `Degraded`; MariaDB running | per-service result |
| Stale dashboard lease | Stop heartbeats past typed TTL | activity Unknown; Stop blocked | activity snapshot state `unknown` |

---

## 7. Data, cleanup and rollback

| Item | Created data | Cleanup method | Automatic? |
|---|---|---|---|
| Disposable install root | copied owner-provided payloads, configs | owner-approved removal of the disposable tree after evidence archived; never delete source/POC | No |
| Disposable user data / state | `install.id`, token, DPAPI secrets, `my.ini`, `php.ini`, activity JSON, identity record, logs | owner-approved removal of the disposable data tree; preserve logs/evidence | No |
| Isolated MariaDB data | dedicated data dir under test user data | graceful SQL shutdown; retain data dir for evidence until owner approves disposal | No |
| Database schema | owner-approved schema/migrations in isolated instance only | no `migrate:fresh`, `db:wipe`, `DROP`, `TRUNCATE`; no destructive command | No |
| Queue jobs | none in isolated instance | do not touch development queue or its six pending jobs | n/a |
| Process handles | helper-owned Child handles and Job Object | graceful shutdown only; helper exit does not kill children | Yes for handle release, no kill |
| Evidence | logs, IPC responses, snapshots, activity JSON copies | archive with run ID; preserve | No deletion |

No cleanup command is authorized by this plan; every cleanup action requires explicit owner approval.

---

## 8. Owner approval boundaries

| Class | Examples | Approval now? |
|---|---|---|
| Read-only checks | file existence, `preflight`, `status`, `health`, `logs`, identity inspection | Covered by this plan; no process launch |
| Local isolated file creation | disposable install/data dirs, copy owner-provided payloads, generate non-secret configs | **Separate approval required** |
| Process-scoped `APPDATA` override | run helper with test-specific env to isolate user data | **Separate approval required** |
| Runtime process launch | helper `serve`, MariaDB, PHP, Python | **Separate approval required** |
| Database account provisioning | probe/shutdown accounts in isolated instance only; transient admin credential via echo-suppressed stdin | **Separate approval required** |
| Runtime database changes | migrations/seed in isolated instance | **Separate approval required** |
| Worker task execution | `/tasks` with Playwright browser | **Separate approval required** |
| Graceful service shutdown | `stop` with authenticated, owner-confirmed request | **Separate approval required** |
| Any cleanup/removal | disposable dirs after evidence archive | **Separate approval required** |

No approval is granted by this document. It is a plan only.

---

## 9. Go / no-go criteria

**Go only when all are true:**
1. Owner-provided isolated payload tree exists at approved paths and passes `InstallLayout` validation.
2. Test-specific `APPDATA`/state dirs are approved and contain fresh `install.id`, control token and all four DPAPI secrets.
3. Fresh preflight reports all Required items Ready for MariaDB, Laravel and Worker, including `laravel.runtime_control_credential`.
4. MariaDB identity record, `my.ini`, `php.ini`, Worker venv and pinned dependencies are present and version-verified; isolated instance identity is proven and XAMPP/dev endpoint is excluded by path, port and identity.
5. Start/Stop guard and singleton behavior are verified in mock tests (already done) and an owner-approved abort/rollback procedure is in place.
6. No operation touches XAMPP, the existing `applymate` database, the six pending queue jobs, POC directories or real user data.

**No-go if any prerequisite is missing, identity cannot be verified, or approval for launch/provisioning/shutdown is not explicit.**

---

## 10. Scope compliance and stop point

This stage only inspected sources and file existence. It did not launch, drain, signal, stop or terminate any process; did not access databases, secrets, queue jobs, `.env`/`.qodo`; did not install anything; did not change Windows/Git settings, POC directories, source, tests or prior reports. No `migrate:fresh`, `db:wipe`, `DROP`, `TRUNCATE` or broad deletion is proposed or executed.

**Stop point:** plan complete. Awaiting explicit owner approval before any integration test or environment preparation.
