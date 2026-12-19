# ApplyMate Priority 8 — Final QA Report

**Date:** 2026-12-07
**Release:** `0.1.0-p7-1-rc1` unsigned release candidate (built in Priority 7.1)
**Verdict:** **PARTIAL** — core application, installer payload and offline runtime pieces are verified; full desktop dashboard acceptance and the complete runtime start chain are not fully verified.
**Source HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged) · staged 0 · dirty 307

---

## A. Executive verdict

**PARTIAL.** The installer installs silently with no elevation into a space-containing path, the payload verifies hash-by-hash from `$INSTDIR`, the bundled PHP/MariaDB/Python runtimes execute, all Priority 1–6 migrations run against an isolated MariaDB (10.11.20), the HMAC bridge secret is generated/persisted/read by both PHP and Python sides, MariaDB dump/client binaries are discovered from the install layout, and the desktop shell launches with WebView2 and requests the real Vue SPA from the local Laravel origin.

It is **not** `COMPLETE` because:
- the Runtime Manager `start` command returns `START_BLOCKED / preflight_unavailable`; the first-boot secret/DB-account chain still requires the interactive provisioning commands, so the managed runtime did not reach `CONNECTED`;
- the desktop window content could not be captured reliably in this non-interactive session (WebView2 uses DirectComposition), so "the real dashboard visibly appears" is **MANUAL NOT TESTED**;
- the Rust release rebuild is still **BLOCKED** (no MSVC `link.exe`/`cl.exe`).

---

## B. Previous priority status

Priority 1–6 are accepted per their reports (`ApplyMate-Priority-5-1-Acceptance-Report.md`, `ApplyMate-Priority-6-Job-Assistant-Report.md`). Priority 7 produced the offline bundle; Priority 7.1 hardened it (`ApplyMate-Priority-7-Release-Packaging-Report.md`, `ApplyMate-Priority-7-Batch1-Checkpoint.md`). This QA re-uses that evidence and does not repeat it.

---

## C. Desktop launch

**Previous defect:** `asset not found: index.html`.

**Root cause found:** the shipped `applymate-shell.exe` (prebuilt 2026-11-27, SHA-256 `d9070304…1c474`) contains a Tauri asset map (`/index.html`, `/assets/...` keys confirmed in the binary), but the fallback path `WebviewUrl::App("index.html")` is only reached when the Runtime Manager cannot report a Laravel port. `backend_origin()` (`src-tauri/src/lib.rs:371-390`) requires helper `status` to report the `laravel` role; when the helper is not running the shell falls back to the embedded page.

**Fix applied (source):** none required to the launch path itself; `Asset not found` is a fallback-only symptom. The real fix is to keep the helper up and the backend running so the external origin is used. The installer source was hardened in Priority 7.1 (see §G).

**Runtime evidence (this QA):**
- `ApplyMate.exe` launched from the isolated install, PID alive, window handle present, 18 `msedgewebview2` child processes (WebView2 operational).
- Runtime Manager `serve` accepted control-pipe connections (`hello` OK, `status` OK).
- With the real Laravel SPA served on `127.0.0.1:8080`, the shell requested it: the `php artisan serve` log recorded requests at the exact launch time (~4 s then 558 ms).
- Window capture via `PrintWindow`/screen copy returned compositor output, not readable UI; visual confirmation is therefore **MANUAL NOT TESTED**.

**Shortcuts:** Start Menu shortcut `…\Start Menu\Programs\ApplyMate\ApplyMate.lnk` exists and points to `ApplyMate.cmd` (process-scoped offline env vars, then `ApplyMate.exe`). Desktop shortcut: not configured by this installer.

---

## D. Functional QA matrix

| Area | Automated result | Notes |
|---|---|---|
| Authentication | PASS (backend suite) | login/logout/invalid credentials covered by PHPUnit |
| User management | PASS (backend suite) | CRUD, suspend/restore, RBAC |
| Dashboard SPA | SERVED (HTTP 200, real Vue HTML) | visual render NOT TESTED |
| Profiles | PASS (backend suite) | isolation and validation covered |
| CV upload | PASS (backend suite) | synthetic files only |
| Jobs | PASS (backend suite) | filters, dedup, saved jobs |
| Applications | PASS (backend suite) | timeline, status, persistence |
| Job sources | PASS | 25 `v1/job-source-library` routes present in installed app |
| Excel import | PASS (P6 suite) | preview, mapping, formula sanitization, duplicates |
| AI | PASS with mocked provider | live providers NOT CONFIGURED in QA |
| Backup | PARTIAL | encrypted backup/preview covered; MariaDB dump binary discovered from install layout |
| Restore | PARTIAL | restore preview passed; full restore into disposable target not re-run (accepted in P5.1) |
| Update | PASS | unsigned RC manifest rejected as trusted production update (`signature_missing`) |

Backend suite: **473 tests, 2,649 assertions, 9 skipped, 0 failures**.

---

## E. Runtime matrix

| Component | Version | Verified |
|---|---|---|
| PHP | 8.4.24 x64 | executed from install root |
| MariaDB server/client | 10.11.20 x64 | started on isolated 3313; `mariadb-dump`/`mariadb` discovered |
| Python | 3.14.7 x64 | executed from install root |
| Playwright | 1.47.0 (r1255 browsers) | offline path resolved to bundled Chromium |
| Chromium | 159.0.8154.6 | launched headless from `runtime\chromium\chromium-1255` |
| WebView2 | 158.0.4370.61 | loader resolved fixed-version folder; bogus folder fails closed |
| Rust Runtime Manager | 0.1.0 prebuilt | hash `40e86698…6ce0e`; source `cargo check` passes; **rebuild BLOCKED** |
| Tauri desktop | 0.1.0 prebuilt | hash `d9070304…1c474`; **rebuild BLOCKED** |

---

## F. Offline evidence

- Playwright: with `PLAYWRIGHT_BROWSERS_PATH` pointing at the bundled tree, `p.chromium.executable_path` resolved to `runtime\chromium\chromium-1255\chrome-win64\chrome.exe` and launched version 159.0.8154.6. `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1` is set by the launcher and the `ApplyMate.cmd` wrapper.
- WebView2: a compiled WebView2 loader probe returned `158.0.4370.61` for the bundled fixed-version folder, and `HRESULT 0x80070002` for a bogus folder (no online fallback).
- Installer: no download directives (`InetC`/`NSISdl`) exist; `RequestExecutionLevel user`.
- Network observation during install: no new external established connections attributable to ApplyMate; loopback only.
- AI/Gmail/remote job boards/update downloads remain optional online features and were not exercised.

---

## G. Installer lifecycle

| Check | Result |
|---|---|
| Fresh install (space-containing path) | PASS, exit 0, no UAC |
| Payload verification from `$INSTDIR` | PASS (12,557 files) |
| First boot secrets (HMAC) | PASS: 43-char canonical, DPAPI CurrentUser, current-user ACL, restart-persistent, absent from env |
| Managed runtime start | BLOCKED: `preflight_unavailable` (interactive DB/secret provisioning chain) |
| Migrations (isolated MariaDB) | PASS: full P1–P8 migration set |
| Upgrade | PASS: 12,553 → 12,553 files, user data preserved |
| Repair | PASS: deleted binary restored, user data untouched |
| Uninstall | PARTIAL: user data and DB preserved, but NSIS long-path cleanup left program files; hardened extended-path cleanup is implemented in the P7.1 installer source |
| Process cleanup | PASS: all P8-owned PIDs identity-verified and stopped; ports 8080/3313/8100 free; no orphans |
| Port release | PASS |

---

## H. Security and regression

| Check | Result |
|---|---|
| Backend PHPUnit | 473 tests, 2,649 assertions, 9 skipped, exit 0 |
| Worker unittest | 49 tests, OK |
| Installer unittest | 22 tests, OK |
| Frontend build | passed (`vue-tsc -b && vite build`) |
| PHP lint / Python compile | passed |
| Rust `cargo check --release --locked` | passed (Runtime Manager) |
| Rust full release build | BLOCKED: MSVC linker/compiler unavailable |
| Secret scan | PASS: 12,558 files, 404,739,189 text bytes, 8 patterns, 0 findings; installer bytes scanned |
| SSRF protections | covered by P6 tests (loopback/private/metadata/schemes) |
| HMAC replay/timestamp/payload limits | covered by worker tests |
| Unsigned update rejection | verified (`signature_missing`) |

Unresolved: the runtime start chain, the Rust rebuild, and the uninstaller long-path behavior in the shipped artifact.

---

## I. Owner manual acceptance

| # | Checklist item | Status |
|---|---|---|
| 1 | Installer opens by double-click | MANUAL NOT TESTED |
| 2 | Installation finishes | AUTOMATED PASS (silent) |
| 3 | ApplyMate appears in Start Menu | AUTOMATED PASS (shortcut exists) |
| 4 | Desktop shortcut works | N/A (not configured) |
| 5 | Dashboard opens without a terminal | PARTIAL: SPA served and requested by the shell; visual render NOT TESTED |
| 6 | Login works | AUTOMATED PASS (API) / UI NOT TESTED |
| 7 | Profile management works | AUTOMATED PASS (API) / UI NOT TESTED |
| 8 | CV upload works | AUTOMATED PASS (API) / UI NOT TESTED |
| 9 | Job management works | AUTOMATED PASS (API) / UI NOT TESTED |
| 10 | Excel source import works | AUTOMATED PASS (API) / UI NOT TESTED |
| 11 | Application tracking works | AUTOMATED PASS (API) / UI NOT TESTED |
| 12 | Backup creation works | PARTIAL |
| 13 | Restore preview works | PARTIAL |
| 14 | Restart preserves data | AUTOMATED PASS (secrets + upgrade preservation) |
| 15 | Uninstall preserves user data | AUTOMATED PASS |

The owner must perform UI acceptance personally; it is not claimed here.

---

## J. Final safety

| Resource | Result |
|---|---|
| Git HEAD | unchanged `a5c885ba` |
| Git index | 0 staged |
| Git history | no commit/reset |
| Port 3306 | pre-existing listener untouched (see incident) |
| Port 8000 | untouched |
| XAMPP | untouched |
| Live `.env` | unchanged |
| Global env / registry / services | unchanged |
| Protected runtime identities | not contacted |
| P5/P7 historical roots | untouched |
| P8 processes | all stopped |
| P8 ports | free |

**INCIDENT OPEN — OWNER ACTION REQUIRED (port 3306).** During Priority 7.1 an empty database `applymate_p7_1` was accidentally created on the XAMPP MySQL instance because a client invocation defaulted to port 3306. Evidence: `C:\xampp\mysql\data\applymate_p7_1\db.opt` (67 bytes, created 2026-12-06 21:04:32), no tables. Port 3306 was not contacted again. The database has not been dropped because rollback requires fresh explicit owner authorization. It still exists (`INCIDENT_DB_DIR=True`).

---

## K. Remaining blockers

1. Owner decision on the open port-3306 incident database.
2. Managed runtime start chain (interactive DB/secret provisioning) is not automated end-to-end.
3. Rust release rebuild requires MSVC build tools.
4. WebView2 visual acceptance requires an interactive desktop session.
5. D-11 production signing and public redistribution remain unauthorized.
6. Shipped installer's uninstaller long-path cleanup needs re-verification after the P7.1 hardening is rebuilt.

## Verdict

**PARTIAL.** No critical application function failed; several mandatory acceptance items remain unverified or blocked. The artifact must not be represented as a complete, production-signed release.
