# Combined Path-Fix Patch Report — startup RUNNING, Laravel health FAILED

**Date:** 2026-12-13
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Installed target:** `C:\p16\localappdata9\Programs\ApplyMate`
**Scope:** Approved combined path-fix update + startup verification. No production installer, no rollback, no force termination, no service stop.

## Overall verdict

**FAIL at verification (step 5).** The path fixes worked: the previous cache-path failure is gone, and `packages.php` / `services.php` were created under `%APPDATA%\ApplyMate\bootstrap\cache`. However, Laravel on **8080** now returns a **PHP fatal error page**:

```
Call to undefined function Illuminate\Support\mb_split()
```

The installed PHP runtime has **no `php.ini`** and does not load `mbstring`, although `ext\php_mbstring.dll` exists. Therefore the required Laravel health JSON is not produced. The orchestrator again reports `laravel_api=RUNNING` falsely because it only checks HTTP 2xx.

Per instruction, the update/verification was stopped there. No rollback, no force kill, no other file was changed, and no service was stopped.

---

## Step 1 — Prepatch backup (PASS)

| | |
|---|---|
| Destination | `C:\p16-prepatch-20261213-121907` |
| Files | **6** |
| Bytes | **6,885,767** |
| Method | `Copy-Item` only (no full-tree robocopy) |

| File | Bytes | SHA-256 |
|---|---|---|
| `app/backend/app/Support/RuntimeDataPaths.php` | 7,388 | `6099A2D8…CB364C` |
| `app/backend/bootstrap/app.php` (old) | 6,951 | `3F67F889…0656A6` |
| `app/worker/runtime_orchestrator.py` | 42,400 | `C2DBEA97…779FA13` |
| `ApplyMate-launch.ps1` | 8,120 | `FF1DCAD7…C2E1F55D` |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 | `EC445BF7…E3DB4` |
| `payload-manifest.json` (old) | 2,402,348 | `90744665…B5B031` |

All six backup hashes matched the installed sources.

---

## Step 2 — Copy repo sources (PASS)

Five payload files were copied from the repo/fresh build. The sixth item, `payload-manifest.json`, was **updated in place** in step 3 because the repo has no canonical copy of the installed 11,497-entry manifest; copying a build manifest would have replaced every entry.

| File | Old installed | New installed | Result |
|---|---|---|---|
| `RuntimeDataPaths.php` | 7,388 / `6099A2D8…` | 7,388 / `6099A2D8…` | MATCH |
| `bootstrap/app.php` | 6,951 / `3F67F889…` | **7,828 / `1F52FFA3…`** | MATCH |
| `runtime_orchestrator.py` | 42,400 / `C2DBEA97…` | 42,400 / `C2DBEA97…` | MATCH |
| `ApplyMate-launch.ps1` | 8,120 / `FF1DCAD7…` | 8,120 / `FF1DCAD7…` | MATCH |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 / `EC445BF7…` | 4,418,560 / `EC445BF7…` | MATCH |

Installed tree before/after this step: **11,751 files / 899,198,607 B → 11,751 / 899,199,484 B** (+877 B from `bootstrap/app.php` only).

Note: the tree already contained **11,751 files** before step 2, not the earlier 11,499 baseline; the extra files are pre-existing runtime artifacts from the earlier failed starts and were not created or modified by this patch.

---

## Step 3 — Manifest update (PASS)

Only the five approved entries were evaluated. Four already matched the installed bytes; only `bootstrap/app.php` changed.

| Manifest entry | Old | New |
|---|---|---|
| `app/backend/app/Support/RuntimeDataPaths.php` | 7,388 / `6099a2d8…` | unchanged |
| `app/backend/bootstrap/app.php` | 6,951 / `3f67f889…` | **7,828 / `1f52ffa3…`** |
| `app/worker/runtime_orchestrator.py` | 42,400 / `c2dbea97…` | unchanged |
| `ApplyMate-launch.ps1` | 8,120 / `ff1dcad7…` | unchanged |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 / `ec445bf7…` | unchanged |

- Changed file entries: **1** (`bootstrap/app.php`).
- Other entries: **11,496 unchanged**.
- `file_count`: **11,497** (unchanged).
- `aggregate_sha256`: `7272263fa2d710d7e65663e8044e834c1754ab3669a99742a01584683bad7fa0` → **`0db6a1b7eb2e9891c849e5ad9c65ab095db36bcadc45733d67f9cecf3dc5fc22`**.
- Manifest size: 2,402,348 B; SHA-256 **`00046AB4C3C00E6131AC2D56B7544408D0389E42123A109FEF9B0244D2892981`**.
- Aggregate recomputation from the existing entry order: **MATCH**.

---

## Step 4 — Startup (PASS as a launch)

- Launcher: installed `ApplyMate-launch.ps1`, `-NoShell`
- Launcher PID: **15936**
- Started: `2026-12-13T12:20:08+06:00`
- Exit code: **0** at `12:20:45`
- State progression:

| Time | runtime_manager | mariadb | laravel_api | python_worker | frontend |
|---|---|---|---|---|---|
| 12:20:13 | RUNNING | RUNNING | STARTING | WAITING | WAITING |
| 12:20:38 | RUNNING | RUNNING | RUNNING | STARTING | WAITING |
| 12:20:43 | RUNNING | RUNNING | RUNNING | RUNNING | RUNNING |

Final `startup-status.json`: 585 B, mtime `2026-12-13T12:20:39.4616006+06:00`, SHA `8AA5A09CA09B915CE40739788F80EFF9052F93E6EC1C90A86289BAE7DF06B9D7`.

| Component | State |
|---|---|
| runtime_manager | RUNNING |
| mariadb | RUNNING |
| laravel_api | RUNNING (false positive) |
| python_worker | RUNNING |
| frontend | RUNNING |

---

## Step 5 — Verification (OVERALL FAIL)

### 5.1 Laravel health — **FAIL**

- URL: `http://127.0.0.1:8080/api/v1/health`
- HTTP: **200**
- Content-Type: **`text/html; charset=UTF-8`**
- Body length: 18,266 B
- Body prefix:

```
<br /> <b>Fatal error</b>:  Uncaught Error: Call to undefined function Illuminate\Support\mb_split() in C:\...\app\backend\vendor\laravel\framework\src\Illuminate\Support\Str.php...
```

- `"status":"healthy"`: **absent**
- JSON parse: **failed**
- Required application/json + healthy JSON: **FAIL**

`/up` and other Laravel routes are expected to fail the same way.

### 5.2 Worker health — **PASS**

- URL: `http://127.0.0.1:8100/health`
- HTTP: **200**
- Content-Type: **`application/json`**
- Body length: 82 B
- Body prefix:

```
{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":28}
```

Parsed fields: `status=ok`, `worker=applymate-browser`, `version=1.1.0`.

### 5.3 Bootstrap cache — **PASS**

| File | Exists | Size |
|---|---|---|
| `packages.php` | **YES** | **960 B** |
| `services.php` | **YES** | **22,479 B** |

- Stale `pac*.tmp`: 4 files (plus the two real caches = 6 files total).
- Criterion “only pac*.tmp = FAIL” is satisfied: the real caches are present.

The previous malformed cache path is fixed.

### 5.4 `laravel.log` new portion — **FAIL**

| Metric | Value |
|---|---|
| Pre-launch size | 715,056 B |
| Post-startup size | 2,156,328 B |
| New bytes | **1,441,272** |
| New non-empty lines | **5,642** |
| New `.ERROR` lines | **126** |
| New `Fatal error` text | **0** |
| New `code: 123` / `error 123` | **0** |
| `mb_split` / `mbstring` hits | **140** |
| `undefined function` hits | **140** |

The criterion “no `.ERROR` or Fatal error” **fails** because of the 126 `.ERROR` lines. Every sampled error is the same Laravel bootstrap failure: `Call to undefined function Illuminate\Support\mb_split()`.

### 5.5 Service states — all RUNNING (Laravel false positive)

All five states are `RUNNING`; this does not override the failed Laravel JSON health check.

---

## Step 6 — Root cause of the remaining failure

- The packaged PHP runtime is at `...\runtime\php`.
- **No `php.ini` exists** under `runtime\php`; only `php.ini-production` and `php.ini-development` are present.
- `PHPRC` and `PHP_INI_SCAN_DIR` are unset; `C:\Windows\php.ini` does not exist.
- `ext\php_mbstring.dll` **exists** (1,632,768 B), but with no `php.ini` and no `-d extension=mbstring` / `-c` flag, the extension is not loaded.
- The launcher/orchestrator PHP command is `php.exe -d opcache.enable_cli=0 -S 127.0.0.1:8080 -t public server.php`; it does not enable `mbstring`.
- Laravel’s `Str` helpers call `mb_split()`, so every request fails at bootstrap.
- This PHP runtime configuration is **outside the six approved files**; it was not changed.

The approved path fixes did work:
- The malformed `APP_*_CACHE` path is gone.
- `packages.php` and `services.php` now exist.
- No error 123 / verbatim path / `rename(` failures in the new log portion.

---

## Current state (left untouched)

| PID | Process | Port |
|---|---|---|
| 4952 | ApplyMate RuntimeManager | — |
| 6036 | ApplyMate MariaDB | 3313 |
| 8288 | PHP (Laravel) | 8080 |
| 9044 | Python worker | 8100 |
| 9680 | XAMPP MySQL | 3306 |

- 3314 free.
- XAMPP MySQL PID **9680** / **3306**: untouched.
- No service was stopped; no rollback; no force kill.
- Git: HEAD `c4231ed`, porcelain **256**, staged **0**, no commit.
- Backups intact:
  - `C:\p16-backup-20261213-113306`: 161,303 files / 15,499,961,231 B.
  - `C:\p16-prepatch-20261213-121907`: 6 files / 6,885,767 B.
- Installed hashes: the five approved files + manifest match the values above.
- Secrets/tokens/passwords: not displayed or modified.
- App-generated changes: `startup-status.json` (585 B, SHA `8AA5A09C…`) and `laravel.log` growth only.

---

## Required decision

The six-file patch is applied and its path/cache portion is verified, but startup is still **FAIL** because `mbstring` is not enabled in the packaged PHP runtime.

Options:

1. **Approve a PHP runtime configuration fix** — create/install a `php.ini` enabling `extension=mbstring` (or add `-d extension=mbstring` to the PHP launch path), then re-run startup verification. This is outside the six-file scope.
2. **Approve restore from `C:\p16-prepatch-20261213-121907` or the full backup** (explicit approval required; no automatic rollback).
3. Decide separately whether to stop the current broken instance via supported stop (no force kill).
