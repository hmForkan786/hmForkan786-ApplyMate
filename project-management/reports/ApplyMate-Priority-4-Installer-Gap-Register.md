# ApplyMate Priority 4 — Installer Gap Register

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research. No implementation or modification.
**Status:** IMPLEMENTED only where current source proves it; all others are PARTIAL / MISSING / NOT VERIFIED.

---

## 1. Gap register

| ID | Component | Source file | Current status | Evidence | Risk | Installer impact | Required action | Dependency | Priority |
|---|---|---|---|---|---|---|---|---|---|
| G-01 | Version control | `runtime-manager/`, `installer/`, `src-tauri/`, `worker/launcher.py`, `worker/protected_token.py` | MISSING | All untracked in `git status`; clean checkout lacks helper, installer, shell and launcher | CRITICAL | Cannot build installer from a clean checkout | Commit/version these sources after owner approval | Owner Git approval | P0 |
| G-02 | Admin NSIS payload input | `installer/ApplyMate.nsi:16-18` | PARTIAL | `PAYLOADDIR` hardcoded without `!ifndef` override | HIGH | Rebuild silently uses frozen staging tree | Parameterize with `/DPAYLOADDIR=` and hash gate | G-01 | P0 |
| G-03 | Payload hygiene | `installer/ApplyMate.nsi:52` | PARTIAL | `File /r "${PAYLOADDIR}\*.*"` has no exclusions; dev `.env` files exist | HIGH | Secrets/local data may ship | Deterministic clean staging + explicit exclusions | G-02 | P0 |
| G-04 | Runtime payload directories | `runtime/php`, `runtime/mariadb`, `runtime/python` | MISSING | Directories absent in repo; `.iss` references them | CRITICAL | `validate_payload()` fails; no installation possible | Build/verify approved PHP 8.4.x, MariaDB 10.11.20, Python 3.12.10 payload | Owner-approved binaries | P0 |
| G-05 | Inno Setup script | `installer/ApplyMate.iss:56-61` | MISSING / BROKEN | Foreign analysis prose after `[Code]`; wrong `{app}\backend` layout | HIGH | Script cannot compile; must not be used | Remove or quarantine from release pipeline | None | P1 |
| G-06 | Tauri bundling | `src-tauri/tauri.conf.json:16-20` | PARTIAL | `bundle.active=false`, empty icon, no resources | HIGH | `tauri build` produces no installer/branding | Decide: keep external NSIS or configure Tauri bundle | Owner packaging decision | P1 |
| G-07 | First-run handoff | NSIS scripts | MISSING | Installer copies files only; no helper/first-run invocation | HIGH | Installed app is not usable until manual first-run | Post-install hook to launch shell → `first-run-complete --execute` | G-02 | P1 |
| G-08 | Port allocation collision check | `runtime-manager/src/port_alloc.rs` `SystemPortInspector::listeners()` | PARTIAL | Stub always returns empty list; real inspector exists in `port.rs` but unused | HIGH | Port collisions may not be detected at allocation | Use real listener inspection in production allocation | G-01 | P1 |
| G-09 | Repair workflow | `runtime-manager/src/recovery.rs`, `adoption.rs` | PARTIAL | Library-only; no `repair`/`adopt`/`start`/`stop` CLI | MEDIUM | No supported automated repair path | Define owner-approved repair CLI/flow | G-01 | P1 |
| G-10 | Auto-start / supervised host | whole repo | MISSING | No service/schtasks/Run key; spec forbids auto-start | MEDIUM | After reboot nothing runs until shell launch | Decide whether to add supervised auto-start | Owner policy | P1 |
| G-11 | Binary freshness | `runtime-manager/target/release/*.exe`, setup EXEs | PARTIAL | Newest helper build 2026-12-02; source edits 2026-12-03/04; installers 2026-11-27 | HIGH | Shipping stale behavior | Rebuild all from current source; verify hashes | G-01, G-04 | P0 |
| G-12 | Helper naming | `Cargo.toml` bin `applymate-runtime-manager.exe` vs `install_layout.rs`/shell expects `ApplyMate.RuntimeManager.exe` | PARTIAL | Staging must rename; old 253 KB artifact also present | MEDIUM | Wrong file name breaks helper discovery | Enforce rename in staging manifest with hash | G-02 | P1 |
| G-13 | MariaDB version pin | `mariadb_bootstrap.rs::EXPECTED_SERVER_VERSION`, `mariadb_init.rs::INIT_EXE_SHA256` | IMPLEMENTED | Version string + initializer hash pinned | MEDIUM | Wrong build disables readiness | Ship exact 10.11.20 build; verify initializer hash | G-04 | P1 |
| G-14 | WebView2 provisioning | Tauri config / NSIS | NOT VERIFIED | No webview install logic; official docs require mode choice | MEDIUM | Offline install may fail | Choose `offlineInstaller` or `fixedVersion`; validate on Windows | Owner decision | P1 |
| G-15 | Code signing | repo-wide | NOT VERIFIED | No certificate/signing config | HIGH | SmartScreen/Defender warnings, trust failure | Sign installer and binaries | Owner certificate | P1 |
| G-16 | Python/Playwright drift | `worker/requirements.txt`, `worker/.venv` | PARTIAL | Pins 3.12.10/1.47.0/r1134; local venv 3.14.7/1.65.2/r1255 | MEDIUM | Packaged worker may fail pin preflight | Stage pinned runtime; verify browser revision | G-04 | P1 |
| G-17 | Backup binary wiring | `backend/config/database.php`, `BackupService.php` | PARTIAL | No `dump_path`/`mysql_path`; relies on PATH; PDO fallback | MEDIUM | Logical backups may fail in packaged runtime | Inject packaged `mysqldump.exe`/`mysql.exe` paths | G-04 | P2 |
| G-18 | Auto-update | `tauri.conf.json`, `frontend/src/services/updates.ts` | PARTIAL | Backend update endpoints exist; no Tauri updater; docs record blocker NEW-1 | MEDIUM | No signed desktop update path | Decide update architecture and signing custody | Owner decision | P2 |
| G-19 | Uninstall data safety | `installer/ApplyMate.nsi:56-60` | IMPLEMENTED | Removes install tree only, preserves `%APPDATA%` | LOW | Good; must be retained | Preserve behavior; add explicit optional data-removal confirmation | None | P2 |
| G-20 | Root/backend tree divergence | root vs `backend/` | IMPLEMENTED (risk if wrong tree packaged) | Root 12 migrations / 3 providers; backend 41 / 4 | HIGH | Packaging root omits AI/RBAC features | Always stage `backend/` as `app\backend` | G-02 | P0 |
| G-21 | Legacy frontend duplicates | root `public/build`, `resources/js`, `src-tauri/ui`, `frontend/dist` | PARTIAL | Stale assets and contradictory UI docs | LOW | Wrong assets may be packaged | Exclude stale trees; validate manifest | G-03 | P2 |
| G-22 | Config cache exclusion | both runtime providers, `bootstrap/cache/config.php` | IMPLEMENTED | Guard throws if config cache present; verified absent | MEDIUM | Shipping config cache breaks production boot | Explicit packaging exclusion | G-03 | P1 |
| G-23 | Production APP_ENV | `backend/.env.example`, `backend/config/app.php` | PARTIAL | `.env.example` uses `local`; packaged runtime needs non-local | MEDIUM | Local fallback could use checked-in key | Set non-local APP_ENV in packaged config | Owner decision | P1 |
| G-24 | Version compatibility matrix | protocol/identity schemas, Tauri 0.1.0, worker 1.1.0 | PARTIAL | Multiple schemas fail closed; no installer matrix | MEDIUM | Mixed-version payload may install and fail | Define matrix and installer version gate | G-11 | P2 |
| G-25 | Tauri stale UI fallback | `src-tauri/ui/index.html` | PARTIAL | Claims runtime not integrated; contradicts current config | LOW | Confusion/maintenance risk | Remove or mark obsolete | G-06 | P3 |

---

## 2. Priority classification

- **P0 (prevents safe installation):** G-01, G-02, G-03, G-04, G-11, G-20.
- **P1 (required before production release):** G-05, G-06, G-07, G-08, G-09, G-10, G-12, G-13, G-14, G-15, G-16, G-22, G-23.
- **P2 (important operational improvement):** G-17, G-18, G-19, G-21, G-24.
- **P3 (optional):** G-25.

---

## 3. Limitations / unverified assumptions

- No install, build, migration, DB connection, port 3306/8000 access, process termination or protected-runtime action was performed.
- POC runtime binaries and externally staged payloads were not byte-verified as production artifacts.
- WebView2, signing and ACL behavior require Windows testing.
- Git status at research time: HEAD `a5c885ba…`, 249 dirty files, 0 staged. No Git operation was performed.

## 4. Recommended next steps

1. Resolve all P0 gaps before any installer build.
2. Freeze a payload manifest with source hashes and exclusions.
3. Resolve owner decisions (per-user/per-machine, offline WebView2, signing, auto-start, updater).
4. Then implement the P1 installer hardening in the roadmap.
