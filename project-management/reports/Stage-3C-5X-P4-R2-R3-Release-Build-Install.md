# Stage 3C-5X-P4-R2-R3 — Release Build and Install of Corrected Runtime Manager

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R2-R3
**Type:** Release build and install (no live execution, no process terminated)
**Verdict:** **PASS — corrected helper built and installed successfully**

---

## 1. Source verification

Source changes verified in R2-R2 (plus db_name fix):
- `runtime-manager/src/db_shutdown.rs` — `MysqlShutdownTransport::shutdown()` now treats `mysql::Error::IoError` (connection drop after SHUTDOWN) as `Ok(())`. Also, `db_name` is now conditionally set (None when empty) so the shutdown account (which has no database-level privileges) can connect.
- `runtime-manager/src/provisioning.rs` — `shutdown_mariadb` refactored into testable `shutdown_mariadb_with`; distinct error mapping; port-polling verification; new `DbShutdownStillRunning` variant; 10 new regression tests. Database field changed from `"mysql"` to empty string.
- `runtime-manager/src/server.rs` — `database` field changed from `"applymate"` to empty string (same root cause: shutdown account lacks DB-level access).
- `runtime-manager/src/stop_lifecycle.rs` — test config `database` changed to empty string.

Verification:
- Full Rust suite: **658 passed, 0 failed** (`--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

Root cause discovery: The `applymate_shutdown`@`127.0.0.1` account has only `SHUTDOWN ON *.*` (no database-level access). The Rust code specified `db_name(Some("mysql"))` (and server.rs used `"applymate"`), causing `ERROR 1044 (42000): Access denied ... to database`. This was the actual connection failure — not the SHUTDOWN connection drop. The connection-drop fix from R2-R2 is still necessary but was not the sole cause.

---

## 2. Cargo.lock verification

SHA-256: `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935` (unchanged). No dependency changes.

---

## 3. Build result

Command:
```
CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target
cargo build --offline --locked --release --target x86_64-pc-windows-msvc
```

Result: **Finished `release` profile [optimized] target(s) in 18.70s**

---

## 4. Release executable verification

| Property | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` |
| Size | 3,966,464 bytes |
| PE signature | `0x00004550` |
| PE machine | `0x8664` (x64) |
| Build timestamp | 2026-11-21 20:15:13 |

---

## 5. No running ApplyMate process

Verified: 0 ApplyMate Runtime Manager processes running. Safe to install.

---

## 6. Backup of existing installed executable

| Property | Value |
|---|---|
| Backup path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.20261121-201535.bak` |
| Backup SHA-256 | `e97783bfa22e11d8fb6e9e5d8c1c2223e617d09e31646e52ba6d5e3af7669226` (R2-R3 installed hash) |
| Backup size | 3,955,712 bytes |

Backup retained. No old backups deleted.

---

## 7. Install result

New executable copied to `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe`.

| Property | Value |
|---|---|
| Installed SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` |
| Build-target SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` |
| Match | **Yes** (byte-identical) |
| Size | 3,966,464 bytes |
| MTime | 2026-11-21 20:15:13 |

---

## 8. CLI verification

Help output confirms `shutdown-mariadb` command registration:
```
ApplyMate.RuntimeManager.exe shutdown-mariadb --state-dir <dir>
```

`provision-status` (read-only) confirms all credentials present:
```
provision-status worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```
Exit code: 0.

---

## 9. Safety confirmation

- **No process was started, stopped, or terminated.** PID 16532 (port 3308) and PID 13428 (port 3307) remain running with original start times.
- **No SQL was executed.** No connection was made to any MariaDB instance.
- **No DPAPI credentials were read or modified.**
- **No provisioning, shutdown, Start, or Stop command was run.**
- **P2 (PID 13428/port 3307):** Untouched.
- **XAMPP (port 3306):** Untouched.
- **Wondershare (PID 13028/port 8090):** Untouched.
- **No `.env`, database files, queue jobs, or canonical project files were modified.**
- **No old backups were deleted.**
- **Git state unchanged:** Staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`.
- **Cargo.lock unchanged:** SHA-256 `b429d824…e47935`.

---

## 10. Verdict

**PASS.** The corrected Runtime Manager (with both the SHUTDOWN connection-drop fix and the db_name removal fix) has been built in Release mode and installed. The installed executable hash matches the build-target hash. CLI help confirms `shutdown-mariadb` registration. All credentials remain present. No live execution, process termination, or database access occurred.

**Do not execute the live shutdown test in this stage. Stopping for owner review.** The next authorized step is Stage 3C-5X-P4-R2-R4 (live shutdown test with the corrected binary).