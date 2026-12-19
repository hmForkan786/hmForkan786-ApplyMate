# ApplyMate Priority 3.2 — Migration Review Response

**Date:** 2026-12-05
**Scope:** Response to the mandatory review findings on `ApplyMate-Priority-3.2-Database-Migration-Proposal.md`.
**Revised proposal:** `ApplyMate-Priority-3.2-Database-Migration-Proposal-REV2.md`
**Mode:** Documentation only. No implementation, migration, database connection or configuration change.

---

## 1. Finding-to-correction map

| # | Review finding | Correction in REV2 | Evidence / section |
|---|---|---|---|
| 1 | Missing reservation metadata (timestamps, provider/model, dispatch state/time, provider request id, reconciliation evidence) | Added `created_at`/`updated_at`, `provider`, `model`, `fallback_provider`, `fallback_model`, `state`, `dispatched_at`, `provider_request_id`, `provider_response_digest`, `reconciliation_state`, `reconciliation_reason`, `reconciliation_attempts`, `last_reconciled_at`, `log_insert_failed_at`, `usage_snapshot_json`, `settled_at` to `ai_quota_reservations`; documented the log-insert-failure evidence path | REV2 §5 |
| 2 | Redesign reservation lifecycle; never expire/release after dispatch may have occurred; separate safe pre-dispatch expiry from uncertain outcomes; document every transition | States split into pre-dispatch (`RESERVED`) and post-dispatch (`DISPATCHING`, `SUCCEEDED`, `UNKNOWN_OUTCOME`); expiry sweep restricted to `RESERVED`; release legal only from `RESERVED`; exhaustive transition matrix and hard invariants; `AiRequestState` update requirement recorded | REV2 §6 |
| 3 | Complete token quota accounting; separate request/token units; define reservation amount, settlement adjustment and day/month consistency | Request units = 1 per logical request; token reservation = estimated input + `maxCompletionTokens ?? maxTokens`; 8 counter rows (global/user × day/month × requests/tokens) checked atomically; settlement applies `reserved - actual` delta to token counters; day/month updated in one transaction; no fabricated usage | REV2 §7 |
| 4 | Separate logical request and provider attempt identities; support primary/fallback without unique conflicts; define attempt recording | New `ai_requests` (unique `request_uuid`) and `ai_provider_attempts` (unique `attempt_uuid`, unique `(request_uuid, attempt_index)`); one attempt row before each dispatch; `ai_usage_logs.attempt_uuid` UNIQUE and `request_uuid` non-unique; REV1's erroneous `UNIQUE(request_uuid)` removed | REV2 §8, §12 |
| 5 | Fix nullable-user idempotency; anonymous handling; MariaDB NULL semantics; HMAC secret and rotation | Non-null `actor_key` (`u:{id}` or `anon:{scope}`); `idempotency_hash` nullable with standard unique index (multiple NULLs allowed, no sentinel); trusted anonymous scope required or hash set NULL; HMAC-SHA256 with `config('app.key')`; `idempotency_key_version` with dual-read using `app.previous_keys`; raw keys never stored | REV2 §9 |
| 6 | Fix counter creation concurrency; no `lockForUpdate()` on missing row; safe insert/upsert then lock; deterministic ordering; bounded retries | `insertOrIgnore()`/`upsert()` to create counter rows before `FOR UPDATE`; lexicographic ordering by `(scope, scope_key, period, period_start)`; 3 bounded retries for 40001/1213/1062 with jitter; fail closed; no dispatch before commit | REV2 §10 |
| 7 | Define idempotency replay; same key never triggers second dispatch; responses for in-progress/completed/failed/uncertain; retrieve original result | Lookup before reservation; state-specific responses (409/200/422/409/409); unique index as final arbiter; encrypted bounded `ai_request_results` envelope with `result_ref`; `GET /api/v1/ai/requests/{uuid}` retrieval with owner/owner-user authorization | REV2 §11 |
| 8 | Strengthen rollback and DDL safety; preserve evidence; verify MariaDB DDL; disposable-database up/down test; no port 3306 | DDL verification on disposable instance (version, InnoDB, `ALGORITHM=INPLACE, LOCK=NONE`, record results); mandatory pre-rollback export with manifest/checksum and refusal to roll back without it; 8-step disposable up/down test plan; explicit statement that port 3306 and protected runtimes are excluded | REV2 §15 |

---

## 2. Additional corrections made beyond the review findings

- Removed REV1's `UNIQUE(request_uuid)` on `ai_usage_logs`, which would have made primary + fallback attempts impossible to record. Uniqueness now lives on `attempt_uuid`.
- Added explicit `result_ref`/encrypted result envelope so replay can return an original result without storing prompts or personal data.
- Added `idempotency_key_version` to make the existing `app.previous_keys` mechanism usable rather than leaving rotation undefined.
- Defined anonymous idempotency as disabled (NULL hash) when no trustworthy server-side scope exists, avoiding false global collisions.
- Clarified that token settlement sums all attempts that may have been billed, including failed attempts with reported usage.

---

## 3. Unresolved limitations

1. **MariaDB DDL support is not verified.** No approved database was contacted. `ALGORITHM=INPLACE, LOCK=NONE` success and table-rebuild behavior must be measured on a disposable MariaDB instance before execution.
2. **MariaDB concurrency guarantee is not yet demonstrated.** The row-lock design is specified, but the concurrent test suite requires an approved isolated MariaDB engine; SQLite is insufficient.
3. **Anonymous scope source is an owner decision.** `anon:{scope}` requires a server-held session/device identifier; if none is approved, anonymous idempotency is disabled by design.
4. **Result-envelope retention is an owner decision.** Proposed default 24 h with ≤64 KB encrypted payload; not applied.
5. **HMAC rotation window is an owner decision.** Dual-read via current and previous application keys is designed; the window duration is not set.
6. **Estimated-cost estimator remains undefined.** `estimated_cost` stays separate and unpopulated; no pricing estimate was invented.
7. **In-flight reservations at rollback time remain a limitation**, mitigated by mandatory evidence export and a drain window.
8. **No AI queue job exists yet**, so worker-restart and retry-safety behavior for AI is designed but not exercised.
9. **No migration file was created or executed**, and no database was modified — by design and by the safety restrictions.

---

## 4. Readiness statement

The revised proposal is **technically complete for owner review** and addresses every mandatory finding with a concrete schema, transaction, lifecycle, replay and rollback design. It preserves the existing architecture and all prior reports.

**Ready for owner approval:** `YES — as a design`.

**Ready for execution:** `NO`. Execution requires owner approval, DDL verification on an approved disposable MariaDB instance, and decisions on anonymous scope, result retention and HMAC rotation window.

**Status after this task:** `BLOCKED — AWAITING OWNER APPROVAL`. No implementation was performed.
