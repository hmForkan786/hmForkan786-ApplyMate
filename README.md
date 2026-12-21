<<<<<<< HEAD
# ApplyMate

AI-assisted job application assistant: **Laravel 12 API** (`backend/`) + **Vue 3 + TypeScript SPA** (`frontend/`) + **Python Browser Worker** (`worker/`, FastAPI + Playwright). Designed for local development on **Windows with XAMPP (MariaDB/MySQL)**.

## Windows installer

Download the latest Windows installer from the GitHub Release:

[Download ApplyMate Setup 1.0.2 slim-lite (Windows x64)](../../releases/latest/download/ApplyMate-Setup-1.0.2-Windows-x64-slim-lite.exe)

> Preserve existing project structure, `.env` files, `.qodo`, and database contents. Do **not** run destructive commands (no migrate:fresh/reset, no DB drop/truncate, no broad cleanup).

## Repository structure

```
ApplyMate/
├── backend/     # Laravel 12 API, Sanctum SPA auth, queues, scheduler, exports
├── frontend/    # Vue 3 + Vite SPA
├── worker/      # Python browser worker (read-only extraction/form analysis)
├── .env         # (local, preserved) — do not overwrite
├── .qodo/       # (preserved)
└── README.md
```

## Prerequisites (local / XAMPP on Windows)

- **PHP 8.2+** with Composer (compatible with Laravel 12)
- **Node.js 18+** and npm
- **MariaDB/MySQL** via XAMPP (database: `applymate` by default)
- **Python 3.10+** for the browser worker (optional but required for browser automation/execution analysis)
- Playwright browsers for worker: `python -m playwright install chromium` (after deps install)

## Environment configuration

Copy examples only when creating a new local setup; **do not overwrite existing `.env` files**.

- **Backend** (`backend/.env`, from `backend/.env.example`):
  - `APP_URL` (e.g. `http://127.0.0.1:8000`), `APP_ENV=local`
  - `DB_CONNECTION=mysql` (or `mariadb`), `DB_HOST=127.0.0.1`, `DB_PORT=3306`, `DB_DATABASE=applymate`, `DB_USERNAME`, `DB_PASSWORD`
  - `SESSION_DRIVER=database`, `SESSION_DOMAIN=null` (or as configured), `SESSION_LIFETIME`
  - `SANCTUM_STATEFUL_DOMAINS` must include frontend origins (e.g. `localhost:5173,127.0.0.1:5173,localhost:8088,127.0.0.1:8088`)
  - `QUEUE_CONNECTION=database` (required for queued jobs/imports/browser tasks)
  - `BROWSER_WORKER_URL` (default `http://127.0.0.1:8100`), `BROWSER_WORKER_TOKEN` (must match worker `WORKER_TOKEN`)
  - AI/provider secrets (if used) stay server-side; never expose to frontend/logs
- **Frontend** (`frontend/.env`, from `frontend/.env.example`):
  - `VITE_API_URL` stays empty for same-origin Laravel hosting and local Vite proxy use; set only for an approved split-origin or Tauri backend origin
  - `VITE_API_PROXY_TARGET` (default `http://127.0.0.1:8000`) is local Vite proxy configuration only
- **Worker** (`worker/.env`, from `worker/.env.example`):
  - `WORKER_HOST`, `WORKER_PORT`, `WORKER_TOKEN` (shared secret), `HEADLESS=true`

## Backend setup (Laravel API)

```bash
cd backend
composer install
# only for first-time setup: cp .env.example .env
php artisan key:generate
# configure DB_* for MariaDB (XAMPP) and browser worker vars
php artisan migrate
php artisan serve --host=127.0.0.1 --port=8000
```

- **Health check:** `GET http://127.0.0.1:8000/api/v1/health`
- **Auth:** Sanctum SPA (cookie/session). Frontend must run on an allowed stateful domain.

## Super Admin creation tools

The `create-super-admin` tools are available at:

- `F:\ApplyMate-backup\2026-12-18\tools\create-super-admin\create-super-admin.cmd`
- `F:\ApplyMate-backup\2026-12-18\tools\create-super-admin\create-super-admin.ps1`

## Queue worker and scheduler (required for full operation)

The database queue and scheduler power scheduled job-source imports, saved-search alerts, notifications, and browser/execution tasks.

```bash
# Queue worker (run in a separate terminal)
cd backend
php artisan queue:work --tries=3 --timeout=90

# Scheduler (run in a separate terminal) — Windows/XAMPP local dev
cd backend
php artisan schedule:work
```

Scheduled tasks (see `backend/routes/console.php`): due job-source imports (every minute), saved-search alerts (every 15 minutes), notification generation (daily). **Recovery:** if jobs stall, ensure DB is reachable, restart `queue:work`; inspect `failed_jobs` and re-run/retry only as appropriate (no destructive DB resets).

## Frontend setup (Vue SPA)

```bash
cd frontend
npm install
# only for first-time setup: cp .env.example .env
npm run dev
```

- Dev server: `http://localhost:5173` (or configured Vite port). Vite proxies `/api`, `/sanctum`, `/up` to backend in dev.
- Production build: `npm run build`

## Browser worker (Python, read-only assistance)

```bash
cd worker
python -m venv .venv
# Windows PowerShell: .\.venv\Scripts\Activate.ps1
pip install -r requirements.txt
python -m playwright install chromium
# only for first-time setup: cp .env.example .env
uvicorn main:app --host=127.0.0.1 --port=8100
```

- **Health:** `GET http://127.0.0.1:8100/health` (and `/api/v1/browser-tasks/health` via backend when authenticated).
- Worker performs **read-only** extraction/form analysis; it **never** submits applications and **never** bypasses CAPTCHA/Cloudflare/login/anti-bot protections. SSRF/unsafe URL checks are enforced.

## Safe startup, shutdown, and recovery

1. **Startup (recommended order):** start MariaDB (XAMPP) → Laravel backend → queue worker → scheduler → browser worker → Vite frontend.
2. **Shutdown:** stop frontend dev server, worker, scheduler, queue worker, then backend server (Ctrl+C in each terminal, or use managed stop below for managed services). Graceful stop avoids partial in-flight work.
3. **Recovery:** if worker unavailable, browser/execution tasks may fail or remain awaiting manual action (state preserved; retry where supported). If queue backs up, restart worker process and verify DB connectivity. Do **not** run migrate:fresh/reset, drop/truncate, or broad cleanup. Existing data and `.env`/`.qodo` must remain intact.

## Local runtime management (PowerShell, Windows)

Safe helper scripts are provided under `scripts/` to reduce stale-instance/proxy-mismatch issues during local development. They **never** terminate unknown or unrelated processes and **never** run destructive cleanup commands.

- **Diagnostics/status (recommended before starting):**
  ```powershell
  .\scripts\status-dev.ps1
  ```
  Shows configured targets (APP_URL, Vite proxy target, worker URL/bind) with sensitive values masked, port/listener status, managed-PID records, backend `/up` + frontend + worker `/health` probes, and notes distinguishing unreachable services, port conflicts/possibly stale unmanaged listeners, and application-level HTTP errors (e.g. 500).

- **Managed startup (backend + frontend + worker):**
  ```powershell
  .\scripts\start-dev.ps1
  # or select services / ports:
  .\scripts\start-dev.ps1 -Backend -Frontend -Worker -BackendPort 8000 -FrontendPort 5173 -WorkerPort 8100
  ```
  - Starts services as background processes and records managed PIDs in `$env:TEMP\applymate-runtime\services.json` (outside the repo).
  - **Port conflicts / duplicate start:** if a target port is already in use by an unmanaged process (e.g. a stale Laravel on `:8000`), the script reports the conflict and does **not** kill it; choose a different port or stop that specific known process manually if safe.
  - **Proxy alignment:** launches Vite with `VITE_API_PROXY_TARGET` set to the intended backend URL for that run (no `.env` changes) so SPA `/api`, `/sanctum`, `/up` requests reach the intended backend.
  - Requires `php`, `node/npm`, and `worker/.venv` (with dependencies/Playwright installed) for the respective services.

- **Managed shutdown (only processes started/recorded by start-dev.ps1):**
  ```powershell
  .\scripts\stop-dev.ps1
  # or: .\scripts\stop-dev.ps1 -Backend -Frontend -Worker
  ```
  Stops recorded managed PIDs only. If a wrapper leaves a child listener or a PID is not owned as recorded, it is reported and left untouched.

- **Not managed by these scripts:** MariaDB/XAMPP, `php artisan queue:work`, and `php artisan schedule:work` remain separate terminals (see above). Inspect for pre-existing pending/failed jobs before running queue workers; avoid `schedule:run`/live dispatch when it may create duplicate imports/alerts/notifications.

- **Auth/runtime note:** for reliable SPA session auth, access the frontend URL whose Vite proxy targets the intended/current backend and ensure `SANCTUM_STATEFUL_DOMAINS` includes that frontend origin. Stale backend instances on the same port can cause misleading login failures; use diagnostics to detect unmanaged listeners. No token-auth workaround is used for SPA authentication.

## Test and build commands

```bash
# Backend (PHPUnit) — uses sqlite :memory: in tests; real DB untouched
cd backend
php artisan test

# Frontend
cd frontend
npx vue-tsc -b --pretty false
npm run build

# Worker (if pytest and deps are installed locally)
cd worker
python -m pytest -q
```

## Operational notes & known limitations

- **Windows/PowerShell:** do not chain commands with `&&`; run commands separately or use `;` where appropriate.
- **External sites:** application submission is always manual; execution assistant is guided/read-only with explicit user confirmation and user-provided (unverified) evidence. No CAPTCHA/Cloudflare/login/anti-bot bypass.
- **Browser verification:** live interactive end-to-end browser verification depends on a running authenticated stack and worker; automated tests/builds validate API/logic but not every real-site/worker runtime scenario.
- **Secrets/safety:** tokens and provider keys remain server-side; URL safety/ownership checks and existing safety restrictions must not be weakened.
=======
# hmForkan786-ApplyMate
ApplyMate is a desktop job-search assistant that helps you discover opportunities, organize applications, assess job fit, and manage your career journey. Built with Laravel, Vue 3, Python, and Tauri, it brings job discovery and application management together in one application.
>>>>>>> 253ebcc5a3c6abc2e74af175ee1bf5df9e529d0d
