# ApplyMate Priority 3.2 — Database Migration Proposal REV2

**Date:** 2026-12-05
**Supersedes:** `ApplyMate-Priority-3.2-Database-Migration-Proposal.md` (REV1 remains as historical evidence)
**Status:** `DESIGN REVISION ONLY — NOT APPROVED, NOT EXECUTED`
**Mode:** Read-only inspection. No migration file created; no database connected or modified.

---

## 1. Scope and design principles

REV2 corrects the eight mandatory review findings. It preserves the original schema facts and adds the missing reservation metadata, lifecycle rules, token accounting, request/attempt separation, anonymous idempotency, counter creation safety, replay semantics, and DDL/rollback evidence preservation.

Non-negotiable principles:

1. No provider dispatch before a committed reservation.
2. Once dispatch may have occurred, no automatic expiry or release — evidence is preserved and reconciliation is explicit.
3. One logical request identity; one identity per provider attempt.
4. Actual cost and estimated cost are separate; unknown is never zero.
5. Raw idempotency keys and credentials are never stored or logged.
6. All quota scopes are updated in one transaction or none.
7. Rollback never discards accounting evidence without an export manifest.

---

## 2. Verified existing schema (unchanged facts)

Inspected sources: `backend/database/migrations/2026_11_16_400001_create_ai_tables.php`, `2026_12_04_000001_add_fallback_provider_to_ai_settings_table.php`, `backend/app/Models/AiUsageLog.php`, `backend/app/Models/AiSetting.php`, `backend/app/Services/Ai/AiService.php`, `backend/app/Services/Ai/ModelCatalog/AiQuotaService.php`, `backend/app/Services/Ai/Usage/*`, `backend/app/Services/Ai/DTOs/AiRequest.php`, `backend/app/Providers/RuntimeAppKeyServiceProvider.php`, `backend/composer.json`.

- Laravel `^12.0`, PHP `^8.2` — `Schema::upsert`/`insertOrIgnore` and encrypted casts are available.
- `ai_settings`: singleton row, encrypted `api_keys`.
- `ai_usage_logs`: `id`, nullable `user_id` FK, `provider`, `model`, `operation`, prompt/completion/total tokens, `estimated_cost` decimal(10,6), `duration_ms`, `success`, `error_message`, timestamps; one index `(provider, created_at)`; no unique constraints.
- Database Queue with `retry_after=90s`; no AI queue job.
- `AiRequest::$idempotencyKey` exists in the DTO but has no storage or enforcement.
- `AiIdempotency::hash()` currently hashes `user|operation|key` with `config('app.key')`.
- `AiRequestState` currently permits `RESERVED → EXPIRED|RELEASED` and `UNKNOWN_OUTCOME → FAILED`; REV2 replaces these rules (§6).
- `RuntimeAppKeyServiceProvider` sets `app.previous_keys` when a previous key exists — usable for HMAC key-rotation dual-read.

---

## 3. REV1 defects corrected (summary)

| REV1 defect | REV2 correction | Section |
|---|---|---|
| Reservation lacked timestamps, provider/model, dispatch time, provider request id, reconciliation evidence | Full metadata column set | §5 |
| `RESERVED → EXPIRED/RELEASED` after possible dispatch; uncertain outcomes ambiguous | Strict pre-dispatch/post-dispatch split; explicit matrix | §6 |
| Only request-unit quota; no token reservation or counter adjustment | Separate request/token units, settle deltas, consistent day/month | §8 |
| `request_uuid` unique on usage logs; no attempt identity | `ai_requests` + `ai_provider_attempts`, `attempt_uuid` unique | §9 |
| `anonymous` string collides across users; NULL-unique ambiguity | `actor_key` + versioned HMAC + NULL semantics rules | §10 |
| `lockForUpdate()` on possibly missing counter row | `insertOrIgnore`/`upsert` then lock; ordered locking; bounded retries | §11 |
| No replay behavior | Defined responses by state and encrypted result envelope | §12 |
| Assumed metadata-only DDL; no evidence export before rollback | DDL verification plan + mandatory pre-rollback export | §15 |

---

## 4. Logical model

```
ai_requests (logical request, idempotency scope)
   ├── ai_quota_reservations (one per logical request)
   ├── ai_provider_attempts (0..N per logical request: primary, fallback)
   │      └── ai_usage_logs (one row per recorded attempt)
   └── ai_request_results (encrypted replay envelope, optional)

ai_quota_counters (authoritative locked ledger: scope × period)
```

No counter values are cached in application memory. No prompt, CV, cover letter or Gmail content is stored in any of these tables.

---

## 5. Reservation metadata (correction 1)

### `ai_quota_reservations` columns

| Column | Type | Nullable | Purpose |
|---|---|---|---|
| `id` | bigint PK | no | — |
| `reservation_uuid` | `char(36)` | no, UNIQUE | Durable reservation identity |
| `request_uuid` | `char(36)` | no, FK → `ai_requests.request_uuid` | Logical request |
| `user_id` | FK → `users` | yes, NULL ON DELETE | Mirrors request ownership |
| `operation` | `string(80)` | no | Task type |
| `state` | `string(24)` | no | Lifecycle state (§6) |
| `request_units` | `unsigned int` | no, default 1 | Reserved request units |
| `reserved_input_tokens` | `unsigned int` | no, default 0 | Estimated input tokens |
| `reserved_output_tokens` | `unsigned int` | no, default 0 | `maxCompletionTokens ?? maxTokens` |
| `provider` | `string(40)` | no | Intended primary provider |
| `model` | `string(120)` | yes | Intended primary model |
| `fallback_provider` | `string(40)` | yes | Configured fallback, if any |
| `fallback_model` | `string(120)` | yes | Fallback model, if any |
| `dispatched_at` | `timestamp` | yes | First provider dispatch timestamp |
| `expires_at` | `timestamp` | yes | **Pre-dispatch only** expiry |
| `provider_request_id` | `string(191)` | yes | Provider id once known |
| `provider_response_digest` | `char(64)` | yes | Hash of response metadata, never body |
| `reconciliation_state` | `string(20)` | yes | `NONE`/`PENDING`/`RESOLVED` |
| `reconciliation_reason` | `string(40)` | yes | Fixed code, e.g. `usage_log_insert_failed` |
| `reconciliation_attempts` | `unsigned smallint` | no, default 0 | Bounded reconciliation count |
| `last_reconciled_at` | `timestamp` | yes | — |
| `log_insert_failed_at` | `timestamp` | yes | Preserves failure evidence |
| `usage_snapshot_json` | JSON | yes | Non-sensitive token/cost metadata captured at failure |
| `settled_at` | `timestamp` | yes | Terminal accounting time |
| `created_at`, `updated_at` | timestamps | no | Laravel standard |

Indexes: `UNIQUE(reservation_uuid)`, `(state, expires_at)`, `(user_id, created_at)`, `(provider_request_id)`.

**Reconciliation evidence rule:** if the provider response is obtained but the usage-log insert fails, the reservation is moved to `UNKNOWN_OUTCOME` in the *same transaction that would have written the log*. On transaction rollback, a compensating transaction records `log_insert_failed_at`, `usage_snapshot_json`, `provider_request_id`, `provider_response_digest`, `reconciliation_state=PENDING` and `reconciliation_reason=usage_log_insert_failed`. Counters remain consumed. No retry is automatic.

---

## 6. Reservation and request lifecycle (correction 2)

### States

| State | Meaning | Auto-expiry allowed? |
|---|---|---|
| `PENDING` | Logical request created; no reservation | n/a |
| `RESERVED` | Quota reserved; **no dispatch has started** | **Yes** |
| `DISPATCHING` | Provider call started or locally completed; **may have been billed** | **No** |
| `SUCCEEDED` | Provider success received; awaiting settlement | No |
| `FAILED` | Provider rejected / validation failed before dispatch | No |
| `UNKNOWN_OUTCOME` | Dispatch may have occurred; result unknown | **No** |
| `SETTLED` | Terminal; usage accounted exactly once | No |
| `RELEASED` | Terminal; pre-dispatch reservation released | No |
| `EXPIRED` | Terminal; pre-dispatch reservation expired | No |
| `CANCELLED` | Terminal; pre-dispatch cancellation | No |

### Permitted transitions (exhaustive)

| From | To | Condition |
|---|---|---|
| `PENDING` | `RESERVED`, `FAILED`, `CANCELLED` | validation / reservation result |
| `RESERVED` | `DISPATCHING` | immediately before first provider HTTP call |
| `RESERVED` | `RELEASED` | pre-dispatch failure/cancellation only |
| `RESERVED` | `EXPIRED` | pre-dispatch TTL sweep only |
| `RESERVED` | `FAILED` | policy/quota rejection before dispatch |
| `DISPATCHING` | `SUCCEEDED` | successful provider response |
| `DISPATCHING` | `FAILED` | typed provider error with no billing |
| `DISPATCHING` | `UNKNOWN_OUTCOME` | timeout, worker interruption, log-insert failure |
| `SUCCEEDED` | `SETTLED` | settlement committed |
| `FAILED` | `SETTLED` | failed attempt accounted once |
| `UNKNOWN_OUTCOME` | `SETTLED` | explicit reconciliation only (`resolution` recorded) |
| any other | — | forbidden |

### Hard invariants

- The expiry sweep selects **`state = RESERVED AND expires_at < now()` only**. It never selects `DISPATCHING`, `SUCCEEDED` or `UNKNOWN_OUTCOME`.
- Release is legal only from `RESERVED`. Releasing `SETTLED`, `RELEASED`, `DISPATCHING` or `UNKNOWN_OUTCOME` is rejected.
- `UNKNOWN_OUTCOME` never returns to `DISPATCHING` automatically; no duplicate dispatch.
- Settlement is legal only from `SUCCEEDED`, `FAILED` or `UNKNOWN_OUTCOME` (reconciled), and only once (`SETTLED` is terminal).
- Every transition is performed under a row lock with a transition assertion; invalid transitions throw and are logged with fixed codes.

`AiRequestState` in source must be updated after approval so `RESERVED → EXPIRED/RELEASED` remains valid only pre-dispatch, `UNKNOWN_OUTCOME → FAILED` is removed, and `DISPATCHING → SETTLED` is forbidden.

---

## 7. Request-unit and token-unit accounting (correction 3)

### Counter scopes

`scope ∈ {global_requests, user_requests, global_tokens, user_tokens}`, `period ∈ {day, month}`, `period_start` UTC date.

- **Request units:** every logical request reserves exactly **1** unit in `global_requests` and, when `user_id` is present, `user_requests`, for both `day` and `month` periods (4 locked rows).
- **Token units:** every logical request reserves
  `reserved_input_tokens = ceil(total message characters / 4)` and
  `reserved_output_tokens = maxCompletionTokens ?? maxTokens` (bounded by the existing per-request cap).
  The reserved token amount charged to counters is the **sum** of both, applied to `global_tokens` and `user_tokens` for `day` and `month` (4 more locked rows). Anonymous requests charge only global counters.
- Limits remain from `config/ai_safety.limits` (`global_daily_requests`, `global_monthly_requests`, `user_daily_requests`, `user_monthly_requests`, `per_request_input_tokens`, `per_request_output_tokens`). No monetary budget is invented; paid models stay disabled.

### Check-and-reserve

For each of the (up to 8) counter rows in deterministic order: if `used + units > limit`, abort the whole transaction — no partial reservation, no dispatch. Otherwise increment `used`.

### Settlement adjustment

On settlement, compute `actual_total_tokens` as the sum of tokens reported by **every attempt that may have been billed** (successful or failed attempts with usage), so fallback and partial billing are not undercounted.

For each token counter: `delta = reserved_total_tokens - actual_total_tokens`; apply `used = used + delta` (negative delta releases unused reservation; positive delta charges excess). Request counters are **not** adjusted on settlement — one logical request consumes one request unit regardless of fallback attempts.

Day and month counters for a scope are always adjusted in the same transaction. If any adjustment fails, the entire settlement rolls back and the reservation moves to `UNKNOWN_OUTCOME` with reconciliation evidence.

`actual_total_tokens` is never fabricated: if no attempt reports usage, token counters are released by the full reservation and `cost_source=UNKNOWN`.

---

## 8. Logical request and provider attempt identity (correction 4)

### `ai_requests` (one row per logical request)

| Column | Type | Nullable |
|---|---|---|
| `id` | bigint PK | no |
| `request_uuid` | `char(36)`, UNIQUE | no |
| `user_id` | FK → users, NULL ON DELETE | yes |
| `actor_key` | `string(64)` | no |
| `operation` | `string(80)` | no |
| `idempotency_hash` | `char(64)` | yes |
| `idempotency_key_version` | `tinyint unsigned` | yes |
| `state` | `string(24)` | no |
| `reservation_uuid` | `char(36)` | yes |
| `failure_code` | `string(40)` | yes |
| `result_ref` | `char(64)` | yes |
| `created_at`, `updated_at`, `settled_at` | timestamps | `settled_at` yes |

Indexes: `UNIQUE(actor_key, operation, idempotency_hash)`; `(state, created_at)`; `(user_id, created_at)`.

### `ai_provider_attempts` (one row per primary/fallback attempt)

| Column | Type | Nullable |
|---|---|---|
| `id` | bigint PK | no |
| `attempt_uuid` | `char(36)`, UNIQUE | no |
| `request_uuid` | `char(36)`, FK → `ai_requests` | no |
| `attempt_index` | `unsigned smallint` | no (0 = primary, 1 = fallback) |
| `provider`, `model` | `string(40)`, `string(120)` | model yes |
| `state` | `string(24)` | no (`PENDING`/`DISPATCHING`/`SUCCEEDED`/`FAILED`/`TIMED_OUT`/`UNKNOWN_OUTCOME`) |
| `started_at`, `finished_at` | timestamps | yes |
| `provider_request_id` | `string(191)` | yes |
| prompt/completion/total/cached tokens | `unsigned int` | yes |
| `actual_cost`, `estimated_cost` | `decimal(16,8)` | yes |
| `cost_source` | `string(20)` | yes |
| `currency` | `char(3)` | yes |
| `failure_category`, `response_digest` | `string(40)`, `char(64)` | yes |
| `usage_log_id` | FK → `ai_usage_logs` | yes |
| timestamps | — | no |

Unique: `(request_uuid, attempt_index)`. Indexes: `(provider_request_id)`, `(state, created_at)`.

### Recording rules

- Every attempted provider (primary, fallback, retries if ever enabled) gets an attempt row **before** the HTTP call, with `state=DISPATCHING` and `started_at`.
- Every attempt is closed with one of `SUCCEEDED`, `FAILED`, `TIMED_OUT`, `UNKNOWN_OUTCOME`, `finished_at`, token/cost/response metadata and failure category.
- `ai_usage_logs` gains `attempt_uuid` (UNIQUE, nullable for legacy rows) and `request_uuid` (indexed, **not unique**) — one log row per recorded attempt, so primary + fallback never collide.
- REV1's `UNIQUE(request_uuid)` on usage logs is explicitly removed.
- `provider_request_id` is stored on both reservation and attempt; legacy `id` from OpenRouter is the source.

---

## 9. Nullable-user idempotency (correction 5)

### Scope key

`actor_key` is always non-null and server-derived:

- Authenticated: `'u:' . $userId`.
- Anonymous: `'anon:' . $anonymousScope`, where `$anonymousScope` is derived from a server-held session/device identifier. If no trustworthy scope exists, store `'anon:global'` **and set `idempotency_hash = NULL`** so idempotency is disabled rather than globally colliding.

### Hash

`idempotency_hash = hash_hmac('sha256', actor_key . '|' . operation . '|' . key, config('app.key'))`. Raw keys never stored or logged. Key length is capped (`AiIdempotency::MAX_KEY_LENGTH = 500`) and empty keys rejected.

`idempotency_key_version` records which key produced the hash: `1` current, `0` previous. `RuntimeAppKeyServiceProvider` already exposes `app.previous_keys`; replay lookup checks current and previous versions during a defined rotation window. After the window, old hashes are no longer matched and must be handled as new requests (documented in the owner decision list).

### MariaDB/MySQL NULL semantics

MariaDB unique indexes permit multiple NULL values. Therefore:

- `UNIQUE(actor_key, operation, idempotency_hash)` enforces uniqueness only when a hash is present.
- Rows without a key (`idempotency_hash = NULL`) are intentionally allowed to repeat — correct behavior for non-idempotent requests.
- No `COALESCE`, sentinel string or fake hash is used to simulate uniqueness, which would create false collisions.
- Anonymous and authenticated requests never share a scope because `actor_key` differs.

---

## 10. Counter creation concurrency (correction 6)

**Problem:** `lockForUpdate()` cannot lock a row that does not exist; two concurrent transactions can both see "no counter" and both create it.

**Solution (ordered):**

1. Inside the transaction, atomically ensure each counter row exists with `insertOrIgnore()` (or `upsert()` with a no-op update) keyed by `UNIQUE(scope, scope_key, period, period_start)`. Duplicate-key results are expected and ignored.
2. Only then issue `SELECT ... WHERE ... FOR UPDATE` on the existing row.
3. Sort all counter keys lexicographically by `(scope, scope_key, period, period_start)` before any insert/lock so every process acquires locks in the same order.
4. Perform check-and-increment; commit. No provider dispatch inside this transaction.

**Retry policy:** bounded 3 attempts with 25/50/100 ms jitter, retrying only SQLSTATE `40001`/driver error `1213` (deadlock) and `1062` (duplicate key). Any other error fails closed. A failed reservation creates no dispatch and no partial counter update (transaction rollback).

**Database note:** this design relies on InnoDB row-level locking in MariaDB. It is not proven on SQLite; the MariaDB proof requires an approved isolated database (§16). No connection to port 3306 is made.

---

## 11. Idempotency replay (correction 7)

Before creating any reservation, look up `(actor_key, operation, idempotency_hash)` across current and previous key versions.

| Stored state | Response | Second dispatch? |
|---|---|---|
| `PENDING`, `RESERVED`, `DISPATCHING` | `409 Conflict` with `request_uuid`, `state`, `retry_after` | **No** |
| `SUCCEEDED`, `SETTLED` | `200 OK` with `request_uuid`, `result_ref` and replayed result envelope if present | No |
| `FAILED` | `422` with `request_uuid`, `failure_code`; caller must use a new key | No |
| `UNKNOWN_OUTCOME` | `409` with `request_uuid`, `state`, `reconciliation_state`; no dispatch, reconciliation path only | **No** |
| `RELEASED`, `EXPIRED`, `CANCELLED` | `409` with `request_uuid`, `state`; caller must use a new key | No |
| No row | create logical request + reservation normally | First dispatch |

**Result retrieval:** `GET /api/v1/ai/requests/{request_uuid}` (owner or owning user only) returns state, timestamps, provider/model of attempts, token/cost metadata and the decrypted result envelope if it exists and has not expired; otherwise `410 Gone` with status only.

`ai_request_results` stores an encrypted, bounded (≤64 KB) JSON envelope (`payload` cast `encrypted:array`, `expires_at`). It never contains credentials, prompts, CV text, cover letters or Gmail content — only the generated result and its metadata needed for replay. Retention is an owner decision (default proposal: 24 h).

**Concurrency:** the idempotency lookup and request creation occur in the same transaction as the reservation. The unique index is the final arbiter: a duplicate-key result triggers replay lookup instead of dispatch.

---

## 12. Usage-log and cost columns (extension of `ai_usage_logs`)

Add nullable columns: `request_uuid` (indexed), `attempt_uuid` (UNIQUE), `reservation_uuid` (indexed), `idempotency_hash`, `provider_request_id` (`string(191)`), `state`, `actual_cost` (`decimal(16,8)`), `cost_source`, `currency`, `failure_category`, `settled_at`, `usage_metadata` (JSON, non-sensitive token detail only).

All original columns, including `estimated_cost`, keep their current meaning. Missing actual cost stays `NULL` with `cost_source=UNKNOWN`; never zero. `currency` is filled only when the provider supplies it.

---

## 13. Data migration and backward compatibility

- All added columns are nullable; existing rows require no backfill. Legacy rows with `state=NULL` are interpreted as terminal (`SUCCEEDED`/`FAILED` from `success`).
- New tables start empty; historical usage is not imported (would double count).
- `ai_settings.api_keys` is not decrypted, read or rewritten.
- Existing dashboard queries remain valid; they can later read `actual_cost`/`cost_source` without breaking legacy rows.
- Policy flags remain default-off; DDL alone does not enable enforcement or live catalog access.

---

## 14. Transaction design (summary)

1. **Create + reserve:** one transaction — idempotency lookup, request insert, counter upsert → ordered lock → check/increment, reservation insert (`RESERVED`). Commit, then dispatch.
2. **Before dispatch:** transition `RESERVED → DISPATCHING`, set `dispatched_at`, create attempt row — all in one short transaction.
3. **Attempt close:** transition attempt to terminal state and record tokens/cost/response id.
4. **Settle:** one transaction — lock reservation, assert transition, insert usage log (unique `attempt_uuid`), write actual/estimated cost separately, adjust token counters by delta, set `settled_at`, transition to `SETTLED`.
5. **Release:** `RESERVED → RELEASED`, reverse request/token counters.
6. **Pre-dispatch expiry:** sweep `RESERVED` rows past `expires_at` → `EXPIRED`, reverse counters.
7. **Uncertain outcome:** `DISPATCHING`/`UNKNOWN_OUTCOME`, counters remain consumed, evidence written, explicit reconciliation to `SETTLED`.

---

## 15. Rollback and DDL safety (correction 8)

### DDL verification (do not assume metadata-only)

Before applying on any approved database:

1. On a **disposable** MariaDB instance only, read `SELECT VERSION();` and confirm InnoDB.
2. Test each `ALTER TABLE` with `ALGORITHM=INPLACE, LOCK=NONE` on a copy; if MariaDB rejects an operation (index adds may rebuild), record it and choose a maintenance window or a separately approved online-schema-change method.
3. Record engine version, algorithm result and duration in the migration evidence log.
4. **No connection to port 3306, protected runtimes, or any live database is part of this proposal.**

### Evidence preservation before rollback

- A rollback command must first export all rows in `ai_requests`, `ai_quota_reservations`, `ai_provider_attempts`, `ai_request_results`, `ai_quota_counters` and the new `ai_usage_logs` columns to approved storage, with a manifest and checksum.
- The rollback script refuses to proceed if the export manifest/checksum is absent.
- The export is retained per owner retention policy; it is never deleted by migration code.
- No destructive command, wildcard deletion, `git reset`, `git clean` or broad cleanup is used.

### Disposable-database migration/rollback test plan

1. Create an isolated disposable database in an approved environment (identity and path recorded).
2. Apply `up`, assert all tables/columns/constraints exist.
3. Seed legacy-shaped `ai_usage_logs` rows and a legacy `ai_settings` row.
4. Exercise constraint tests: duplicate `attempt_uuid`, duplicate `(actor_key, operation, idempotency_hash)`, multiple NULL hashes, duplicate counter key.
5. Verify transition invariants in a transactional test.
6. Apply `down`; assert original column set and all legacy rows intact, new tables dropped.
7. Repeat `up → down` twice; assert no orphaned indexes or counters.
8. Delete only the disposable database through the approved test harness — never a protected resource.

### Rollback risk

In-flight reservations at rollback time lose durable state; rollback requires a drain window verified through the existing runtime activity middleware. This remains a limitation, mitigated by the evidence export.

---

## 16. Storage impact and risks

Order of magnitude for 10,000 requests: `ai_requests` ~2 MB, reservations ~4 MB, attempts ~4 MB, results (24 h TTL) ~1–3 MB, counters negligible, log additions ~3 MB. Indexes add comparable overhead.

| Risk | Mitigation |
|---|---|
| Lock contention on global counters | Short transactions; per-user scopes where possible; ordered locking |
| Deadlocks | 3 bounded retries with jitter; fail closed after bound |
| Counter row missing | `insertOrIgnore`/`upsert` before locking |
| DDL rebuild on large table | Verify `ALGORITHM=INPLACE, LOCK=NONE`; maintenance window if unsupported |
| Anonymous idempotency collisions | `actor_key` scoping; NULL hash when no trustworthy scope |
| HMAC rotation | Versioned hashes; dual-read during agreed window |
| Uncertain provider outcome | No auto-release; reconciliation evidence; no duplicate dispatch |
| Rollback evidence loss | Mandatory export manifest before rollback |

Alternatives rejected: Redis counters (no approved dependency), `GET_LOCK()` (connection-scoped), counting logs under lock (cannot lock aggregates), JSON counters in `ai_settings` (unsafe).

---

## 17. Approval request

This is a design revision only. No migration was created or executed, no database was contacted, no protected resource touched, no `.env`/secret/config changed, no package installed, no Git operation performed.

**Ready for owner approval as a design.** Execution remains conditional on: (a) owner approval, (b) the DDL verification in §15 on an approved disposable MariaDB, and (c) owner decisions on anonymous scope source, result-envelope retention and HMAC rotation window.

**Status:** `BLOCKED — AWAITING OWNER APPROVAL`
