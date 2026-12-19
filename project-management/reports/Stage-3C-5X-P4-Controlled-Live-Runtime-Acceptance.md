# Stage 3C-5X-P4 — Controlled Live Runtime Acceptance Test

**Date:** 2026-11-21
**Stage:** 3C-5X-P4
**Type:** Owner-authorized controlled live integration test
**Verdict:** **PARTIAL — blocked before Start by missing prerequisites and an already-running protected MariaDB process**

---

## 1. Preflight results (Phase A)

### 1.1 Installed Runtime Manager verification

| Check | Result |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` (exact match) |
| PE architecture | `0x00004550` / `0x8664` (Windows x64) |
| Size | 3,966,464 bytes |
| MTime | 2026-11-21 17:54:53 |
| Build target | Byte-identical (`8bbc3834…6bec46c`) |

### 1.2 Process and port inventory (initial)

| PID | Process | Path | Start time | Port | Role |
|---|---|---|---|---|---|
| 12828 | mysqld | (XAMPP) | 2026-11-21 10:45:56 | 3306 (`::`) | XAMPP MariaDB — protected, untouched |
| 13428 | mysqld | `…\install\runtime\mariadb\bin\mysqld.exe` | 2026-11-21 10:25:04 | 3307 (`127.0.0.1`) | P2 MariaDB — protected, untouched |
| 16532 | mysqld | `…\install\runtime\mariadb-v2\bin\mysqld.exe` | 2026-11-21 12:46:01 | 3308 (`127.0.0.1`) | P3 MariaDB — protected, already running, not owned by this Runtime Manager |
| 13392 | php | `C:\xampp\php\php.exe` | 2026-11-21 11:10:03 | — | XAMPP PHP — unrelated, untouched |
| 14304 | php | `C:\xampp\php\php.exe` | 2026-11-21 11:09:57 | — | XAMPP PHP — unrelated, untouched |
| 13028 | WsToastNotification | `…\Wondershare NativePush\WsToastNotification.exe` | 2026-11-21 09:05:33 | 8090 | Wondershare — protected, untouched |

No ApplyMate Runtime Manager `serve` process, no Laravel, no Worker, no Python process was running at preflight.

### 1.3 P3 MariaDB identity metadata

`mariadb-identity.json` (read-only):
- `install_root`: `C:\ApplyMate-Integration-Test\install`
- `user_data_root`: `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`
- `config_path`: `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`
- `port`: 3308
- `shutdown_username`: `applymate_shutdown`
- `expected_server_identity`: `10.11.20-MariaDB`
- `observed_unix_ms`: 1795247794142

Verified: port 3308 owned by PID 16532; process path is the isolated `mariadb-v2\bin\mysqld.exe`; version 10.11.20.

### 1.4 Provisioning status (read-only)

`provision-status` output:
```
worker_token=missing
db_probe=present
runtime_control=missing
db_shutdown=present
app_key=missing
previous_app_key=missing
app_key_rotation=missing
```

Protected secret files present (4): `app_db.v1.bin`, `db_admin.v1.bin`, `db_probe.v1.bin`, `db_shutdown.v1.bin`.

**Missing (blockers for Start):** `worker_token`, `runtime_control`, `app_key`. These are required by the Start lifecycle (Laravel runtime-control credential, APP_KEY delivery, Worker control token).

### 1.5 PHP runtime verification

| Check | Result |
|---|---|
| Isolated PHP binary | `C:\ApplyMate-Integration-Test\install\runtime\php\php.exe` exists |
| Version | PHP 8.4.28 (cli) (ZTS Visual C++ 2022 x64) |
| Required extensions (DLLs present in `ext/`) | `pdo_mysql`, `mbstring`, `openssl`, `fileinfo`, `ctype`, `dom`, `filter`, `hash`, `iconv`, `json`, `libxml`, `pcre`, `session`, `tokenizer`, `xml`, `zlib` — all present |
| php.ini | No production `php.ini` present (generated at runtime by Runtime Manager; only `php.ini-development` and `php.ini-production` exist) |
| Extension loading | Not live-tested (requires generated php.ini from Start lifecycle) |

### 1.6 Python runtime verification

| Check | Result |
|---|---|
| Isolated Python binary | `C:\ApplyMate-Integration-Test\install\runtime\python\python.exe` exists |
| Version | Python 3.12.10 |
| Worker payload | `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt` all present |
| Worker health endpoint code | `GET /health`, `GET /health/ready` (requires `X-WORKER-TOKEN`) — present in `main.py` |
| Worker drain/exit code | `POST /control/drain`, `POST /control/exit` with token — present in `main.py` |
| In-flight tracking | `_IN_FLIGHT` counter, `_WORKER_STATE` machine — present |

### 1.7 Laravel runtime verification

| Check | Result |
|---|---|
| Backend payload | `artisan`, `vendor/autoload.php` present |
| Runtime config provider | `RuntimeDatabaseConfigServiceProvider` present (fail-closed, config-cache rejection) |
| Health endpoint | `HealthController` at `/api/v1/health` (route registered) |
| Runtime control endpoints | `/v1/runtime/activity`, `/status`, `/drain`, `/exit`, session lease endpoints — registered |
| Config cache | `bootstrap/cache/config.php` absent (correct — fail-closed requires absence) |

### 1.8 Database and credentials (read-only, no secret values displayed)

| Check | Result |
|---|---|
| `applymate` database directory | Present (`data\mariadb-v2\applymate`) |
| Protected credential records | `DbAdmin`, `AppDb`, `DbProbe`, `DbShutdown` — all present (4 files) |
| App account | `applymate_app` (provisioned, grants verified) |
| Probe account | `applymate_probe` (provisioned, grants verified) |
| Shutdown account | `applymate_shutdown` (provisioned, grants verified, `SHUTDOWN` only) |
| APP_KEY | **Missing** (not provisioned) |

---

## 2. Start lifecycle (Phase B) — NOT ATTEMPTED

**Blocker 1 — Missing required credentials.**

The Start lifecycle requires:
- `worker_token` (Worker control authentication) — **missing**
- `runtime_control` (Laravel runtime-control credential) — **missing**
- `app_key` (Laravel APP_KEY via DPAPI) — **missing**

Preflight would report these as `Missing`, and Start would fail or produce a `Degraded`/`Failed` state. Provisioning these is a separate, owner-approved action not authorized in this stage.

**Blocker 2 — P3 MariaDB already running and not owned by this Runtime Manager.**

PID 16532 (`mariadb-v2\bin\mysqld.exe`, port 3308) is running and was started on 2026-11-21 12:46:01 by a prior provisioning stage. It was **not** launched by the current Runtime Manager instance and is not in its `ProcessRegistry`.

The Runtime Manager's Start lifecycle:
- Launches MariaDB as a child process (port conflict on 3308).
- Does not adopt existing processes (per 3C-5L: "Helper restart loses in-memory ownership; Stop then fails closed").
- Cannot safely manage, stop, or verify identity for a process it did not start.

Per the prompt's explicit rule: *"Do not interpret this prompt as permission to stop or restart any process that is already running."* and *"If Runtime Manager cannot safely perform Start → Stop while this process exists: Stop the live test at this point."*

**Decision: Phase B (Start) is not attempted.** No `serve` process was started, no Start IPC command was sent, no child process was launched.

---

## 3. Functional smoke test (Phase C) — NOT ATTEMPTED

No services were started. No health/readiness endpoints were probed. No database connections were made. No Worker authentication was tested.

---

## 4. Stop lifecycle (Phase D) — NOT ATTEMPTED

No services were started. No Stop was attempted. No process was terminated.

---

## 5. Final verification (Phase E) — PARTIAL

### 5.1 Process inventory (final — unchanged from initial)

All processes from §1.2 remain running with identical PIDs and start times. No ApplyMate Runtime Manager, Laravel, Worker, or Python process was started or stopped during this test.

| PID | Process | Status |
|---|---|---|
| 12828 | mysqld (XAMPP) | Untouched |
| 13428 | mysqld (P2) | Untouched |
| 16532 | mysqld (P3) | Untouched |
| 13392 | php (XAMPP) | Untouched |
| 14304 | php (XAMPP) | Untouched |
| 13028 | WsToastNotification | Untouched |

### 5.2 Database integrity

No SQL was executed. No database file was modified. `applymate` database directory remains present. All 4 protected credential records remain present. APP_KEY remains absent (was not provisioned).

### 5.3 Security and isolation findings

- No secrets were displayed or retrieved.
- No process was started, stopped, or terminated.
- P2 (PID 13428/port 3307), XAMPP (port 3306), Wondershare (PID 13028/port 8090) were not touched.
- No canonical project file, `.env`, queue job, or Git state was modified.
- Git: unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`).

---

## 6. Failed, blocked, or untested requirements

| Requirement | Status | Reason |
|---|---|---|
| Full Start → Smoke → Stop lifecycle | **BLOCKED** | Missing credentials + existing MariaDB process |
| APP_KEY provisioning | **BLOCKED** (prerequisite missing) | Not provisioned; separate owner-approved action required |
| Worker token provisioning | **BLOCKED** (prerequisite missing) | Not provisioned |
| Runtime control token provisioning | **BLOCKED** (prerequisite missing) | Not provisioned |
| MariaDB adopt/existing-process handling | **BLOCKED** | Runtime Manager does not adopt processes it did not start; owner-approved shutdown of PID 16532 required first |
| Laravel health/readiness (live) | **UNTESTED** | No service started |
| Worker health/readiness (live) | **UNTESTED** | No service started |
| Graceful drain and self-exit (live) | **UNTESTED** | No service started |
| MariaDB authenticated shutdown (live) | **UNTESTED** | No service started |
| Orphan detection (live) | **UNTESTED** | No service started |

---

## 7. Exact evidence and timestamps

| Time | Action | Result |
|---|---|---|
| 2026-11-21 (this session) | SHA-256 verification of installed helper | `8bbc3834…6bec46c` (match) |
| 2026-11-21 (this session) | PE architecture check | x64 (`0x8664`) |
| 2026-11-21 (this session) | Process inventory (read-only) | 6 processes listed (§1.2) |
| 2026-11-21 (this session) | Port ownership check | 3306→12828, 3307→13428, 3308→16532, 8090→13028 |
| 2026-11-21 (this session) | `provision-status` | worker_token=missing, db_probe=present, runtime_control=missing, db_shutdown=present, app_key=missing |
| 2026-11-21 (this session) | Identity metadata read | port 3308, identity 10.11.20-MariaDB |
| 2026-11-21 (this session) | PHP isolated runtime check | 8.4.28, all required extension DLLs present |
| 2026-11-21 (this session) | Python isolated runtime check | 3.12.10, worker payload present |
| 2026-11-21 (this session) | Laravel backend payload check | artisan, vendor/autoload.php, config cache absent |
| 2026-11-21 (this session) | Decision: Phase B not attempted | Blocked (2 blockers identified) |
| 2026-11-21 (this session) | Final process inventory | Unchanged — no process started or stopped |

---

## 8. Verdict

**PARTIAL.** The controlled live runtime test was blocked before Start by two independent prerequisites:

1. **Missing credentials:** `worker_token`, `runtime_control`, and `app_key` are not provisioned. These are required by the Start lifecycle and would cause preflight failures.
2. **Existing protected MariaDB process:** PID 16532 (port 3308) is running and was not started by the current Runtime Manager. The Runtime Manager cannot safely adopt, manage, or stop this process. Owner approval is required to shut it down before a live Start cycle can be attempted.

No process was started, stopped, or terminated. No database was modified. No secret was displayed. No Git state was changed.

### Required owner-approved next actions (in order)

1. **Provision the three missing credentials** (`worker_token`, `runtime_control`, `app_key`) via the approved DPAPI provisioning commands. This is a separate, explicitly authorized step.
2. **Obtain owner approval to shut down P3 MariaDB PID 16532** (port 3308) so the Runtime Manager can perform a clean Start. This must be an explicit, separate authorization — not implied by this test plan.
3. **Re-run Stage 3C-5X-P4** after both prerequisites are satisfied.

**Do not automatically retry or advance to Tauri integration. Stopping for owner review.**