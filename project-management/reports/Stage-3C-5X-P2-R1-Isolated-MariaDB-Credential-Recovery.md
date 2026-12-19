# Stage 3C-5X-P2-R1 — Isolated MariaDB Credential Recovery & Graceful Shutdown

**Date:** 2026-11-21
**Decision:** **FAIL — NO SAFE RECOVERY PATH; PROCESS LEFT RUNNING**

No administrative credential was found in the authorized isolated stores, and no supported in-process recovery path exists. MariaDB was **not** shut down. No process was terminated, suspended or signalled.

---

## 1. Exact process identity verification

| Check | Expected | Observed | Result |
|---|---|---|---|
| PID | 13428 | 13428 | Match |
| Process name | mysqld | mysqld | Match |
| Executable path | `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe` | exact | Match |
| Start time | 2026-11-21 10:25:04 | 2026-11-21 10:25:04 | Match |
| Command line | isolated defaults-file only | `"…\install\runtime\mariadb\bin\mysqld.exe" --defaults-file=C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` | Match |
| Executable version | MariaDB 10.11.20 | FileVersion `10.11.20.0` | Match |
| Config `my.ini` SHA-256 | `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` | same | Match |
| Config contents | isolated port 3307, bind `127.0.0.1`, isolated datadir/basedir, no XAMPP path | confirmed | Match |
| Port 3307 | owned by PID 13428, loopback only | `127.0.0.1:3307` → PID 13428 | Match |
| XAMPP target | not target | no XAMPP path in executable, command line or config | Match |
| Wondershare PID 13028 | untouched | `WsToastNotification.exe`, started 2026-11-21 09:05:33, listening `0.0.0.0:8090` | Untouched |
| ApplyMate processes | 0 | 0 | Match |

No process action was taken during verification.

---

## 2. Protected administrative credential search

Scope: only the isolated DPAPI store, its provisioning metadata and canonical provisioning source.

| Location | Result |
|---|---|
| `runtime-state\secrets\` | Six records only: `worker_token.v1.bin`, `db_probe.v1.bin`, `runtime_control.v1.bin`, `db_shutdown.v1.bin`, `app_key.v1.bin`, `app_db.v1.bin` |
| `SecretKind` enum | `WorkerToken`, `DbProbe`, `RuntimeControl`, `DbShutdown`, `AppKey`, `PreviousAppKey`, `AppDb` — **no admin/root kind** |
| `PROVISION_COMMANDS` (14) | No root/admin provisioning or recovery command |
| Source scan | `admin_password` appears only as a transient stdin parameter in `db_shutdown.rs`; never stored |
| `mariadb-identity.json` | Contains only non-secret metadata (isolated paths, port, shutdown username, expected identity) |
| `control.token` | Helper control token only; unrelated to MariaDB administration |

**No valid protected administrative credential exists.** No credential value was printed.

---

## 3. Bounded recovery assessment

Authorized options examined:

| Option | Viable? | Reason |
|---|---|---|
| Authenticated administrative SQL channel | No | The isolated root password was changed once in P2 and the transient value was not retained; it is not present in any protected store |
| Dedicated `SHUTDOWN` account | No | The account was never created — all creation paths require administrator authentication |
| `mariadb-admin shutdown` with any known account | No | No account with `SHUTDOWN` privilege exists in the isolated instance |
| `provision-db-shutdown-account` helper | No | Its real executor (`db_shutdown.rs`) connects without a `tcp_port`, defaulting to 3306, and it still requires an administrator password from stdin |
| Offline `--init-file` / `--skip-grant-tables` reset | Not permitted | Requires stopping or restarting the running instance; explicitly prohibited while PID 13428 is alive |
| Direct `mysql.*` system-table editing | Not permitted | Explicitly prohibited |
| Second instance against the same data dir | Not permitted | Explicitly prohibited |
| Forced termination | Not permitted | Explicitly prohibited |

**Conclusion:** no orderly, supported recovery path exists that does not terminate or replace the current process. Per the stage instruction, I stopped here.

---

## 4. Shutdown account — not provisioned

- No `CREATE USER` / `GRANT SHUTDOWN` was executed in this stage.
- No grant verification was possible without administrative authentication.
- The existing DPAPI `db_shutdown` record still holds the password for an account that does not exist in the isolated instance (a condition already recorded in 3C-5Q and 3C-5X-P2).
- Probe (`USAGE` only) and application (scoped to `applymate.*`) grants from P2 were not modified.

---

## 5. Graceful shutdown — not executed

The approved `shutdown-mariadb` mechanism was not invoked in this stage because its prerequisite (a provisioned `SHUTDOWN` account) is absent. In P2 the same command failed closed with `provision_state_unavailable`; no force or signal-based alternative was attempted.

Installed helper hash was verified read-only: `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` (unchanged).

---

## 6. Security verification

| Check | Result |
|---|---|
| Plaintext root password file in isolated state dir | None found; bounded filename and content scans returned no matches |
| Plaintext root password in new logs/reports | None; this report contains no credential value |
| DPAPI records | All six present; `provision-status` → `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` |
| Install ID | Unchanged, SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` |
| APP_KEY | `present`, rotation `stable`, previous `missing` — unchanged |
| `.env` / Laravel config cache | Both absent |
| XAMPP / original database | Not contacted |
| Six pending development queue jobs | Untouched; no queue or original database access |
| No secure-erasure claim | No claim of wiping storage sectors or filesystem history is made |
| Wondershare PID 13028 | Untouched |

Note: the earlier P2 report discloses that a transient plaintext staging file existed briefly in the isolated state directory and was deleted before this stage. No such file remains; this stage performed no deletion.

---

## 7. Final process and port state

| Item | State |
|---|---|
| MariaDB PID 13428 | **RUNNING** — exact path/start time in §1 |
| Port 3307 | **BOUND** by PID 13428 on `127.0.0.1` |
| MariaDB data directory | Preserved intact; no database file changed this stage |
| Laravel / PHP / Worker / helper `serve` | Not started |
| Wondershare PID 13028 / port 8090 | Unchanged |
| Force termination | None used |

---

## 8. Commands executed and exit codes

All commands in this stage were read-only inspections: `Get-Process`, `Get-CimInstance`, `Get-NetTCPConnection`, `Get-Item`/`Get-FileHash`, `Get-Content`, `Get-ChildItem`, `Select-String`, helper `provision-status` (exit 0), and canonical source scans. No lifecycle, SQL, shutdown, terminate or delete command was executed.

---

## 9. Git state

| | Before | After |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,089 | 39,090 (+1 = this report) |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |

No source, `.env`, `.qodo`, Git, Windows or XAMPP change.

---

## 10. Decision

**FAIL.**

The completion criterion was not met: no administrative credential exists in the authorized isolated stores, the dedicated shutdown account was not provisioned, no safe graceful recovery path is available, and MariaDB remains running with PID 13428 on `127.0.0.1:3307`. The process was deliberately left untouched rather than force-terminated.

**Stop point:** owner intervention is required to restore isolated administrative access (for example, providing a protected root credential for this exact instance or approving a controlled restart-based reset). No isolated database data was modified or lost.
