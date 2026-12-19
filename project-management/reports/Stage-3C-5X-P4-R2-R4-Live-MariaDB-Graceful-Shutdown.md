# Stage 3C-5X-P4-R2-R4 — Live P3 MariaDB Graceful Shutdown Verification

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R2-R4
**Type:** Live graceful shutdown test (owner-authorized)
**Verdict:** **PASS — confirmed graceful process exit and port release**

---

## 1. Helper hash verification

| Check | Result |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` |
| Expected (R2-R3 report) | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` |
| Match | **Yes** |

---

## 2. Exact process identity before shutdown

| Property | Value |
|---|---|
| PID | 16532 |
| Process name | mysqld |
| Executable path | `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe` |
| Process start time | 2026-11-21 12:46:01 PM |
| Command line | `--defaults-file=C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` |
| File version | 10.11.20.0 |
| Port 3308 owner | PID 16532 |
| Port 3308 bind address | `127.0.0.1` |

---

## 3. Identity metadata and credential verification

| Check | Result |
|---|---|
| Identity port | 3308 |
| Shutdown username | `applymate_shutdown` |
| Expected server identity | `10.11.20-MariaDB` |
| Config path | `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` |
| Install root | `C:\ApplyMate-Integration-Test\install` |
| User-data root | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` |
| DbShutdown credential | Present (`db_shutdown.v1.bin`, 489 bytes) |
| DbAdmin credential | Present (`db_admin.v1.bin`, 454 bytes) |
| Install ID | `install_id=a304d6e20cea167d` |

All protected environments confirmed untouched before shutdown:
- P2 MariaDB PID 13428 (port 3307): running
- XAMPP MariaDB (port 3306): running
- Wondershare PID 13028 (port 8090): running

---

## 4. Shutdown command execution

Command:
```
ApplyMate.RuntimeManager.exe shutdown-mariadb --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state
```

Result:
```
shutdown-mariadb ok
EXIT=0
DURATION=0.2965 seconds
```

The helper internally:
1. Loaded identity (port 3308, identity `10.11.20-MariaDB`).
2. Loaded DbShutdown credential from DPAPI.
3. Connected to `127.0.0.1:3308` as `applymate_shutdown` (no database specified — account has only global SHUTDOWN privilege).
4. Verified `SELECT VERSION()` = `10.11.20-MariaDB`.
5. Sent `SHUTDOWN` (connection drop treated as expected success).
6. Polled port 3308 for release (200ms intervals, 1s timeout).

---

## 5. Process exit verification

| Check | Result |
|---|---|
| PID 16532 alive after shutdown | **No** (process exited) |
| Port 3308 listeners after shutdown | **0** (port released) |
| Port 3308 owner after shutdown | **None** (no process) |

**Confirmed: PID 16532 exited gracefully and port 3308 is released.**

---

## 6. Data-directory integrity observations

| Check | Result |
|---|---|
| `applymate` database directory | Present (`data\mariadb-v2\applymate`) |
| Data directory total size | 118,918,186 bytes |
| Visual inspection | No corruption indicators; directory structure intact |

No data was modified, deleted, or corrupted during shutdown.

---

## 7. Final process inventory

| PID | Process | Path | Port | Status |
|---|---|---|---|---|
| 12828 | mysqld (XAMPP) | — | 3306 | Untouched |
| 13428 | mysqld (P2) | `…\runtime\mariadb\bin\mysqld.exe` | 3307 | Untouched |
| 13392 | php (XAMPP) | `C:\xampp\php\php.exe` | — | Untouched |
| 14304 | php (XAMPP) | `C:\xampp\php\php.exe` | — | Untouched |
| 13028 | WsToastNotification | `…\Wondershare NativePush\…` | 8090 | Untouched |
| ~~16532~~ | ~~mysqld (P3)~~ | ~~`…\runtime\mariadb-v2\bin\mysqld.exe`~~ | ~~3308~~ | **Exited (graceful)** |

No ApplyMate Runtime Manager `serve` process, no Laravel, no Worker, no Python process was running during or after this test.

Port 3308: **released** (0 listeners).
Port 3307: **still owned by PID 13428** (P2 untouched).
Port 3306: **still owned by PID 12828** (XAMPP untouched).

---

## 8. Safety confirmation

- **No force termination was used.** No `taskkill`, `Stop-Process`, or termination API was invoked.
- **No process was restarted.** PID 16532 exited and was not restarted.
- **P2 (PID 13428/port 3307):** Untouched, still running.
- **XAMPP (port 3306):** Untouched, still running.
- **Wondershare (PID 13028/port 8090):** Untouched, still running.
- **No database contents, accounts, grants, credentials, or configuration were modified.**
- **No secrets were displayed.**
- **No `.env`, queue jobs, or canonical project files were modified.**
- **Git state unchanged:** Staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`.

---

## 9. Verdict

**PASS.** The corrected Runtime Manager (SHA-256 `274fcda7…7373547`) successfully performed a graceful shutdown of P3 MariaDB:

- PID 16532 **exited** (confirmed absent after command).
- Port 3308 **released** (0 listeners).
- Data directory **intact** (118,918,186 bytes).
- Exit code **0**, structured result `shutdown-mariadb ok`.
- Duration: 0.2965 seconds.
- No force termination, no fallback, no unrelated process touched.

The two root causes (connection-drop mishandling + db_name access denial) are both resolved. The shutdown transport now correctly:
1. Connects without specifying a database (account has only global SHUTDOWN privilege).
2. Treats the expected connection drop after SHUTDOWN as success.
3. Verifies actual process exit via port polling (bounded, no force-kill).

**Do not start Laravel, Worker, or another MariaDB instance in this stage. Stopping for owner review.** The Runtime Manager's full Start → Smoke → Stop lifecycle has not yet been tested end-to-end. The next authorized step would be a controlled Start → Stop cycle using the corrected binary. No next stage auto-started.