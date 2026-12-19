# ApplyMate Priority 4 — Current-Source Installer Architecture Research

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research. No implementation, build, installer execution, database/port access or runtime modification.
**Status:** RESEARCH COMPLETE

---

## 1. Executive summary

The current source describes a working **local desktop architecture**, not a self-contained installer product. The shipping path is: Tauri shell (`ApplyMate.exe`) → Runtime Manager helper over a named pipe → five locally supervised services (MariaDB, Laravel, Python worker, queue worker, scheduler) → Vue SPA served from Laravel. All binding is loopback.

The authoritative backend is `backend/` (41 migrations, 4 providers including `AiSafetyServiceProvider`); the repository-root Laravel tree (12 migrations, 3 providers) is stale. The authoritative frontend is `frontend/`; root `resources/js` and `public/build` are stale duplicates. Tauri bundling is disabled (`bundle.active=false`); the only installer sources are external NSIS scripts, and both are copy-only and stale. A clean Git checkout would not contain the Runtime Manager, installer, Tauri shell or the worker's launcher/token reader — all untracked.

**Conclusion:** the runtime architecture is largely module-ready; the installer/packaging layer is not.

---

## 2. Files inspected (representative, all under HEAD above)

- Repository root: `composer.json`, `composer.lock`, `package.json`, `vite.config.js`, `artisan`, `bootstrap/`, `config/`, `routes/`, `resources/`, `public/build/`.
- Backend: `backend/composer.json`, `backend/composer.lock`, `backend/bootstrap/{app,providers}.php`, `backend/config/{app,database,cache,session,queue,logging,filesystems,services,runtime,updates}.php`, `backend/routes/{api,console}.php`, `backend/app/Providers/{RuntimeDatabaseConfigServiceProvider,RuntimeAppKeyServiceProvider}.php`, `backend/app/Services/{RuntimeConfigClient,PipeRuntimeAppKeyClient,BackupService,RestoreService}.php`, `backend/app/Support/RuntimeActivity.php`, `backend/app/Jobs/*`, `backend/database/migrations/*` (41), `backend/storage/*`, `backend/public/build/*`.
- Frontend/Tauri: `frontend/package.json`, `frontend/vite.config.ts`, `frontend/tsconfig.json`, `frontend/src/services/{api,runtime,auth}.ts`, `frontend/src/config/api.ts`, `frontend/src/bootstrap.ts`, `frontend/src/router/index.ts`, `frontend/.env.example`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/src/{lib.rs,helper_lifecycle.rs,main.rs}`, `src-tauri/capabilities/default.json`, `src-tauri/icons/`.
- Runtime Manager: `runtime-manager/Cargo.toml`, `runtime-manager/src/*.rs` (58 files, notably `install_layout.rs`, `service_spec.rs`, `port_alloc.rs`, `state.rs`, `identity.rs`, `inspect.rs`, `start_lifecycle.rs`, `stop_lifecycle.rs`, `server.rs`, `app_key_auth.rs`, `control_pipe_auth.rs`, `protected_secret.rs`, `runtime_secrets.rs`, `mariadb_config.rs`, `mariadb_identity.rs`, `mariadb_bootstrap.rs`, `first_run_complete.rs`, `migration_caller.rs`, `job_object.rs`, `process_registry.rs`, `readiness.rs`, `quarantine.rs`, `command_supervision.rs`, `recovery.rs`, `php_config.rs`, `python_config.rs`, `logging.rs`, `win.rs`).
- Worker: `worker/main.py`, `worker/requirements.txt`, `worker/launcher.py`, `worker/protected_token.py`, `worker/docs/health-ready-token.md`, `worker/tests/*`, `worker/.venv/pyvenv.cfg`.
- Installer: `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `installer/ApplyMate.iss`, built setup EXEs.
- Reports/docs were read only as corroboration, never as proof over code.

---

## 3. Current-source architecture map (verified behavior)

```mermaid
flowchart TD
  U[User starts ApplyMate.exe] --> S[Tauri shell src-tauri/src/lib.rs]
  S --> H{Helper alive? helper_lifecycle.rs}
  H -- no --> SP[Spawn ApplyMate.RuntimeManager.exe serve]
  H -- yes --> V[verify_owner: path, PID, FILETIME, cmd hash]
  SP --> P[Named pipe ApplyMate.RuntimeManager.install_id]
  V --> P
  S --> ST[status command -> role=laravel, port 8080-8090]
  ST --> WV[WebviewUrl::External http://127.0.0.1:port/]
  P --> RM[Runtime Manager server.rs]
  RM --> M1[MariaDB 3308-3317 / first-run 3313]
  RM --> L1[Laravel php -S 127.0.0.1:8080-8090]
  RM --> W1[Python worker 8100-8110]
  RM --> Q1[queue:work database]
  RM --> C1[schedule:work]
  L1 --> SPA[backend/public/build via @vite]
  SPA --> API[same-origin /api/v1, /sanctum, /up]
  Q1 --> API
  C1 --> API
  API --> DB[(MariaDB loopback)]
  W1 -->|HTTP POST /tasks + X-WORKER-TOKEN| API
  API -->|RunBrowserTask| W1
```

### Component status

| Component | Status | Evidence |
|---|---|---|
| Vue 3 SPA + production build | IMPLEMENTED | `frontend/package.json`, `frontend/vite.config.ts:38-41`, `backend/public/build/manifest.json` |
| Same-origin API, CSRF, health wait | IMPLEMENTED | `frontend/src/config/api.ts`, `src/services/api.ts`, `src/services/auth.ts` |
| Tauri shell + 7 IPC commands | IMPLEMENTED | `src-tauri/src/lib.rs:273-301,381-419` |
| Helper identity verification + APPLYRM2 protocol | IMPLEMENTED | `src-tauri/src/helper_lifecycle.rs:113-155`, `runtime-manager/src/protocol.rs` |
| Five managed services | IMPLEMENTED | `runtime-manager/src/service_spec.rs:347-456`, `start_lifecycle.rs` |
| Protected APP_KEY/DB config pipe + DPAPI | IMPLEMENTED | `runtime-manager/src/server.rs:264,553-641`, `protected_secret.rs`, backend runtime providers |
| First-run provisioning + migrations | IMPLEMENTED | `runtime-manager/src/first_run_complete.rs:372-425,900-971` |
| Backup/restore services | IMPLEMENTED (packaged PATH caveat) | `backend/app/Services/{BackupService,RestoreService}.php` |
| Tauri bundling | PARTIAL / DISABLED | `src-tauri/tauri.conf.json:16-20` (`bundle.active=false`) |
| External NSIS installer | PARTIAL / STALE | `installer/ApplyMate.nsi`, `ApplyMate-UserTest.nsi` |
| Inno Setup draft | BROKEN | `installer/ApplyMate.iss:56-61` foreign text |
| Auto-start / Windows service | MISSING (by design) | no service/schtasks/Run key found; spec forbids |
| Repair CLI | MISSING (library only) | `runtime-manager/src/recovery.rs`, `adoption.rs` not wired to CLI |
| Production payload directories in repo | MISSING | no `runtime/php`, `runtime/mariadb`, `runtime/python` |
| Version control completeness | MISSING | `runtime-manager/`, `installer/`, `src-tauri/`, worker helpers untracked |

---

## 4. Laravel backend packaging (verified)

- Authoritative tree: `backend/`; staged at `<install>\app\backend`. Evidence: `runtime-manager/src/install_layout.rs:43-49` (`LARAVEL_WORKDIR_REL=r"app\backend"`), `runtime-manager/tests/runtime_preflight.rs:36-51` requires `app/backend/artisan`, `vendor/autoload.php`, `public/index.php`, `public/build/manifest.json`. Root tree is a 12-migration subset.
- PHP: `backend/composer.json` declares `^8.2`, but locked Symfony packages require `>=8.4.1`; `runtime-manager/src/php_config.rs:16-21` approves PHP 8.4 with a 16-extension allowlist including `pdo_mysql`. Production payload must be PHP 8.4.x.
- Composer is build-time only; end users need bundled `vendor/`. Payload should use `composer install --no-dev --optimize-autoloader` (local `backend/vendor` currently contains PHPUnit/Pint).
- No plaintext `.env` in production: `RuntimeDatabaseConfigServiceProvider` and `RuntimeAppKeyServiceProvider` read DB config and APP_KEY from `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` with CHALLENGE + zero-token + SID/process identity validation. Both fail closed if `bootstrap/cache/config.php` exists.
- Writable paths: `backend/storage/{app,app/private,app/public,framework/cache/data,framework/sessions,framework/views,logs}`, `bootstrap/cache` (never `config.php`), plus `%APPDATA%\ApplyMate\runtime-state`, `mariadb\my.ini`, `database\`.
- Startup failures fail closed: config-cache guard, pipe/auth/identity failures, invalid DB/worker values, missing SPA manifest/vendor/extensions, untrusted Host (400), generic 500. Caveat: SID-only cold-start fallback in `app_key_auth.rs`.
- Migrations: 41 files; first-run runs `php.exe -c php.ini artisan migrate --force` with a one-shot registered caller and writes redacted diagnostics. NSIS deliberately does not migrate.
- Logs: `backend/storage/logs/laravel.log`; helper `%APPDATA%\ApplyMate\runtime-state\helper.log` with token redaction.

---

## 5. Frontend / Tauri packaging (verified)

- `frontend/vite.config.ts:38-41` builds into `backend/public/build` with `manifest.json`; a build-only plugin rewrites emitted HTML to relative `./assets` for Tauri while keeping `/build/` manifest keys for Laravel `@vite()`.
- `frontend/src/config/api.ts`: `API_ROOT = import.meta.env.VITE_API_URL ?? ''`; all API calls same-origin. `VITE_API_PROXY_TARGET=http://127.0.0.1:8000` exists only in Vite dev proxy and is not inlined into production assets. Built-asset scan found no backend host, APP_KEY or token.
- `src-tauri/tauri.conf.json`: `frontendDist=../backend/public/build`, `productName=ApplyMate`, `version=0.1.0`, `identifier=com.applymate.desktop`, CSP `default-src 'self'`, `bundle.active=false`, `targets:["nsis"]`, empty `icon`, no resources/externalBin/updater.
- `src-tauri/Cargo.toml`: Tauri 2.12 with `features=[]`, no plugins, no updater. `capabilities/default.json` has `permissions: []`; 7 custom commands are exposed from Rust.
- Desktop backend discovery: helper `status` JSON role `laravel`, port validated 8080–8090; webview loads `http://127.0.0.1:<port>/`. If unavailable, falls back to `index.html` from `frontendDist` (shell shows no backend).
- OS privileges implied by code: named pipes, `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ)` + PEB command-line read for pipe-owner verification, process spawning, no process kill in shell. `PROGRAMFILES64` NSIS default needs admin; user-level variant does not.
- Offline: core launch requires no internet; optional features (OpenRouter/OpenAI, Gmail OAuth, public job sources, browser worker URLs, update downloads) do.
- Stale items: `src-tauri/ui/index.html` contradicts current config; root `public/build` and `resources/js` are stale; `frontend/dist` has no `index.html`; helper EXE naming differs between build output (`applymate-runtime-manager.exe`) and expected staged name (`ApplyMate.RuntimeManager.exe`).

---

## 6. Runtime Manager (verified)

- Install root is exactly the parent directory of the helper EXE (`install_layout.rs::install_root_from_executable()`); helper must be at `<install>\ApplyMate.RuntimeManager.exe`. Default root `C:\Program Files\ApplyMate`. User data `%APPDATA%\ApplyMate` with `runtime-state\`, `mariadb\my.ini`, `database\`. Program Files is immutable; secrets live in user data.
- Payload validation (`install_layout.rs::validate_payload()`) requires `runtime\mariadb\bin\mysqld.exe`, `runtime\php\php.exe`, `runtime\python\python.exe`, `app\backend`, `app\worker`; rejects reparse points and install/user-data overlap.
- Identity: `install.id` (16 hex, preserved across upgrades) binds pipes, mutex and DPAPI records. `ProcessIdentity` schema v3 uses PID + canonical path + FILETIME start + SHA-256 UTF-16LE command-line hash + role + port. PID alone is advisory.
- Startup order: `mariadb → laravel → worker → queue-worker → scheduler`; each re-verified. `OperationGuard` allows one Start/Stop at a time; singleton mutex blocks a second helper per install.
- Readiness requires fresh identity verification plus service health (`/up`, `/api/v1/health`, `/health/ready`, DB `SELECT VERSION()`/grants). Port listeners are not sufficient.
- Shutdown: Worker drain/exit → Laravel drain/exit → MariaDB SQL `SHUTDOWN`; command services stopped first; identity rechecked; activity-unknown blocks Stop.
- Job Object has **no** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; closing the desktop does not stop services. No auto-start exists; after Windows restart nothing starts until the shell launches and the user authorizes Start.
- `port_alloc.rs::SystemPortInspector::listeners()` is a stub returning an empty list; real listener inspection exists in `port.rs::inspect_listeners()` but is not used for allocation. Production port-collision detection during allocation is therefore NOT VERIFIED.
- Recovery classification and datadir recovery are library-only; no `start`/`stop`/`adopt`/`repair` CLI exists. APP_KEY rotation recovery CLI does exist.

---

## 7. MariaDB / worker / queue / scheduler (verified)

- MariaDB 10.11 LTS expected; `mariadb_bootstrap.rs` pins server string `10.11.20-MariaDB` and `mariadb_init.rs` pins initializer SHA-256. Production binaries are external to the repo; a full POC distribution exists under `project-management/poc/runtime/` only.
- Ports: MariaDB 3308–3317 (first-run fixes 3313; 3306 XAMPP and 3307 reserved are rejected), Laravel 8080–8090, worker 8100–8110. Credentials generated, stored per-user via DPAPI, and delivered only through the protected pipe (`applymate`, `applymate_app` with loopback-only grants).
- Python: source pins `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`, `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1`; production target Python 3.12.10 embeddable. Local dev `.venv` is Python 3.14.7 with drifted packages and would fail pin preflight.
- Worker: FastAPI, token from DPAPI only (`protected_token.py`), `/health`, `/health/ready`, `/control/*`, `/tasks`; Playwright Chromium launched with default discovery (no `executable_path`); SSRF guard and read-only tasks; no forms submitted. Browser revision must stay in lockstep with pinned Playwright (r1134 for 1.47.0).
- Queue jobs: `RunBrowserTask` (`tries=3`, `timeout=60`, `backoff`, uniqueness) and `RunJobSourceImport`; scheduler in `backend/routes/console.php` (per-minute import dispatch, daily notifications, 15-minute saved-search alerts). Both are managed services; no Windows Task Scheduler.

---

## 8. Installation lifecycle (PROPOSED; not implemented)

```mermaid
sequenceDiagram
  participant I as Installer (NSIS)
  participant F as File system
  participant S as ApplyMate.exe
  participant H as RuntimeManager.exe
  I->>F: compatibility/disk/dependency checks
  I->>F: copy staged payload to install root (no secrets)
  I->>F: create shortcuts + uninstaller
  I->>S: launch first time
  S->>H: start serve / first-run-complete --execute
  H->>F: create %APPDATA%\ApplyMate state, DPAPI secrets, MariaDB datadir/config
  H->>H: temporary MariaDB -> bootstrap accounts
  H->>S: php artisan migrate --force (one-shot caller)
  H->>H: stop temp DB, Start five services, health check
  H->>F: write provisioning-complete.json
  S->>S: load http://127.0.0.1:<validated port>/
  Note over I,H: Installer itself performs no DB migration and no service registration.
```

## 9. Upgrade lifecycle (PROPOSED)

```mermaid
flowchart LR
  A[Detect existing install + install.id] --> B[Drain via helper Stop]
  B --> C[Backup user data and DB]
  C --> D[Replace only application binaries]
  D --> E[Preserve %APPDATA%%, install.id, secrets, marker]
  E --> F[Rebuild payload check / hash gate]
  F --> G[Start + health]
  G --> H{OK?}
  H -- yes --> I[Done]
  H -- no --> J[Restore file snapshot + DB backup]
```

## 10. Repair lifecycle (PROPOSED)

```mermaid
flowchart TD
  A[Run diagnostic status] --> B{Missing binaries?}
  B -- yes --> C[Reinstall application files only]
  B -- no --> D{Corrupt state?}
  D -- secrets/token --> E[Preserve or re-provision with owner approval]
  D -- DB datadir --> F[Library recovery only; manual owner action]
  D -- shortcut --> G[Recreate shortcut]
  C --> H[Status + health]
  E --> H
  F --> H
  G --> H
```

## 11. Uninstallation lifecycle (PROPOSED)

```mermaid
flowchart TD
  A[Uninstall requested] --> B[Stop services via authenticated helper]
  B --> C[Remove install tree + shortcuts + uninstaller]
  C --> D[Preserve %APPDATA%\ApplyMate, DB, keys, backups, logs]
  D --> E{Full data removal requested?}
  E -- no --> F[Done]
  E -- yes --> G[Explicit confirmation with exact scope only]
```

---

## 12. Runtime process supervision design (PROPOSED)

One helper per install identity supervises five services; never register them as Windows services. Keep process ownership by exact handle and identity tuple, verify before every action, use bounded restarts (2) for command services, gate Stop on activity, and never kill uncertain processes. Leave auto-start disabled unless owner approves a supervised host.

## 13. Database data-preservation design (PROPOSED)

`%APPDATA%\ApplyMate` is authoritative for `install.id`, DPAPI secrets, MariaDB config/datadir, runtime state, marker and diagnostics. Installer/uninstaller must preserve it byte-for-byte. First install creates it; reinstall/upgrade must not regenerate secrets or change install root. Backup/restore already exists in application code but `mysqldump`/`mysql` paths are not configured, so packaged operation needs explicit wiring.

## 14. Limitations / unverified assumptions

- No installer build, no `makensis`, no Tauri build, no process launch, no DB connection, no port 3306/8000 access, no protected runtime touched.
- No DPAPI decryption, pipe handshake, migration, MariaDB readiness or ACL behavior was executed.
- Production runtime binaries (PHP/MariaDB/Python/Chromium) are staged externally and were not byte-verified here.
- Code signing, SmartScreen and WebView2 behavior require Windows testing; not verified.
- Size figures are measured from repository artifacts; externally staged runtimes are estimated.

## 15. Recommended next steps

1. Bring installer-critical sources under version control and rebuild all binaries from current source.
2. Define a deterministic clean staging payload with explicit exclusions and hash manifest.
3. Replace the copy-only NSIS script with a parameterized, hook-based installer that hands off to first-run-complete.
4. Fix the port-allocation stub and add a supported repair/diagnostic path before production release.
5. Decide per-user vs per-machine installation and code-signing strategy.

**Verdict for this report:** source-ready runtime architecture; installer layer not ready.
