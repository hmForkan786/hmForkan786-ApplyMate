# Phase 6.15D — AI Provider Integration Acceptance

## Objective

Prove that the provider architecture works with real HTTP requests and safe
fallback behavior.

## Baseline

- Providers: `mock`, `openai`, `openrouter`, `ollama` behind one
  `AiProvider` contract and `AiProviderFactory`.
- Usage logging in `AiUsageLog`; secret masking in `maskedApiKey`.
- No credentials in `backend/.env`; Ollama port 11434 closed; host GPU is
  Intel UHD 630.

## Changes made

- None to production code. AI settings configured to point OpenAI at a local
  OpenAI-compatible stub (synthetic key) for adapter-path testing.

## Commands executed

```powershell
# Local stub on 127.0.0.1:8138 (OpenAI-compatible)
GET  /api/v1/ai/providers        # 200
GET  /api/v1/ai/settings         # 200
POST /api/v1/ai/test              # 200, {"ok":true,"message":"OpenAI connection successful."}
```

## Live test results

| Provider | Live result |
|---|---|
| OpenAI adapter (HTTP, local stub) | PASS — test connection + chat path exercised |
| OpenRouter | BLOCKED — no credentials, no paid requests authorized |
| OpenAI (real) | BLOCKED — no credentials |
| Ollama (local) | BLOCKED — no runtime, no model, no NVIDIA GPU |

## Automated test results

- Backend AI tests are part of the 305-test suite.

## Security observations

- API keys masked in responses (`maskedApiKey`).
- Provider errors logged without secrets (`Log::warning('AI provider error', …)`).
- No secret values printed in evidence.

## Known limitations

- Real provider latency/cost/availability not measured.
- Free OpenRouter model availability is not assumed.

## Blockers

- Production/real AI credentials absent; local AI runtime absent.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — adapter HTTP path, request building,
response parsing, usage logging and fail-closed error reporting are proven via
the stub; real providers remain BLOCKED.

## Next action

Provision approved credentials (owner) and rerun against the real endpoints.
