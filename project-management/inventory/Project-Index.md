# ApplyMate Project Index

**Generated:** 2026-11-20
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Branch / HEAD:** `main` / `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Git state at generation:** staged 0, tracked modified 16, untracked 39,065 (nothing committed or staged by this indexing task)

This is a navigation index only. It does not modify source, configuration, reports or runtime data.

---

## 1. Product shape

ApplyMate is a personal-use-first, local-first Windows 11 application:

- **Laravel 12 backend** — job discovery, applications, resumes, AI assistance, auth/session, health endpoint, runtime activity/control APIs.
- **Vue 3 / Vite SPA dashboard** — canonical sources in `frontend/src/`, mirrored legacy/root build inputs in `resources/js/` (root `vite.config.js` uses `resources/js/app.js` and `resources/css/app.css`).
- **Python Worker** — FastAPI/Uvicorn browser-worker service with protected-token auth, readiness, drain/status/exit control endpoints and Playwright.
- **Rust Runtime Manager** — authenticated local IPC helper; Start/Stop lifecycle, port allocation, process identity, Job Object ownership, quarantine, preflight, protected secrets.
- **Tauri shell** — `src-tauri/` scaffold; no Tauri UI/window handler integration implemented in lifecycle stages.

---

## 2. Top-level layout

| Path | Purpose |
|---|---|
| `app/`, `bootstrap/`, `config/`, `database/`, `routes/`, `storage/`, `artisan`, `composer.json`, `composer.lock` | Root Laravel application (development/canonical runtime source) |
| `backend/` | Installable backend payload copy used by the isolated install layout (`artisan`, `vendor/`, `public/build`, etc.) |
| `frontend/`, `resources/`, `vite.config.js`, `package.json`, `package-lock.json` | Vue/Vite SPA sources and build inputs |
| `worker/` | Python Worker service (`main.py`, `launcher.py`, `protected_token.py`, `requirements.txt`, `test_control.py`) |
| `runtime-manager/` | Rust helper source, tests, `Cargo.toml` |
| `src-tauri/` | Tauri 2 desktop shell scaffold (`Cargo.toml`, `tauri.conf.json`, `build.rs`) |
| `tests/`, `phpunit.xml` | PHPUnit tests for backend |
| `vendor/`, `node_modules/` | Installed dev dependencies (not runtime payload authority) |
| `public/` | Built SPA output / public entry point |
| `project-management/` | Documentation, reports, inventories, POC and reserved workspace dirs |
| `.env`, `.env.example`, `.qodo/`, `.opencode/`, `.git/` | Local config / tool state — do not modify as part of normal indexing |
| `docs/` | Retained empty/legacy shell |

---

## 3. Runtime Manager (`runtime-manager/`)

### 3.1 Entry points and transport
- `src/main.rs` — CLI: `provision*`, `serve` with `--install-root`, `--state-dir`, pipe/timeouts.
- `src/server.rs` — named-pipe server, dispatch for `hello`, `ping`, `status`, `health`, `logs`, `preflight`, `start`, `stop`.
- `src/protocol.rs` — APPLYRM2 framing, token/session/nonce fields, `O:`/`L:`/`P:` pagination, 4096-byte bound.
- `src/auth.rs`, `src/replay.rs` — authentication and replay protection.

### 3.2 Install, ports, preflight
- `src/install_layout.rs` — canonical roots and payload validation.
- `src/service_spec.rs` — typed MariaDB/Laravel/Worker launch specs, control-hash digest env.
- `src/port_alloc.rs`, `src/port.rs` — allocator ranges and listener inspection.
- `src/preflight.rs`, `src/runtime_preflight.rs`, `src/mariadb_config.rs`, `src/php_config.rs`, `src/python_config.rs` — unified and per-service diagnostics, snapshots, required control credential.
- `src/mariadb_identity.rs` — canonical non-secret MariaDB identity record.

### 3.3 Process lifecycle and ownership
- `src/start_lifecycle.rs` — ordered Start: MariaDB → Laravel → Worker, preflight gate, identity capture, quarantine.
- `src/stop_lifecycle.rs` — ordered Stop: Worker → Laravel → MariaDB, activity rechecks, `STOP_*` outcomes.
- `src/orchestration.rs`, `src/lifecycle.rs` — canonical lifecycle state machine; `Stopping → Degraded` supported.
- `src/startup_plan.rs` — plan manager, reservations, recovery/quarantine of plans.
- `src/job_object.rs` — one helper-owned Job Object, `LimitFlags=0` no-kill policy.
- `src/quarantine.rs` — unmanaged child retention and duplicate-launch blocking.
- `src/operation_guard.rs` — shared atomic Start/Stop guard.
- `src/process_registry.rs`, `src/identity.rs`, `src/inspect.rs`, `src/adoption.rs` — exact identity verification and freshness gate.

### 3.4 Probes, secrets and Windows bindings
- `src/readiness.rs`, `src/laravel_probe.rs`, `src/worker_probe.rs`, `src/db_probe.rs` — service-specific health evidence.
- `src/db_shutdown.rs` — isolated-instance verification, least-privilege `SHUTDOWN` account statements and executor.
- `src/control_client.rs` — loopback Laravel/Worker control HTTP adapters.
- `src/activity.rs` — fail-closed activity snapshot contract with verified-stopped exclusion.
- `src/protected_secret.rs`, `src/runtime_secrets.rs`, `src/provisioning.rs` — DPAPI secret kinds and provisioning commands.
- `src/win.rs`, `src/state.rs`, `src/logging.rs` — Win32 wrappers, state-dir helpers, secret-free logging.

### 3.5 Tests
`runtime-manager/tests/`: `identity.rs`, `install_layout.rs`, `ipc.rs`, `mariadb_config.rs`, `php_config.rs`, `protected_secret_e2e.rs`, `python_config.rs`, `runtime_preflight.rs`.

---

## 4. Worker (`worker/`)

- `main.py` — FastAPI app: `/health`, `/health/ready`, `/tasks`, `/control/status`, `/control/drain`, `/control/exit`; in-flight counter and drain state.
- `launcher.py` — programmatic Uvicorn server; attaches `should_exit` for graceful self-exit.
- `protected_token.py` — DPAPI worker-token reader mirroring the Rust envelope.
- `requirements.txt` — exact pins: fastapi 0.115.0, uvicorn 0.30.6, playwright 1.47.0, httpx 0.27.2, pydantic 2.9.2, python-dotenv 1.0.1.
- `test_control.py` — dependency-stubbed focused unit tests for control state.

---

## 5. Laravel backend

### Canonical source
- Root app: `app/`, `bootstrap/app.php`, `config/`, `routes/api.php`, `routes/web.php`, `artisan`.
- Health: `app/Http/Controllers/Api/V1/HealthController.php`; routes `/up`, `/api/v1/health`.
- Runtime activity: `app/Support/RuntimeActivity.php`, `app/Http/Middleware/TrackRuntimeActivity.php`, `app/Support/PhpSelfExit.php`.
- Runtime control: `app/Http/Controllers/Api/V1/RuntimeControlController.php`, routes under `/api/v1/runtime/*`.
- Auth/session: Sanctum stateful API, database sessions (see `config/sanctum.php`, `config/session.php`).
- Installable payload: `backend/` with vendor and built SPA.

### SPA lease producer
- `resources/js/services/runtimeLease.ts` (mirrored in `frontend/src/services/runtimeLease.ts`) registers/heartbeats/releases opaque per-tab lease via authenticated API.
- `resources/js/stores/auth.ts` (mirrored) starts/releases the lease with session lifecycle.

---

## 6. Project management workspace (`project-management/`)

| Directory | Purpose |
|---|---|
| `documentation/` | Canonical specs, audits, decisions, requirements (12 files) |
| `reports/` | Stage reports from 3C-5H through 3C-5O (11 files) |
| `inventory/` | File inventory, organization report, relocation manifest, W-02/W-03 investigations |
| `poc/runtime/` | Relocated POC payload trees (audit only; not approved for reuse) |
| `archive/`, `backups/`, `builds/`, `logs/`, `research/` | Reserved shells |

### Stage report chain
1. `Stage-3C-5H-Start-Lifecycle-Integration.md` — Start lifecycle.
2. `Stage-3C-5I-Job-Object-Ownership.md` — Job Object ownership.
3. `Stage-3C-5J-P0-Stop-Prerequisite-Contracts.md` — Stop contract design.
4. `Stage-3C-5J-Stop-Lifecycle-Integration.md` (+R1 section) — Stop lifecycle and PHP self-exit.
5. `Stage-3C-5K-Lifecycle-Integration-Audit.md`, `Stage-3C-5K-R1-Lifecycle-Readiness-Corrections.md`.
6. `Stage-3C-5L-End-to-End-Readiness-Audit.md`, `Stage-3C-5L-R1-Lifecycle-Readiness-Corrections.md`.
7. `Stage-3C-5M-Controlled-Integration-Test-Plan.md` — approved test plan.
8. `Stage-3C-5N-Environment-Preparation.md` — isolated dirs/templates.
9. `Stage-3C-5O-Runtime-Package-Acquisition.md` — official package acquisition.

---

## 7. Isolated integration test environment (outside repository)

`C:\ApplyMate-Integration-Test` — prepared in 3C-5N/3C-5O with official MariaDB 10.11.20, PHP 8.4.28, Python 3.12.10 embeddable, pinned wheelhouse, Playwright Chromium r1134, and filtered backend/Worker payloads. Contains `ACQUISITION-MANIFEST.md` and `MANIFEST.md`. No service has been started there; no credentials or database initialized.

---

## 8. Current readiness summary

- **Implemented/mock-tested:** Start, Stop, Job Object, quarantine, preflight, secret providers, identity, activity, MariaDB shutdown channel, Worker control endpoints.
- **Prepared but not executed:** isolated runtime packages and payloads.
- **Still required before integration tests:** owner-approved credential provisioning, MariaDB initialization/accounts, Python wheel installation, helper build/copy, then controlled Start/Stop tests per 3C-5M.

See `project-management/reports/Stage-3C-5O-Runtime-Package-Acquisition.md` for the current go/no-go boundary.

---

## 9. Quick navigation commands

```text
# Runtime lifecycle
runtime-manager/src/server.rs
runtime-manager/src/start_lifecycle.rs
runtime-manager/src/stop_lifecycle.rs

# Diagnostics and contracts
project-management/documentation/system-requirements-and-diagnostics.md
project-management/reports/Stage-3C-5O-Runtime-Package-Acquisition.md

# Integration test environment
C:\ApplyMate-Integration-Test\ACQUISITION-MANIFEST.md
project-management/reports/Stage-3C-5M-Controlled-Integration-Test-Plan.md
```

No source, test, configuration, Git or runtime file was changed to create this index.
