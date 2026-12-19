# Stage 3C-5X — Full Runtime Integration Testing

**Date:** 2026-11-21
**Decision:** **FAIL — BLOCKED BEFORE SERVICE LAUNCH**
**Reason:** the isolated environment is not runnable. Its runtime configuration files, MariaDB data directory/accounts, installed Python dependencies and Laravel runtime configuration are absent, and creating them is outside this stage's authorization.

No MariaDB, Laravel, Worker, PHP request, browser or Runtime Manager `serve` process was launched. No test was executed. No file was created or modified except this report.

---

## 1. Preflight result

### 1.1 Checks that passed

| Check | Evidence | Result |
|---|---|---|
| Runtime Manager identity | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` | SHA-256 `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` — exact 3C-5W-R1 build |
| APP_KEY record | `runtime-state\secrets\app_key.v1.bin` | Present, 469 bytes; helper `provision-status` → `app_key=present` |
| Rotation state | `provision-status` | `previous_app_key=missing`, `app_key_rotation=stable` |
| Install ID | `runtime-state\install.id`, 28 bytes | SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` — unchanged |
| Four DPAPI credentials | `provision-status` | `worker_token=present db_probe=present runtime_control=present db_shutdown=present` |
| Laravel `.env` | `install\app\backend\.env` | Absent (no plaintext secret file) |
| Laravel config cache | `install\app\backend\bootstrap\cache\config.php` | Absent |
| MariaDB payload | `install\runtime\mariadb\bin\mysqld.exe` and 10.11.20 tree | Present |
| PHP payload | `install\runtime\php\php.exe`, `ext\`, DLLs | Present |
| Python payload | `install\runtime\python\python.exe`, `python312.zip`, stdlib | Present |
| Worker payload | `install\app\worker\{main.py,launcher.py,protected_token.py,requirements.txt}` | Present |
| Laravel backend payload | `install\app\backend` with `artisan`, `vendor\autoload.php`, 3C-5V provider/client files | Present |
| Isolated identity record | `runtime-state\mariadb-identity.json` | Non-secret; install root, user-data root and `config_path` all inside isolated root; port `3307`; identity `10.11.20-MariaDB` |
| ApplyMate processes | `Get-Process '*applymate*'` | 0 |
| Helper log | `runtime-state\helper.log` | 0 bytes — helper never launched |
| Six pending development queue jobs | No database connection made | Out of scope, untouched, not inspected |

`provision-status` output (secret-free):

```text
worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```

### 1.2 Checks that failed

| # | Missing prerequisite | Exact path / evidence | Why it blocks |
|---|---|---|---|
| 1 | MariaDB defaults file | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` — **absent** (directory empty) | `service_spec.rs:265` launches `mysqld --defaults-file=<path>`; a template exists at `templates\my.ini.template` but was never materialized |
| 2 | MariaDB data directory | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database` is empty; `...\database\mysql` and `...\mariadb\data` absent | `mysqld` cannot start without an initialized data directory; 3C-5O explicitly recorded "data directory not initialized" |
| 3 | MariaDB accounts | No probe (`USAGE`-only) or shutdown (`SHUTDOWN`-only) account exists in an isolated instance | DB readiness probe and SQL `SHUTDOWN` require accounts; the DPAPI records hold passwords for accounts that were never created (3C-5Q §1, §7) |
| 4 | PHP configuration | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\php\php.ini` — **absent** (directory empty) | `service_spec.rs` launches `php -c <php.ini> artisan serve …`; template at `templates\php.ini.template` was never materialized |
| 5 | Python dependencies | `install\runtime\python\Lib\site-packages` is empty; `fastapi`, `uvicorn`, `playwright` directories absent | Worker `launcher.py`/`main.py` cannot import its pinned dependencies; 3C-5O §6.3 recorded wheels downloaded but not installed |
| 6 | Laravel runtime configuration | `install\app\backend\.env` absent; `config\database.php` defaults to `sqlite` / `DB_PORT=3306` / `DB_DATABASE=laravel` / `root` with empty password | Laravel would not connect to the isolated instance on port `3307`. Creating or modifying `.env` is explicitly prohibited by this stage |
| 7 | Lifecycle IPC client | `runtime-manager\src\control_client.rs` is a library module, not a standalone executable; no approved client binary or script exists for the real helper | `preflight`/`start`/`stop` are APPLYRM2 IPC commands; no authorized tool exists to drive them against the isolated instance. Creating one would be build/source work outside this stage |

### 1.3 Port ownership (read-only)

`Get-NetTCPConnection -State Listen` over the allocator ranges (MariaDB 3307–3317, Laravel 8080–8090, Worker 8100–8110) found one listener:

| Port | Address | PID | Owner | Disposition |
|---|---|---|---|---|
| 8090 | `0.0.0.0` | 13028 | `C:\Users\Admin\AppData\Local\Wondershare\Wondershare NativePush\WsToastNotification.exe` (started 2026-11-21 09:05:33) | Unrelated application; not touched. Other ports free |

This is noted for completeness; it is not the reason for the stop. No process was terminated.

### 1.4 Preflight verdict

**FAIL.** Per the stage instruction ("If any preflight fails, stop before starting services"), the run stopped here. No `serve`, `preflight`, `start`, `stop`, database, worker or browser operation was attempted.

---

## 2. Runtime Manager identity and hash

| Item | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 | `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` |
| Expected (3C-5W-R1) | same |
| Backup retained | `ApplyMate.RuntimeManager.exe.3C-5P-b3ba97e5.bak` |

---

## 3. APP_KEY retrieval channel — end-to-end result

**NOT TESTED.** The record is present, `stable`, DPAPI-valid and install-bound at the file/status level (§1.1), and the helper binary contains the `app_key` command, the `RuntimeManager.AppKey.<install_id>` pipe prefix and the challenge constants. However, end-to-end verification requires:

- the helper `serve` to be running;
- an APPLYRM2 client to send the zero-token `app_key` request and answer the connection challenge;
- Laravel to boot and have the installed provider resolve the key through `PipeRuntimeAppKeyClient`.

The helper was not started and no client exists (§1.2 item 7), so no connection challenge, SID validation or provider integration was exercised. **No claim of end-to-end success is made.**

---

## 4. MariaDB results

| Step | Result |
|---|---|
| Payload presence | PASS — 10.11.20 tree at `install\runtime\mariadb` |
| Data directory initialization | **NOT DONE** — absent |
| Probe / shutdown accounts | **NOT DONE** — absent |
| Defaults file `my.ini` | **NOT DONE** — absent |
| Startup | Not attempted |
| Health probe | Not attempted |
| Laravel/DB connection | Not attempted |
| SQL shutdown | Not attempted |

---

## 5. Laravel results

| Step | Result |
|---|---|
| Payload presence | PASS — backend + 3C-5V APP_KEY files present |
| `.env` / runtime config | **Absent**; generation prohibited |
| APP_KEY provisioning state | PASS at record level (3C-5W-R1) |
| Startup | Not attempted |
| Health endpoint | Not attempted |
| SPA/API authentication, Sanctum, CSRF | Not attempted |
| Graceful drain / self-exit | Not attempted |

---

## 6. Worker results

| Step | Result |
|---|---|
| Payload presence | PASS — four canonical files |
| Dependencies installed | **NOT DONE** — `site-packages` empty |
| Startup | Not attempted |
| Health / readiness | Not attempted |
| Authenticated control | Not attempted |
| Smoke `/tasks` task | Not attempted |
| Drain / exit | Not attempted |

---

## 7. Start/Stop guard and process ownership

Not tested. No lifecycle action was performed, so no child process was launched, assigned to a Job Object, tracked, drained or signalled. The 0-process state was preserved.

---

## 8. Recovery and failure handling

None of the Part E scenarios was executed. All were contingent on a running runtime. No fault injection, duplicate helper, identity fixture or crash test was attempted.

---

## 9. Test counts and actual failures

| Category | Count |
|---|---|
| Integration tests executed | **0** |
| Services launched | **0** |
| IPC requests sent | **0** |
| Preflight failures found by file inspection | 7 (§1.2) |
| Actual runtime test failures | 0 — no test ran |
| Security incidents / secret exposure | 0 |

The read-only `provision-status` command was executed twice in this stage (exit 0 both times); all other commands were inspection only.

---

## 10. Final process and service state

| Item | State |
|---|---|
| MariaDB | Not running; not initialized |
| Laravel | Not running |
| Worker | Not running |
| Runtime Manager `serve` | Not running |
| `*applymate*` processes | 0 |
| `helper.log` | 0 bytes |
| `app_key.v1.bin` | Present, unchanged (469 bytes, 2026-11-21 10:02:55) |
| `app_previous_key.v1.bin` | Absent |
| `.env` / config cache | Absent |
| Isolated data / state files | Unchanged from pre-stage |
| Original development environment, XAMPP, six pending jobs | Untouched; no DB connection made |

---

## 11. Remaining limitations and required approvals

To make Stage 3C-5X executable, the owner must explicitly approve each missing preparation step (all were previously recorded as requiring separate approval in 3C-5M §8 and 3C-5O §8):

1. Generate the non-secret runtime configs from the approved templates:
   - `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini`
   - `C:\ApplyMate-Integration-Test\appdata\ApplyMate\php\php.ini`
2. Initialize the isolated MariaDB data directory under `appdata\ApplyMate\database`, then provision the `USAGE`-only probe account and `SHUTDOWN`-only shutdown account in that isolated instance only, verifying executable path, config path, port `3307` and server identity before any use.
3. Install the 19 locally cached wheels into `install\runtime\python\Lib\site-packages` (offline, from `packages\wheelhouse`), or approve use of an already-provisioned interpreter that has them.
4. Generate an isolated Laravel runtime configuration containing only non-secret connection settings for the isolated instance (host/port/database), with no secret in source or argv; explicitly reconcile this with the stage's "do not modify `.env`" restriction.
5. Approve an IPC client/tool or an approved harness invocation capable of driving APPLYRM2 `preflight`/`start`/`stop` against the real isolated helper instance.
6. Then re-run Stage 3C-5X Part A and proceed only if all checks pass.

No step above was performed.

---

## 12. Evidence and report paths

| Item | Path |
|---|---|
| This report | `C:\xampp\htdocs\Laravel\ApplyMate\project-management\reports\Stage-3C-5X-Full-Runtime-Integration-Testing.md` |
| Integration plan | `project-management\reports\Stage-3C-5M-Controlled-Integration-Test-Plan.md` |
| Acquisition record | `project-management\reports\Stage-3C-5O-Runtime-Package-Acquisition.md` |
| Credential record | `project-management\reports\Stage-3C-5Q-Isolated-DPAPI-Credential-Provisioning.md` |
| APP_KEY provisioning record | `project-management\reports\Stage-3C-5W-R1-Isolated-Payload-Refresh-and-APP-KEY-Provisioning.md` |
| Isolated identity record (non-secret) | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state\mariadb-identity.json` |
| Config templates | `C:\ApplyMate-Integration-Test\templates\{my.ini.template,php.ini.template}` |
| Wheelhouse | `C:\ApplyMate-Integration-Test\packages\wheelhouse` |

No runtime log or IPC evidence was produced because no process was launched.

---

## 13. Git and safety confirmation

| | Before stage | After stage |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,084 | 39,085 (+1 = this report) |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |

No source, `.env`, `.qodo`, Git, Windows, XAMPP, POC, database or queue change. No package install, no destructive command, no process start or termination. No secret, credential, token, cookie or APP_KEY value was displayed or recorded.

---

## 14. Decision

**FAIL — blocked before service launch.**

The completion criterion was not met: no controlled lifecycle or integration check was executed, because the isolated stack cannot start in its current state and the required preparation is outside this stage's authorization. The original development environment, databases, six pending queue jobs and user data remain untouched.

**Stop point:** awaiting explicit owner approval for the preparation steps in §11 before re-attempting Stage 3C-5X.
