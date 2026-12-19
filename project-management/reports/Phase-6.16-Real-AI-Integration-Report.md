# Phase 6.16 — Real AI Integration Report

**Date:** 2026-12-04
**Scope:** Priority 2 only — OpenRouter primary, local AI fallback, optional OpenAI. No Gmail, job-source, matching, email-sending or application-submission work.
**Final verdict:** **BLOCKED** — the implementation and automated tests pass, but required **live real-provider verification cannot be performed**. A follow-up live acceptance attempt found no OpenRouter credential in any accessible secure configuration (details in §16). The credential may have been configured in the protected main application environment, which this task must not access. No real provider request was made and no mock is used as a substitute for live acceptance.

---

## 1. Existing AI architecture assessment

- `AiProvider` contract with `name()`, `displayName()`, `requiresApiKey()`, `configure()`, `chat()`, `testConnection()`.
- `AiProviderFactory` with adapters `mock`, `openai`, `openrouter`, `ollama`.
- `AiService` performed a single `chat()` call and logged one `AiUsageLog` row.
- `AiSetting` stored encrypted per-provider API keys and base URLs; `maskedApiKey()` existed.
- Real resume analysis (`ResumeAnalysisService`) and cover-letter preparation (`ApplicationPreparationService`) already consumed the shared `AiService`.
- Existing evidence (Phase 6.15D / 6.16B) proved adapter HTTP paths only through a local stub and reported real providers blocked.
- **No ComfyUI integration exists in application code** (searched `backend/app`, `frontend/src`, `src-tauri/src`, and project reports). ComfyUI is therefore **not** claimed to support text generation here.
- The existing local text-generation adapter is **Ollama** (`http://127.0.0.1:11434`, `/api/tags`, `/api/chat`). It was retained as the local fallback.
- `config/ai.php` defaulted to `mock`, and the factory silently mapped an unknown provider to `MockProvider`.

### Root causes addressed

1. Mock was the default provider, contradicting the required OpenRouter default.
2. No fallback chain existed; a primary failure could not use the configured local provider.
3. All HTTP/transport failures were collapsed into generic `RuntimeException` messages, so auth/config errors could not be distinguished from eligible fallback cases, and raw errors risked leaking detail.
4. No request timeouts were explicitly configured per provider contract.
5. Ollama did not verify model availability, creating a risk of silent model download/GPU use.
6. Unknown provider names silently became mocks.
7. Resume analysis did not accept a job description and did not explicitly separate CV facts from suggestions.

---

## 2. Implementation changes

- OpenRouter is now the configured default; Ollama is the configured default fallback.
- Typed provider exceptions with fallback eligibility: `authentication`, `configuration`, `rate_limit`, `timeout`, `connection`, `server`, `unknown`.
- Shared HTTP error normalizer for all three real adapters with explicit timeouts (`AI_TIMEOUT`, `AI_CONNECT_TIMEOUT`; defaults 60s / 10s).
- `AiService` attempts the primary once, then the configured fallback **only** for eligible failures; no retries, no duplicate primary call, no silent mock switch.
- The actual responding provider and model are recorded in `AiUsageLog` and in generated content provenance.
- Ollama checks `/api/tags` once per request instance and refuses generation if the configured model is missing — no download, no GPU work.
- Unknown provider names raise `InvalidArgumentException`.
- AI settings expose and persist `fallback_provider` through the existing admin settings endpoint/UI.
- Resume analysis accepts an optional job description and asks for explicit fact/suggestion separation and job-gap reporting.
- Cover-letter prompt explicitly forbids invented experience, education, skills or certifications and marks the result a reviewable draft.

---

## 3. Exact files changed

**Production**

- `backend/config/ai.php`
- `backend/database/migrations/2026_12_04_000001_add_fallback_provider_to_ai_settings_table.php` (new)
- `backend/app/Models/AiSetting.php`
- `backend/app/Services/Ai/Concerns/HandlesProviderErrors.php` (new)
- `backend/app/Services/Ai/Exceptions/AiProviderException.php` (new)
- `backend/app/Services/Ai/Exceptions/AiAllProvidersFailedException.php` (new)
- `backend/app/Services/Ai/AiProviderFactory.php`
- `backend/app/Services/Ai/AiService.php`
- `backend/app/Services/Ai/Providers/OpenRouterProvider.php`
- `backend/app/Services/Ai/Providers/OpenAiProvider.php`
- `backend/app/Services/Ai/Providers/OllamaProvider.php`
- `backend/app/Http/Controllers/Api/V1/AiController.php`
- `backend/app/Http/Controllers/Api/V1/ResumeAnalysisController.php`
- `backend/app/Services/ResumeAnalysisService.php`
- `backend/app/Services/ApplicationPreparationService.php`
- `frontend/src/pages/AiSettings.vue`

**Tests**

- `backend/tests/Feature/Ai/AiProviderIntegrationTest.php` (new)
- `backend/tests/Feature/Ai/AiWorkflowContentTest.php` (new)
- `backend/tests/Feature/Ai/AiProviderFailureTest.php` (synthetic key added to an existing switch test)
- `backend/tests/Feature/Jobs/ExplicitStoredEligibilityEvidenceCreationTest.php` (explicit mock setup for a legacy credential-free workflow)
- `backend/tests/Feature/Profile/ProfileResumeEligibilityEvidenceTest.php` (explicit mock setup for a legacy credential-free workflow)

Generated output refreshed: `backend/public/build/*` (frontend production build). No `.env`, global environment, XAMPP, protected directories, or Git history changed.

---

## 4. OpenRouter integration evidence

- Default provider assertion: `AiSetting::current()` returns `openrouter`, model `openai/gpt-4o-mini`, fallback `ollama` (automated PASS).
- Real request shape: `POST {base_url}/chat/completions` with `Authorization: Bearer <key>`, `HTTP-Referer`, `X-Title`, `response_format` in JSON mode, and `temperature` / `max_tokens` (automated assertion PASS with a synthetic key and local HTTP fake).
- Response parsing: normalized `AiResponse` with `provider=openrouter`, echoed model, and `prompt_tokens` / `completion_tokens` / `total_tokens` (automated PASS).
- Error mapping: 401/403 → authentication (not eligible); 429 → rate limit (eligible, message includes HTTP 429); 400/404/422 → configuration (not eligible); 408/504 and transport timeout → timeout (eligible); 5xx → server (eligible).
- Model was taken from existing configuration (`openai/gpt-4o-mini`). No model availability or pricing was invented.
- **Live real OpenRouter request: BLOCKED** — no authorized credential configured; no request was sent to OpenRouter.

---

## 5. Local AI integration evidence

- Existing Ollama adapter retained: `GET /api/tags` for health/model verification and `POST /api/chat` for generation.
- Automated PASS: reachable + model installed → `testConnection()['ok'] = true`.
- Automated PASS: model missing → `ok = false`, message `Local model 'llama3' is not installed. No model was downloaded.`; `chat()` refuses to generate, and only the tags request is sent.
- Automated PASS: cached tag result within one provider instance prevents duplicate tags requests during fallback health check + chat.
- Automated PASS: fallback generation produces normalized `AiResponse` with `provider=ollama` and token counts from `prompt_eval_count` / `eval_count`.
- **Live local AI: BLOCKED** — `curl http://127.0.0.1:11434/api/tags` returned HTTP `000`, curl exit `7` (connection refused). No Ollama executable/process/model found; no model was downloaded and no GPU configuration was touched.
- ComfyUI: no supporting text-generation integration found; not used or claimed.

---

## 6. OpenAI integration evidence

- Optional adapter retained and hardened with the same timeout/error normalization.
- Automated PASS: `POST {base_url}/chat/completions` sends `Authorization: Bearer <key>`, parses usage, returns `provider=openai`.
- Automated PASS: without a key, `testConnection()` returns `ok=false` and does not disclose any secret.
- Automated PASS: provider configuration persists in `AiSetting` and reloads from the database.
- ApplyMate works without an OpenAI key; OpenAI is never auto-selected.
- **Live real OpenAI request: BLOCKED** — no authorized credential configured; no request was sent to OpenAI.

---

## 7. Provider switching results

| Scenario | Result |
|---|---|
| OpenRouter selected and available | Automated PASS (fake 200, `provider=openrouter`) |
| OpenAI selected explicitly | Automated PASS (fake 200, `provider=openai`) |
| Local AI selected explicitly | Automated PASS (fake tags + chat, `provider=ollama`) |
| Mock selected explicitly | Automated PASS (existing tests; retained for tests only) |
| Unknown provider name | Automated PASS — rejected, never becomes mock |
| Setting change persists after reload | Automated PASS |
| Frontend provider/fallback selection | Implemented in `AiSettings.vue`; frontend build PASS |

**Live UI switching: NOT TESTED** — no admin credential and no real provider available.

---

## 8. Fallback and timeout results

| Scenario | Result |
|---|---|
| OpenRouter failure (connection) | Eligible → fallback attempted once (automated PASS) |
| OpenRouter rate limit (429) | Eligible → fallback attempted once, `provider=ollama` (automated PASS) |
| OpenRouter timeout | Eligible → fallback attempted once (automated PASS) |
| OpenRouter authentication error (401) | Not eligible → single request, no fallback, no retry (automated PASS) |
| OpenRouter invalid model/config (400/404/422) | Not eligible by design |
| Local AI unavailable during fallback | Graceful all-providers-failed error with both provider names (automated PASS) |
| All configured providers fail | `AiAllProvidersFailedException` with safe aggregated message (automated PASS) |
| Duplicate requests | Prevented: one primary call + at most one fallback call; Ollama tags cached per instance |

**Live fallback/timeout verification: BLOCKED** — would require authorized credentials or a local text-generation runtime.

---

## 9. Resume analysis sample and validation

**Automated fixture (synthetic, not live AI).** DOCX text:

```
Summary: PHP developer with five years of backend experience.
Skills: PHP, Laravel
Experience:
ACME|Engineer|2020-2023|Built JSON APIs
```

Supplied job description: `We need PHP and Docker experience.`

Validated output shape (local HTTP fake returning real-shaped JSON):

- `skills`: `["PHP", "Laravel"]` — only CV-stated skills.
- `education`: `[]` — no education invented.
- `missing_info`: includes `Docker was not evidenced in the CV text.`
- `job_description_comparison.matched`: `["PHP"]`; `missing`: `["Docker"]`.
- `generated_by_provider`: `openrouter`; `generated_by_model`: `stub-model`; `is_mock`: false.
- Prompt assertions: `Never invent education, employment, skills or certifications` and `Separate extracted facts from suggestions`.

**Live real AI resume analysis: BLOCKED** — no authorized credential/local runtime; no real CV or real personal data used.

---

## 10. Cover letter sample and validation

**Automated fixture (synthetic, not live AI).** Supplied facts: candidate `Synthetic Candidate`, profile summary `PHP developer.`, skills `["PHP"]`; job `Backend Engineer` at `Synthetic Employer`.

Validated draft excerpt:

```
Dear hiring manager,

I have PHP experience for this role.

Sincerely,
[Review name]
```

- `skills_to_highlight`: `["PHP"]` (supplied only); `experience_bullets`: `[]` (none supplied).
- `missing_info`: `No verified education or certifications were supplied.`
- `generated_by_provider`: `openrouter`; `generated_by_model`: `stub-model`; `is_mock_draft`: false.
- Prompt assertions: `Never invent work experience, education, skills or certifications`; draft is reviewable.
- No email sending or job application submission occurred.

**Live real AI cover letter: BLOCKED** — same credential/runtime limitation.

---

## 11. Security and cost-control results

| Control | Result |
|---|---|
| API keys in frontend source | PASS — scan found 0 key literals |
| API keys in responses | PASS — existing `maskedApiKey()` test passes; only masked suffix shown |
| API keys in errors/logs | PASS — exceptions contain provider/category/status only; no key or response body |
| Secure credential storage | PASS — existing encrypted `api_keys` cast retained |
| Request timeouts | PASS — 60s request / 10s connect defaults, overridable via env |
| Uncontrolled retries | PASS — no retry loop; one primary + one eligible fallback |
| Auth/config hiding | PASS — 401/403 and configuration failures are surfaced, never silently switched |
| Unexpected cost | PASS — no real provider call made; JSON mode and max tokens preserved |
| Model download / GPU use | PASS — Ollama verifies installed models and downloads nothing |
| Test data | PASS — synthetic credentials/CV/profile only; no real user data sent anywhere |

---

## 12. Automated test results

| Suite | Result |
|---|---|
| `vendor/bin/phpunit tests/Feature/Ai` (direct, opcache disabled) | **PASS** — 26 tests, 106 assertions |
| Full backend suite `vendor/bin/phpunit` | **PASS** — 372 tests, 2265 assertions |
| Frontend production build (`npm run build`) | **PASS** — 9.68s |

Note: one unrelated runtime-activity test failed on an intermediate full-suite run and passed both in isolation and on the final full-suite rerun; no AI code was involved. `APP_ENV=testing` and direct `vendor/bin/phpunit` were used to avoid CLI opcache staleness.

---

## 13. Live provider test results

| Test | Result | Reason |
|---|---|---|
| Real OpenRouter API request | **BLOCKED** | No authorized credential configured; no request sent |
| Invalid API key (live) | **BLOCKED** | Would require sending an unauthorized request to a paid provider |
| Rate limit / timeout (live) | **BLOCKED** | Same restriction |
| Real OpenAI request | **BLOCKED** | No authorized credential configured |
| Local AI health detection (live) | **BLOCKED (negative check performed)** | HTTP 000, curl exit 7 on `127.0.0.1:11434/api/tags` |
| Local AI generation (live) | **BLOCKED** | No runtime, no installed model, no GPU approval |
| Live resume analysis / cover letter | **BLOCKED** | No live provider available; fixtures only |

No mock result is reported as live acceptance. Automated HTTP-fake results are labelled as mock integration PASS only.

### Required owner configuration (do not place secrets in source files)

- Provide an authorized OpenRouter key through the existing secure AI settings mechanism (admin UI / encrypted `api_keys` storage), not `.env` or source code.
- Optionally provide an OpenAI key through the same mechanism.
- For local fallback, install/start a local Ollama-compatible service with at least one text-generation model already present, then verify `GET /api/tags`.
- After configuration, rerun: AI feature tests, provider test connection, resume analysis with a synthetic CV, cover-letter preparation with a synthetic profile, and one fallback scenario.

---

## 14. Remaining limitations

- No live real-provider output, latency, cost, rate-limit or timeout measurement.
- No live local inference or GPU profiling.
- No live admin UI verification of provider switching/persistence.
- ComfyUI text generation is not present; only Ollama is wired as local fallback.
- Free-model availability is not assumed or guaranteed.
- `AiUsageLog` records provider/model/tokens; it does not include dollar cost from providers that do not return it.

---

## 15. Disk space and environment safety verification

- `C:` free at completion: **11,763,167,232 bytes** (~10.95 GiB). Checked before and after builds.
- Ports 3306 (PID 15728) and 8000 (PID 3464) untouched; isolated ports 3313/8080/8100 unchanged.
- Port 11434 only probed with a read-only GET; no service started/stopped.
- No XAMPP Apache/MySQL interaction; no R11/R8, R16, `%APPDATA%\ApplyMate`, or `C:\Program Files\ApplyMate` access.
- No global environment, `.env`, XAMPP, or PHP configuration changes.
- No processes terminated; no model downloaded; no GPU configuration changed.
- No destructive Git operation, staging, commit, or push. HEAD remains `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; working tree dirty count 214 (pre-existing uncommitted work preserved).
- No credentials, tokens, cookies, or personal data exposed in this report.

---

## 16. Follow-up live OpenRouter acceptance attempt (owner-confirmed configuration)

### 16.1 Configuration verification through the secure mechanism

- Authenticated to the isolated managed backend (`http://127.0.0.1:8080`) with the existing synthetic disposable account and called the application's own `GET /api/v1/ai/settings` endpoint. HTTP **200**.
- Response contained provider metadata only: no credential value was read, printed, copied, exported, or logged.
- Result: `active_provider = mock`, `active_model = mock-model`, `fallback_provider = ""`.
- Provider flags: `openrouter.configured = false`, `openrouter.masked_api_key = null`, `openai.configured = false`, `ollama.configured = true` (no key needed), `mock` active.
- A second read 2+ minutes later returned the same values; this was not a propagation delay.
- CLI fallback was attempted only to determine whether the secure model layer was reachable: the installed PHP CLI is not an approved runtime caller (`CALLER_IDENTITY_MISMATCH` / `CALLER_UNAUTHORIZED` in helper diagnostics). The exception text contained no secret. The CLI path was abandoned.
- The main repository `.env` points its database at the protected `127.0.0.1:3306` service; that port and the server on port 8000 were **not** accessed.

**Exact configuration issue:** the OpenRouter key is not present in the encrypted AI settings of any environment this task is permitted to use. If it was configured through the main application's admin UI, that environment is on protected port 8000 / database port 3306 and cannot be read here without violating the stated restrictions.

### 16.2 Live tests not performed

| Required live test | Result | Reason |
|---|---|---|
| OpenRouter configuration valid | **BLOCKED** | `configured = false` in the accessible secure settings |
| One minimal real OpenRouter request | **BLOCKED** | No authorized credential available |
| Non-empty AI-generated response | **BLOCKED** | No request sent |
| Provider/model/usage metadata from a real response | **BLOCKED** | No request sent |
| Real resume analysis (synthetic CV) | **BLOCKED** | No request sent |
| Real cover-letter generation (synthetic profile/JD) | **BLOCKED** | No request sent |
| Invalid-key / rate-limit / timeout live checks | **BLOCKED** | Cannot send unauthorized or quota-consuming requests |

Zero paid-provider requests were made. No sample output was fabricated or substituted from a mock.

### 16.3 Error handling and fallback (retained evidence)

- Automated fallback/error results from §8 remain valid: connection failure, timeout and rate limit are eligible for one fallback call; 401/403 and configuration failures are not; no retry loops or duplicate generation requests; all-providers-failed error is graceful.
- Ollama live availability rechecked: `GET http://127.0.0.1:11434/api/tags` → HTTP `000`, curl exit `7` (connection refused). **No live Ollama generation claim is made.**

### 16.4 Security verification for this attempt

- No `.env` value was read; only non-secret variable names were inspected earlier.
- No API key appears in commands, outputs, screenshots, logs, Git changes, or this report.
- Only the existing authenticated settings endpoint and encrypted model layer were used; no credentials were moved into source, frontend code, or files.
- No new source/build changes were made in this follow-up; only this report was updated.

### 16.5 What the owner needs to do

Configure the OpenRouter key through the **Admin → AI Settings** interface of the isolated managed runtime being tested (the app served on `http://127.0.0.1:8080` with the isolated `APPLYMATE_STATE_DIR`), set `active_provider = openrouter` and save the model, then notify for a rerun. Do not paste the key into a terminal or source file.

**Conclusion:** Implementation and automated verification remain complete. Live OpenRouter verification is **BLOCKED** by the absence of a credential in the accessible secure configuration. Ollama live generation also remains BLOCKED. Priority 3 was not started.
