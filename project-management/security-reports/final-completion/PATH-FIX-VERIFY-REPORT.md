# Path-Fix Verification Report — RUNNING status, FAILED Laravel health

**Date:** 2026-12-13
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Installed target:** `C:\p16\localappdata9\Programs\ApplyMate`
**Scope:** Startup verification only. No file replacement, no rollback, no force termination, no service stop.

## Verdict

**Startup is NOT genuinely successful.** All five components report `RUNNING` and the launcher exited `0`, but the Laravel API on **8080** returns a PHP **fatal error page** (HTTP 200, `text/html`), not the JSON health response. The `RUNNING` status is a false positive caused by the orchestrator readiness check accepting any 2xx response.

The failure is the same class of Windows path bug, moved one layer: the updated `RuntimeDataPaths.php` sets drive-qualified `APP_*_CACHE` values, but the installed `bootstrap/app.php` is the old version and does not register the drive prefix. Laravel 12 then prepends the base path to the absolute path, producing an invalid cache directory.

Per instruction, the verification was stopped. No rollback, no force kill, no file was replaced, no service was stopped.

---

## 1. Preconditions (all PASS)

| Check | Observed |
|---|---|
| git HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| porcelain / staged | **256** / **0** |
| PID 8436 | absent |
| PID 7188 | `svchost.exe` (Windows PID reuse, not ApplyMate) |
| ApplyMate processes | none before launch |
| Ports 3313 / 3314 / 8080 / 8100 | free |
| XAMPP MySQL | **PID 6356**, port **3306** LISTEN |
| `RuntimeDataPaths.php` | 7,388 B, `6099A2D8…CB364C` |
| `runtime_orchestrator.py` | 42,400 B, `C2DBEA97…779FA13` |
| `ApplyMate-launch.ps1` | 8,120 B, `FF1DCAD7…C2E1F55D` |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 B, `EC445BF7…E3DB4` |
| Backup `C:\p16-backup-20261213-113306` | exists, 161,303 files / 15,499,961,231 B |

XAMPP MySQL was already running and was not started, stopped, or restarted by this task.

---

## 2. Startup attempt

- Launcher: installed `C:\p16\localappdata9\Programs\ApplyMate\ApplyMate-launch.ps1`
- Mode: `-NoShell` (launcher’s test-only switch; starts services without opening the desktop shell)
- Launcher PID: **3084**
- Started: `2026-12-13T11:50:55+06:00`
- Launcher exit code: **0**
- Launcher exited: `2026-12-13T11:51:27+06:00`

State progression from `startup-status.json`:

| Time | runtime_manager | mariadb | laravel_api | python_worker | frontend |
|---|---|---|---|---|---|
| 11:51:00 | RUNNING | RUNNING | STARTING | WAITING | WAITING |
| 11:51:15 | RUNNING | RUNNING | RUNNING | STARTING | WAITING |
| 11:51:25 | RUNNING | RUNNING | RUNNING | RUNNING | RUNNING |

Final status file: 585 B, mtime `2026-12-13T11:51:22.1873077+06:00`, SHA-256 `DB46A4948142983605EAFCFB97602F6E36916DCFB20874AE0761B4B078A69CF6`.

| Component | State | Message |
|---|---|---|
| runtime_manager | RUNNING | control pipe ready |
| mariadb | RUNNING | 10.11.20-MariaDB on 127.0.0.1:3313 |
| laravel_api | RUNNING | healthy on 127.0.0.1:8080 |
| python_worker | RUNNING | healthy on 127.0.0.1:8100 |
| frontend | RUNNING | http://127.0.0.1:8080/ |

`laravel_api=RUNNING` is not trustworthy: the orchestrator’s readiness probe only checks for HTTP 2xx, and the fatal error page is served with **200**.

---

## 3. Health checks

| Probe | HTTP | Content-Type | Body | Result |
|---|---|---|---|---|
| Laravel `http://127.0.0.1:8080/api/v1/health` | **200** | `text/html; charset=UTF-8` | 25,170 B | **FAIL — PHP fatal error page, JSON expected** |
| Laravel `http://127.0.0.1:8080/up` | **200** | `text/html; charset=UTF-8` | 23,114 B | **FAIL — same fatal error page** |
| Worker `http://127.0.0.1:8100/health` | **200** | `application/json` | 83 B | **PASS** — `status=ok`, `worker=applymate-browser`, `version=1.1.0` |

Laravel response prefix (sanitized):

```
<b>Fatal error</b>: Uncaught ReflectionException: Class "view" does not exist
in ...\vendor\laravel\framework\src\Illuminate\Container\Container.php:1122
```

This is not the `HealthController` JSON response. It exposes a local stack trace and must not be treated as a healthy API.

---

## 4. `laravel.log` analysis

| | |
|---|---|
| Pre-launch size | 17,926 B |
| Post-startup size | 429,806 B |
| New bytes | 411,880 B |
| New non-empty lines | 1,640 |
| New `.ERROR` lines | **45** |
| Package-manifest / cache-directory errors | **15** |
| `Target class [view] does not exist` errors | **45** |
| `code: 123` / `error 123` | **0** |
| Verbatim path `\\?\` | **0** |
| `rename(` failures | **0** |

The last 50 lines contain **0** `.ERROR` prefixes; they are the tail of a fatal-error stack trace (1 `[stacktrace]`, 44 `#N` frames). The errors themselves are in the new portion, timestamped `2026-12-13 05:51:12`–`05:51:13` (log clock; local 11:51).

Representative malformed path:

```
C:\...\app\backend\C:\Users\Admin\AppData\Roaming\ApplyMate\bootstrap\cache
```

`%APPDATA%\ApplyMate\bootstrap\cache` still contains only `pac*.tmp` files; no `packages.php` or `services.php` was produced.

The previous **error 123 / verbatim-path** failure is gone, but a new absolute-cache path failure replaced it.

---

## 5. Root cause

1. The updated `RuntimeDataPaths.php` (7,388 B) sets absolute Windows cache paths:
   `APP_CONFIG_CACHE`, `APP_SERVICES_CACHE`, `APP_PACKAGES_CACHE`, `APP_ROUTES_CACHE`, `APP_EVENTS_CACHE` → `%APPDATA%\ApplyMate\bootstrap\cache\*.php`.
2. Laravel 12’s `Application::normalizeCachePath()` treats a value as absolute only when it starts with `/` or `\` (`$absoluteCachePathPrefixes = ['/', '\\']`). A drive path such as `C:\...` is not recognized. It therefore calls `basePath($env)`, producing:
   `...\app\backend\C:\Users\...\bootstrap\cache`.
3. `Illuminate\Foundation\PackageManifest::write()` and `ProviderRepository::writeManifest()` reject the non-existent directory (`directory must be present and writable`). The `view` service provider is never available, producing `ReflectionException: Class "view" does not exist`.
4. The installed `bootstrap/app.php` (6,951 B, SHA `3F67F889…`) is the old version and does **not** register the drive prefix. The repo version (7,828 B, SHA `1F52FFA3…`) contains the required registration at lines 165–175:
   ```php
   foreach (['APP_CONFIG_CACHE', 'APP_SERVICES_CACHE', 'APP_PACKAGES_CACHE', 'APP_ROUTES_CACHE', 'APP_EVENTS_CACHE'] as $cacheKey) {
       $cacheValue = $_SERVER[$cacheKey] ?? $_ENV[$cacheKey] ?? getenv($cacheKey);
       if (is_string($cacheValue) && preg_match('/^[A-Za-z]:\\\\/', $cacheValue) === 1) {
           $app->addAbsoluteCachePathPrefix(substr($cacheValue, 0, 3));
       }
   }
   ```
5. `bootstrap/app.php` was **not** in the approved four-file update, so the path fix remains incomplete.

---

## 6. Current running state (left untouched)

| PID | Process | Created |
|---|---|---|
| 7672 | `ApplyMate.RuntimeManager.exe` | 11:50:57 |
| 8256 | `mysqld.exe` (ApplyMate, 3313) | 11:50:58 |
| 868 | `php.exe` (Laravel, 8080) | 11:51:01 |
| 10544 | `python.exe` (worker, 8100) | 11:51:14 |
| 6356 | `mysqld.exe` (XAMPP, 3306) | 11:48:59 |

- Ports: **3313** (8256), **8080** (868), **8100** (10544), **3306** (6356). 3314 free.
- XAMPP MySQL PID **6356** / port **3306**: untouched, still running.
- No service was stopped; no force kill; no rollback.
- Installed file hashes are unchanged from the approved update (including the old `bootstrap/app.php`, 6,951 B / `3F67F889…`).
- Git: HEAD `c4231ed`, porcelain **256**, staged **0**, no commit.
- Backup `C:\p16-backup-20261213-113306`: 161,303 files / 15,499,961,231 B, intact.
- Secrets/tokens/passwords: not displayed or modified.
- App-generated changes during verification: `startup-status.json` (585 B, SHA `DB46A494…`) and `laravel.log` growth. No manual edit.

---

## 7. Required decision

The four-file path fix is incomplete. Choose one:

1. **Approve updating installed `app/backend/bootstrap/app.php` to the repo version** (7,828 B, SHA `1F52FFA38410070ED50460B8AA64B57542BBD8DE45A7A5C65B6E471EB90D65B6`) and adding it to `payload-manifest.json`, then re-run the startup verification. This is the missing piece that registers the Windows drive prefix.
2. **Approve restore from backup** (explicit approval required; no automatic rollback).
3. Decide separately how to stop the current broken instance (supported orchestrator stop or manual), since no stop was authorized in this task.

No further action will be taken without approval.
