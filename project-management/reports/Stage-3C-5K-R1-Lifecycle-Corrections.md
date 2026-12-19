# Stage 3C-5K-R1 — Lifecycle Integration Corrections

**Date:** 2026-11-20
**Scope:** corrections for all findings in `Stage-3C-5K-Lifecycle-Integration-Audit.md`. Read-only evidence and mock-based tests only; no real service was launched, drained, signalled or terminated, and no live database was contacted.

**Legend:** **[IMPLEMENTED]**, **[MOCK-TESTED]**, **[SYNTAX/BUILD CHECKED]**, **[NOT EXERCISED]** against real runtimes/databases.

---

## 1. High — MariaDB expected server identity (finding 6.1)

**Root cause:** `server.rs` hardcoded `expected_server_identity = "unconfigured"`, and `provision-db-shutdown --server-identity` was validated but never persisted. The isolation gate therefore always rejected the intended instance before SQL `SHUTDOWN`.

**Correction [IMPLEMENTED]:**
- New `runtime-manager/src/mariadb_identity.rs`: one canonical, **non-secret** `MariaDbIdentity` record (`schema=1`) binding install root, user-data root, non-secret `my.ini` path, allocator port, shutdown username and expected server identity. It rejects missing, malformed, schema-mismatched, unconfigured, XAMPP-layout and out-of-range values; no password is stored in the record.
- `provision_db_shutdown()` now builds and atomically persists this record under the runtime state directory using the verified `InstallLayout` (including `--install-root`).
- `server::run()` loads and path-validates the record at helper startup; `DbShutdownConfig` now takes `port`, `shutdown_username` and `expected_server_identity` from it. Missing/invalid record ⇒ no shutdown config ⇒ `STOP_BLOCKED`, never a weakened gate.
- Provisioning and shutdown now consume the same identity definition. The isolation verifier still rejects `\xampp\`, port 3306 and unconfigured identities.

**Tests [MOCK-TESTED]:** `mariadb_identity::tests` (3: roundtrip/layout match, fail-closed malformed/unconfigured/XAMPP cases, persist/load) and `provisioning::tests::shutdown_identity_is_persisted_and_loaded_consistently`.

---

## 2. High — Browser Dashboard lease producer (finding 5.1)

**Root cause:** backend lease endpoints had no production caller, so `dashboard_leases` was structurally zero.

**Correction [IMPLEMENTED]:**
- New canonical SPA service `resources/js/services/runtimeLease.ts` (mirrored to `frontend/src/services/runtimeLease.ts`): opaque per-tab `client_id` in `sessionStorage`, authenticated register on session establishment, 20 s heartbeat, release on logout/pagehide, and a `markUnknown()` fallback that posts to the backend when registration/heartbeat fails. No Sanctum ID, control credential or lease secret is stored in browser code or logged.
- `resources/js/stores/auth.ts` (mirrored) starts the lease after login/register/session restore and releases it on logout and `setUser(null)`.
- Backend `RuntimeActivity` leases now carry `status: active|unknown`; unknown or expired leases make `snapshot().state = "unknown"` and do not count as active leases. New authenticated endpoint `POST /api/v1/runtime/session/unknown` records the Unknown marker. No sessions are invalidated and no new expiry policy was invented — the approved lease TTL applies.
- `RuntimeActivity::path()` supports a test-only config override for unreadable-storage tests.

**Tests [MOCK-TESTED]:** PHPUnit `test_unknown_lease_blocks_stop`, `test_authenticated_unknown_lease_endpoint` (Sanctum still required for lease routes), plus existing 4 exit tests. **Not exercised** with a real browser.

---

## 3. High — Activity revalidation during Stop (finding 3.1)

**Correction [IMPLEMENTED]:** `stop_lifecycle.rs` now calls `recheck_activity()` at four boundaries: before Worker drain, before Laravel drain, before MariaDB shutdown and immediately before returning `STOP_OK`. Any non-clear snapshot (active requests, active/unknown leases, worker in-flight, unavailable source) yields `STOP_PENDING` + `Stopping → Degraded` with fixed reason codes; the initial `STOP_BLOCKED` gate is unchanged. Reverse order is preserved.

Race limitation (explicit, not claimed atomic): the final activity check precedes the lifecycle transition and response; a session created in that narrow window is not atomically excluded. The approved lease TTL and the fact that Laravel drain middleware rejects ordinary requests bound the window. This is documented rather than overclaimed.

**Tests [MOCK-TESTED]:** `stop_lifecycle::tests::new_dashboard_lease_before_laravel_drain_blocks_progression`, `unknown_activity_before_stop_ok_prevents_full_success`, plus existing order/pending/quarantine tests.

---

## 4. Medium — Production MariaDB shutdown executor (finding 6.2)

**Correction [IMPLEMENTED]:**
- `db_shutdown.rs`: `ShutdownSqlExecutor` now receives the transient admin credential and stored shutdown password; `IsolatedAccountProvisioner::provision()` verifies isolation **before** any SQL, then executes only the fixed statements from `account_statements()` (`CREATE USER IF NOT EXISTS ... IDENTIFIED BY '<escaped>'`, `GRANT SHUTDOWN ON *.*`), with quote/backslash escaping.
- New `MysqlShutdownSqlExecutor` uses the already-cached `mysql` crate and a transient admin credential read from echo-suppressed stdin (`provision-db-shutdown-account`); it never stores or logs that credential.
- `provision-db-shutdown-account` CLI is wired in `provisioning.rs`/`main.rs`, loads the persisted identity and DPAPI shutdown password, and rejects missing identity/credential. It is separate from Start/Stop. Probe account remains strictly USAGE-only.

**Tests [MOCK-TESTED]:** `provisioning::tests::shutdown_account_provisioning_uses_injected_executor_only`, `db_shutdown::tests::provisioning_requires_isolation_verification_first`, `shutdown_account_is_least_privilege_and_validated`. **No live account was created or privilege granted.**

---

## 5. Low — Worker exit idempotency (finding 4.1)

**Correction [IMPLEMENTED]:** `POST /control/exit` returns a successful `{"status":"exiting","idempotent":true,...}` when the state is already `exit_requested`; authentication, drain prerequisite and in-flight checks are unchanged, and no second shutdown callback is scheduled.

**Tests [SYNTAX/BUILD CHECKED]:** `worker/test_control.py` added with dependency-free stubs covering idempotent exit, exit-before-drain rejection, unauthorized rejection, admission closure and in-flight release on exception. **Not executed** here: the local Python interpreter hung when loading the stubbed module (no output produced); the file compiles cleanly with `py_compile`. This is an environment limitation, not a behavioral claim.

---

## 6. Low — RuntimeActivity read/lock failure (finding A.1)

**Correction [IMPLEMENTED]:** `readLocked()` now always returns a `handle`/`unavailable`/`data` contract; open or lock failures produce `state=unknown`, `admission_open=false` in `snapshot()` and `isDraining()==true`, and `writeLocked()` no longer dereferences a missing handle. Storage failures can never be converted into zero active requests/leases.

**Tests [MOCK-TESTED]:** PHPUnit `test_unreadable_activity_storage_fails_closed`, `test_unknown_lease_blocks_stop`, plus the existing exit suite (7 tests, 16 assertions).

---

## 7. Files changed

| Area | Files |
|---|---|
| Rust | `src/mariadb_identity.rs` (new), `src/server.rs`, `src/provisioning.rs`, `src/db_shutdown.rs`, `src/main.rs`, `src/stop_lifecycle.rs`, `src/lib.rs` |
| PHP | `app/Support/RuntimeActivity.php`, `app/Http/Controllers/Api/V1/RuntimeControlController.php`, `config/runtime.php`, `routes/api.php`, `tests/Feature/Api/V1/RuntimeControlExitTest.php` |
| SPA | `resources/js/services/runtimeLease.ts` (new), `resources/js/stores/auth.ts`, mirrored in `frontend/src/services/runtimeLease.ts` and `frontend/src/stores/auth.ts` |
| Worker | `worker/main.py`, `worker/test_control.py` (new) |
| Reports | `Stage-3C-5K-Lifecycle-Integration-Audit.md` (correction note), this report |

No changes to Start order, Stop order, preflight, Job Object policy, quarantine behavior, shared guard, APPLYRM2, secret kinds beyond the already-approved `RuntimeControl`/`DbShutdown`, Windows/Git settings, POC directories or queue jobs.

---

## 8. Focused test results

```text
cargo check --offline --tests                 -> Finished, no warnings/errors
cargo test --offline --lib mariadb_identity:: -> 3 passed; 0 failed
cargo test --offline --lib db_shutdown::      -> 5 passed; 0 failed
cargo test --offline --lib provisioning::     -> 16 passed; 0 failed
cargo test --offline --lib stop_lifecycle::   -> 6 passed; 0 failed
cargo test --offline --lib server::           -> 11 passed; 0 failed
vendor\bin\phpunit --filter RuntimeControlExitTest -> OK (7 tests, 16 assertions)
php -l (6 touched PHP files)                  -> No syntax errors detected
python -m py_compile worker/main.py worker/test_control.py -> exit 0
```

No unrelated historical suite was re-run. No service/database process was launched or contacted.

---

## 9. Status by verification level

- **Implemented and mock-tested:** MariaDB identity + isolation + least-privilege account statements, production executor wiring, Stop activity rechecks, backend Unknown lease handling, PHP storage fail-closed, Start/Stop regression contracts.
- **Implemented and syntax/build checked only:** SPA lease producer (no browser build run), Worker idempotent exit test file (Python interpreter hang), production `MysqlShutdownSqlExecutor` (never connected to a database).
- **Not exercised:** real MariaDB identity verification/provisioning, real browser lease heartbeats, real PHP self-exit, real Worker exit, real `CREATE_NEW_PROCESS_GROUP` behavior.

**Final stop point:** corrections complete. Awaiting review; no packaging or Tauri stage started.

---

# Worker Focused Test Verification (3C-5K-R1-V1)

**Status: BLOCKED BY PRODUCTION DEFECT — test-verification-only stage, no implementation changes made.**

## Environment

- Interpreter: `C:\xampp\htdocs\Laravel\ApplyMate\worker\.venv\Scripts\python.exe`
- Version: `3.14.7 (tags/v3.14.7:823f032, Aug 5 2026, 10:51:32) [MSC v.1944 64 bit (AMD64)]`
- System Python `C:\Python314\python.exe` is the same version; the project venv was used as the project-compatible interpreter.
- No third-party install was performed; the test file stubs FastAPI/Uvicorn/Playwright/pydantic/dotenv/protected_token.

## Exact commands and bounded results

Full-suite command attempted:

```text
worker\.venv\Scripts\python.exe -u worker\test_control.py -v
```

It produced **no output** and hung; bounded with `faulthandler.dump_traceback_later(3, exit=True)` the stack was:

```text
File "...\worker\main.py", line 91 in control_snapshot
File "...\worker\main.py", line 231 in control_exit
File "...\worker\test_control.py", line 82 in test_exit_after_drain_succeeds_once_and_then_is_idempotent
```

Per-test bounded runs (`faulthandler.dump_traceback_later(5, exit=True)`, each in its own process):

| Test | Result | Evidence |
|---|---|---|
| `test_exit_before_drain_is_rejected` | PASS | 1 test, OK, exit 0 |
| `test_unauthorized_exit_is_rejected` | PASS | 1 test, OK, exit 0 |
| `test_exit_after_drain_succeeds_once_and_then_is_idempotent` | HANG → bounded timeout | `control_snapshot` called while `_CONTROL_LOCK` held by `control_exit` (`main.py:231`) |
| `test_drain_closes_admission_and_settles_when_idle` | HANG → bounded timeout | `control_snapshot` called while `_CONTROL_LOCK` held by `control_drain` (`main.py:214`) |
| `test_in_flight_counter_releases_on_exception` | ERROR | `UnboundLocalError: cannot access local variable '_WORKER_STATE'` at `main.py:243` in `run_task` |

**Totals:** 5 tests collected, 2 passed, 2 timed out (non-reentrant lock deadlock), 1 error (`UnboundLocalError`), 0 skipped. Per-test bound 5 s; full-suite observation used a 3 s diagnostic dump. No real Uvicorn server, subprocess, database or service was launched.

## Root cause (production, not test-only)

1. **Non-reentrant lock deadlock:** `threading.Lock` `_CONTROL_LOCK` is held by `control_drain()` and `control_exit()` while they call `control_snapshot()`, which acquires the same lock again. Any authenticated drain or exit request would hang the Worker control endpoint. The earlier R1 note that attributed the hang to the Python environment was incorrect; this verification disproves it.
2. **Missing global declaration:** `run_task()` reads `_WORKER_STATE` but declares only `global _IN_FLIGHT`, producing `UnboundLocalError` on every task request.

Both are in `worker/main.py`. Per this stage's restrictions, **no production code was changed**. Test-only changes this stage: none. The stubbed test file is unchanged from 3C-5K-R1.

## Required next correction (not performed)

A separate correction stage must: use an `RLock` or build snapshots from already-locked state inside `control_drain`/`control_exit`, and add `global _WORKER_STATE` to `run_task`. Then rerun all five Worker tests with the same bounded harness. Until then, Worker drain/exit behavior is **not verified** and the earlier claim that Worker drain was mock-tested in Rust only remains true for the Rust coordinator, not the Python endpoint.

**Stop point reached:** verification complete; blocked on the confirmed production defect. No other test suites were re-run.

---

# C1 — Worker Control Deadlock and State Correction

**Status: FIXED — focused Worker tests pass. No real service was launched.**

## Original root causes (production defects)

1. **Nested non-reentrant lock:** `control_drain()` and `control_exit()` held `_CONTROL_LOCK` and then called `control_snapshot()`, which acquired the same `threading.Lock` again. Faulthandler stacks in R1-V1 proved the hang (`main.py:91 ← main.py:231/214`).
2. **Missing global declaration:** `run_task()` read `_WORKER_STATE` while declaring only `global _IN_FLIGHT`, causing `UnboundLocalError` at `main.py:243` on every task request.

## Exact corrections (production)

`worker/main.py` only:

- Added private `_snapshot_locked()` that reads shared state **without** acquiring a lock; the public `control_snapshot()` still acquires `_CONTROL_LOCK` and delegates to it.
- `control_drain()` and `control_exit()` now call `_snapshot_locked()` while already holding the lock; no nested acquisition remains. `control_status()` uses the independently lock-safe public function.
- `run_task()` now declares `global _IN_FLIGHT, _WORKER_STATE`. Increment happens only after admission under the lock; the `finally` block decrements exactly once and transitions `draining → drained` when the counter reaches zero. No new thread/event loop was introduced.

Locking semantics are otherwise unchanged: it remains a plain `threading.Lock`; no lock is held during `_execute_task()` or any long-running work.

## Focused test corrections

`worker/test_control.py` extended from 5 to 11 deterministic tests using `threading.Event` and bounded `join(timeout=2)`; no sleep-only timing. `tearDown()` asserts no test thread remains alive. Cases now cover exit-before-drain, unauthorized exit, admission closure, responsive status, repeated drain idempotency, exit idempotency, exit rejection with in-flight tasks, exact counter increment/decrement on success and exception, concurrent status+drain without deadlock, and concurrent admission+drain.

## Exact test command and evidence

```text
cd C:\xampp\htdocs\Laravel\ApplyMate
worker\.venv\Scripts\python.exe -u -c "
  import sys,faulthandler,unittest;
  sys.path.insert(0,'worker');
  import test_control;
  faulthandler.dump_traceback_later(15, exit=True);
  r=unittest.TextTestRunner(verbosity=2).run(
      unittest.defaultTestLoader.loadTestsFromModule(test_control));
  print('RESULT pass=%d fail=%d error=%d skip=%d' % (...))"
```

- Interpreter: `worker\.venv\Scripts\python.exe`, Python 3.14.7 (same path/version as R1-V1).
- `Ran 11 tests in 0.004s — OK`
- `RESULT pass=11 fail=0 error=0 skip=0`
- Wall-clock command duration: 376 ms; faulthandler bound: 15 s (never triggered).
- No real Uvicorn server, browser, database, queue worker or runtime service was launched. No background thread remained after teardown.
- No environment limitation observed; the prior hang was fully explained by the two production defects above.

## Scope

Only `worker/main.py`, `worker/test_control.py` and this report were changed. No Laravel, Rust, MariaDB, secret, `.env`, Git or POC file was touched. No staging or commit.

**Stop point:** C1 correction complete and verified; no further stage started.
