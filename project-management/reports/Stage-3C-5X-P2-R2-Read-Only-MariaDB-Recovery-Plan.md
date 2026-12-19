# Stage 3C-5X-P2-R2 — Read-Only MariaDB Controlled Recovery Plan

**Date:** 2026-11-21
**Decision:** **READ-ONLY PLAN COMPLETE**

No recovery, shutdown, restart, SQL, configuration or process operation was executed. The isolated MariaDB process and all database files remain unchanged.

---

## 1. Current isolated MariaDB process identity and state

| Item | Verified value |
|---|---|
| PID | 13428 |
| Process name | mysqld |
| Executable path | `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe` |
| Executable file version | `10.11.20.0` → MariaDB 10.11.20 |
| Start time | 2026-11-21 10:25:04 |
| Command line | `"…\install\runtime\mariadb\bin\mysqld.exe" --defaults-file=C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` |
| Parent PID | 10036; that parent no longer exists — the process is orphaned from its launching shell |
| Window / console | `MainWindowHandle = 0`, no window title; launched detached/hidden, not attached to a visible console |
| Listener | `127.0.0.1:3307`, owner PID 13428 (loopback only) |
| Windows service | None: 0 services matching MariaDB/MySQL/ApplyMate; no WMI service whose `PathName` references the isolated mysqld |
| Config hash | `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` |
| Config contents | `port=3307`, `bind-address=127.0.0.1`, `datadir=C:/ApplyMate-Integration-Test/appdata/ApplyMate/database`, `basedir=C:/ApplyMate-Integration-Test/install/runtime/mariadb`, `skip-name-resolve`, isolated error log and pid file |
| Data directory | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database` — contains `applymate\`, `mysql\`, `performance_schema\`, `sys\`, `test\`, `ibdata1`, `ib_logfile0`, `ibtmp1`, Aria logs, `ddl_recovery.log` |
| Error log | `appdata\ApplyMate\mariadb\mariadb-error.log` (2,514 bytes). Last lines show normal startup, `Server socket created on IP: '127.0.0.1', port: '3307'`, `ready for connections`, warnings that `root@office-desktop` entries are ignored in `--skip-name-resolve` mode, and access-denied warnings. No credential values present. |
| Network responsiveness | A bounded TCP greeting probe to `127.0.0.1:3307` returned 94 bytes containing `10.11.20-MariaDB`. No login was attempted. |
| Probe-account authentication | **Not exercised.** The probe password exists only in the DPAPI store and there is no read-only CLI that retrieves it without exposing it. This is a documented limitation, not a failure. |
| Wondershare PID 13028 | Unchanged: `WsToastNotification.exe`, listening `0.0.0.0:8090` |
| XAMPP / port 3306 | Not contacted |
| Helper hash | `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` (unchanged; not invoked) |

---

## 2. Verified shutdown mechanisms

| # | Method | Supported by 10.11.20 here? | Credentials | Console/service required | Integrity | Unambiguous to PID 13428 | Risk / prerequisite | Appropriate next step? |
|---|---|---|---|---|---|---|---|---|
| 1 | Authenticated SQL `SHUTDOWN` (`mariadb-admin shutdown` or `SHUTDOWN` statement) | Yes — `mariadb-admin --help` lists `shutdown`; `SHUTDOWN` is in the approved helper transport | **Yes** — an account with `SHUTDOWN` privilege | No | Preserves InnoDB cleanly | Yes, when pointed at `127.0.0.1:3307` | No such account currently exists; root password unavailable | **Yes, after access is restored** |
| 2 | Dedicated `db_shutdown` DPAPI account via approved helper | Partially: `shutdown-mariadb` is implemented, but the account was never created; legacy `provision-db-shutdown-account` executor omits `tcp_port` and defaults to 3306 | Password is already DPAPI-protected; admin credential needed to create the account | No | Preserves integrity | Yes (identity record → port 3307) | Requires fixing the 3306 default and creating the account first | **Yes, after step 5 below** |
| 3 | Windows service stop | **No** | n/a | Requires registered service | Would be safe if registered | No | No service exists for this instance | No |
| 4 | Graceful console-control (`CTRL_BREAK`/`CTRL_C`) | **Not supported / unverifiable here** | No | Requires a real console and a control handler | Could abort rather than shut down cleanly | Not reliably | Process has no window; MariaDB Windows default detaches console unless `--console`; parent shell is gone | **No** |
| 5 | `mariadb-admin shutdown` with probe or app account | No | Those accounts lack `SHUTDOWN` | No | n/a | n/a | Would be refused | No |
| 6 | Generic Windows termination (`taskkill`, `Stop-Process`, signals) | **Not a MariaDB shutdown** | No | n/a | Risks InnoDB recovery / data loss | Yes but unsafe | Explicitly prohibited | **No** |

Conclusion: the only supported, integrity-preserving shutdown for this exact instance is authenticated `SHUTDOWN`, which is currently blocked by the missing administrative credential.

---

## 3. Administrative credential recovery options

Evidence from the current config and error log:

- `--skip-grant-tables` is supported by this build (`mysqld --verbose --help` confirms it, together with `--init-file`, `--defaults-file`, `--bootstrap`, `--console`).
- The error log reports that `root@office-desktop` and `proxies_priv` entries are **ignored in `--skip-name-resolve` mode**. This indicates an installed hostname-based root account exists but cannot be used while that option is active.
- No DPAPI secret kind or provisioning command stores a root/admin password (verified in P2-R1).

Supported offline paths (all require the original process to be **gracefully stopped first**):

| Option | Mechanism | Preserves data? | Notes |
|---|---|---|---|
| A. Controlled restart with `--skip-grant-tables` | Start the same isolated mysqld with the verified `my.ini` plus `--skip-grant-tables` **only after** PID 13428 is confirmed exited; connect locally without a password; set a fresh root credential; stop; restart normally | Yes, if no database files are modified | Standard MariaDB password-recovery procedure; must use the exact isolated executable/config/datadir; never a second simultaneous instance |
| B. `--init-file` at controlled startup | One-time SQL file executed at startup to create/reset an admin account | Yes, if limited to account SQL | Requires a temporary SQL file containing a credential; that file must be protected/removed under a separately approved procedure — plaintext handling risk |
| C. Temporarily remove `skip-name-resolve` | After a clean stop, edit the isolated `my.ini` (backup first) so `root@office-desktop` can match; restart; authenticate; restore config | Yes, config-only change | Password for that account is not documented; may be empty from `mariadb-install-db`, but this must not be assumed without owner approval |

All three require a clean stop **before** recovery, which in turn requires an administrative credential. This circular dependency is the core blocker: **there is currently no supported credential-free graceful stop**. Owner input is required — either the protected root credential for this instance, or explicit approval of a controlled recovery that accepts a narrowly scoped stop/restart procedure.

No password was read, reconstructed, guessed, or searched for outside authorized isolated metadata.

---

## 4. Database preservation risks and safeguards

| Risk | Safeguard |
|---|---|
| InnoDB crash recovery if the process is terminated | Never terminate; use only authenticated `SHUTDOWN`; verify PID exit and port release |
| Snapshot of a live data dir is inconsistent | Take any copy/checkpoint **only after** a confirmed clean shutdown |
| Accidental modification of grant tables | Recovery SQL must be limited to account creation/password reset and reviewed before execution |
| Mixing with XAMPP or development data | Every command must explicitly use the isolated executable, `my.ini`, datadir and `127.0.0.1:3307`; port 3306 must never be contacted |
| Config edits | Back up `my.ini` before any change; restore the approved hash `c4073c88…` afterwards |
| Credential leakage | Passwords only via echo-suppressed stdin or DPAPI; none in argv, env, SQL files, logs or reports |
| Wondershare conflict | Do not touch PID 13028 or port 8090 |

A non-destructive checkpoint copy of `C:\ApplyMate-Integration-Test\appdata\ApplyMate\database` to a uniquely named directory under `C:\ApplyMate-Integration-Test\evidence\` is recommended **before** any credential-recovery restart, and again after a clean shutdown. This requires owner approval and was not performed.

---

## 5. Recommended recovery sequence (NOT EXECUTED)

| Step | Operation | Target / executable | Expected result | Failure condition | Approval |
|---|---|---|---|---|---|
| 0 | Re-verify PID, path, start time, config hash, port owner | read-only commands from §1 | All values match | Any mismatch → stop | Read-only, already done |
| 1 | Obtain an administrative credential for this exact isolated instance from the owner, via a protected channel; do not place it in argv/env/files | owner-supplied, stdin only | Credential available in memory only | No credential → **stop; no safe path** | **Owner approval required** |
| 2 | Graceful stop: `mariadb-admin --host=127.0.0.1 --port=3307 -u root -p shutdown`, password via stdin | isolated `mariadb-admin.exe` | PID 13428 exits; port 3307 released | Any error → stop; do not force | **Owner approval required** |
| 3 | Verify shutdown: `Get-Process -Id 13428` and `Get-NetTCPConnection` port 3307 | read-only | Process absent; no listener | Process still present → stop, report identity | Read-only |
| 4 | Checkpoint copy of the isolated data dir to a unique path under `evidence\` | `Copy-Item -Recurse` (isolated only) | Complete copy; original untouched | Copy error → stop | **Owner approval required** |
| 5 | If step 1 credential is usable, create the shutdown account directly with the corrected helper path (`provision-db-accounts`, which already creates `applymate_shutdown`@`127.0.0.1` from the DPAPI password with only `SHUTDOWN`), or fix `MysqlShutdownSqlExecutor` to use `identity.port` and use `provision-db-shutdown-account` | isolated helper binary from `build-target` (current source build) | Account created; grants limited to `SHUTDOWN` | Any error → stop | **Owner approval required** |
| 6 | Verify grants via `verify-db-grants`; confirm probe still `USAGE` only and app account still scoped to `applymate.*` | isolated helper, admin password via stdin | `SHOW GRANTS` output matches §4 of P2 report | Unexpected privilege → report; no change | **Owner approval required** |
| 7 | Confirm DPAPI `db_shutdown` record retrieval and install binding via `provision-status` and helper-internal load | installed helper | `db_shutdown=present`, APP_KEY `stable` | Any mismatch → stop | Read-only |
| 8 | Final clean shutdown using the approved `shutdown-mariadb` command (now with a real account) | installed helper | PID exit, port release, config/credentials preserved | Failure → report exact identity, do not force | **Owner approval required** |
| 9 | Return the service to Runtime Manager-controlled lifecycle in the later integration stage | `start` via IPC client | MariaDB relaunched from the verified isolated path on an allocated loopback port | Any identity mismatch → stop | **Separate stage** |

If step 1 cannot supply a usable credential, the alternative is the offline `--skip-grant-tables` recovery of §3, which still requires step 2 to be achieved first — therefore it is **not** a solution to the current circular dependency without owner direction.

---

## 6. Proposed commands — **NOT EXECUTED**

All lines below are documentation only. None was run.

```powershell
# Step 0 (read-only; equivalents were executed in this stage)
Get-Process -Id 13428 | Select-Object Id,Path,StartTime
Get-NetTCPConnection -State Listen | Where-Object LocalPort -eq 3307
Get-FileHash -Algorithm SHA256 'C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini'

# Step 2 — graceful stop; password supplied only via protected stdin
# $adminPw = <owner-provided protected input>
# $adminPw | & 'C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mariadb-admin.exe' `
#     --host=127.0.0.1 --port=3307 -u root -p shutdown

# Step 3 — verification (read-only)
# Get-Process -Id 13428 -ErrorAction SilentlyContinue
# Get-NetTCPConnection -State Listen | Where-Object LocalPort -eq 3307

# Step 4 — checkpoint (requires approval; only after confirmed clean stop)
# Copy-Item -Recurse 'C:\ApplyMate-Integration-Test\appdata\ApplyMate\database' `
#   'C:\ApplyMate-Integration-Test\evidence\mariadb-checkpoint-<runid>'

# Step 5 — corrected account provisioning (requires approval)
# <build-target>\applymate-runtime-manager.exe provision-db-accounts `
#   --state-dir <isolated-state> --admin-username root `
#   --username applymate_app --database applymate    # admin password via stdin

# Step 6 — privilege verification (requires approval)
# <build-target>\applymate-runtime-manager.exe verify-db-grants `
#   --state-dir <isolated-state> --admin-username root

# Step 8 — approved shutdown after account exists (requires approval)
# <installed-helper>\ApplyMate.RuntimeManager.exe shutdown-mariadb `
#   --state-dir <isolated-state>
```

No `--skip-grant-tables`, `--init-file`, SQL `ALTER USER`, password reset, or second-instance command is proposed for execution while PID 13428 is alive.

---

## 7. Operations requiring separate owner approval

1. Supplying or authorizing retrieval of an administrative credential for the isolated instance.
2. Any graceful stop, restart, SQL account change or config edit.
3. Checkpoint copy of the database directory.
4. Correcting the legacy `provision-db-shutdown-account` port behavior (source change) if that route is chosen instead of `provision-db-accounts`.
5. Any offline `--skip-grant-tables`/`--init-file` recovery.
6. Re-entering the Runtime Manager lifecycle in Stage 3C-5X.

---

## 8. Confirmation of no state change

- PID 13428 was inspected only; it is still running with the same path and start time.
- Port 3307 is still bound by PID 13428; port 8090/PID 13028 untouched.
- No SQL, login, shutdown, signal, restart, service, file copy, config edit, credential or source change was made.
- No backup or temporary file was created.
- No database record, account or privilege was read via authentication or modified.
- Error log and config were read only; no credential value was printed.
- APP_KEY, DPAPI records, `.env` and Laravel config cache were not touched.
- Git: staged 0, tracked modified 18 (pre-existing source edits from P2), untracked 39,090; HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, reset, stash or checkout.

---

## 9. Decision

**READ-ONLY PLAN COMPLETE.**

A version-specific, supported recovery procedure is documented, with the critical constraint made explicit: authenticated `SHUTDOWN` is the only integrity-preserving mechanism for this instance, and it is blocked until an administrative credential is restored. All proposed commands are marked NOT EXECUTED. The MariaDB process and all database data remain unchanged.
