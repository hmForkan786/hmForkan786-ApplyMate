# ApplyMate Priority 3.2 — Final Implementation Report

**Date:** 2026-12-05
**Mode:** Final verification and schema-free corrections. No migration created or executed.
**Final verdict:** `BLOCKED`

---

## 1. REV2 design verification against actual source

| REV2 design item | Verified source / finding | Status |
|---|---|---|
| Logical request identity | No `ai_requests` table/entity exists; `AiRequest` DTO has `idempotencyKey` only | Designed, not implemented |
| Provider attempt identity | No `ai_provider_attempts` table; `AiService` has no attempt records | Designed, not implemented |
| Request ↔ attempt relationship | `AiService::chat()` loops providers but records only aggregate logs | Designed, not implemented |
| Non-null actor scope | `AiIdempotency::hash()` uses `($userId ?? 'anonymous')` — collides across anonymous callers | Mismatch documented; owner decision pending |
| HMAC idempotency + versioning | `AiIdempotency` HMAC-SHA256 with `config('app.key')`; no version column; `RuntimeAppKeyServiceProvider` exposes `app.previous_keys` | Partially prepared |
| Anonymous request behavior | No trusted anonymous scope source in source | Owner decision pending |
| Idempotency replay | No storage, lookup or replay path | Designed, not implemented |
| Reservation state machine | `AiRequestState` existed with `RESERVED → EXPIRED/RELEASED` and `UNKNOWN_OUTCOME → FAILED` | Mismatch corrected in this phase |
| Dispatch uncertainty | `UNKNOWN_OUTCOME` state exists but no durable reservation | Designed, not implemented |
| Request quota reservation | `AiQuotaService` read-then-count; no reservation | Designed, not implemented |
| Token quota reservation | Per-request token caps only | Designed, not implemented |
| Daily/monthly counter consistency | Counted live from `ai_usage_logs`; no counters | Designed, not implemented |
| Counter creation race safety | No counter rows; `Cache::lock` global mutex | Designed, not implemented |
| Deterministic lock ordering / deadlock retry | Not present | Designed, not implemented |
| Primary/fallback accounting | One log per attempt today, but no attempt identity | Designed, not implemented |
| Actual cost persistence | `AiResponse.actualCost` parsed, not persisted | Designed, not implemented |
| Cost-source classification | `AiCostRecord` prepared, not wired | Prepared |
| Duplicate settlement prevention | No unique constraints | Designed, not implemented |
| Result-envelope encryption | No result table | Designed, not implemented |
| Retention and reconciliation | No policy implemented | Owner decision pending |
| Safe expiry and release | Now enforced in `AiRequestState` (pre-dispatch only) | Corrected in this phase |
| Rollback / evidence preservation | Proposal only; no DDL applied | Designed, not implemented |

---

## 2. Mismatches resolved in this phase (schema-free)

1. **`backend/app/Services/Ai/Usage/AiRequestState.php`** — transitions aligned with REV2 §6:
   - `RESERVED → EXPIRED|RELEASED` retained **only** as pre-dispatch transitions.
   - `DISPATCHING → EXPIRED|RELEASED` forbidden.
   - `UNKNOWN_OUTCOME → FAILED` removed; `UNKNOWN_OUTCOME → SETTLED` is the only reconciliation path.
   - Removed `TIMED_OUT` from request-level states (timeout maps to `UNKNOWN_OUTCOME`).
2. **`backend/app/Http/Controllers/Api/V1/AiController.php::usageSummary()`** — `estimated_cost` is now `null` with `estimated_cost_known=false` when no estimate exists. Unknown is no longer rendered as zero.
3. **`frontend/src/pages/AiSettings.vue`** — displays "Unknown (no estimate recorded)" and "Unknown (schema approval pending)" instead of `0`.
4. **`backend/tests/Feature/Ai/UsageIntegrityPreparationTest.php`** — updated transition assertions; added `AiSafetyApiTest::test_unknown_cost_is_not_reported_as_zero`.

These changes are schema-free and do not touch gated behavior.

---

## 3. Owner decisions required before dependent implementation

- **Anonymous scope source:** safe options — (a) `anon:{server-session-id}` from an existing server-held session, (b) disable anonymous idempotency (`idempotency_hash = NULL`). REV2 recommends (b) unless (a) is approved.
- **Result-envelope retention:** proposed 24 h, ≤64 KB encrypted payload; owner must approve or change.
- **HMAC rotation window:** proposed dual-read of current + `app.previous_keys` for one deployment cycle; owner must set duration.

No choice was silently made.

---

## 4. Approval gates

| Gate | Status |
|---|---|
| Gate A — migration plan approval | **No approval received.** No migration file created or executed. |
| Gate B — disposable MariaDB | **No approved disposable instance/database named.** MariaDB verification `BLOCKED`. |
| Database inspection | No connection to port 3306 or any protected runtime database. |

---

## 5. Test evidence

- Focused AI safety+usage tests: `17 tests, 67 assertions`, 2 deliberate skips — OK.
- **Full backend suite: `431 tests, 2512 assertions, 2 skipped — OK`.** Skips are fixed-reason approval gates (atomic reservation, MariaDB concurrency), not failures.
- Frontend `npm run build`: PASS; production bundle secret-pattern scan: 0 hits.
- PHP lint on changed PHP files: PASS.
- Static analysis: `NOT VERIFIED` — no PHPStan/Larastan installed; no package installed.

---

## 6. Not implemented (blocked)

Atomic request/token reservation, counter tables, request/attempt identity, durable lifecycle, idempotency storage/replay, actual-cost persistence, duplicate-settlement prevention, result envelope, reconciliation persistence, MariaDB concurrency proof.

---

## 7. Safety confirmation

No `.env`, key, encryption key, global env, XAMPP service, port 3306/8000, protected runtime (`37c32b63fcab9f08`, `7a7879e878ad1934`, `f1a264d1ab7a2293`), protected folder, package, model or GPU setting was touched. No Git staging/commit/push or destructive command.

**Final verdict:** `BLOCKED` — REV2 design is complete and schema-free defects are fixed; all persistence-critical work awaits Gate A/B approval.
