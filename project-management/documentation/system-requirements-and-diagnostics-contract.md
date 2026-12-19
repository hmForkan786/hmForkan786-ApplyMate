# ApplyMate System Requirements & Diagnostics Contract

Status: **documentation and contract design only**. No diagnostics UI, preflight engine, installer, download or dependency change is implemented by this stage. No process was launched/stopped and no database, secret, `.env`, XAMPP, Windows setting or runtime-state was touched.

Scope: the owner's single Windows 11 PC, local-first personal use, both Tauri Desktop App and Browser Dashboard.

Labels: **[VERIFIED]** = found in project config/lockfile/code/approved spec. **[ASSUMPTION]** = not verified; must not be treated as a requirement until checked. **[OPEN]** = existing unresolved decision.

---

## 1. Verified runtime dependency inventory

Version evidence is quoted in the `Evidence` column. "Bundled" means planned application-private payload under `C:\Program Files\ApplyMate\` per approved spec §E.1/§E.3; none of these payloads exists in the repository yet.

### 1.1 Required runtime components

| # | Component | Version / compatibility | Purpose | Depends on | Provisioning | Presence / version check | If missing | Owner remediation |
|---|---|---|---|---|---|---|---|---|
| R1 | Windows 11 | Approved personal-use target platform **[VERIFIED]** spec §A/scope | Host OS for Desktop + Browser Dashboard | All | Windows-provided | OS build read via read-only API (exact minimum **[OPEN]** O-B3) | ApplyMate not supported | Use a Windows 11 PC |
| R2 | PHP runtime (`php.exe`) | Constraint `php ^8.2` **[VERIFIED]** `backend/composer.json:9`, `backend/composer.lock` platform; approved target 8.4, local `PHP 8.4.24 (cli) ZTS` **[VERIFIED]** spec §E.1 | Laravel 12 backend, `artisan serve`, queue/scheduler | Laravel service | Bundled under `runtime\php\` (planned); dev currently from PATH | Run `php.exe -v`; parse major/minor >= 8.2 | Laravel service blocked (no fallback) | Use the packaged runtime once available; otherwise install PHP >= 8.2 without altering XAMPP |
| R3 | PHP extensions: `ctype`, `dom`, `fileinfo`, `filter`, `hash`, `iconv`, `json`, `libxml`, `mbstring`, `openssl`, `pcre`, `session`, `tokenizer`, `xml`, `zlib` | Exact versions follow the PHP runtime **[VERIFIED]** from `require` sections of the 86 production packages in `backend/composer.lock` (e.g. `laravel/framework` → ctype/filter/hash/mbstring/openssl/session/tokenizer; `dompdf/dompdf` → dom/mbstring; `phpoffice/phpword` → dom/xml/json; `smalot/pdfparser` → zlib/iconv) | Laravel core, PDF/Word export, PDF parsing | Laravel service, document features | Bundled with the PHP runtime | `php.exe -m`; compare against the fixed allowlist above | Laravel service or document features blocked | Install the missing extension in the packaged PHP runtime; do not enable arbitrary extensions |
| R4 | PHP `pdo_mysql` | No explicit version; required for the configured MySQL connection **[VERIFIED]** `backend/.env.example` `DB_CONNECTION=mysql`; `ext-pdo` appears only as a Composer `suggest`, not a `require` | MariaDB connectivity, sessions/cache/queue tables | Laravel service, MariaDB | Bundled with the PHP runtime | `php.exe -m` contains `pdo_mysql` | Laravel cannot open the database → blocked | Enable `pdo_mysql` in the packaged PHP runtime |
| R5 | MariaDB Server (`mysqld.exe`) | Approved target **10.11 LTS** **[VERIFIED]** spec §E.1; no other version constraint found | Primary database: app data, sessions, cache, queue jobs | Laravel service | Bundled under `runtime\mariadb\` (planned) | `mysqld.exe --version`; non-secret defaults file exists | Laravel service blocked | Use packaged MariaDB; never reuse XAMPP's empty-password root |
| R6 | MariaDB non-secret defaults file | Data dir `%APPDATA%\ApplyMate\database\`, loopback bind `127.0.0.1`, allocator port **[VERIFIED]** spec §H / D-03 | Start MariaDB with approved settings | MariaDB service | Generated under user data by an approved later provisioning stage | File exists under the user-data root; contains no password | MariaDB service blocked | Run the approved provisioning step when implemented |
| R7 | Python runtime (`python.exe`) | Approved target **3.12** **[VERIFIED]** spec §E.1. No explicit minimum in project config. Local dev venv reports **3.14.7** **[VERIFIED]**, compatibility unverified **[ASSUMPTION]** | Worker host | Worker service | Bundled under `runtime\python\` + venv (planned) | `python.exe -V`; compare to approved target | Worker blocked | Use packaged Python 3.12 runtime |
| R8 | Python packages: `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`, `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1` | Exact pins **[VERIFIED]** `worker/requirements.txt`; confirmed in spec §D. Local dev venv is drifted (`fastapi 0.163.1`, `uvicorn 0.54.0`, `playwright 1.65.2`, `httpx 0.28.1`, `pydantic 2.14.3`, `python-dotenv 1.2.4`) **[VERIFIED]** | Worker API, Uvicorn, browser automation, HTTP client, validation, env loading | Worker service | Bundled venv under `runtime\python\venv\` (planned) | Import each module and compare `importlib.metadata.version()` to pins; import `main` and `launcher` | Worker blocked or version-mismatch reported | Install exactly the pinned versions into the packaged venv |
| R9 | Playwright Chromium browser build | `playwright==1.47.0` pin **[VERIFIED]**; matching Chromium revision **unresolved** **[OPEN]** O-E2 (spec §E.1/§E.2) | `/tasks` browser automation (`sync_playwright().chromium.launch`) **[VERIFIED]** `worker/main.py:193-194` | Worker `/tasks` feature | Bundled under `runtime\chromium\` (planned) | Resolve expected revision from the installed Playwright package; check browser payload/executable exists | Browser automation tasks fail; readiness does not detect this today | Install the matching Chromium payload for the pinned Playwright version |
| R10 | Microsoft Edge WebView2 Runtime | Required by Tauri 2 on Windows **[VERIFIED]** spec §B.5; minimum build **[OPEN]** O-B3; offline strategy **[OPEN]** O-B2 | Desktop App UI only | Desktop shell | Windows-provided or bootstrapped by installer (not bundled today) | Read documented WebView2 registration/version; exact check pending O-B3 | Desktop cannot render; Browser Dashboard unaffected | Install WebView2 Runtime; do not install for dashboard-only use |
| R11 | Composer production dependencies (`backend\vendor\`, 86 packages, Laravel `v12.72.0`, Sanctum `v4.4.0`, Dompdf `v3.1.6`, PhpWord `1.1.0`, PDF parser `v2.13.1`) | Locked versions **[VERIFIED]** `backend/composer.lock` | Laravel framework, auth, PDF/Word export | Laravel service | Bundled application payload | `vendor/autoload.php` exists; compare installed versions to lock | Laravel service blocked | Restore the locked `vendor/` payload via approved build/installer |
| R12 | Built SPA payload (`backend\public\build\**`) | Built from `frontend/package.json` (Vue 3, Vite 6) **[VERIFIED]** spec §D | Serves Desktop + Browser Dashboard UI | Laravel service (web routes) | Build-time artifact, bundled | Manifest + built asset files exist | UI unavailable | Build the SPA in an approved build stage |

### 1.2 Components explicitly NOT required

| Component | Evidence | Reason |
|---|---|---|
| FFmpeg | 0 code references **[VERIFIED]** spec §E.1 and repo-wide search; spec says exclude | No implemented feature uses it |
| Redis / Memcached | `CACHE_STORE=database`, `QUEUE_CONNECTION=database`, `SESSION_DRIVER=database` **[VERIFIED]** `backend/.env.example` | No external broker in runtime config |
| Mail server | `MAIL_MAILER=log` **[VERIFIED]** `backend/.env.example` | No outbound mail in runtime config |
| Beanstalkd / SQS | Only named as alternative queue connections in Laravel defaults **[VERIFIED]** `backend/config/queue.php` | Not selected |
| Node.js / npm at runtime | Build scripts only **[VERIFIED]** `frontend/package.json` | Build-time only (§2) |
| PHP `gd` | Appears only as a Composer `suggest`; spec §E.2 records it as a previously missing extension whose necessity is **[OPEN]** | Not proven required; do not block on it |

### 1.3 Optional integrations (never block startup)

| Component | Version / compatibility | Purpose | Provisioning | If missing | User remediation |
|---|---|---|---|---|---|
| OpenRouter API | HTTP API, no pinned version **[VERIFIED]** `backend/config/ai.php:15-18`; base URL default `https://openrouter.ai/api/v1` | Optional AI provider (requires API key **[VERIFIED]** `AiProviderFactory.php:56`) | Owner's own account/API key; not bundled | AI feature uses mock/default provider | Owner configures a key only if they choose OpenRouter |
| OpenAI API | HTTP API, no pinned version **[VERIFIED]** `backend/config/ai.php:11-14`; `AiProviderFactory.php:55` | Optional AI provider (requires API key) | Owner's account/API key | AI uses mock/default | Configure key only if selected |
| Ollama (local) | Local HTTP service default `http://127.0.0.1:11434`, model `llama3` **[VERIFIED]** `backend/config/ai.php:19-22`; no API key **[VERIFIED]** factory line 57 | Optional local AI provider | Owner installs/runs Ollama separately | AI uses mock/default | Start Ollama locally only if selected |

Default AI provider is `mock` **[VERIFIED]** `backend/config/ai.php:4`; therefore no AI vendor is required for the personal app to start.

---

## 2. Build-time vs owner/runtime requirements

### 2.1 Developer / build requirements (NOT needed to run the installed app)

| Tool | Verified evidence | Purpose |
|---|---|---|
| Rust and Cargo, `rust-version = "1.90"` | `runtime-manager/Cargo.toml`, `src-tauri/Cargo.toml` **[VERIFIED]** | Build helper + Tauri shell |
| MSVC Build Tools and Windows SDK | Required by `windows-sys 0.61.2` and Tauri 2 builds; used in this repo via `VC\Auxiliary\Build\vcvars64.bat` **[VERIFIED]** local build environment; exact version **unverified** **[ASSUMPTION]** | Native Windows compilation |
| Node.js and npm | `npm ci && npm run build` **[VERIFIED]** spec §D; local `node v24.19.0`, `npm 11.17.0` **[VERIFIED]** | Build Vue/Vite SPA |
| Composer | `backend/composer.json`, `composer.lock` **[VERIFIED]** | Install locked PHP dependencies |
| Python + pip | `worker/requirements.txt` **[VERIFIED]** | Create pinned Worker venv |
| Playwright browser install tooling | Pinned Playwright **[VERIFIED]**; revision **[OPEN]** O-E2 | Obtain matching Chromium payload |
| Inno Setup / signing material | Spec §A.3 / §J; signing certificate absent **[VERIFIED]** spec line 71 | Packaging (deferred) |

**The owner does not install any of these to run the finished personal application.** They are build-machine requirements only.

### 2.2 Owner / runtime requirements

Only R1–R12 from §1.1, plus optional integrations the owner actually enables. WebView2 (R10) is needed only for the Desktop App; the Browser Dashboard needs a normal browser instead.

---

## 3. Preflight diagnostics contract (design only)

A read-only check runs before any service start. It never downloads, installs, upgrades or repairs software, never creates DB accounts or files, and never exposes secrets.

### 3.1 Report data contract

```
PreflightItem {
  component_id: String,          // stable, e.g. "php.extensions"
  display_name: String,
  classification: Required | Optional,
  status: Ready | Missing | VersionMismatch | NotApplicable | Unknown,
  expected: String,              // non-secret only
  detected: String | null,       // non-secret only
  depends_on: [ServiceId | FeatureId],
  remediation: String,           // fixed guidance text
}
PreflightReport {
  items: [PreflightItem],
  blocked_services: [ServiceId],
  overall: Ready | Blocked,
  redacted: true,
}
```

Forbidden in any report field: passwords, worker/DB tokens, DPAPI envelopes or ciphertext, API keys, cookie values, full environment dumps. Paths are limited to approved install/user-data roots. No PIDs or process ownership evidence are part of this report.

### 3.2 Check sequence

1. **Platform** — Windows 11 / approved build (R1).
2. **Install layout** — use `InstallLayout`/`service_spec` validation: root, canonical executable paths, payload directories, user-data root and writability (R2, R5, R7, R11, R12). Read-only.
3. **PHP** — executable exists and canonical, version compatible with `^8.2`, required extension set present (R2, R3, R4).
4. **MariaDB** — executable exists, version reported, non-secret defaults file present, data dir writable. No DB connection or account query (R5, R6).
5. **Python Worker** — executable exists, version reported, all pinned packages importable at pinned versions, `main` and `launcher` importable, `--state-dir` contract supported by launcher (R7, R8). No server start.
6. **Playwright Chromium** — resolve expected browser revision from the installed Playwright package, check browser payload exists (R9). Reported separately from Worker API health because current `/health/ready` does not cover it.
7. **WebView2** — check registration/version when Desktop UI is in scope (R10). Browser Dashboard-only runs mark this NotApplicable.
8. **Optional integrations** — detect whether OpenRouter/OpenAI keys or a local Ollama endpoint are configured; report only, never block.
9. **Aggregate** — any Required item with `Missing`/`VersionMismatch` adds its dependent services to `blocked_services`; Optional items never do.

### 3.3 Blocking rules

- Missing/incompatible **required** dependency → the dependent service is excluded from the startup set; no partial start.
- Missing **optional** dependency → unrelated features continue; item is reported as Optional/Missing or NotApplicable.
- Unknown status (version cannot be read) fails closed for required items: status `Unknown` is treated as blocking.
- No automatic remediation of any kind.

---

## 4. User-facing "System Requirements & Diagnostics" screen (design only)

For the owner, not customer support. One row per component:

- Component name (stable id + friendly name).
- Required / Optional (Desktop-only items labeled as such).
- Status: Installed / Missing / Version mismatch / Ready / Unknown.
- Detected version vs expected version (or `—`).
- Feature or service that depends on it.
- Plain-English resolution steps from §1 (e.g. "Install the packaged PHP 8.4 runtime; do not use XAMPP").
- A **Recheck** button that re-runs the read-only preflight and refreshes the report.

Additional behavior:

- A summary names the exact failing component(s) and blocked service(s); no generic "something failed".
- Report is rendered from `PreflightReport` only; it never displays raw command output containing secrets.
- No repair/download/install button. No process control on this screen.
- Desktop-only items are hidden or marked NotApplicable when the owner uses only the Browser Dashboard.

---

## 5. Unverified assumptions and open decisions

- **[ASSUMPTION]** Python 3.12 target compatibility: local dev venv is 3.14.7; no compatibility matrix exists.
- **[ASSUMPTION]** Packaged runtime layout and exact extension binaries; spec §E.1 targets are approved, payloads are absent (O-E1).
- **[OPEN]** O-B2/O-B3: WebView2 offline strategy and minimum build → exact version check cannot be finalised.
- **[OPEN]** O-E2: Playwright Chromium revision and offline cache layout → exact expected browser version unresolved.
- **[ASSUMPTION]** MSVC/Windows SDK exact versions; only `rust-version = 1.90` is pinned.
- **[VERIFIED drift]** Local Worker venv does not match `worker/requirements.txt` pins; diagnostics must compare against pins, not the dev venv.
- No source, configuration, dependency, UI, preflight engine, installer or process was changed or created by this stage.
