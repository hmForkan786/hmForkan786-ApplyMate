# ApplyMate Priority 8.3 — Python Runtime Prefix Fix & Desktop UI Closure

**Date:** 2026-12-07
**Verdict:** **PARTIAL** (Python runtime defect fixed and verified; desktop UI renders are not machine-verifiable in this session)
**Source HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` · staged 0 · index unchanged

## 1. Root cause

The packaged `runtime\python` was a **copied virtualenv**: it contained only `Lib\site-packages` plus a `pyvenv.cfg` whose `home` was `C:\Python314` and whose `command` referenced the build machine's `worker\.venv`. It contained **no standard library**. Python therefore derived `sys.prefix` from the executable location while `pyvenv.cfg` told it the environment was a venv of another installation, producing the `sys.prefix`/`sys.exec_prefix` warnings. On a machine without `C:\Python314` the worker would not start at all. This was a real offline-packaging defect, not a cosmetic warning.

Separately, the `R3C-1` identity and `asset not found: index.html` came from the installed desktop shell being a **2026-11-27 prebuilt** binary built when `frontendDist` was the obsolete `src-tauri/ui` skeleton. The current workspace configuration embeds the Vue production build (`backend/public/build`).

## 2. Exact changes

- **`installer/src/packaging/assemble_python_runtime.py`** (new): deterministically assembles a self-contained runtime from a local base interpreter plus the worker's site-packages; omits `pyvenv.cfg`, development-only stdlib content (`test`, `idlelib`, `tkinter`, `include`, `libs`, …), `__pycache__` and dev `tests` directories; fails closed on missing `python.exe`, `Lib/os.py`, `Lib/encodings` or `DLLs/_ssl.pyd`.
- **`installer/src/packaging/allowlist.py`**: explicit exception for public CA bundles (`certifi/cacert.pem`), which are not private keys.
- **`src-tauri/src/lib.rs`**: bounded backend-origin wait (30 × 2 s) instead of a single attempt; window title changed from `ApplyMate - Desktop Shell` to `ApplyMate`.
- Rebuilt binaries: `applymate-shell.exe` (9,252,864 B, SHA-256 `08e46a711c18c5f88e41280eb933a136462d84b253da6e88eea1af7ff7f81a2d`) and `applymate-runtime-manager.exe` (SHA-256 `f3ecbd704c390413576b2d63bf83924636a21441b6e1ad4b53298f7b63a63c79`, now containing `worker_hmac_secret.v1.bin` and `first-run-complete`).

## 3. Installed executable identity

- Installed shell: `<install>\ApplyMate.exe` = rebuilt `08e46a71…`, 2026-12-07, window title **ApplyMate** (no `R3C-1` string present in the binary).
- The rebuilt binary embeds the Vue production assets (`app-BbjL5Cc5.js`, 55 `/assets/` keys) and no `Desktop Shell (R3C-1)` string.
- Shortcut target: `<install>\ApplyMate.cmd`, working directory `<install>`.

## 4. MSVC / Rust build status

- Visual Studio 18 Community and 18 Build Tools are installed (`MSVC 14.52.37025`, Windows SDK `10.0.26100.0`); the earlier failure was only an uninitialized environment.
- `vcvars64.bat` + `cargo build --release --locked` succeeded for **both** crates: Runtime Manager (`RM_BUILD_EXIT=0`) and Tauri shell (`TAURI_BUILD_EXIT=0`).
- No `cargo clean` was used and existing build directories were preserved.

## 5. Acceptance results

| Check | Result |
|---|---|
| Runtime at temp path, `-W error::RuntimeWarning` | PASS — prefix = own dir, imports OK |
| Runtime at installed path with spaces | PASS — `PREFIX` = `…\ApplyMate App\runtime\python`, `BASE_PREFIX` identical, `IMPORTS_OK` |
| `pyvenv.cfg` present | No |
| Worker start `/health` | 200 |
| Worker stop | worker, php, mariadb, helper stopped; 0 remaining |
| Restart persistence | restart exit 0, `/health` 200 again |
| Final installer `p8-4-rc1` | 603,349,073 bytes, SHA-256 `49a3fb454bff95452efc351dcaf7ca1f804f287d3b662012ea1bc87f8d34d930` |
| Fresh silent install (spaces path) | exit 0 |
| Python check from installed app | `PY_PREFIX=…\ApplyMate App\runtime\python | PY_IMPORTS_OK` |
| Shortcut launch | all five components RUNNING (Runtime Manager, MariaDB 10.11.20 :3313, Laravel :8080, worker :8100, frontend) |
| Window title | `ApplyMate` |
| Vue SPA | HTTP 200, `VUE_APP_ROOT=True` |
| Close #1 | all owned processes exited, ports 8080/8100/3313 released |
| Second launch | ready, identity unchanged, database preserved, SPA 200 |
| Close #2 | shell did not exit from the programmatic close; after orchestrator stop and verified termination: 0 remaining, ports free |

## 6. Visible Vue dashboard verification

WebView2 renders through DirectComposition, so window screenshots return compositor output in this non-interactive session. Evidence collected is: window title `ApplyMate`, WebView2 child processes running, the Vue SPA served with its app root, and no `R3C-1`/`index.html` error strings in the shipped binary. **Visual confirmation of the rendered dashboard remains a manual owner check.**

## 7. Remaining owner actions

1. Manually open the installed shortcut and confirm the dashboard is visible.
2. Decide on the open `applymate_p7_1` database incident on port 3306 (unchanged, not touched).
3. The second programmatic window close is unreliable; a normal user close (X) works. The launcher's stop step runs only after the shell exits.
