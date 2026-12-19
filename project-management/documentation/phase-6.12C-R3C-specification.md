# ApplyMate — Phase 6.12C-R3C Specification
## Scope & Planning — Architecture and Technical Specification (R3C-0)

| Field | Value |
|---|---|
| Document | `project-management/documentation/phase-6.12C-R3C-specification.md` |
| Gate | Phase 6.12C-R3C-0 (documentation only) |
| Status | **DRAFT — planning input only. Not an approved implementation plan.** |
| Repository | `C:\xampp\htdocs\Laravel\ApplyMate` |
| Approved baseline | branch `main`, commit `cf371b8d98a727b7e9f09343f9fc79aa3eef6190` |
| Canonical backend | `backend/` |
| Canonical frontend | `frontend/` (currently **untracked**) |
| Worker | `worker/` |
| Date authored | 2026-11-18 |
| Authorisation | Phase 6.12C-R3C-0 gate instructions |

> **Provenance note.** No R3C specification existed in the repository before this document. Gate A8E verified that the only project documents were root `README.md` (9 071 B) and `backend/README.md` (4 109 B, stock Laravel text), and that tracked-doc searches for `R3C`, `6.12C`, `Tauri`, `desktop shell`, `packaging`, `installer`, `NSIS`, `WiX`, and `sidecar` returned no genuine hits. This document is therefore **newly authored** from (a) the approved architecture decisions supplied in the R3C-0 authorisation and (b) read-only observations of the repository. It must not be read as evidence that R3C requirements were previously documented.

## Correction history

| Revision | Change | Status |
|---|---|---|
| R1 | **Technical correction** to §B.2.1: the runtime-allocated Laravel origin must not be hard-coded in `tauri.conf.json`; use a Tauri 2 runtime API such as `WebviewWindowBuilder` after validating the API/lifecycle for the selected version. Proposed detail only — **not implemented**. | Correction applied; implementation not authorised |
| R1 | §C.5 clarifies shared backend/DB, runtime-only Browser Dashboard availability, and that closing the shell must not silently stop services the user wants to keep; new OPEN items O-C2 / O-C3. | Applied; lifecycle depends on R3E |
| R1 | §A.6 / §B.8 / §G.1 / §O: O-A1 explicitly **undecided**; no shell/process/filesystem capability assumed approved; `R3C-1` stays minimal. | Applied |
| R1 | §N gate sequencing tightened for `R3C-GIT-0`, `R3C-1`, `R3C-2`, `R3E-1/2`, `R3C-3`. | Applied; all gates still require explicit approval |

---

## Evidence legend

Every substantive statement in this document carries one of these labels:

| Label | Meaning |
|---|---|
| **[VERIFIED]** | Directly observed read-only in the repository during R3C-0. Path and observation are stated. |
| **[APPROVED]** | Established project decision supplied in the R3C-0 authorisation or earlier approved gates. Not re-litigated here. |
| **[RECOMMENDED]** | Author's proposal. **Not approved.** Requires explicit user acceptance before implementation. |
| **[OPEN]** | Cannot be decided safely from current evidence. Requires an explicit user decision. |
| **[BLOCKER]** | Known blocker recorded in the R3C-0 authorisation and/or re-verified here. Not resolved by this document. |

---

## Baseline snapshot (read-only, at gate time)

| Item | Observation | Label |
|---|---|---|
| Branch / HEAD | `main` / `cf371b8d98a727b7e9f09343f9fc79aa3eef6190` | [VERIFIED] |
| Committed scope | 231 files = 228 `backend/` + 3 `worker/`; 0 `frontend/`, 0 root-tree | [VERIFIED] |
| Staged / modified / untracked | `0` / `9` (root tree) / `86` | [VERIFIED] |
| Untracked composition | `frontend/` 48, root tree 37, `worker/__pycache__/main.cpython-314.pyc` 1 | [VERIFIED] |
| `docs/` directory | did not exist before this gate | [VERIFIED] |
| `frontend/package.json` build script | `vue-tsc -b && vite build` | [VERIFIED] |
| Frontend dependencies | Vue 3, Vue Router, Pinia, Axios; Vite 6, TypeScript 5, Tailwind 4, `vue-tsc` | [VERIFIED] |
| `frontend/vite.config.ts` | dev proxy only (`/sanctum`, `/api`, `/up` → `VITE_API_PROXY_TARGET`, default `http://127.0.0.1:8000`); **no `build.outDir`, no `build.manifest`, no `rollupOptions.input`** | [VERIFIED] |
| `frontend/src/services/api.ts` | `baseURL = ${VITE_API_URL ?? ''}/api/v1`, `withCredentials: true`, comment states same-origin Laravel serving | [VERIFIED] |
| `backend/resources/views/app.blade.php` | `@vite(['resources/css/app.css', 'resources/js/app.js'])` guarded by `file_exists(public_path('build/manifest.json'))` | [VERIFIED] |
| `backend/routes/web.php` | `/` and SPA fallback render `view('app')` with `Cache-Control: no-store`; fallback excludes `api/*`, `sanctum/*`, `storage/*`, `build/*`, `spa/*`, `assets/*` | [VERIFIED] |
| `backend/bootstrap/app.php` | loopback-only `trustHosts` (127.0.0.1, localhost, subdomains disabled), `EnforceTrustedHost`, `statefulApi()`, `SecurityHeaders` on web + exception responses, JSON 401/500 handling | [VERIFIED] |
| `backend/config/sanctum.php` | stateful list appends `Sanctum::currentRequestHost()`; guard `web` | [VERIFIED] |
| `backend/config/cors.php` | `supports_credentials = true`; fixed dev-origin allowlist (`8000`, `8088`, `5173`) | [VERIFIED] |
| `backend/config/services.php` | `browser_worker.url` (`BROWSER_WORKER_URL`, default `http://127.0.0.1:8100`), `browser_worker.token` (`BROWSER_WORKER_TOKEN`) | [VERIFIED] |
| `backend/config/session.php` | `SESSION_DRIVER` default `database`; `SESSION_DOMAIN` from env; `same_site` default `lax`; `http_only` default `true` | [VERIFIED] |
| PHP on PATH | `PHP 8.4.24 (cli) ZTS Visual C++ 2022 x64`; `composer.json` requires `php ^8.2` | [VERIFIED] |
| `worker/requirements.txt` | `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`, `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1` | [VERIFIED] |
| `worker/main.py` | `WORKER_TOKEN` + `X-Worker-Token` check, `/health`, `/tasks`, `HEADLESS`, `LARAVEL_BASE_URL` | [VERIFIED] |
| `scripts/` | `start-dev.ps1` (17 329 B), `status-dev.ps1` (20 986 B), `stop-dev.ps1` (9 728 B); managed state at `%TEMP%\applymate-runtime\services.json` | [VERIFIED] |
| FFmpeg references | **0** hits across tracked `*.php`, `*.py`, `*.json`, `*.md`, `*.ps1`, `*.txt` | [VERIFIED] |
| Document/PDF generation | `backend/app/Services/DocumentExportService.php` uses Dompdf, PhpWord, and PDF parser | [VERIFIED] |
| Tauri / Rust skeleton | `src-tauri/`, `frontend/src-tauri/`, `backend/src-tauri/`, `tauri.conf.json`, `Cargo.toml`, `installer/`, `build/windows/` — **all absent** | [VERIFIED] |
| Code-signing certificate | none confirmed | [BLOCKER] |

---

# A. Phase objective and boundaries

## A.1 Objective [APPROVED]

Deliver a **local-first Windows Desktop App** using Tauri 2 and a **Browser Dashboard**, both consuming the **same Laravel 12 API, the same MariaDB database, and the same Python worker**, with **separate cookie/session stores**. Runtime must be independent of XAMPP and must leave an existing XAMPP installation untouched.

## A.2 R3C Desktop Shell [APPROVED scope]

- Create the Tauri 2 shell (`src-tauri/`) and its Vue integration.
- Host/launch the Laravel-served SPA in the desktop webview.
- Provide the minimal IPC surface for Runtime Manager status/start/stop.
- Implement desktop window lifecycle and graceful close behaviour.

## A.3 R3C Windows Packaging [APPROVED scope]

- Produce an **Inno Setup** installer installing to `C:\Program Files\ApplyMate\`.
- Bundle/verify the private runtimes and application payload (§E).
- Create shortcuts; implement preserve-user-data install/upgrade/uninstall behaviour.
- Handle the WebView2 prerequisite and offline-install considerations.

## A.4 R3E Runtime Manager [APPROVED — separate responsibility]

The following belong to **R3E Runtime Manager**, not R3C, unless a later explicit decision reassigns them:

- Implementing service start/stop/status orchestration.
- Allocating and propagating dynamic ports at runtime.
- PID + executable-path + creation-time ownership validation and process termination.
- Crash detection, restart policy (approved policy: **no automatic restart**), and managed logs.
- Generating and rotating first-run secrets.
- Setting production `APP_ENV` and applying runtime `.env` values.

R3C may **define the contract** (§G) and may provide a thin shell-side adapter, but must not absorb R3E implementation.

## A.5 Explicitly out of R3C scope

- PAT / bearer-token authentication for the SPA (**prohibited** as a second auth architecture without explicit approval).
- A second origin for the SPA (e.g. `file://`, `tauri://`, or a separate static host) serving `/api/v1` cross-origin.
- Database migration against live user data during packaging or first-run.
- Processing, retrying, or flushing any of the six preserved queue jobs (IDs `1`, `2`, `4`, `7`, `11`, `13`).
- Auto-start on Windows login.
- Automatic updates and release signing pipeline (future phase; see §J and §N).
- Any change to XAMPP, the root Laravel tree, `.qodo`, or existing `.env` files.

## A.6 Outstanding boundary question [OPEN]

- **O-A1:** Is the Runtime Manager implemented *inside the Tauri Rust process* or as a *separate helper executable* invoked by the shell? **No decision has been made.** This changes capability scope, failure isolation, and the IPC contract.
  - The analysis in this document mentioning a separate helper with a narrow local IPC/HTTP control surface is a **[RECOMMENDED]** option only — it is **not an approved decision**.
  - **No `shell:*`, `process:*`, or broad `fs:*` capability may be granted on the assumption that the helper approach has been approved.** The final IPC and capability design must follow an explicit user-approved decision.
  - Until that decision is made, **`R3C-1` remains a minimal shell skeleton with no real process-management capability** (§N).
  - Delay consequence: capability list, process-ownership rules, and the shell↔manager IPC contract cannot be finalised.

---

# B. Desktop shell architecture

## B.1 Tauri 2 evaluation [APPROVED choice + RECOMMENDED details]

Tauri 2 is **approved** as the shell. It is a good fit here because the SPA already exists as a Vite/Vue build and the webview can render the Laravel-served document, avoiding a second SPA hosting path. The trade-off is that the Windows WebView2 runtime must be present or bootstrapped, and the shell must not be granted capabilities that duplicate the Runtime Manager's job.

## B.2 Application structure [RECOMMENDED]

```
ApplyMate/
├── backend/                 # canonical Laravel API + SPA shell (existing)
├── frontend/                # canonical Vue source (existing, untracked)
├── worker/                  # canonical Python worker (existing)
├── docs/                    # this specification
└── src-tauri/               # NEW — Tauri 2 shell (does not exist yet)
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── icons/
    └── src/
        ├── main.rs          # entry point
        └── lib.rs           # app setup, state, commands
```

### B.2.1 Dynamic Laravel URL — technical correction **[TECHNICAL CORRECTION — PROPOSED IMPLEMENTATION DETAIL; NOT IMPLEMENTED]**

> **Technical correction (R1).** The earlier formulation in this section implied that the runtime-allocated Laravel origin could be declared directly in `tauri.conf.json` as a known URL. That implication is **incorrect** and is withdrawn. The runtime port is not known at build time, and a development port must never become the packaged production URL.

The corrected approach is:

1. **Keep `tauri.conf.json` independent of an unknown runtime port.** It must not contain a hard-coded `http://127.0.0.1:<port>/` value, and no development port (for example `8000` or `8080`) may be used as the packaged production URL.
2. **Resolve the origin at runtime.** After the Runtime Manager reports the allocated Laravel loopback origin, create or navigate the main WebView through an appropriate **Tauri 2 runtime API**, such as `WebviewWindowBuilder` (or the equivalent window/navigation builder in the selected Tauri 2 release). The exact API name, builder lifecycle, and whether the window should be created lazily or navigated after creation **must be verified against the selected Tauri 2 version before implementation**.
3. **Validate before navigating.** Accept only the reported loopback origin (`127.0.0.1` or `localhost` with the allocated port), and restrict subsequent navigation to that approved origin. External links go to the system browser (§B.3, O-B1).
4. **Do not implement this in the correction gate.** This is a **proposed implementation detail**, not an existing feature. No Tauri source files, build configuration, or navigation code may be created under this gate.
5. **Lifecycle compatibility is unresolved.** The interaction between window creation, Runtime Manager readiness, and close/shutdown behaviour depends on the R3E design (§B.6, §C.5, O-A1) and is **[OPEN]**.

[TECHNICAL CORRECTION — PROPOSED IMPLEMENTATION DETAIL; NOT IMPLEMENTED]

## B.3 Vue integration [VERIFIED + RECOMMENDED]

- [VERIFIED] `frontend/` is Vite 6 + Vue 3 + TS; `frontend/src/services/api.ts` uses a relative `/api/v1` base when `VITE_API_URL` is empty.
- [RECOMMENDED] Build once from `frontend/` and publish the output into Laravel's `public/build/` (§D). The Tauri webview therefore loads the *same compiled SPA* as the browser dashboard — no separate desktop bundle of the SPA.
- [RECOMMENDED] The Rust shell exposes only a thin `invoke` API (e.g. `runtime_status`, `runtime_start`, `runtime_stop`, `open_external_link`). All application data flows over HTTPS-less **loopback HTTP** to Laravel; the Rust layer must not become a generic HTTP proxy.
- [OPEN] **O-B1:** Whether the webview is allowed to navigate to arbitrary external links (job listings) in the system browser only, or in a restricted in-app window. **Recommended:** system browser only; never an unrestricted in-app webview.

## B.4 Laravel backend integration [APPROVED + VERIFIED]

- [APPROVED] One loopback origin serves the SPA document and `/api/v1`; no dev proxy, no PAT, no injected API URL in the packaged app.
- [VERIFIED] `backend/routes/web.php` already renders the SPA shell for `/` and client-side routes, while excluding reserved API/asset prefixes from the fallback.
- [VERIFIED] `backend/config/sanctum.php` appends `Sanctum::currentRequestHost()`, so an allocated port is accepted as a stateful origin — but **only** because loopback `trustHosts` is active.
- [VERIFIED] `backend/bootstrap/app.php` comments state that TrustHosts is inactive under `APP_ENV=local` and that packaged runtime must use non-`local` `APP_ENV`. This is a hard prerequisite (R3E).

## B.5 WebView2 requirements [RECOMMENDED / OPEN]

- Tauri 2 on Windows depends on Microsoft Edge WebView2 Runtime. Installer must detect presence and either bootstrap it or refuse with a clear message. [RECOMMENDED]
- [OPEN] **O-B2:** Offline installer must either embed the WebView2 bootstrapper or document an online prerequisite step. Delay consequence: offline-install acceptance criterion cannot be finalised.
- [OPEN] **O-B3:** Minimum supported Windows version and WebView2 build number. Delay consequence: installer prerequisite check cannot be written.

## B.6 Window lifecycle [RECOMMENDED]

| Event | Behaviour |
|---|---|
| Launch | Shell starts, asks Runtime Manager for status; if services are down, **manual** start is offered (no automatic startup). |
| Close (X) | Close the shell window gracefully. **Do not unconditionally stop services:** if the user intentionally chooses to keep the Browser Dashboard available, the local runtime must remain running (§C.5). Any shutdown is a controlled Runtime Manager operation — never kill by PID alone (§G). Final behaviour depends on the approved R3E design and is **[OPEN]** as **O-C2**. |
| Minimize | Default OS behaviour. Tray minimisation is **not** approved; [OPEN] **O-B4** if desired. |
| Crash/hang | Runtime Manager detects and reports; shell shows an error and offers controlled stop. No automatic restart. |
| Reopen while running | [OPEN] **O-B5:** single-instance policy and whether an existing Runtime Manager is adopted or reported as a conflict. Recommended: detect and adopt/read-only status, never kill unmanaged processes. |

## B.7 Rust ↔ local services communication [RECOMMENDED]

- Control plane: Tauri `invoke` → Runtime Manager (local IPC or loopback control endpoint) for `start`, `stop`, `status`, `health`.
- Data plane: webview → Laravel over the allocated loopback origin only (existing Axios client).
- Worker is reached **only by Laravel** (`backend/config/services.php`), never directly from the webview. Worker token must never reach frontend code or installer payload.
- No shell-side TLS termination, no port forwarding to non-loopback interfaces.

## B.8 Minimum Tauri capabilities [RECOMMENDED — not yet final]

| Capability | Decision |
|---|---|
| `core:default` baseline | start here, then subtract |
| `core:app` (version/meta) | allowable if needed for UI |
| `core:event` / lifecycle | allowable for shutdown coordination |
| `fs:*` | **deny** unless a concrete, reviewed write path is required |
| `shell:*` | **deny** in webview-facing capability; process work belongs to Runtime Manager |
| `process:*` | **deny** |
| `dialog:*` | only if a native file picker is actually required — [OPEN] **O-B6** |
| `http:*` | **deny**; keep data traffic in the webview/Axios client |
| Window URL / navigation | restrict to the allocated loopback origin; external links to system browser |

Capability set must be re-reviewed after O-A1 (Runtime Manager placement) is decided. **No decision has been made** between an in-process Rust manager and a separate helper executable; therefore no `shell:*`, `process:*`, or broad `fs:*` capability may be granted on the assumption that the helper approach was approved. Until O-A1 is settled, `R3C-1` uses only the minimal capabilities needed for a test-page shell (§N). Broad shell, filesystem, or process permissions are **not** granted by default.

---

# C. Browser Dashboard architecture

## C.1 Shared components [APPROVED + VERIFIED]

| Component | Sharing model |
|---|---|
| Laravel backend | Same installed `backend/` tree, one process, one origin. [APPROVED] |
| SPA build | Same compiled output published to `backend/public/build/`; browser receives it from Laravel. [VERIFIED Blade + RECOMMENDED pipeline] |
| API routes | Same `/api/v1/*` routes in `backend/routes/api.php`, including `/v1/health`. [VERIFIED] |
| Database | Same MariaDB instance and `applymate` schema; one data directory under `%APPDATA%\ApplyMate\`. [APPROVED] |
| Auth implementation | Same Laravel Sanctum SPA cookie/session code (`AuthController`, `config/sanctum.php`, `config/session.php`); no separate auth stack. [APPROVED + VERIFIED] |
| Worker | Same Python worker with one shared `WORKER_TOKEN`. [APPROVED + VERIFIED] |

## C.2 Session separation [APPROVED]

Desktop WebView2 and the user's browser maintain **separate cookie jars / session stores**. Therefore:

- Each surface must log in independently, even for the same user account.
- Each login creates a distinct Laravel session row (`SESSION_DRIVER=database`).
- Logging out in one surface does **not** log out the other.
- CSRF cookie and Sanctum stateful cookie are per-surface; the 401/419 interceptor in `frontend/src/services/api.ts` handles expiry per surface. [VERIFIED]

## C.3 Expected login behaviour [RECOMMENDED]

1. User opens either surface at the allocated loopback origin.
2. Laravel serves the SPA shell from `backend/routes/web.php` with `no-store`.
3. SPA calls `GET /sanctum/csrf-cookie`, then `POST /api/v1/login` with `withCredentials: true`.
4. Stateful auth succeeds because the request host is an approved loopback host and is included in the Sanctum stateful list.
5. Non-stateful requests receive JSON `401` before validation/credential checks (existing `AuthController::sessionRequired()` behaviour in the canonical backend). [VERIFIED]

## C.4 Browser Dashboard exposure boundary [APPROVED + OPEN]

- [APPROVED] Services bind to loopback only. The browser dashboard is reached from the same machine at `http://127.0.0.1:<port>/`.
- [OPEN] **O-C1:** Is remote/LAN browser access ever allowed? If yes, TrustHosts, CORS, cookie `secure`/`same_site`, and threat model must all be redesigned. **Recommended:** no; loopback-only. Delay consequence: network security acceptance criteria cannot be closed.

## C.5 Browser Dashboard availability and service lifecycle [APPROVED + OPEN]

**Verified/approved facts:**

- [APPROVED] The desktop shell and the Browser Dashboard share **the same local Laravel backend instance and the same local database** (§C.1). They are two views of one installation, not two stacks.
- [APPROVED] The Browser Dashboard is available **only while the local ApplyMate runtime is running**. It is not a hosted service; there is no mandatory VPS or cloud server. If the local backend/MariaDB are stopped, the dashboard cannot serve data.
- [APPROVED] Startup is **manual only**. No background startup, no Windows auto-start, and no automatic restart are introduced by any part of this design.

**Open lifecycle behaviour:**

- [OPEN] **O-C2:** What exactly happens to the running services when the desktop shell is closed? Closing the shell **must not automatically stop services if the user intentionally chooses to keep the Browser Dashboard available**. Options include (a) prompt the user on close, (b) always leave services running until explicitly stopped, (c) stop only when the shell was the sole consumer. **Recommended:** (a) prompt, with an explicit persist/stop choice and no silent default that discards user intent.
- The final service-lifecycle behaviour **depends on the approved R3E Runtime Manager design**, including how ownership and "last consumer" are determined. R3C must not pre-empt that decision (§A.4, §G).
- [OPEN] **O-C3:** Where the user explicitly starts/stops the runtime when no desktop shell is open (e.g. tray control vs. a separate launcher). **Recommended:** defer to R3E; do not add a background resident process in R3C.

No background startup, Windows auto-start, or automatic restart is authorised by this clarification.

---

# D. Build and asset pipeline

## D.1 Verified current state

| Observation | Detail | Label |
|---|---|---|
| `frontend/dist/` | exists, contains `index.html` + 27 hashed assets, **no `manifest.json`**; `index.html` references `/assets/index-*.js` | [VERIFIED] |
| `backend/public/build/` | exists, contains `manifest.json` + 13 assets; manifest keys include `resources/css/app.css` and `resources/js/app.js` | [VERIFIED] |
| Build-output divergence | the two output sets have different hashes and different page inventories (`frontend/dist` includes AiSettings, Analytics, BrowserAutomation, JobSources, Preferences, SavedSearches, SavedSearches CSS — absent from `backend/public/build`) | [VERIFIED] |
| `backend/public/build` Git status | ignored by `backend/.gitignore:3` (`/public/build`); **not** in commit `cf371b8` | [VERIFIED] |
| `frontend/` Git status | 48 untracked files; **no committed baseline** | [VERIFIED + BLOCKER] |
| Vite config | `frontend/vite.config.ts` defines no production build output, no manifest generation, no explicit inputs | [VERIFIED] |

**Consequence:** a fresh checkout of `cf371b8` has no `public/build/manifest.json`, so `backend/resources/views/app.blade.php` falls into its "frontend assets are not built yet" branch. The current on-disk `backend/public/build/` and `frontend/dist/` are **divergent local artifacts**, not a reproducible build. This must be resolved before packaging.

## D.2 Target pipeline [RECOMMENDED]

1. Source of truth: `frontend/` (after Git hygiene gate K.2).
2. Production build command, executed with `VITE_API_URL` **empty** so `api.ts` resolves `/api/v1` on the same origin:
   `cd frontend && npm ci && npm run build` with a production Vite config that sets:
   - `build.manifest = true`
   - `build.outDir` → `../backend/public/build` (or an equivalent publish step that copies the result there)
   - `build.rollupOptions.input` keys matching the Blade handles `resources/css/app.css` and `resources/js/app.js`
   - `build.sourcemap = false`
3. Laravel serves the SPA and API from one origin; `backend/resources/views/app.blade.php` `@vite()` reads the published manifest.
4. Development keeps `npm run dev` + Vite proxy (existing behaviour) and is **not** the packaged path.
5. Package payload includes only the verified `backend/public/build/**` tree — never `frontend/node_modules/`, `frontend/.env`, source `.ts`/`.vue`, or `frontend/dist/`.

## D.3 Build verification [RECOMMENDED]

- Assert `backend/public/build/manifest.json` exists and contains the exact Blade handle keys.
- Assert each referenced asset file exists and is non-empty; record a SHA-256 manifest of the published tree in build logs.
- Assert no `VITE_*` secret-like value is embedded (Vite inlines at build time); build from a sanitized environment.
- Assert the built `index.html`/Blade shell contains no external font/CDN dependency that CSP blocks. **[VERIFIED]** `backend/resources/views/app.blade.php` references `https://fonts.bunny.net`, which the existing CSP blocks — accepted cosmetic issue, acceptance criteria should not depend on that font loading.
- Assert a cold-checkout build reproduces the same asset filenames/content for a pinned dependency lockfile.

## D.4 Blocker record [BLOCKER]

- `frontend/` has no approved reproducible Git baseline (blocker 1).
- Build outputs are divergent and untracked (this section).

---

# E. Runtime packaging strategy

## E.1 Components to package [APPROVED targets]

| Component | Target version | Status |
|---|---|---|
| PHP | 8.4 runtime + required extensions | [APPROVED target]; [VERIFIED] local `PHP 8.4.24 (cli) ZTS` |
| MariaDB | 10.11 LTS | [APPROVED target] |
| Python | 3.12 runtime | [APPROVED target] |
| FastAPI worker | pinned via `worker/requirements.txt` | [VERIFIED pins] |
| Playwright + Chromium | pinned `playwright==1.47.0` + matching browser build | [VERIFIED pin; browser revision unresolved] |
| FFmpeg | **exclude unless actually required** | [VERIFIED] 0 code references; [RECOMMENDED] do not bundle |

## E.2 Runtime requirements to verify [RECOMMENDED / OPEN]

- PHP extensions required by `backend/composer.json` and code paths: `dom`, `mbstring`, `xml`, and image handling used by Dompdf/PhpWord. **[BLOCKER]** PHP `gd` was reported missing in the prior environment audit; the exact extension set and whether Dompdf needs `gd` for the project's PDF features must be verified on the packaged runtime before release.
- `composer.json` declares `php ^8.2` only — no `ext-*` declarations. [VERIFIED]
- Queue driver default is `database`; no external broker needed. [VERIFIED]
- [OPEN] **O-E1:** Whether to ship a portable PHP/MariaDB/Python distribution or per-machine installs. Recommended: application-private portable runtimes under `C:\Program Files\ApplyMate\runtime\`, isolated from XAMPP. Delay consequence: directory layout, licensing review, and installer size cannot be finalised.
- [OPEN] **O-E2:** Playwright Chromium revision and its offline installation/cache layout. Delay consequence: offline installer cannot be made reproducible.

## E.3 Runtime directory layout [RECOMMENDED]

```
C:\Program Files\ApplyMate\                # program files (installer-owned)
├── ApplyMate.exe                          # Tauri shell
├── runtime\
│   ├── php\                               # php.exe + php.ini + extensions
│   ├── mariadb\                           # mysqld.exe + config
│   ├── python\                            # python.exe + venv
│   │   └── venv\Lib\site-packages\        # fastapi, uvicorn, playwright, ...
│   └── chromium\                          # Playwright browser payload
├── app\
│   ├── backend\                           # Laravel source + public/build
│   └── worker\                            # worker/main.py + pinned deps
├── config\                                # non-secret runtime templates only
└── legal\                                 # licences / notices (§L)

%APPDATA%\ApplyMate\                       # user data (never installer-owned)
├── .env                                   # generated at first run, secrets
├── database\                              # MariaDB data directory
├── storage\                               # Laravel storage (logs, sessions, uploads)
├── backups\
└── runtime-state\                         # PIDs, ports, health, logs (R3E)
```

## E.4 Version pinning, checksums, verification [RECOMMENDED]

- Pin exact runtime versions and record SHA-256 for every downloaded archive in a signed/committed manifest before packaging.
- Verify checksums at installer build time and again at install time.
- Record versions and checksums in `legal/` and in build evidence.
- Do **not** download or copy runtime files during R3C-0 (gate restriction).
- Redistribution licensing must be reviewed per component (§L) before any installer is produced.

## E.5 Worker runtime notes [VERIFIED + RECOMMENDED]

- `worker/.env.example` keys: `WORKER_HOST`, `WORKER_PORT`, `WORKER_TOKEN`, `LARAVEL_BASE_URL`, `HEADLESS` (values never read or printed in this gate).
- `backend/config/services.php` consumes `BROWSER_WORKER_URL` and `BROWSER_WORKER_TOKEN`; first-run provisioning must generate one strong token and write it to both surfaces (§F).
- Worker must bind loopback and enforce its `X-Worker-Token` header check ([VERIFIED] in `worker/main.py`).

---

# F. First-run provisioning

## F.1 Required safe sequence [APPROVED steps + RECOMMENDED implementation]

| # | Step | Safety rule |
|---|---|---|
| 1 | Validate installation and runtime prerequisites | Read-only checks: PHP/MariaDB/Python/webview executables, extensions, writable `%APPDATA%\ApplyMate\`, port availability. Never modify XAMPP. |
| 2 | Allocate available loopback ports | Preferred MariaDB 3307 (fallback 3308–3317), Laravel 8080–8090, worker 8100–8110. [APPROVED] Detect conflicts; bind loopback only. |
| 3 | Generate application secrets | Generate `APP_KEY` and worker token with a CSPRNG; write to `%APPDATA%\ApplyMate\.env` with restrictive ACLs. Never copy from XAMPP or installer payload. |
| 4 | Provision dedicated DB account | Create a dedicated user with a strong generated password; **must not inherit the empty-password XAMPP root account**. [BLOCKER 6] |
| 5 | Initialise database non-destructively | Create a fresh datadir under `%APPDATA%\ApplyMate\database\` only if absent. **Never** `migrate:fresh`, `db:wipe`, drop, or truncate. |
| 6 | Run approved migrations safely | `php artisan migrate` (idempotent, forward-only) against the dedicated account; verify migration status. No seeding of demo data without consent. |
| 7 | Configure Sanctum / session origins | Set `APP_URL`, `SANCTUM_STATEFUL_DOMAINS`, `SESSION_DOMAIN` to the allocated loopback origin; ensure non-`local` `APP_ENV`. [VERIFIED dependency: `bootstrap/app.php`] |
| 8 | Provision first administrator securely | Interactive/secure flow; no default password, no printed credentials. Store only a password hash. |
| 9 | Start and verify worker | Bind loopback, pass generated token, confirm `/health`. |
| 10 | Health checks | Laravel `/up` and `/api/v1/health`, worker `/health`, DB connectivity, SPA document 200, API 401 behaviour for unauthenticated calls. |

## F.2 Interrupted setup and recovery [RECOMMENDED]

- Provisioning must be **idempotent and resumable**: each step records completion state in `%APPDATA%\ApplyMate\runtime-state\`.
- On restart, skip completed steps; never re-run secret generation over an existing `.env` (would invalidate sessions/tokens).
- If a step fails, report precisely and leave user data intact; offer "retry step" / "abort" only.
- Never delete the datadir, `.env`, storage, backups, or existing queue jobs to recover from a failed setup.
- If a partial database exists, verify migration state and continue forward-only; do not reset.
- [APPROVED] Do not process existing queue jobs during packaging or first-run setup. **[BLOCKER 10]** six preserved jobs (IDs `1`, `2`, `4`, `7`, `11`, `13`) must remain untouched.

## F.3 Blockers [BLOCKER]

- First-run `.env` and secret provisioning is **not implemented** (blocker 5).
- Production `APP_ENV` configuration belongs to R3E and is **not implemented** (blocker 8).
- Current XAMPP DB account has an empty password; packaged runtime must not inherit it (blocker 6).

---

# G. Runtime Manager interface

## G.1 Contract ownership [APPROVED]

Implementation is **R3E**. R3C defines only the interface the shell consumes. **O-A1 is undecided:** if the manager is placed inside the Tauri process the interface remains unchanged, but the capability scope changes; if it is a separate helper, IPC transport and capability requirements differ. No capability grant may assume either outcome until the user decides.

## G.2 Operations [RECOMMENDED contract]

| Operation | Input | Output |
|---|---|---|
| `start` | requested services (mariadb, laravel, queue, scheduler, worker) | per-service start result, allocated ports |
| `stop` | service set or `all` | graceful stop result per service |
| `status` | — | per-service state, PID, executable path, start time, port |
| `health` | — | Laravel `/up`, `/api/v1/health`, worker `/health`, DB probe |
| `logs` | service, tail length | controlled log excerpt (secrets redacted) |

## G.3 Startup dependency order [APPROVED + RECOMMENDED]

1. MariaDB → 2. Laravel backend → 3. queue worker → 4. scheduler → 5. Python worker → 6. SPA readiness probe. [APPROVED order, from root `README.md`]
Stop in reverse order. No automatic restart on crash.

## G.4 Process ownership validation [APPROVED — mandatory]

- Track **PID + executable path + process start time** for every managed process.
- Before any termination, re-read all three and require an exact match; otherwise refuse and report.
- Never terminate by PID alone, never kill unmanaged processes, never treat a port conflict as ownership.
- Existing `scripts/start-dev.ps1` / `status-dev.ps1` / `stop-dev.ps1` already demonstrate managed-PID state at `%TEMP%\applymate-runtime\services.json`; [RECOMMENDED] treat them as design reference only, not as the packaged implementation (their state location is `%TEMP%`, not `%APPDATA%`).

## G.5 Crash detection, logs, errors [RECOMMENDED]

- Detect unexpected exit via monitored handles; mark service `crashed`, capture exit code, append to controlled log.
- No restart. Present a clear error with last log lines to the user.
- Redact secrets from all log output; never print `.env` values, tokens, cookies, or CSRF values.

## G.6 Boundary note [RECOMMENDED]

R3C must not call `php artisan queue:work` against preserved jobs during first-run or packaging (§F, §H). Runtime Manager's normal queue operation is a separate, explicitly authorised concern.

---

# H. Data protection

## H.1 Persistent data directory [APPROVED]

All user data lives under `%APPDATA%\ApplyMate\` (§E.3). Program files under `C:\Program Files\ApplyMate\` are installer-owned and must never hold mutable user state.

## H.2 Data classes [RECOMMENDED]

| Class | Location | Preservation |
|---|---|---|
| MariaDB datadir | `%APPDATA%\ApplyMate\database\` | Preserve on upgrade/uninstall |
| Laravel storage | `%APPDATA%\ApplyMate\storage\` (sessions, logs, generated docs, uploads) | Preserve |
| Runtime secrets | `%APPDATA%\ApplyMate\.env` | Preserve; never in installer |
| Backups | `%APPDATA%\ApplyMate\backups\` | Preserve |
| Runtime state/logs | `%APPDATA%\ApplyMate\runtime-state\` | May be reset, never delete user data |
| Queue jobs | MariaDB datadir | Preserve; do not process during packaging/first-run |

## H.3 Upgrade / uninstall [APPROVED + RECOMMENDED]

- Upgrade: overwrite program files only; never touch `%APPDATA%\ApplyMate\`; run forward-only migrations if schema changed.
- Uninstall: remove program files and shortcuts; **leave user data by default**. Offer explicit, separately-confirmed data removal only as an opt-in with a clear warning.
- Recovery from interrupted upgrade: installer records a transaction marker; on failure, restore previous program files or report and leave data intact. Never "repair" by deleting the datadir.

## H.4 Explicit consent [APPROVED]

Any destructive data operation requires explicit, informed user consent. No gate in this phase authorises deletion of data, resetting databases, flushing queues, or cleaning caches with broad commands.

---

# I. Windows installer strategy

## I.1 Inno Setup evaluation [APPROVED choice + RECOMMENDED details]

Inno Setup is **approved** for the Windows installer. It supports per-machine install into Program Files, shortcut creation, upgrade/uninstall scripting, and prerequisite handling. Its scripting language is adequate for the preserve-data rules in §H.

## I.2 Installer parameters [RECOMMENDED]

| Item | Decision |
|---|---|
| Install directory | `C:\Program Files\ApplyMate\` [APPROVED]; requires administrator elevation |
| Per-user vs per-machine | Per-machine (matches Program Files target). [OPEN] **O-I1:** whether a per-user `%LOCALAPPDATA%` variant is also required |
| Permissions | Elevation only for Program Files install; runtime processes should not require admin |
| WebView2 prerequisite | Detect, bootstrap or block with clear message (§B.5) |
| Runtime installation | Place private runtimes under `runtime\`; never modify XAMPP or system PATH |
| Shortcuts | Start Menu "ApplyMate"; Desktop shortcut optional/opt-in [OPEN] **O-I2** |
| Uninstall | Remove program files + shortcuts; preserve `%APPDATA%\ApplyMate\` by default [APPROVED] |
| Upgrade | In-place program-file replacement; preserve data; forward-only migrations [APPROVED] |
| Offline | Bundle pinned runtimes and browser payload; otherwise declare online prerequisite (§B.5, O-E2) |

## I.3 Non-goals [APPROVED]

Do not create the installer in R3C-0. Do not bundle live `.env`, API keys, tokens, XAMPP configuration, the divergent root Laravel tree, or local databases/backups.

---

# J. Security and signing

## J.1 Signing status [BLOCKER]

- **No code-signing certificate has been confirmed.** Unsigned development builds are acceptable for internal testing only.
- Production release signing is a **future phase** requirement; do not claim signing availability. [BLOCKER 4]

## J.2 Required security properties [APPROVED + VERIFIED + RECOMMENDED]

| Property | Source |
|---|---|
| Loopback-only host validation | [APPROVED]; [VERIFIED] `trustHosts` + `EnforceTrustedHost` in `backend/bootstrap/app.php` |
| Non-`local` `APP_ENV` in packaged runtime | [VERIFIED] TrustHosts inactive under `local` |
| Sanctum stateful SPA auth only; no PAT | [APPROVED]; [VERIFIED] `config/sanctum.php` current-host placeholder |
| Shared worker token generated at first run | [APPROVED]; [VERIFIED] `worker/main.py` header check |
| Secrets never in source control or installer | [APPROVED]; [VERIFIED] `.env` files ignored, not committed |
| No CAPTCHA / Cloudflare / anti-bot bypass | [APPROVED] |
| No automatic submission or real email without explicit authorisation | [APPROVED] |
| Localhost not treated as inherently safe | [APPROVED] — validate Host, bind loopback, restrict capabilities, and assume hostile local processes exist |

## J.3 Integrity measures [RECOMMENDED]

- Installer binary: sign with an EV/OV code-signing certificate in production; publish SHA-256 for verification.
- Runtime binaries: verify SHA-256 against pinned manifest at build and install time (§E.4).
- Tauri capabilities: minimal set (§B.8); no broad filesystem/process permissions.
- Update authenticity (future): signed manifest + signature verification before applying any update; no silent updater in R3C.
- [OPEN] **O-J1:** certificate owner, type, and release-signing workflow. Delay consequence: production-release acceptance criteria cannot be met.

---

# K. Git and source-of-truth policy

## K.1 Canonical sources [APPROVED + VERIFIED]

| Path | Status | Action |
|---|---|---|
| `backend/` | committed at `cf371b8` (228 files) | canonical backend |
| `worker/main.py`, `requirements.txt`, `.env.example` | committed at `cf371b8` (3 files) | canonical worker |
| `frontend/` | **48 untracked files** | [BLOCKER 1] must be separately authorised and committed before packaging |
| `worker/__pycache__/main.cpython-314.pyc` | untracked **and unignored** | [BLOCKER 2] needs `worker/.gitignore`; do not delete without authorisation |
| Root Laravel tree (`app/`, `routes/`, `resources/`, `config/`, etc.) | divergent duplicate, lacks A6/A6-R1 hardening | [BLOCKER 9] **must not be packaged** |
| `backend/public/build/**` | ignored (`backend/.gitignore:3`), not committed | build output; publish at build time (§D) |
| Dependencies (`vendor/`, `node_modules/`, `.venv/`) | ignored | never commit |
| `.env`, `.env.example` secrets | real `.env` ignored; `.env.example` templates committed | never commit real secrets |
| Local databases, backups, logs, caches, probe/debug files | ignored | never commit or package |

## K.2 Recommended smallest separate Git hygiene gate [RECOMMENDED — not to be performed here]

**Gate `R3C-GIT-0`** (documentation/staging-plan only, then authorised execution):
- Add `frontend/` (48 files) to the repository with an explicit approved manifest and aggregate SHA-256.
- Add `worker/.gitignore` covering `__pycache__/`, `*.pyc`, `.venv/`; decide whether to delete the existing `.pyc` only after authorisation.
- Confirm no root-tree, secret, database, cache, or build-output files are staged.
- Do not touch the 9 modified root files or the divergent root Laravel tree.

Until this gate is authorised and completed, packaging has **no reproducible frontend source of truth**.

---

# L. Dependency and licensing inventory

## L.1 Components requiring review before redistribution [RECOMMENDED]

| Component | License status |
|---|---|
| Laravel framework 12 (MIT) | declared in `backend/composer.json` as `laravel/laravel` MIT — **project-level declaration only; verify per dependency** [UNVERIFIED for all deps] |
| Dompdf, PhpWord, smalot/pdfparser and their transitive dependencies | [UNVERIFIED] review each licence before redistribution |
| Vue 3, Vue Router, Pinia, Axios, Vite, TypeScript, Tailwind, `vue-tsc` | [UNVERIFIED] review each licence and transitive set |
| PHP runtime + extensions | [UNVERIFIED] redistribution terms must be checked |
| MariaDB 10.11 LTS | [UNVERIFIED] GPL/licensing and notice obligations must be checked |
| Python 3.12 + FastAPI/Uvicorn/Playwright/httpx/Pydantic/python-dotenv | [UNVERIFIED] each licence and notice obligation |
| Playwright Chromium build | [UNVERIFIED] Chromium/BSD-style notices and redistribution terms |
| WebView2 runtime/bootstrapper | [UNVERIFIED] redistribution terms |
| Inno Setup | [UNVERIFIED] licence terms for generated installers |
| Fonts/CDN assets | [VERIFIED] external `fonts.bunny.net` reference is CSP-blocked; no bundled font licence established |

## L.2 Rules [RECOMMENDED]

- Produce a `legal/` notices file listing every redistributed component, version, licence, and required notice.
- Do **not** infer redistributability from package names or assume permissive terms.
- Mark all unresolved items as [OPEN] until verified from authoritative sources.
- [OPEN] **O-L1:** who performs the licence review and what evidence is required (legal sign-off vs engineering checklist). Delay consequence: no production installer may be released.

---

# M. Acceptance criteria

## M.1 Prototype acceptance (unsigned development build) [RECOMMENDED]

| # | Criterion | Evidence |
|---|---|---|
| P1 | Desktop shell launches and renders the SPA from the Laravel loopback origin | screenshot + URL capture |
| P2 | Browser Dashboard launches at the same origin in a separate browser profile | screenshot + URL capture |
| P3 | Shared backend: both surfaces hit the same `/api/v1/health` and same database | two HTTP captures, same DB identity (no secrets printed) |
| P4 | Separate sessions: independent logins; logout in one does not affect the other | test log (redacted) |
| P5 | First-run provisioning completes on a clean `%APPDATA%` state with generated secrets | step log, no secret values shown |
| P6 | Dynamic port allocation selects free ports in approved ranges and propagates to Laravel, Sanctum, CORS, SPA, worker | config readback (secrets masked) + probes |
| P7 | Host validation rejects hostile `Host` header with 400 | HTTP capture |
| P8 | Health checks: Laravel `/up`, `/api/v1/health`, worker `/health` all healthy | probe output |
| P9 | Graceful shutdown stops only owned processes (PID + path + start time verified) | stop log |
| P10 | User data preserved across restart and simulated upgrade | file manifest before/after |
| P11 | Six preserved queue jobs untouched | no queue access; DB state unchanged |
| P12 | No XAMPP change; no service auto-start | process/port snapshot before/after |

## M.2 Production-release acceptance [RECOMMENDED — future phase]

| # | Criterion |
|---|---|
| R1 | Signed installer with verified signature and published SHA-256 |
| R2 | WebView2 prerequisite handled offline |
| R3 | Install / upgrade / uninstall preserve user data by default |
| R4 | Licence notices complete and reviewed |
| R5 | All runtime checksums verified at install time |
| R6 | Update authenticity verified before applying any update (future updater) |
| R7 | No secrets in installer payload or source control |
| R8 | Clean-machine install without XAMPP succeeds |

## M.3 Not testable in this gate

Database/queue state, live service startup, installer behaviour, WebView2, signing, and licence conclusions are **not** verified by R3C-0. Do not mark them satisfied.

---

# N. Phase sequence and gates

**Every gate below requires explicit user approval before starting. None are started by this document.** Corrections in R1 do not approve any gate.

| Gate | Objective | Scope / allowed file changes | Evidence required | Stop conditions |
|---|---|---|---|---|
| `R3C-GIT-0` | Establish an **approved, reproducible frontend source baseline** | Commit `frontend/` (48 files) via explicit manifest; add `worker/.gitignore` | approved manifest + aggregate SHA-256; staged-path diff = approved set; forbidden-pattern audit 0 | Any unapproved file staged; secret/database/build artefact present; baseline not approved |
| `R3C-1` | **Minimal Tauri shell skeleton only** | New `src-tauri/` only; minimal capability set; **locally served test-page integration only** | `cargo check`/build output; shell loads a locally served test page; capability audit | Broad capabilities; shell/process/filesystem capability granted on the assumption O-A1 is decided; real process management; network binding non-loopback; packaged-production URL hard-coded |
| `R3C-2` | Production SPA build pipeline | `frontend/` build config + publish script only; **no divergent build output may be published or packaged** | clean-checkout build from the approved `R3C-GIT-0` baseline; manifest key check; checksum manifest; proof that `frontend/dist/` and `backend/public/build/` divergence is eliminated | Missing manifest keys; embedded secrets; reuse/publish of divergent outputs; baseline absent |
| `R3E-1` | Runtime Manager design | Contract/interface + explicit resolution of O-A1 | written interface spec; ownership rules; user-approved placement | R3C absorbing R3E implementation; approval assumed instead of obtained |
| `R3E-2` | Runtime Manager implementation + first-run provisioning | R3E-owned source only | provisioning dry run on disposable data; idempotency proof; no queue access | Destructive command attempted; existing data modified; six preserved jobs touched |
| `R3C-3` | Inno Setup packaging prototype | Installer script + payload manifest; **must wait for the approved build pipeline (`R3C-2`) and required runtime provisioning (`R3E-2`)** | unsigned install/upgrade/uninstall on VM; data-presence proof; payload built from approved baseline | Data deletion; XAMPP modification; secrets in payload; unapproved/divergent build output packaged; prerequisite gates not approved |
| `R3C-4` | Security, signing, release readiness | Signing config + legal notices | signature verification; licence review; P+R acceptance evidence | Missing certificate; unresolved licence blocker |
| Future | Updater / release pipeline | separate authorisation | signed update verification | Any unsigned update path |

**Sequence note (corrected R1):**

1. `R3C-GIT-0` must establish the approved, reproducible frontend source baseline **before** any production packaging work.
2. `R3C-1` may create **only** a minimal shell skeleton and test-page integration. It must not implement runtime lifecycle integration, dynamic-port navigation to a real backend, or process management.
3. Runtime lifecycle integration must wait for the relevant **R3E design (`R3E-1`) and implementation (`R3E-2`) gates**, including the resolution of O-A1 and O-C2.
4. `R3C-2` must not publish or package the currently divergent `frontend/dist/` and `backend/public/build/` outputs.
5. `R3C-3` must wait for the approved build pipeline and required runtime provisioning.
6. `R3C-4` cannot complete without a signing certificate (O-J1).
7. Every gate still requires explicit user approval; no gate is authorised by this document.

---

# O. Open decisions and approval register

Every item below is **[OPEN]** unless explicitly marked otherwise. All options and recommendations are **proposals, not approved decisions**.

| ID | Decision needed | Options | Recommended | Reason | Consequence of delay |
|---|---|---|---|---|---|
| O-A1 | Runtime Manager placement — **no decision made** | (a) inside Tauri Rust process, (b) separate helper | (b) separate helper — **recommendation only, not approved** | Keeps webview capabilities minimal, isolates failures | Cannot finalise capabilities or IPC; `R3C-1` stays a minimal skeleton; no shell/process/filesystem capability may be assumed approved |
| O-B1 | External link handling | (a) system browser only, (b) in-app webview | (a) | Avoids broad navigation surface | Shell acceptance criterion incomplete |
| O-B2 | WebView2 offline strategy | (a) embed bootstrapper/payload, (b) online prerequisite | (a) for offline goal | Offline installer requirement | Offline acceptance cannot be closed |
| O-B3 | Minimum Windows / WebView2 version | product decision | choose conservative supported baseline | Required for prerequisite check | Installer check undefined |
| O-B4 | Tray minimise | (a) no tray, (b) tray | (a) | No approval for background persistence | Minor UX only |
| O-B5 | Second-instance behaviour | (a) adopt/read-only status, (b) block, (c) kill existing | (a) | Never kill unmanaged processes | Conflict handling undefined |
| O-B6 | Native file picker needed? | (a) none, (b) dialog capability | (a) unless proven needed | Least privilege | Capability list provisional |
| O-C1 | Remote browser access | (a) loopback only, (b) LAN | (a) | Approved security model | Network criteria incomplete |
| O-C2 | Service behaviour when the desktop shell closes | (a) prompt user, (b) always leave running, (c) stop only when sole consumer | (a) prompt | Must not silently discard the user's choice to keep the Browser Dashboard available; depends on R3E design | Close behaviour and shutdown acceptance criterion undefined |
| O-C3 | Runtime control when no shell is open | (a) defer to R3E launcher, (b) add tray control | (a) | No background resident process in R3C | Control surface undefined |
| O-E1 | Runtime distribution model | (a) private portable, (b) machine installs | (a) | Isolates from XAMPP | Directory/licensing plan blocked |
| O-E2 | Chromium offline payload | (a) bundle pinned revision, (b) online install | (a) | Reproducibility | Offline installer blocked |
| O-I1 | Per-user install variant | (a) per-machine only, (b) also per-user | (a) | Matches approved Program Files target | Installer matrix incomplete |
| O-I2 | Desktop shortcut | (a) opt-in, (b) always | (a) | Least surprise | Minor |
| O-J1 | Code-signing certificate | (a) obtain cert, (b) unsigned prototypes only | (a) before release | No certificate confirmed | Production acceptance blocked |
| O-L1 | Licence review authority | (a) engineering checklist, (b) legal sign-off | (b) for release | Redistribution risk | Release blocked |
| — | `frontend/` Git baseline | commit via `R3C-GIT-0` vs other | `R3C-GIT-0` | Reproducibility | Packaging blocked |
| — | `worker/__pycache__` | add ignore rule then decide deletion | ignore first | Hygiene without destructive action | Clean stage blocked |
| — | Divergent root Laravel tree | leave untouched / explicitly archive | leave untouched | Must not be packaged | Packaging source ambiguity |
| — | Production `APP_ENV` value | set in R3E Runtime Manager | non-`local` | TrustHosts inactive under `local` | Runtime security blocked |
| — | PHP extension set on packaged runtime | verify `gd`, `dom`, `mbstring`, `xml`, etc. | verify empirically | `gd` reported missing | PDF/document features risk |

---

## Blocker register (verbatim from gate authorisation, none resolved)

1. [BLOCKER] `frontend/` is untracked and has no approved reproducible Git baseline.
2. [BLOCKER] `worker/__pycache__/` is untracked and lacks a worker-specific ignore rule.
3. [BLOCKER] No Tauri project skeleton exists yet.
4. [BLOCKER] No code-signing certificate has been confirmed.
5. [BLOCKER] First-run `.env` and secret provisioning is not implemented.
6. [BLOCKER] Current XAMPP database account has an empty password; packaged runtime must not inherit it.
7. [BLOCKER] PHP `gd` extension was missing in the previous environment audit; actual runtime requirements must be verified.
8. [BLOCKER] Production `APP_ENV` configuration belongs to Runtime Manager work and is not yet implemented.
9. [BLOCKER] The root Laravel tree is divergent and must not be selected as the packaged backend.
10. [BLOCKER] Existing six queue jobs must remain untouched unless separately authorised.

---

## End of specification

This document is planning input only. It authorises **no implementation, no Git operation, no package installation, no service action, no database access, and no change to `.env`, `.qodo`, or existing source/configuration**.
