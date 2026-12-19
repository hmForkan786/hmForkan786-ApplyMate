# ApplyMate Priority 3.2 — AI Usage & Cost Integrity Implementation Report

**Date:** 2026-12-05
**Mode:** Read-only audit, proposal, and schema-independent preparation. No migration created or executed.
**Final verdict:** `BLOCKED`

---

## 1. Executive summary

Priority 3.2 completed the mandatory read-only architecture/database audit and produced the required migration proposal. It also implemented schema-independent integrity components (request state machine, cost-source classifier, idempotency hashing) with deterministic tests.

The core persistence guarantees — atomic quota reservation, durable request lifecycle, idempotency enforcement, duplicate-settlement prevention and actual-cost persistence — **cannot be implemented without the owner-approved schema changes** in `ApplyMate-Priority-3.2-Database-Migration-Proposal.md`. Per the approval gate, no migration file was created and no database was touched.

Existing AI behavior remains fully compatible: full backend suite `430 tests / 2500 assertions`, 2 intentionally skipped approval-gated concurrency cases, PASS.

---

## 2. Schema audit (Priority 3.2A)

### Requirement-to-source mapping

| Requirement | Existing source | Verified support |
|---|---|---|
| AI usage table | `2026_11_16_400001_create_ai_tables.php`; `Models/AiUsageLog.php` | Basic log only |
| Indexes | `(provider, created_at)` | Insufficient for lifecycle/idempotency |
| Unique constraints | None | No duplicate prevention |
| Transactions | None in AI path | No atomic reservation |
| Row locking | None in AI path | No concurrent guard |
| Idempotency | `DTOs/AiRequest.php::$idempotencyKey` exists but unused | Not implemented |
| Provider request ID | Parsed into `AiResponse.responseId` by `OpenRouterProvider` | Not persisted |
| Actual cost | Parsed into `AiResponse.actualCost` | Only written to structured log, not persisted |
| Estimated cost | `AiUsageLog.estimated_cost` decimal(10,6) | Field exists but adapters never set it |
| Lifecycle states | `success` boolean only | No explicit states/transitions |
| Timeout settlement | `HandlesProviderErrors`, `AiService` | No `UNKNOWN_OUTCOME` |
| Queue safety | No AI queue job; Database Queue available with `retry_after=90s` | N/A |
| Error handling | Typed `AiProviderException` with categories and fallback eligibility | Adequate for failure classification |

### Request path (source-verified)
1. `AiService::chat()` resolves `AiSetting::current()` and builds `[primary, fallback]`.
2. `ModelEligibilityService::decide()` performs provider/model/pricing/capability/quota validation per attempt.
3. Blocked decision → `policy_block` log row + `AiModelPolicyException` (422).
4. Fallback provider passes `testConnection()`; its model name is cleared.
5. Adapter HTTP request; response normalization extracts content, tokens, `id`, `finish_reason`, `usage.cost`.
6. `AiService::logAttempt()` writes one `ai_usage_logs` row **after** provider return.
7. Eligible failures fall back once; auth/config failures throw immediately.

### Identified gaps
- Race: two concurrent requests can both pass the read-then-count check before either log row commits.
- Settlement gap: provider may bill a request whose later local log insert fails.
- Ambiguous timeout: provider-processed vs pre-dispatch failure indistinguishable.
- Retry gap: same idempotency key creates a second logical request and second quota charge.
- Reporting: `estimated_cost` is always NULL, so the dashboard shows 0 for an unknown value.

---

## 3. Migration proposal reference

Created: `project-management/reports/ApplyMate-Priority-3.2-Database-Migration-Proposal.md`

It specifies: extension of `ai_usage_logs` (request UUID, idempotency hash, provider request ID, state, actual cost, cost source, currency, failure category, settlement time, metadata), new `ai_quota_reservations` and `ai_quota_counters` tables, unique constraints, indexes, FK policy, data migration, transaction design, rollback, storage impact, tests and alternatives.

**Status:** `BLOCKED — AWAITING OWNER APPROVAL`. No DDL was applied.

---

## 4. Reservation architecture (prepared, not implemented)

Intended transaction (documented in the proposal, not coded against a database):

1. Validate provider, model, pricing, capabilities, permissions and per-request token limits using existing services.
2. Open `DB::transaction` with 3 deadlock retries.
3. `lockForUpdate()` the relevant `ai_quota_counters` rows (global/user × day/month).
4. Check `used + units <= configured limit`; reject without dispatch otherwise.
5. Increment counters and insert `ai_quota_reservations(state=RESERVED, expires_at=now+TTL)`.
6. Commit; only then dispatch the provider request.

**Not implemented** because the tables do not exist. The current `AiQuotaService` remains read-based with a global `Cache::lock('ai-quota-check', 5)` mutex; this is explicitly **not** a production concurrency guarantee.

Refusal condition honored: if the database engine cannot provide the required guarantee, the limitation is documented rather than claimed as atomic safety.

---

## 5. Request lifecycle (prepared, not wired)

Created `backend/app/Services/Ai/Usage/AiRequestState.php` — schema-independent state machine:

- States: `PENDING`, `RESERVED`, `DISPATCHING`, `SUCCEEDED`, `FAILED`, `TIMED_OUT`, `UNKNOWN_OUTCOME`, `SETTLED`, `RELEASED`, `EXPIRED`, `CANCELLED`.
- Valid path: `PENDING → RESERVED → DISPATCHING → SUCCEEDED → SETTLED`.
- Failure paths: validation/quota rejection → `FAILED`/`CANCELLED`; provider failure → `FAILED → SETTLED`; timeout → `TIMED_OUT → UNKNOWN_OUTCOME | SETTLED | FAILED`.
- Terminal: `SETTLED`, `RELEASED`, `EXPIRED`, `CANCELLED`.
- `assertTransition()` rejects settlement before dispatch, duplicate settlement, release of a settled request, and reuse of terminal identities.

**Not wired into `AiService`** — durable state requires the migration. No prompt, CV, cover letter or job content is stored by this class.

Evidence: `UsageIntegrityPreparationTest::test_valid_lifecycle_path`, `test_settlement_before_dispatch_is_rejected`, `test_duplicate_settlement_and_release_of_settled_are_rejected`, `test_uncertain_and_timeout_paths_are_explicit` — PASS.

---

## 6. Idempotency (prepared, not wired)

Created `backend/app/Services/Ai/Usage/AiIdempotency.php`:

- `hash(?int $userId, string $operation, string $key)` → HMAC-SHA256 using the application key as secret.
- Scope: user + operation + key. Raw key is never stored or logged.
- Empty/oversized key rejected; missing application key fails closed.

**Not wired** — enforcement requires the `idempotency_hash` column and unique constraint from the proposal.

Evidence: `UsageIntegrityPreparationTest::test_idempotency_hash_is_deterministic_and_never_contains_raw_key`, `test_empty_idempotency_key_is_rejected` — PASS.

---

## 7. Cost accounting (prepared, not wired)

Created `backend/app/Services/Ai/Usage/AiCostRecord.php`:

- `PROVIDER_REPORTED`: actual cost from `usage.cost`, preserved exactly (verified at 8-decimal test precision), optional currency only when supplied.
- `ESTIMATED`: locally computed estimate, kept in a separate field; never presented as provider billing.
- `UNKNOWN`: missing/invalid cost → both cost fields null, currency null. **Never zero.**

**Not wired into persistence** — `AiService::logAttempt()` still writes only `estimated_cost` (currently always null) and logs a cost-observability event containing identifiers only.

Evidence: `UsageIntegrityPreparationTest::test_provider_reported_cost_is_preserved_exactly`, `test_missing_cost_is_unknown_never_zero`, `test_estimated_cost_is_not_presented_as_actual` — PASS.

---

## 8. Timeout handling

Existing sources inspected: `HandlesProviderErrors` (401/403 auth, 400/404/422 config, 429 rate limit, 408/504 timeout, 5xx server, connection timeout detection), `config/ai.php` (60s request / 10s connect), `config/queue.php` (`retry_after=90s`), two existing non-AI jobs with bounded `tries`/`timeout`/`backoff`, no AI job.

Defined but not yet durable: connection timeout, response timeout, reservation TTL, settlement timeout, `UNKNOWN_OUTCOME` state. No automatic retry of an uncertain request; no paid retry path (paid models disabled).

---

## 9. Settlement

Design documented in the proposal: reservation `RESERVED → SETTLED` under row lock, single log insert guarded by unique `request_uuid`, actual cost written only when supplied, release/decrement only from `RESERVED`, expiry sweep, explicit reconciliation from `UNKNOWN_OUTCOME`.

**Not implemented** — no transaction, no reservation table, no unique constraint.

---

## 10. Concurrency tests

Prepared in `backend/tests/Feature/Ai/UsageIntegrityPreparationTest.php`:

- 9 executable tests (35 assertions) — PASS.
- 2 tests explicitly skipped with fixed reasons: atomic concurrent reservation (requires approved migration), MariaDB row-lock concurrency proof (requires approved isolated database).

SQLite tests are not presented as proof of MariaDB concurrency. No test connected to port 3306 or any protected runtime database.

---

## 11. Regression tests

- Focused AI suites: PASS.
- **Full backend suite: `430 tests, 2500 assertions, 2 skipped — OK`.**
- Frontend `npm run build` (`vue-tsc -b && vite build`): PASS; bundle secret scan: 0 hits.
- PHP lint on all new PHP files: PASS.

---

## 12. Remaining blockers

1. Owner approval of the migration proposal.
2. Implementation of reservation, lifecycle, idempotency storage and actual-cost persistence after approval.
3. MariaDB concurrency verification on an approved isolated database.
4. Live provider verification (Priority 3.3) still pending.
5. `estimated_cost` remains unpopulated by adapters — no estimator was invented.

---

## 13. No changes to protected resources

No migration, DDL, seed, truncate, database connection to port 3306, port 8000 interaction, runtime modification, `.env` change, encryption-key change, package install, model download, GPU change, Git staging/commit/push, cleanup or deletion occurred. Existing uncommitted work and untracked files are preserved.

**Final verdict:** `BLOCKED` — schema-independent preparation is complete and tested; all persistence-critical requirements await owner approval.
