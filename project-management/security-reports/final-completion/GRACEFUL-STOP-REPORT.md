# Graceful Stop Report — Failed ApplyMate Instance

**Date:** 2026-12-12
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Target instance:** Runtime Manager PID **8436**, MariaDB PID **7188** (port **3313**)
**Scope:** Supported graceful stop attempt only. No force termination, no rollback, no data edits.

## Verdict

**BLOCKED — graceful stop was not possible; no process was stopped.**

The Runtime Manager control pipe authenticated successfully, but its `stop` command returned `STOP_BLOCKED` (`exit 3`, “stop prerequisites unavailable”). Per the approved instruction, the attempt was halted there. No `taskkill /F`, `Stop-Process`, End Task, `TerminateProcess`, or force operation was used. PID 8436 and PID 7188 are still running.

---

## 1. Preconditions (all PASS)

| Check | Observed | Result |
|---|---|---|
| PID 8436 | `ApplyMate.RuntimeManager.exe`, created `2026-12-12 11:10:18`, installed path `C:\p16\localappdata9\Programs\ApplyMate` | PASS |
| PID 8436 command line | `…\ApplyMate.RuntimeManager.exe serve --state-dir C:\Users\Admin\AppData\Roaming\ApplyMate\runtime-state --install-root C:\p16\localappdata9\Programs\ApplyMate --user-data-root C:\Users\Admin\AppData\Roaming\ApplyMate` | PASS |
| PID 7188 | `mysqld.exe`, created `2026-12-12 11:10:19`, installed MariaDB path | PASS |
| PID 7188 command line | `…\runtime\mariadb\bin\mysqld.exe --defaults-file=C:\Users\Admin\AppData\Roaming\ApplyMate\mariadb\my.ini --console` | PASS |
| Port 3313 owner | `7188` (127.0.0.1:3313 LISTEN) | PASS |
| XAMPP MySQL | PID **3208**, port **3306** LISTEN | PASS, untouched |
| Git | HEAD `c4231ed…`, porcelain 256, staged 0 | PASS |

## 2. Supported protocol attempt

Tool: `installer/src/packaging/runtime_pipe_client.ps1` (the existing authenticated APPLYRM2 named-pipe client; token and session are read from the state directory and never printed).

### 2.1 `status` (read-only)

- Exit code: **0**
- Code: **OK**
- Server data (non-secret): `runtime_state=stopped`, `lifecycle_state=stopped`, `ready=false`, `commands=[]`
- Readiness roles reported: MariaDB `3307` (not registered), Laravel `8080` (not registered), Python worker `8100` (not registered)

The reported MariaDB port `3307` does not match the live MariaDB port `3313`, and no registered plan/control identity is present. This is consistent with the RM having been launched by the old orchestrator as a helper rather than through its own controlled Start lifecycle.

### 2.2 `stop` (supported graceful command)

- Exit code: **3**
- Code: **STOP_BLOCKED**
- Message: **“stop prerequisites unavailable”**
- Data length: 148 (the client deliberately does not print stop data)
- Server-side branch: the missing `control_credential_or_plan_unavailable` path in `stop_response` — no plan/control identity was available, so the shutdown lifecycle was never entered.

## 3. Per-PID stop result

| PID | Process | Stop attempted | Result | Exit code | Final state |
|---|---|---|---|---|---|
| 8436 | `ApplyMate.RuntimeManager.exe` | Yes (via pipe `stop`) | **STOP_BLOCKED — not stopped** | Pipe client exit **3** | **ALIVE**, created 11:10:18 |
| 7188 | `mysqld.exe` (ApplyMate, 3313) | Yes (via pipe `stop`) | **STOP_BLOCKED — not stopped** | Pipe client exit **3** | **ALIVE**, created 11:10:19 |
| 3208 | `mysqld.exe` (XAMPP, 3306) | No (out of scope) | Untouched | — | **ALIVE**, created 10:51:20 |

No process exit code exists for 8436/7188 because neither process was stopped. The only executed stop exit code is the pipe client’s **3**.

## 4. Why graceful stop is blocked

The Runtime Manager `stop` lifecycle is graceful by design (MariaDB SQL `SHUTDOWN`, Worker/Laravel drain, identity and activity rechecks; no forced termination). However, this orphaned helper has no registered startup plan, runtime-control credential, or matching MariaDB shutdown identity. The server therefore rejects the request before entering the stop lifecycle:

- `ports[0]` candidate is the default `3307`, while the live MariaDB is on `3313`.
- `control_credential_or_plan_unavailable` prevents the core shutdown path.

The RM `serve` process has no self-exit command in the protocol allowlist; only `hello`, `ping`, `status`, `health`, `logs`, `preflight`, `start`, and `stop` are accepted, and `stop` does not terminate the helper itself.

The remaining cleanup path is the old orchestrator’s `stop`, which stops MariaDB via SQL shutdown but terminates the helper through identity-verified `TerminateProcess`. That is a force termination and was **not** used under the current prohibition.

## 5. Post-attempt state (unchanged)

- PID **8436** — ALIVE, same creation time and command line.
- PID **7188** — ALIVE, same creation time and command line.
- Port **3313** — still LISTEN, owner **7188**.
- Ports **8080 / 8100** — free.
- XAMPP PID **3208**, port **3306** — ALIVE, untouched.
- `startup-status.json` — unchanged: 579 B, mtime `2026-12-12T11:11:56.7412110+06:00`, SHA `E693339BAF001FD31BF5030867216AFAB7B31CFFDB55670C92FB24054333F0E6`.
- `helper.log` — grew to 3,039,244 B (normal RM logging; not manually edited).
- Real datadir `%APPDATA%\ApplyMate\database` — present, mtime `2026-12-12T11:10:20`; no delete or manual edit.
- DPAPI secrets / tokens — not displayed, not modified.
- `C:\p16` and backup `C:\p16-backup-20261212-105546` — untouched.
- Git — HEAD `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`, porcelain **256**, staged **0**.
- No rollback, no commit.

## 6. Required next decision

Graceful pipe stop is exhausted. To remove the remaining PIDs, one of these is required:

1. **Explicit approval for the supported orchestrator stop**, understanding that it stops MariaDB via SQL shutdown but terminates PID 8436 through identity-verified `TerminateProcess` (a forced helper exit).
2. **User-side manual stop** of PID 8436 and PID 7188.
3. Leave the failed instance running.

No further stop action will be taken without explicit approval.

This report is untracked and was not committed.
