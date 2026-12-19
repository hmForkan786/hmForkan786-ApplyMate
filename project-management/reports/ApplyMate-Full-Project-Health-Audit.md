# ApplyMate — Full Project Health Audit

**Audit date:** 2026-12-03  
**Audit type:** Read-only, evidence-based technical and product health audit  
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (`main`)  
**Working tree at audit start:** dirty, **197** modified/untracked paths. This is a pre-existing condition and was preserved.  
**Reports created:** this file plus five companion reports. All six target paths were free before writing; no existing report was overwritten.  
**Dynamic execution:** none. No installer, service, migration, test suite, HTTP request, database query, AI call, Gmail call, browser-automation task, or protected resource was used.

---

## 1. Overall verdict

# NEEDS MAJOR REMEDIATION

ApplyMate has substantial implemented product breadth and several strong security controls, but it is not release-ready. The most serious issues are:

1. a **clean-install path that cannot yet complete end to end**: the Runtime Manager's generic first-run source is implemented and offline-accepted, but current-day Stage H live revalidation shows `first-run --execute` **BLOCKED at the datadir-eligibility gate**, the DB secret chain still requires hidden interactive prompts, and `artisan migrate` is not wired into first-run or the installer;
2. **global job-catalog write endpoints that any authenticated user can call**, with no ownership or admin check;
3. **admin-only backup/update endpoints that accept arbitrary filesystem paths** without a canonical allowed-root policy;
4. a **desktop/Tauri frontend distribution contract** whose committed `frontendDist` points at a Vite asset directory with **no `index.html`**, and whose SPA load was never part of acceptance;
5. an **installer source script that hardcodes a build-machine payload path** and performs no first-run, service, migration, or admin provisioning; the only live-validated artifact is a **user-level acceptance variant** installing into an acceptance directory, not the release script;
6. **no CI pipeline and no test evidence tied to the audited commit**, leaving the many existing tests and the 2026-11-26 recorded run as non-reproducible, non-current signals.


The project is not “broken everywhere.” Core user journeys, ownership checks on most user resources, Sanctum SPA authentication, security headers, trusted-host enforcement, encrypted Gmail/AI secrets, a loopback-only browser worker, and a protected Runtime Manager design are all present. The verdict is driven by release-blocking integration gaps and a small number of high-impact security defects, not by an absence of product features.

This is the single authoritative overall verdict. The companion Executive Summary repeats the same value; no other verdict is introduced anywhere in this audit set.

---

## 2. Scope, method, and limits

### 2.1 What was reviewed

- Git state, repository topology, tracked/untracked inventory, and report history.
- Canonical backend in `backend/` and the reference-only root Laravel tree.
- API routing and middleware in `backend/routes/api.php` and `backend/bootstrap/app.php`.
- Controllers, models, services, migrations, factories, seeders, and console commands.
- Frontend source in `frontend/src`, router, API client, services, stores, pages, and build configuration.
- Browser worker in `worker/`: FastAPI service, Playwright task runner, token handling, launcher.
- Runtime Manager in `runtime-manager/src`: lifecycle, provisioning, service specifications, first-run.
- Tauri shell in `src-tauri/`.
- Installer sources in `installer/`.
- Existing reports and acceptance evidence under `project-management/reports/`, used as contextual evidence (including the current-day Stage H revalidation and the 2026-11-26 generic first-run acceptances) but **not** re-executed by this audit.
- Test inventory in `backend/tests`, `worker/tests`, and Runtime Manager source tests.

### 2.2 What was deliberately not done

- No source, config, migration, dependency, `.env`, installer, or documentation changes.
- No installer execution, service start/stop, migration, database query, test execution, or live acceptance.
- No interaction with XAMPP Apache, port 3306, port 8000, protected acceptance roots, `%APPDATA%\ApplyMate`, or `C:\Program Files\ApplyMate`.
- No process killing, global environment changes, destructive Git operations, staging, committing, or pushing.
- No secret, credential, token, client ID, client secret, or `.env` value was printed.

### 2.3 Evidence classification used

| Class | Meaning in this audit |
|---|---|
| **Confirmed** | Direct source evidence, artifact inspection, or source plus a historical live-acceptance record supports the finding. |
| **Likely** | Source strongly indicates the behavior, but the build/runtime path was not executed. |
| **Potential** | A real risk exists but the current code path does not yet exploit it, or the impact depends on configuration/deployment. |
| **Not Verified** | The claim could not be established from available evidence without prohibited execution. |

Reproduction status is recorded per finding as **Static confirmed**, **Static only / not executed**, **Historical evidence only**, or **Not tested**.

---

## 3. Baseline and architecture

### 3.1 Canonical topology

- **Canonical backend:** `backend/`. The root Laravel tree (`app/`, `routes/`, `resources/js`) is reference-only/divergent per `project-management/reports/Stage-3D-3-Canonical-Backend-Reconciliation.md`.
- **Packaged frontend source:** `frontend/src`.
- **Frontend build output:** `backend/public/build` via `frontend/vite.config.ts:24-34`.
- **Vite entry shim:** `frontend/resources/js/app.js` imports `../../src/main.ts`, allowing the Laravel `@vite('resources/js/app.js')` entry to pull the packaged SPA.
- **Desktop shell:** `src-tauri/`, with six compiled Runtime Manager commands.
- **Managed runtime:** `runtime-manager/`, five service kinds: MariaDB, Laravel, Python worker, queue worker, scheduler.
- **Browser worker:** `worker/`, loopback FastAPI + Playwright, DPAPI-protected token.
- **Installer sources:** `installer/ApplyMate.nsi` (admin variant), `installer/ApplyMate-UserTest.nsi` (user-level test variant), `installer/ApplyMate.iss` (stale Inno artifact).

### 3.2 Current repository state

The working tree was already dirty before this audit. The 197 paths include modified backend controllers, tests, frontend files, worker files, runtime-manager files, installer files, and root reference files. This audit did not “clean” or normalize that state. The final check in Section 11 records the expected report-file addition only.

### 3.3 Evidence hierarchy

1. Current source code and configuration.
2. Current build artifacts and installer sources.
3. Acceptance reports, used only to corroborate behavior that current source cannot be executed under audit constraints. Recency matters: Stage H is dated the audit day, but its runtime phases are BLOCKED; the 2026-11-26 first-run acceptances are offline/isolated only.
4. Prior audit conclusions are not transferred as proof.

---

## 4. Finding index

| ID | Title | Severity | Classification |
|---|---|---|---|
| REL-01 | Clean install cannot complete end to end; first-run is offline-implemented but live-blocked | CRITICAL | Confirmed |
| REL-02 | Release NSIS installer is build-machine-specific, unprovisioning, and not the validated variant | HIGH | Confirmed |
| REL-03 | Tauri frontend distribution points at a directory with no `index.html` | HIGH | Likely |
| REL-04 | `ApplyMate.iss` is a corrupt abandoned AI transcript, not a usable installer | MEDIUM | Confirmed |
| REL-05 | No CI pipeline or single enforced test entry point | MEDIUM | Confirmed |
| REL-06 | Canonical/reference tree divergence and stale duplicate frontend entries | MEDIUM | Confirmed |
| REL-07 | Managed-service documentation still says “three” while five are supported | LOW | Confirmed |
| REL-08 | Development probe scripts and debug output remain in the backend tree | LOW | Confirmed |
| SEC-01 | Any authenticated user can create, update, or delete global job listings | HIGH | Confirmed |
| SEC-02 | Admin backup/update APIs accept arbitrary filesystem paths | HIGH | Confirmed |
| SEC-03 | Update publisher signature verification is optional by default | MEDIUM | Confirmed |
| SEC-04 | Authorization is ad hoc controller logic; no policies or gates | MEDIUM | Confirmed |
| SEC-05 | `User::$fillable` includes `is_admin` | LOW | Potential |
| SEC-06 | Trusted-host enforcement is disabled under `APP_ENV=local` | LOW | Potential |
| PROD-01 | Runtime status page is not guarded outside the Tauri shell | LOW | Likely |
| TST-01 | No CI-enforced or commit-tied test evidence | HIGH | Confirmed |
| TST-02 | No cross-user authorization tests for job catalog writes | HIGH | Confirmed |
| TST-03 | No frontend automated tests | MEDIUM | Confirmed |
| TST-04 | Test configuration is SQLite-only; no MySQL parity lane | MEDIUM | Confirmed |
| TST-05 | No current installed-runtime or live-integration acceptance | MEDIUM | Confirmed |

---

## 5. Detailed findings

### REL-01 — Clean install cannot complete end to end; first-run is offline-implemented but live-blocked

| Field | Detail |
|---|---|
| **ID / title** | REL-01 — Clean install cannot complete end to end; first-run is offline-implemented but live-blocked |
| **Severity** | CRITICAL |
| **Component** | Runtime Manager first-run/provisioning; installer-to-runtime handoff |
| **Exact paths** | `runtime-manager/src/main.rs`; `runtime-manager/src/first_run.rs`; `runtime-manager/src/first_run_cli.rs`; `runtime-manager/src/provisioning.rs`; `backend/app/Services/UpdateService.php`; `project-management/reports/Stage-H-Final-Installer-Revalidation-Acceptance.md`; `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md`; `project-management/reports/ApplyMate-Generic-First-Run-Isolated-Acceptance.md` |
| **Symbols / keys** | `first-run --install-root ... [--execute]`; `bootstrap-mariadb-root`; `provision-db-admin`; `provision-app-db`; `ConsoleSecretInput`; `artisan migrate`; `mariadb_init_datadir_unavailable` |
| **Line evidence** | `main.rs:72-95` documents `first-run` plus the hidden-prompt provisioning commands; `main.rs:152,273-290,306-332` read secrets through `ConsoleSecretInput`; no `migrate` invocation exists anywhere in `runtime-manager/src/*.rs`; `backend/app/Services/UpdateService.php:379` is the only `Artisan::call('migrate')`, and it runs after an update, not on first install; `Stage-H-Final-Installer-Revalidation-Acceptance.md:76-99` records `first-run --execute` exit 6 (`mariadb_init_datadir_unavailable`) and the documented DB-secret/migration prerequisite |
| **Observed** | The generic first-run **source** is implemented and offline-accepted: `first-run` accepts an explicit absolute install root, defaults to read-only preflight, mutates only with `--execute`, and was accepted on 2026-11-26 with 822 Runtime Manager tests, 287 backend tests, 60 root tests, 1 Tauri test, TypeScript checking, and a frontend build. A separate 2026-11-26 isolated acceptance passed 14 fixture/mock scenarios. However, the same-day (2026-12-03) Stage H live revalidation shows the packaged `first-run --execute` stopping at the datadir-eligibility gate (exit 6), because initialization still depends on the DB secret chain and on `artisan migrate`, which is not wired into first-run or the installer. Installing the artifact itself passed (8,976 files), and uninstall passed with 5/5 synthetic user files preserved. |
| **Expected** | One supported clean-install flow should provision the database, apply migrations, create the required admin state, start the five managed services, and reach a healthy application without hidden operator prompts or undocumented manual commands. |
| **Evidence source** | Current Runtime Manager source; 2026-11-26 implementation/isolated acceptance reports; 2026-12-03 Stage H live revalidation report |
| **Reproduction status** | Static confirmed for the wiring gap; live first-run/startup is recorded as BLOCKED by the current Stage H report. Not re-executed. |
| **Root cause** | Secret provisioning and migrations were built and accepted as separate operator commands and an offline CLI, while the packaged end-to-end handoff (installer → first-run → DB → migrate → admin → services) was never completed or live-accepted. |
| **Impact** | A normal user cannot install and reach a working application from a clean machine. Release acceptance is blocked even though the components individually have strong offline tests. |
| **Correction** | Keep the accepted generic first-run CLI, but add a supported orchestrator/UI that drives secret capture securely, provisions the DB, runs `artisan migrate --force`, creates the admin user, starts services, and reports health. Make the installer hand off to it and fail closed with actionable status. |
| **Dependencies** | DB secret design; installer; Runtime Manager lifecycle; admin bootstrap; migration policy; live isolated acceptance authorization. |
| **Complexity** | L |

### REL-02 — Release NSIS installer is build-machine-specific, unprovisioning, and not the validated variant

| Field | Detail |
|---|---|
| **ID / title** | REL-02 — Release NSIS installer is build-machine-specific, unprovisioning, and not the validated variant |
| **Severity** | HIGH |
| **Component** | Windows installer sources |
| **Exact paths** | `installer/ApplyMate.nsi`; `installer/ApplyMate-UserTest.nsi`; `project-management/reports/Stage-H-Final-Installer-Revalidation-Acceptance.md` |
| **Symbols / keys** | `PAYLOADDIR`, `RequestExecutionLevel`, `File /r`, `Section "Install Application and Runtime"`, `Section "Uninstall"` |
| **Line evidence** | `ApplyMate.nsi:8` hardcodes `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging`; `:11` targets `$PROGRAMFILES64\ApplyMate`; `:17` requests admin; `:27-28` copies the payload; `:32-34` removes the install tree. `ApplyMate-UserTest.nsi:13-14` defaults to the same absolute path (overridable via `!ifndef PAYLOADDIR`), `:18` installs into `$LOCALAPPDATA\ApplyMate-Acceptance\Phase613Install-UserTest`, and `:28` requests user level. Neither script references `first-run`, `migrate`, the Runtime Manager, or provisioning. |
| **Observed** | The only live-validated Stage H artifact (`ApplyMate-0.1.0-Setup-StageH-RMAlign-01.exe`, unsigned) is built from the **UserTest** variant and installs into an acceptance-specific directory. The release script (`ApplyMate.nsi`) is a different, admin-elevated script with a non-overridable build-machine payload path and was not the artifact validated. Both only copy files and write/execute an uninstaller; neither performs or triggers first-run, service registration, migration, or admin creation. |
| **Expected** | The release installer should be parameterized/reproducible from a clean build, install to a product-appropriate location, be the artifact that is actually tested, and either perform or hand off provisioning with clear status. |
| **Evidence source** | Current installer sources; 2026-12-03 Stage H artifact identity and install/uninstall results |
| **Reproduction status** | Static confirmed for the source defects; install/uninstall behavior of the **UserTest** variant is confirmed by the current Stage H report. The release script was not compiled or run. |
| **Root cause** | An acceptance-oriented user-level script and a hardcoded payload path were promoted alongside a release script, and only the acceptance variant was exercised. |
| **Impact** | There is no reproducible product installer; the validated path is acceptance-shaped; an admin-elevated release install can produce a tree that cannot start. |
| **Correction** | Make one installer the release source, parameterize `PAYLOADDIR`, set the real install location and elevation policy, add the first-run/provisioning handoff, and validate that exact script in a clean environment. Retire or clearly label the other variants. |
| **Dependencies** | REL-01; payload build; code signing; uninstall user-data policy. |
| **Complexity** | M |

### REL-03 — Tauri frontend distribution points at a directory with no `index.html`

| Field | Detail |
|---|---|
| **ID / title** | REL-03 — Tauri frontend distribution points at a directory with no `index.html` |
| **Severity** | HIGH |
| **Component** | Desktop shell / frontend build contract |
| **Exact paths** | `src-tauri/tauri.conf.json`; `frontend/vite.config.ts`; `backend/public/build/` |
| **Symbols / keys** | `build.frontendDist`, `bundle.active`, `app.windows[].url`, Vite `base`, `build.outDir`, `rollupOptions.input` |
| **Line evidence** | `tauri.conf.json:7` sets `frontendDist` to `../backend/public/build`; no `app.windows[].url` is defined; `:28-31` sets `bundle.active=false`; `vite.config.ts:9` sets `base: '/build/'`; `:24-34` emits a Laravel asset build (`resources/js/app.js`, `resources/css/app.css`) to that directory. `backend/public/build` contains 38 files (assets + `manifest.json`) but **no `index.html`** (verified `Test-Path` = false). |
| **Observed** | The committed Tauri configuration resolves its window to a Vite asset directory that has no HTML entry document. The accepted Stage H artifact contains an `ApplyMate.exe` shell, but no acceptance step loaded or verified the SPA inside the shell (H3 was blocked), so the UI-load contract is neither correct by source nor proven by acceptance. |
| **Expected** | Either Tauri should load a real SPA entry (`index.html`) or an explicit local Laravel URL, or the desktop shell should be explicitly out of release scope. |
| **Evidence source** | Current Tauri/Vite configuration; build directory inventory; Stage H install evidence |
| **Reproduction status** | Static only / not executed. No Tauri build or shell UI load was run. |
| **Root cause** | Vite is configured as a Laravel asset build, not a standalone Tauri frontend build; the shell configuration was never reconciled with that output. |
| **Impact** | The desktop shell cannot be shown to render the SPA; desktop/UI acceptance is unsupported. |
| **Correction** | Add a Tauri-compatible SPA build target with `index.html`, or switch the shell to an explicit local server URL and document the dependency. Add a smoke build/test. |
| **Dependencies** | Frontend build; Laravel shell route; Runtime Manager start sequence. |
| **Complexity** | M |

### REL-04 — `ApplyMate.iss` is a corrupt abandoned AI transcript, not a usable installer

| Field | Detail |
|---|---|
| **ID / title** | REL-04 — `ApplyMate.iss` is a corrupt abandoned AI transcript, not a usable installer |
| **Severity** | MEDIUM |
| **Component** | Installer artifacts |
| **Exact path** | `installer/ApplyMate.iss` |
| **Symbols / keys** | `[Code]`, `InitializeSetup`, embedded `<|end|><|start|>...` transcript |
| **Line evidence** | `ApplyMate.iss:51-56` contains the start of a transcript and generated model text; the file is only 3,497 bytes and is not a coherent Inno Setup script |
| **Observed** | A stale installer source contains an AI-generation transcript. It is not a valid second installer definition. |
| **Expected** | Dead/abandoned installer artifacts should be removed from the release source set or clearly quarantined. |
| **Evidence source** | Current file inspection |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Generated output was saved into the installer directory and never cleaned up. |
| **Impact** | Confuses release provenance; a future maintainer could attempt to build the wrong file; repository hygiene risk. |
| **Correction** | Delete or move to an archive with a “do not build” note; retain only NSIS sources that are actually supported. |
| **Dependencies** | REL-02. |
| **Complexity** | S |

### REL-05 — No CI pipeline or single enforced test entry point

| Field | Detail |
|---|---|
| **ID / title** | REL-05 — No CI pipeline or single enforced test entry point |
| **Severity** | MEDIUM |
| **Component** | Engineering quality / release process |
| **Exact paths** | repository root; `backend/composer.json`; `frontend/package.json` |
| **Symbols / keys** | `.github/workflows`, Composer `scripts`, npm `scripts` |
| **Line evidence** | No `.github` workflow directory was present; `backend/composer.json:38-53` has install hooks but no `test` script; `frontend/package.json:4-8` has dev/build/preview only |
| **Observed** | Tests and builds rely on manual invocation. No required status checks, no automated security/authz regression lane, no artifact build pipeline. |
| **Expected** | A minimal CI should run PHP tests, frontend typecheck/build, worker tests, Runtime Manager tests, and packaging checks on every change. |
| **Evidence source** | Repository inventory; package/composer manifests |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Project evolved through staged manual acceptance; automation was never promoted into repository policy. |
| **Impact** | Regressions, especially cross-user authorization and packaging, can merge unnoticed. |
| **Correction** | Add CI jobs with pinned runtimes, SQLite and MySQL lanes, build checks, and artifact smoke checks. |
| **Dependencies** | TST-01/TST-02. |
| **Complexity** | M |

### REL-06 — Canonical/reference tree divergence and stale duplicate frontend entries

| Field | Detail |
|---|---|
| **ID / title** | REL-06 — Canonical/reference tree divergence and stale duplicate frontend entries |
| **Severity** | MEDIUM |
| **Component** | Source layout / build integrity |
| **Exact paths** | `backend/`; root `app/`, `routes/`, `resources/js`; `frontend/resources/js/app.js`; `backend/resources/js/app.js` |
| **Symbols / keys** | Laravel `@vite` entry; Vite alias/input |
| **Line evidence** | `backend/resources/views/app.blade.php:15-16` uses `@vite(['resources/css/app.css','resources/js/app.js'])`; `frontend/resources/js/app.js` is the 101-byte shim importing `../../src/main.ts`; root `resources/js/app.js` and `backend/resources/js/app.js` are byte-identical stale duplicates (SHA-256 `C25FC...`) |
| **Observed** | The packaged app works only through a subtle shim. Two stale duplicate entries remain, and the root Laravel tree contains divergent implementations. |
| **Expected** | One canonical source tree, one entry contract, and stale duplicates removed or explicitly documented as reference-only. |
| **Evidence source** | Current source and hashes; canonical reconciliation report |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Incremental reconciliation left the old tree in place while the packaging path moved to `backend/` and `frontend/`. |
| **Impact** | Maintainers can edit the wrong file; builds can appear to pass while shipping stale code; audit surface is larger. |
| **Correction** | Remove stale duplicate entries or add generated notices; add a build assertion that the manifest entry resolves to `frontend/src`; document reference-only root tree in a visible README. |
| **Dependencies** | REL-03. |
| **Complexity** | M |

### REL-07 — Managed-service documentation still says “three” while five are supported

| Field | Detail |
|---|---|
| **ID / title** | REL-07 — Managed-service documentation still says “three” while five are supported |
| **Severity** | LOW |
| **Component** | Runtime Manager documentation/code comments |
| **Exact path** | `runtime-manager/src/service_spec.rs` |
| **Symbols / keys** | `ServiceKind`, `ServiceSpecs::all` |
| **Line evidence** | `service_spec.rs:58` says “The three managed local services”; `:60-65` defines five kinds including `QueueWorker` and `Scheduler`; `:209` returns `[&ServiceSpec; 5]` |
| **Observed** | Comments and type names still describe a three-service model. |
| **Expected** | Documentation should match the five-service model. |
| **Evidence source** | Current source |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Queue and scheduler were added without updating stale comments/struct names. |
| **Impact** | Misleads maintainers and reviewers about lifecycle scope; not a runtime defect. |
| **Correction** | Update comments and rename collection/type names where practical. |
| **Dependencies** | None. |
| **Complexity** | S |

### REL-08 — Development probe scripts and debug output remain in the backend tree

| Field | Detail |
|---|---|
| **ID / title** | REL-08 — Development probe scripts and debug output remain in the backend tree |
| **Severity** | LOW |
| **Component** | Repository hygiene |
| **Exact paths** | `backend/_tmp_phase6*.php` (30 files); `backend/debug2.txt` |
| **Symbols / keys** | Ignored by `backend/.gitignore` via `/_tmp_phase*.php` and `/debug*.txt` |
| **Line evidence** | 30 probe scripts and a 108-byte debug file were present; `backend/.gitignore` excludes both patterns |
| **Observed** | Local debug/probe artifacts remain in the working tree, though ignored by Git. |
| **Expected** | Ephemeral probes should live outside the source tree or be removed after acceptance. |
| **Evidence source** | Filesystem inventory; Git ignore rules |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Phase acceptance scripts were left in place. |
| **Impact** | Noise, accidental execution risk, and misleading file counts during audits. |
| **Correction** | Move to a dedicated scratch directory outside the repo or delete after evidence capture; keep only reproducible probes under tests/tools. |
| **Dependencies** | None. |
| **Complexity** | S |

### SEC-01 — Any authenticated user can create, update, or delete global job listings

| Field | Detail |
|---|---|
| **ID / title** | SEC-01 — Any authenticated user can create, update, or delete global job listings |
| **Severity** | HIGH |
| **Component** | Jobs API / authorization |
| **Exact paths** | `backend/routes/api.php`; `backend/app/Http/Controllers/Api/V1/JobController.php`; `backend/app/Models/JobListing.php` |
| **Symbols / routes** | `POST /api/v1/jobs`, `PUT /api/v1/jobs/{job}`, `DELETE /api/v1/jobs/{job}`; `JobController@store`, `@update`, `@destroy`; `JobListing` |
| **Line evidence** | `api.php:88-95` applies only `auth:sanctum`; `JobController.php:96-157` creates a global listing; `:159-201` updates any route-model-bound listing; `:245-250` deletes any listing. No `admin` middleware, policy, `user_id`, or ownership check appears in these paths. |
| **Observed** | Any registered user can modify or delete the shared job catalog and can inject arbitrary job content/URLs. |
| **Expected** | Job-catalog writes should be admin-only, or listings should have a `created_by_user_id` and enforce owner-or-admin authorization. |
| **Evidence source** | Current routes/controller/model |
| **Reproduction status** | Static confirmed. Not executed. `JobTest` covers authentication but not cross-user writes. |
| **Root cause** | The job catalog was treated as shared data while the write API was placed in the ordinary authenticated group; authorization was never added. |
| **Impact** | Data integrity and trust impact. A malicious or compromised user account can alter or erase shared job records and poison recommendations. |
| **Correction** | Add `admin` middleware to catalog writes, or add ownership columns/policies. Add tests for non-owner 403 and admin success. |
| **Dependencies** | SEC-04; product decision on manual jobs. |
| **Complexity** | M |

### SEC-02 — Admin backup/update APIs accept arbitrary filesystem paths

| Field | Detail |
|---|---|
| **ID / title** | SEC-02 — Admin backup/update APIs accept arbitrary filesystem paths |
| **Severity** | HIGH |
| **Component** | Backup/Update APIs |
| **Exact paths** | `backend/app/Http/Controllers/Api/V1/BackupController.php`; `backend/app/Http/Controllers/Api/V1/UpdateController.php`; `backend/routes/api.php` |
| **Symbols / routes** | `POST /api/v1/backups/verify`, `/restore`, `/import`; `POST /api/v1/updates/check`, `/verify`, `/preflight`, `/download`, `/install`; caller inputs `path`, `manifest_path`, `package_path`, `target_directory` (`archive_path` is a stored DB field, not caller input; `/export` takes a `backupId`) |
| **Line evidence** | `api.php:183-201` protects both groups with `auth:sanctum` + `admin`; `BackupController.php:50-54` passes caller `path` to verify; `:74-103` imports caller `source`; `UpdateController.php:19-23` accepts `manifest_path`; `:26-33` accepts `package_path`; `:49-58` accepts `target_directory`; `:61-68` installs caller `package_path` |
| **Observed** | Admin sessions can direct backup/update services at arbitrary local files and directories. Admin protection prevents ordinary users from reaching these routes, but there is no allowed-root/canonical-path policy. |
| **Expected** | Paths should be constrained to approved application/backup/update roots with `realpath` containment checks, or selected from server-generated records rather than caller strings. |
| **Evidence source** | Current routes/controllers; service path operations |
| **Reproduction status** | Static confirmed. No destructive or live call was made. |
| **Root cause** | Admin convenience inputs were exposed directly without a filesystem boundary policy. |
| **Impact** | A compromised admin session or malicious admin can read, copy, verify, restore, or install from arbitrary locations. This is a high-impact defense-in-depth failure. |
| **Correction** | Add a canonical path allowlist service; reject symlinks and paths outside approved roots; prefer opaque backup/update IDs; add negative tests. |
| **Dependencies** | SEC-04; backup/update service design. |
| **Complexity** | M |

### SEC-03 — Update publisher signature verification is optional by default

| Field | Detail |
|---|---|
| **ID / title** | SEC-03 — Update publisher signature verification is optional by default |
| **Severity** | MEDIUM |
| **Component** | Update manager trust |
| **Exact paths** | `backend/config/updates.php`; `backend/app/Services/UpdateTrustService.php` |
| **Symbols / keys** | `updates.signature.required`, `APPLYMATE_UPDATE_SIGNATURE_REQUIRED`, `UpdateTrustService::verify()` |
| **Line evidence** | `config/updates.php:97-107` defaults `required` to false; `UpdateTrustService.php:58-63` returns `verified=true` with reason `signature_not_required` when no signature is supplied |
| **Observed** | SHA-256 integrity is checked, but publisher authenticity is optional unless an owner provisions a key and enables the requirement. |
| **Expected** | A production updater should require a valid publisher signature and fail closed when trust is not configured. |
| **Evidence source** | Current config/service source |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Signing/key management was deferred; the service supports signatures but defaults to non-enforcing. |
| **Impact** | A compromised manifest/release channel can deliver a package with a matching attacker-supplied checksum. |
| **Correction** | Provision an Ed25519 key, set `APPLYMATE_UPDATE_SIGNATURE_REQUIRED=true`, fail closed when key material is absent, and add tamper tests. |
| **Dependencies** | Release signing/key custody; REL-05. |
| **Complexity** | M |

### SEC-04 — Authorization is ad hoc controller logic; no policies or gates

| Field | Detail |
|---|---|
| **ID / title** | SEC-04 — Authorization is ad hoc controller logic; no policies or gates |
| **Severity** | MEDIUM |
| **Component** | Authorization architecture |
| **Exact paths** | `backend/app/`; `backend/app/Http/Controllers/Api/V1/` |
| **Symbols / keys** | No `app/Policies` directory; no `authorize()`/`Gate` usage found |
| **Line evidence** | Ownership checks exist in many controllers as manual `abort(403)` or scoped queries, but there is no central policy layer. |
| **Observed** | Most user resources are owner-checked, but enforcement depends on every controller author remembering the pattern. The job-catalog gap demonstrates the failure mode. |
| **Expected** | Policies/gates or a consistent query-scope layer should centralize ownership and admin rules. |
| **Evidence source** | Current source inventory and controller review |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Incremental feature delivery added checks per controller without a shared authorization abstraction. |
| **Impact** | Missing checks are easy to introduce and hard to detect; audit coverage is inconsistent. |
| **Correction** | Introduce policies for owned resources and admin-only catalog operations; add authorization tests as a standard pattern. |
| **Dependencies** | SEC-01. |
| **Complexity** | M |

### SEC-05 — `User::$fillable` includes `is_admin`

| Field | Detail |
|---|---|
| **ID / title** | SEC-05 — `User::$fillable` includes `is_admin` |
| **Severity** | LOW |
| **Component** | User model / mass assignment |
| **Exact path** | `backend/app/Models/User.php` |
| **Symbols / keys** | `$fillable`, `is_admin` |
| **Line evidence** | `User.php:21-26` lists `is_admin` among mass-assignable attributes; registration validates only name/email/password and does not set it. |
| **Observed** | No current endpoint mass-assigns `is_admin`, but the model permits it. |
| **Expected** | Admin status should not be mass-assignable from request data. |
| **Evidence source** | Current model/controller source |
| **Reproduction status** | Static confirmed; exploitation not observed. |
| **Root cause** | Seeder/factory convenience likely motivated the fillable entry. |
| **Impact** | Future endpoint changes could accidentally allow privilege escalation. |
| **Correction** | Remove `is_admin` from `$fillable`; set it via explicit assignment/admin command/factory state. |
| **Dependencies** | None. |
| **Complexity** | S |

### SEC-06 — Trusted-host enforcement is disabled under `APP_ENV=local`

| Field | Detail |
|---|---|
| **ID / title** | SEC-06 — Trusted-host enforcement is disabled under `APP_ENV=local` |
| **Severity** | LOW |
| **Component** | Host-header protection |
| **Exact paths** | `backend/bootstrap/app.php`; `backend/.env.example` |
| **Symbols / keys** | `trustHosts`, `EnforceTrustedHost`, `APP_ENV`, `APP_TRUSTED_HOSTS` |
| **Line evidence** | `bootstrap/app.php:36-40` notes TrustHosts is intentionally inactive when `APP_ENV=local`; `.env.example:2` sets `APP_ENV=local` |
| **Observed** | Host enforcement is not active in the sample local configuration. Packaged production is expected to use a non-local `APP_ENV`, but that is a configuration dependency. |
| **Expected** | Any externally reachable deployment should run non-local and enforce the trusted-host list; local-only operation should be explicit. |
| **Evidence source** | Current bootstrap/config |
| **Reproduction status** | Static confirmed; runtime behavior not tested. |
| **Root cause** | Framework trust-host behavior plus a developer-friendly sample environment. |
| **Impact** | If a packaged or split-origin deployment accidentally stays `local`, Host-header protections are weakened. |
| **Correction** | Add a release assertion that packaged `APP_ENV` is not `local`; document the host allowlist; keep a test for rejected hosts. |
| **Dependencies** | Packaging configuration. |
| **Complexity** | S |

### PROD-01 — Runtime status page is not guarded outside the Tauri shell

| Field | Detail |
|---|---|
| **ID / title** | PROD-01 — Runtime status page is not guarded outside the Tauri shell |
| **Severity** | LOW |
| **Component** | Frontend integration |
| **Exact paths** | `frontend/src/pages/RuntimeStatus.vue`; `frontend/src/services/runtime.ts`; `frontend/src/router/index.ts` |
| **Symbols / keys** | `@tauri-apps/api/core` `invoke`, `runtime_*` commands, `/runtime` route |
| **Line evidence** | `runtime.ts:1,12-19` calls `invoke` unconditionally; `RuntimeStatus.vue:34-39` exposes all six buttons; router route `/runtime` requires auth but not a Tauri environment check |
| **Observed** | In a normal browser SPA session, opening Runtime Status and clicking a button will call Tauri IPC that is not present. |
| **Expected** | Hide/disable the page outside the desktop shell, or provide a browser-safe message. |
| **Evidence source** | Current frontend source |
| **Reproduction status** | Static only / not executed. |
| **Root cause** | Runtime page was built for the desktop shell but registered in the shared SPA router. |
| **Impact** | Confusing errors for web users; does not expose secrets. |
| **Correction** | Detect Tauri availability, gate the route/menu item, and show a clear fallback. |
| **Dependencies** | REL-03. |
| **Complexity** | S |

---

## 6. Security posture summary

### 6.1 Positive controls confirmed in source

- Sanctum SPA cookie/session authentication; no bearer-token API surface exposed to the browser.
- `auth:sanctum` on user routes and `admin` middleware on AI mutation, job-source, backup, and update routes.
- Rate-limited login/register (`throttle:5,1`).
- CSRF protection via stateful Sanctum; 419 handling verified in tests.
- Trusted-host middleware and strict security headers, including CSP, `nosniff`, `DENY`, and a restrictive permissions policy.
- API error handler hides stack traces/paths/SQL for unexpected server errors.
- Ownership checks on applications, resumes, resume analyses, eligibility assessments, saved searches, profiles, education, experience, notifications, preparation, interview, follow-up, readiness, workflow, analytics, document export, execution, email, browser tasks, and job preferences.
- Eligibility and resume-analysis creation verify resume ownership.
- Gmail OAuth tokens stored with Laravel encrypted casts and hidden from serialization; read-only `gmail.readonly` scope.
- AI provider keys stored encrypted and masked in API responses.
- Browser worker binds loopback, uses token auth, blocks placeholder tokens, and blocks private/reserved URL targets; DPAPI-protected token storage.
- Runtime Manager uses a protected named pipe, install identity, challenge, and token; Tauri capabilities grant no extra plugin/window permissions.
- No `v-html`, `innerHTML`, `eval`, or `new Function` usage found in the inspected frontend.
- No SQL injection pattern using request data was found; raw SQL use is limited to controlled backup/restore and health checks.

### 6.2 Main security risk themes

1. **Missing authorization at a shared-resource boundary** (SEC-01).
2. **Admin-only filesystem capabilities without a path boundary** (SEC-02).
3. **Optional update authenticity** (SEC-03).
4. **Ad hoc authorization architecture** (SEC-04).
5. **Residual mass-assignment and environment-dependent host protection** (SEC-05, SEC-06).

See `ApplyMate-Security-Audit.md` for the full threat model and finding details.

---

## 7. Feature coverage summary

The detailed matrix is in `ApplyMate-Feature-Coverage-Matrix.md`. Summary:

- **Core personal job-assistant journeys are broadly implemented:** authentication, profile, resumes, AI analysis, job discovery, saved jobs/searches, applications, preparation, interview, follow-up, document export, eligibility, readiness, workflow, execution assistance, analytics, notifications, job imports, and admin settings.
- **Most user-resource APIs have ownership checks**; the notable exception is the global job catalog write path.
- **External/live features are not fully accepted:** Gmail live OAuth is blocked on owner configuration; browser automation live qualification is not established; current installed-runtime acceptance is blocked.
- **Release engineering is the weak area:** installer source, first-run, Tauri distribution, CI, and current test execution.

---

## 8. Root-cause and dependency analysis

### 8.1 Root causes

| Root cause | Findings affected | Explanation |
|---|---|---|
| Release flow built around manual acceptance commands rather than a productized first-run | REL-01, REL-02, REL-03 | The Runtime Manager and installer were validated in staged, owner-driven runs; the clean-install UX was never completed. |
| Shared catalog treated as ordinary authenticated data | SEC-01, SEC-04 | Ownership was added to user resources but not to the global job catalog. |
| Admin convenience inputs exposed directly | SEC-02 | Service boundaries trust caller-supplied paths. |
| Signing deferred | SEC-03 | Integrity checks were implemented before publisher-key custody. |
| Incremental tree reconciliation | REL-06 | Root, backend, frontend, and build artifacts overlap. |
| Manual release validation | REL-05, TST-01 | No CI policy or single test entry point. |
| Acceptance evidence not refreshed at current HEAD | TST-05 | Reports describe earlier binaries/artifacts; source moved. |

### 8.2 Dependency chains

- **SEC-01** depends on a product decision: is the catalog admin-curated or user-contributed? The fix differs.
- **SEC-02** shares the path-boundary design with backup import/export and update install.
- **REL-01** depends on DB secret provisioning, migration policy, admin bootstrap, and installer handoff.
- **REL-02** depends on REL-01 and payload/signing work.
- **REL-03** depends on the frontend build target and whether the desktop shell loads a server URL.
- **TST-01/TST-02** must precede a credible release gate; otherwise fixes are unproven.
- **SEC-03** depends on release signing/key custody and cannot be fully closed by code alone.

---

## 9. Prioritized remediation summary

Full detail is in `ApplyMate-Remediation-Roadmap.md`.

| Phase | Objective | Exit gate |
|---|---|---|
| **P0** | Contain high-impact security defects | Job catalog writes are admin/owner-gated; filesystem paths are contained; negative tests pass. |
| **P1** | Make clean install and desktop distribution reproducible | Parameterized installer; working first-run; migrations/admin bootstrap; Tauri load contract; fresh-install acceptance. |
| **P2** | Harden authorization, update trust, and repository hygiene | Policies, signature enforcement, mass-assignment fix, tree cleanup, CI security lane. |
| **P3** | Establish current verification evidence | Backend/worker/runtime/frontend tests executed; MySQL parity; install/desktop E2E; live Gmail/browser qualification or explicit deferral. |
| **P4** | Product and operational polish | Account recovery/verification if multi-user, observability, accessibility, docs, release signing. |

---

## 10. Testing and evidence gaps

Full detail is in `ApplyMate-Testing-and-Evidence-Gaps.md`.

Key facts:

- **52** backend PHP test files containing **359** test markers.
- **41** worker Python test functions across health/readiness, launcher, and protected-token tests.
- **606** Runtime Manager `#[test]` markers.
- **1** Tauri shell test.
- **0** frontend test files/dependencies/scripts.
- **0** CI workflows.
- **0** tests executed during this audit by design.

The presence of tests is a strength. The absence of a CI-enforced, commit-tied, currently executed result is a release risk. The most recent recorded run (2026-11-26: 822 Runtime Manager, 287 backend, 60 root Laravel, 1 Tauri, TypeScript check, frontend build) is meaningful but predates the audit, is not tied to `a5c885b`, and did not include MySQL parity, frontend unit tests, or installer E2E.

---

## 11. Integrity check and residual limitations

### 11.1 Report creation integrity

- All six target report paths were checked before writing and were free.
- No existing report was overwritten.
- This audit changed only the six audit report files under `project-management/reports/`.
- Source, configuration, migrations, installer scripts, dependencies, `.env`, and test files were not modified.

### 11.2 Residual limitations

- No runtime behavior is claimed beyond static source and acceptance evidence.
- Build success/failure for Tauri, NSIS, Vite, and Composer was not executed.
- No database migration or query was run.
- No live auth, Gmail, AI, browser, backup, restore, update, or installer flow was exercised.
- Stage H (2026-12-03) is current contextual evidence but was not re-executed; its H3 runtime phase is BLOCKED. Stage G and earlier acceptance remain historical. The 2026-11-26 first-run acceptances are offline/isolated and are not release acceptance.

### 11.3 Final statement

ApplyMate is a feature-rich, substantially implemented personal job assistant with a credible security baseline, but it should not be represented as production-ready. The security authorization gap, unrestricted admin filesystem inputs, incomplete update authenticity, and unproductized clean-install/runtime path are major remediation items. Once P0 and P1 close, the project can move to a defensible **CONDITIONALLY HEALTHY** state, subject to current executed evidence.
