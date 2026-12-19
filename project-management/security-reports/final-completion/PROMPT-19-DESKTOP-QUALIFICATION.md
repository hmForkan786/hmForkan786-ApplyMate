# ApplyMate Prompt 19 — Desktop Application and Frontend Integration Qualification

**Date:** 2026-12-11  
**Scope:** Isolated Windows desktop shell (Vue 3 + Tauri 2 + WebView2), isolated Laravel backend, isolated Python Worker, and the existing Runtime Manager / helper.  
**Workspace:** `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt19-Desktop`  
**Verdict:** **PARTIAL — Desktop works, but an integration dependency remains**

> Not claimed: production release readiness, code-signing approval, or licensing/redistribution authorization. Prompt 19 made no source or binary changes and staged/committed nothing.

---

## Executive summary

The real Tauri desktop executable launched, initialized Evergreen WebView2, mounted the Vue application, authenticated a disposable user, persisted the session across a close/reopen, rendered every required route, and resized without horizontal overflow. The isolated Laravel backend, MariaDB instance, and Python Worker were healthy on separate, dynamically selected loopback ports. All mandated regression suites passed on rerun, and the real `%APPDATA%\ApplyMate` tree was byte-for-byte unchanged.

Two reproducible integration defects prevent a PASS:

1. **F1 — Tauri IPC is denied by ACL for the externally served loopback SPA.** The shell loads `http://127.0.0.1:8080/` via `WebviewUrl::External`, while `src-tauri\capabilities\default.json` has no `remote` entry. All seven `runtime_*` commands return `Command … not allowed by ACL`, and the in-app Runtime status page renders `Status failed.` / `Health failed.`
2. **F2 — Discover Jobs sends `use_preferences=true`, which Laravel rejects with 422.** The default jobs query therefore cannot load jobs for any user; the page shows “Some filters are invalid…”.

Neither defect blocks desktop startup, WebView2, Vue, authentication, or isolation, so the verdict is PARTIAL rather than BLOCKED.

---

## Findings that determine the verdict

### F1 — Tauri IPC denied by ACL for the remote localhost SPA

| Field | Detail |
|---|---|
| Severity | Blocking for PASS |
| Area | Desktop ↔ Runtime Manager IPC |
| Source | `src-tauri\src\lib.rs` loads `WebviewUrl::External("http://127.0.0.1:<port>/")`; `src-tauri\capabilities\default.json` declares `"windows": ["main"]`, `"permissions": []`, and **no `remote` block**; `frontend\src\services\runtime.ts` invokes `invoke('runtime_<command>')` from `@tauri-apps/api/core` |
| Observed | From the real page: `runtime_status`, `runtime_preflight`, `runtime_health`, `runtime_logs`, `runtime_start`, `runtime_stop`, and `runtime_first_run_complete` each returned `Command runtime_<name> not allowed by ACL` |
| UI impact | The real Runtime status page displayed `Status failed.` after Status and `Health failed.` after Health (`screenshots\runtime-status-ipc.json`, `screenshots\10-runtime-status.png`, `screenshots\11-runtime-health.png`) |
| Why | The generated Tauri v2 schema states that `remote.urls` is optional and “defaults to not being set, as our default use case is that the content is served from our local application.” A capability without `remote` covers local app URLs only; the loopback HTTP origin is remote content to Tauri |
| Fix direction | Serve the SPA through a local Tauri asset/protocol URL, or add a least-privilege `remote.urls` entry for the loopback origin (and explicitly allow the application commands). Then re-test the Runtime status page end to end |
| Evidence | `screenshots\runtime-status-ipc.json`; `evidence\prompt19-findings.json` (P19-F1) |

### F2 — Default Discover Jobs request rejected with 422

| Field | Detail |
|---|---|
| Severity | Blocking for PASS |
| Area | Frontend/backend API contract |
| Source | `frontend\src\pages\Jobs.vue`: `usePreferences = ref(true)`; `buildFilters` sets `f.use_preferences = true`; `frontend\src\services\job.ts` passes filters as axios `params`; `backend\app\Http\Controllers\Api\V1\JobController.php` validates `'use_preferences' => ['nullable', 'boolean']` |
| Observed | `GET /api/v1/jobs?sort=relevance&page=1&per_page=15&use_preferences=true` → **422** `"The use preferences field must be true or false."` |
| Corroboration | `use_preferences=1` → 200; `include_expired=true` → 422; console `[api] GET /jobs failed with status 422`; page error “Some filters are invalid. Check salary range and try again.” with an empty list |
| Why | Axios serializes booleans as the strings `true`/`false`; Laravel’s `boolean` rule accepts `true`, `false`, `1`, `0`, `"1"`, `"0"` but rejects the literal strings `"true"`/`"false"` |
| Fix direction | Serialize booleans as `1`/`0` client-side, or normalize `true`/`false` in backend validation; add a frontend/backend contract test for boolean query parameters |
| Evidence | `screenshots\ui-flow-summary.json`; `logs\cdp-jobs-422.mjs`; `logs\cdp-bool-probe.mjs`; `evidence\prompt19-findings.json` (P19-F2) |

---

## The 18 qualification items

### Item 1 — Scope, isolation, and fail-closed path validation

All mutable roots were created under the Prompt 19 workspace and validated after the run:

| Root | Resolved location |
|---|---|
| Program / install | `…\ApplyMate-Prompt19-Desktop\program` |
| User data | `…\ApplyMate-Prompt19-Desktop\user-data` |
| Runtime state | `…\user-data\runtime-state` |
| APPDATA / LOCALAPPDATA | `…\user-data\appdata`, `…\user-data\localappdata` |
| WebView2 profile | `…\ApplyMate-Prompt19-Desktop\webview2` |
| Backend / Worker | `…\program\app\backend`, `…\program\app\worker` |
| Database | `…\user-data\database` |

Validation result: **PASS**. Every root existed, resolved inside the workspace, and resolved outside the real `%APPDATA%\ApplyMate`. **0 reparse points** and **0 escaping targets** were found. The desktop was launched with process-scoped `APPDATA`, `LOCALAPPDATA`, `APPLYMATE_STATE_DIR`, `APPLYMATE_INSTALL_ROOT`, `APPLYMATE_USER_DATA_ROOT`, and `WEBVIEW2_USER_DATA_FOLDER` only. The production shortcut was not launched and the production installation was not modified. Runtime candidates were the previously verified Prompt 17 install; no dependency upgrades, lockfile regeneration, NSIS installer build, system-wide install, or global environment change was performed. Evidence: `evidence\isolation-roots-p19.json`.

### Item 2 — Evidence preservation, Git baseline, and source hashes

- Git HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` on `main`.
- Working tree: `git status` reported **315 entries** (the same count as the pre-run baseline; the repository emits pre-existing “Filename too long” warnings for deep `project-management/poc/runtime` paths). `git diff --stat` remained **96 files changed, 5033 insertions(+), 366 deletions(-)** — identical to the pre-run baseline. Prompt 19 staged nothing, committed nothing, reset nothing, cleaned nothing, and stashed nothing.
- Source hashes recorded in `evidence\git-and-source-baseline-p19.json`, including `src-tauri\src\lib.rs`, `helper_lifecycle.rs`, `capabilities\default.json`, `tauri.conf.json`, `frontend\src\pages\Jobs.vue`, `frontend\src\services\job.ts`, `frontend\src\services\api.ts`, and `backend\app\Http\Controllers\Api\V1\JobController.php`.
- Prompt 11–18 evidence: **59 files**, **0 hash changes**, **0 mtimes after the Prompt 19 start** (`evidence\prompt11-18-evidence-manifest-p19.csv`). Repository reports: **5 files**, **0 changes** (`evidence\prompt11-15-reports-manifest-p19.csv`).
- No Prompt 11–18 evidence was modified; all Prompt 19 logs, screenshots, and JSON evidence remain in the workspace with no automatic cleanup.
- Build/test side effects only (no tracked source file touched): `frontend\tsconfig.tsbuildinfo` (gitignored) was refreshed by `vue-tsc`; `backend\public\build` (gitignored) was rebuilt; `runtime-manager\stop-test.log` (untracked, existing since 2026-11-20) is the Runtime Manager test suite’s own log path in `stop_lifecycle.rs` and was regenerated by the mandated `cargo test` run.
- This report file is the only new untracked deliverable created after the regression runs; it was not staged or committed.

### Item 3 — Production frontend build

`npm run build` (which runs `vue-tsc -b && vite build`) exited **0**:

- **216 modules transformed**; **57 artifacts**, **642,065 bytes** total.
- `backend\public\build\index.html` SHA-256: `370FC2365B4F8D8FFFE4591FA7A126927B7F2B650DF03B86EB1ED366094E094C`, matching the source build overlaid into the isolated install.
- One non-fatal warning: `stores/auth.ts` is dynamically imported by `router/index.ts`, so Vite will not split it into another chunk.
- Log: `logs\frontend-build.log`.

### Item 4 — TypeScript checks

Standalone `npx vue-tsc -b --force` exited **0** with no diagnostics (`logs\frontend-vue-tsc.log`). The production build also ran `vue-tsc -b` and exited 0.

### Item 5 — Configured frontend tests

No frontend test runner or `test` script is configured in `frontend\package.json`. No frontend test pass is claimed; this is reported as “not configured” rather than fabricated.

### Item 6 — MSVC toolchain and Tauri compile check

- `rustc` / `cargo` **1.100.0**, host target `x86_64-pc-windows-msvc`.
- MSVC environment: Visual Studio 18 Community `vcvars64.bat`.
- `cargo check --locked` exited **0** in **43.83 s** (`logs\cargo-check-msvc.log`).

### Item 7 — Tauri Rust tests and linked Windows build

- `cargo test --locked` exited **0**: **5 passed, 0 failed, 0 ignored** in the library test binary; the two zero-test binaries also reported 0 failures (`logs\cargo-test-msvc.log`).
- The linked release shell executable was available and was the binary actually launched: 9,049,088 bytes, SHA-256 `8AE76E79DADFDB36550A1BBF1B0AE22467B7CFB9817FFE7C182D7DD674D1537E`.
- Shell source/config timestamps predate the executable build (sources 2026-12-07 07:09–10:31 UTC; executable 2026-12-07 10:39 UTC), so the exercised executable corresponds to the current shell sources.

### Item 8 — Tauri configuration validity, WebView2 runtime, and executable identity

- `tauri.conf.json` parses and was accepted by the Tauri build: product `ApplyMate`, identifier `com.applymate.desktop`, shell version `0.1.0`, `frontendDist` `../backend/public/build`, CSP `default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'`, `withGlobalTauri: false`, `bundle.active: false`.
- Evergreen WebView2 **158.0.4370.61** is installed at `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.61\msedgewebview2.exe`; no bundled runtime, no new Chromium download, and no modification of the installed runtime occurred (`evidence\webview2-runtime.json`).
- Executable identity: `ApplyMate.exe`, FileVersion/ProductVersion `0.1.0`, product name `ApplyMate`, company `applymate` (`evidence\desktop-exe-identity.json`). The SPA footer separately reports `ApplyMate · v1.0.0`; both values are reported as observed, without changing either.

### Item 9 — Desktop launch, window, and WebView2 initialization

The actual Tauri executable was launched with the isolated environment:

- Desktop process PID **2564**, window title **ApplyMate**, main window handle 2359582.
- Child `msedgewebview2.exe` PID **14864** was created under PID 2564 and used `--user-data-dir=…\webview2\EBWebView` — the isolated profile, not real APPDATA.
- CDP exposed one page target at `http://127.0.0.1:8080/login?redirect=/` with title `Login - ApplyMate`, proving WebView2 initialized and navigated successfully.
- No silent fallback to the real `%APPDATA%\ApplyMate` occurred: the real APPDATA manifest was unchanged (Item 17).

### Item 10 — Vue mount, title/version, console, assets, and navigation

- `#app` was present and populated; the login page contained the expected ApplyMate heading, email/password fields, Sign in button, and register link.
- Route titles changed correctly: `Login - ApplyMate`, `Register - ApplyMate`, `Dashboard - ApplyMate`, `Discover Jobs - ApplyMate`, `My Profile - ApplyMate`, and `Runtime status - ApplyMate`.
- All observed resource origins were `http://127.0.0.1:8080`; no external production API or CDN origin appeared.
- Console: **4 errors, 0 warnings, 0 uncaught exceptions**. Three errors were pre-authentication `notifications/unread-count` 401 responses on login/register pages; one was the Jobs 422 defect in Item 13. A deliberate 404 probe was normalized by the API client and produced no exception.
- Evidence: `screenshots\ui-flow-summary.json`, `screenshots\01-login-initial.png` … `screenshots\09-dashboard-return.png`.

### Item 11 — Authentication, session persistence, and error handling

- Registration was completed through the real Vue registration form with a disposable `@example.test` identity (`prompt19.1796982841@example.test`). The app auto-authenticated, navigated to `/`, and rendered the Dashboard.
- `GET /api/v1/me` returned **200** with the test user and `profile_completion: 20`.
- The router guard redirected unauthenticated navigation to `/login?redirect=/`; a 401 on a protected request clears local user state and redirects through the same guard.
- After closing and relaunching the shell, the session persisted: PID **1904** opened directly at `/` with the Dashboard, not the login page (`evidence\reopen-state.json`, `screenshots\13-reopen-session.png`).
- Limitation stated rather than inferred: the explicit login-form submit path was not exercised separately because registration auto-authenticated the disposable account. The registration path, guard, 401 handling, and session persistence were exercised.

### Item 12 — Routing, resizing, navigation, and responsiveness

The sidebar links and router produced real page changes:

| Action | Result |
|---|---|
| Discover Jobs | `/jobs`, title `Discover Jobs - ApplyMate` |
| My Profile | `/profile`, title `My Profile - ApplyMate` |
| Dashboard | `/`, title `Dashboard - ApplyMate` |
| Runtime status | `/runtime`, title `Runtime status - ApplyMate` |

The real top-level window was resized with Win32 `MoveWindow`; the WebView reported corresponding inner sizes:

| Outer window | WebView inner |
|---|---|
| 900 × 620 | 884 × 581 |
| 1400 × 900 | 1384 × 861 |
| 1280 × 800 | 1264 × 761 |

No horizontal document overflow was observed (`scrollWidth == clientWidth`) across the measured frames, and 20 responsive frames rendered in 319 ms. Evidence: `evidence\window-resize.json`, `screenshots\12-runtime-restored-1280.png`, `screenshots\ui-flow-summary.json`.

### Item 13 — Frontend/backend API contract and error handling — **F2**

Working responses:

- `GET /api/v1/me` → 200.
- `GET /api/v1/health` → 200 `{"status":"healthy"}`.
- `GET /api/v1/dashboard` (authenticated) → 200.
- `GET /api/v1/jobs?sort=relevance&page=1&per_page=15` → 200.
- A deliberate unknown route → 404, normalized by the API client.

Failure:

- `GET /api/v1/jobs?sort=relevance&page=1&per_page=15&use_preferences=true` → **422** `"The use preferences field must be true or false."`
- `use_preferences=1` → 200; `include_expired=true` → 422.
- `Jobs.vue` defaults `usePreferences` to `true`; axios serializes it as `"true"`; Laravel’s `boolean` rule rejects that string.
- The page catches 422 and displays “Some filters are invalid. Check salary range and try again.” with an empty list. Console: `[api] GET /jobs failed with status 422`.

Impact: the default Discover Jobs page cannot load jobs for any user. Details: `evidence\prompt19-findings.json` (P19-F2).

### Item 14 — Isolated Laravel backend and database health

The isolated orchestrator started a fresh MariaDB test instance on test-only port **3314** (PID 15012, MariaDB **10.11.20**) and Laravel on PHP **8080** (PID 11672), using only the isolated install and user-data roots. The helper reported all components `RUNNING` at launch.

- `GET /up` → **200**.
- `GET /api/v1/health` → **200** `{"status":"healthy"}`.
- Root `/` served the Vue SPA; the SPA’s same-origin API base (`/api/v1`, empty `VITE_API_URL`) was correct.
- Authenticated API reads (`/me`, `/dashboard`, `/jobs`) succeeded, proving database connectivity and schema availability.
- Test data was disposable only; no real credentials, production database, or production API were used.
- The frontend/backend auth, session, and error paths are summarized in Item 11; the 422 contract defect is Item 13.

### Item 15 — Isolated Python Worker health and port separation

The isolated Worker ran on port **8100** (PID 10436) with its own state under the Prompt 19 workspace:

- `GET /health` → **200**, `applymate-browser **1.1.0**`, status `ok`.
- No production Worker port, database, or external API was contacted.
- Managed ports **3314 / 8080 / 8100** were confirmed separate from the production **3313** baseline.

### Item 16 — Lifecycle, IPC, runtime status, and process ownership — **F1**

Intended shutdown contract (inspected before testing): `installer\src\applymate-launch.ps1` starts the orchestrator, launches `ApplyMate.exe` with `Start-Process -Wait`, then calls `runtime_orchestrator.py stop` after the shell exits. The shell itself has no close/shutdown handler; managed services are owned by the orchestrator/helper.

Lifecycle results:

- Launch → readiness → WebView2 init → Vue mount all succeeded.
- Closing the real Tauri window with `WM_CLOSE` ended the shell with exit code **0**; the child WebView2 process exited. Managed services remained running because direct launch bypasses the launcher’s post-exit stop (the intended contract, not a leak).
- Relaunch reused the managed backend and restored the authenticated session.
- Supported shutdown was performed through `runtime_orchestrator.py stop`: `{"stopped":["worker","php","mariadb","helper"],"failed":[]}`. All four PIDs were gone; ports 3314/8080/8100 were freed; `pids.json` was removed. Ownership checks use the recorded PID plus start FILETIME; no unrelated process was terminated. The existing named-pipe control client was used.

IPC failure:

- The shell loads the SPA via `WebviewUrl::External(http://127.0.0.1:8080/)`.
- `capabilities\default.json` has `permissions: []` and no `remote` entry; the generated schema says `remote` defaults to unset for locally served content.
- Observed from the real page: `runtime_status`, `runtime_preflight`, `runtime_health`, `runtime_logs`, `runtime_start`, `runtime_stop`, and `runtime_first_run_complete` all returned `Command runtime_* not allowed by ACL`.
- The real Runtime status page showed **“Status failed.”** and **“Health failed.”** for the corresponding buttons.

Impact: the desktop Runtime Manager dashboard and its start/stop/first-run controls are non-functional in this build. Details: `evidence\prompt19-findings.json` (P19-F1).

### Item 17 — Residual helper and real user-data containment

- PID **10852** was **not running** at Prompt 19 start; the machine had rebooted at 2026-12-11 15:11:09 local. Prompt 19 did not stop, restart, or kill it. Because the process was absent, no live PID start FILETIME existed to compare; the last `helper.log` write (06:04:59Z) predates the reboot, and no process was touched.
- Real `%APPDATA%\ApplyMate\runtime-state\helper.log` remained **2,401,562 bytes**, last write **2026-12-11T06:04:59Z** — unchanged throughout Prompt 19. The known append-only growth exception did not occur because the writer was already absent.
- Real APPDATA before/after manifests each contain **320 rows** with **0 added, 0 removed, 0 modified** (`evidence\real-appdata-diff-p19.json`); this includes hashes for non-secret files and metadata-only treatment of secret files.
- No real `%LOCALAPPDATA%\ApplyMate` tree exists.
- No production installation file, secret, database, `.env`, or configuration was read into output or modified.

### Item 18 — Regression matrix, evidence integrity, and verdict

| Suite | Result | Exit |
|---|---|---|
| Frontend production build (`npm run build`) | 216 modules; 57 artifacts; 1 non-fatal warning | 0 |
| TypeScript (`vue-tsc -b --force`) | Clean | 0 |
| Tauri `cargo check --locked` | Clean (43.83 s) | 0 |
| Tauri `cargo test --locked` | 5 passed, 0 failed, 0 ignored | 0 |
| Runtime Manager `cargo test --locked` | **872 passed, 0 failed, 0 ignored** across **17 suites** | 0 |
| Runtime orchestrator `unittest` | **36 passed, 0 failed** | 0 |
| Installer full rerun (`python -m unittest discover -s src/tests`) | **184 tests, OK (skipped=1)**, 486.302 s | 0 |
| Installer pipe-client isolated rerun | **6 passed, 0 failed** | 0 |
| Frontend test suite | Not configured | — |

Installer flake note: the first full installer run produced **184 tests, 1 failure, 1 skipped, exit 1**. The failure was `test_runtime_pipe_client.RuntimePipeClientTests.test_server_error_propagates_code_and_exit`, which timed out waiting for its fake server to become ready while the heavy Runtime Manager `cargo test` suite was running concurrently. The same module then passed **6/6, exit 0** in isolation, and the full installer suite passed **184 tests, OK (skipped=1), exit 0** when rerun alone. This is consistent with load-sensitive test timing, not a reproduced source regression. The single skip is the pre-existing symlink-privilege test, unchanged from Prompt 17.

Evidence integrity: Prompt 11–18 evidence remains **59/59 hash-identical** with **0 mtimes after the Prompt 19 start**; the five repository reports remain **5/5 hash-identical**. Git HEAD, branch, status count, and diff stat are unchanged from baseline. Prompt 19 logs, screenshots, and JSON evidence were preserved without automatic cleanup.

---

## Verdict

**PARTIAL — Desktop works, but an integration dependency remains**

The Windows desktop shell, WebView2, Vue application, isolated Laravel backend, isolated Worker, authentication/session persistence, routing, rendering, resizing, lifecycle, process ownership, and real-user-data containment all qualified. Two reproducible integration defects prevent a PASS:

1. **Tauri IPC is blocked by ACL** for the externally served loopback SPA, so the Runtime status/control page cannot invoke any Runtime Manager command.
2. **Discover Jobs sends boolean query strings** (`use_preferences=true`) that the Laravel `boolean` rule rejects with 422, so the default jobs page cannot load jobs.

Neither defect blocks desktop startup or isolation, so the verdict is not BLOCKED. Both must be fixed and re-tested before a PASS can be issued.

---

## Evidence index

| Evidence | Path |
|---|---|
| Findings and observations | `evidence\prompt19-findings.json` |
| Isolation validation | `evidence\isolation-roots-p19.json` |
| Git/source baseline | `evidence\git-and-source-baseline-p19.json` |
| Desktop executable identity | `evidence\desktop-exe-identity.json` |
| WebView2 runtime | `evidence\webview2-runtime.json` |
| Real APPDATA before/after | `evidence\real-appdata-manifest-before-p19.csv`, `evidence\real-appdata-manifest-after-p19.csv`, `evidence\real-appdata-diff-p19.json` |
| Prompt 11–18 evidence manifest | `evidence\prompt11-18-evidence-manifest-p19.csv` |
| Reports manifest | `evidence\prompt11-15-reports-manifest-p19.csv` |
| UI flow summary | `screenshots\ui-flow-summary.json` |
| Runtime IPC/ACL evidence | `screenshots\runtime-status-ipc.json` |
| Window resize evidence | `evidence\window-resize.json` |
| Reopen/session evidence | `evidence\reopen-state.json` |
| Screenshots (13) | `screenshots\01-login-initial.png` … `screenshots\13-reopen-session.png` |
| Screenshot manifest | `evidence\screenshot-manifest-p19.csv` |
| Frontend build log | `logs\frontend-build.log` |
| TypeScript log | `logs\frontend-vue-tsc.log` |
| Tauri cargo check/test logs | `logs\cargo-check-msvc.log`, `logs\cargo-test-msvc.log` |
| Runtime Manager cargo test log | `logs\regression-runtime-manager-cargo.log` |
| Orchestrator test log | `logs\regression-orchestrator.log` |
| Installer first run / pipe-client / full rerun | `logs\regression-installer.log`, `logs\regression-installer-rerun-pipe-client.log`, `logs\regression-installer-rerun-full.log` |
| IPC/bool probes | `logs\cdp-runtime-ipc.mjs`, `logs\cdp-runtime-ipc2.mjs`, `logs\cdp-bool-probe.mjs`, `logs\cdp-jobs-422.mjs` |
