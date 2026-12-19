# ApplyMate Priority 3.2 — Database Migration Proposal (NOT EXECUTED)

**Date:** 2026-12-05
**Status:** `PROPOSAL ONLY — AWAITING OWNER APPROVAL`
**Mode:** Read-only schema audit plus proposed DDL. No migration file was created and no database was modified.

---

## 1. Existing schema summary

Source of truth inspected (not assumptions):

- `backend/database/migrations/2026_11_16_400001_create_ai_tables.php`
- `backend/database/migrations/2026_12_04_000001_add_fallback_provider_to_ai_settings_table.php`
- `backend/app/Models/AiUsageLog.php`
- `backend/app/Models/AiSetting.php`
- `backend/app/Services/Ai/AiService.php`
- `backend/app/Services/Ai/ModelCatalog/AiQuotaService.php`

### `ai_settings`
`id`, `active_provider` (string 40), `fallback_provider` (string 40, nullable), `active_model` (string, nullable), `api_keys` (text, encrypted array), `base_urls` (text, array), `temperature` (decimal 3,2), `max_tokens` (unsigned int), `timestamps`. Singleton row `id = 1`.

### `ai_usage_logs`
`id`, `user_id` (nullable FK → users, `nullOnDelete`), `provider` (string 40), `model` (nullable string), `operation` (string 80), `prompt_tokens`, `completion_tokens`, `total_tokens` (nullable unsigned int), `estimated_cost` (decimal 10,6, nullable), `duration_ms` (nullable unsigned int), `success` (bool), `error_message` (nullable string), `timestamps`. Single index: `(provider, created_at)`.

### Queue/cache
Laravel Database Queue (`config/queue.php` default `database`, `retry_after = 90s`), `jobs` and `cache` tables exist. Two non-AI jobs exist (`RunBrowserTask`, `RunJobSourceImport`) using `ShouldQueue`, bounded `tries`, `timeout`, `backoff`, and `ShouldBeUnique` in one case. No AI queue job exists.

---

## 2. Exact identified limitations

| Requirement | Current support | Evidence |
|---|---|---|
| Atomic quota reservation | **None.** Read-then-count, then dispatch; no transaction, no row lock | `AiQuotaService::check()/evaluate()` |
| Concurrent request protection | Global `Cache::lock('ai-quota-check', 5)` mutex only; not scoped to user/period, no reservation persisted | `AiQuotaService::check()` |
| Idempotency | `AiRequest.idempotencyKey` exists in DTO but is never stored or checked | `DTOs/AiRequest.php`, grep: no storage usage |
| Unique provider request ID | OpenRouter `id` parsed into `AiResponse.responseId` but never persisted | `OpenRouterProvider::chat()`, `AiService::logAttempt()` |
| Actual cost persistence | **None.** `usage.cost` parsed into `AiResponse.actualCost` but only written to a structured log; `estimated_cost` is never populated by adapters | `AiService::logAttempt()` |
| Request lifecycle states | none | `AiUsageLog` has only `success` bool |
| Timeout settlement | no explicit state | `AiService::chat()`, `HandlesProviderErrors` |
| Duplicate settlement prevention | none | no unique constraint |
| Failed request accounting | basic `success=false` + `error_message` only | `AiUsageLog` |
| Queue retry safety | N/A — AI calls are synchronous | no AI job |

### Request flow actually implemented (source-verified)
1. `AiService::chat()` reads `AiSetting::current()` and builds provider chain (primary + optional fallback).
2. Per attempt, `ModelEligibilityService::decide()` validates provider/model/pricing/capability/quota.
3. On a blocked decision, a `policy_block` usage row is written and `AiModelPolicyException` is thrown.
4. Fallback provider passes `testConnection()` before dispatch; its model name is cleared.
5. `$instance->chat()` performs the HTTP request.
6. Adapter extracts content, tokens, `id`, `finish_reason`, `usage.cost`.
7. `logAttempt()` writes one `ai_usage_logs` row **after** the provider returns.
8. Eligible failures fall back once; authentication/configuration failures throw immediately.
9. Response returns to caller.

### Race conditions / accounting gaps
- Two concurrent requests can both pass the count check before either log row is committed → limit exceeded.
- A provider may bill a request whose local log insert fails (no settlement record).
- Timeout after provider processing is indistinguishable from a pre-dispatch failure; no `UNKNOWN_OUTCOME`.
- Retry with the same idempotency key would create a second log and a second quota charge.
- `estimated_cost` is always `NULL`, so dashboard sums display 0 for an unknown value.

---

## 3. Proposed tables

### 3.1 Extend `ai_usage_logs` (no new table for core accounting)
Add columns in §4. Keep all existing columns and semantics unchanged; `estimated_cost` continues to mean *locally estimated only*.

### 3.2 New `ai_quota_reservations`
Durable reservation record linking a logical request to quota consumption.

### 3.3 New `ai_quota_counters`
Transactional per-scope/per-period counters with row locking. This is the single authoritative ledger; no duplicated daily/monthly counters in application memory.

Rationale: a `SELECT COUNT(*)` over `ai_usage_logs` cannot be safely locked in MariaDB and cannot represent in-flight reservations. A locked counter row gives a well-defined atomic check-and-increment under the existing MariaDB runtime.

---

## 4. Proposed columns

### `ai_usage_logs` additions
| Column | Type | Nullable | Purpose |
|---|---|---|---|
| `request_uuid` | `char(36)` | yes | Internal logical request identity; unique |
| `idempotency_hash` | `char(64)` | yes | HMAC-SHA256 of user+operation+key; raw key never stored |
| `provider_request_id` | `string(191)` | yes | OpenRouter response `id` |
| `state` | `string(24)` | yes | Lifecycle state; NULL = legacy settled row |
| `actual_cost` | `decimal(16,8)` | yes | Provider-reported cost only; never estimated |
| `cost_source` | `string(20)` | yes | `PROVIDER_REPORTED` / `ESTIMATED` / `UNKNOWN` |
| `currency` | `char(3)` | yes | Only when provider supplies it; never fabricated |
| `failure_category` | `string(40)` | yes | Typed category from `AiProviderException` |
| `settled_at` | `timestamp` | yes | Settlement time |
| `usage_metadata` | `json` | yes | Non-sensitive token detail only (e.g. cached tokens) |

### `ai_quota_reservations`
| Column | Type | Nullable | Purpose |
|---|---|---|---|
| `id` | bigint PK | no | — |
| `request_uuid` | `char(36)` | no | Links reservation to logical request |
| `user_id` | FK → users | yes | Matches current nullable user semantics |
| `operation` | `string(80)` | no | Task type |
| `idempotency_hash` | `char(64)` | yes | Idempotency scope |
| `units` | `unsigned int` | no | Reserved request units (1) |
| `state` | `string(24)` | no | `RESERVED`/`SETTLED`/`RELEASED`/`EXPIRED`/`UNKNOWN_OUTCOME` |
| `expires_at` | `timestamp` | no | Reservation TTL |
| `settled_at` | `timestamp` | yes | Settlement time |

### `ai_quota_counters`
| Column | Type | Nullable | Purpose |
|---|---|---|---|
| `id` | bigint PK | no | — |
| `scope` | `string(24)` | no | `global_requests`/`global_tokens`/`user_requests`/`user_tokens` |
| `scope_key` | `string(64)` | no | `global` or user id |
| `period` | `string(8)` | no | `day` / `month` |
| `period_start` | `date` | no | UTC period boundary |
| `used` | `unsigned bigint` | no | Consumed units |

---

## 5. Unique constraints

- `ai_usage_logs.request_uuid` → `UNIQUE`.
- `ai_usage_logs(user_id, operation, idempotency_hash)` → `UNIQUE` (MariaDB permits multiple NULLs, so legacy rows are unaffected).
- `ai_quota_reservations.request_uuid` → `UNIQUE`.
- `ai_quota_reservations(user_id, operation, idempotency_hash)` → `UNIQUE` where non-null.
- `ai_quota_counters(scope, scope_key, period, period_start)` → `UNIQUE` (lock target).

---

## 6. Indexes

- `ai_usage_logs(state, created_at)` — lifecycle queries / reconciliation.
- `ai_usage_logs(idempotency_hash)` — idempotency lookup.
- `ai_usage_logs(provider_request_id)` — provider reconciliation.
- `ai_quota_reservations(state, expires_at)` — expiry sweep.
- `ai_quota_reservations(user_id, created_at)` — per-user audit.
- Keep existing `ai_usage_logs(provider, created_at)`.

---

## 7. Foreign keys

- `ai_usage_logs.user_id` → `users.id`, `NULL ON DELETE` (existing).
- `ai_quota_reservations.user_id` → `users.id`, `NULL ON DELETE` (consistent with logs).
- No FK from reservations to logs: settlement is application-controlled and must survive log-write failures.

---

## 8. Data migration strategy

- All new `ai_usage_logs` columns are nullable: existing rows need **no backfill**.
- Legacy rows with `state = NULL` are interpreted as terminal (`SUCCEEDED` if `success=true`, else `FAILED`) by the application, never rewritten during migration.
- `ai_quota_counters` starts empty; counters are created lazily on first reservation in the new period. Historical usage is not imported (would risk double counting).
- `ai_quota_reservations` starts empty.
- No price/currency backfill: unknown cost stays unknown.

---

## 9. Backward compatibility

- Existing code paths that write only the original columns continue to work; new columns are nullable and have no NOT NULL defaults.
- `estimated_cost` semantics unchanged; it is not renamed or reused.
- Existing dashboard queries (`AiController::usage()`, `usageSummary()`) remain valid; they can later read `actual_cost`/`cost_source` without breaking older rows.
-Policy flags remain default-off; deployment of schema alone does not enable enforcement.

---

## 10. Transaction design

### Reservation (before dispatch)
```
DB::transaction(function () use (...) {
    foreach (scopes as scope) {
        $counter = AiQuotaCounter::where(...)->lockForUpdate()->firstOrCreate(...);
        if ($counter->used + $units > limit) throw QuotaExceeded;
    }
    foreach (scopes as scope) { increment used atomically }
    AiQuotaReservation::create([... state => RESERVED, expires_at => now()+TTL]);
}, attempts: 3);   // deadlock retry
```
No provider request is made until this commits.

### Settlement (after successful response)
Within one transaction:
- lock reservation `FOR UPDATE`; allow only `RESERVED → SETTLED`;
- insert `ai_usage_logs` row with `request_uuid` (unique constraint blocks duplicate settlement);
- write `actual_cost` only when supplied and numeric, set `cost_source=PROVIDER_REPORTED`; otherwise `actual_cost=NULL`, `cost_source=UNKNOWN`;
- write `estimated_cost` only from a documented estimator, `cost_source=ESTIMATED` when actual is absent;
- set `settled_at`; reservation state `SETTLED`.

### Release
`RESERVED → RELEASED` only; decrement counters in the same transaction. Releasing `SETTLED` or `RELEASED` is rejected.

### Uncertain outcome
`RESERVED → UNKNOWN_OUTCOME`; counters stay consumed; no duplicate dispatch. Reconciliation is an explicit owner/admin action using `provider_request_id`.

### Expiry
Scheduled sweep: `RESERVED` rows older than `expires_at` → `EXPIRED`, decrement counters. Must run idempotently.

---

## 11. Rollback strategy

`down()` in reverse order:
1. drop `ai_quota_counters`,
2. drop `ai_quota_reservations`,
3. drop added columns from `ai_usage_logs` only (never `estimated_cost` or original columns).

Risk: in-flight reservations at rollback time lose their durable record. Rollback must be scheduled when no AI requests are in flight; drain via runtime activity middleware before executing.

---

## 12. Existing data preservation

- No existing row is updated or deleted by the proposed migration.
- `estimated_cost` values (currently all NULL) remain untouched.
- Encrypted `ai_settings.api_keys` is not read, decrypted or rewritten by the migration.
- No backup/restore operation is part of this proposal; a pre-deployment backup remains an owner responsibility.

---

## 13. Expected storage impact

Order of magnitude for 10,000 AI requests:
- `ai_usage_logs` additions: ~1–3 MB.
- `ai_quota_reservations`: ~2–4 MB (one row per logical request).
- `ai_quota_counters`: negligible (scope × period rows).

Indexes add comparable overhead. No large model or artifact download is involved.

---

## 14. Test strategy

1. **Unit (no DB):** lifecycle transition table, cost-source classification, idempotency hashing (raw key never stored).
2. **Feature (isolated SQLite):** reservation success, limit rejection, duplicate settlement, duplicate release, unknown outcome.
3. **Concurrency (MariaDB, isolated test database only):** N simultaneous requests for same/different users; assert committed usage never exceeds configured limit.
4. **Rollback test:** migrate up/down on a disposable database, assert original columns and rows survive.
5. **Regression:** full backend suite + frontend build.

SQLite tests are **not** proof of MariaDB row-lock behavior. MariaDB concurrency verification requires an approved isolated database; port 3306 and protected runtimes must not be used.

---

## 15. Risks and alternatives

| Risk | Mitigation |
|---|---|
| Lock contention under global counter | Scope counters per user where possible; short transactions; bounded deadlock retries (3) |
| Clock/period boundary skew | Compute `period_start` in UTC from one application clock |
| Long-running transaction if provider called inside | Never dispatch inside reservation transaction |
| MariaDB vs SQLite locking differences | Explicit MariaDB-only concurrency test; document if unavailable |
| Duplicate idempotency rows | Unique constraint + hashed key; raw key never stored |
| Reservations stranded after worker crash | TTL sweep to `EXPIRED` with counter decrement |
| Unknown provider outcome bypass | Keep counters consumed; explicit reconciliation, never auto-retry |
| Migration on large table | All new columns nullable; metadata-only DDL |

Alternatives considered and rejected:
- **Redis atomic counters** — no approved Redis dependency in the packaged runtime.
- **`GET_LOCK()` advisory locks** — connection-scoped, unreliable with queue workers/pooling.
- **Counting `ai_usage_logs` under lock** — aggregates cannot be reliably locked in MariaDB and exclude in-flight requests.
- **Arbitrary JSON counters in `ai_settings`** — unsafe and explicitly disallowed.

---

## 16. Approval request

**Owner approval is required before any migration file is created or executed.** This document is a proposal only. No DDL was applied, no database connection to port 3306 was made, and no run-time database was touched.

**Status:** `BLOCKED — AWAITING OWNER APPROVAL`
