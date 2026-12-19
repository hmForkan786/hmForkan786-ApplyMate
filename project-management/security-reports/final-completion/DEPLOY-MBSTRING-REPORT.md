# Deploy MBSTRING Report — repo PASS, installed startup FAILED

**Date:** 2026-12-13
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (unchanged)
**Installed root:** `C:\p16\localappdata9\Programs\ApplyMate`
**Scope performed:** repo migration mbstring fix + test; installed `runtime_orchestrator.py` copy; one manifest entry + aggregate; startup verification.
**Not performed:** force kill, service stop, rollback, XAMPP MySQL action, git add/commit/push, production installer.

## Overall verdict

**FAIL at step 7/8 (startup verification).**

- Repo fix: **PASS** — migration command now enables mbstring; **94 tests OK, exit 0**.
- Installed orchestrator copy: **PASS** — SHA verified.
- Manifest update: **PASS** — only one entry changed; aggregate recomputed.
- Startup: **FAIL** — `laravel_api=FAILED` (`laravel_readiness_timeout`); 8080/8100 unreachable.

The mbstring fix itself worked: the new log portion has **0 `Fatal error`** and **0 `mb_split`**. The next blocker is a **pre-existing outdated installed `AppServiceProvider.php`** that lacks the named `api` rate limiter while the newer `bootstrap/app.php` applies `throttle:api`. All 106 new `.ERROR` lines are the same `Rate limiter [api] is not defined.` error.

---

## Preconditions (PASS)

| Check | Expected | Actual | Result |
|---|---|---|---|
| `git rev-parse HEAD` | `c4231ed` | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| porcelain | 258 | **258** | PASS |
| staged | 0 | **0** | PASS |
| PID 4952 / 6036 / 8288 / 9044 | absent | all **ABSENT** | PASS |
| ports 3313 / 3314 / 8080 / 8100 | free | all **FREE** | PASS |
| `C:\p16-backup-20261213-113306` | exists | **YES** | PASS |
| `C:\p16-prepatch-20261213-121907` | exists | **YES** | PASS |

---

## Step 1 — Repo migration mbstring fix + test (PASS)

### Before

```python
result = subprocess.run(
    [str(paths["php"]), "-d", "opcache.enable_cli=0", "artisan", "migrate", "--force"],
    cwd=str(paths["backend"]), env=environment, capture_output=True, text=True, timeout=900,
)
```

### After

```python
php_extension_dir = paths["php"].parent / "ext"
result = subprocess.run(
    [str(paths["php"]), "-d", "opcache.enable_cli=0",
     "-d", f"extension_dir={php_extension_dir}",
     "-d", "extension=mbstring",
     "artisan", "migrate", "--force"],
    cwd=str(paths["backend"]), env=environment, capture_output=True, text=True, timeout=900,
)
```

- Same path logic as the server launch: `paths["php"].parent / "ext"`, derived from the runtime root.
- No hardcoded absolute path.

### Test added

`worker/tests/test_runtime_orchestrator.py` → `LaravelMigrationTests.test_migration_enables_mbstring_from_packaged_runtime`

Asserts the migrate argv contains:

- `extension=mbstring`
- `extension_dir=<runtime root>\ext`
- `extension=mbstring` appears **before** `artisan`
- `cwd` is the backend directory

### Changed repo files

| File | Bytes | SHA-256 |
|---|---:|---|
| `worker/runtime_orchestrator.py` | 43,002 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |
| `worker/tests/test_runtime_orchestrator.py` | 31,541 | `BA8E0E1B0068BBF591DC8ABA0620BD629037D3C08056C5C9049A593E67F2EE1A` |

`git diff --numstat`:

```text
12  1  worker/runtime_orchestrator.py
53  0  worker/tests/test_runtime_orchestrator.py
```

---

## Step 2 — Canonical worker suite (PASS)

```powershell
worker\.venv\Scripts\python.exe -m unittest discover -s tests
```

| | |
|---|---|
| Python | 3.14.7 (repo-local `.venv`) |
| Tests | **94** |
| Result | **OK** |
| Exit code | **0** |

---

## Step 3 — Repo orchestrator SHA (PASS)

| | |
|---|---|
| File | `worker/runtime_orchestrator.py` |
| Bytes | **43,002** |
| SHA-256 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |

---

## Step 4 — Installed old SHA + backup (PASS)

| | |
|---|---|
| Installed file | `app\worker\runtime_orchestrator.py` |
| Old bytes | **42,400** |
| Old SHA-256 | `C2DBEA97DE810DCB4A691D67B077FA0B1951A562DCB0ED7A40ADD67B8779FA13` |
| Old mtime | `2026-12-11T19:56:36.5445711+06:00` |
| Backup dir | `C:\p16-prepatch-orch-20261213-124603` |
| Backup file | `runtime_orchestrator.py` (42,400 B) |
| Backup SHA | `C2DBEA97…779FA13` — **MATCH** |

---

## Step 5 — Copy repo → installed (PASS)

| | |
|---|---|
| New bytes | **43,002** |
| New SHA-256 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |
| Source vs destination | **MATCH** |

Only `runtime_orchestrator.py` was copied.

---

## Step 6 — Manifest update (PASS)

| | Old | New |
|---|---|---|
| Manifest bytes | 2,402,348 | **2,402,348** |
| Manifest SHA-256 | `00046AB4C3C00E6131AC2D56B7544408D0389E42123A109FEF9B0244D2892981` | **`DD7B265601D1009B1962446F04F31903A448ABB26C82C33BFC18076B726FAEEB`** |
| `app/worker/runtime_orchestrator.py` size | 42,400 | **43,002** |
| `app/worker/runtime_orchestrator.py` SHA | `c2dbea97…779fa13` | **`c0ea9378…27a7860`** |
| `aggregate_sha256` | `0db6a1b7eb2e9891c849e5ad9c65ab095db36bcadc45733d67f9cecf3dc5fc22` | **`945fcff5b2ab41c1e95256fb2f51be6bd1adb4f6c51c1e782a2a8a1fb67bf4b9`** |
| `file_count` | 11,497 | **11,497** (unchanged) |
| Entries | 11,497 | **11,497** (unchanged) |

- Changed entries vs the previous manifest: **1** (`app/worker/runtime_orchestrator.py`).
- All other **11,496** entries: unchanged.
- Aggregate recomputation from the entry order: **MATCH**.
- CRLF line endings preserved (57,494 CRLF / 57,494 LF).

---

## Step 7 — Launcher `-NoShell` (FAIL)

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass `
  -File C:\p16\localappdata9\Programs\ApplyMate\ApplyMate-launch.ps1 `
  -InstallRoot C:\p16\localappdata9\Programs\ApplyMate -NoShell
```

| | |
|---|---|
| Launcher PID | **10556** |
| Started | `2026-12-13T12:47:29+06:00` |
| Outcome | **FAILED** |
| Exit code | **NOT OBTAINED** — process exited after verification, before its exit code could be read |
| Launcher state | PID 10556 `powershell.exe` was alive at verification (blocked on the failure MessageBox, `ApplyMate-launch.ps1` lines 157–164); it exited during the final check |

### State progression

| Time | runtime_manager | mariadb | laravel_api | python_worker | frontend |
|---|---|---|---|---|---|
| 12:47:34 | RUNNING | RUNNING | STARTING | WAITING | WAITING |
| 12:49:10 | RUNNING | RUNNING | **FAILED** | **FAILED** | **FAILED** |

Final messages:

- `laravel_api=FAILED` — `laravel_readiness_timeout`
- `python_worker=FAILED` — `blocked by laravel_api`
- `frontend=FAILED` — `blocked by laravel_api`

`startup-status.json`: **579 B**, mtime `2026-12-13T12:49:06.0382508+06:00`, SHA-256 `6BE7962B0A84D927F513375222901D7D4FD1251C7A988D105D3B83ABBBF0CE87`.

### Ports after failure

| Port | State |
|---|---|
| 3313 | FREE |
| 3314 | FREE |
| 8080 | FREE |
| 8100 | FREE |
| 3306 | FREE (XAMPP MySQL untouched; nothing listening) |

PIDs 4952 / 6036 / 8288 / 9044: **all ABSENT**.

---

## Step 8 — Verification (OVERALL FAIL)

### 8.1 Laravel health — **FAIL**

`GET http://127.0.0.1:8080/api/v1/health`

```text
Unable to connect to the remote server
```

- HTTP status: none (no listener)
- Content-Type: none
- Body: none (no `status:"healthy"` to inspect)
- HTML fatal: not served; connection refused

### 8.2 Worker health — **FAIL**

`GET http://127.0.0.1:8100/health`

```text
Unable to connect to the remote server
```

No HTTP status/body.

### 8.3 Bootstrap cache — **PASS**

| File | Exists | Size | mtime |
|---|---|---:|---|
| `packages.php` | **YES** | 960 B | `2026-12-13T12:20:24.9222073+06:00` |
| `services.php` | **YES** | 22,479 B | `2026-12-13T12:20:26.5076147+06:00` |

These are from the earlier successful path/cache start and were not recreated by this failed startup.

### 8.4 `laravel.log` new portion — PASS for Fatal/mb_split, 106 `.ERROR`

| Metric | Value |
|---|---:|
| Pre-launch bytes | 2,156,328 |
| New bytes | **1,484,742** |
| New non-empty lines | **5,194** |
| New `.ERROR` lines | **106** |
| New `Fatal error` | **0** |
| New `mb_split` | **0** |
| New `mbstring` | **0** |
| New `undefined function` | **0** |
| Unique error signatures | **1** |
| Signature | `Rate limiter [api] is not defined.` (106×) |

The specified condition “no Fatal error and no mb_split” **passes**; the startup still fails on the rate limiter.

### 8.5 Service states — **FAIL**

| Service | State |
|---|---|
| runtime_manager | RUNNING |
| mariadb | RUNNING (reported) |
| laravel_api | **FAILED** |
| python_worker | **FAILED** |
| frontend | **FAILED** |

MariaDB’s `RUNNING` status is stale after orchestrator cleanup: port 3313 is free and no ApplyMate `mysqld` process remains.

---

## Root cause of the new failure

| File | Repo | Installed |
|---|---|---|
| `app/backend/app/Providers/AppServiceProvider.php` | **1,924 B**, `63FFF6E68EC765DED496B61711C5A5D57779A77118A0DB14995E9989E7269237` | **583 B**, `E61A21E255A436D245EBC9CF0362C5B02EF9751F4196B00060780F17A3707A10` |
| `app/backend/bootstrap/app.php` | 7,828 B, `1F52FFA38410070ED50460B8AA64B57542BBD8DE45A7A5C65B6E471EB90D65B6` | **same** 7,828 B / `1F52FFA3…D65B6` |

- The installed `bootstrap/app.php` (updated earlier) contains:
  `$middleware->api(append: ['throttle:api']);` at line 63.
- The installed `AppServiceProvider.php` is the old 583 B version; its `boot()` only registers the `UserPolicy`.
- The repo version (1,924 B) additionally defines:
  - `RateLimiter::for('api', …)`
  - `RateLimiter::for('api-import', …)`
  - `RateLimiter::for('api-ai', …)`
- Therefore every API request, including `/api/v1/health`, throws `Rate limiter [api] is not defined.`
- The installed 583 B file **matches its own manifest entry** (`size=583`, `sha=e61a21e2…`), so this is an older consistent payload — not corruption or a partial copy.
- `AppServiceProvider.php` was **outside the approved two-file scope** and was not changed.

---

## Current state (left untouched)

| Item | State |
|---|---|
| Launcher PID 10556 | **GONE** — exited after verification; exit code not captured; not closed by this task |
| ApplyMate service PIDs 4952/6036/8288/9044 | all **ABSENT** |
| Ports 3313/3314/8080/8100/3306 | all **FREE** |
| XAMPP MySQL | not touched |
| Rollback | none |
| Service stop | none |
| Force kill | none |

Backups intact:

- `C:\p16-backup-20261213-113306`
- `C:\p16-prepatch-20261213-121907`
- `C:\p16-prepatch-orch-20261213-124603` (new, 42,400 B old orchestrator, SHA `C2DBEA97…`)

Installed updated files:

| File | Bytes | SHA-256 |
|---|---:|---|
| `app\worker\runtime_orchestrator.py` | 43,002 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |
| `payload-manifest.json` | 2,402,348 | `DD7B265601D1009B1962446F04F31903A448ABB26C82C33BFC18076B726FAEEB` |

Git (before this report):

- HEAD `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`
- porcelain **258**
- staged **0**
- modified: `worker/runtime_orchestrator.py`, `worker/tests/test_runtime_orchestrator.py`
- no add/commit/push/stash/checkout

---

## Required decision

The approved scope is complete, but startup verification failed. Nothing was rolled back or stopped.

1. **Recommended next step:** approve copying the repo `app/backend/app/Providers/AppServiceProvider.php` (1,924 B, SHA `63FFF6E6…69237`) into the installed tree, updating its single manifest entry + aggregate, dismissing the blocked launcher dialog, and retrying startup. This should define the missing `api` limiter.
2. Alternatively, restore the previous installed orchestrator from `C:\p16-prepatch-orch-20261213-124603` (rollback only with explicit approval). The mbstring fix itself is verified and is not the cause of this failure.
3. Launcher PID 10556 exited after verification on its own; its exit code was not captured. No service is currently running; nothing was force-closed.
