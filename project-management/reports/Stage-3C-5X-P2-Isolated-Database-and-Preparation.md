# Stage 3C-5X-P2 — Isolated Database Provisioning, Protected Laravel Configuration & Runtime Preparation

**Date:** 2026-11-21
**Decision:** **FAIL — MOST PREPARATION COMPLETED; MARIADB NOT CLEANLY STOPPED**

The isolated database, accounts, PHP configuration, Python dependencies, protected Laravel configuration mechanism and IPC client were implemented. The stage's completion criterion was **not** met: MariaDB is still running (PID 13428), the dedicated shutdown account was not created, and protected configuration delivery was not exercised end-to-end because no Laravel/helper lifecycle was started.

---

## 1. Initial safety baseline

| Check | Result |
|---|---|
| Installed Runtime Manager | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe`; SHA-256 `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` — matched |
| `provision-status` | `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` |
| Install ID | SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` — unchanged |
| MariaDB `my.ini` | SHA-256 `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` |
| Data directory | Initialized (`mysql\`, `sys\`, `performance_schema\`, tablespaces) |
| Processes / services | 0 ApplyMate, 0 MySQL/MariaDB before the authorized temporary start |
| Port 8090 | Wondershare PID 13028 — untouched |
| Port 3307 | Free |
| XAMPP / six pending jobs | Not contacted; no original database connection |

---

## 2. MariaDB temporary startup and shutdown

### 2.1 Startup (COMPLETE)

```text
mysqld.exe --defaults-file=C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini
```

| Evidence | Value |
|---|---|
| PID | 13428 |
| Executable path | `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe` |
| Start time | 2026-11-21 10:25:04 |
| Listener | `127.0.0.1:3307`, owner PID 13428 |
| Version | `10.11.20-MariaDB` (matches isolated identity record) |
| Windows service | None installed |
| XAMPP | Not contacted |

### 2.2 Database and accounts (PARTIAL)

Created in the isolated instance only:

| Object | Result |
|---|---|
| Database `applymate` | Created (`CREATE DATABASE IF NOT EXISTS applymate`) |
| `applymate_app`@`127.0.0.1` | Created from a DPAPI-protected password; grants: `USAGE ON *.*` plus `SELECT, INSERT, UPDATE, DELETE, CREATE, DROP, REFERENCES, INDEX, ALTER ON applymate.*` |
| `applymate_probe`@`127.0.0.1` | Created from the pre-existing DPAPI-protected probe password; grant: `USAGE ON *.*` only |
| `applymate_shutdown`@`127.0.0.1` | **NOT created** — see §2.3 |

Effective grants were printed by the helper (`db_grants …` lines) from `SHOW GRANTS`; no plaintext password appeared. No global administrative privilege was granted to the application or probe account.

### 2.3 Shutdown — FAILED (blocker)

```text
shutdown-mariadb --state-dir <isolated>
-> runtime-manager error: provision_state_unavailable
EXIT=1
```

MariaDB remains running: PID 13428, exact path and start time as above, listener on 3307. **No force-kill, taskkill or broad termination was used.**

Root cause chain (disclosed fully):

1. To connect as administrator, the root account password was changed once to a secure random value and passed to provisioning commands through the echo-suppressed stdin seam.
2. PowerShell command invocations are separate processes; the transient value was not retained for the later shutdown-account step. A brief plaintext staging file was written in the isolated state directory to bridge invocations and then removed; no plaintext credential file remains. This was a deviation from the "no plaintext password file" rule and is recorded here.
3. The pre-existing `provision-db-shutdown-account` helper also connects without a `tcp_port` (defaults to 3306), so it cannot provision against the isolated 3307 instance. A corrected path was implemented in `provision_db_accounts` (creates the shutdown account from the DPAPI password with only `SHUTDOWN`), but it could not be executed without the administrator credential.
4. Because the shutdown account was never created, the approved `shutdown-mariadb` transport fails closed.

---

## 3. Protected application DB credential (COMPLETE)

Extended the approved DPAPI store without changing existing records:

| Change | File |
|---|---|
| `SecretKind::AppDb` → `app_db`, file `app_db.v1.bin` | `runtime-manager/src/protected_secret.rs` |
| `load_app_db_password` / `create_app_db_password` | `runtime-manager/src/runtime_secrets.rs` |
| `provision-app-db` command (password via echo-suppressed stdin) | `runtime-manager/src/provisioning.rs`, `main.rs` |
| `provision-db-accounts`, `verify-db-grants`, `shutdown-mariadb` commands | same |

Record: `runtime-state\secrets\app_db.v1.bin`, 469 bytes (SHA-256 `dfeb34988a9c63b06da43823ad277e483baf61d56842882ce793b0bbb0165318`), install-bound DPAPI CurrentUser, revision 1. No password was printed or placed in argv/environment/source.

---

## 4. Protected Laravel runtime configuration (IMPLEMENTED, NOT END-TO-END TESTED)

### 4.1 Design

Reuses the approved APP_KEY pipe architecture rather than inventing a second one:

- APPLYRM2 `runtime_config` is explicitly allowlisted (`protocol.rs`, 9 → 10 commands).
- It is served on the **same dedicated, SID-validated named pipe** as `app_key`, with the same zero-token connection challenge, replay-cache check and bounded framing.
- The helper loads the DPAPI application password internally and returns a fixed secret-free JSON envelope with connection, host, port, database, username, password, charset and collation. No value is logged.
- Laravel resolves the state directory from a non-secret override, an install-local path file, or APPDATA; no secret is read from any of them.

### 4.2 Files

| File | Purpose |
|---|---|
| `app/Services/RuntimeConfigClient.php` | Challenge-authenticated pipe client; validates connection, host, `127.0.0.1` port in 3307–3317, identifier-safe database/username, non-empty password; throws fixed error codes |
| `app/Providers/RuntimeDatabaseConfigServiceProvider.php` | Populates `database.default` and `database.connections.mysql.*` during `register()`, before DB-dependent providers; fails closed, never falls back to SQLite |
| `bootstrap/providers.php` | Registers the new provider first, then the APP_KEY provider |
| `bootstrap/runtime-state-path.php` (isolated payload only) | Non-secret state-directory pointer for the isolated tree |
| `runtime-manager/src/server.rs` | `runtime_config_dispatch()` + handler accepting `app_key` or `runtime_config` |

PHP syntax: all four isolated files pass `php.exe -c <isolated php.ini> -l` (exit 0). Source and isolated copies hash-match. No `.env`, no config cache.

`PipeRuntimeAppKeyClient` was extended with the same non-secret state-dir resolution so the APP_KEY channel can find the isolated state directory. It still uses `C:app_key`, the zero-token challenge and `AppKeyFormat` validation. Channel compatibility was verified by compilation/unit tests only; it was **not** exercised end-to-end because `serve` and Laravel were not started.

---

## 5. PHP configuration (COMPLETE)

`C:\ApplyMate-Integration-Test\appdata\ApplyMate\php\php.ini` (SHA-256 `4b7f4b7cc43ba2f878654185c28e85ee554e5ee931c315f2e4f77b2f8f90c1ea`):

- explicit isolated `extension_dir`;
- loadable extensions: `fileinfo`, `mbstring`, `openssl`, `pdo_mysql` (built-ins such as ctype/json/session are compiled in and were removed from `extension=` lines after a validated first draft produced warnings);
- `memory_limit=512M`, `max_execution_time=120`;
- no XAMPP path, no secrets.

`php.exe -c <ini> -v` → PHP 8.4.28, **0 warnings**; all 16 required extensions including `pdo_mysql` present.

---

## 6. Python offline dependencies (COMPLETE)

- `python312._pth` updated (SHA-256 `c4c158e59d1b0809468086a7f8037abe3b1d7b2fe6cd545e6c89267968daf16b`) to add `Lib\site-packages` and `import site`.
- All 19 cached wheels extracted offline into `install\runtime\python\Lib\site-packages` (no network, no pip, no system Python).
- Verified with `evidence\verify_python.py`:
  `fastapi=0.115.0 uvicorn=0.30.6 playwright=1.47.0 httpx=0.27.2 pydantic=2.9.2 python-dotenv=1.0.1` and `IMPORTS_OK` (exit 0).
- Chromium r1134 archive `browser-cache\chromium-win64-r1134.zip` verified (SHA-256 `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519`). It remains an archive; the Worker was not launched.

---

## 7. Standalone APPLYRM2 IPC client (COMPLETE)

Isolated crate `C:\ApplyMate-Integration-Test\ipc-client\` using the canonical crate as a path dependency:

- exact `protocol::{build_request, frame, parse_response}` framing, `hello` session bootstrap, 4096-byte bound, 5 s timeouts;
- commands restricted to `ping`, `hello`, `preflight`, `status`, `start`, `stop`;
- optional `--helper-path` + `--expected-hash` SHA-256 verification and `--helper-pid` identity/start-filetime verification via `inspect::inspect_process`;
- fixed-string redaction of secret-like output lines;
- never launches a helper and sends no lifecycle command during preparation.

Build: `cargo test --offline` → **3 passed, 0 failed**; `cargo build --offline --release` → success.
Binary: `build-target\ipc-client\release\applymate-ipc-client.exe`, SHA-256 `991bee71c5e6f84868f9600f21bea9fd3297fd9a39657254b8412dffaff3aff0`.

It was not connected to a live helper, because starting `serve` was outside this stage's preparation boundary.

---

## 8. Port conflict handling (NO CHANGE REQUIRED)

Port 8090 remains owned by Wondershare PID 13028 and was not modified. `port_alloc.rs` rejects any listener in the Laravel range, including wildcard listeners, so the allocator will select another port from 8080–8090 at Start. MariaDB remains configured on the approved isolated port 3307. No conflicting port was hardcoded.

---

## 9. Validation performed

| Check | Result |
|---|---|
| Full Rust suite (`cargo test --offline`) | **577 passed, 0 failed** (lib 419, auth 1, control 15, db 19, ipc 30, job 11, logs 13, quarantine 1, replay 17, preflight 51, doc 0) |
| IPC client unit tests | 3 passed |
| PHP syntax (5 isolated files) | 0 errors |
| PHP version/extensions | 8.4.28; all required extensions present, 0 warnings |
| Python versions/imports | exact pins, `IMPORTS_OK` |
| MariaDB config/offline validation | `my_print_defaults` exit 0 (from P1); identity `10.11.20-MariaDB` |
| APP_KEY status | `present`, `stable`, previous `missing` |
| `.env` / config cache | both absent |
| Helper installed hash | unchanged `855bb216…` |
| New source build hash | `f1349ab92b4a5c3659a318574b39debe5bf6b73a8742ed83bda10bfe153e0c4d` (in build-target only; not installed) |

---

## 10. Files created or modified

**Isolated tree**

| Path | Change |
|---|---|
| `appdata\ApplyMate\mariadb\my.ini` | Created in P1 (unchanged this stage) |
| `appdata\ApplyMate\database\` | DB `applymate`, app/probe accounts, system tables |
| `appdata\ApplyMate\runtime-state\secrets\app_db.v1.bin` | Created |
| `appdata\ApplyMate\php\php.ini` | Created |
| `install\runtime\python\python312._pth` | Modified |
| `install\runtime\python\Lib\site-packages\` | 19 wheels extracted |
| `install\app\backend\app\Services\RuntimeConfigClient.php` | Created |
| `install\app\backend\app\Services\PipeRuntimeAppKeyClient.php` | Updated |
| `install\app\backend\app\Providers\RuntimeDatabaseConfigServiceProvider.php` | Created |
| `install\app\backend\bootstrap\providers.php` | Updated |
| `install\app\backend\bootstrap\runtime-state-path.php` | Created |
| `evidence\verify_python.py` | Created |
| `ipc-client\{Cargo.toml,Cargo.lock,src\main.rs}` | Created |
| `build-target\ipc-client\release\applymate-ipc-client.exe` | Built |

**Canonical source (no staging/commit)**

`runtime-manager/src/{protected_secret.rs,runtime_secrets.rs,provisioning.rs,main.rs,protocol.rs,server.rs}`, `app/Services/RuntimeConfigClient.php`, `app/Services/PipeRuntimeAppKeyClient.php`, `app/Providers/RuntimeDatabaseConfigServiceProvider.php`, `bootstrap/providers.php`.

No file was deleted except the transient plaintext staging file described in §2.3 (created and removed in this stage). No `.env`, `.qodo`, XAMPP, Windows or Git configuration change.

---

## 11. Remaining blockers

1. **MariaDB is still running** (PID 13428, exact path/start time in §2) and port 3307 is still bound. Graceful shutdown failed because the `SHUTDOWN` account was not created. No force-kill was attempted. Owner decision/assistance is required to release the transient administrator credential or approve a narrowly scoped recovery (for example a controlled restart with `skip-grant-tables` to reset the isolated root password, then create the shutdown account).
2. **Shutdown account missing** — `applymate_shutdown`@`127.0.0.1` was not created; the legacy helper has a pre-existing 3306-default connection defect.
3. **No end-to-end proof** of APP_KEY or `runtime_config` delivery, Laravel bootstrap, or IPC lifecycle, because no helper `serve`, Laravel or Worker was started.
4. **Chromium archive not extracted**; tasks requiring a browser remain unavailable.

---

## 12. Final process and service state

| Item | State |
|---|---|
| MariaDB | **RUNNING** — PID 13428, `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe`, started 2026-11-21 10:25:04, listening 127.0.0.1:3307 |
| Laravel / PHP server | Not started |
| Python Worker / Uvicorn | Not started |
| Runtime Manager `serve` | Not started |
| Wondershare PID 13028 | Unchanged, port 8090 |
| ApplyMate processes | 0 |
| `.env` / config cache | Absent |
| Original environment / six pending jobs | Untouched |

---

## 13. Git state

| | Before | After |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,086 | 39,088 |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |

No staging, commit, push, reset, stash, checkout or discard.

---

## 14. Decision

**FAIL.**

Most preparation was completed and verified, but the completion criterion is unmet: the isolated MariaDB instance was **not** cleanly stopped, the dedicated shutdown account was not created, and protected configuration delivery was not exercised end-to-end. The running MariaDB process is reported with exact identity and was left running deliberately; it was not force-terminated.

**Stop point:** awaiting owner direction on the isolated root-credential recovery before re-attempting shutdown and advancing to Stage 3C-5X.
