# ApplyMate Priority 3.1 — AI Configuration & Model Safety Research

**Date:** 2026-12-05
**Mode:** Read-only research. No implementation, configuration change, live API request, deployment, migration or key modification.
**Final verdict:** `READY WITH BLOCKERS`

---

## 1. Executive summary

ApplyMate's AI configuration is database-backed and encrypted; the OpenRouter key is `PRESENT` and must remain unchanged. The existing provider abstraction is serviceable, but model safety and cost protection are essentially absent: the active model is stored as an unvalidated free-form string, no model metadata or pricing is cached, no cost is recorded from OpenRouter's `usage.cost`, and no spending/quota enforcement exists.

Official OpenRouter documentation confirms that `:free` is a catalog variant with its own endpoints/pricing, that free-model fallback arrays can lead to paid charges, that model metadata and pricing are available through non-inference model-listing endpoints, and that `/api/v1/key` exposes budgets and remaining credits. The currently configured model `baidu/ernie-5.5-flash-preview:free` is **UNVERIFIED** from official documentation in this phase (no inference or live model API call was made; the models page was not queried for that exact ID).

Existing schema can support core configuration; cost/quota enforcement requires new tables or columns. Safe MVP policy: free models only when explicitly allowed and currently listed; unknown pricing fails closed; paid models require explicit owner authorization; fallback never converts free to paid.

Note: the requested `ApplyMate-User-Management-Live-Deployment-Report.md` does not exist. Live deployment evidence is recorded in `ApplyMate-User-Management-Module-Report.md` §11, which was read instead.

---

## 2. Existing AI configuration architecture

| Component | Exact source | Verified behavior | Status | Risk | Recommendation |
|---|---|---|---|---|---|
| Settings model | `backend/app/Models/AiSetting.php` — `$fillable`, `casts()`, `current()`, `fallbackProvider()`, `apiKeyFor()`, `baseUrlFor()`, `maskedApiKey()` | Encrypted `api_keys`, plain `base_urls`, singleton row id=1, provider defaults from config | Implemented | Medium — no model validation, no config version | Add validation/versioning without replacing model |
| Config | `backend/config/ai.php` | `default_provider=openrouter`, `default_fallback_provider=ollama`, `timeout=60`, `connect_timeout=10`, per-provider model/base URL | Implemented | Low | Keep as source defaults |
| Provider contract | `backend/app/Services/Ai/Contracts/AiProvider.php` | `configure`, `chat`, `testConnection` | Implemented | Medium — no capability metadata | Extend with capability declarations |
| Adapters | `backend/app/Services/Ai/Providers/{OpenRouterProvider,OpenAiProvider,OllamaProvider,MockProvider}.php` | Real HTTP paths, normalized errors | Implemented | Medium — parameter gaps | Normalize parameters in place |
| Factory | `backend/app/Services/Ai/AiProviderFactory.php::make()/fromSettings()/supportedProviders()` | Resolves providers, injects encrypted key from settings, rejects unknown providers | Implemented | Low | Keep; add capability lookup |
| Orchestration | `backend/app/Services/Ai/AiService.php::chat()` | Primary + configured fallback, one attempt each, eligibility rules, `AiUsageLog` per attempt | Implemented | High — no cost/quota checks | Add preflight quota reservation |
| Controller | `backend/app/Http/Controllers/Api/V1/AiController.php::providers()/settings()/updateSettings()/test()/usage()` | Admin-only routes return masked key, settings, logs | Implemented | Medium — no key deletion, no model validation | Extend validation and status output |
| Routes | `backend/routes/api.php` `/api/v1/ai/*` | Permission middleware `ai.settings.view`, `ai.usage.view`, `ai.settings.update`, `ai.providers.manage` | Implemented | Low | Reuse |
| Usage table | `backend/database/migrations/2026_11_16_400001_create_ai_tables.php` | `ai_usage_logs`: user, provider, model, tokens, `estimated_cost`, success, duration, error | Partial | High — no request id/cost details | Extend as needed |
| Frontend | `frontend/src/pages/AiSettings.vue` | Provider/model/key/fallback/temp/max tokens, test, usage summary | Implemented | Medium — no model availability/pricing display | Add status fields |

---

## 3. OpenRouter API key status

**`PRESENT`**

Evidence without disclosure:
- Live runtime secure endpoint (previous phase, masked only) reported `openrouter.configured=true`, masked key present, active.
- Source: `AiSetting::apiKeyFor()`, `AiController::providers()` exposes only `maskedApiKey()`.
- `backend/.env` contains no OpenRouter key variable; `config/ai.php` has no key value.
- No config cache present in repo or live runtime; no frontend bundle key pattern; `.env` untracked and ignored.

The key value, expiry and credit balance were not inspected. The key must not be rotated, copied or exposed in P3.1.

---

## 4. Current active provider and model

- Active provider: `openrouter` (`AiSetting.active_provider`, config default).
- Fallback provider: `ollama` (`AiSetting.fallbackProvider()`).
- Active model: `baidu/ernie-5.5-flash-preview:free` (live settings, read-only).
- Model field validation: `active_model` only `string|max:120` in `AiController::updateSettings()` — no format, availability or capability validation.
- Model ID format: `:free` suffix suggests an OpenRouter catalog variant, but availability is **UNVERIFIED** in this phase.

---

## 5. Official OpenRouter model research

Access date: **2026-12-05** for all URLs in this section.

- Model IDs include routable `id` and permanent `canonical_slug`; rolling aliases use `~`; catalog variants (`:free`, `:batch`) are separate catalog entries with their own pricing/context/endpoints; routing variants (`:nitro`, `:floor`, `:exacto`) are not catalog entries. A missing `:free` entry returns 404 from the single-model route and empty endpoints from the endpoints route — treat as unavailable, not as base-model fallback.
  - https://openrouter.ai/docs/api-reference/models
  - https://openrouter.ai/docs/guides/routing/model-variants/overview.md
- Model metadata from `GET /api/v1/models` includes `id`, `canonical_slug`, `context_length`, `architecture.input_modalities/output_modalities`, `pricing.prompt/completion` (strings, USD per token), `supported_parameters`, `endpoints`, `expiration_date`, `top_provider.max_completion_tokens`, and per-endpoint status/uptime via `/endpoints`.
  - https://openrouter.ai/docs/api-reference/models
- Free variants have zero pricing but separate endpoints and rate limits; free-model fallback arrays can fall through to paid models and incur charges. Use only free models in a free fallback array, or `openrouter/free` router.
  - https://openrouter.ai/docs/guides/routing/model-variants/free.md
- Free model limits: <10 credits purchased → 20 requests/minute and 50/day; ≥10 credits → 20/minute and 1000/day. `GET /api/v1/key` reports `free_model_daily_requests`.
  - https://openrouter.ai/docs/api_reference/limits.md
- Pricing sentinels: `-1` dynamic routers and `0` free models/variants; naive price sorting puts `-1` first. Safe paid-model query uses `sort=pricing-low-to-high&min_price=0.000001&endpoints=/api/v1/chat/completions`.
  - https://openrouter.ai/docs/api-reference/models
- Model availability can be checked without inference via `GET /api/v1/models`, `GET /api/v1/model/{author}/{slug}`, and `GET /api/v1/models/{author}/{slug}/endpoints`; these are non-inference catalog requests and do not consume generation credits. ApplyMate did not call them in this research phase.
  - https://openrouter.ai/docs/api-reference/models

**Configured model status: `UNVERIFIED`** — its listing, free variant, pricing, context length, supported parameters and structured-output support were not confirmed from official docs or API in this phase.

---

## 6. Free/Paid model classification policy

Official facts: pricing is per-token in model metadata; `:free` variants have zero price but rate limits; `-1` means dynamic router; pricing can change; expiration_date can mark deprecation.

Recommended ApplyMate policy:
- **Free**: model ID resolves in catalog, `pricing.prompt == 0` and `pricing.completion == 0`, not dynamic (`-1`), explicitly allowed by owner.
- **Paid**: positive pricing; require explicit owner spending policy before activation or fallback.
- **Unknown pricing**: missing/malformed/zero-with-nonzero-completion/`-1` → fail closed; no inference.
- **Unavailable**: 404 single-model, empty endpoints, or endpoint status down → clear error; no retry with base model for `:free`.
- **Restricted**: model lacks required parameters (e.g. structured outputs) → do not send those parameters; either reject the request or use a compatible model with owner consent.
- Never automatically convert a free request into a paid request; OpenRouter fallback arrays must contain only free variants for free requests.
- Model changes must be visible in admin UI and audit logs.
- Safe MVP default: allow only explicitly configured free models; paid models disabled until owner approval.

---

## 7. Model availability strategy

- Validate `active_model` on save via non-inference model catalog endpoint; reject invalid/unavailable IDs with 422.
- Cache model metadata (id, canonical slug, pricing, context, supported parameters, endpoints status, checked-at) with bounded TTL (recommended 6–24 hours), refresh-on-demand on failure, and stale-but-labelled fallback for display only, never for inference authorization.
- Do not cache encrypted keys or prompts.
- Expose model status in `AiSettings.vue`: available/unavailable, free/paid/unknown, context length, checked time.
- Clear UI error when model is unavailable or pricing unknown.

---

## 8. Default provider/model policy

| Setting | Current | Intended | Gap |
|---|---|---|---|
| Primary provider | openrouter | openrouter | None |
| Primary model | owner-configured free preview | valid owner-configured model | No validation |
| Local fallback | ollama | ollama | No runtime service/model detection |
| Optional provider | openai | openai | Correct |
| Paid model usage | no policy | explicit authorization | Missing |
| Unknown pricing | not checked | fail closed | Missing |
| Provider switching | admin UI | owner controlled | Implemented |

No new DB column is required for the default provider/model; use existing `ai_settings.active_provider`, `active_model`, `fallback_provider`. Add metadata cache table only if needed (see §16).

---

## 9. Cost protection architecture

Current `AiUsageLog` records user ID, provider, model, tokens, success, duration, error, and `estimated_cost` (currently always null because `AiResponse.estimatedCost` is never populated by adapters). Missing: request ID, actual reported cost, cost details, cached tokens, finish reason, quota reservation metadata.

Recommended controls:
- Global monthly and daily spending limits.
- Per-user daily/monthly request and token quotas.
- Per-request max tokens/prompt size.
- Per-model spending limits and paid-model authorization flag.
- Max concurrent AI requests and requests/minute (queue-level throttle).
- Atomic quota reservation in a DB transaction before dispatch; settle on response/failure; release on cancellation.
- Duplicate request prevention via idempotency key stored with request.
- Cost accounting: use `usage.cost` as **actual reported cost**; use token × price only as **estimated cost**, labelled as estimate; unknown cost fails closed for paid requests.
- On 402 (credits/in-flight), inspect `error.metadata.limit_source`; `in_flight_budget_exhausted` may be retried after `Retry-After`; other 402 should fail clearly.
- On timeout after possible processing, do not automatically retry; reconcile by request ID if available.

---

## 10. Usage tracking assessment

| Field | Current | Source | Gap |
|---|---|---|---|
| user_id | Yes | `AiUsageLog::create` in `AiService::logAttempt()` | None |
| provider/model | Yes | Same | None |
| request id | No | — | Add `response_id` from OpenRouter `id` |
| input/output/total tokens | Yes | `AiUsage.promptTokens/completionTokens/totalTokens` | None |
| actual cost | No | — | Add from `usage.cost` |
| estimated cost | Field exists, unused | `AiResponse.estimatedCost` | Populate or label clearly |
| status/duration/failure | Yes | `success`, `duration_ms`, `error_message` | None |
| timestamp | Yes | `created_at` | None |
| cached/reasoning tokens | No | — | Optional extension |

---

## 11. API key security assessment

- Encryption: `AiSetting.casts()['api_keys'] = 'encrypted:array'` uses Laravel's configured application key. Changing/rotating the application key makes existing encrypted records unrecoverable; do not rotate without re-entry plan.
- Access boundaries: only `AiProviderFactory::fromSettings()` and masked display methods read keys; backend-only.
- Update workflow: `AiController::updateSettings()` merges non-empty `api_key` into provider-specific array; no deletion endpoint exists; blank input preserves existing key (safe).
- Masking: `AiSetting::maskedApiKey()` reveals only last 4 characters.
- Error/log redaction: `AiProviderException` messages never include key or response body; `AiService` logs provider/operation only.
- Frontend: key typed into `AiSettings.vue`, sent once over authenticated same-origin API, never stored in localStorage, never returned except masked.
- Database backup implication: encrypted keys are backed up with DB; backup files must remain protected; no plaintext key exists in dumps.

Status: **PRESENT / SECURELY STORED**. No key was displayed or modified.

---

## 12. Laravel configuration/cache assessment

- Database-backed settings are read per request (`AiSetting::current()`), so provider/model changes take effect immediately for web requests.
- `config/ai.php` is read at boot; config cache absent, so no stale global config currently.
- Queue workers are long-running: config values are read at worker boot, but `AiSetting` is queried per job, so settings changes are picked up; a config change to timeouts/base defaults would require controlled worker restart (not authorized here).
- No configuration versioning exists; concurrent settings updates are last-write-wins with no conflict detection.
- Recommendation: add `settings_version` or `updated_at` check in long-running jobs; add optimistic locking for concurrent admin edits; never rely on `config:cache` for AI settings.

---

## 13. Model parameter compatibility

Current `AiRequest`: `messages`, `model`, `temperature`, `maxTokens`, `jsonMode`.

Official facts: OpenRouter supports `max_tokens` (deprecated) and `max_completion_tokens`, temperature 0–2, top_p, stop, `response_format` json_object/json_schema, `require_parameters`, streaming SSE and `stream_options`. Structured outputs are per-endpoint. Ollama `/api/chat` uses `options.temperature`/`num_predict` and no OpenAI `response_format` guarantee. OpenAI uses `max_tokens`.

Recommendation:
- Add per-provider capability declarations (max completion token param, structured output mode, streaming, supported sampling params).
- Normalize `maxTokens` to provider-specific field; validate against model `top_provider.max_completion_tokens`.
- Validate `temperature`/`top_p`/`stop` against model `supported_parameters`; drop or reject unsupported params explicitly.
- For structured output, prefer `json_schema` with `strict=true` and `provider.require_parameters=true`; if unsupported, fail clearly rather than silently returning JSON mode.
- Do not modify provider interfaces during research; implement after approval.

---

## 14. Local AI fallback policy

Existing `OllamaProvider`: base URL `AI_OLLAMA_BASE_URL` default `http://127.0.0.1:11434`; `testConnection()` GET `/api/tags`; chat POST `/api/chat` with `num_predict`/temperature; refuses missing models without download.

Fallback matrix:
1. OpenRouter connection failure → fallback eligible if local available.
2. OpenRouter model unavailable (404/empty endpoints) → fail immediately with clear model error; do not substitute a different model.
3. Free model unavailable/rate-limited → fallback only to explicitly configured local; never to paid.
4. Rate limit 429 → fallback local if available; openrouter internal provider fallback already occurs upstream.
5. Provider timeout → fallback local if available.
6. Invalid response/schema → fail; do not retry blindly.
7. Spending limit reached (402/403 budget) → fail immediately; never fallback to paid or OpenAI.
8. Local AI unavailable → report connection/model error; fail closed if primary failed.
9. Optional OpenAI unavailable → report failure; no automatic enablement.

Hardware note: RTX 3060 Ti 8 GB can host modest local models, but no model is installed and no download is authorized.

---

## 15. Owner dashboard requirements

Existing: `AiSettings.vue` shows provider, model, key mask, fallback, temperature, max tokens, usage summary; `AiController::usage()` returns logs and counts.

Owner-only information to add:
- Active provider/model, model availability, free/paid/unknown-pricing status, pricing source/checked time.
- Usage today/month, estimated cost, actual reported cost, remaining budget, rate-limit status (from `/api/v1/key` if implemented).
- Failed requests and rate-limit errors.

Ordinary users should see only their own AI-generated content, not provider keys, budgets or global settings. Existing `ai.*` permissions are sufficient for admin-only settings; no new permission system needed.

---

## 16. Database assessment

Reusable: `ai_settings` (provider/model/fallback/key/base URL/temp/max tokens) and `ai_usage_logs` (tokens, cost field, status, duration).

Possible additions (only after approval):
- `ai_model_catalog` (id, provider, model_id, canonical_slug, context_length, supported_parameters JSON, pricing_prompt, pricing_completion, status, checked_at) — avoids repeated live catalog calls and enables availability/pricing display. Could be avoided by a short TTL cache, but DB table is more auditable.
- Extend `ai_usage_logs` with `request_id`, `actual_cost`, `estimated_cost`, `cached_tokens`, `finish_reason`, `idempotency_key` — required for cost accounting and duplicate prevention.
- Usage quota tables for global/daily/user limits — required for enforcement; cannot be represented in existing schema safely.
- Configuration version column in `ai_settings` — optional but recommended for queue-worker freshness.

No migration was run. No protected DB was accessed.

---

## 17. Security risks

- Free model disappearance or pricing change without detection → unexpected failures or charges.
- Free→paid fallback → unexpected cost.
- Prompt injection via job descriptions/CV/web content → fabricated or unsafe output.
- Encrypted key unrecoverable if application key rotated.
- Model metadata cache poisoning/staleness → wrong availability/pricing decisions.
- Concurrent quota reservation bypass → overspend.
- Logging prompts/completions or model responses containing personal data.
- Hidden paid-model activation by non-owner admins.

---

## 18. Testing strategy

Configuration: key presence without value, missing key, invalid provider, invalid model ID, provider selection, default model, cache invalidation.
Model safety: free/paid/unknown pricing, unavailable model, deprecated model, pricing change, paid fallback prevention.
Cost: daily/monthly limits, per-user quota, per-request token cap, concurrent reservation, missing usage metadata, estimated vs actual cost, limit reached mid-concurrency.
Security: key never returned/logged/bundled, unauthorized settings/model/paid-model changes.
Provider: OpenRouter success/rate limit/timeout/invalid response, local fallback, OpenAI optional config, unsupported parameter handling.
All automated tests use mocked HTTP and fake credentials; no live API calls.

---

## 19. Missing implementation components

- Model availability/pricing validation and cache.
- Free/paid classification and fail-closed policy.
- Cost/quota enforcement with atomic reservation.
- Request ID/actual cost tracking.
- Parameter capability normalization (`max_completion_tokens`, structured outputs).
- Owner dashboard status fields.
- Local AI status discovery and explicit configuration.
- AI queue jobs with idempotency and cancellation.
- Prompt-injection/untrusted-input defences.

---

## 20. Recommended implementation architecture

Retain `AiProvider`/factory/AiService. Add:
- `AiModelCatalogService` for non-inference model lookup/caching.
- `AiModelPolicy` for free/paid/unknown/availability classification.
- `AiQuotaService` for atomic reservation/settlement.
- Extended DTO fields (`maxCompletionTokens`, `responseSchema`, `providerPreferences`, `userIdentifier`, `idempotencyKey`).
- Extended `AiResponse` (`responseId`, `finishReason`, `actualCost`, `cachedTokens`).
- Capability-specific prompt builders and validation.
- Queue jobs using Laravel Database Queue.
- Frontend status fields in `AiSettings.vue`.

---

## 21. Ordered implementation phases

1. **Model catalog & validation** (medium): fetch/validate model metadata; report status. Depends on owner decision about live catalog access.
2. **Free/paid policy** (medium): classification, fail closed, paid-model authorization flag.
3. **Parameter compatibility** (medium): DTO/response extensions, `max_completion_tokens`, structured output validation.
4. **Cost/quota enforcement** (high): schema additions, atomic reservation, limits, idempotency.
5. **Dashboard status** (low-medium): owner-only model/pricing/usage/budget display.
6. **Queue & fallback hardening** (medium): Database Queue jobs, free→paid prevention, local status.
7. **Tests** (medium): full matrix from §18.
8. **Live acceptance** (blocked until approval): no inference in research phase.

---

## 22. Acceptance criteria

- API key unchanged, encrypted, masked, never exposed.
- Model validated before use; unavailable/unknown-pricing fails closed.
- Free request cannot become paid via fallback.
- Actual cost recorded when available; estimates labelled.
- Quotas enforced atomically; no duplicate requests.
- Parameters validated per model/provider; structured output fails clearly if unsupported.
- Owner can see provider/model/pricing/usage/budget; ordinary users cannot.
- All automated tests pass; live provider tests only after explicit approval.

Items requiring explicit owner approval: paid-model policy, live model-catalog access, live inference verification, application-key rotation (not recommended), schema migrations, queue worker changes, runtime deployment.

---

## 23. Official documentation URLs and access dates

All accessed **2026-12-05**:
- https://openrouter.ai/docs
- https://openrouter.ai/docs/api-reference/overview
- https://openrouter.ai/docs/api-reference/chat-completion
- https://openrouter.ai/docs/api-reference/models
- https://openrouter.ai/docs/guides/routing/model-variants/overview.md
- https://openrouter.ai/docs/guides/routing/model-variants/free.md
- https://openrouter.ai/docs/api_reference/limits.md
- https://openrouter.ai/docs/guides/features/structured-outputs
- https://openrouter.ai/docs/guides/routing/provider-selection
- https://openrouter.ai/models

**Evidence labels:** Verified existing behavior = source/runtime inspection; Official documentation facts = cited URLs; Technical recommendations = ApplyMate design proposals; Assumptions/unverified = configured model availability/capabilities and key value/balance were not inspected or called.

**Final verdict:** `READY WITH BLOCKERS`. No live OpenRouter request was made; the existing key was preserved exactly as-is.
