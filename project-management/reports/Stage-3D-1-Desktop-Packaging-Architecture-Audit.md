# Stage 3D-1 — Desktop Application & Packaging Architecture Audit

**Date:** 2026-11-21
**Type:** Read-only architecture audit
**Audit result:** **PASS** (audit completed and report produced)
**Product readiness:** **BLOCKED** — several required capabilities are NOT IMPLEMENTED, and Stage 3C integration is not accepted.

No source code, configuration, runtime package, process, database, DPAPI record, queue job, Windows setting, or Git state was changed by this stage. The only file created is this report.

---

## 1. Executive status

| Area | Status | One-line finding |
|---|---|---|
| Tauri desktop shell | **PARTIAL** | Minimal R3C-1 skeleton builds; no backend/Runtime Manager integration, no lifecycle, no tray, no real SPA. |
| Runtime Manager helper | **PARTIAL → BLOCKED** | Substantial implementation and unit tests exist; full isolated integration (3C-5X) never passed. |
| Canonical backend runtime integration | **NOT IMPLEMENTED** | All Stage 3C providers/services/routes/middleware exist only in the divergent root Laravel tree, not in canonical `backend/`. |
| Runtime packaging payloads | **BLOCKED** | No runtime packages exist in the repository; versions/pins are documented but not vendored. |
| NSIS installer | **NOT IMPLEMENTED** | `bundle.active=false`, no NSIS script, no payload manifest; approved spec names Inno Setup, creating a decision conflict. |
| First-run provisioning | **NOT IMPLEMENTED** | Helper one-shot commands exist; no desktop orchestrator exists. |
| Update / rollback | **NOT IMPLEMENTED** | No updater config, signing keys, manifest, or rollback design in code. |
| Uninstall / data preservation | **NOT IMPLEMENTED** | Rules documented in R3C spec; no installer/uninstaller implementation. |
| WebView2 prerequisite | **BLOCKED** | Required by Tauri 2; minimum build and offline strategy remain open decisions. |
| Licensing review | **BLOCKED** | O-L1 open; no legal/redistribution sign-off. |
| Stage 3C acceptance | **BLOCKED** | Integration blocked; no accepted end-to-end lifecycle. |

**Overall:** The repository is a strong foundation for Stage 3D but is not packaging-ready. The largest structural risk is that the canonical `backend/` payload does not contain the Stage 3C runtime integration that the isolated test tree used.

---

## 2. Existing implementation inventory

### 2.1 Tauri desktop application (`src-tauri/`)
Inspected files (11 non-build files): `Cargo.toml`, `Cargo.lock`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`, `ui/index.html`, `ui/styles.css`, `icons/icon.ico`, `.gitignore`. Generated schemas and debug build artifacts also exist under `gen/` and `target/`.

| Item | Evidence | Status |
|---|---|---|
| Tauri version | `tauri = "2.12"`, `tauri-build = "2.7"` in `src-tauri/Cargo.toml` | PARTIAL |
| Rust edition / MSRV | edition 2021, rust-version 1.90 | PARTIAL |
| Entry points | `main.rs` → `applymate_shell_lib::run()`; `lib.rs` → `tauri::Builder::default().run(generate_context!())` | IMPLEMENTED (minimal) |
| Windows subsystem | `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` | IMPLEMENTED |
| Window | One `main` window, 960×640, min 640×480, centered, resizable | IMPLEMENTED (static) |
| Frontend served | `build.frontendDist = "./ui"` — a local static test page, not the Vue SPA | PARTIAL |
| CSP | `default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'` | IMPLEMENTED |
| Capabilities | `permissions: []`, explicitly grants no IPC permissions | IMPLEMENTED (safe) |
| Bundle | `active: false`, `targets: ["nsis"]`, `icon: []` | NOT IMPLEMENTED |
| Updater | No `updater` section, no plugin, no endpoint, no signature | NOT IMPLEMENTED |
| Tray / close behavior | No tray, no `on_close_requested`, no keep-running logic | NOT IMPLEMENTED |
| Tauri commands / invoke | None in Rust or frontend code | NOT IMPLEMENTED |
| Desktop ↔ Runtime Manager | No IPC client, no helper launch, no status/start/stop wiring | NOT IMPLEMENTED |
| Runtime origin resolution | No `WebviewWindowBuilder` or runtime navigation to allocated Laravel port | NOT IMPLEMENTED |
| Error/recovery UX | Only `expect("error while running the ApplyMate shell")` | NOT IMPLEMENTED |

The UI page itself states: "Shell running; no backend connection", "Runtime Manager: Not integrated (O-A1 open)", "Capabilities: None granted".

### 2.2 Canonical frontend (`frontend/`)
- Vue 3.5.45 + Vite 6.x + Pinia + Vue Router + axios; `package.json` and lockfile present.
- Full SPA source: 40+ `.vue`/`.ts` files, including `services/runtimeLease.ts` (opaque per-tab lease, 20 s heartbeat, `register`/`heartbeat`/`unknown`/`release`).
- `frontend/dist/` contains a production build (28 files). `backend/public/build/` contains 28 files and an identical `manifest.json` (SHA-256 `cc1e6e6f…d11f63878`). Build parity: **PASS**.
- Root `package.json` is the Laravel Vite package and is **not** the canonical SPA source; it must not be used for packaging.

### 2.3 Canonical backend (`backend/`)
- Laravel `v12.72.0`, Sanctum `v4.4.0` (from `backend/composer.lock`); `vendor/`, `artisan`, `public/index.php`, `bootstrap/providers.php` present.
- `bootstrap/providers.php` registers only `AppServiceProvider`.
- `backend/.env` exists as a local development file and must never be packaged.
- **Critical gap:** none of these exist under `backend/`:
  - `app/Providers/RuntimeAppKeyServiceProvider.php`
  - `app/Providers/RuntimeDatabaseConfigServiceProvider.php`
  - `app/Services/PipeRuntimeAppKeyClient.php`
  - `app/Services/RuntimeConfigClient.php`
  - `app/Services/AppKeyFormat.php`
  - `app/Support/RuntimeActivity.php`
  - `app/Support/PhpSelfExit.php`
  - `app/Http/Middleware/TrackRuntimeActivity.php`
  - runtime control/session routes in `routes/api.php`
  Those files exist only in the divergent **root** Laravel tree (`app/`, `routes/`, `bootstrap/providers.php`), which is not the canonical packaging source. Status: **BLOCKED**.

### 2.4 Worker (`worker/`)
- Canonical files: `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt` with exact pins (fastapi 0.115.0, uvicorn 0.30.6, playwright 1.47.0, httpx 0.27.2, pydantic 2.9.2, python-dotenv 1.0.1).
- Local `.venv/` exists for development but is not a distributable payload.
- Worker endpoints and control/drain contracts are documented and unit-tested in Stage 3C reports; not end-to-end accepted.

### 2.5 Runtime Manager (`runtime-manager/`)
47 Rust modules. Implemented: one-shot provisioning commands, APPLYRM2 framing/auth/replay, `serve`, `preflight` (paged), `status`/`health`/`logs`, `start`/`stop`, shared `OperationGuard`, `JobObject` ownership without kill-on-close, process identity verification (`ProcessIdentity`/`LiveIdentity` with start FILETIME and command-line hash), `adoption`, `quarantine`, DPAPI `SecretKind` set (WorkerToken, DbProbe, RuntimeControl, DbShutdown, AppKey, PreviousAppKey, AppDb, DbAdmin), config generators (`mariadb_config`, `php_config`, `python_config`), port allocation, isolated MariaDB identity/shutdown, protected APP_KEY pipe with SID validation and challenge, and protected `runtime_config` command. Status: **PARTIAL** (implementation strong; integration unaccepted).

### 2.6 Documentation and scripts
- `project-management/documentation/phase-6.12C-R3C-specification.md` is the authoritative R3C architecture document (desktop, packaging, installer, uninstall, decisions O-A1…O-L1).
- `system-requirements-and-diagnostics.md` and its contract define R1–R12 prerequisites and preflight schema.
- Stage 3C reports 5H–5X-P2-R5 document lifecycle, ownership, readiness, provisioning, and failures.
- `scripts/` contains only development helpers (`start-dev.ps1`, `status-dev.ps1`, `stop-dev.ps1`, `spa-checksum.mjs`). No build/packaging script exists.

---

## 3. Missing implementation

1. Desktop-to-helper IPC client and Tauri `invoke` commands for `preflight`, `start`, `status`, `stop`, `health`, `logs`.
2. Runtime resolution of the allocated Laravel loopback origin and webview navigation.
3. Window close policy, optional tray, and Browser Dashboard session-aware shutdown prompt (O-C2).
4. Tauri UI for runtime status, first-run wizard, and error/recovery messaging.
5. Canonical `backend/` Stage 3C runtime integration (§2.3).
6. Packaged runtime payloads and a payload manifest/layout under the repository.
7. NSIS/Inno installer script, Tauri bundle activation, icons, shortcuts, WebView2 handling.
8. First-run provisioning orchestrator.
9. Updater configuration, signed manifest, key management, atomic apply, rollback.
10. Uninstaller with service-stop coordination and data preservation.
11. Per-component license review evidence.
12. Final Stage 3C integration acceptance.

---

## 4. Desktop application architecture (recommended)

The separate-helper model is consistent with the implemented Runtime Manager and should be formally adopted to close **O-A1**:

```text
Tauri shell (ApplyMate.exe)
 ├─ WebView2 → Laravel-served SPA on runtime-allocated 127.0.0.1:<laravel-port>
 ├─ narrow Tauri commands (preflight/status/start/stop/health/logs)
 │    └─ APPLYRM2 named-pipe client → ApplyMate.RuntimeManager.exe (separate helper)
 └─ no direct database, Worker, or secret access
```

Requirements:
- `tauri.conf.json` must stay free of hard-coded runtime ports; create/navigate the webview at runtime after `preflight`/`start` reports the allocated origin.
- Capabilities remain minimal; no filesystem/shell/process grants unless narrowly justified.
- Helper executable identity (path, hash, PID, start time) verified before lifecycle requests; reuse the isolated IPC client pattern from `C:\ApplyMate-Integration-Test\ipc-client\` as a design reference, not as a shipped artifact.
- Desktop and Browser Dashboard use separate cookie jars but the same backend/database; dashboard leases must be visible to Stop through `ActivitySnapshot`.
- Close behavior: prompt with explicit "keep running for browser dashboard" vs "stop services"; never silently stop services. Default: keep running (D-07 origin).
- Error/recovery: fail closed on identity mismatch, preflight failure, partial start, partial stop, or activity `Unknown`.

Status: **NOT IMPLEMENTED** in Tauri; **PARTIAL** in Runtime Manager.

---

## 5. Runtime packaging architecture

Proposed install layout (compatible with `install_layout.rs`, which already defaults to `C:\Program Files\ApplyMate\` and `%APPDATA%\ApplyMate`):

```text
C:\Program Files\ApplyMate\
  ApplyMate.exe                     Tauri shell
  ApplyMate.RuntimeManager.exe      helper (install root = its parent)
  app\backend\                      Laravel + vendor + built SPA
  app\worker\                       main.py, launcher.py, protected_token.py, requirements.txt
  runtime\php\                      PHP 8.4 x64 + ext + php.ini template
  runtime\mariadb\                  MariaDB 10.11 LTS x64
  runtime\python\                   Python 3.12 x64 embeddable + site-packages
  runtime\chromium\                 Playwright Chromium revision 1134
%APPDATA%\ApplyMate\
  runtime-state\                    install.id, control token, DPAPI records
  mariadb\my.ini, logs
  database\                         MariaDB data directory
  php\php.ini
```

| Component | Version source / requirement | Repository source | Status |
|---|---|---|---|
| PHP 8.4.28 x64 | Stage 3C-5O; `php_config.rs` targets 8.4 | External official archive; not in repo | BLOCKED |
| MariaDB 10.11.20 x64 | Stage 3C-5O; `mariadb_config.rs` target 10.11 | External official archive; not in repo | BLOCKED |
| Python 3.12.10 embeddable x64 | Stage 3C-5O; `python_config.rs` target 3.12 | External official archive; not in repo | BLOCKED |
| Worker wheels | `worker/requirements.txt` + transitive wheelhouse | Pinned file in repo; wheels external | PARTIAL |
| Playwright Chromium r1134 / 129.0.6668.29 | Stage 3C-5O | External CDN archive | BLOCKED |
| Laravel backend | `backend/composer.lock` v12.72.0, Sanctum v4.4.0 | `backend/` + `vendor/` | PARTIAL (missing 3C files) |
| Vue SPA build | `frontend/dist`, `backend/public/build` (manifest hashes match) | `frontend/` | PASS |
| Runtime Manager helper | `runtime-manager/` source; release builds produced in isolated target | `runtime-manager/` | PARTIAL |
| Tauri binary | `src-tauri/` | Debug artifact exists; release not packaged | PARTIAL |
| WebView2 Runtime | Windows-provided or bootstrapped; min build open (O-B3) | External | BLOCKED |

No runtime archives were downloaded, copied, or verified in this audit; only repository files and prior reports were inspected.

---

## 6. NSIS installation architecture

**Conflict requiring owner decision:** the owner objective specifies **NSIS**, while `phase-6.12C-R3C-specification.md` §I records **Inno Setup is approved**. `tauri.conf.json` lists `"nsis"` as a target but has `bundle.active=false`. Do not implement either installer until this conflict is resolved.

If NSIS is approved, required design:

| Topic | Requirement | Status |
|---|---|---|
| Target | `C:\Program Files\ApplyMate\` (per-machine) | Proposed; compatible with `install_layout.rs` |
| User data | `%APPDATA%\ApplyMate\`, never installer-owned | Proposed; compatible |
| Privilege | Per-machine install requires elevation; install-time service start must not be implicit | Decision needed (O-I1) |
| Shortcuts | Start Menu "ApplyMate"; desktop shortcut opt-in | Decision needed (O-I2) |
| Payload | Exact file manifest with SHA-256 checks at build and install time | NOT IMPLEMENTED |
| First run | Launch helper provisioning only when no install identity exists | NOT IMPLEMENTED |
| Upgrade | Replace program files atomically; preserve `%APPDATA%` | NOT IMPLEMENTED |
| Failure recovery | Transaction marker; restore previous program files; never delete data dir | NOT IMPLEMENTED |
| WebView2 | Detect; bootstrap or block with clear message; offline strategy open (O-B2) | BLOCKED |
| Signing | EV/OV sign installer and shell; publish SHA-256 | NOT IMPLEMENTED |
| No secrets | No `.env`, DPAPI record, token, password, DB, or XAMPP config in payload | Design rule; enforce in build stage |

---

## 7. First-run provisioning flow (proposed, NOT IMPLEMENTED)

1. Verify install root layout and helper identity; refuse reparse points or foreign roots.
2. If `%APPDATA%\ApplyMate\runtime-state\install.id` is absent, run one-shot `provision` to create a fresh install identity and control token.
3. Generate/store protected Worker token, runtime-control credential, DB probe/shutdown/application/admin credentials via the existing DPAPI `SecretKind` records; no secret in argv/env/files.
4. Generate MariaDB `my.ini`, PHP `php.ini`, and Python config from the approved generators; allocate loopback ports using `port_alloc` (never 3306).
5. Initialize the isolated MariaDB data directory; bootstrap root credential with the approved hidden-input flow; create least-privilege accounts; verify grants and server identity.
6. Provision the APP_KEY through the approved DPAPI store and dedicated SID-validated pipe; verify Laravel config-cache is absent.
7. Run Laravel migrations only against the isolated database; never touch XAMPP or the six pending development queue jobs.
8. Record completion in non-secret runtime state; surface readiness through `preflight`.
9. Fail closed and preserve partial state for owner review on any step failure; no automatic rollback that deletes data.

The one-shot commands exist; the orchestrator does not. Status: **NOT IMPLEMENTED**.

---

## 8. Update and rollback architecture

Current status: **NOT IMPLEMENTED**.

Required design before any release:
- Tauri updater configuration with signed release manifest and endpoint (Tauri 2 updater plugin/signing).
- Separate update-signing key generation/storage under owner control; **no keys generated during this audit**.
- Version comparison and channel policy; reject downgrades unless explicitly allowed.
- Download over TLS, verify signature and hash before applying; reject unsigned or mismatched artifacts.
- Atomic install of program files only; `%APPDATA%\ApplyMate\` is never overwritten or deleted.
- Rollback marker: keep previous program-file directory until the new build passes a post-update `preflight`; restore on failure.
- Runtime compatibility gate: helper, PHP/MariaDB/Python/Chromium versions must be validated against the target app version.
- User-data migration: explicit, versioned, idempotent, opt-in-confirmed; never silent schema/destructive change.
- No auto-update during an active Start/Stop operation or with active dashboard leases.

Acceptance requires a signed-update test with a deliberately corrupted artifact that is rejected, plus a rollback drill.

---

## 9. Uninstall and user-data protection architecture

Current status: **NOT IMPLEMENTED**; rules documented in R3C spec §H.

Required uninstall sequence:
1. Verify helper identity; call `stop` (never `taskkill`/`Stop-Process`).
2. Respect `ActivitySnapshot`: active Laravel requests, dashboard leases, or worker in-flight work block/pend Stop; `Unknown` activity fails closed.
3. Verify each exact child process exited and ports released; report `Degraded` if partial, never force termination.
4. Remove only installer-owned program files and shortcuts.
5. Preserve `%APPDATA%\ApplyMate\` (DPAPI records, MariaDB data, logs, configuration) by default.
6. Offer a separately confirmed optional data-removal workflow; require explicit typed confirmation and a final warning. **Automatic user-data deletion is prohibited.**
7. On partial uninstall failure, leave data intact, report exact failed paths, and provide a retry path.

---

## 10. Security and signing requirements

| Control | Current state | Requirement |
|---|---|---|
| Secrets in argv/env/files/logs | Enforced in helper provisioning and bootstrap paths | Maintain; audit installer too |
| DPAPI CurrentUser records | Implemented for 8 `SecretKind`s | Verify install-bound envelope on load |
| Process identity verification | Implemented (PID, path, start FILETIME, command hash) | Use before every lifecycle/uninstall action |
| SID validation on APP_KEY pipe | Implemented | Preserve; do not weaken |
| Loopback binding | Enforced by port allocator and config generators | Never bind non-loopback |
| APPLYRM2 auth/replay/framing | Implemented | Do not add competing protocol |
| Tauri capabilities | Currently empty (safe) | Add only narrow commands actually required |
| Installer/shell code signing | None | EV/OV certificate; publish SHA-256 |
| Updater signing | None | Dedicated signing key; verify before apply |
| License review | O-L1 open | Required before redistribution |
| WebView2 redistribution terms | Unverified | Legal check before embedding bootstrapper |

No signing key, certificate, or secret was generated or exposed during this audit.

---

## 11. Dependency blockers from Stage 3C

These are **not accepted**:

| Blocker | Evidence | Impact on 3D |
|---|---|---|
| Full runtime integration (3C-5X) never passed | `Stage-3C-5X-*.md` reports: blocked before launch; later prep partial | No end-to-end acceptance for packaged lifecycle |
| P2 isolated MariaDB root credential unrecoverable | P2-R1/R2/R9/R8 | P2 instance still running; must not be used |
| P3 v2 instance account provisioning incomplete | P3-R2 bootstrap ready; P3-R4 blocked on owner-local hidden input | No verified app/probe/shutdown accounts |
| Canonical backend missing 3C runtime integration | §2.3 | Packaged Laravel would lack APP_KEY/DB config/lease/control APIs |
| APP_KEY channel not exercised end-to-end | Unit-tested only; no helper+Laravel integration | First-run provisioning cannot be accepted |
| Dashboard lease routes absent from canonical backend | Root tree only | Stop activity gates would be incomplete |
| WebView2 strategy open | O-B2/O-B3 | Installer acceptance undefined |
| Runtime payloads external to repo | 3C-5O; no `runtime/`, `install/`, `packages/` in repo | No reproducible installer payload |
| Tauri O-A1 undecided in spec | Spec §Open decisions | Capability scope cannot be finalised without adopting separate-helper model |

---

## 12. Recommended Stage 3D implementation sequence

| Stage | Scope | Depends on | PASS condition |
|---|---|---|---|
| 3D-2 | Close architecture decisions: NSIS vs Inno, O-A1, O-B2/B3, O-C2, O-I1/I2, O-E1/E2, O-L1 | Owner approval | Signed decision sheet |
| 3D-3 | Reconcile canonical backend with Stage 3C runtime integration (copy/port from root tree, add tests) | 3D-2 | `backend/` contains all runtime providers/routes/services; PHP syntax + tests pass |
| 3D-4 | Complete and accept Stage 3C integration on the fresh v2 instance | 3D-3, P3 account provisioning | Controlled lifecycle report with PASS |
| 3D-5 | Tauri shell integration: helper client, runtime commands, runtime-origin webview, close policy | 3D-4 | Desktop launches SPA and reports real status; close prompt verified |
| 3D-6 | Build pipeline and payload manifest with pinned versions/hashes | 3D-5 | Reproducible payload; no secrets; hashes recorded |
| 3D-7 | Installer implementation per approved choice, WebView2 handling, shortcuts | 3D-6 | Install/upgrade/uninstall drill on clean Windows 11 x64 VM |
| 3D-8 | First-run provisioning orchestrator | 3D-7 | Fresh install reaches `overall=ready` without `.env` |
| 3D-9 | Updater + signing + rollback | 3D-8 | Signed update accepted; corrupted update rejected; rollback verified |
| 3D-10 | Uninstall data-preservation drill and optional confirmed data removal | 3D-9 | User data preserved by default; explicit flow tested |

---

## 13. Acceptance criteria by implementation stage

| Stage | Mandatory acceptance evidence |
|---|---|
| 3D-2 | All open decisions recorded with owner approval; contradictions (NSIS vs Inno) resolved. |
| 3D-3 | `backend/` providers/services/routes/middleware/support present; `php -l` clean; no `.env` packaged; APP_KEY and DB config fail closed. |
| 3D-4 | Full Start→ready→activity gates→Stop→recovery sequence PASS in isolated env; no force kills; six dev queue jobs untouched. |
| 3D-5 | Tauri commands allowlisted; helper identity verified; no broad capabilities; close prompt preserves browser-dashboard sessions; runtime port not hard-coded. |
| 3D-6 | Exact versions/hashes for PHP, MariaDB, Python, wheels, Chromium, Laravel, SPA, helper, shell; no secrets in payload; checksum verification. |
| 3D-7 | Per-machine install to `C:\Program Files\ApplyMate\`; user data under `%APPDATA%\ApplyMate\`; WebView2 handled; shortcuts as approved; uninstall preserves data. |
| 3D-8 | Fresh profile: provisioning completes; `preflight` all Required Ready; no plaintext `.env`; no XAMPP contact. |
| 3D-9 | Signed manifest + signature verification; atomic apply; rollback after failed post-update preflight; user data untouched. |
| 3D-10 | Stop gates respected; no unrelated process terminated; data preserved by default; optional removal requires explicit confirmation. |

---

## 14. Files inspected (non-exhaustive but material)

- `src-tauri/`: `Cargo.toml`, `Cargo.lock`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`, `ui/index.html`, `ui/styles.css`, `icons/icon.ico`.
- `frontend/`: `package.json`, `package-lock.json`, `vite.config.ts`, `src/services/api.ts`, `src/services/runtimeLease.ts`, `src/router/index.ts`, `src/pages/Dashboard.vue`, `dist/manifest.json`.
- `backend/`: `composer.json`, `composer.lock`, `bootstrap/providers.php`, `routes/api.php`, `public/build/manifest.json`; existence checks for runtime providers/services.
- Root divergent tree: `routes/api.php`, `bootstrap/providers.php`, `app/Providers/RuntimeAppKeyServiceProvider.php`, `app/Providers/RuntimeDatabaseConfigServiceProvider.php`, `app/Services/*`, `app/Support/*`, `app/Http/Middleware/TrackRuntimeActivity.php`.
- `worker/`: `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt`.
- `runtime-manager/src/`: `protocol.rs`, `server.rs`, `install_layout.rs`, `service_spec.rs`, `port_alloc.rs`, `operation_guard.rs`, `activity.rs`, `identity.rs`, `inspect.rs`, `job_object.rs`, `protected_secret.rs`, `mariadb_config.rs`, `php_config.rs`, `python_config.rs`, `runtime_preflight.rs`, `start_lifecycle.rs`, `stop_lifecycle.rs`, and other lifecycle/provisioning modules.
- `scripts/`: `start-dev.ps1`, `status-dev.ps1`, `stop-dev.ps1`, `spa-checksum.mjs`.
- `project-management/documentation/phase-6.12C-R3C-specification.md`, `system-requirements-and-diagnostics.md`, `system-requirements-and-diagnostics-contract.md`, `stage-3c-5b-install-layout-and-service-specs.md`.
- Stage 3C reports 5H–5X-P2-R5 (inventory by filename; no secrets accessed).

---

## 15. Final decision and safety confirmation

**Audit decision: PASS.** The requested architecture audit was completed and this report created at:

`project-management/reports/Stage-3D-1-Desktop-Packaging-Architecture-Audit.md`

**Readiness decision:** Desktop packaging is **BLOCKED** until the decisions, canonical backend reconciliation, Stage 3C acceptance, runtime payload bundle, installer, updater, and uninstaller work in §§11–13 is completed.

**No state changed:** no application source, Tauri configuration, installer file, build output, package, process, service, database, DPAPI record, runtime state, `.env`, XAMPP setting, Windows setting, queue job, signing key, or Git state was created, modified, started, stopped, or deleted. Git remains staged 0 / tracked modified 18 / untracked 39,095 (this report adds one untracked file after the check), HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, reset, stash, push, global formatting, or destructive command was used.
