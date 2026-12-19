# Phase 6.15 — Gap Analysis

## Method

Every finding below is grounded in Stage 0 inspection of the actual repository
(`main @ a5c885b`), the executed baseline commands, or a read-only environment
probe. Findings are classified only as: Already implemented / Needs integration /
Needs testing / Needs remediation / Blocked / Not applicable.

No feature is treated as missing merely because a previous report did not test it.

## A. Cross-cutting findings

| # | Finding | Classification | Evidence |
|---|---|---|---|
| A1 | Laravel backend with 305 passing tests covering auth, jobs, applications, documents, AI, backup/restore, update/rollback | Already implemented | Stage 0 baseline |
| A2 | Vue 3 + TypeScript SPA builds to `backend/public/build` | Already implemented | `npm run build` PASS |
| A3 | Tauri shell exposes exactly six custom IPC commands and no plugin permissions | Already implemented | `src-tauri/src/lib.rs`, `capabilities/default.json` |
| A4 | Runtime Manager provides port planning for MariaDB/Laravel/Python, supervised queue worker + scheduler, authenticated named-pipe protocol | Already implemented | `runtime-manager/src/*`, 822 tests |
| A5 | Python worker (FastAPI + Playwright) starts via supported Uvicorn programmatic API, loopback-only | Already implemented | `worker/launcher.py`, 41 tests |
| A6 | Worker launcher tests started a real Uvicorn server and hung the suite | **Needs remediation** | Reproduced: live server on port 8100 during test run |
| A7 | Worker launcher tests did not patch the real launch surface | **Needs remediation** (same root cause as A6) | `test_launcher.py` patched `uvicorn.run` |
| A8 | `tauri.conf.json` has `bundle.active=false` and no icons, so `tauri build` produces no bundled installer | Needs integration (packaging decision) | `src-tauri/tauri.conf.json` |
| A9 | Project release path is the custom parameterised NSIS installer + staged payload, not the Tauri bundler | Already implemented (alternative pipeline) | `installer/ApplyMate-UserTest.nsi`, payload manifest |
| A10 | Payload `ApplyMate.exe` SHA-256 differs from current `src-tauri` release build | Needs testing / provenance note | `4985946…` vs source build hash |
| A11 | Desktop shell does not itself launch MariaDB/backend/worker; it dispatches `start`/`stop` to the Runtime Manager | Already implemented (by design); live integration needs testing | `lib.rs` helper_call, protocol allowlist |
| A12 | No frontend unit/component test runner is configured | Not applicable to current convention (build + live checks used) | No spec files / Vitest config |
| A13 | Rust build emits two `unused variable` warnings | Needs remediation (low, non-functional) | `cargo test` output |

## B. Stage 6.15A — Windows Desktop E2E

| # | Finding | Classification |
|---|---|---|
| B1 | Release shell binary exists and is produced by `cargo build --release --locked` | Already implemented |
| B2 | Current-source release build reproducibility vs payload binary | Needs testing |
| B3 | Launch against a disposable state dir, window identity, single-instance and shutdown behavior | Needs testing |
| B4 | Graceful error when Runtime Manager helper is unavailable | Already implemented (`helper unavailable: …`) / Needs testing |
| B5 | Full interactive UI E2E (click-through all pages) inside the Tauri window | Needs testing (no UI automation harness) |
| B6 | Windows reboot autostart | Not applicable (feature not implemented or claimed) |

## C. Stage 6.15B — Local Runtime Integration

| # | Finding | Classification |
|---|---|---|
| C1 | Three-service startup planning + queue/scheduler supervision | Already implemented |
| C2 | Live dependency-order startup against a fresh disposable install | Needs testing |
| C3 | Live failure scenarios (DB unavailable, port conflict, startup timeout, unexpected exit) | Needs testing (unit coverage exists) |
| C4 | Live queue dispatch + scheduler execution through the real Laravel stack | Needs testing |
| C5 | Full first-run provisioning against a new install root | Already implemented; needs testing |
| C6 | Port 3306 / protected state must never be used | Safety constraint applied to all tests |

## D. Stage 6.15C — Real Job Website Integration

| # | Finding | Classification |
|---|---|---|
| D1 | Six adapters (RSS, JSON, Greenhouse, Lever, Ashby, Workable) behind one contract | Already implemented |
| D2 | URL safety / SSRF guards | Already implemented (`UrlSafety.php`) |
| D3 | Live fetch from Greenhouse, Ashby, Workable public endpoints | Needs testing |
| D4 | Live normalization, dedup, persistence, frontend retrieval | Needs testing |
| D5 | Lever adapter live path (sample company returned 404) | Needs testing with a valid public company |
| D6 | Playwright Chromium discovery/launch/extraction lifecycle | Needs testing |
| D7 | Chromium vendor SHA-256 provenance | **Blocked** (no authoritative checksum source) |
| D8 | Bypassing CAPTCHA/auth/Cloudflare | Not applicable — prohibited |

## E. Stage 6.15D — AI Provider Integration

| # | Finding | Classification |
|---|---|---|
| E1 | Single `AiProvider` contract + factory for mock/openai/openrouter/ollama | Already implemented |
| E2 | Usage logging (`AiUsageLog`) with provider/model/duration/outcome | Already implemented |
| E3 | Secret masking in API responses | Already implemented (`maskedApiKey`) |
| E4 | OpenRouter live request | **Blocked** (no credentials in `backend/.env`; no paid requests authorized) |
| E5 | OpenAI live request | **Blocked** (no credentials) |
| E6 | Local AI (Ollama) live request | **Blocked** (nothing listening on 11434; no local model; host GPU is Intel UHD 630, not the assumed NVIDIA 8 GB) |
| E7 | Provider failure handling, redaction, fallback observability | Already implemented + Needs testing |
| E8 | Structured-output validation for preparation | Already implemented (`parseJson` rejects invalid JSON) |

## F. Stage 6.15E — AI Job Application Workflow

| # | Finding | Classification |
|---|---|---|
| F1 | Job matching/eligibility service | Already implemented |
| F2 | Readiness checklist service | Already implemented |
| F3 | Resume analysis + text extraction | Already implemented |
| F4 | Preparation generation, cover letter, document export (PDF/DOCX) | Already implemented |
| F5 | End-to-end workflow with a real HTTP AI provider path | Needs testing (local OpenAI-compatible stub, since real credentials are blocked) |
| F6 | User review/approval gate before any external submission | Already implemented (`ApplicationExecutionService` confirm) / Needs testing |
| F7 | Fabrication guard: AI output constrained and `missing_info` surfaced | Already implemented |

## G. Stage 6.15F — Application Management & Automation

| # | Finding | Classification |
|---|---|---|
| G1 | Application CRUD, status transitions, history, notes, analytics | Already implemented |
| G2 | Status transition validation | Already implemented (`ApplicationWorkflowService`/controller) / Needs testing live |
| G3 | Explicit-confirmation execution assistant | Already implemented / Needs testing |
| G4 | Browser task API + worker extraction | Already implemented / Needs testing live |
| G5 | Automatic form submission | Not applicable — prohibited |
| G6 | Reminder/follow-up generation | Already implemented |

## H. Stage 6.15G — Security, Reliability, Performance

| # | Finding | Classification |
|---|---|---|
| H1 | Sanctum auth + admin middleware on admin routes | Already implemented / Needs testing cross-user |
| H2 | Cross-user document/application isolation | Needs testing |
| H3 | SSRF/URL validation for imports | Already implemented |
| H4 | Upload validation/limits | Already implemented / Needs testing |
| H5 | Backup/restore/update compatibility regression check | Needs testing (Phase 6.14 closed; no rebuild) |
| H6 | Launch/startup/job-import/AI-request timings | Needs testing |
| H7 | Production Ed25519 trust | **Blocked** (owner gate) |
| H8 | NSIS code signing | **Blocked** (owner gate) |

## I. Stage 6.15H — Final Product Acceptance

| # | Finding | Classification |
|---|---|---|
| I1 | Disposable install/upgrade/rollback/uninstall already accepted in Phase 6.14 with 65/65 checks | Already implemented; no regression expected |
| I2 | Full installed-desktop product journey | Needs testing (with the blocked steps marked) |
| I3 | Master matrix / closure report | Needs testing (produced after evidence) |

## J. Production release gates

| Gate | Classification |
|---|---|
| 1 — Production Ed25519 trust | Blocked (owner) |
| 2 — NSIS code signing | Blocked (owner) |
| 3 — Elevated/admin install | Blocked (elevation not authorized) |
| 4 — WebView2 minimum version | Blocked (owner decision) |
| 5 — Chromium vendor SHA-256 | Blocked (no authoritative source) |
| 6 — Full desktop carry-forward E2E | Needs testing / partially blocked |

## Remediation performed as a direct result of this analysis

| Finding | Action | Status |
|---|---|---|
| A6/A7 | Rewrote `worker/tests/test_launcher.py` to patch `uvicorn.Config`/`uvicorn.Server`/`set_control_server`, assert loopback enforcement and exact kwargs, and never bind a port | Fixed; 41 tests pass in 0.534 s, port 8100 stays free |

No other code change is justified before live evidence is collected.
