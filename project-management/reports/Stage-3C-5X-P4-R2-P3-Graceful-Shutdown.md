# Stage 3C-5X-P4-R2 — Controlled P3 MariaDB Graceful Shutdown

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R2
**Type:** Authenticated graceful shutdown of isolated P3 MariaDB
**Verdict:** **FAIL — authenticated SQL SHUTDOWN returned `provision_state_unavailable`; no process was terminated**

---

## 1. Preflight verification (read-only)

### 1.1 PID 16532 identity

| Check | Value | Match |
|---|---|---|
| PID | 16532 | Expected |
| Process name | mysqld | Expected |
| Executable path | `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe` | Expected |
| Process start time | 2026-11-21 12:46:01 PM | Expected |
| Command line | `--defaults-file=C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` | Expected |
| File version | 10.11.20.0 | Expected |
| Port 3308 owner | PID 16532 | Expected |
| Port 3308 bind address | `127.0.0.1` | Expected |

### 1.2 Runtime Manager and identity

| Check | Result |
|---|---|
| Helper SHA-256 | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` (match) |
| Identity port | 3308 |
| Shutdown username | `applymate_shutdown` |
| Expected server identity | `10.11.20-MariaDB` |
| Config path | `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` |
| Install root | `C:\ApplyMate-Integration-Test\install` |
| User-data root | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` |
| DbShutdown credential | Present (`db_shutdown.v1.bin`, 489 bytes) |
| DbAdmin credential | Present (`db_admin.v1.bin`, 454 bytes) |

### 1.3 Protected environment isolation

| Resource | Status |
|---|---|
| P2 MariaDB PID 13428 (port 3307) | Running, untouched |
| XAMPP MariaDB (port 3306) | Running, untouched |
| Wondershare PID 13028 (port 8090) | Running, untouched |

---

## 2. Shutdown attempt

### Command used

```
ApplyMate.RuntimeManager.exe shutdown-mariadb --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state
```

### Result

```
runtime-manager error: provision_state_unavailable
EXIT=1
```

**The authenticated SQL SHUTDOWN command failed with `provision_state_unavailable`.**

The `shutdown_mariadb` function (provisioning.rs:1189) internally:
1. Loads and validates identity (port 3308, in approved range) — expected to pass.
2. Loads install ID — expected to pass (present).
3. Loads DbShutdown password from DPAPI — expected to pass (record present).
4. Creates `DbShutdownConfig` (port 3308, username `applymate_shutdown`, expected identity `10.11.20-MariaDB`).
5. Calls `MysqlShutdownTransport.shutdown()` which:
   - Checks port in `MARIADB_PORTS` (3308 in `3307..=3317`) — expected pass.
   - Checks username/password non-empty — expected pass.
   - Connects to `127.0.0.1:3308` as `applymate_shutdown`.
   - Runs `SELECT VERSION()` and compares to `10.11.20-MariaDB`.
   - Runs `SHUTDOWN`.

Any failure in step 5 is mapped to `ProvisionError::StateUnavailable` (provisioning.rs:1212: `.map_err(|_| ProvisionError::StateUnavailable)`). The helper does not expose which internal step failed (ConnectFailed, CredentialMissing, IdentityMismatch, QueryFailed, or IsolationFailed).

### Possible causes (not conclusively determined)

1. **Password mismatch:** The DPAPI-stored DbShutdown password may not match the actual `applymate_shutdown`@`127.0.0.1` account password in MariaDB. This could occur if the account was created with a different password during an earlier provisioning stage and the DPAPI record was not updated. The `provision_db_accounts` command (R7-R3) created the account using the DPAPI password, but `CREATE USER IF NOT EXISTS` in later stages does not update an existing password.
2. **Identity mismatch:** `SELECT VERSION()` on this MariaDB build may return a string with a suffix (e.g., `10.11.20-MariaDB-1:...`) that does not exactly equal `10.11.20-MariaDB`.
3. **Query failure:** The `SHUTDOWN` SQL statement may fail due to insufficient privileges or a server-side restriction.

The exact internal cause is not exposed by the helper's error mapping. Direct SQL connection to diagnose is prohibited by stage boundaries.

---

## 3. Exit confirmation

| Check | Result |
|---|---|
| PID 16532 alive after command | **Yes** (still running) |
| Port 3308 owner after command | **PID 16532** (unchanged) |
| Process start time | Unchanged (12:46:01 PM) |
| MariaDB data directory | Intact (not modified) |

**The MariaDB process did NOT exit. The shutdown was not successful.**

---

## 4. Safety confirmation

- **No process was terminated.** PID 16532 is still running.
- **No force termination was used.** No `taskkill`, `Stop-Process`, or termination API was invoked.
- **No fallback was attempted.** Per stage boundaries, no alternative termination method was used.
- **P2 (PID 13428/port 3307):** Untouched, still running.
- **XAMPP (port 3306):** Untouched.
- **Wondershare (PID 13028/port 8090):** Untouched.
- **No database content, schema, credential, or configuration was modified.**
- **No secrets were displayed.**
- **Git state:** Unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`).

---

## 5. Verdict

**FAIL.** The authenticated SQL SHUTDOWN mechanism (`shutdown-mariadb`) returned `provision_state_unavailable` and did not terminate PID 16532. The MariaDB instance remains running on port 3308.

### Required owner-approved next actions

1. **Do not retry** the shutdown command with alternate arguments or source changes (per stage boundaries).
2. **Owner must decide** one of:
   a. **Approve a diagnostic step** to determine the exact failure cause (e.g., checking whether `applymate_shutdown`@`127.0.0.1` can authenticate, or whether `SELECT VERSION()` matches the expected identity string). This would require a narrowly scoped, owner-approved read-only SQL query.
   b. **Approve a credential re-provisioning** for the DbShutdown account if a password mismatch is suspected (using `provision-db-shutdown-account` or `replace-db-admin`-style flow, owner-approved).
   c. **Accept the running instance** and proceed with the live Start → Stop test using the Runtime Manager's full lifecycle (which would attempt to start a second MariaDB — likely to fail on port conflict, but the Runtime Manager's preflight might detect the existing process).
3. **No automatic retry or advancement.** Stopping for owner review. No service was started. No process was terminated. No Tauri integration was initiated.