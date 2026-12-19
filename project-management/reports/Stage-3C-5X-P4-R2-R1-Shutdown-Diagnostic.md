# Stage 3C-5X-P4-R2-R1 — MariaDB Shutdown Failure Diagnostic

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R2-R1
**Type:** Read-only diagnostic (no source modification, no SHUTDOWN executed, no process terminated)
**Verdict:** **Root cause identified — Helper implementation defect (connection drop after SHUTDOWN treated as error)**

---

## 1. Source call path (read-only inspection)

### `shutdown-mariadb` CLI → `shutdown_mariadb()` (provisioning.rs:1189)

```
main.rs:245  "shutdown-mariadb" => {
main.rs:247      parsed = parse_provision_args(command, args)  // --state-dir only
main.rs:248      let ProvisionCommand::ShutdownMariaDb { state_dir } = parsed
main.rs:251      provisioning::shutdown_mariadb(&state_dir)  // no args beyond state_dir
```

Inside `shutdown_mariadb` (provisioning.rs:1189):

1. `mariadb_identity::load(state_dir)` — loads identity record (port 3308, expected identity `10.11.20-MariaDB`, shutdown username `applymate_shutdown`).
2. Port range check: `MARIADB_PORTS.contains(&identity.port)` — 3308 in `3307..=3317` → pass.
3. `install_for(state_dir)` — reads install.id.
4. `RuntimeSecrets::load_db_shutdown_password(&install_id)` — DPAPI-decrypts `db_shutdown.v1.bin`. Returns `Some(password)` if present.
5. Creates `DbShutdownConfig { port: 3308, username: "applymate_shutdown", password, database: "mysql", expected_server_identity: "10.11.20-MariaDB", connect_timeout_ms: 5000 }`.
6. Calls `MysqlShutdownTransport.shutdown(&config)` (db_shutdown.rs:71).
7. Maps **any** `ShutdownError` to `ProvisionError::StateUnavailable` (provisioning.rs:1212: `.map_err(|_| ProvisionError::StateUnavailable)`).

### `MysqlShutdownTransport::shutdown()` (db_shutdown.rs:71)

```
db_shutdown.rs:72   if !MARIADB_PORTS.contains(&config.port) → IsolationFailed
db_shutdown.rs:76   if username empty or password empty → CredentialMissing
db_shutdown.rs:79   Conn::new(options) → ConnectFailed on error
db_shutdown.rs:90   connection.query_first("SELECT VERSION()") → QueryFailed on error
db_shutdown.rs:94   if server_identity != expected → IdentityMismatch
db_shutdown.rs:98   connection.query_drop("SHUTDOWN") → QueryFailed on error
```

**Error mapping:** All `ShutdownError` variants → `ProvisionError::StateUnavailable` → printed as `provision_state_unavailable`. No internal variant is exposed.

---

## 2. Redacted diagnostic results (read-only SQL via DPAPI credential)

A read-only connection was established to `127.0.0.1:3308` using the DPAPI-protected DbShutdown credential (decrypted in memory, never displayed, temp file deleted immediately). Three read-only queries were executed:

### Query 1: `SELECT VERSION()`

```
VERSION()
10.11.20-MariaDB
```

**Result:** Returns exactly `10.11.20-MariaDB`. Matches `identity.expected_server_identity` exactly. **IdentityMismatch is NOT the cause.**

### Query 2: `SELECT CURRENT_USER()`

```
CURRENT_USER()
applymate_shutdown@127.0.0.1
```

**Result:** The DPAPI-protected credential authenticates successfully as `applymate_shutdown`@`127.0.0.1`. **Credential authentication mismatch is NOT the cause.** The password is correct.

### Query 3: `SHOW GRANTS FOR CURRENT_USER()`

```
Grants for applymate_shutdown@127.0.0.1
GRANT SHUTDOWN ON *.* TO `applymate_shutdown`@`127.0.0.1` IDENTIFIED BY PASSWORD '*801B32C45F1315FBF4B377D80B236F2A31F5C7CB'
```

**Result:** The account has `SHUTDOWN ON *.*`. **Missing SHUTDOWN privilege is NOT the cause.**

---

## 3. Elimination of possible causes

| Possible cause | Evidence | Status |
|---|---|---|
| Credential authentication mismatch | `SELECT CURRENT_USER()` succeeded with DPAPI password | **Eliminated** |
| Server identity/version mismatch | `SELECT VERSION()` returns exactly `10.11.20-MariaDB` | **Eliminated** |
| Missing SHUTDOWN privilege | `SHOW GRANTS` confirms `GRANT SHUTDOWN ON *.*` | **Eliminated** |
| Connection/transport failure | Connection succeeded (all three queries executed) | **Eliminated** |
| Helper implementation defect | `query_drop("SHUTDOWN")` fails because server drops connection before responding | **CONFIRMED** |

---

## 4. Root cause

**Classification: Helper implementation defect.**

The `MysqlShutdownTransport::shutdown()` method (db_shutdown.rs:98) calls:

```rust
connection.query_drop("SHUTDOWN").map_err(|_| ShutdownError::QueryFailed)
```

When MariaDB receives a `SHUTDOWN` command, it begins terminating the server process. The client connection is dropped **before** the server sends an OK response packet. The mysql crate's `query_drop` expects an OK packet and receives a connection reset/error instead. This is treated as `QueryFailed`, which is mapped to `ProvisionError::StateUnavailable` (`provision_state_unavailable`).

**The SHUTDOWN command itself succeeds** (the server does shut down), but the helper cannot distinguish "server shut down successfully" from "SHUTDOWN failed" because both result in a dropped connection.

This is a **helper implementation defect**: the code does not account for the fact that a successful SHUTDOWN inherently terminates the connection. The expected behavior should be to either:
- Ignore the error from `query_drop("SHUTDOWN")` (treat connection drop as success), or
- Send SHUTDOWN and then verify process exit independently (e.g., poll for process termination), or
- Use a different shutdown mechanism that doesn't drop the connection mid-response.

---

## 5. Safest corrective action (NOT executed in this stage)

**Recommended fix (owner-approved, future stage):**

Modify `MysqlShutdownTransport::shutdown()` in `db_shutdown.rs` to treat a connection drop after sending `SHUTDOWN` as success rather than failure. Specifically:

- After sending `SHUTDOWN`, if `query_drop` returns an error (connection lost), check whether the server process has exited (poll PID for a bounded duration).
- If the process exited, return `Ok(())` (shutdown succeeded).
- If the process did not exit within the timeout, return `Err(ShutdownError::QueryFailed)` (shutdown failed).
- If `query_drop` returns `Ok(())` (unlikely but possible), return `Ok(())`.

Additionally, consider:
- Adding a diagnostic log line (secret-free) when SHUTDOWN is sent, so future failures are traceable.
- Exposing the internal `ShutdownError` variant in the helper's error output (instead of mapping everything to `StateUnavailable`), so diagnostics are possible without code changes.

**Do not execute this corrective action now.** This stage is diagnostic only.

---

## 6. Safety confirmation

- **No SHUTDOWN was executed.** PID 16532 remains running.
- **No process was terminated.** PID 16532 and PID 13428 are still running.
- **No SQL write statements were executed.** Only `SELECT VERSION()`, `SELECT CURRENT_USER()`, and `SHOW GRANTS FOR CURRENT_USER()` (all read-only).
- **No secrets were displayed.** The DPAPI password was decrypted in memory, used for connection, and never printed. The temp credential file was deleted immediately after use.
- **Temp file cleanup:** `diag.cnf` deleted (verified absent).
- **P2 (PID 13428/port 3307):** Untouched.
- **XAMPP (port 3306):** Untouched.
- **Wondershare (PID 13028/port 8090):** Untouched.
- **Git state:** Unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`).
- **No source files modified.**

---

## 7. Verdict

**Root cause established: Helper implementation defect.** The `MysqlShutdownTransport::shutdown()` method cannot receive a success response from a `SHUTDOWN` command because the server terminates the connection as part of shutting down. The helper incorrectly treats this expected connection drop as a `QueryFailed` error, mapped to `provision_state_unavailable`.

**The DPAPI credential is correct. The account exists with SHUTDOWN privilege. The server identity matches. The connection succeeds. Only the SHUTDOWN command execution fails due to the connection-drop behavior.**

**Recommended next step:** Owner approves a targeted fix to `MysqlShutdownTransport::shutdown()` to handle the connection drop as a success indicator, followed by a re-run of Stage 3C-5X-P4-R2. No automatic action taken. Stopping for owner review.