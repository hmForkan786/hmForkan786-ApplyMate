# Stage 3C-5X-P4-R8 — Controlled Live Runtime Acceptance

**Date:** 2026-11-22
**Stage:** 3C-5X-P4-R8
**Type:** Owner-authorized controlled live integration test
**Verdict:** **BLOCKED — Start lifecycle cannot proceed due to port/identity mismatch**

---

## 1. Safety gate results (Phase 1)

All mandatory safety gates passed:

| Check | Result |
|---|---|
| Installed helper SHA-256 | `32cd03530432abb74ee6358095adeab8046f7018d5a24be3647e38b9c1854a28` (match) |
| P3 MariaDB PID 16532 | Not running (already shut down in R2-R4) |
| Port 3308 | Free (no listener) |
| P2 PID 13428 / port 3307 | Not running, untouched |
| XAMPP port 3306 | Free, untouched |
| Wondershare PID 13028 / port 8090 | Not running, untouched |
| All credentials present | Yes (`provision-status` exit 0) |
| PHP/Python/Laravel/Worker payloads | Present |
| Laravel config cache | Absent |

---

## 2. Preflight results (Phase 3)

Runtime Manager started in `serve` mode with all four explicit path overrides:
- `--state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`
- `--install-root C:\ApplyMate-Integration-Test\install`
- `--user-data-root C:\ApplyMate-Integration-Test\appdata\ApplyMate`
- `--mariadb-runtime C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2`
- `--mariadb-config C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`
- `--mariadb-data C:\ApplyMate-Integration-Test\data\mariadb-v2`

Preflight result (all 26 components):
- `overall: ready`
- `blocked_services: []`
- All components Ready: mariadb.executable, mariadb.version, mariadb.config, mariadb.data_dir, mariadb.bind_address, mariadb.protected_credential, php.executable, php.version, php.extension_dir, php.extensions, python.executable, python.version, python.launcher, python.worker_directory, python.runtime_state, python.dependencies, worker.protected_token, worker.readiness_configuration, laravel.* (all 7), plus intermediate pages

Preflight passed. All components Ready, no blocked services.

---

## 3. Start results (Phase 4) — BLOCKED

Start IPC command sent to Runtime Manager serve mode.

**Result: FAILED**

```
START: ok=false code=START_FAILED msg=startup failed (took 1.3s)
{"status":"failed","lifecycle":"failed","running":0,
 "services":[{"service":"mariadb","role":"mariadb","port":3307,
   "state":"identity_failed","code":"identity_verification_failed","failed_checks":[]}],
 "quarantine":[]}
```

MariaDB was allocated port **3307** but the identity record expects port **3308**. Identity verification failed.

---

## 4. Root cause analysis

### Port allocation vs identity port mismatch

The Start lifecycle (`start_lifecycle.rs`) uses `PortAllocator::allocate(MariaDb)` which scans `MARIADB_PORTS` (`3307..=3317`) and picks the **first free port**. Since P2 (PID 13428) is down, port 3307 is free, so the allocator returns `3307`.

A `ServiceSpec` is created with `expected_port: 3307`. MariaDB is launched with `--defaults-file=my.ini`, which configures MariaDB to bind to **port 3308** (from the v2 config file at `config\mariadb-v2\my.ini`).

The identity gate (`ProcessRegistry::verify_for_action`) then:
1. Reads the recorded identity, which has `expected_port: 3307` (set from the allocated port)
2. Checks `listeners.listeners(3307)` → **empty** (MariaDB is listening on 3308, not 3307)
3. Returns `PortNotListening` → `VerificationResult::Stale` → not verified → `identity_verification_failed`

### Why this happens

The `PortAllocator` does not consult the identity record's expected port. It allocates the first free port in the role's range (3307), but MariaDB's config file specifies port 3308. The identity record (created during `provision-mariadb-identity`) also records port 3308. There is a three-way mismatch:
- Allocated port: 3307
- MariaDB config/actual bind: 3308
- Identity record expected_port: 3308

### Why it worked in P2 but not P3

In the P2 layout, MariaDB used port 3307 (the allocator's first choice), so the allocated port matched the identity port. In the P3 v2 layout, MariaDB uses port 3308 (from its isolated config), which differs from the allocator's first choice (3307).

---

## 5. Smoke test (Phase 5) — NOT ATTEMPTED

Start failed, so no services were running. No health endpoints probed. No database connections made.

---

## 6. Graceful Stop (Phase 6) — NOT ATTEMPTED

No services were started. No Stop attempted.

However, the failed Start attempt **did** launch MariaDB at PID 12824 on port 3308. This orphaned process was gracefully shut down using `shutdown-mariadb --state-dir <v2-state>` (exit 0). PID 12824 confirmed exited, port 3308 released. No force termination used.

---

## 7. Final verification (Phase 7) — PARTIAL

| Check | Result |
|---|---|
| All services exited | N/A (none started successfully) |
| Port 3308 released | Yes (after manual graceful shutdown of orphaned PID 12824) |
| No orphan ApplyMate process | Yes (Runtime Manager serve process terminated) |
| MariaDB data directory intact | Yes (not modified) |
| P2/XAMPP/Wondershare untouched | Yes |
| Queue jobs untouched | Yes (not inspected) |
| No secrets displayed | Yes |

---

## 8. Evidence and timestamps

| Time | Action | Result |
|---|---|---|
| 2026-11-22 | Helper hash verified | SHA-256 `32cd0353…1854a28` (match) |
| 2026-11-22 | Safety gates | All passed |
| 2026-11-22 | Preflight IPC | `overall: ready`, `blocked_services: []` |
| 2026-11-22 | Start IPC | `START_FAILED`, `identity_verification_failed` at port 3307 |
| 2026-11-22 | Orphan cleanup | `shutdown-mariadb` exit 0, PID 12824 exited, port 3308 released |

---

## 9. Final verdict

**BLOCKED.** The controlled live Start → Smoke → Graceful Stop lifecycle cannot proceed because the Start lifecycle's port allocator selects port 3307 (first free in `3307..=3317`), but the P3 v2 MariaDB binds to port 3308 (from its config file and identity record). Identity verification fails because the gate checks port 3307 and finds no listener.

### Required source fix (owner-approved)

The `PortAllocator::allocate` method should consult the identity record's expected port when allocating the MariaDB port. Specifically:

- `PortAllocator::allocate(role)` should accept an optional `preferred_port: Option<u16>` parameter
- When a preferred port is provided and it is free and within the role's range, allocate it first
- `start_lifecycle` should look up the identity record's port and pass it as the preferred port for MariaDB allocation

This ensures the allocated port matches the identity record's `expected_port`, allowing identity verification to succeed.

### Alternative (less preferred)

Change the v2 MariaDB config to use port 3307 (matching the allocator's first choice). But this would require updating the identity record and config file, which is a configuration change outside R8's scope.

---

## 10. Safety confirmation

- No process was started, stopped, or terminated by the owner (the Runtime Manager launched MariaDB during the failed Start, then it was gracefully shut down via `shutdown-mariadb`)
- No force termination used
- P2 (PID 13428), XAMPP (port 3306), Wondershare (PID 13028): not running, untouched
- No SQL executed directly
- No DPAPI credentials read or modified
- No `.env`, queue jobs, or canonical project files modified
- Git state unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`)
- Cargo.lock unchanged
- No old backups deleted

**Stopping for owner review.** The source fix (port allocator consulting identity port) must be authorized and implemented before R8 can be retried. Do not begin Tauri integration automatically.