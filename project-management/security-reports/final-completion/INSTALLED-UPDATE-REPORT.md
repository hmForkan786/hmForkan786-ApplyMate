# Installed Update Report — Runtime Manager Replacement & Startup Test

**Date:** 2026-12-12
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Installed target:** `C:\p16\localappdata9\Programs\ApplyMate`
**Backup:** `C:\p16-backup-20261212-105546`
**Scope:** Installed ApplyMate update (Runtime Manager binary only) and startup test. No production installer build/publish, no git add/commit/push/stash/checkout.

## Verdict

**FAILED — installed startup did not complete.**

The Runtime Manager was replaced successfully and the full installed directory was backed up first. The installed application then launched through its Start Menu shortcut, but Laravel again failed with `laravel_readiness_timeout` and the same Windows error 123 on the verbatim cache path. No rollback was performed. The failed instance remains running at report time (see §6) because no process stop was authorized.

---

## 1. Preconditions (all PASS)

| Check | Expected | Observed | Result |
|---|---|---|---|
| Git HEAD | `c4231ed…` | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| Porcelain count | 256 | 256 | PASS |
| Staged files | 0 | 0 | PASS |
| PID 13464 | absent | absent | PASS |
| PID 5720 | absent | absent | PASS |
| Ports 3313 / 3314 / 8080 / 8100 | free | free | PASS |
| XAMPP MySQL | PID 3208 on 3306, untouched | PID 3208, 3306 LISTEN | PASS |
| Fresh RM binary | 4,418,560 B, SHA `EC445BF7…` | same | PASS |

## 2. Installed target identification and backup

The Start Menu shortcut targets `C:\p16\localappdata9\Programs\ApplyMate\ApplyMate.cmd`. That directory is the live install and was selected for the update. The second install at `%LOCALAPPDATA%\Programs\ApplyMate` was not touched.

- `C:\p16` is a junction to `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt16-Installer`.
- `C:\p16\localappdata9\Programs\ApplyMate` is a normal directory (no nested reparse point in the install tree).
- Full backup: **`C:\p16-backup-20261212-105546`**
- Method: `robocopy /E /COPY:DAT /DCOPY:T /R:1 /W:1`; exit code **1** (files copied, success).
- Backup file count: **11,499**
- Backup total bytes: **894,643,818**
- Source file count/bytes before copy: **11,499 / 894,643,818**
- Counts match: **YES**
- Aggregate SHA-256 over sorted `relative-path|size|sha256` lines: **`D4A3385896092FCB2367B8575A79D92FFF1F3DB533477007C789B6BC1552C87E`**
- Hashing failures: **0**
- No original file was deleted.

## 3. Runtime Manager replacement (only file changed)

| | Path | Bytes | SHA-256 | Last write |
|---|---|---|---|---|
| Old installed RM | `C:\p16\…\ApplyMate.RuntimeManager.exe` | 4,418,560 | `0603391A002A4D9B170F34E20CFC4A82B3DD438F396E6B24592B8EA1890B5388` | 2026-12-09T20:01:20 |
| Fresh RM (source) | `%TEMP%\opencode\ApplyMate-Step2\run-20261212-103026\build\rm-target\release\applymate-runtime-manager.exe` | 4,418,560 | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` | — |
| New installed RM | same installed path | 4,418,560 | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` | 2026-12-12T10:32:50 |

- Only `ApplyMate.RuntimeManager.exe` was replaced. No other installed file was written.
- Installed tree before/after: **11,499 files / 894,643,818 B** (unchanged count and size).
- Backup remains intact at the path above.
- **Manifest staleness:** `payload-manifest.json` still records the old RM hash `0603391a…` and old aggregate `44ff3135…`. Actual RM is now `ec445bf7…`. The manifest was not regenerated, so payload verification will fail until a proper payload update is installed.

## 4. Launcher / orchestrator / other components (not changed)

| Component | Installed bytes / SHA | Current repo bytes / SHA | Status |
|---|---|---|---|
| `ApplyMate-launch.ps1` | 1,373 / `AC6E9BB3…` | 8,120 / `FF1DCAD7…` | **OUTDATED — not changed** |
| `runtime_orchestrator.py` | 30,188 / `B3531C3A…` | 42,400 / `C2DBEA97…` | **OUTDATED — not changed** |
| `app\backend\app\Support\RuntimeDataPaths.php` | 6,309 / `27D272DC…` | 7,388 / `6099A2D8…` | **OUTDATED — not changed** |
| `ApplyMate.cmd` | 240 / `D6E58106…` | 240 / `D6E58106…` | current |
| `ApplyMate.exe` (shell) | 9,049,088 / `8AE76E79…` | 10,984,448 / `7227C53C…` | **OUTDATED — not changed** |
| `version.txt` | 0.1.1 | — | unchanged |

The installed backend `RuntimeDataPaths.php` is still the pre-fix 6,309-byte version. This is the component that normalizes the verbatim cache path in PHP; replacing only the RM cannot fix it.

## 5. Installed startup test (FAILED)

- Launched via Start Menu shortcut at **2026-12-12T11:10:12** (`ApplyMate.lnk` → `ApplyMate.cmd` → `ApplyMate-launch.ps1`).
- Launcher started the old orchestrator (PID 7128) and the **new** Runtime Manager as helper (PID 8436, created 11:10:18, installed path).
- MariaDB started from the installed path as PID 7188 on port 3313.
- PHP (Laravel) was recorded as PID 6680 in `pids.json`, but the process exited; port 8080 never became healthy.

Final `startup-status.json` (mtime `2026-12-12T11:11:56`, 579 B, SHA `E693339BAF001FD31BF5030867216AFAB7B31CFFDB55670C92FB24054333F0E6`):

| Component | State | Message |
|---|---|---|
| runtime_manager | RUNNING | control pipe ready |
| mariadb | RUNNING | 10.11.20-MariaDB on 127.0.0.1:3313 |
| laravel_api | **FAILED** | `laravel_readiness_timeout` |
| python_worker | **FAILED** | blocked by laravel_api |
| frontend | **FAILED** | blocked by laravel_api |

Health checks: Laravel `http://127.0.0.1:8080/api/v1/health` — connection failed; Worker `http://127.0.0.1:8100/health` — connection failed. Ports 8080 and 8100 are free.

### Root-cause evidence

`%APPDATA%\ApplyMate\bootstrap\cache` contains **no `packages.php` or `services.php`**, only four orphan `pac*.tmp` files, including `pac1CC2.tmp` (960 B, 2026-12-12 11:10:34).

`%APPDATA%\ApplyMate\storage\logs\laravel.log` records the same failure at 2026-12-12 05:10:35 (log clock; local 11:10:35):

```
rename(C:\Users\Admin\AppData\Roaming\ApplyMate\bootstrap\cache\pac1CC2.tmp,
\\?\C:\Users\Admin\AppData\Roaming\ApplyMate\bootstrap\cache\packages.php):
The filename, directory name, or volume label syntax is incorrect (code: 123)
```

This is the same verbatim-path `Filesystem::replace()` defect previously reproduced. The new RM alone does not change the installed PHP/orchestrator contract, so error 123 persists.

No rollback was performed. No production installer was built or published.

## 6. Current state (left for review)

- **Running:** Runtime Manager PID **8436** (new binary), MariaDB PID **7188** on **3313**.
- Not running: PHP/Laravel, Worker, Frontend, shell. Ports **8080 / 8100 free**.
- XAMPP MySQL: **PID 3208, port 3306 — untouched**.
- The failed instance was **not stopped** because no process stop was authorized; no force kill or `taskkill`/`Stop-Process` was used. A supported graceful stop can be requested separately.
- The approved startup test caused normal runtime writes: `startup-status.json` and `laravel.log` were updated by the application; orphan `pac*.tmp` files were created. No manual deletion or alteration of `%APPDATA%\ApplyMate` data was performed, and no DB drop/delete/migrate:fresh/rollback occurred.

Git remains unchanged:

- HEAD `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`
- Porcelain **256**
- Staged **0**
- This report is untracked; no commit.

## 7. Conclusion

The RM-only replacement is **insufficient**. The installed application still fails because the installed backend `RuntimeDataPaths.php` (pre-fix 6,309 B) and orchestrator/launcher (pre-fix versions) still pass the verbatim path to Laravel. A proper fix requires updating those installed components through a supported payload/upgrade and regenerating `payload-manifest.json`; that requires separate approval.

The backup at `C:\p16-backup-20261212-105546` is available for a manual restore if desired. No rollback was performed automatically.
