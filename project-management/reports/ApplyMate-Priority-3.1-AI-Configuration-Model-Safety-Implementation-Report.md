# ApplyMate Priority 3.1 — AI Configuration & Model Safety Implementation Report

**Date:** 2026-12-05
**Mode:** Controlled production-quality implementation within owner-approved boundaries.
**Final verdict:** `PARTIAL`

---

## 1. Executive summary

Priority 3.1 was implemented against the existing architecture without rebuilding or replacing the provider contract, adapters, factory, fallback orchestration, typed errors, usage logging, encrypted key storage or AI settings page.

Delivered and tested:

- A read-only, non-inference OpenRouter model catalog client and normalization service with config-gated live access, TTL caching, stale-metadata handling and explicit refresh.
- A single authoritative backend eligibility decision (`ALLOWED` / `BLOCKED_*`) wired into AI dispatch and settings updates.
- A provider capability registry plus parameter normalizer; OpenRouter now uses `max_completion_tokens`, and JSON Schema requests set `response_format.json_schema` with `provider.require_parameters`. Legacy `jsonMode` and mock/Ollama paths remain compatible.
- Read-based quota checks (global/user daily + monthly, per-request token caps) over the existing `ai_usage_logs` table.
- Owner dashboard fields for provider/model status, pricing/availability, last catalog refresh, usage today/month, blocked count, estimated cost and last error.
- 24 new automated tests using mocked HTTP and synthetic credentials; full backend suite `419 tests / 2465 assertions` PASS; frontend `vue-tsc -b && vite build` PASS; production bundle secret-pattern scan = 0 hits.

Not delivered (approval gates): live catalog requests, live inference, database migrations, persistent actual-cost accounting, atomic quota reservation, and deployment to the Owner Runtime. The policy master gate defaults to **off**, so existing AI behavior and the existing OpenRouter key are unchanged until the owner approves live verification.

**The OpenRouter key was not read, printed, copied, rotated, moved or modified.** No `.env`, encryption key, protected runtime, database port, queue worker or live server was touched. No Git staging/commit/push occurred.

---

## 2. Source architecture reviewed (source-first mapping)

| Requirement | Existing implementation (verified source) | Required change | Status |
|---|---|---|---|
| Encrypted key storage | `AiSetting::casts()` `api_keys => encrypted:array`; `apiKeyFor()`, `maskedApiKey()` | None — preserved | Implemented |
| Provider contract | `Contracts/AiProvider.php` (`configure`, `chat`, `testConnection`) | Kept unchanged; capabilities added in a separate registry | Implemented |
| Adapters | `OpenRouterProvider`, `OpenAiProvider`, `OllamaProvider`, `MockProvider` | Extended payload construction + cost/id parsing, backward compatible | Implemented |
| Factory | `AiProviderFactory::make/fromSettings/supportedProviders` | Unchanged | Implemented |
| Fallback | `AiService::chat()` primary + one eligible fallback | Added pre-dispatch eligibility decision | Implemented |
| Usage tracking | `AiUsageLog`, `AiService::logAttempt()` | Read-based quota + `policy_block` rows; no schema change | Partial |
| Settings controller | `AiController::providers/settings/updateSettings/test/usage` | Added `models()`, status fields, model gate on update | Implemented |
| Validation | `updateSettings()` `active_model => string|max:120` | Added backend eligibility validation (gated) | Implemented |
| Routes | `routes/api.php` `/api/v1/ai/*` with `permission:*` middleware | Added `/ai/models` (read, `ai.settings.view`) | Implemented |
| Tables | `2026_11_16_400001_create_ai_tables.php` (`ai_settings`, `ai_usage_logs`), `2026_12_04_000001_add_fallback_provider...` | No migration created — see §15 | Blocked |
| Permissions/policies | Existing `ai.settings.view`, `ai.usage.view`, `ai.settings.update`, `ai.providers.manage` | Reused; no second permission system | Implemented |
| Config/cache | `config/ai.php`, runtime DB + app-key providers, no config cache | Added `config/ai_safety.php`; `AiSetting::configurationVersion()` | Implemented |
| Frontend | `AiSettings.vue`, Axios same-origin `services/api.ts` | Extended with status/catalog/usage panels; no keys | Implemented |

**Difference from research report:** the runtime-specific `RuntimeDatabaseConfigServiceProvider` and `RuntimeAppKeyServiceProvider` explicitly fail closed when a compiled config cache exists. This confirms that AI settings must stay database-backed and `config:cache` must not be used for them. No cache-clearing command was run.

---

## 3. OpenRouter API key status

**`PRESENT` — preserved unchanged.**

Evidence without disclosure:
- Key remains in encrypted `AiSetting.api_keys` (`AiSetting::casts()`, `apiKeyFor()`).
- `AiController::providers()`/`settings()` return `maskedApiKey()` only; new endpoints return no key material.
- `AiSafetyServiceProvider` resolves the key only to build an authenticated catalog client; it is never serialized into a response or log.
- Automated assertions: `AiTest::test_secret_not_in_usage_or_errors`, `AiSafetyApiTest::test_admin_reads_model_status_without_any_secret`, `AiSafetyApiTest::test_models_endpoint_does_not_expose_a_key` — PASS.
- Production bundle scan for `sk-or-v1`, `sk-proj-`, `AI_OPENROUTER_KEY`: 0 hits.

Laravel encryption depends on the protected application key (`RuntimeAppKeyServiceProvider`). Rotating that key would make existing encrypted records unrecoverable; it was not changed.

---

## 4. Current active provider and model

- Primary provider: `openrouter` (`AiSetting::current()`, `config('ai.default_provider')`).
- Fallback: `ollama` (`AiSetting::fallbackProvider()`).
- Active model in the live owner runtime (read-only from earlier research): `baidu/ernie-5.5-flash-preview:free` — **UNVERIFIED** here; no catalog or inference call was made.
- Live enforcement default: `ai_safety.policy.enforce = false`; live catalog default: `ai_safety.catalog.live_enabled = false`. Therefore production behavior is unchanged.

---

## 5. Model catalog implementation

**Status: Implemented and tested; live access blocked by owner approval.**

| Component | File / class / method | Evidence |
|---|---|---|
| HTTP client | `ModelCatalogClient::models()`, `model()`, `endpoints()`, `get()` | `ModelCatalogSafetyTest::test_catalog_response_is_normalized_and_classified`, `test_live_disabled_never_calls_catalog` |
| Normalization | `ModelMetadata::fromArray()`, `numericPrice()`, `toArray()` | Availability/free/paid/unknown/deprecated assertions in same test |
| Service/cache | `ModelCatalogService::models()`, `forModel()`, `refresh()`, `lastRefresh()`, `isStale()` | `test_stale_metadata_can_never_authorize_a_model` |
| Wiring | `AiSafetyServiceProvider::register()` singleton bindings | All catalog tests resolve via container |
| Typed errors | `ModelCatalogException::unavailable/invalidResponse/liveAccessDisabled` | Exercised via fake 503/catalog-disabled paths |

Design facts:
- Uses Laravel `Http` with explicit `timeout` (20s) and `connect_timeout` (10s) from `config/ai_safety.php`.
- Only catalog endpoints are used (`/models`, `/model/{id}`, `/models/{id}/endpoints`); no inference endpoint is ever called by this layer.
- `live_enabled=false` short-circuits before any HTTP request (`Http::assertNothingSent()` PASS).
- Pricing is derived only from `pricing.prompt`/`pricing.completion`; the `:free` suffix is never treated as proof of free pricing. Dynamic-router sentinel `-1` maps to `UNKNOWN`.
- Stale metadata can be displayed but never authorizes inference: a stale free model returns `BLOCKED_UNKNOWN_PRICING` under enforcement.

---

## 6. Model pricing validation

**Status: Implemented and tested; live verification pending.**

- Classifications: `FREE`, `PAID`, `UNKNOWN` (`ModelMetadata`). Both prompt and completion prices must be numeric; `0/0` = FREE, positive prompt = PAID, anything else = UNKNOWN.
- Availability: `AVAILABLE`, `UNAVAILABLE`, `DEPRECATED`, `UNKNOWN`, derived from catalog entry presence, endpoint list and `expiration_date` — never from the model name.
- `ModelEligibilityService::decide()` produces one authoritative decision: `ALLOWED`, `BLOCKED_PAID_MODEL`, `BLOCKED_UNKNOWN_PRICING`, `BLOCKED_UNAVAILABLE_MODEL`, `BLOCKED_UNSUPPORTED_CAPABILITY`, `BLOCKED_PROVIDER_DISABLED`, `BLOCKED_USAGE_LIMIT`.
- Test: `ModelCatalogSafetyTest::test_free_model_allowed_paid_and_unknown_blocked_when_enforced` — PASS.
- The master gate `ai_safety.policy.enforce` defaults false; policy is implemented but dormant until live catalog approval.

---

## 7. Free/Paid safety enforcement

**Status: Implemented (gated) and tested.**

- Enforced in two places: `AiService::chat()` before any provider call, and `AiController::updateSettings()` before saving an eligible model.
- Blocked attempts are recorded as `ai_usage_logs` rows with `operation = policy_block` and `success = false`, giving the owner a blocked-count metric without a new table.
- `AiModelPolicyException` is rendered as JSON 422 with a fixed `decision` identifier (`bootstrap/app.php`); reasons are fixed codes, never secrets.
- Paid models cannot be enabled: `allow_paid_models` is hardcoded `false` in `config/ai_safety.php` and not overridable by any UI or endpoint.
- No free→paid fallback exists: fallback is only `ollama` (local) and eligibility for non-OpenRouter providers never consults pricing.
- Test: `AiSafetyApiTest::test_blocked_model_cannot_be_saved_when_enforcement_is_active` — PASS.

---

## 8. Provider parameter compatibility

**Status: Implemented and tested (mocked); not live-verified.**

- `ProviderCapabilityRegistry` declares adapter-level capabilities; `AiParameterNormalizer::normalize()` validates required capabilities and builds provider-specific parameters.
- OpenRouter now sends `max_completion_tokens` instead of deprecated `max_tokens` (`ModelCatalogSafetyTest` / `AiParameterCompatibilityTest::test_openrouter_uses_max_completion_tokens`).
- JSON Schema mode emits `response_format: {type: json_schema, json_schema: {name, strict: true, schema}}` plus `provider: {require_parameters: true}` only for OpenRouter (`test_json_schema_sets_require_parameters_for_openrouter`, `test_openrouter_adapter_sends_documented_parameters`).
- Unsupported **required** capabilities are rejected before any HTTP call (`test_unsupported_required_capability_is_rejected`); optional unsupported parameters are dropped with an explicit log warning, never silently.
- Legacy `jsonMode: true` still maps to `response_format: json_object` (`test_legacy_json_mode_still_works`); mock and Ollama paths remain compatible (`test_local_adapter_uses_num_predict_and_never_downloads`).
- No provider interface method was added or removed.

---

## 9. Usage tracking changes

**Status: Partial — used fields unchanged; new accounting fields blocked.**

- `AiResponse` now carries `actualCost`, `responseId`, `finishReason` and `AiUsage.cachedTokens`; OpenRouter/OpenAI adapters populate them from the response.
- `AiService::logAttempt()` still writes `estimated_cost` only, and logs a structured provider-cost *observability* event (provider/operation/model/response id, no cost value persisted) when `usage.cost` is present.
- Existing recorded fields: user ID, provider, model, operation, input/output/total tokens, estimated cost, duration, success, error message, timestamp.
- Missing (schema-blocked): request ID, provider-reported actual cost, cost details, cached tokens, finish reason, idempotency key.
- Test: `AiQuotaSafetyTest::test_actual_and_estimated_cost_remain_distinct` — PASS.

---

## 10. Cost and quota implementation

**Status: Partial — read-based checks implemented; atomic reservation blocked.**

- `AiQuotaService::check()` enforces global daily/monthly request limits, per-user daily/monthly limits and per-request input/output token caps, using `ai_usage_logs` counts and `config/ai_safety.php` values.
- `Cache::lock('ai-quota-check', 5)` serializes checks within one app instance; `policy_block` rows are excluded so blocked attempts cannot accelerate the limit.
- Tests: `test_enforcement_disabled_allows_everything`, `test_per_request_token_limits_are_enforced`, `test_daily_limit_is_enforced_and_policy_blocks_are_not_counted`, `test_user_daily_limit_is_enforced` — PASS.
- **Not implemented:** true atomic reserve → settle/release with expiration, duplicate-request prevention, concurrent-request caps, provider/model-level spend caps, monetary budget. These require schema changes (§15) and owner approval.
- **Never count an unknown charge as zero:** actual cost remains `null` when the provider omits it; no fallback value of `0` is written anywhere in accounting.

---

## 11. Configuration security

**Status: Implemented.**

- `config/ai_safety.php` holds gating flags and numeric limits only; no secret value was added to any file or `.env`.
- `AiSafetyServiceProvider` binds the catalog client lazily, so no DB or key access occurs at boot.
- `AiSetting::configurationVersion()` exposes an `updated_at`-based revision token for future queue workers; `AiSafetyApiTest` asserts it is present in settings output.
- No `config:cache`, `config:clear`, `cache:clear`, environment change or runtime restart was executed.
- Existing runtime providers fail closed if a compiled config cache is present; this remains untouched.

---

## 12. Owner dashboard changes

**Status: Implemented and tested (not live-verified).**

- `AiController::models()` → `GET /api/v1/ai/models` (`ai.settings.view`), with `search` and `refresh` parameters; returns model id, availability, pricing, context, capabilities, checked-at, selected flag, decision and blocked reason. Live gate state and last refresh are included.
- `AiController::settings()` now returns `model_status`, `safety`, `usage_summary` and `configuration_version`; `usage()` includes today/month counts, blocked count, token sums, estimated cost and last error.
- `frontend/src/pages/AiSettings.vue` adds a read-only **Model safety** panel, a searchable **Available models** list with blocked reasons and a **Select** button (disabled unless `decision === ALLOWED`), plus extended usage metrics.
- Frontend checks are informational only; the save endpoint re-validates via the backend gate.
- No API key value is displayed anywhere beyond the pre-existing masked key.
- Tests: `AiSafetyApiTest::test_models_endpoint_requires_admin`, `test_admin_reads_model_status_without_any_secret`, `test_models_endpoint_does_not_expose_a_key` — PASS.

---

## 13. Fallback behavior

**Status: Implemented (gated) and tested.**

| Failure | Behavior |
|---|---|
| OpenRouter connection failure / rate limit / timeout | Eligible for local fallback; existing `AiService` chain preserved |
| OpenRouter 401 / 403 / 404 / 422 / config | Fail immediately, no fallback |
| Free model unavailable / paid / unknown pricing / deprecated | `BLOCKED_*`, no request, no fallback |
| Spending/usage limit | `BLOCKED_USAGE_LIMIT`, no fallback |
| Local AI unavailable | Existing `testConnection()` health check blocks the fallback attempt and returns a clear typed failure |
| OpenAI not explicitly enabled | `BLOCKED_PROVIDER_DISABLED` when enforcement is active |
| Any fallback | Model name never inherited from primary; local models validated by Ollama's own installed-model check, never downloaded |

`ModelCatalogSafetyTest::test_local_fallback_is_not_blocked_by_openrouter_catalog` — PASS. Existing fallback regressions (`AiProviderIntegrationTest`) — PASS.

---

## 14. Database schema assessment

Existing tables are sufficient for configuration, masked key storage, basic usage logs and read-based quotas. They are **not** sufficient for:

- Persisted provider-reported actual cost and cost details.
- Request ID, cached tokens, finish reason, idempotency key.
- Atomic quota reservation / reservation expiration.
- Configuration revision history and model metadata cache (currently a TTL cache, not a table — intentional to avoid unnecessary schema).

No table can safely be replaced by an arbitrary JSON field for accounting data; this was not attempted.

---

## 15. Migrations proposed or blocked

**Status: BLOCKED — no migration created or run.**

Proposed (for owner approval, not applied):

1. Extend `ai_usage_logs` with `request_id` (string, nullable), `actual_cost` (decimal, nullable), `cost_details` (JSON, nullable), `cached_tokens` (int, nullable), `finish_reason` (string, nullable), `idempotency_key` (string, nullable, indexed).
   - Why: actual and estimated cost must remain separate; idempotency prevents duplicate paid requests.
   - Rollback: `down()` drops only the added columns; existing rows keep `estimated_cost` semantics.
2. New `ai_quota_reservations` table (user_id, operation, idempotency_key unique, reserved_tokens, status, expires_at, timestamps) for atomic reserve/settle/release.
   - Why: read-then-count cannot prevent concurrent requests from exceeding a limit.
   - Rollback: drop table only.
3. Optional `ai_settings.settings_version` integer for optimistic locking of concurrent owner edits.
   - Why: last-write-wins settings updates can lose a concurrent change.

None of these were created. No database connection to port 3306 was made.

---

## 16. Automated test results

New tests (all use `Http::fake()` and synthetic keys; no live API call):

| Test file | Cases | Result |
|---|---|---|
| `ModelCatalogSafetyTest` | 9 | PASS |
| `AiParameterCompatibilityTest` | 6 | PASS |
| `AiQuotaSafetyTest` | 5 | PASS |
| `AiSafetyApiTest` | 5 | PASS |

Focused run: **24 tests, 72 assertions, PASS** (final full-suite count below).

---

## 17. Regression test results

- Focused AI regression (`AiTest`, `AiProviderIntegrationTest`, `AiProviderFailureTest`, `AiWorkflowContentTest`): PASS.
- **Complete backend suite: `419 tests, 2465 assertions — OK`** (PHPUnit 11.5.57, PHP 8.4.24, SQLite in-memory from `phpunit.xml`).
- Frontend production build (`npm run build` → `vue-tsc -b && vite build`): PASS, 188 modules transformed, no type errors.
- Production bundle secret-pattern scan: 0 hits.
- PHP `php -l` on all 27 changed/new PHP files: no errors.

Note: the build regenerated `backend/public/build/*` assets locally. They were **not** deployed to any protected runtime.

---

## 18. Live acceptance limitations

No live OpenRouter catalog request, inference request, or credit usage occurred. Owner approval is required for each of:

1. Live catalog request (enable `ai_safety.catalog.live_enabled`).
2. Live inference with the existing key.
3. Verification that `baidu/ernie-5.5-flash-preview:free` is listed, free, available and supports the required parameters/structured output.
4. Paid-model enablement (not recommended for MVP).
5. Running migrations.
6. Deploying to the Owner Runtime (`37c32b63fcab9f08`) or any other protected runtime.

Prepared checklist (not executed): existing key usable → catalog metadata valid → active free model available → real inference succeeds → response normalization works → tokens recorded → actual cost recorded **after migration** → no key exposure → paid-model protection works → local fallback works where configured.

---

## 19. Security review

- **Key:** unchanged, encrypted, backend-only, masked; no secret in responses, logs, reports, bundles or Git operations.
- **Database backups:** encrypted key records remain protected; no dump/backup was created.
- **Authorization:** new `/ai/models` uses the existing `ai.settings.view` permission; ordinary users cannot read settings, budgets or global usage.
- **Fail closed:** unknown pricing, stale metadata, unavailable/deprecated/paid models and usage-limit breaches all block before inference.
- **Prompt/exception redaction:** policy exceptions carry fixed decision codes; no response body, credential or personal data is included. Structured logs avoid costs/prompts; cost observability log contains identifiers only.
- **Untrusted input:** job descriptions/CV text remain untrusted; this phase did not add prompt-injection guards (tracked as a separate P3 capability item).
- **Protected resources:** no runtime identity, DB, port, encryption key, XAMPP/8000 service, protected folder, user account, GPU model or package was touched.

---

## 20. Remaining blockers

1. Owner approval for live catalog access and live inference.
2. Owner approval for the schema changes in §15 (actual cost + atomic reservations).
3. `baidu/ernie-5.5-flash-preview:free` remains `UNVERIFIED` (availability, pricing, parameters, structured output).
4. Frontend has no unit-test framework; verification is build-only plus API tests.
5. Prompt-injection defences and AI queue jobs remain out of scope for P3.1.
6. No deployment to the Owner Runtime was performed.

---

## 21. Next implementation steps

1. Owner approves live catalog access → enable `ai_safety.catalog.live_enabled`, verify the configured model, then enable `ai_safety.policy.enforce`.
2. Owner approves §15 migrations → add actual-cost/idempotency columns and quota-reservation table; then replace read-based quota with atomic reserve/settle/release.
3. Run one minimal live inference with the existing key under supervision; confirm response IDs, token and cost metadata, and no key exposure.
4. Verify local fallback with an actually installed model (no download authorized here).
5. Add prompt-injection guards and queued AI jobs in the later Priority 3 phases.

---

## P3.1 task breakdown, dependencies and complexity

| # | Task | Files | Complexity | Depends on |
|---|---|---|---|---|
| 1 | Catalog client + normalization + cache | `ModelCatalog/*`, `config/ai_safety.php`, provider | Medium | — |
| 2 | Eligibility decisions + dispatch/settings gates | `ModelEligibilityService`, `AiService`, `AiController`, `bootstrap/app.php` | Medium | 1 |
| 3 | Capability registry + parameter normalizer + adapter updates | `ProviderCapability*`, `AiParameterNormalizer`, DTOs, 3 adapters | Medium | — |
| 4 | Read-based quota checks + policy-block logging | `AiQuotaService`, `AiService` | Low–Medium | 2 |
| 5 | Owner dashboard endpoints + Vue panels | `AiController`, `routes/api.php`, `AiSettings.vue` | Low–Medium | 1, 2, 4 |
| 6 | Tests (24 cases) + regression + build | 4 new test files | Medium | 1–5 |
| 7 | Live verification | config flags only after approval | Low (blocked) | Owner approval |
| 8 | Migrations + atomic reservations | §15 | High (blocked) | Owner approval |

---

## Security acceptance criteria

- Key unchanged/encrypted/masked/no exposure — **met** (tested).
- Unauthorized settings/model access denied — **met** (tested).
- Paid models disabled, no silent free→paid fallback — **met in code** (gated; live verification pending).
- Unknown pricing fails closed — **met in code** (tested with fake catalog).
- Stale metadata cannot authorize inference — **met** (tested).

## Cost-control acceptance criteria

- Per-request token limits — **met** (tested).
- Global/user daily and monthly limits — **met (read-based)** (tested).
- Actual vs estimated cost separation — **met in DTO/response**, **not persisted** (migration blocked).
- Atomic/concurrency-safe reservation — **not implemented** (migration blocked).
- Monetary budget — **not implemented** (paid usage disabled by policy).

## Configuration acceptance criteria

- Database-backed settings preserved, no `.env`/key/cache changes — **met**.
- Configuration version exposed for worker freshness — **met**.
- Live catalog and enforcement gated off by default — **met**.
- Model changes visible to owner and revalidated by backend — **met**.

## Items requiring explicit owner approval

Live catalog access · live inference · paid-model enablement · migrations in §15 · Owner Runtime deployment · any queue-worker restart · any application-key rotation (not recommended).

---

## Appendix A — Official documentation references

All accessed **2026-12-05** (from the preceding research phase; no new live fetch in this implementation):

- https://openrouter.ai/docs
- https://openrouter.ai/docs/api-reference/overview
- https://openrouter.ai/docs/api-reference/chat-completion
- https://openrouter.ai/docs/api-reference/models
- https://openrouter.ai/docs/guides/routing/model-variants/overview.md
- https://openrouter.ai/docs/guides/routing/model-variants/free.md
- https://openrouter.ai/docs/api_reference/limits.md
- https://openrouter.ai/docs/guides/features/structured-outputs
- https://openrouter.ai/models

## Appendix B — Evidence labels

- **Implemented and tested** — automated test PASS, mocked HTTP, no live calls.
- **Implemented but not live-verified** — code and mocked tests exist; no live request made.
- **Blocked by owner approval** — live catalog/inference, migrations, deployment.
- **Not implemented** — atomic reservation, monetary budgets, prompt-injection guards, AI queue jobs in this phase.
- **Unverified** — configured model availability/capabilities and key value/credit balance.

**Final verdict:** `PARTIAL`
