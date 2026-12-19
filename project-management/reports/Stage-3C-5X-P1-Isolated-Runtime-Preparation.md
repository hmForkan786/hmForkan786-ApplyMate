# Stage 3C-5X-P1 — Isolated Runtime Preparation & IPC Client

**Date:** 2026-11-21
**Decision:** **FAIL — PARTIALLY PREPARED, BLOCKED ON TWO AUTHORIZATION/DESIGN GAPS**

Completed: MariaDB `my.ini` generation and offline data-directory initialization.
Blocked: isolated database account provisioning (requires starting MariaDB, prohibited) and Laravel no-`.env` runtime database configuration (no approved credential-delivery design exists).
Not performed as a consequence: PHP `php.ini`, Python wheel installation, IPC client, Laravel config work, Playwright extraction.

No MariaDB service, Laravel, PHP server, Worker or Runtime Manager service lifecycle was started. No integration test was run.

---

## 1. Initial safety baseline

| Item | Result |
|---|---|
| Runtime Manager | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe`; SHA-256 `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` — matches 3C-5W-R1 |
| `provision-status` (exit 0) | `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` |
| Install ID | 28 bytes, SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` — unchanged |
| Processes | 0 `*applymate*`, 0 `mysqld`/`mariadbd` |
| Services | 0 matching MySQL/MariaDB/ApplyMate |
| Wondershare PID 13028 | `WsToastNotification.exe` — observed, **not touched** |
| Listener inventory | Only port 8090 (`0.0.0.0`, PID 13028) in the allocator ranges; 3307 and 8100–8110 free |
| `my.ini` / `php.ini` | Both absent before this stage |
| Data directory | `appdata\ApplyMate\database` existed but was empty |
| Python `site-packages` | Empty; 19 cached wheels present in `packages\wheelhouse` |
| Laravel `.env` / config cache | Both absent |
| Six pending development queue jobs | Out of scope; no database connection made |

---

## 2. MariaDB configuration — COMPLETE

Created `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` (471 bytes), based on the approved template and `runtime-manager/src/mariadb_config.rs::render` contract:

```ini
[mysqld]
port=3307
bind-address=127.0.0.1
datadir=C:/ApplyMate-Integration-Test/appdata/ApplyMate/database
basedir=C:/ApplyMate-Integration-Test/install/runtime/mariadb
character-set-server=utf8mb4
collation-server=utf8mb4_unicode_ci
default-storage-engine=InnoDB
innodb_buffer_pool_size=16M
log-error=C:/ApplyMate-Integration-Test/appdata/ApplyMate/mariadb/mariadb-error.log
pid-file=C:/ApplyMate-Integration-Test/appdata/ApplyMate/mariadb/mariadb.pid
skip-name-resolve
```

| Verification | Result |
|---|---|
| No pre-existing file overwritten | Yes — path was absent |
| SHA-256 | `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` |
| Offline syntax validation | `my_print_defaults.exe --defaults-file=<file> mysqld` → exit 0, all 11 directives echoed correctly |
| Loopback-only | Yes (`127.0.0.1`) |
| Approved port | 3307, from the isolated identity record and MariaDB allocator range |
| Secret-like content scan | None (`password`, `user=`, `token`, `secret` absent) |
| XAMPP references | None |

---

## 3. MariaDB data directory — INITIALIZED; ACCOUNTS BLOCKED

### 3.1 Initialization (COMPLETE)

Command (official bundled utility, one-shot bootstrap; no `-S`, so no Windows service):

```text
mariadb-install-db.exe --datadir=C:\ApplyMate-Integration-Test\appdata\ApplyMate\database --port=3307 --silent
```

Output:

```text
Creating my.ini file
Creation of the database was successful
```

Exit code: **0**.

| Verification | Result |
|---|---|
| Target confirmed before run | Exactly the isolated `appdata\ApplyMate\database`; 0 pre-existing entries |
| Structure after | `mysql\`, `performance_schema\`, `sys\`, `test\`, `aria_log.00000001`, `aria_log_control`, `ibdata1`, `ib_buffer_pool`, `ib_logfile0` |
| Services after | 0 matching MySQL/MariaDB/ApplyMate (unchanged) |
| Processes after | 0 `mysqld`/`mariadbd`/`applymate` (unchanged) |
| Persistent listener | None; port 3307 remains free |
| Root credential | No password supplied or printed; no credential value recorded in this report |

Utility-generated auxiliary files inside the isolated data dir (not overwritten):

| Path | Size | SHA-256 |
|---|---|---|
| `appdata\ApplyMate\database\my.ini` | 185 | `eee33a5fc1af8fa335ea350a6afdfdf563c3104c19ebb5fae9ae1465a120c9bb` |
| `appdata\ApplyMate\database\OFFICE-DESKTOP.err` | 1,787 | Initialization log; no credential material observed |

The utility's own `datadir\my.ini` sets only `datadir`, `port=3307`, `[client] port` and the plugin directory. The approved config remains the separate `appdata\ApplyMate\mariadb\my.ini` used by `service_spec.rs`.

### 3.2 Database accounts — BLOCKED, NOT PERFORMED

**Blocker:** every available account-provisioning path requires a running MariaDB instance.

- The helper's `provision-db-shutdown-account` is an approved one-shot command whose implementation lives in `runtime-manager/src/provisioning.rs` and whose SQL transport (`src/db_shutdown.rs`) connects over loopback to a verified instance. Running it would require starting MariaDB, which this stage explicitly prohibits.
- `mariadb-install-db.exe` initializes system tables only; it provides no supported mechanism for creating the application, `USAGE`-only probe or `SHUTDOWN`-only accounts.
- No offline/undocumented SQL injection was attempted, because the procedure would be ambiguous and outside the approved design.

**No accounts or grants were created.** The DPAPI `db_probe` and `db_shutdown` records still hold passwords for accounts that do not yet exist — a pre-existing condition recorded in 3C-5Q §1 and §7.

**Required owner decision:** approve a narrowly scoped, isolated-only, one-time MariaDB start for account provisioning (loopback bind, verified executable/config/port, graceful shutdown, no XAMPP contact), or approve a specific offline account-creation method. Neither is authorized here.

---

## 4. PHP configuration — NOT PERFORMED

`appdata\ApplyMate\php\php.ini` was not created. The stage stopped at the Part C blocker before reaching Part D.

Inspection completed for later use:
- Template: `templates\php.ini.template` (non-secret, `extension_dir` placeholder).
- Approved generator contract: `runtime-manager/src/php_config.rs` — `REQUIRED_EXTENSIONS` = ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib, pdo_mysql; `render()` emits `[PHP]`, quoted forward-slash `extension_dir`, then `extension=<name>` lines; `validate_content()` requires `extension_dir` and `pdo_mysql`.
- Service launch contract: `service_spec.rs:279-290` passes `-c <php.ini> artisan serve --host=127.0.0.1 --port=<allocated>` and only the non-secret `APPLYMATE_RUNTIME_CONTROL_HASH` digest.

No PHP CLI version/extension check was run in this stage.

---

## 5. Python offline dependencies — NOT PERFORMED

No wheels were installed; `install\runtime\python\Lib\site-packages` remains empty.

Inspection completed for later use:
- Python 3.12.10 embeddable at `install\runtime\python\python.exe`.
- `python312._pth` currently contains `python312.zip`, `.` and a commented `#import site`; it has no `Lib\site-packages` entry, so extracted packages would not be importable until this non-secret file is updated.
- All 19 required wheels are present in `packages\wheelhouse`, including the six direct pins: fastapi 0.115.0, uvicorn 0.30.6, playwright 1.47.0, httpx 0.27.2, pydantic 2.9.2, python-dotenv 1.0.1.
- Chromium r1134 archive: `browser-cache\chromium-win64-r1134.zip` (146,942,616 bytes) present; `install\runtime\chromium` is empty.

No package was downloaded or installed, and the Worker was not launched.

---

## 6. Laravel no-`.env` runtime configuration — STOPPED, DESIGN GAP

### 6.1 What was inspected

- `bootstrap\app.php`, `bootstrap\providers.php` — only `RuntimeAppKeyServiceProvider` and `AppServiceProvider` are registered.
- `app\Providers\RuntimeAppKeyServiceProvider.php` — only sets `app.key` and optional `app.previous_keys` from the protected pipe client; it does **not** configure any database setting.
- `app\Services\PipeRuntimeAppKeyClient.php` — issues only `C:app_key` on the APPLYRM2 pipe.
- `runtime-manager\src\protocol.rs:36-46` — `ALLOWED_COMMANDS` is exactly `hello, ping, status, health, logs, preflight, start, stop, app_key`. There is **no** database-config or database-credential command.
- `runtime-manager\src\service_spec.rs:287-290` — Laravel receives only `APPLYMATE_RUNTIME_CONTROL_HASH` (a digest, not a credential).
- `runtime-manager\src\db_secret_provider.rs` — delivers probe credentials only to the helper's internal readiness probe; it is not exposed over IPC or to PHP.
- Isolated `config\database.php` — defaults are `sqlite`, `DB_HOST=127.0.0.1`, `DB_PORT=3306`, `DB_DATABASE=laravel`, `DB_USERNAME=root`, empty password. No isolated `.env` exists.

### 6.2 Precise design gap

There is no approved mechanism to deliver the isolated MariaDB connection settings and application credentials to Laravel without a plaintext `.env` or secrets in argv/environment:

1. Non-secret settings (host, port 3307, database name) could be set in PHP configuration, but no such runtime-config provider exists and adding one would be a new architecture.
2. The application database password cannot reach Laravel: the only protected channel is the `app_key` pipe, which returns APP_KEY material only; the helper's DB secrets are deliberately private (`pub(crate)` password access in `db_secret_provider.rs`).
3. Starting from `config/database.php` defaults would make Laravel use SQLite or port 3306, i.e. the wrong target.

Per the stage instruction ("If the existing approved implementation does not provide a secure way to deliver database credentials and runtime configuration, STOP and document the precise design gap. Do not improvise a plaintext workaround"), **no configuration file or Laravel source was created or modified**.

**Required owner decision:** approve a protected runtime-configuration delivery design (for example, extending the authenticated pipe with a narrowly scoped non-secret config response plus a protected application DB credential, with corresponding Laravel provider changes), and approve the application-DB account that design implies.

---

## 7. Standalone APPLYRM2 IPC client — NOT PERFORMED

No client was written and no lifecycle command was sent. The stage stopped before Part G.

Feasibility confirmed from public source APIs (for a future authorized implementation):
- `protocol::{build_request, frame, parse_response, HEADER_LEN, MAX_MESSAGE_BYTES}`;
- `state::pipe_name(state_dir)`;
- `win::{open_client_pipe, write_all_async, read_exact}`;
- session bootstrap via token-authenticated `hello`, then `preflight`/`status`/`start`/`stop`;
- the pattern is demonstrated in `runtime-manager/tests/ipc.rs` (a fixture that spawns its own temporary helper; it was not used against the isolated state).

No helper was started, no second helper instance was created, and no authentication or zero-token APP_KEY protection was altered.

---

## 8. Port conflict handling — NO CHANGE REQUIRED

- Port 8090 remains occupied by the unrelated Wondershare process PID 13028; it was not stopped or modified.
- `runtime-manager/src/port_alloc.rs` explicitly treats any listener — including wildcard `0.0.0.0` — as occupied, and the approved Laravel range is 8080–8090. The allocator will therefore skip 8090 and choose an available port dynamically at Start.
- MariaDB port 3307 is recorded in the isolated identity record and in the new `my.ini`; it is currently free.
- No port was hardcoded into a new configuration beyond the already-approved, identity-recorded MariaDB port 3307.

---

## 9. Files created or modified

| Path | Change | SHA-256 / detail |
|---|---|---|
| `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` | Created | 471 B; `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` |
| `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database\my.ini` | Auto-created by official init utility | 185 B; `eee33a5fc1af8fa335ea350a6afdfdf563c3104c19ebb5fae9ae1465a120c9bb` |
| `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database\OFFICE-DESKTOP.err` | Auto-created by official init utility | 1,787 B; initialization log |
| `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database\` system tree | Initialized | `mysql\`, `performance_schema\`, `sys\`, `test\`, `ibdata1`, `ib_logfile0`, `ib_buffer_pool`, Aria logs |
| `C:\xampp\htdocs\Laravel\ApplyMate\project-management\reports\Stage-3C-5X-P1-Isolated-Runtime-Preparation.md` | Created | This report |

No other file was created, modified or deleted. No file in the source repository was changed. No file was deleted or cleaned.

---

## 10. Commands executed and exit codes

| Command | Exit |
|---|---|
| `Get-FileHash` / `provision-status` / process, service, port, file inspections | 0 |
| `mariadb-install-db.exe --help` | 0 |
| `my_print_defaults.exe --defaults-file=<my.ini> mysqld` | 0 |
| `mariadb-install-db.exe --datadir=<isolated database> --port=3307 --silent` | 0 |

No lifecycle, IPC, SQL-client, PHP-server or Worker command was executed.

---

## 11. Unresolved blockers

1. **Database accounts (Part C).** Cannot be provisioned without starting MariaDB, which this stage prohibits. Owner must approve a scoped isolated DB start for account creation, or a specific offline method.
2. **Laravel runtime configuration and application DB credentials (Part F).** No approved secure delivery mechanism exists; the only protected IPC command is `app_key`, and service specs carry only a non-secret digest. Owner must approve a design extension.

Consequences: Parts D, E, G and the Playwright preparation were not executed, because the stage stopped at blocker 1 and then confirmed blocker 2. The completion criterion ("fully prepared for 3C-5X") is not met.

---

## 12. Final process and service state

| Item | State |
|---|---|
| MariaDB | Not running; data directory initialized; no service installed; no listener on 3307 |
| Laravel / PHP server | Not running |
| Python Worker / Uvicorn | Not running |
| Runtime Manager `serve` | Not running |
| `*applymate*` processes | 0 |
| MySQL/MariaDB services | 0 |
| Wondershare PID 13028 | Unchanged, still listening on 8090 |
| `provision-status` | `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` (exit 0) |
| APP_KEY / previous record | Present / absent; unchanged |
| `.env` / config cache | Absent |
| Original development environment, XAMPP, six pending jobs | Untouched; no DB connection |

---

## 13. Git state

| | Before | After |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,085 | 39,086 (+1 = this report) |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |

No staging, commit, push, reset, stash, checkout or discard. No `.env`, `.qodo`, XAMPP, Windows or Git configuration change. No internet access, no package download, no forced termination, no deletion.

---

## 14. Decision

**FAIL — partially prepared, blocked.**

MariaDB configuration and offline data-directory initialization are complete and verified. The isolated environment is **not** ready for Stage 3C-5X: database accounts do not exist, no secure Laravel runtime database configuration mechanism exists, PHP configuration and Python dependencies are not installed, and no IPC client is available.

No MariaDB, Laravel, Worker or Runtime Manager lifecycle process was started, and no integration test result is claimed.

**Stop point:** awaiting owner decisions on the two blockers in §11 before any further preparation.
