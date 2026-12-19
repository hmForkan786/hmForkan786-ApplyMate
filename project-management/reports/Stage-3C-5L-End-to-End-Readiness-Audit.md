# Stage 3C-5L — Runtime Manager End-to-End Integration Readiness Audit

**Status: READ-ONLY AUDIT — NOT READY for a controlled integration test plan**
**Date:** 2026-11-20
**Scope:** current source after 3C-5H, 3C-5I, 3C-5I-R1, 3C-5J, 3C-5J-R1, 3C-5K, 3C-5K-R1 and 3C-5K-R1-C1.

**Legend:** **[VERIFIED]** = read from current source; **[MOCK-TESTED]** = covered by mock-based tests; **[UNTESTED]** = no real runtime exercise.

---

## 1. End-to-end contract consistency

### 1.1 Start — verified

- `server.rs:629 start_response()` acquires the shared `OperationGuard::Starting`, evaluates fresh preflight and calls `run_start_lifecycle()`.
- `start_lifecycle.rs` launches strictly MariaDB → Laravel → Worker using `STARTUP_ROLE_ORDER` (`startup_plan.rs:89-93`), with Job Object assignment before identity registration (`job_object.rs`), fresh `ProcessRegistry` verification and service-specific readiness probes.
- A service is `Running` only after readiness succeeds. `orchestration.rs:340 status_snapshot()` requires lifecycle `Ready` **and** all progress entries `Ready` **and** all readiness entries ready; port reservations alone never produce `ready:true`.
- Partial startup retains earlier `Running` records, transitions to `Degraded`/`Failed`, and returns `START_PARTIAL`; no automatic stop/retry. No path was found that can emit `START_OK` with an unverified service.

### 1.2 Stop — verified except for the High finding below

- `server.rs:725 stop_response()` acquires `OperationGuard::Stopping`, requires ports/credentials/identity, builds one `HttpControlClient` and calls `run_stop_lifecycle()`.
- `stop_lifecycle.rs:411+` implements Worker → Laravel → MariaDB with per-step identity verification, bounded waits and `wait_for_exit()` through `ProcessRegistry`.
- `lifecycle.rs` allows `Stopping → Degraded`; incomplete operations return `STOP_PENDING`. `STOP_OK` requires `all_stopped()` and an activity recheck.

### 1.3 Partial/degraded/quarantine — verified

- Quarantine retains unassigned child handles and blocks both duplicate Start for that service (`start_lifecycle.rs`) and any Stop (`quarantine.rs:85 has_live_any()`).
- Identity uncertainty fails closed at every lifecycle gate; no PID-only action exists.
- Helper restart loses in-memory ownership; Stop then fails closed because registry verification cannot be satisfied. No persisted PID is trusted.

---

## 2. Findings

### Finding L-1 — HIGH: activity rechecks query already-stopped control services

**[VERIFIED]** `stop_lifecycle.rs` calls `recheck_activity()` before Laravel drain (line 496), before MariaDB shutdown (line 555) and before `STOP_OK` (line 587). The production `ActivitySource` is `HttpControlClient` (`server.rs` passes `&client` three times).

`control_client.rs:150-184 ActivitySource::observe()` unconditionally queries:

1. `GET http://127.0.0.1:<laravel_port>/api/v1/runtime/activity`
2. `GET http://127.0.0.1:<worker_port>/control/status`

After the Worker exit is verified (`stop_lifecycle.rs:483-493`), the Worker process is gone, so the second request fails and is mapped to `ActivityError::Unknown`. `recheck_activity()` then calls `finish_incomplete()` → `STOP_PENDING` + `Degraded`, and Laravel is never drained. The same fault occurs for Laravel after its self-exit, before MariaDB shutdown and before `STOP_OK`.

**Impact:** in a real run, Stop can never proceed past Worker to Laravel/MariaDB, and `STOP_OK` is unreachable. Mock tests use static `ActivitySource` implementations that remain available after simulated exits, so they do not expose this. This is not a security or data-loss bug, but it is a functional blocker for the approved Stop contract.

**Required correction (not performed):** activity validation must treat a service whose exit has been independently verified as zero activity/known rather than querying its dead endpoint; only still-running services should be queried. The initial activity gate must remain unchanged.

### Finding L-2 — MEDIUM: MariaDB identity port binding is not rechecked at Stop

**[VERIFIED]** `mariadb_identity.rs` binds the identity to a port, but `server.rs:780` overwrites `shutdown_config.port = ports[0]` (the current plan port) while `SystemIsolationVerifier::verify()` (`db_shutdown.rs:137-164`) only checks that the port is in range and not 3306. It never compares the plan port with `identity.port`. A different allocated port would still pass isolation and attempt shutdown with the provisioned identity. The endpoint is still loopback and process identity is verified, so this is a consistency/auditability weakness, not a privilege escalation.

### Finding L-3 — LOW: `all_stopped` can be true while status is `STOP_PENDING`

**[VERIFIED]** `StopOutcome::all_stopped()` (`stop_lifecycle.rs:147`) is computed purely from per-service states. The `before_stop_ok` recheck can set status `Pending` after all three services are marked `Stopped` (covered by mock test `unknown_activity_before_stop_ok_prevents_full_success`). The JSON therefore contains `all_stopped:true` with `status:"stop_pending"`. `status` remains the authoritative field, so this is diagnostic ambiguity only.

### Finding L-4 — MEDIUM: control credential absence is not a Start precondition

**[VERIFIED]** `start_lifecycle.rs` builds Laravel specs with an optional control-hash digest; if no runtime control secret is provisioned, Start still reaches `Ready`, but Laravel control endpoints reject (`config('runtime.control_hash')` empty) and Stop is then blocked with `STOP_BLOCKED`/`control_credential_or_plan_unavailable`. This is fail-closed and safe, but an operator can observe a healthy Running runtime that cannot be stopped through the approved flow. No false `START_OK` is produced.

---

## 3. Cross-component integration — verified

| Component | Status |
|---|---|
| Worker control auth/idempotency | **[VERIFIED]** constant-time token check; drain/exit idempotent after C1; deadlock fixed; no real Uvicorn exercise **[UNTESTED]** |
| Laravel counters / dashboard leases | **[VERIFIED]** middleware release paths, lease register/heartbeat/unknown/release, SPA producer in canonical `resources/js` (mirrored) and Sanctum protection. Live browser behavior **[UNTESTED]** |
| PHP self-exit response delivery | **[VERIFIED]** shutdown-scheduled CTRL_BREAK after flush; real PHP event delivery **[UNTESTED]** |
| MariaDB identity + credential | **[VERIFIED]** non-secret identity persisted and loaded; DPAPI shutdown secret separate from USAGE-only probe; SQL executor wired and mock-tested; live provisioning **[UNTESTED]** |
| Shared operation guard | **[VERIFIED]** one atomic `OperationGuard`; Start/Stop conflicts and duplicates rejected |
| Job Object / no-kill | **[VERIFIED]** `LimitFlags = 0`; no kill-on-close; no termination API |
| APPLYRM2 | **[VERIFIED]** version/auth/session/replay/4096-byte bound unchanged; preflight pagination untouched; Start/Stop results structured and secret-free |

No separate process registry, lifecycle owner or secret system was found.

---

## 4. Failure paths

| Path | Assessment |
|---|---|
| Helper crash/restart | Fails closed; no persisted PID trusted; stale processes not adopted or killed |
| IPC disconnect during Start/Stop | Guard released and child handles retained before response delivery |
| Unknown activity | Blocks Stop (`STOP_BLOCKED` initially, `STOP_PENDING` at later boundaries) — see L-1 for endpoint availability caveat |
| Stale dashboard lease | Backend maps expired/unknown leases to `state=unknown`; Stop blocked |
| Worker drain timeout / Laravel exit timeout / MariaDB failure | Each returns `STOP_PENDING` + `Degraded`; no forced termination |
| Quarantined live child | Blocks Start for that service and blocks Stop |
| Duplicate lifecycle requests | Rejected by shared guard |
| PID reuse / identity uncertainty | Rejected by exact PID+path+start FILETIME+hash+listener-owner checks |

No path was found that produces a false `START_OK` or an inaccurate `Stopped` state. The one path that prevents a true `STOP_OK` is L-1.

---

## 5. Test coverage

**Existing focused tests (not re-run in this audit):** Rust mock suites (identity, shutdown, provisioning, Stop, server, Start, guard, quarantine), PHPUnit `RuntimeControlExitTest` (7 tests), Worker `test_control.py` (11 tests after C1). `cargo test --offline` and the focused Python/PHP suites passed in their respective stages.

**Still untested against real runtime:**

- Full Start → Running → Stop → Stopped sequence with real MariaDB/PHP/Python processes.
- Real Job Object assignment and no-kill-on-helper-exit.
- Real Worker drain/exit and Uvicorn `should_exit`.
- Real PHP CTRL_BREAK self-exit and response flush.
- Real MariaDB identity verification, account provisioning and SQL `SHUTDOWN`.
- Real Browser Dashboard lease register/heartbeat/release.
- The L-1 failure mode (it is invisible to static activity mocks).

No unrelated historical suite was re-run in this audit; no process was launched.

---

## 6. Severity summary

| ID | Severity | Finding |
|---|---|---|
| L-1 | **High** | Activity rechecks query stopped Worker/Laravel endpoints → Stop cannot reach `STOP_OK` in real runs |
| L-2 | Medium | Provisioned MariaDB identity port not compared with current plan port |
| L-3 | Low | `all_stopped:true` can accompany `STOP_PENDING` |
| L-4 | Medium | Missing control credential allows Running state with no Stop capability |

**Critical findings: none.** Security invariants, APPLYRM2, no-kill policy, identity verification and quarantine containment remain intact.

---

## 7. Recommendation

**Do not begin a controlled integration test plan yet.** L-1 must be corrected first: activity revalidation should exclude services whose exit has been independently verified by the identity gate, while preserving the initial gate and fail-closed behavior for all still-running services. L-2 should be tightened at the same time. L-3/L-4 can be handled as separate low/medium cleanups.

After L-1/L-2 are corrected and focused tests are extended to simulate endpoint loss after verified exit, a bounded, owner-approved integration test can be planned with real services under a disposable install root. No real service was launched, signalled or terminated during this audit.

---

## 8. Scope compliance

No source, test, configuration, report (other than this new audit), secret, `.env`, `.qodo`, database, queue job, Windows setting, Git setting or POC file was modified. No process was launched or terminated. Git: staged 0, modified 16, untracked 38,889 (including this report). 0 `*applymate*` processes.

**Stop point:** audit complete. Awaiting owner review.
