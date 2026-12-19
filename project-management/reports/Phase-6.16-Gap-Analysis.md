# Phase 6.16 — Gap Analysis

## Classification key

Already implemented / Automated tested / Live tested / Accepted /
Needs integration / Needs remediation / Missing / Blocked / Not tested /
Not applicable.

## A. Build & Desktop

| Finding | Classification |
|---|---|
| MSVC `cl.exe` absent | Blocked (owner/CI) |
| Tauri rebuild not reproducible locally | Blocked (depends on MSVC) |
| Desktop launch from prebuilt binary | Accepted (Phase 6.15A) |
| Full interactive Desktop E2E | Not tested |

## B. AI Providers

| Finding | Classification |
|---|---|
| Provider abstraction (4 providers) | Already implemented |
| Real OpenRouter live | Blocked (no credentials) |
| Real OpenAI live | Blocked (no credentials) |
| Local AI live | Blocked (no runtime/model; Intel GPU) |
| Provider switching/fallback | Needs testing (live) |

## C. Job Discovery

| Finding | Classification |
|---|---|
| 6 adapters | Already implemented |
| Greenhouse/Ashby live import | Live tested (950 jobs) |
| Workable live | Live tested (empty board) |
| Lever live | Not tested |
| Playwright live extraction | Not tested |
| Chromium vendor SHA-256 | Blocked |
| Country/location/industry filters | Needs integration review |

## D. Intelligent Matching

| Finding | Classification |
|---|---|
| Match score + eligibility + readiness | Already implemented |
| Resume analysis | Live tested (stub) |
| Job ranking/saved jobs | Already implemented |
| Fabrication guard in prompts | Already implemented |

## E. Application Workflow

| Finding | Classification |
|---|---|
| Preparation + cover letter + export | Live tested |
| Execution assistant + explicit confirm | Live tested |
| No auto-submission | Enforced |

## F. Email & Employer Communication

| Finding | Classification |
|---|---|
| Email/Gmail/OAuth integration | **Missing** (no controller/model/service/route/page) |
| Interview prep / follow-up drafts | Already implemented (manual) |

## G. Runtime & Reliability

| Finding | Classification |
|---|---|
| Runtime Manager (822 tests) | Automated tested |
| Full dependency-order live startup | Not tested |
| Failure scenarios live | Partially tested |

## H. Installer & Recovery

| Finding | Classification |
|---|---|
| NSIS compile + fresh install | Live tested (Phase 6.15H) |
| Upgrade/rollback live | Accepted (Phase 6.14) |
| Backup create+verify live | Live tested |

## I. Security & Performance

| Finding | Classification |
|---|---|
| Cross-user isolation | Live tested (403) |
| Admin gating | Live tested (403) |
| Production signing | Blocked |
| Code signing | Blocked |
| Elevated install | Blocked |
| WebView2 minimum | Blocked (owner decision) |
| Performance timings | Measured (Stage 6.15G) |

## J. Production Release Gates

All 8 gates remain open; see `Phase-6.16-Production-Release-Gates.md` (to be
created) and `Phase-6.15-Production-Release-Gates.md`.

## Verified gaps requiring implementation

1. Email monitoring integration (new, large, owner credentials required).
2. Country/location/industry job filters (review against existing
   `JobSearchCriteriaService`).
3. Lever live validation.
4. Playwright live extraction.
5. Full interactive Desktop E2E.

## Blocked items (owner)

1. MSVC build tools.
2. Real AI credentials.
3. Gmail OAuth app + test account.
4. Production signing identity + code-signing certificate.
5. Elevated test environment.
6. WebView2 minimum decision.
7. Chromium vendor checksum.
8. Lever public board slug.
