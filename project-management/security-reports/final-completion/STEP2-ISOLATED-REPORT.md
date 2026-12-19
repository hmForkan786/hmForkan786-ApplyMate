# Step 2 — Isolated Staging & Verification Report

**Date:** 2026-12-12
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Isolated run root:** `%TEMP%\opencode\ApplyMate-Step2\run-20261212-103026\isolated-20261212-103724\` (preserved as evidence)
**Scope:** Isolated staging and verification only. No installed-application update, no production installer, no git add/commit/push/stash/checkout.

## Verdict

**PASS — all isolated steps passed.**

The fresh Runtime Manager build plus current launcher/backend/worker sources ran end-to-end in an isolated tree: PHP cache-path generation (normal and verbatim roots), full startup, restart, marker persistence, and two graceful shutdowns all succeeded. No live process was stopped, no real user data was written, and the installed update remains **BLOCKED** because the live instance still runs.

---

## 1. Preconditions (all PASS)

| Check | Expected | Observed | Result |
|---|---|---|---|
| `git rev-parse HEAD` | `c4231ed…` | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| `git status --porcelain=v1` count | 256 | 256 | PASS |
| Fresh RM binary size | 4,418,560 B | 4,418,560 B | PASS |
| Fresh RM binary SHA-256 | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` | same | PASS |
| Live PID 13464 | alive | `ApplyMate.RuntimeManager.exe`, created 2026-12-12 10:15:35 | PASS |
| Live PID 5720 | alive | `mysqld.exe` (installed MariaDB, port 3313), created 10:15:36 | PASS |
| XAMPP MySQL 3306 | alive | PID 7324 `mysqld.exe`, created 10:15:10 | PASS |
| Port 3313 | owned by PID 5720 | PID 5720 | PASS |
| Port 3315 / 8080 / 8100 | free | free | PASS |
| Real `startup-status.json` | 579 B, SHA `BE2E12E7…` | 579 B, SHA `BE2E12E77401EBF63038C109890338E9A1A0A0BC40AFF3968169490DBA70C480` | PASS |

Live command lines observed read-only:

- **13464:** `C:\p16\localappdata9\Programs\ApplyMate\ApplyMate.RuntimeManager.exe serve --state-dir C:\Users\Admin\AppData\Roaming\ApplyMate\runtime-state --install-root C:\p16\localappdata9\Programs\ApplyMate --user-data-root C:\Users\Admin\AppData\Roaming\ApplyMate`
- **5720:** `C:\p16\localappdata9\Programs\ApplyMate\runtime\mariadb\bin\mysqld.exe --defaults-file=C:\Users\Admin\AppData\Roaming\ApplyMate\mariadb\my.ini --console`
- **7324:** executable path/command line unavailable at current privilege (access denied); identity confirmed by process name `mysqld.exe`, creation time, and ownership of listening port 3306.

## 2. Isolated assembly and environment

- Program tree copied from the preserved prior isolated program; overlaid with:
  - fresh Runtime Manager `EC445BF7…` (4,418,560 B)
  - current launcher `installer/src/applymate-launch.ps1` — 8,120 B, SHA `FF1DCAD7…`
  - current `ApplyMate.cmd` — 240 B, SHA `D6E58106…`
  - current `RuntimeDataPaths.php` — 7,388 B, SHA `6099A2D8…`
  - current `runtime_orchestrator.py` — 42,400 B, SHA `C2DBEA97…`
  - current shell `ApplyMate.exe` — 10,984,448 B, SHA `7227C53C…`
- Test-only `bootstrap/cache` files and stale runtime-state files were removed to force regeneration.
- A test-only `subst R:` mapping pointed at the isolated run root; all child processes received **process-scoped** overrides only:
  - `APPDATA=<run>\appdata`
  - `LOCALAPPDATA=<run>\localappdata`
  - `TEMP`/`TMP=<run>\temp`
  - `APPLYMATE_USER_DATA_ROOT=R:\user-data`
  - `APPLYMATE_STATE_DIR=R:\user-data\runtime-state`
- Test ports: MariaDB **3315**, Laravel **8080**, Worker **8100**. Real port **3313** and real `%APPDATA%\ApplyMate` were never used or written.
- `subst R:` was removed at the end; no global environment variable was changed.

## 3. PHP cache-path (normal + verbatim) — PASS

Both runs used the isolated PHP 8.4 binary and ran `artisan package:discover` against the isolated root.

| Root form | Exit | packages.php | services.php | `pac*.tmp` | Error 123 / rename |
|---|---|---|---|---|---|
| `R:\user-data` (normal) | 0 | 960 B | 22,479 B | 0 | none |
| `\\?\R:\user-data` (verbatim) | 0 | 960 B | 22,479 B | 0 | none |

Post-stop hashes of the retained caches:

- `packages.php` — 960 B — `6BE383DED9635DCEBB5E3717B514F85340D2EE856F6ECE2094B61938536F0DA5`
- `services.php` — 22,479 B — `E0E9E64FC74452D4342AC51BE36027EA810ECECE9EDD22B086B49337A712F373`
- Orphan `pac*.tmp` under the isolated root: **0**

## 4. Full isolated startup — PASS

`runtime_orchestrator.py start --install-root R:\program --user-data-root R:\user-data --state-dir R:\user-data\runtime-state --mariadb-port 3315`

| Item | Result |
|---|---|
| Orchestrator exit | 0 |
| helper (Runtime Manager) | PID 8492 |
| mariadb | PID 6680 on 127.0.0.1:3315 |
| php (Laravel) | PID 9796 on 127.0.0.1:8080 |
| worker | PID 2684 on 127.0.0.1:8100 |
| startup-status components | runtime_manager / mariadb / laravel_api / python_worker / frontend — all **RUNNING** |
| Laravel health | HTTP **200** |
| Worker health | HTTP **200** (`{"status":"ok","worker":"applymate-browser","version":"1.1.0"}`) |

No live PID changed; port 3313 remained owned by PID 5720 and port 3306 by PID 7324.

## 5. Restart, persistence, and graceful shutdown — PASS

### 5.1 First graceful stop

- Orchestrator `stop` exit: **0**
- Result: `{"stopped": ["worker", "php", "mariadb", "helper"], "failed": []}`
- All four test-owned PIDs confirmed exited; `pids.json` removed; test ports 3315/8080/8100 free.
- Per-process exit codes were not exposed by `Get-Process` after termination in this first stop (blank), so they are not claimed. Exit status evidence for this stop is the orchestrator exit 0 plus confirmed process exit.

### 5.2 Restart

- Orchestrator `start` exit: **0**
- New PIDs: helper **14240**, mariadb **5132**, php **4044**, worker **8916**
- startup-status: all five components **RUNNING**
- Laravel health **200**; Worker health **200**
- Marker row persisted: `id=1, run_id=isolated-20261212-103724, created_at=2026-12-12 10:42:19` (read exit 0)

### 5.3 Final graceful stop (exit codes captured via P/Invoke)

- Orchestrator `stop` exit: **0**
- Result: `{"stopped": ["worker", "php", "mariadb", "helper"], "failed": []}`

| Process | PID | Exit code |
|---|---|---|
| worker | 8916 | **0** |
| php (Laravel) | 4044 | **1** |
| mariadb | 5132 | **0** |
| helper (Runtime Manager) | 14240 | **1** |

Exit code 1 for `php` and `helper` is the expected orchestrator `TerminateProcess(handle, 1)` path after identity verification, not a stop failure; MariaDB exited 0 through SQL shutdown and the worker exited 0 through its stop path. All four are confirmed gone.

## 6. Final state — PASS

| Check | Result |
|---|---|
| Test-owned processes | all exited (8492, 6680, 9796, 2684, 14240, 5132, 4044, 8916) |
| Test ports 3315 / 8080 / 8100 | **FREE** |
| Port 3313 | LISTEN — PID **5720** (unchanged) |
| Port 3306 | LISTEN — PID **7324** (unchanged) |
| PID 13464 | alive, created 10:15:35 (unchanged) |
| PID 5720 | alive, created 10:15:36 (unchanged) |
| PID 7324 | alive, created 10:15:10 (unchanged) |
| Real `startup-status.json` | 579 B, mtime `2026-12-12T10:17:11.5262133+06:00`, SHA `BE2E12E7…` (unchanged) |
| Real `database` directory | present, mtime `2026-12-12T10:15:36.5137799+06:00` (unchanged) |
| `subst R:` | removed |
| Git HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| Git porcelain count | **256** |
| Commit / stage | none |

No force kill, `taskkill`, `Stop-Process`, DB drop/delete/`migrate:fresh`/rollback, secret display, installed-path write, or real-datadir write occurred. The marker table exists only in the isolated disposable database on port 3315.

## 7. Remaining blocker for the installed update

The live instance (RM PID 13464 and MariaDB PID 5720 on 3313) still locks the installed files. Step 2.4's "no running process" condition is therefore not met. The installed update will remain deferred until the user stops that instance through a supported path and confirms:

1. PID 13464 and PID 5720 are gone.
2. Port 3313 is free.
3. XAMPP MySQL 3306 (PID 7324) is still intact.

This report is untracked and was not committed.
