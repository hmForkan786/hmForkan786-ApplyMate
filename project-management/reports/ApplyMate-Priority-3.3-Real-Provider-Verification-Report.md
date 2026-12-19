# ApplyMate Priority 3.3 — Real Provider Verification Report

**Date:** 2026-12-05
**Mode:** Pre-verification audit and procedure preparation. No live provider request was made.
**Final verdict:** `BLOCKED`

---

## 1. Approval status

| Action | Status | Evidence |
|---|---|---|
| Pre-verification source audit | Completed | Source inspected below |
| Live OpenRouter catalog request | **BLOCKED — owner approval required** | Not executed |
| Live inference test | **BLOCKED — separate owner approval required** | Not executed |
| Local AI fallback live verification | **BLOCKED — no local process/endpoint and approval required** | Read-only port/process query only |
| Paid model usage | Disabled by policy | `config/ai_safety.php: allow_paid_models=false` |
| API key access | Not read, printed, copied, rotated or moved | No secret value inspected |

No catalog request, inference request or credential-bearing live call occurred. Mocked tests in the repository use synthetic keys only.

---

## 2. Pre-verification audit (Priority 3.3A)

| Component | Verified source | Status |
|---|---|---|
| OpenRouter configuration | `config/ai.php` — base URL `https://openrouter.ai/api/v1`, default model `openai/gpt-4o-mini` from env default | Configured |
| Encrypted key status | `AiSetting::casts()` `api_keys => encrypted:array`; prior read-only runtime status `PRESENT` | PRESENT, unchanged |
| Active model | Prior read-only runtime status: `baidu/ernie-5.5-flash-preview:free` | UNVERIFIED |
| Catalog implementation | `ModelCatalogClient`, `ModelCatalogService` — non-inference endpoints only, 20s/10s timeouts, live gate off | Implemented, dormant |
| Eligibility | `ModelEligibilityService::decide()` with fail-closed decisions | Implemented, dormant (`enforce=false`) |
| Adapter | `OpenRouterProvider::chat()` — Bearer auth, `max_completion_tokens`, structured output, response id, `usage.cost` parsing | Implemented, mock-tested |
| Response normalization | `AiResponse`/`AiUsage` with responseId, finishReason, actualCost, cachedTokens | Implemented, mock-tested |
| Usage accounting | `AiService::logAttempt()` → `ai_usage_logs` | Basic only; actual cost not persisted |
| Timeout | `HandlesProviderErrors`, 60s request / 10s connect | Implemented |
| Local AI config | `AI_OLLAMA_BASE_URL` default `http://127.0.0.1:11434`; model `llama3` | Configured, not running |
| Fallback | `AiService::chat()` primary → one eligible fallback with `testConnection()` | Implemented, mock-tested |
| Owner permissions | `/api/v1/ai/*` guarded by `auth:sanctum` + `permission:ai.*`; `EnsurePermission` deny-by-default | Verified |

---

## 3. OpenRouter live catalog verification (Priority 3.3B)

**Not executed.** Prepared procedure (owner approval gate):

1. Confirm `ai_safety.catalog.live_enabled = true` only after approval.
2. Call the official non-inference metadata endpoint `GET /api/v1/models` (and optionally `GET /api/v1/model/{author}/{slug}` / `GET /api/v1/models/{author}/{slug}/endpoints`) through the existing `ModelCatalogClient`.
3. Bounded timeout (20s request / 10s connect from `config/ai_safety.php`); no retry.
4. Validate HTTP status, JSON structure `data[]`, and record `last_refresh`.
5. Resolve the exact configured model ID and normalize pricing/availability/context/parameters via `ModelMetadata::fromArray()`.
6. Record only metadata results; no prompt, no inference, no response dump, no authorization header in any output.

Checks to perform when approved: catalog reachable · valid response · recognized structure · exact model ID present · pricing metadata present · pricing classified correctly · availability interpreted correctly · context parsed where supplied · parameter capabilities parsed where supplied · catalog timestamp recorded.

**A catalog listing does not prove inference availability** and will not be treated as such.

---

## 4. Free model availability verification (Priority 3.3C)

Exact configured model: `baidu/ernie-5.5-flash-preview:free`

**Status: `UNVERIFIED`.** No catalog or inference request was made.

Checks deferred to the approved catalog step:

| Check | Result |
|---|---|
| Exact model ID listed | UNVERIFIED |
| `:free` catalog entry itself present (not just base model) | UNVERIFIED |
| Availability / endpoints | UNVERIFIED |
| Input token pricing | UNVERIFIED |
| Output token pricing | UNVERIFIED |
| Context limit | UNVERIFIED |
| Supported parameters / structured output | UNVERIFIED |
| Classification (`VERIFIED_FREE` / `VERIFIED_PAID` / `UNAVAILABLE` / `UNKNOWN`) | UNVERIFIED |

If the model is unavailable, ApplyMate must not silently substitute another model; a recommendation and owner approval for any model change will be required. The `:free` suffix alone is not evidence of free pricing (`ModelMetadata::numericPrice()` uses actual price fields).

---

## 5. Live inference test (Priority 3.3D)

**Not executed.** Prepared acceptance procedure (separate approval required):

- Explicitly selected free model; one small synthetic prompt; bounded output tokens; bounded timeout; one request; no automatic retry; no paid fallback; no automatic model switch.
- No real CV, user profile, Gmail content, personal information or job-application content.
- Verify: HTTP status, response structure, completion status, output extraction, token usage, provider request ID, actual cost when supplied, missing-cost behavior, request lifecycle, usage persistence, idempotency, secret protection.
- Do not print API key or authorization header; do not include sensitive provider response headers in the report.
- Preserve provider cost exactly at supported precision (`AiCostRecord` handles 8-decimal persistence after migration); otherwise mark `UNKNOWN`.

Mock evidence already present (not live): `AiParameterCompatibilityTest::test_openrouter_adapter_sends_documented_parameters` verifies response id `gen-123`, finish reason, token usage and a `usage.cost` value of `0.0` parsed into `AiResponse.actualCost` with a synthetic key. `AiProviderIntegrationTest::test_openrouter_sends_bearer_header_and_parses_usage` verifies Bearer header with a synthetic key.

---

## 6. Local AI fallback verification (Priority 3.3E)

Read-only environment query (no connection attempt, no process change):

- TCP listeners on port 11434: **0**.
- Processes named `ollama*`: **0**.
- No model download or GPU change performed.

Conclusion: Local AI is configured in source but **not available** in the current environment. Live fallback verification is therefore blocked both by the missing endpoint/model and by the approval requirement for protected/live runtimes.

Mock evidence only: `AiProviderIntegrationTest::test_rate_limit_falls_back_to_local_ai_once`, `test_timeout_is_eligible_for_fallback`, `test_local_provider_verifies_model_without_downloading_it`; `ModelCatalogSafetyTest::test_local_fallback_is_not_blocked_by_openrouter_catalog`.

Fallback scenarios specified for later verification: free model succeeds → OpenRouter; free model unavailable / network failure / rate limit → local fallback only if eligible; unknown pricing / paid model → block; local unavailable / insufficient capability / disabled → clear failure. No silent paid switch and no personal data to an unapproved provider.

---

## 7. Approval requests

1. **Approve one live OpenRouter catalog request** (non-inference) to resolve `baidu/ernie-5.5-flash-preview:free`.
2. **Separately approve one live inference request** with a synthetic prompt and bounded tokens.
3. **Approve local AI verification** only after an intended, already-installed local model is available (no download authorized).

---

## 8. Remaining blockers

- All live verification approvals absent.
- Model availability, pricing, context and capabilities unverified.
- Actual cost cannot be persisted until the Priority 3.2 migration is approved.
- No live evidence may be substituted with mocked results.

---

## 9. Official documentation references

Accessed 2026-12-05 during the preceding research phase; no new live fetch in this phase:

- https://openrouter.ai/docs
- https://openrouter.ai/models
- https://openrouter.ai/docs/api-reference/models
- https://openrouter.ai/docs/api-reference/overview

**Final verdict:** `BLOCKED` — verification procedures and audit are complete; no live provider operation was performed or claimed.
