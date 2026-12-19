# ApplyMate System Requirements & Diagnostics

Status: **documentation and compatibility verification only**. No Diagnostics UI, startup preflight engine, installer, download or dependency change is implemented here. This document is the canonical owner-facing requirements reference; the report schema is recorded in `system-requirements-and-diagnostics-contract.md`.

Scope: one owner, one Windows 11 PC, local-first application, Tauri Desktop App and Browser Dashboard sharing the same Laravel backend/database/Worker.

Evidence labels: **[VERIFIED]** from project config, lockfile, runtime code or approved specification; **[ASSUMPTION]** not verified; **[OPEN]** existing unresolved decision.

---

## 1. Owner/runtime requirements (needed to run the installed app)

### 1.1 PHP runtime and extensions

| Item | Required / Optional | Verified version / range | Purpose | Dependent service/feature | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|---|
| PHP (`php.exe`) | Required | `^8.2` **[VERIFIED]** `backend/composer.json:9` and `composer.lock` platform; approved target 8.4, local `PHP 8.4.24 (cli) ZTS` **[VERIFIED]** spec §E.1 | Laravel 12 backend, `artisan serve`, queue/scheduler | Laravel service | Bundled under `runtime\php\` (planned, absent today) | `php.exe -v`, require major.minor >= 8.2 | Laravel service blocked | Install the packaged PHP runtime when available; otherwise PHP >= 8.2 without touching XAMPP |
| PHP extensions `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib` | Required | Track PHP runtime **[VERIFIED]** from `require` of 86 production packages in `backend/composer.lock` | Laravel core, PDF/Word export, PDF parsing | Laravel service, document export | Bundled with PHP runtime | `php.exe -m` vs fixed allowlist | Laravel or document features blocked | Enable/restore those extensions in the packaged runtime |
| `pdo_mysql` | Required (for MariaDB) | No explicit version **[VERIFIED]** DB config; `ext-pdo` is a Composer `suggest`, not `require` | MariaDB connectivity | Laravel service | Bundled with PHP runtime | `php.exe -m` contains `pdo_mysql` | Laravel cannot open DB → blocked | Enable `pdo_mysql` |

`gd` is **not listed as required**: it appears only as a Composer `suggest` and spec §E.2 leaves its necessity **[OPEN]**.

### 1.2 MariaDB

| Item | Required / Optional | Verified version | Purpose | Dependent | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|---|
| MariaDB Server (`mysqld.exe`) | Required | **10.11 LTS** approved target **[VERIFIED]** spec §E.1 | App data, sessions, cache, queue jobs | Laravel service | Bundled under `runtime\mariadb\` (planned, absent) | `mysqld.exe --version` | Laravel service blocked | Use packaged MariaDB; never reuse XAMPP's empty-password root |
| Non-secret defaults file | Required | Data dir `%APPDATA%\ApplyMate\database\`, bind `127.0.0.1`, allocator port **[VERIFIED]** spec §H / D-03 | Start MariaDB with approved settings | MariaDB service | Generated under user data by later provisioning | File exists under user-data root, no password inside | MariaDB service blocked | Run the approved provisioning step when implemented |

No database account is created or checked during preflight; credentials remain DPAPI-backed and are never displayed.

**Unified preflight (Stage 3C-5F).** `runtime-manager/src/runtime_preflight.rs` aggregates the existing MariaDB, PHP/Laravel, and Python/Worker preflight item vectors into one `PreflightReport` without reimplementing their checks. Items are emitted in stable order (MariaDB, then PHP/Laravel, then Python/Worker). Duplicate component IDs are consolidated **conservatively** (Stage 3C-5F-R1): a Ready result never hides a conflicting non-ready result; the most severe status wins (`Unknown` > `VersionMismatch` > `Missing` > `NotApplicable` > `Ready`); classification is promoted to Required if any duplicate is Required; `depends_on` sets are unioned and sorted. Identical duplicates collapse to a single item. Output is deterministic regardless of input order. Service eligibility is derived from required items whose status is `Missing`, `VersionMismatch`, or `Unknown`: each such item blocks only the services named in its `depends_on`. Thus a MariaDB failure blocks MariaDB only, a PHP failure blocks Laravel only, and a Worker failure blocks Worker only; optional failures block nothing. The report's `overall` is `Ready` only when no service is blocked, and it contains no `running`/`healthy` field — it reports preflight eligibility only, never actual runtime health. No secret value is added by the coordinator; items carry only the non-secret fields produced by their own preflight functions. No process is launched and no production file is created.

JSON serialization (`preflight_report_json`) hand-escapes every string field (quotes, backslashes, control characters U+0000–U+001F, and preserves Unicode) and is bounded by `MAX_MESSAGE_BYTES`; oversized reports return `PREFLIGHT_TOO_LARGE`.

**Pagination (Stage 3C-5G-R2).** The `preflight` IPC request accepts optional `O:<offset>` and `L:<limit>` fields (defaults 0 and 8). `MAX_PREFLIGHT_PAGE_SIZE` is 16. The response adds `total_items`, `offset`, `returned_items`, and `next_offset` (null when complete). Every page fits within `MAX_MESSAGE_BYTES`; an individual oversized item returns `PREFLIGHT_ITEM_TOO_LARGE`; an invalid offset returns `INVALID_OFFSET`. Concatenating pages (following `next_offset`) reproduces the complete ordered item list exactly once with no duplicates or omissions. Report-level fields stay consistent across pages. Authentication, framing and replay protections are unchanged.

**Snapshot-based pagination (Stage 3C-5G-R3).** The first page request (no `P:` snapshot ID) evaluates unified preflight exactly once, freezes the complete consolidated report, and returns an opaque 32-hex-character `snapshot_id` bound to the authenticated session. Subsequent pages supply the same `P:<snapshot_id>` and reuse the frozen snapshot (no reevaluation). Unknown, expired, or session-mismatched snapshots return `SNAPSHOT_NOT_FOUND` / `SNAPSHOT_EXPIRED` / `SNAPSHOT_FORBIDDEN`. Snapshots are in-memory only (never persisted), expire after 60 seconds, and are bounded (16 snapshots, 1 MB total) with safe eviction. Snapshot IDs contain no secrets or paths. Changing underlying state after page one does not alter the snapshot.**Python/Worker diagnostics contract (Stage 3C-5E).** The owner-local Python configuration model (`runtime-manager/src/python_config.rs`) resolves, without PATH lookup or process launch: `python.exe` under `<install>\runtime\python\`, `app\worker`, `launcher.py`, and `%APPDATA%\ApplyMate\runtime-state`. Preflight items: `python.executable`, `python.version` (minimum 3.12, target 3.12), `python.worker_directory`, `python.launcher`, `python.dependencies` (exact pins from `worker/requirements.txt`), `python.runtime_state`, `worker.protected_token`, `worker.readiness_configuration`. All are classified Required and depend only on `worker`, so a missing Python/Worker component blocks Worker startup only. The protected-token item reports only safe status metadata (present/missing) and never the token value. A default probe fails closed; no version or dependency status is invented. Missing optional browser components do not block unrelated services. Remediation is owner-facing (restore packaged Python 3.12 runtime and pinned venv; protect a Worker token via the approved echo-suppressed command), never automatic download/install or secret provisioning.

**PHP diagnostics contract (Stage 3C-5D).** The owner-local PHP configuration model (`runtime-manager/src/php_config.rs`) generates only non-secret `php.ini` content under `%APPDATA%\ApplyMate\php\php.ini` with: `extension_dir` confined to `<install>\runtime\php\ext`, and `extension=` lines for `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib, pdo_mysql`. PHP configuration is explicitly selected for Laravel via `php.exe -c <config> artisan serve --host=127.0.0.1 --port=<reserved>`. Preflight checks for PHP report:

- `php.exe` exists at the canonical install path.
- PHP version satisfies `>= 8.2` (target 8.4); undetectable status is `Unknown` (blocking) via the testable `PhpProbe` abstraction; no process is launched in this stage and no guessed version is substituted.
- `extension_dir` resolves inside the approved install root.
- Configuration file exists and validates (extension_dir present, pdo_mysql present, no secret-like content, bounded size, no reparse point).
- Required extensions are available (probe-based when a real probe is later approved; config-content fallback for pdo_mysql today).
- Backend directory contains `artisan`; `public/index.php` exists as the Laravel HTTP entry point; `vendor/autoload.php` exists; built SPA manifest exists.

Any failing required check blocks only the Laravel service. Remediation is owner-facing (restore packaged PHP runtime / regenerate non-secret php.ini / restore vendor or build payload), never an automatic download, install or secret provisioning. No credential or token value is ever shown.

**MariaDB configuration diagnostics contract (Stage 3C-5C).** The owner-local configuration model (`runtime-manager/src/mariadb_config.rs`) generates only non-secret `my.ini` content under `%APPDATA%\ApplyMate\mariadb\my.ini` with: `bind-address=127.0.0.1`, allocator port (3307–3317), `datadir`/`basedir` under the approved roots, `character-set-server=utf8mb4`, `collation-server=utf8mb4_unicode_ci`, `default-storage-engine=InnoDB`, a bounded `innodb_buffer_pool_size`, `log-error`/`pid-file` under user data, and `skip-name-resolve` — all verified against local MariaDB 10.11 configuration **[VERIFIED]** and `backend/config/database.php`. Preflight checks for MariaDB report:

- `mysqld.exe` exists at the canonical install path and reports a compatible 10.11 version.
- Configuration file exists, parses, and is validated: loopback bind, approved charset/collation/engine, no secret-like directive/value, bounded size, and no reparse point.
- Data directory exists under the user-data root and is writable; error-log/pid paths stay under user data.
- Database port comes from the existing `ServiceRole::MariaDb` reservation.
- Protected probe credential (`db_probe.v1.bin` via `ProtectedDbSecrets`) is present, matches install identity, and is valid — reported as Ready/Missing/Invalid without revealing any value.
- Expected bind address is loopback only.

Any failing required check blocks only the MariaDB service. Remediation is owner-facing (restore packaged MariaDB / regenerate non-secret config via approved provisioning / protect a probe password via the echo-suppressed command), never an automatic download, install or account creation. No credential value is ever shown in a diagnostic.

### 1.3 Python runtime and packages

| Item | Required / Optional | Verified version | Purpose | Dependent | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|---|
| Python (`python.exe`) | Required | Approved target **3.12** **[VERIFIED]** spec §E.1; no explicit minimum. Local dev venv is **3.14.7** **[VERIFIED]** compatibility **[ASSUMPTION]** | Worker host | Worker service | Bundled under `runtime\python\` + venv (planned, absent) | `python.exe -V` | Worker blocked | Use packaged Python 3.12 runtime |
| `fastapi==0.115.0` | Required | Pin **[VERIFIED]** `worker/requirements.txt`, spec §D | Worker HTTP API | Worker | Bundled venv | Import + `importlib.metadata.version()` | Worker blocked/mismatch | Install pinned version |
| `uvicorn==0.30.6` | Required | Pin **[VERIFIED]** `worker/requirements.txt`, spec §D | ASGI server via `launcher.py` | Worker | Bundled venv | Import + version + `uvicorn.run` signature | Worker blocked/mismatch | Install pinned version (see §3 for compatibility status) |
| `playwright==1.47.0` | Required | Pin **[VERIFIED]** `worker/requirements.txt`, spec §D | Browser automation | Worker `/tasks` | Bundled venv | Import + version | `/tasks` blocked | Install pinned version |
| `httpx==0.27.2` | Required | Pin **[VERIFIED]** `worker/requirements.txt` | HTTP client | Worker | Bundled venv | Import + version | Worker blocked | Install pinned version |
| `pydantic==2.9.2` | Required | Pin **[VERIFIED]** `worker/requirements.txt` | Request validation | Worker | Bundled venv | Import + version | Worker blocked | Install pinned version |
| `python-dotenv==1.0.1` | Required | Pin **[VERIFIED]** `worker/requirements.txt` | `.env` loading (`main.py:8,16`) | Worker | Bundled venv | Import + version | Worker blocked | Install pinned version |

Local dev venv drift (verified): `fastapi 0.163.1`, `uvicorn 0.54.0`, `playwright 1.65.2`, `httpx 0.28.1`, `pydantic 2.14.3`, `python-dotenv 1.2.4`. Checks compare against the pins, not the dev venv.

### 1.4 Playwright Chromium

| Item | Required / Optional | Verified version | Purpose | Dependent | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|---|
| Chromium browser for Playwright | Required for `/tasks` | Matching build for `playwright==1.47.0`; exact revision **[OPEN]** O-E2 | `sync_playwright().chromium.launch` **[VERIFIED]** `worker/main.py:193-194` | Worker browser-automation feature | Bundled under `runtime\chromium\` (planned, absent) | Resolve expected revision from installed Playwright; check payload exists | Tasks fail; current `/health/ready` does not detect this | Install matching Chromium payload for pinned Playwright |

### 1.5 Microsoft WebView2 Runtime

| Item | Required / Optional | Verified version | Purpose | Dependent | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|---|
| WebView2 Runtime | Required for Desktop UI only | Minimum build **[OPEN]** O-B3; offline strategy **[OPEN]** O-B2 **[VERIFIED]** spec §B.5 | Tauri 2 webview | Desktop shell | Windows-provided or bootstrapped by installer; not bundled | Documented registration/version check (exact check pending O-B3) | Desktop cannot render; Browser Dashboard unaffected | Install WebView2 Runtime only if using Desktop |

### 1.6 Other actually required components

| Item | Required / Optional | Verified version | Purpose | Provisioning | Check | If missing | Owner repair |
|---|---|---|---|---|---|---|---|
| Composer production dependencies (`backend\vendor\`) | Required | Laravel `v12.72.0`, Sanctum `v4.4.0`, Dompdf `v3.1.6`, PhpWord `1.1.0`, PDF parser `v2.13.1`, 86 prod packages **[VERIFIED]** `backend/composer.lock` | Framework, auth, document export | Bundled app payload | `vendor/autoload.php` + versions vs lock | Laravel blocked | Restore locked vendor payload via approved build |
| Built SPA payload (`backend\public\build\**`) | Required | Built from `frontend/package.json` (Vue 3, Vite 6) **[VERIFIED]** spec §D | Desktop + dashboard UI | Build-time artifact, bundled | Manifest + assets exist | UI unavailable | Build SPA in approved build stage |

### 1.7 Not required by any implemented feature

FFmpeg (0 references **[VERIFIED]** spec §E.1, explicitly excluded), Redis/Memcached (default `CACHE_STORE=database`, `QUEUE_CONNECTION=database`, `SESSION_DRIVER=database` **[VERIFIED]** `backend/.env.example`), mail server (`MAIL_MAILER=log` **[VERIFIED]**), Beanstalkd/SQS, Node/npm at runtime, PHP `gd` (unverified necessity).

---

## 2. Developer/build requirements (NOT needed to run the installed app)

| Tool | Verified evidence | Purpose |
|---|---|---|
| Rust/Cargo, `rust-version = "1.90"` | `runtime-manager/Cargo.toml`, `src-tauri/Cargo.toml` **[VERIFIED]** | Build helper + shell |
| MSVC Build Tools + Windows SDK | Required by `windows-sys 0.61.2`/Tauri 2; used here via `VC\Auxiliary\Build\vcvars64.bat` **[VERIFIED]**; exact version **[ASSUMPTION]** | Native Windows build |
| Node.js + npm | `npm ci && npm run build` **[VERIFIED]** spec §D; local `node v24.19.0`, `npm 11.17.0` **[VERIFIED]** | Build Vue/Vite SPA |
| Composer | `backend/composer.json`, `.lock` **[VERIFIED]** | Install locked PHP deps |
| Python + pip | `worker/requirements.txt` **[VERIFIED]** | Create pinned venv |
| Playwright browser tooling | Pin **[VERIFIED]**; revision **[OPEN]** O-E2 | Obtain Chromium payload |
| Inno Setup / signing | Spec §A.3/§J; signing certificate absent **[VERIFIED]** spec line 71 | Packaging (deferred) |

The owner does not install any of these to use the finished personal application.

---

## 3. Optional integrations (never block startup)

| Integration | Verified evidence | Provisioning | If unavailable |
|---|---|---|---|
| OpenRouter API | `backend/config/ai.php:15-18`, `AiProviderFactory.php:56` (requires API key) **[VERIFIED]** | Owner's own account/key | AI falls back to configured default; no startup block |
| OpenAI API | `backend/config/ai.php:11-14`, `AiProviderFactory.php:55` **[VERIFIED]** | Owner's own account/key | Same |
| Ollama (local) | `backend/config/ai.php:19-22` default `http://127.0.0.1:11434`, model `llama3`, no key **[VERIFIED]** factory line 57 | Owner installs/runs separately | Same |

Default AI provider is `mock` **[VERIFIED]** `backend/config/ai.php:4`, so no AI vendor is required.

---

## 4. Proposed preflight diagnostics contract

Not implemented in this stage. A read-only check runs before any service start.

- Missing required component → only its dependent service is blocked; unrelated services may start.
- Missing optional component → reported, never blocks.
- Unknown/undetectable required status fails closed (blocking).
- No automatic download, install, upgrade or repair; no DB account creation; no process launch.
- Report fields: component id/name, Required/Optional, status (`Ready | Missing | VersionMismatch | NotApplicable | Unknown`), detected vs expected version (non-secret), dependent service/feature, fixed remediation text.
- **No secrets**: no passwords, worker/DB tokens, DPAPI payloads, API keys, cookies, environment dumps, or raw command output. Paths limited to approved install/user-data roots.
- Workflow: Diagnostics screen shows one row per component → **Recheck** re-runs the read-only preflight → summary names the exact failing component and blocked service with clear repair text.

Full schema and sequence: `system-requirements-and-diagnostics-contract.md`.

---

## 5. Uvicorn 0.30.6 compatibility status

The pinned version is `uvicorn==0.30.6` **[VERIFIED]** `worker/requirements.txt`. The active dev venv contains 0.54.0; R1 verified the launcher against 0.54.0.

R2 found offline copies of the exact pinned release (dist-info `Version: 0.30.6`) in local POC virtual environments and inspected its source read-only — **no install, downgrade or process launch occurred**:

- `uvicorn/main.py` 0.30.6 defines `run(app, *, host="127.0.0.1", port=8000, …, access_log=True, …)` — all three kwargs used by `worker/launcher.py` (`host`, `port`, `access_log`) are supported.
- Its CLI defines 47 Click options and **zero** `state-dir`/`state_dir` references, confirming the old `-m uvicorn … --state-dir` command was unsupported in 0.30.6 too.
- The `run()` body (128 lines) contains no `sys.argv`, `click.` or `main(` references; it builds `Config`/`Server` directly, so the launcher's normalised `sys.argv` reaches `main.py` unchanged.
- `uvicorn/__init__.py` exports `run` with `__version__ = "0.30.6"`.

A focused test (`worker/tests/test_launcher.py::test_uvicorn_run_kwargs_are_pinned_30_6_compatible`) asserts the launcher passes only that stable 0.30.6 kwargs subset and never forwards state-dir or CLI-only flags. State-directory propagation, loopback host and reserved-port handling are covered by the other launcher tests. Runtime behavior on a machine actually running 0.30.6 remains **[ASSUMPTION]** (source/API verified, server not started).

---

## 6. Unverified / unresolved

- Python 3.12 compatibility vs local 3.14.7 dev venv — **[ASSUMPTION]**.
- Chromium revision / offline layout — **[OPEN]** O-E2.
- WebView2 minimum build / offline strategy — **[OPEN]** O-B2/O-B3.
- Packaged runtime layout, exact MSVC/SDK versions — **[ASSUMPTION]**, O-E1.
- Exact Uvicorn 0.30.6 API availability — see §5 and completion report.
