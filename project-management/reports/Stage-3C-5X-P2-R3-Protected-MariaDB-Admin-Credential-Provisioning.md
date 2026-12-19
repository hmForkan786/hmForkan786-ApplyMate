# Stage 3C-5X-P2-R3 — Protected MariaDB Admin Credential Provisioning

**Date:** 2026-11-21
**Decision:** **FAIL — BLOCKED AT SECURE LOCAL CREDENTIAL INPUT**

The protected input path was implemented, built and tested, but the owner password cannot be entered from this non-interactive session. No credential was requested in chat, no password was received, and no database connection, account change or shutdown was attempted. MariaDB remains running with PID 13428 on `127.0.0.1:3307`.

---

## 1. Process identity verification (Part A)

| Check | Value | Result |
|---|---|---|
| PID / process | 13428 / mysqld | Match |
| Executable | `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe` | Match |
| Start time | 2026-11-21 10:25:04 | Match |
| Command line | `--defaults-file=C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` only | Match |
| Version | FileVersion `10.11.20.0` → MariaDB 10.11.20 | Match |
| Data directory | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database` (from verified `my.ini`, hash `c4073c88…`), `mysql\` present | Match |
| Port | `127.0.0.1:3307` owned by PID 13428 | Match |
| Install ID | SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` | Unchanged |
| DPAPI credentials | `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` | Valid |
| APP_KEY | `present`, `stable`, previous `missing` | Unchanged |
| `.env` / config cache | Both absent | Match |
| Port 3306 | A listener exists (XAMPP) but was **not contacted** | Not target |
| Wondershare PID 13028 / port 8090 | `WsToastNotification.exe`, unchanged | Untouched |

All identities matched; no stop was triggered.

---

## 2. Secure local credential input method (Part B)

### Implemented (not executed with a real password)

| Change | File |
|---|---|
| `SecretKind::DbAdmin` → `db_admin`, record `db_admin.v1.bin` | `runtime-manager/src/protected_secret.rs` |
| `load_db_admin_password`, `create_db_admin_password` (refuses overwrite) | `runtime-manager/src/runtime_secrets.rs` |
| `provision-db-admin --state-dir <dir>` — password read through echo-suppressed `ConsoleSecretInput` | `runtime-manager/src/provisioning.rs`, `src/main.rs` |
| `provision-db-shutdown-generated --state-dir <dir>` — generates a fresh shutdown password internally, validates the existing record, then creates/replaces only `SecretKind::DbShutdown` | same |
| `provision_db_shutdown_account_from_admin_record` — loads the admin credential internally from DPAPI; no argv/env password | same |
| `PinnedPortMysqlShutdownSqlExecutor { port }` — explicitly targets a verified port and rejects 3306/unapproved ports | `runtime-manager/src/db_shutdown.rs` |
| Focused tests: pinned-port rejection, `DbShutdownConfig` debug redaction | `db_shutdown.rs` |

The local input mechanism is the existing, approved one: `ConsoleSecretInput` disables console echo with `GetConsoleMode`/`SetConsoleMode` while reading one line from stdin. The password is dropped after DPAPI storage and never printed.

### Blocked

I cannot open an interactive console for the owner from this session, and the password must not be sent in chat. Therefore **no password was entered**. `db_admin.v1.bin` does not exist.

### Exact local command for the owner (NOT executed by me)

Run this in your own local PowerShell/CMD window on this machine. When prompted, type the administrative password for the isolated MariaDB instance on `127.0.0.1:3307`; echo is disabled by the helper. Nothing is written to disk in plaintext.

```powershell
& 'C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' provision-db-admin --state-dir 'C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state'
```

Expected output (secret-free): `provision-db-admin worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable`.

After the owner runs this locally and confirms only that the command succeeded, the remaining steps (Parts C–F) can be performed: verify admin access, generate/store the shutdown password, create and verify the shutdown account with the port-pinned executor, and run `shutdown-mariadb`.

The helper binary used for the local command was built from the current source:

| Item | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `0762044e408435d52a04c9c2499262f173e05713fb2023f71adb6c9d23459222` |
| Installed helper (unchanged, baseline) | `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` |

---

## 3. Administrative authentication (Part C) — NOT EXECUTED

No connection was made to `127.0.0.1:3307` with administrative credentials, because no credential was available. Port 3306 was not contacted. No SQL was executed.

---

## 4. Shutdown-account path correction (Part D) — IMPLEMENTED, NOT EXECUTED

The legacy defect (`MysqlShutdownSqlExecutor` omitting `tcp_port`, defaulting to 3306) is corrected by the new pinned-port executor, which is selected from the verified identity record (`port: 3307`). The real provisioning path now reads the admin password from `SecretKind::DbAdmin` internally. Existing APPLYRM2/DPAPI protections and the `IsolatedAccountProvisioner` isolation gate are unchanged. No unrelated source files were modified.

Focused tests added; full suite with `--test-threads=1`: **578 passed, 0 failed**. (The default parallel run showed two pre-existing timing flakes in `stop_lifecycle`/`mariadb_identity` tests; each passed in isolation and all passed serially. This is recorded, not hidden.)

---

## 5. Graceful shutdown (Part E) — NOT EXECUTED

Installed helper hash was verified (`855bb216…`). `shutdown-mariadb` was **not** invoked because no shutdown account exists and no admin credential was supplied. MariaDB is still running. No force termination was used.

---

## 6. Security checks (Part F)

| Check | Result |
|---|---|
| Admin credential only in DPAI record | No admin credential exists yet; no plaintext copy created |
| Plaintext password file | None created |
| Password in logs/argv/env/reports | None |
| Unrelated credentials accessed | None |
| APP_KEY | Unchanged, `present`/`stable` |
| Application, probe, Worker credentials | Unchanged, all `present` |
| `.env` / config cache | Absent |
| XAMPP database | Not contacted |
| Six pending Laravel queue jobs | Untouched |
| Historical secure erasure | No claim made |

---

## 7. Actual commands and exit codes

Read-only inspections: `Get-Process`, `Get-CimInstance`, `Get-NetTCPConnection`, `Get-Item`/`Get-FileHash`, `Get-Content`, helper `provision-status` (exit 0).
Build/test: `cargo build --offline --locked --release --target x86_64-pc-windows-msvc` (success), `cargo test --offline -- --test-threads=1` (578 passed).
No provisioning, SQL, authentication or shutdown command was executed.

---

## 8. Final state

| Item | State |
|---|---|
| MariaDB PID 13428 | **RUNNING** |
| Port 3307 | **BOUND** by PID 13428 |
| `db_admin.v1.bin` | Absent |
| Shutdown account | Not created |
| Wondershare PID 13028 / port 8090 | Untouched |
| Laravel / PHP / Worker / helper `serve` | Not started |

Git: staged 0, tracked modified 18 (pre-existing plus this stage's source edits), untracked 39,091; HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, push, reset or stash.

---

## 9. Blockers

1. The owner must enter the administrative password locally using the hidden-prompt command in §2. It cannot be requested or transmitted in chat, and this session has no interactive owner console.
2. Parts C–F are consequently unexecuted.

---

## 10. Decision

**FAIL.**

The protected admin-credential implementation is complete and verified, but no credential was provisioned because the required local hidden input could not be performed in this session. The shutdown account was not created and MariaDB was not shut down; its data remains intact.

**Stop point:** awaiting the owner's local execution of the §2 command, after which Parts C–F can proceed.
