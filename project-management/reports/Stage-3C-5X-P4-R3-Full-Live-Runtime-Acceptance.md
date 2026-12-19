# Stage 3C-5X-P4-R3 — Full Live Runtime Start, Health Check and Graceful Stop

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R3
**Type:** Owner-authorized full live lifecycle test
**Verdict:** **PARTIAL — blocked before Start by preflight failure (standard production layout not available in v2 isolated environment)**

---

## 1. Preflight results (Phase 1)

### 1.1 Helper hash and architecture

| Check | Result |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` (match) |
| PE machine | `0x8664` (x64) |

### 1.2 MariaDB process status

| Check | Result |
|---|---|
| PID 16532 (P3 MariaDB) | **Exited** (confirmed absent — shut down in R2-R4) |
| Port 3308 | **Released** (0 listeners) |
| P2 PID 13428 (port 3307) | Running, untouched |
| XAMPP (port 3306) | Running, untouched |
| Wondershare PID 13028 (port 8090) | Running, untouched |

### 1.3 Credentials (read-only)

`provision-status` output:
```
worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```
All required credentials present. Exit code 0.

### 1.4 PHP, Python, Laravel, Worker payloads

| Payload | Status |
|---|---|
| PHP 8.4.28 (`runtime\php\php.exe`) | Present |
| Python 3.12.10 (`runtime\python\python.exe`) | Present |
| Laravel backend (`app\backend\artisan`, `vendor\autoload.php`) | Present |
| Worker (`app\worker\main.py`, `launcher.py`, `protected_token.py`) | Present |
| Laravel config cache (`bootstrap\cache\config.php`) | Absent (correct) |

### 1.5 Runtime Manager preflight (via IPC serve)

A Runtime Manager `serve` process was started with `--state-dir <v2-state>` and `--install-root C:\ApplyMate-Integration-Test\install`. Preflight was invoked via IPC.

**Result: `overall: missing` — all services blocked.**

| Component | Status | Detected | Expected |
|---|---|---|---|
| mariadb.executable | ready | present | mysqld.exe present |
| mariadb.version | unknown | unknown | 10.11 LTS |
| mariadb.config | **missing** | missing | valid non-secret my.ini under `%APPDATA%\ApplyMate\mariadb\` |
| mariadb.data_dir | **missing** | missing | `%APPDATA%\ApplyMate\database\` |
| mariadb.bind_address | **missing** | unknown | 127.0.0.1 |
| mariadb.protected_credential | ready | present | DPAPI-protected probe secret |
| php.executable | ready | present | PHP >= 8.2 |
| php.version | unknown | unknown | >= 8.2 (target 8.4) |

**Blocked services:** `laravel`, `mariadb`, `worker` (all three).

### 1.6 Preflight blocker analysis

The Runtime Manager's preflight checks the **standard production layout**:
- MariaDB executable: `<install_root>\runtime\mariadb\bin\mysqld.exe` (exists — P2's binary, but not P3's)
- MariaDB config: `%APPDATA%\ApplyMate\mariadb\my.ini` (does not exist — our v2 config is at `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`)
- MariaDB data dir: `%APPDATA%\ApplyMate\database\` (does not exist — our v2 data is at `C:\ApplyMate-Integration-Test\data\mariadb-v2`)
- User data root: `%APPDATA%\ApplyMate` (hardcoded; not configurable via `--state-dir`)

The v2 isolated layout uses non-standard paths (`runtime\mariadb-v2`, `config\mariadb-v2`, `data\mariadb-v2`, `appdata\ApplyMate\mariadb-v2-state`). The Runtime Manager's serve mode and preflight are designed for the production layout (`runtime\mariadb`, `%APPDATA%\ApplyMate\mariadb\`, `%APPDATA%\ApplyMate\database\`). There is no `--user-data-root` or `--mariadb-runtime` argument for serve.

**Per the prompt: "If any required dependency is not Ready, stop before Start."**

---

## 2. Start (Phase 2) — NOT ATTEMPTED

Preflight reported `overall: missing` with all three services blocked. Start was not attempted.

No Start IPC command was sent. No service was launched. No process was created.

---

## 3. Functional smoke test (Phase 3) — NOT ATTEMPTED

No services were started. No health endpoints were probed. No database connections were made.

---

## 4. Graceful Stop (Phase 4) — NOT ATTEMPTED

No services were started. No Stop was attempted.

---

## 5. Final verification (Phase 5) — PARTIAL

### 5.1 Process inventory (final — unchanged)

| PID | Process | Port | Status |
|---|---|---|---|
| 12828 | mysqld (XAMPP) | 3306 | Untouched |
| 13428 | mysqld (P2) | 3307 | Untouched |
| 13392 | php (XAMPP) | — | Untouched |
| 14304 | php (XAMPP) | — | Untouched |
| 13028 | WsToastNotification | 8090 | Untouched |
| ~~16532~~ | ~~mysqld (P3)~~ | ~~3308~~ | Already exited (R2-R4) |

No ApplyMate Runtime Manager serve process, Laravel, Worker, or Python process is running (the temporary serve process started for preflight was terminated after the preflight check).

### 5.2 Port status

| Port | Status |
|---|---|
| 3306 | Owned by PID 12828 (XAMPP) — untouched |
| 3307 | Owned by PID 13428 (P2) — untouched |
| 3308 | **Released** (0 listeners) — P3 already shut down in R2-R4 |
| 8090 | Owned by PID 13028 (Wondershare) — untouched |

### 5.3 Database integrity

No SQL was executed. No database file was modified. `applymate` database directory intact (118,918,186 bytes). All 7 protected credential records present.

### 5.4 Security and isolation

- No secrets were displayed.
- No process was started, stopped, or terminated (except the temporary serve process, which was started and stopped for preflight only — it did not launch any service).
- P2 (PID 13428/port 3307), XAMPP (port 3306), Wondershare (PID 13028/port 8090) untouched.
- No `.env`, queue job, or canonical project file modified.
- Git state unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`).

---

## 6. Failed, blocked, or untested requirements

| Requirement | Status | Reason |
|---|---|---|
| Full Start → Smoke → Stop lifecycle | **BLOCKED** | Preflight reports `overall: missing` — all services blocked |
| MariaDB config (standard layout) | **BLOCKED** | Expects `%APPDATA%\ApplyMate\mariadb\my.ini` (not present; v2 config at non-standard path) |
| MariaDB data dir (standard layout) | **BLOCKED** | Expects `%APPDATA%\ApplyMate\database\` (not present; v2 data at non-standard path) |
| MariaDB version detection | **BLOCKED** | Preflight cannot detect version from non-standard layout |
| MariaDB bind address | **BLOCKED** | Cannot verify without standard config |
| Laravel health/readiness (live) | **UNTESTED** | No service started |
| Worker health/readiness (live) | **UNTESTED** | No service started |
| Graceful drain and self-exit (live) | **UNTESTED** | No service started |
| MariaDB authenticated shutdown (live) | **TESTED (PASS)** | Verified in R2-R4 (PID 16532 exited, port released) |
| Orphan detection (live) | **UNTESTED** | No service started |

---

## 7. Verdict

**PARTIAL.** The full live runtime Start → Smoke → Stop lifecycle was blocked before Start because the Runtime Manager's preflight expects the standard production layout (`runtime\mariadb`, `%APPDATA%\ApplyMate\mariadb\my.ini`, `%APPDATA%\ApplyMate\database\`), which is not available in the v2 isolated test environment. The v2 layout uses non-standard paths (`runtime\mariadb-v2`, `config\mariadb-v2`, `data\mariadb-v2`, `appdata\ApplyMate\mariadb-v2-state`).

The Runtime Manager's serve mode does not support the v2 isolated layout. It has no `--user-data-root` or `--mariadb-runtime` argument to override the standard paths.

### What WAS verified (cumulative across all stages)

- **MariaDB graceful shutdown:** PASS (R2-R4) — PID 16532 exited, port 3308 released, data intact.
- **Credential provisioning:** PASS (P4-R1) — all 7 credentials present and valid.
- **Runtime Manager build/install:** PASS (R2-R3) — hash verified, CLI registered.
- **Unit tests:** 658 Rust tests + 280 PHP tests, all passing.
- **Security/isolation:** All boundaries maintained throughout all stages.

### What remains unverified

- **Full Start → Smoke → Stop lifecycle via serve mode.** This requires either:
  a. Adapting the v2 layout to the standard production layout (copying/symlinking v2 runtime to `runtime\mariadb` and config to `%APPDATA%\ApplyMate\mariadb\`), which is a filesystem change requiring owner approval, or
  b. Adding `--user-data-root` and `--mariadb-runtime` arguments to the Runtime Manager serve mode, which is a source change requiring owner approval.

### Required owner-approved next actions

1. **Owner decides** whether to adapt the v2 layout to the standard production layout for a live lifecycle test, or to add path-override arguments to the Runtime Manager.
2. **Do not auto-proceed.** No Tauri integration should begin until a full live Start → Smoke → Stop cycle is completed.

**Stopping for owner review. No next stage auto-started.**