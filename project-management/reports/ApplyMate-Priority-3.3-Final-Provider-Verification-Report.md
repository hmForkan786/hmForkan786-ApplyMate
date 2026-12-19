# ApplyMate Priority 3.3 — Final Provider Verification Report

**Date:** 2026-12-05
**Final verdict:** `BLOCKED`

---

## 1. Provider configuration audit (source-verified)

| Check | Evidence | Result |
|---|---|---|
| OpenRouter primary | `config/ai.php::default_provider = openrouter`; `AiSetting::current()` | PASS |
| Ollama-compatible local fallback | `AiSetting::fallbackProvider()` → `ollama`; `config/ai.php` | PASS |
| OpenAI optional | `config/ai_safety.php::openai_enabled = false`; adapter registered but disabled by eligibility when enforcement active | PASS |
| Provider abstraction intact | `AiProvider` contract, four adapters, `AiProviderFactory` unchanged | PASS |
| Provider switching safety | `AiController::updateSettings()` re-validates via `ModelEligibilityService` when enforcement active; model cleared on provider change | PASS |
| Paid models disabled | `config/ai_safety.php::allow_paid_models = false` (hardcoded) | PASS |
| Free→paid fallback prohibited | Fallback chain is `ollama` only; no paid fallback path | PASS |
| API keys protected | Encrypted `AiSetting.api_keys`, masked responses, no key in logs/bundles | PASS |
| Frontend secret exposure | Bundle scan 0 hits | PASS |
| `.env` / key rotation | No changes | PASS |

Provider-level source audit: **PASS**. Real-provider verification: **BLOCKED**.

---

## 2. Live catalog verification (Gate C)

**Not executed — no owner approval received.**

Prepared exact operation:
- Endpoint: `GET https://openrouter.ai/api/v1/models` (and optionally `GET /api/v1/model/{author}/{slug}` / `GET /api/v1/models/{author}/{slug}/endpoints`).
- Type: non-inference metadata only; no prompt, no generation, no paid request.
- Client: `ModelCatalogClient` with 20 s request / 10 s connect timeout; no retry.
- Output: status code, model ID, pricing fields, availability, context, supported parameters, timestamp — no authorization header, no key, no raw response dump.

Configured model `baidu/ernie-5.5-flash-preview:free`: **UNVERIFIED**. No catalog evidence was obtained; `:free` suffix is not treated as proof of free or available.

---

## 3. Live inference verification (Gate D)

**Not executed — separate owner approval required.** Prepared operation: one synthetic prompt, small token cap, bounded timeout, no real CV/profile/Gmail/job content, no automatic retry, no paid fallback, no model switch. Verification targets: response structure, completion, token usage, provider request ID, actual cost when supplied, missing-cost `UNKNOWN`, lifecycle/settlement, idempotency, secret protection.

No live inference evidence exists. Mock evidence only:
- `AiParameterCompatibilityTest::test_openrouter_adapter_sends_documented_parameters` — synthetic key, response id, finish reason, tokens, `usage.cost` parsing.
- `AiProviderIntegrationTest::test_openrouter_sends_bearer_header_and_parses_usage`, `test_rate_limit_falls_back_to_local_ai_once`, `test_timeout_is_eligible_for_fallback`.

These are **not** proof of real provider behavior.

---

## 4. Local AI fallback verification (Gate E)

**BLOCKED.** Read-only environment checks: TCP listeners on 11434 = 0; processes named `ollama*` = 0. No installed model was identified; no endpoint connectivity test was performed (would be a live request). No model downloaded, no GPU/config change, no process started/stopped.

Fallback behavior is covered only by mocked tests listed in §3 plus `ModelCatalogSafetyTest::test_local_fallback_is_not_blocked_by_openrouter_catalog`.

---

## 5. Evidence limits

- No catalog availability is presented as inference availability.
- No mock result is presented as live verification.
- No API key, authorization header or sensitive response header appears in this report.
- `AI_CATALOG_LIVE_ENABLED` and `AI_SAFETY_ENFORCE` remain default-off; no config or `.env` change.

---

## 6. Approval requests outstanding

1. Gate C — one live non-inference OpenRouter catalog request.
2. Gate D — one live inference request (separate approval).
3. Gate E — local AI verification with an already-installed, explicitly identified model.

**Final verdict:** `BLOCKED` — configuration audit passed; all real-provider operations remain unapproved and were not performed.
