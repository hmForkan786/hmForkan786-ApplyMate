# Stage 3C-5L-R1 — Lifecycle Readiness Corrections

**Date:** 2026-11-20
**Scope:** corrections for L-1 through L-4 from `Stage-3C-5L-End-to-End-Readiness-Audit.md`. Read-only evidence plus mock-based tests; no real service was launched, signalled or stopped.

**Legend:** **[IMPLEMENTED]**, **[MOCK-TESTED]**, **[BUILD CHECKED]**, **[UNTESTED]** against real runtimes.

---

## L-1 — Activity rechecks after independently verified exits

**Root cause:** `stop_lifecycle.rs` used `ActivitySource::observe()` at every boundary, and `HttpControlClient::observe()` always queried both Laravel and Worker HTTP endpoints. After a service's exit had been independently verified by `ProcessRegistry`, its endpoint was gone, producing `ActivityError::Unknown`, `STOP_PENDING` and `Degraded`; Stop could never reach `STOP_OK`.

**Correction [IMPLEMENTED]:**
- `activity.rs`: added `ActivitySource::observe_excluding(&[ServiceRole])`. The default delegates to `observe()`, preserving the initial full gate.
- `control_client.rs`: `observe()` delegates to `observe_excluding(&[])`; the override skips HTTP calls for roles passed as independently verified stopped and emits Known/zero observations for them. Endpoint loss alone is never treated as exit evidence — only the identity gate can supply that role.
- `stop_lifecycle.rs`: tracks `verified_stopped` roles, populated only after `wait_for_exit()` succeeds. Boundary rechecks pass that set. Explicit checks now require Worker stopped before Laravel drain, Worker+Laravel stopped before MariaDB shutdown, and all three verified + no live quarantine before `STOP_OK`.

**[MOCK-TESTED]** `verified_exits_remove_dead_endpoint_activity_requirements` uses an activity source whose full `observe()` fails after the initial gate; correct exclusion allows full `STOP_OK`. Existing tests cover initial gate, active lease blocking, unknown activity, unverified exit and all-stopped consistency.

---

## L-2 — MariaDB identity port validation

**Root cause:** `server.rs` replaced `shutdown_config.port` with the plan port, and isolation verification never compared the plan port with the persisted canonical identity port.

**Correction [IMPLEMENTED]:**
- `db_shutdown.rs::IsolationContext` gained `identity_port`; `SystemIsolationVerifier::verify()` returns `PortMismatch` when `port != identity_port`.
- `server.rs` no longer overwrites the verified identity port. A plan-port mismatch returns `STOP_BLOCKED` with `mariadb_identity_port_mismatch` before any SQL connection. Isolation still checks root, user-data path, executable containment, non-XAMPP, port range and configured identity.
- `provisioning.rs` and all test fixtures construct the new field from the persisted identity.

**[MOCK-TESTED]** `identity_port_mismatch_fails_closed`, `caller_supplied_port_cannot_override_persisted_identity`, plus existing isolation/XAMPP tests.

---

## L-3 — Consistent `all_stopped` semantics

**Root cause:** `all_stopped()` was computed from service state labels alone, so a `STOP_PENDING` result could report `all_stopped:true`.

**Correction [IMPLEMENTED]:**
- `StopOutcome::all_stopped()` now requires `status == StopStatus::Ok`, an empty identifier-free quarantine snapshot, exactly three services and every service `Stopped`.
- `StopOutcome` gained `quarantine: Vec<QuarantineSnapshot>`, populated from the quarantine sink before the final result.
- Final success path checks independently verified exits and live quarantine explicitly before setting `STOP_OK`.

**[MOCK-TESTED]** `stop_pending_never_claims_all_stopped`, `unknown_activity_before_stop_ok_prevents_full_success`, `live_quarantine_blocks_stop`, full-success test.

---

## L-4 — Runtime control credential preflight

**Root cause:** Start could report `START_OK` without the protected Laravel runtime-control credential, leaving Stop unable to authenticate to Laravel control endpoints.

**Correction [IMPLEMENTED]:**
- `runtime_preflight.rs::evaluate_preflight()` now loads the DPAPI-protected runtime-control secret and adds a **Required** item `laravel.runtime_control_credential` with `depends_on ["laravel"]`.
- Missing install id, unreadable store, invalid format or empty value produce `Missing`; only a valid format produces `Ready`. No plaintext value, path or secret appears in the item or diagnostics.
- `blocked_services()` therefore blocks Laravel, and the Start coordinator already prevents its dependent Worker. Partial-start reporting remains accurate. Existing optional AI-provider behavior is untouched.

**[MOCK-TESTED]** new integration tests: missing credential blocks Laravel, valid credential is Ready, invalid/unreadable fails closed, item is Required with Laravel dependency, no AI-provider requirement added.

---

## Exact files changed

| File | Change |
|---|---|
| `runtime-manager/src/activity.rs` | Added `observe_excluding` with fail-closed default. |
| `runtime-manager/src/control_client.rs` | Production adapter skips endpoints for independently stopped services. |
| `runtime-manager/src/stop_lifecycle.rs` | Verified-stopped tracking, boundary checks, quarantine snapshot, authoritative `all_stopped`. |
| `runtime-manager/src/db_shutdown.rs` | `identity_port` field, `PortMismatch`, verifier check, new tests. |
| `runtime-manager/src/server.rs` | Preserves verified identity port, rejects plan mismatch, builds isolation from identity. |
| `runtime-manager/src/provisioning.rs` | Supplies `identity_port` from persisted identity. |
| `runtime-manager/src/runtime_preflight.rs` | Required runtime-control credential preflight item. |
| `runtime-manager/tests/runtime_preflight.rs` | 3 new credential preflight tests. |

No Laravel, Worker, MariaDB live, secret, `.env`, Git, Windows or POC file was modified.

---

## Focused test commands and exact results

```text
cargo test --offline --lib stop_lifecycle::   -> 8 passed; 0 failed
cargo test --offline --lib db_shutdown::      -> 7 passed; 0 failed
cargo test --offline --test runtime_preflight -> 51 passed; 0 failed
cargo test --offline --lib server::           -> 11 passed; 0 failed
cargo check --offline --tests                 -> Finished, no warnings/errors
cargo test --offline                          -> 554 passed; 0 failed
```

The full Rust run covers all prior Start, Job Object, quarantine, Worker/control and PHP-related Rust contracts; no unrelated audit was repeated.

---

## Verification status

- **Mock-tested:** all four corrections, including endpoint loss after verified exit, port mismatch, contradictory result states and credential preflight.
- **Build checked:** complete Rust crate and all tests.
- **Not exercised against real runtime:** real Stop with actual service endpoint loss, real MariaDB SQL shutdown, real DPAPI control credential, real browser heartbeats, real PHP exit. No service was launched or terminated.

**Final stop point:** corrections complete and verified. Controlled integration testing has not been started; awaiting owner review.
