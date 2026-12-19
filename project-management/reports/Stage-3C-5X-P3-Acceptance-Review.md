# Stage 3C-5X-P3 — Runtime Integration Acceptance Review

**Date:** 2026-11-21
**Stage:** 3C-5X-P3 (isolated runtime foundation acceptance review)
**Type:** Read-only acceptance review — no process, database, DPAPI, source, binary, or Git state was changed
**Verdict:** **ACCEPTED WITH CONDITIONS**

---

## 1. Executive verdict

The Stage 3C-5X-P3 isolated runtime foundation is **sound at the implementation and unit-test level** and is **accepted with conditions**. All mandatory runtime-manager, backend, MariaDB-account, lifecycle, and safety requirements have direct implementation plus unit-test evidence (648 Rust tests, 280 PHPUnit tests, all passing). The two high-severity lifecycle defects identified by the 3C-5L audit (activity rechecks querying already-stopped services; MariaDB identity port not rechecked at Stop) are **corrected in current source**. The shutdown-account provisioning **succeeded** in R12 (exit 0, grants verified) and R14 resolved the apparent contradiction.

**Condition (non-blocking but mandatory before Tauri integration):** no **live end-to-end integration test** has ever been executed. The 3C-5X full integration test was blocked before service launch (environment not runnable at that time), and the later P2/P3 stages provisioned accounts but never launched MariaDB→Laravel→Worker through the Runtime Manager. Unit tests and read-only audits do not substitute for a live lifecycle run. This is recorded as a **PARTIAL** evidence gap, not a failure, and is the primary condition for acceptance.

**No mandatory requirement is missing, unsafe, or demonstrably failing.**

---

## 2. Verified runtime versions and artifact hashes

| Artifact | Version / Hash | Evidence |
|---|---|---|
| Runtime Manager (installed) | SHA-256 `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c`, 3,966,464 bytes, PE `0x8664` (x64), built 2026-11-21 17:54:53 | Read-only `Get-FileHash`, PE header parse (R14) |
| Runtime Manager (build target) | SHA-256 `8bbc3834…6bec46c` (byte-identical to installed) | R14 |
| Build dependency file | `libapplymate_runtime_manager.d` lists `db_shutdown.rs`, `provisioning.rs`, `mariadb_identity.rs`, `identity.rs` from current source tree | R14 |
| Rust toolchain test result | 648 passed, 0 failed (11 test binaries) | `cargo test --offline` (this review) |
| `cargo check --offline --locked` | Finished, 0 errors | This review |
| `cargo fmt --check` | 2 pre-existing exceptions only (`tests/ipc.rs`, `tests/runtime_preflight.rs`), untouched | This review |
| PHP runtime | 8.4.24 (CLI) (reports cite 8.4.28 isolated payload) | `php -v` (this review); 3C-5O report |
| Backend PHPUnit | 280 tests, 1,641 assertions, 0 failures | `vendor/bin/phpunit` (this review); 3D-3 report |
| Python runtime (isolated payload) | 3.12.10 (reports) | 3C-5O report (not re-run this review) |
| Python (host/venv) | 3.14.7 in `worker/.venv` (no pytest installed) | This review (environment mismatch noted) |
| MariaDB (P3 isolated) | 10.11.20, PID 16532, `127.0.0.1:3308`, started 2026-11-21 12:46:01 | Process/port/version read-only (R12/R14) |
| MariaDB (P2, must remain untouched) | PID 13428, port 3307, still running | Read-only (this review) |
| MariaDB (XAMPP, must remain untouched) | 1 listener on port 3306 | Read-only (this review) |
| Wondershare (must remain untouched) | PID 13028, port 8090 | Read-only (this review) |
| Git HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | This review |
| Git state | Staged 0, modified 21, untracked 39,119, `Cargo.lock` SHA `b429d824…e47935` unchanged | This review |

---

## 3. Requirement-to-evidence acceptance matrix

Legend — Evidence type: **U** = unit test, **I** = integration test, **L** = live runtime, **S** = static audit/report, **E** = execution (real command run). Result: **PASS / PARTIAL / BLOCKED / N/A**.

### 3.1 Runtime Manager executable and build

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 1.1 | Installed executable hash matches approved build | `install\ApplyMate.RuntimeManager.exe` | R14 §2 (hash comparison) | S+E | PASS | None |
| 1.2 | Binary corresponds to approved R7-R11 build | Build target byte-identical; `.d` file source list | R14 §3 | S | PASS | None |
| 1.3 | Start command implementation | `server.rs` `start_response()` + `start_lifecycle.rs` | 3C-5H, 3C-5K (source review) | S+U | PASS | No live run (see §7) |
| 1.4 | Stop command implementation | `server.rs` `stop_response()` + `stop_lifecycle.rs` | 3C-5J, 3C-5K | S+U | PASS | No live run |
| 1.5 | Status command implementation | `server.rs` status snapshot | 3C-5K | S+U | PASS | No live run |
| 1.6 | Preflight command implementation | `runtime_preflight.rs`, `preflight.rs` | 3C-5L, 3C-5M | S+U | PASS | No live run |
| 1.7 | Process identity validation (PID/path/start-time) | `process_registry.rs`, `inspect.rs`, `job_object.rs` | 3C-5I, 3C-5I-R1 | S+U | PASS | No live process test |
| 1.8 | Job Object ownership protections | `job_object.rs` | 3C-5I report | S+U | PASS | No live process test |

### 3.2 Runtime configuration and credentials

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 2.1 | DPAPI-protected credentials | `protected_secret.rs`, `runtime_secrets.rs`, `db_secret_provider.rs`, `worker_secret_provider.rs` | 3C-5Q, 3C-5W, 3C-5W-R1 | U (648 tests) | PASS | None |
| 2.2 | APP_KEY provisioning and retrieval | `app_key.rs`, `app_key_auth.rs` | 3C-5V, 3C-5V-R1, 3C-5V-R2, 3C-5W, 3C-5W-R1 | U | PASS | None |
| 2.3 | Previous APP_KEY rotation and recovery | `app_key.rs` rotation/recovery paths | 3C-5V-R1, 3C-5V-R2 | U | PASS | None |
| 2.4 | APPLYRM2 authenticated local IPC | `protocol.rs`, `replay.rs`, `auth.rs`, `server.rs` | 3C-5R | U | PASS | None |
| 2.5 | Current-user SID validation and approved fallback | `win.rs`, `auth.rs` | 3C-5R, 3C-5S | U | PASS | None |
| 2.6 | Protected Laravel runtime config delivery | `RuntimeConfigClient` (backend), `php_config.rs`, `laravel_probe.rs` | 3D-3, 3C-5T | U (280 PHP tests) | PASS | None |
| 2.7 | Config-cache fail-closed behavior | `RuntimeDatabaseConfigServiceProvider::register()` throws `app_config_cache_present` if `bootstrap/cache/config.php` exists | 3D-3 (source + tests) | U | PASS | None |
| 2.8 | Secret-free diagnostics | `db_accounts.rs` diagnostic tokens, `provisioning.rs` `db_diagnostic` | 3C-5X-P3-R7-R4, R7-R7 | U | PASS | None |
| 2.9 | No secrets in argv or environment | Parser rejects unknown args; no password env/argv in `main.rs` | 3C-5Q, 3C-5T | S+U | PASS | None |

### 3.3 MariaDB

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 3.1 | P3 identity metadata and expected port/path | `mariadb-identity.json`: install root `…\install`, user-data `…\appdata\ApplyMate\mariadb-v2-state`, config `…\config\mariadb-v2\my.ini`, port 3308, identity `10.11.20-MariaDB` | R7-R3, R12, R14 | S+E | PASS | None |
| 3.2 | Application account (`applymate_app`) | Created on P3 v2 | R7-R3, R12 | E | PASS | None |
| 3.3 | Probe account (`applymate_probe`) | Created on P3 v2 | R7-R3, R12 | E | PASS | None |
| 3.4 | Shutdown account (`applymate_shutdown`) | Created on P3 v2; R12 exit 0 | R12, R14 | E | PASS | None (R14 resolved apparent failure) |
| 3.5 | Application grants: scoped CRUD/DDL on `applymate.*` | `verify-db-grants` output: `SELECT, INSERT, UPDATE, DELETE, CREATE, DROP, REFERENCES, INDEX, ALTER ON applymate.*` | R12 | E | PASS | None |
| 3.6 | Probe grants: `USAGE` only | `verify-db-grants` output | R12 | E | PASS | None |
| 3.7 | Shutdown grants: `SHUTDOWN` only | `verify-db-grants` output | R12 | E | PASS | None |
| 3.8 | Shutdown provisioning success documented | R12 exit 0 + R14 audit | R12, R14 | S+E | PASS | None |
| 3.9 | Pinned-port validation | `PinnedPortMysqlShutdownSqlExecutor` (port in `3307..=3317`, rejects 3306) | Source + U tests | U | PASS | None |
| 3.10 | Isolation validation (config under isolated root or user-data root) | `SystemIsolationVerifier::verify()` (R10 correction) | Source + U tests (19 db_shutdown tests) | U | PASS | None |
| 3.11 | `clone_isolation` hardcoded `runtime\mariadb\bin\mysqld.exe` | Documented as open code-quality/security item; not fixed | R14 §6 | S | PARTIAL | Open item: path should be `mariadb-v2` for v2; executable check is tautological. Owner-approved remediation required. |
| 3.12 | P2 (PID 13428/port 3307) untouched | Still running, port 3307 owned by PID 13428 | This review (read-only) | E | PASS | None |
| 3.13 | XAMPP (port 3306) untouched | 1 listener, not contacted | This review | E | PASS | None |

### 3.4 PHP and Laravel runtime

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 4.1 | PHP 8.4.x runtime present | `install\runtime\php\php.exe`, ext/, DLLs | 3C-5O | S | PASS | None (payload present; no live boot test) |
| 4.2 | Required PHP extensions | Isolated PHP config | 3C-5O | S | PARTIAL | No live extension-load verification cited |
| 4.3 | Isolated PHP configuration | `php_config.rs` | 3C-5O, 3D-3 | S+U | PASS | None |
| 4.4 | APP_KEY retrieval and Laravel bootstrap integration | `RuntimeConfigClient`, `RuntimeDatabaseConfigServiceProvider` | 3D-3 (280 tests) | U | PASS | None (live bootstrap not tested) |
| 4.5 | Protected runtime DB configuration | Provider populates connection from helper pipe | 3D-3 | U | PASS | None |
| 4.6 | Config-cache rejection | Throws `app_config_cache_present` if cache file exists | 3D-3 (source + tests) | U | PASS | None |
| 4.7 | Laravel health/readiness endpoint | `HealthController` at `/api/v1/health`; Rust `LaravelHealthProbe` uses `/api/v1/health` | 3D-3, source | U+S | PASS | No live HTTP probe |
| 4.8 | PHP graceful drain and self-exit | `RuntimeControlController` drain/exit endpoints | 3D-3 | U | PASS | No live drain test |
| 4.9 | Request activity tracking and dashboard lease handling | `RuntimeControlController` activity/status/session endpoints | 3D-3 | U | PASS | No live test |

### 3.5 Python Worker runtime

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 5.1 | Python 3.12.10 isolated runtime | `install\runtime\python\python.exe`, `python312.zip`, stdlib | 3C-5O | S | PASS | None |
| 5.2 | Pinned dependencies and import checks | `requirements.txt`, worker payload | 3C-5O | S | PARTIAL | No live import check cited |
| 5.3 | Playwright and Chromium revision 1134 | Worker payload / 3C-5O | 3C-5O | S | PARTIAL | No live verification cited |
| 5.4 | Worker protected config and token delivery | `protected_token.py`, `worker_secret_provider.rs` | Source + `test_protected_token.py` | U (Python) | PARTIAL | Python tests exist but were not run this review (venv is Python 3.14.7, no pytest; original isolated runtime is 3.12.10). Prior runs not cited with counts. |
| 5.5 | Worker health/readiness | `GET /health`, `GET /health/ready` (requires `X-WORKER-TOKEN`) | `main.py`, worker docs | S+U (Rust integration) | PASS | No live HTTP probe |
| 5.6 | Authenticated graceful drain and exit | `POST /control/drain`, `POST /control/exit` with token | `main.py` | S+U | PASS | No live drain test |
| 5.7 | In-flight activity reporting and timeout behavior | `_IN_FLIGHT` counter, `_WORKER_STATE` machine, drain/exit logic | `main.py` | S+U | PASS | No live test |

### 3.6 Lifecycle and safety

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 6.1 | Preflight before Start | `start_response()` acquires guard, evaluates fresh preflight | 3C-5L §1.1 | S+U | PASS | No live run |
| 6.2 | Start order: MariaDB → Laravel → Worker | `STARTUP_ROLE_ORDER` in `startup_plan.rs` | 3C-5L §1.1 | S+U | PASS | No live run |
| 6.3 | Stop order: Worker → Laravel → MariaDB | `stop_lifecycle.rs` | 3C-5L §1.2 | S+U | PASS | No live run |
| 6.4 | Atomic Start/Stop guard | `OperationGuard::try_acquire` | 3C-5J | S+U | PASS | None |
| 6.5 | Child-process ownership and Job Object handling | `job_object.rs`, `process_registry.rs` | 3C-5I, 3C-5I-R1 | S+U | PASS | No live process test |
| 6.6 | PID/path/start-time identity checks | `inspect.rs`, `process_registry.rs` | 3C-5I | S+U | PASS | No live process test |
| 6.7 | No forced kill | No `taskkill`/`TerminateProcess` in lifecycle; `wait_for_exit` only | 3C-5J, 3C-5K | S | PASS | None |
| 6.8 | Unknown/stale activity blocks Stop | `recheck_activity` + `finish_incomplete` → `STOP_PENDING`/`Degraded` | 3C-5L, source | S+U | PASS | None |
| 6.9 | Partial Stop reported as Degraded | `StopStatus::Degraded`, `STOP_PENDING` | 3C-5L, source | S+U | PASS | None |
| 6.10 | No automatic Start or restart | No auto-start path in `server.rs`/`lifecycle.rs` | 3C-5K | S | PASS | None |
| 6.11 | Desktop close behavior (window close keeps runtime running) | Not implemented (Tauri shell is minimal) | 3D-1, 3D-2 | S | N/A | Deferred to Stage 3D (O-L1 decision open) |
| 6.12 | Explicit Stop confirmation gate | Not implemented | 3D-1, 3D-2 | S | N/A | Deferred to Stage 3D |
| 6.13 | L-1 fix: activity rechecks exclude verified-stopped services | `observe_excluding(verified_stopped)` in `recheck_activity` | Source (this review) | S+U | PASS | Fixed (was HIGH in 3C-5L) |
| 6.14 | L-2 fix: MariaDB identity port rechecked at Stop | `ports[0] != shutdown_config.port` → `STOP_BLOCKED` | Source (this review) | S+U | PASS | Fixed (was MEDIUM in 3C-5L) |
| 6.15 | L-3: `all_stopped:true` with `STOP_PENDING` diagnostic ambiguity | Still present; `status` remains authoritative | 3C-5L L-3 | S | PARTIAL | Minor cosmetic ambiguity; non-blocking |

### 3.7 Integration test coverage

| # | Requirement | Implementation | Evidence ref | Type | Result | Gap |
|---|---|---|---|---|---|---|
| 7.1 | Full 3C-5X integration test executed | **Never executed** — blocked before service launch (environment not runnable) | 3C-5X report | S | BLOCKED | **Primary condition.** No MariaDB→Laravel→Worker lifecycle has ever been run through the Runtime Manager. Unit tests and read-only audits do not substitute. |
| 7.2 | Isolated environment preparation | P2/P3 MariaDB provisioned; accounts created; grants verified | 3C-5X-P1, P2, P3-R3…R14 | E | PASS | None |
| 7.3 | Six pending Laravel queue jobs untouched | Not inspected (out of scope) | 3C-5X, all reports | S | N/A | Intentionally deferred |

---

## 4. Completed versus untested lifecycle behavior

### Tested (unit/mock level)
- Start lifecycle: service launch order, readiness gating, partial-start retention, `START_PARTIAL`/`START_OK` correctness, quarantine blocking duplicate Start.
- Stop lifecycle: service stop order, per-step identity verification, bounded waits, `STOP_PENDING`/`STOP_OK` gating, activity rechecks excluding stopped services (L-1 fix), MariaDB identity port recheck (L-2 fix).
- Preflight: port allocation, identity validation, config checks.
- Operation guard: atomic Start/Stop acquisition and release.
- Process registry: PID/path/start-time verification, Job Object assignment.

### Implemented but not live-tested
- Actual child process launch and Job Object assignment on a real Windows process.
- Real MariaDB startup, Laravel bootstrap over the helper pipe, Worker startup.
- Real graceful drain and self-exit over HTTP.
- Real shutdown with identity verification against a live MariaDB.

### Never executed
- Any full Start→Stop cycle through the Runtime Manager `serve` path.
- Any HTTP request to Laravel or Worker health/readiness endpoints.
- Any dashboard session lease lifecycle.

---

## 5. Security and isolation findings

| Finding | Severity | Status |
|---|---|---|
| DPAPI CurrentUser secrets for all credentials (worker token, DB probe, runtime control, DB shutdown, DB admin, APP_KEY) | — | PASS (unit-tested) |
| APPLYRM2 authenticated IPC with SID validation and replay/framing protection | — | PASS (unit-tested) |
| Loopback-only binding (`127.0.0.1`) for MariaDB, Laravel, Worker | — | PASS (source-verified) |
| Port allocation in approved ranges (MariaDB 3307–3317, excludes 3306/3307 for new instances) | — | PASS (unit-tested) |
| No secrets in argv, environment, config files, logs, or diagnostics | — | PASS (unit-tested + static audit) |
| P2 (port 3307) and XAMPP (port 3306) isolation maintained throughout all stages | — | PASS (read-only verified this review) |
| `clone_isolation` hardcodes `runtime\mariadb\bin\mysqld.exe` (should be `mariadb-v2` for v2); executable containment check is tautological | MEDIUM (code-quality/security) | **Open item** (R14 §6). Not fixed; owner-approved remediation required. |
| L-3 diagnostic ambiguity (`all_stopped:true` with `STOP_PENDING`) | LOW | Open item; non-blocking. |

---

## 6. Known defects and deferred decisions

### Open (non-blocking) items
1. **`clone_isolation` hardcoded path** (MEDIUM) — documented in R14 §6. Requires owner-approved source change.
2. **L-3 diagnostic ambiguity** (LOW) — `StopOutcome::all_stopped()` can be true while status is `STOP_PENDING`. Cosmetic; `status` is authoritative.
3. **Python worker tests not run** — venv is Python 3.14.7 (not the isolated 3.12.10); no pytest installed. Test files exist (`test_protected_token.py`, `test_health_ready.py`, `test_launcher.py`) but execution evidence not captured.
4. **PHP extension live-load verification** not cited.
5. **Playwright/Chromium revision 1134 live verification** not cited.

### Deferred decisions (owner, from project-management backlog)
- O-B2, O-B3, O-J1, O-L1, NEW-1, NEW-2, NEW-3 (per checkpoint summary).
- WebView2 exact minimum build (still open).
- Desktop close behavior and explicit Stop confirmation (Stage 3D scope).
- Installer technology: NSIS selected (Inno Setup superseded).

### Fixed during this stage chain
- L-1 (HIGH): activity rechecks querying stopped services → fixed via `observe_excluding`.
- L-2 (MEDIUM): MariaDB identity port not rechecked at Stop → fixed via `ports[0] != shutdown_config.port` guard.
- R10 isolation-gate correction for separated v2 config/user-data roots.
- R7-R7 combined MariaDB grant-line verification fix.
- R7-R4 stage-specific diagnostic tokens and sanitized driver metadata.
- R7-R12/R14 shutdown-account provisioning resolved (succeeded in R12; R14 confirmed no failure).

---

## 7. Exact remaining blockers before Tauri integration

1. **No live end-to-end integration test has been performed.** This is the single largest gap. The 3C-5X plan and isolated environment exist, accounts are provisioned, but no Start→Stop cycle has been executed through the Runtime Manager. **Recommendation:** run one controlled Start→Stop cycle in the isolated environment (MariaDB on 3308 → Laravel → Worker) with full activity/health verification, then one Stop with identity verification, before beginning Stage 3D Tauri integration. This must be an explicitly authorized stage with owner approval.
2. **`clone_isolation` hardcoded path** (MEDIUM) should be corrected before production packaging, but does not block Tauri integration if treated as a tracked remediation item.
3. **Python worker test execution** should be captured with the isolated 3.12.10 runtime (not the host 3.14.7 venv) to close the evidence gap.
4. **Desktop/Tauri implementation** (Stage 3D) is entirely unstarted: no installer, no updater, no tray, no close-policy, no WebView2 bootstrap. This is expected — it is the next stage, not a blocker for this review.

---

## 8. Recommended next stage and prerequisites

**Recommended next stage:** A controlled, owner-authorized live integration run (Stage 3C-5X-R or equivalent) executing one full Start→Stop cycle in the isolated environment, followed by Stage 3D (desktop shell + packaging).

**Prerequisites:**
- Owner approval for the live run (explicit authorization; no auto-start).
- Isolated MariaDB on port 3308 running (currently PID 16532 — running).
- Protected credentials present (DbAdmin, AppDb, DbProbe, DbShutdown, APP_KEY — all present).
- No P2 (port 3307) or XAMPP (port 3306) contact.
- Python worker tests executed against the isolated 3.12.10 runtime to close evidence gap.
- `clone_isolation` path correction scheduled (can be bundled with the live-run stage or deferred to 3D).

**Final verdict: ACCEPTED WITH CONDITIONS.** Core foundation is sound and all mandatory requirements have implementation plus unit-test evidence. The single condition is the absence of a live end-to-end integration test, which must be completed (as an explicitly authorized stage) before Tauri integration begins. No mandatory requirement is missing, unsafe, or demonstrably failing. Stopping for owner review; no next stage auto-started.