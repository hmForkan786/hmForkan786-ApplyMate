# ApplyMate Priority 3 — Real AI Integration Deep Technical Research

**Date:** 2026-12-05
**Mode:** Research and verification only. No code, configuration, deployment, migration, live AI request or key modification.
**Final verdict:** `READY WITH BLOCKERS`

---

## 1. Executive summary

ApplyMate already has a coherent provider abstraction, three real adapters (OpenRouter, OpenAI, Ollama-compatible local), a mock adapter, fallback orchestration, typed provider errors, usage logging and an admin AI settings UI. The OpenRouter credential is **present** in the live owner runtime's encrypted `AiSetting.api_keys` store; no environment-variable key was found in the repository. OpenRouter is the active provider and configured model is `baidu/ernie-5.5-flash-preview:free`.

Official OpenRouter documentation confirms the current adapter's endpoint and Bearer auth are correct, but identifies material gaps: `max_tokens` is deprecated in favour of `max_completion_tokens`; structured-output support is per-endpoint and should use `response_format.type=json_schema` with `require_parameters`; free `:free` variants have separate low rate limits (50/day without ≥10 credits, 1000/day with ≥10 credits) and are not suitable for production; OpenRouter already performs provider-level automatic fallback, while ApplyMate adds its own provider chain.

The main blockers before implementation are: unverified availability/cost of the configured free preview model, lack of cost/user-limit controls, no AI queue jobs, no prompt-injection/untrusted-input guards, no model-availability validation, and no live real-provider acceptance yet. The existing architecture is suitable; no rewrite is required.

---

## 2. Current AI architecture inventory

### Backend (verified)
- Contract: `backend/app/Services/Ai/Contracts/AiProvider.php` — `name()`, `displayName()`, `requiresApiKey()`, `configure()`, `chat()`, `testConnection()`.
- Adapters: `backend/app/Services/Ai/Providers/OpenRouterProvider.php`, `OpenAiProvider.php`, `OllamaProvider.php`, `MockProvider.php`.
- Factory: `backend/app/Services/Ai/AiProviderFactory.php` — `make()`, `fromSettings()`, `supportedProviders()`; unknown provider throws, never silently maps to mock.
- Orchestration: `backend/app/Services/Ai/AiService.php::chat()` — primary then configured fallback, one attempt each, eligible failures only, `AiUsageLog` per attempt.
- DTOs: `backend/app/Services/Ai/DTOs/AiRequest.php` (`messages`, `model`, `temperature`, `maxTokens`, `jsonMode`), `AiMessage.php`, `AiResponse.php` (`content`, `provider`, `model`, `AiUsage`, `estimatedCost`).
- Errors: `backend/app/Services/Ai/Exceptions/AiProviderException.php` (authentication/configuration/rate_limit/timeout/connection/server/unknown; `fallbackEligible`), `AiAllProvidersFailedException.php`, `Concerns/HandlesProviderErrors.php`.
- Configuration: `backend/config/ai.php` — `default_provider=openrouter`, `default_fallback_provider=ollama`, `timeout=60`, `connect_timeout=10`, per-provider `default_model` and `base_url`.
- Persistence: `backend/app/Models/AiSetting.php` (`api_keys` cast `encrypted:array`, `base_urls` array, `fallbackProvider()`), `AiUsageLog.php`.
- Migration: `backend/database/migrations/2026_11_16_400001_create_ai_tables.php` (`ai_settings`, `ai_usage_logs`), `2026_12_04_000001_add_fallback_provider_to_ai_settings_table.php`.
- Controller/routes: `backend/app/Http/Controllers/Api/V1/AiController.php`; `/api/v1/ai/providers|settings|usage|test` in `backend/routes/api.php` (permission middleware `ai.settings.view`, `ai.usage.view`, `ai.settings.update`, `ai.providers.manage`).

### Consumers (verified)
- `backend/app/Services/ResumeAnalysisService.php::analyze()` — real AiService call, JSON schema prompt, optional job-description comparison.
- `backend/app/Services/ApplicationPreparationService.php::prepare()` — cover letter, skills, bullets, screening answers, provenance fields.
- `backend/app/Http/Controllers/Api/V1/InterviewPreparationController.php`, `FollowUpController.php`, `backend/app/Services/Email/EmailFollowUpService.php`.

### Frontend (verified)
- `frontend/src/pages/AiSettings.vue` — provider/model/base URL/API key/fallback/temperature/max tokens, test connection, usage summary.
- `frontend/src/services/api.ts`, `config/api.ts` — same-origin Axios; no AI keys.
- Route `/ai-settings` guarded by `ai.settings.view`; sidebar entry permission-aware.

### Runtime/desktop (verified)
- No Ollama/ComfyUI process or port 11434 listener was found in prior phases; `AI_OLLAMA_BASE_URL` defaults to `http://127.0.0.1:11434`.
- Local availability is detected only by `OllamaProvider::testConnection()` (`GET /api/tags`), not by the Rust Runtime Manager.
- No model download or GPU integration exists; no ComfyUI text-generation integration exists (verified by source search and prior reports).

---

## 3. Existing implementation status

| Area | Status | Evidence |
|---|---|---|
| Provider abstraction | Implemented | `AiProvider`, `AiProviderFactory` |
| OpenRouter adapter | Implemented | `OpenRouterProvider::chat()` uses `POST {base}/chat/completions`, Bearer header, HTTP-Referer/X-Title |
| OpenAI adapter | Implemented | `OpenAiProvider` |
| Ollama adapter | Implemented | `OllamaProvider` verifies installed models via `/api/tags` before `POST /api/chat` |
| Mock provider | Implemented, explicit selection only | `MockProvider`, factory default throws on unknown |
| Fallback | Implemented | `AiService::chat()` chain with eligibility rules |
| Error normalization | Implemented | `HandlesProviderErrors`, `AiProviderException` |
| Usage logging | Implemented | `AiUsageLog` tokens/duration/success/error; `estimated_cost` currently unused |
| AI settings UI | Implemented | `AiSettings.vue` |
| CV analysis | Implemented | `ResumeAnalysisService` |
| Cover letter generation | Implemented | `ApplicationPreparationService` |
| Job matching | Deterministic, not AI | `backend/app/Services/JobMatchingService.php` has no `AiService` reference |
| Candidate eligibility | Deterministic, not AI | `EligibilityAssessmentService` / `ApplicationReadinessService` no `AiService` reference |
| Job description analysis | Partial | AI is used in resume/JD comparison via `ResumeAnalysisService`; no standalone JD extraction endpoint |
| Queue-based AI | Missing | No AI job class; AI calls are synchronous in HTTP requests |
| Cost tracking | Partial | `estimated_cost` field exists but no provider sets it |
| Prompt-injection defence | Missing | No guard, delimiter policy or output sanitization found |
| Model availability validation | Missing | No `GET /api/v1/models` check; configured model accepted blindly |
| Live real-provider acceptance | Not yet completed for current key | Prior reports BLOCKED; this phase forbids live calls |

---

## 4. OpenRouter API key configuration status

**Status: `PRESENT`**

Verified without displaying any secret:
- Live runtime `/api/v1/ai/providers` (authenticated Super Admin, read-only): `openrouter.configured=true`, `masked_api_key` present, `is_active=true`; `openai.configured=false`.
- `/api/v1/ai/settings`: `active_provider=openrouter`, `active_model=baidu/ernie-5.5-flash-preview:free`, `fallback_provider=ollama`.
- Backend `backend/.env` contains **no** OPENROUTER/AI key variable name (only `AI_OPENROUTER_MODEL`/`AI_OPENROUTER_BASE_URL` exist in `config/ai.php`, not `.env`).
- Laravel config cache absent in both repo and runtime (`bootstrap/cache/config.php` not present).
- Adapter reads the key from `AiSetting::apiKeyFor('openrouter')` via `AiProviderFactory::fromSettings()`, not from hardcoded source.
- Frontend production bundle scan: 0 matches for `sk-or-v1`, `openrouter.ai/api/v1`, or `AI_OPENROUTER_KEY`.
- `.env` is not Git-tracked; `.gitignore` excludes it; `.env.example` is tracked (no secret value).
- `AiController` returns only `masked_api_key`; `AiProviderException` messages never include credentials or response bodies.

Unverified: the actual key value, expiration, credit balance, and whether the configured free preview model is currently available. None was inspected or called.

---

## 5. Official OpenRouter documentation findings

Access date for all URLs below: **2026-12-05**.

- Base URL `https://openrouter.ai/api/v1`; Chat Completions `POST /api/v1/chat/completions`; Responses API `POST /api/v1/responses` (newer, text-generation shape with `input`/`instructions`/`max_output_tokens`).
  - https://openrouter.ai/docs/api-reference/overview
  - https://openrouter.ai/docs/api-reference/chat-completion
- Authentication: `Authorization: Bearer <OPENROUTER_API_KEY>`; optional `HTTP-Referer` and `X-OpenRouter-Title` (`X-Title` also accepted). ApplyMate already sends these.
  - https://openrouter.ai/docs/api-reference/overview
- Request fields: `model` with organization prefix, `messages` (system/user/assistant/tool), `temperature` 0–2, `max_tokens` (deprecated; prefer `max_completion_tokens`), `stream`, `response_format`, `provider` routing object, `user`, `plugins`, `models` fallback array.
  - https://openrouter.ai/docs/api-reference/overview
  - https://openrouter.ai/docs/api_reference/parameters
- Response: normalized `choices[]`, `id`, `created`, `model`, `object`, `finish_reason` plus `native_finish_reason`, and `usage` with `prompt_tokens`, `completion_tokens`, `total_tokens`, optional `cost` and `cost_details`. Usage is always returned for non-streaming; for streaming it arrives in the final chunk.
  - https://openrouter.ai/docs/api-reference/overview
- Errors: documented `400`, `401`, `402` (insufficient credits), `403` (permissions/guardrail), `404`, `408`, `413`, `422`, `429`, `500`, `502`, `503`, `524`, `529`; error body has `error.code` and `error.message`.
  - https://openrouter.ai/docs/api-reference/chat-completion
- Streaming: SSE via `stream: true`; comment payloads should be ignored.
  - https://openrouter.ai/docs/api_reference/streaming
- Structured outputs: `response_format.type=json_object` or `json_schema` with `json_schema.name/strict/schema`; support is per-endpoint and can change; set `provider.require_parameters=true` to route only to supporting endpoints; response-healing plugin can reduce invalid JSON.
  - https://openrouter.ai/docs/guides/features/structured-outputs
- Provider routing: default routing balances effective price, throughput, latency, rate limits, reliability and quality; automatic provider failover occurs inside OpenRouter. Options include `order`, `allow_fallbacks`, `require_parameters`, `data_collection`, `zdr`, `only`, `ignore`, `sort`, `max_price`.
  - https://openrouter.ai/docs/guides/routing/provider-selection
- Models: discover via `GET /api/v1/models` or https://openrouter.ai/models; include organization prefix; `:free` is a catalog variant with its own rate limits. Free models: 50 requests/day without ≥10 purchased credits, 1000/day with ≥10 credits; "usually not suitable for production". Free availability is not guaranteed.
  - https://openrouter.ai/docs/faq
  - https://openrouter.ai/models
- Privacy: OpenRouter does not log prompts/completions by default; ZDR and provider data-policy tiers exist and can be enforced per request with `provider.zdr` / `data_collection`.
  - https://openrouter.ai/docs/faq
- Cost: usage is billed per million tokens with per-model pricing; cost can be read from `usage.cost` or `/api/v1/generation?id=...`.
  - https://openrouter.ai/docs/api-reference/overview

**Documentation facts vs recommendations:** the bullets above are official documentation facts. ApplyMate-specific choices below are explicitly recommendations.

---

## 6. Provider abstraction assessment

Suitable for OpenRouter, Ollama-compatible local AI and OpenAI without rewrite:
- Consistent `AiProvider` interface; central factory; explicit provider names; no silent mock fallback.
- Normalized `AiRequest`/`AiResponse` and typed errors.
- Primary/fallback chain with eligibility rules and at most one attempt per provider.
- Gaps: no capability detection (structured output, context window, tools), no model validation, no cost extraction from `usage.cost`, no user-supplied routing preferences, no `max_completion_tokens`, no Responses API support, no streaming.

Recommendation: extend the DTO and provider contract in place rather than introduce a new abstraction.

---

## 7. OpenRouter integration requirements

- Use existing `AiSetting.apiKeyFor('openrouter')`; continue backend-only encrypted storage.
- Keep `default_provider=openrouter`; validate configured model against `GET /api/v1/models` before accepting it (implementation phase, not this research).
- Decide explicitly whether the current free preview model is acceptable; do not assume it is permanent or free.
- Add `max_completion_tokens`, `response_format` schema mode, `provider.require_parameters`, `provider.zdr`/`data_collection`, `user` identifier, and optional `models` fallback array.
- Record `id`, `model`, `provider`, `usage.prompt_tokens/completion_tokens/total_tokens`, `usage.cost` and `cost_details` in `AiUsageLog`.
- Handle documented 402/403/413/524/529 explicitly; do not treat 402 as generic config error.
- Timeout policy should distinguish connect timeout (10s) from total request timeout (60s) and remain configurable.

---

## 8. Local AI integration requirements

- Provider `ollama` already uses `/api/tags` for availability/model checks and `/api/chat` for generation.
- No Runtime Manager service or process lifecycle exists for local AI; availability is only checked on demand.
- No model is installed; no large model should be downloaded without explicit owner approval.
- Recommendation: keep Ollama as fallback only when a model is installed and `AI_OLLAMA_BASE_URL` points to a reachable endpoint; surface `testConnection()` result in `AiSettings.vue`; never silently switch to local after an authentication/configuration failure.
- ComfyUI is not a text-generation provider in this project and must not be claimed as one.

---

## 9. Optional OpenAI integration requirements

- `OpenAiProvider` exists and is registered; OpenAI remains optional (`configured=false` in live runtime).
- Uses same contract, timeout, error normalization and configuration path.
- Recommendation: keep optional; require explicit key entry via admin UI; never enable automatically; apply same cost/usage and validation improvements as OpenRouter.

---

## 10. AI feature capability assessment

| Capability | Existing | Missing | Required methods/schema | Failure behavior | Tests |
|---|---|---|---|---|---|
| A. Job Description Analysis | Partial: JD text passed into `ResumeAnalysisService::analyze()` comparison | Standalone JD extraction endpoint; structured required/preferred skills, experience, language, location, salary fields | `analyzeJobDescription(text)` → JSON schema; preserve original text | 422 on invalid JSON; no fabricated fields | Provider fake + schema validation |
| B. Candidate Eligibility Assessment | Deterministic `EligibilityAssessmentService`; no AI | AI-assisted evidence summary with matched/missing/uncertain fields | JSON schema with evidence references | Fail closed; deterministic score remains authoritative | Prompt-injection + ownership tests |
| C. Job Matching | Deterministic `JobMatchingService` | Optional AI explanation separated from deterministic score | `explainMatch(profile, job, score)` | AI text labelled as assessment, not certainty | Tests asserting separation |
| D. CV Analysis | Implemented `ResumeAnalysisService` | Input size limits, prompt-injection delimiting, model capability check | Existing schema + `source_text_hash`/extracted-only flags | Reject invalid JSON; no invented qualifications | Existing `AiWorkflowContentTest` plus injection tests |
| E. Cover Letter Generation | Implemented `ApplicationPreparationService` | Editable provenance metadata in UI, stricter schema | Existing JSON shape with `generated_by_provider/model` | Reviewable draft; never auto-send | Existing tests plus no-fabrication tests |
| F. Job Application Assistance | Manual preparation and user-approved execution exist | AI queue jobs/cancellation; no auto-submit changes required | Queue job wrapper for long calls | Explicit user approval preserved | Queue execution tests |

---

## 11. Security and privacy assessment

- API key is backend-only, encrypted, masked in responses; no frontend bundle exposure; no Git tracking of `.env`.
- Untrusted inputs: job descriptions, uploaded CV text, external website content. No prompt-injection guard, delimiter policy, output sanitization or tool execution boundary exists. Recommendation: treat all such text as data, wrap with explicit delimiters, strip instructions-like payloads where possible, validate output against JSON schema, and never allow model output to trigger commands or file changes.
- User data isolation: AI services receive user-owned models and pass `user_id` to usage logs; ownership checks exist in controllers. Tests should assert cross-user denial.
- Logging: `AiService` logs provider/operation only; exceptions redact credentials and response bodies. Recommendation: never log prompts/completions; record token/cost metadata only.
- OpenRouter privacy features available: ZDR, data_collection deny, region routing. Recommendation: enforce ZDR/deny for CV/profile payloads where model availability permits.
- Abuse/cost: throttle AI endpoints per user, cap prompt size, cap `max_tokens`, and avoid automatic paid-model fallback without an explicit spending policy.

---

## 12. Performance, cost and reliability

- Current timeouts: 60s request, 10s connect (`config/ai.php`). Free preview models can be slow; synchronous HTTP requests risk Tauri UI waits.
- No retry/backoff in ApplyMate; OpenRouter itself falls back across providers. Add bounded exponential backoff only for 429/5xx/524/529, max 1–2 attempts, with jitter, never for 401/402/403/422.
- No queue jobs for AI. Laravel Database Queue is already the project's queue driver; use it for long AI tasks rather than Redis.
- Cap input text (e.g., CV 12,000 chars already truncated in `ResumeAnalysisService`; job descriptions 4,000 chars in `ApplicationPreparationService`), estimate tokens before send, and reject oversized requests with 422.
- Record `usage.cost` and `cost_details`; add per-user daily request/token limits before enabling paid models.
- Hardware context: i5-10400, 32 GB RAM, RTX 3060 Ti 8 GB VRAM can host modest local 7B–8B models, but no download/model change is authorized; local AI remains optional and unavailable until configured.

---

## 13. Database and queue requirements

- Reuse `ai_settings`, `ai_usage_logs`; no new tables required for the core integration.
- Add columns only if needed for `response_id`, `cost`, `cached_tokens`, `prompt_tokens_details` and `finish_reason` after approval; current `estimated_cost` can hold `usage.cost` without schema change.
- Use Laravel Database Queue tables already present for AI jobs; no Redis requirement.
- Queue jobs must be idempotent, user-scoped, bounded, and never auto-submit applications or emails.

---

## 14. Testing strategy

Automated (mocked HTTP only; no live credits):
1. Provider interface and factory tests (existing).
2. OpenRouter request construction and Bearer header with synthetic key (existing).
3. Response parsing including `usage.cost` (extend).
4. Error normalization for 401/402/403/408/413/422/429/500/502/503/524/529.
5. Timeout and connection failure tests (existing).
6. Invalid model / unsupported structured output tests (missing).
7. JSON mode and strict schema tests (extend).
8. Provider switching and fallback eligibility (existing).
9. Local provider availability and missing-model tests (existing).
10. Usage tracking and cost recording (extend).
11. Prompt-injection resistance for CV/JD/web text (missing).
12. User authorization and ownership tests for AI endpoints (extend).
13. Queue execution and cancellation tests (missing).
14. No-secret assertions on logs/API responses (existing).

Live acceptance only after separate owner approval: one minimal real request with configured key, model availability check, token/cost capture, logout/session integrity. Do not run during research.

---

## 15. Missing components

- Model availability validation against OpenRouter models API.
- Cost extraction/persistence and per-user limits.
- AI queue jobs and cancellation.
- Structured-output schema enforcement beyond `jsonMode`.
- Prompt-injection/untrusted-content defence.
- `max_completion_tokens` and documented error mapping.
- Runtime/local AI service detection and UI status.
- Live provider acceptance for the current key/model.

---

## 16. Technical risks

- The configured free preview model may be unavailable, rate-limited or removed; free variants are explicitly not production-grade.
- Synchronous AI calls may block UI on slow free endpoints.
- Prompt injection from job descriptions or uploaded CVs could influence generated content.
- Without cost controls, a paid-model switch could spend credits unexpectedly.
- OpenRouter's internal provider fallback plus ApplyMate's local fallback may produce surprising provider attribution unless recorded explicitly.
- Structured output support varies by endpoint; strict schema may fail on free models.

---

## 17. Recommended architecture

Keep the existing architecture and enhance in place:
- `AiProvider` + factory remain the seam.
- Extend `AiRequest` with `maxCompletionTokens`, `responseSchema`, `providerPreferences`, `userIdentifier`, `keepOriginal`.
- Extend `AiResponse` with `responseId`, `finishReason`, `cost`, `cachedTokens`.
- Add a `AiCapabilityService` for model/endpoint capability checks (models API), not a new provider system.
- Add capability-specific prompt builders under `backend/app/Services/Ai/Prompts/` with JSON schemas.
- Add queued jobs `ProcessAiAnalysis` using Database Queue for long operations.
- Frontend: AI status widget in `AiSettings.vue`, provider/model/cost display, job progress states; no keys.

---

## 18. Ordered implementation phases

1. **Config/model safety** (low): validate active model via models API; decide free vs paid; document model choice. Dependency: owner decision on spending policy.
2. **Provider contract extension** (medium): DTO fields, `max_completion_tokens`, structured schema, error mapping, usage/cost capture. Dependency: phase 1.
3. **Security hardening** (high): untrusted input delimiting, prompt-injection tests, output schema validation, ZDR/data_collection, per-user throttles. Dependency: phase 2.
4. **Capability services** (high): JD analysis, eligibility explanation, match explanation, CV/cover-letter validation. Dependency: phases 2–3.
5. **Queue integration** (medium): Database Queue jobs, idempotency, cancellation, timeouts. Dependency: phase 3.
6. **Local AI hardening** (medium): explicit model/base URL check, status UI, no auto-download. Dependency: phase 2.
7. **Testing expansion** (medium): all items in §14.
8. **Live acceptance** (blocked until approved): one minimal real request with configured key; no credit exhaustion.

---

## 19. Acceptance criteria

- OpenRouter remains default; fallback only on eligible failures; no mock in production.
- Model validated before use; free/paid policy explicit; no hardcoded permanent model.
- Structured output validated against schemas; no fabricated candidate facts.
- API key never in frontend, logs, reports or Git; masked in API responses.
- User-owned data isolation and admin authorization enforced.
- Cost/token metadata recorded; per-user limits enforced.
- AI jobs run via Database Queue with bounded retries and cancellation.
- All automated tests pass; live real-provider test only after owner approval.

---

## 20. Official documentation references

All accessed 2026-12-05:
- https://openrouter.ai/docs
- https://openrouter.ai/docs/api-reference/overview
- https://openrouter.ai/docs/api-reference/chat-completion
- https://openrouter.ai/docs/api_reference/parameters
- https://openrouter.ai/docs/api_reference/streaming
- https://openrouter.ai/docs/guides/features/structured-outputs
- https://openrouter.ai/docs/guides/routing/provider-selection
- https://openrouter.ai/docs/faq
- https://openrouter.ai/models
- https://openrouter.ai/openapi.json

---

## Final verdict

`READY WITH BLOCKERS`

Implementation can proceed on the existing architecture. Blockers requiring owner decision before live production use: free preview model availability/cost policy, spending limits, prompt-injection/cost-control acceptance, and explicit approval for live API requests. No live OpenRouter request was made in this research phase.

Evidence labels used above: **Verified existing behavior** = source/runtime inspection; **Official documentation facts** = cited OpenRouter URLs; **Technical recommendations** = ApplyMate design proposals; **Assumptions/unverified** = key value, credit balance, model availability and live cost were not inspected or called.
