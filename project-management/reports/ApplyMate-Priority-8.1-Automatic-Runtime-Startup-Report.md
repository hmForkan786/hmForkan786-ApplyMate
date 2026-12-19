# ApplyMate Priority 8.1 — Automatic Local Server Startup & Desktop Runtime Orchestration

**Date:** 2026-12-07
**Verdict:** **PARTIAL** (one-click end-to-end acceptance passed; the in-Tauri startup status screen is blocked by the missing MSVC toolchain)
**Source HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` · staged 0 · index unchanged

## 1. Root cause of the startup failure

- `asset not found: index.html` is a **fallback-only symptom**. `src-tauri/src/lib.rs::run()` loads the Laravel origin when the helper `status` reports a `laravel` port; the embedded `index.html` page is used only when the helper is unreachable.
- Nothing started MariaDB, Laravel or the worker when the user clicked the shortcut: `ApplyMate.cmd` only started `ApplyMate.exe`, and the helper `start` command returns `START_BLOCKED / preflight_unavailable` because the database/secret provisioning chain expects interactive passwords.
- The helper could also be reaped with its parent shell, leaving the shell with no control pipe.
- Additional defects found only by running the real payload:
  1. The shortcut launcher passed `"%~dp0"` (trailing backslash), which escaped the closing quote and swallowed `--user-data-root`.
  2. The prebuilt helper requires its approved MariaDB port **3313** for first-run, but the orchestrator picked the first free port.
  3. The helper's config parser rejects a repeated `port` key, so a two-section config broke first-run.
  4. The installed backend lacked writable `bootstrap/cache` and `storage/*` directories.
  5. The venv-style Python payload has no root `python.exe`, which the Runtime Manager requires.
  6. `source_extract.py` was missing from the packaged worker files.
  7. The app database did not exist and migrations were never run by the prebuilt first-run.

## 2. Exact implementation changes

- **`worker/runtime_orchestrator.py`** (new, shipped): dependency-ordered bootstrap and shutdown.
  - identity verification (`install.id`); first-run bootstrap through the installed Runtime Manager (`first-run --execute`) **once** when identity is absent;
  - starts the Runtime Manager helper (`serve`) and waits for the install-scoped pipe;
  - MariaDB port selection in 3307–3317 (3306/8000 structurally refused), dedicated `my.ini` with loopback bind, install basedir and user-data datadir; binary version verified before SQL; bounded readiness query;
  - creates the database only if absent and runs migrations only when the `migrations` table is missing;
  - Laravel on 8080–8090 with the selected DB port, waits for `/api/v1/health`;
  - worker on 8100–8110, ensures the DPAPI HMAC secret, waits for `/health`;
  - writes `startup-status.json` (`WAITING/STARTING/RUNNING/FAILED` per component);
  - reuses only path-verified processes and stops only PID + executable-path verified processes (worker → Laravel → MariaDB → helper).
- **`installer/src/applymate-launch.cmd`**: minimized relaunch, process-scoped `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`, `PLAYWRIGHT_BROWSERS_PATH`, `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1`, `APPLYMATE_USER_DATA_ROOT` override, `start /WAIT` on the shell, then orchestrator `stop`; readable failure dialog (no secrets).
- **`worker/launcher.py`**: derives `PLAYWRIGHT_BROWSERS_PATH` from the install root (`parents[2]`) and sets `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1`.
- **`installer/src/lifecycle/provision_worker_hmac_secret.ps1`**: generalized to `-Kind worker_hmac_secret|app_key` with per-kind canonical formats (43-char URL-safe vs `base64:` 43 chars), DPAPI CurrentUser, install-bound envelope, current-user ACL, atomic replace, stdout only.
- **`installer/src/lifecycle/uninstall_cleanup.ps1`**: extended-length (`\\?\`) bounded removal of the exact verified program root only.
- **`installer/src/ApplyMate-Installer.nsi`**: install-time payload verification from `$INSTDIR`; uninstall via the cleanup script; shortcut through `ApplyMate.cmd`; `SetCompressorDictSize 32`; `/V2` builds.
- **`installer/src/packaging/build_payload.py` / `allowlist.py`**: full locked `vendor/` packaged (termwind/mockery autoload), opcache exclusion, worker files `source_extract.py` and `runtime_orchestrator.py`, root `python.exe` entry point, legal notices, manifest excludes itself from self-hash.
- **`worker/tests/test_runtime_orchestrator.py`** (new): 20 mocked tests.

## 3. Startup dependency sequence

identity → helper/control pipe → MariaDB port + config → MariaDB readiness → database → migrations (fresh only) → Laravel → `/api/v1/health` → worker → `/health` → frontend URL → shell. The dashboard is loaded only from the Laravel origin after the orchestrator succeeds.

## 4. MariaDB

Version **10.11.20-MariaDB** (x64), loopback only, port **3313** on the isolated run (a free port in the authorized range; 3306 never used).

## 5. Laravel health

`RUNNING healthy on 127.0.0.1:8080` (HTTP 200).

## 6. Python worker health

`RUNNING healthy on 127.0.0.1:8100` (`/health` 200); HMAC secret provisioned as a DPAPI record.

## 7. Frontend loading

The real Vue SPA (`<div id="app">`, ApplyMate title) served from the Laravel origin: **HTTP 200**, requested by the desktop shell.

## 8. Desktop shortcut launch

Start Menu shortcut targets `ApplyMate.cmd` in the verified install root. One-click acceptance: **READY in 28 s** with all five components RUNNING. Desktop shortcut is not created by the installer.

## 9. Process evidence and shutdown

After the shell was closed: `OWNED_AFTER_CLOSE=0`, ports 8080/8100/3313 free. Second one-click launch: `SECOND_READY=True`, `IDENTITY_UNCHANGED=True`, `DB_PRESERVED=True`, `SECOND_SPA=200`, `SECOND_REMAINING=0`. Shutdown stopped `worker, php, mariadb, helper` only after path verification.

## 10. Regression tests

| Suite | Result |
|---|---|
| Worker unittest (incl. 20 orchestrator tests) | 69 tests OK |
| Backend PHPUnit | 473 tests, 2,649 assertions, 9 skipped |
| Installer unittest | 22 tests OK |
| Frontend build | passed |
| Rust `cargo check --release` | passed; full rebuild BLOCKED (no MSVC linker/compiler) |
| Playwright offline path | resolved bundled Chromium r1255 and launched 159.0.8154.6 |
| WebView2 fixed-version probe | bundled → 158.0.4370.61; bogus folder → hard failure (no fallback) |

## 11. Git status

HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 0 staged, no commit/push/reset/clean.

## 12. Remaining blockers

- **In-Tauri startup screen** (component states + Retry UI) is not implemented: it requires rebuilding `applymate-shell.exe`, blocked by the missing MSVC toolchain. Status is exposed via `startup-status.json` and a readable failure dialog; the shipped fallback page is the readable shell skeleton, not a black window.
- Visual confirmation of the dashboard is **manual** (WebView2 content cannot be screenshotted reliably in this non-interactive session); the SPA is verified served and requested.
- Rust `WorkerHmacSecret` code is not in the shipped prebuilt helper; the PowerShell/PHP path is authoritative and tested.
- **INCIDENT OPEN (owner action):** the empty `applymate_p7_1` database created on port 3306 during Priority 7.1 still exists and was not dropped without separate authorization. This Priority 8.1 run passed explicit ports to every client and did not contact 3306.
