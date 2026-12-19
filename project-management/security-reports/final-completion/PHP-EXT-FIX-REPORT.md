# PHP Extension Fix - Final Report

- Date: 2026-12-13 (local, UTC+06:00)
- Repo: `C:\xampp\htdocs\Laravel\ApplyMate`
- Installed root: `C:\p16\localappdata9\Programs\ApplyMate`
- Note: `C:\p16` is a junction to `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt16-Installer`; all installed-path operations resolved through that junction.
- Verdict: **PASS** - PHP extension helper deployed, manifest verified, launcher readiness PASS, all five services RUNNING at verification time.
- Post-verification: the launcher was later confirmed to exit 0; a separate launcher session started and stopped the services at 15:44:55-15:45:41 (see "Post-Verification State"). This task did not issue that stop.

## Summary

| Step | Result | Evidence |
|---|---|---|
| 1. Determine Laravel extension list | PASS | 17 Composer `ext-*` requirements; 14 built-in, 4 external DLLs needed |
| 2. Add helper and use it in both PHP invocations | PASS | `php_extension_args()`; migrate and server commands updated |
| 3. Add tests and run worker suite | PASS | Targeted 40/40 OK; full suite 95/95 OK; exit 0 |
| 4. Verify PHP and each extension load | PASS (note) | Repo has no `runtime/`; byte-identical build staging runtime used; all four load |
| 5. Record old SHA and create backup | PASS | Backup `C:\p16-prepatch-orch2-20261213-134346` |
| 6. Copy repo orchestrator and match SHA | PASS | 43,357 B / `5157E824...` before and after copy |
| 7. Update only orchestrator manifest entry + aggregate | PASS | Full manifest verify PASS; 11,551 entries; 0 mismatches |
| 8. Run launcher with `-NoShell` | PASS | Direct exit code **0**; services healthy |
| 9. Readiness verification | PASS | Health 200/JSON, cache files present, no new log errors, all services RUNNING |
| 10. FAIL handling | N/A | No FAIL occurred |
| 11. Leave processes running | PASS (at verification) | Left running at 14:05; later stopped by a separate launcher session, not this task |

## Preconditions

| Check | Result |
|---|---|
| HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| Porcelain | 258 |
| Staged | 0 |
| PID 4952, 6036, 8288, 9044, 10556 | all absent |
| Ports 3313, 3314, 8080, 8100 | all free |
| Port 3306 / XAMPP mysqld | free / none |
| Installed orchestrator before change | 43,002 B / `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |

All preconditions matched. No work was started before this check.

## Step 1 - Extension List

`backend/composer.json` has no direct `ext-*` entries. `backend/composer.lock` requires 17 distinct extensions:

| Composer extension | Source | Packaged as |
|---|---|---|
| ctype, dom, filter, hash, iconv, json, libxml, pcre, phar, session, tokenizer, xml, xmlwriter, zlib | Composer packages | built into `php.exe` |
| fileinfo | flysystem-local | `php_fileinfo.dll` |
| mbstring | 15 packages (including dompdf) | `php_mbstring.dll` |
| openssl | laravel/framework | `php_openssl.dll` |
| pdo_mysql | Laravel MySQL connection (not declared in Composer) | `php_pdo_mysql.dll` |

Built-in modules observed with `php.exe -n -m`:

`bcmath, calendar, Core, ctype, date, dom, filter, hash, iconv, json, libxml, mysqlnd, pcre, PDO, Phar, random, readline, Reflection, session, SimpleXML, SPL, standard, tokenizer, xml, xmlreader, xmlwriter, zlib`

External DLLs required: **fileinfo, mbstring, openssl, pdo_mysql**.

Rationale: the 14 Composer DLL-less extensions are already compiled in; the three Composer DLL extensions are fileinfo, mbstring, openssl; pdo_mysql is required for Laravel's `mysql` connection even though Composer does not declare it. No `ext-curl`, `ext-zip`, `ext-gd`, `ext-intl`, or `ext-sodium` requirement exists.

## Step 2 - Orchestrator Change

Repo file: `worker/runtime_orchestrator.py`

Helper (repo lines 45-58):

```python
# Composer's ext-* requirements are mostly compiled into the packaged PHP.
# These DLLs are shipped in runtime/php/ext and must be enabled explicitly.
# pdo_mysql is a runtime requirement for Laravel's MySQL connection even
# though it is not declared as a Composer package requirement.
PHP_EXTERNAL_EXTENSIONS = ("fileinfo", "mbstring", "openssl", "pdo_mysql")


def php_extension_args(php_path: Path) -> list[str]:
    """Return -d flags for the packaged PHP extension DLLs Laravel needs."""
    extension_dir = php_path.parent / "ext"
    args = ["-d", f"extension_dir={extension_dir}"]
    for name in PHP_EXTERNAL_EXTENSIONS:
        args.extend(["-d", f"extension={name}"])
    return args
```

Both PHP invocations now use the helper:

- Migration: repo lines 711-715 - `*php_extension_args(paths["php"])` before `artisan migrate`.
- Laravel server: repo lines 771-774 - `*php_extension_args(paths["php"])` before `-S 127.0.0.1:<port>`.

The previous explicit `-d extension=mbstring` lines are gone. The helper supplies `extension_dir` and all four extensions for both commands. No other orchestrator behavior changed.

## Step 3 - Tests

New/updated tests in `worker/tests/test_runtime_orchestrator.py`:

- `PhpExtensionArgsTests.test_helper_returns_extension_dir_and_required_dlls` (line 254)
- `LaravelLaunchTests.test_launch_enables_required_php_extensions` (line 276)
- `LaravelMigrationTests.test_migration_enables_required_php_extensions` (line 304)

The launch and migration tests assert every `PHP_EXTERNAL_EXTENSIONS` entry appears before `-S` / `artisan`, and that `extension_dir` points to `<php>\ext`.

Results:

| Command | Result |
|---|---|
| `python -m py_compile runtime_orchestrator.py tests/test_runtime_orchestrator.py` | exit 0 |
| `python -m unittest discover -s tests -p test_runtime_orchestrator.py -v` | 40 tests, OK |
| `python -m unittest discover -s tests` | **95 tests, OK, exit 0** (1.316 s) |

## Step 4 - PHP Runtime and Extension Load

The repo has no `runtime/`, `runtime/php`, or `runtime/php/php.exe`. The build staging payload at `C:\p16\staging-0.1.0-r2\runtime\php` was used. This is a separate tree from the installed runtime; no installed runtime binary was executed.

Identity:

| File | Bytes | SHA-256 (staging = installed) |
|---|---:|---|
| php.exe | 183,296 | `C650FDFD3D4CCE65B9A0985B799449AE4843A3F1B951510063B10BA7B5B8B69A` |
| php_fileinfo.dll | 8,621,056 | `02249A5E311DDF609C29F9803365C2562E5305AEE54F4CCCA12337007136B6D3` |
| php_mbstring.dll | 1,632,768 | `4358A8DF3283C07D672CA2C56C2B29635FBC714FF3FFF4038FD36162B69B1897` |
| php_openssl.dll | 162,304 | `EB207E69DD17B647B085CE5ACABDE55B4B54F1EEF07A31608D2CC26089B4A687` |
| php_pdo_mysql.dll | 36,864 | `2E6C899E2ABBE9F769F64BD962DA61F40F062009C18AFA7AF0D9F36404A29E0A` |

Load test with `-n` (no php.ini):

`php.exe -n -d extension_dir=<staging>\ext -d extension=fileinfo -d extension=mbstring -d extension=openssl -d extension=pdo_mysql check_ext.php`

Output:

```text
fileinfo=1
mbstring=1
openssl=1
pdo_mysql=1
PDO=1
```

Exit code 0. All required DLLs exist and load. No extension was missing.

## Step 5 - Backup

Backup directory: `C:\p16-prepatch-orch2-20261213-134346`

| File | Bytes | SHA-256 |
|---|---:|---|
| `app\worker\runtime_orchestrator.py` | 43,002 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` |
| `payload-manifest.json` | 2,412,876 | `FCAECCB7A6609B0AB572E5B9FAFC42E319F803BD10DCD8B6D9B9D6804FCD8CCB` |
| `BACKUP-META.json` | 412 | `09BB4768503F5A5E9EC69CDDC1DBC99A74F621F3CCE7FD1CCABFAEC941CEFD5C` |
| `BACKUP-SHA256.tsv` | 222 | `ABB5289DE559046C36D06D4A5831BA4ED7767F5D4AFAA55AAC57E5120275B892` |

Backup verify PASS.

## Step 6 - Installed Copy

| Item | Before | After |
|---|---:|---:|
| Bytes | 43,002 | 43,357 |
| SHA-256 | `C0EA937858DE65F321BEB05F616338CE954FEF4070CB48B137F48B8A227A7860` | `5157E824E68E636F83FA6282A34A013096B5D0EF9FB2452BB12B902DC6A66FA4` |

Repo and installed copies after copy: both 43,357 B / `5157E824E68E636F83FA6282A34A013096B5D0EF9FB2452BB12B902DC6A66FA4`. Post-copy SHA match PASS. No other installed file was copied.

## Step 7 - Manifest Update

Only the `app/worker/runtime_orchestrator.py` entry and `aggregate_sha256` were updated.

| Manifest field | Before | After |
|---|---|---|
| Orchestrator size | 43,002 | 43,357 |
| Orchestrator SHA-256 | `C0EA9378...A227A7860` | `5157E824...C6A66FA4` |
| Entries / file_count | 11,551 | 11,551 |
| Aggregate SHA-256 | `41ea81a90b60e84320e4352e789e2919b8cb6981a9049a6595877a7c3a5ca970` | `b32437ed993a4409211eb01380840ccbab4c5a55de04aafdd726e3d6bdf11d40` |
| Manifest bytes | 2,412,876 | 2,412,876 |
| Manifest SHA-256 | `FCAECCB7A6609B0AB572E5B9FAFC42E319F803BD10DCD8B6D9B9D6804FCD8CCB` | `3BC7D8EF734236D278DB73BBA36372F541D3BF1361076D5F5654ED28875A6E46` |

Full manifest verify:

- Entries: 11,551
- Missing: 0
- Size mismatch: 0
- Hash mismatch: 0
- Aggregate match: true
- Sorted: true
- Unique paths: true
- Total bytes: 892,786,113 (before 892,785,758; +355 = orchestrator growth)
- Temp manifest file: absent

Manifest full verify **PASS**.

## Step 8 - Launcher Run

Command: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\p16\localappdata9\Programs\ApplyMate\ApplyMate-launch.ps1 -NoShell`

- Launch start: `2026-12-13T13:44:53.5830200+06:00`
- Service processes created: 13:44:54 - 13:44:59
- Status written: 13:45:01

Exit code: **0** (directly captured).

The harness wrapper used `Start-Process -Wait`, so it waited for the launcher and its service descendants. It completed after those descendants exited:

- `LAUNCH_EXIT_CODE=0`
- `LAUNCH_END=2026-12-13T15:44:36.2184115+06:00`
- `LAUNCH_DURATION_SECONDS=7182.6`
- stdout/stderr: 0 bytes

The launcher and orchestrator had exited earlier; no failure dialog appeared. The orchestrator `start()` returns 0 only after all components start (line 887), and the launcher `-NoShell` path executes `exit 0`.

## Step 9 - Readiness Verification

### Health

| URL | Status | Content-Type | Bytes | Body |
|---|---:|---|---:|---|
| `http://127.0.0.1:8080/api/v1/health` | 200 | `application/json` | 111 | `{"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy","timestamp":"2026-12-13T07:57:49+00:00"}` |
| `http://127.0.0.1:8100/health` | 200 | `application/json` | 83 | `{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":768}` |

The Laravel body contains `"status":"healthy"`. Both health checks PASS.

### Bootstrap cache

The install tree has no `app\backend\bootstrap\cache`; this is intentional. The orchestrator redirects Laravel's caches to the user-data root (`bootstrap_cache = user_data_root / "bootstrap" / "cache"`, with `APP_CONFIG_CACHE`, `APP_SERVICES_CACHE`, and `APP_PACKAGES_CACHE` set there). Files at the configured path:

| File | Bytes | SHA-256 |
|---|---:|---|
| `%APPDATA%\ApplyMate\bootstrap\cache\packages.php` | 960 | `6BE383DED9635DCEBB5E3717B514F85340D2EE856F6ECE2094B61938536F0DA5` |
| `%APPDATA%\ApplyMate\bootstrap\cache\services.php` | 22,479 | `E0E9E64FC74452D4342AC51BE36027EA810ECECE9EDD22B086B49337A712F373` |

Both start with `<?php return array (` and are valid non-empty PHP arrays. They were generated at 12:20:24 / 12:20:26 and reused by this successful boot. PASS at the configured bootstrap-cache path.

### Laravel log

- Baseline before launch: 30,055 lines, 8,227,590 B, mtime `2026-12-13T13:22:30`.
- After launch: file unchanged; delta = **0 lines**.
- New occurrences: `.ERROR` = 0, `could not find driver` = 0, `Fatal error` = 0, `mb_split` = 0, `Rate limiter` = 0, `.WARNING` = 0.

The previous 240 `could not find driver` errors do not recur. The successful boot produced no new error lines. PASS.

### Startup status

`%APPDATA%\ApplyMate\runtime-state\startup-status.json` (`updated_at` 1797147901; SHA-256 `9936E3962BF00EF630402BD01A7847EDBC3AB754358286E17FC5D32F73D17DF6`):

| Service | State |
|---|---|
| runtime_manager | RUNNING |
| mariadb | RUNNING |
| laravel_api | RUNNING |
| python_worker | RUNNING |
| frontend | RUNNING |

All five services RUNNING. PASS.

## Step 10 - FAIL Handling

No startup FAIL occurred. No rollback, stop, or force operation was performed.

## Step 11 - Processes at Verification Time

| Component | PID | Port |
|---|---:|---:|
| ApplyMate.RuntimeManager.exe | 16332 | control pipe |
| MariaDB (ApplyMate) | 6188 | 3313 |
| Laravel (PHP) | 16336 | 8080 |
| Python worker | 6836 | 8100 |
| Frontend | served by Laravel | 8080 |

Port 3314 free; port 3306 free. Original PIDs 4952/6036/8288/9044/10556 remain absent. XAMPP mysqld was not started or touched; the listening `mysqld` is the ApplyMate instance using `%APPDATA%\ApplyMate\mariadb\my.ini`.

The services were not stopped by this task at verification time. The capture wrapper later completed at 15:44:36 with exit code 0.

After verification, a separate launcher session started at ~15:44:55 and ran its stop path at 15:45:41 (`launcher.log`: `{"stopped": ["worker", "php", "mariadb", "helper"], "failed": []}`). At 15:46 the state was all `WAITING`, ports 3313/3314/8080/8100/3306 free, and no ApplyMate processes. That stop was not issued by this task; see "Post-Verification State".

## Post-Verification State

| Time (UTC+06:00) | Event |
|---|---|
| 13:45:01 | All five services RUNNING; status verified |
| 13:57-14:05 | Health 200; log delta 0; bootstrap cache verified |
| 15:44:36 | `-NoShell` capture wrapper completed; direct exit code 0 |
| 15:44:55-15:44:58 | A separate launcher session started new MariaDB/PHP; status `STARTING`/`WAITING` |
| 15:45:41 | That session ran stop; all services `WAITING`; ports free |
| 15:46 | No ApplyMate processes; current state stopped |

The 15:45:41 stop was not performed by this task. No rollback, force, or stop command was issued by this task. The PASS evidence above is a snapshot from 13:45-14:05. A new explicitly approved launcher run is required to restore the running state.

## Git State

- HEAD: `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`
- Porcelain: 258
- Staged: 0
- Modified tracked files include `worker/runtime_orchestrator.py` and `worker/tests/test_runtime_orchestrator.py` (already part of the baseline dirty worktree; their content changed).
- `project-management/` remains untracked and contains this report.
- No `git add`, `commit`, `push`, `stash`, or `checkout` was run.

## Safety

- No force kill, `taskkill /F`, or `Stop-Process -Force`.
- No XAMPP mysqld stop/restart; port 3306 stayed free; no XAMPP process touched.
- No manual deletion or editing of real `%APPDATA%\ApplyMate` data, database, DPAPI secret, token, or `.env`.
- No secret, token, password, or `.env` content was displayed.
- No installed file was deleted; only the approved orchestrator copy and its manifest entry changed.
- No rollback.
- The 15:45:41 service stop came from a separate launcher session, not this task.
- No backup was deleted or modified. Backups remain:
  - `C:\p16-backup-20261213-113306`
  - `C:\p16-prepatch-20261213-121907`
  - `C:\p16-prepatch-orch-20261213-124603`
  - `C:\p16-presync-20261213-131829`
  - `C:\p16-prepatch-orch2-20261213-134346`

## Residual Observations

1. `%APPDATA%\ApplyMate\runtime-state\helper.log` showed `pipe_connect_failed` and `app_key_pipe_connect_failed` warnings during the verified run (50 pipe warnings and 24 app-key warnings in the last 50 lines at 13:57). Later entries from the separate 15:44 session include `response_write_failed`/`request_rejected` (`MALFORMED_REQUEST`). They are not in `laravel.log`, did not affect the verified health endpoints, and are outside this task's success gate. Follow-up is recommended.
2. The user-data bootstrap cache still contains old `pac*.tmp` files from earlier runs; they were not touched.
3. The install-tree `bootstrap/cache` directory remains absent by design; the configured cache is the user-data path above.
4. Current state (15:46): all services `WAITING`; ports 3313/3314/8080/8100/3306 free; no ApplyMate processes. The external stop at 15:45:41 is not part of this task's actions.

## Artifacts

- Report: `project-management/security-reports/final-completion/PHP-EXT-FIX-REPORT.md` (untracked)
- Backup: `C:\p16-prepatch-orch2-20261213-134346`
- Repo orchestrator: 43,357 B / `5157E824E68E636F83FA6282A34A013096B5D0EF9FB2452BB12B902DC6A66FA4`
- Installed orchestrator: 43,357 B / `5157E824E68E636F83FA6282A34A013096B5D0EF9FB2452BB12B902DC6A66FA4`
- Manifest: 2,412,876 B / `3BC7D8EF734236D278DB73BBA36372F541D3BF1361076D5F5654ED28875A6E46`
- Manifest aggregate: `b32437ed993a4409211eb01380840ccbab4c5a55de04aafdd726e3d6bdf11d40`
- Launcher: direct exit 0; duration 7,182.6 s; ended `2026-12-13T15:44:36+06:00`
- Current post-verification state: all services `WAITING`; ports 3313/3314/8080/8100/3306 free
