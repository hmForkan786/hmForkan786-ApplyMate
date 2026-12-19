# Core Journey — Credential-Free Acceptance (2026-11-29)

## Implemented scope

Discover → Assess → Prepare → Approve → Export, using only existing modules.

### Smallest gap found and fixed

`MockProvider::chat()` returned plain text (`"Mock response to: …"`) while
`ApplicationPreparationService` requires strict JSON. Because `ai.default_provider`
is `mock`, the credential-free journey could not prepare an application at all.

| File | Change | Reason |
|---|---|---|
| `backend/app/Services/Ai/Providers/MockProvider.php` | Returns deterministic, valid JSON draft; empty user-specific arrays; explicit `missing_info`; cover letter clearly labelled "Mock-generated draft" | Fix the demonstrated defect without inventing qualifications |
| `backend/app/Services/ApplicationPreparationService.php` | Stores `generated_by_provider`, `generated_by_model`, `is_mock_draft` in preparation content | Users/UI must distinguish mock drafts from real AI output |
| `frontend/src/pages/Applications.vue` | Amber badge on mock-generated preparation panel | Clearly identify mock results in the user-facing review surface |
| `backend/tests/Feature/Jobs/CoreJourneyAcceptanceTest.php` | New end-to-end journey test (2 tests, 53 assertions) | Prove the complete chain with synthetic data only |

No Runtime Manager, installer, API contract, submission or email authorization
rule was changed. No external AI credential, Gmail OAuth or browser automation
was used.

## Journey evidence (automated HTTP-level)

1. **Discover** — synthetic RSS feed imported through
   `POST /api/v1/job-sources/{id}/import`; first import = 1 job, second = 0,
   `JobListing` count = 1 (dedup proven), normalized title/source URL asserted.
2. **Assess** — `GET /api/v1/jobs/{id}` returned `match.eligibility_assessment`
   with `met`/`missing`/`unknown` statuses only; `/jobs/recommended` returned
   data from profile skills (PHP, Laravel).
3. **Prepare** — `POST /api/v1/applications/{id}/preparation` succeeded with
   default mock provider; `is_mock_draft=true`, provider `mock`, empty
   `skills_to_highlight` and `experience_bullets`, non-empty `missing_info`.
   Readiness and workflow endpoints both returned 200 with checklist/steps.
4. **Approve** — `execution/prepare` succeeded with faked worker response;
   confirmation without explicit approval was refused; explicit approval without
   evidence was refused; explicit approval **with** user evidence produced
   `submitted_confirmed` with `user_reported_unverified` provenance. Application
   status was **not** auto-marked `applied`.
5. **Export** — cover-letter PDF begins `%PDF`; DOCX begins `PK`; ZIP archive
   `word/document.xml` contains "Mock-generated draft". `application_preparations`
   row links user, application and job listing.

Missing-profile test: preparation with no profile/mock draft still invents no
skills or experience and reports missing information.

## Automated test results

| Suite | Result |
|---|---|
| `CoreJourneyAcceptanceTest` | **OK — 2 tests, 53 assertions** |
| Affected regression: `Feature/Jobs`, `Feature/Applications`, `Feature/Documents`, `Feature/ApplicationPreparation` | **OK — 96 tests, 770 assertions** |
| Adjacent regression: `Feature/Ai`, `Feature/JobImport`, `Unit` | **OK — 85 tests, 471 assertions** |
| `npm run build` (`frontend/`) | **exit 0**, SPA chunk emitted |

## Status

- **Implemented:** yes — working code and focused tests.
- **Automated Tested:** yes — 183 tests / 1,294 assertions across focused and
  regression suites, plus frontend production build.
- **Live Tested:** no — verification used Laravel's test HTTP client, not a
  running browser session or the installed Windows desktop application.
- **Accepted:** credential-free journey at API/feature-test level.
- **Blocked:** real AI provider live capability (no credentials); Gmail live
  (OAuth owner gate); browser automation live (Chromium/WebView2 gates);
  desktop journey (Workstream 1 Stage G still BLOCKED).
- **Not Tested:** real browser UI interaction, real AI quality, real employer
  submission, installed-desktop journey.

## Limitations and residual risk

- Mock output is a deterministic placeholder; it proves wiring and honesty
  guards, not writing quality. It must never be described as real AI capability.
- The frontend build changed `backend/public/build` hashes. Previously qualified
  Workstream 1 installer/payload evidence is now stale for this source tree;
  a fresh build/installer qualification is required before any release.
- No application was submitted and no email was sent during this work.

## Next milestone recommendation

**Live local web-server journey verification** of the same five steps with a
synthetic user and local PHP server (HTTP status codes, UI-visible mock badge,
exported file opening), followed by the saved-search-alert + follow-up-draft
workflow acceptance. Both are product-level, credential-free and do not touch
runtime infrastructure.
