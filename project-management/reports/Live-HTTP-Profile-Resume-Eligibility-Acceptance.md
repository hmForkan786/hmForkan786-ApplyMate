# Live HTTP Profile → Resume → Eligibility Acceptance (2026-11-30)

## Verdict

**ACCEPTED (credential-free mock path), with documented limitations.**

The full web/API journey Profile → Resume Upload → Resume Analysis → Job
Eligibility Assessment → Evidence Review was executed over real HTTP with a
fresh synthetic job seeker, a synthetic DOCX CV and a synthetic job. The
credential-free mock analysis is explicitly labelled, extracts only text that is
actually present in the CV, and does not invent qualifications. Eligibility
evidence is now persisted with user/resume/analysis/job associations and
owner-scoped retrieval.

Real AI provider output, Gmail/employer communication, browser automation,
application submission and desktop/runtime infrastructure were **not** exercised
and remain outside this acceptance.

## Environment and isolation

- Acceptance root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\LiveHttp-ProfileEligibility-20261130-0b1c67c6e1`
  — confirmed not to exist before creation.
- Backend served from `backend\public` through
  `php -S 127.0.0.1:8095 -t backend\public backend\server.php`
  (PID 18532, loopback only). Health check returned 200.
- Disposable SQLite database in the acceptance root, migrated with env-only
  overrides (`APP_ENV=testing`, generated `APP_KEY`, `AI_DEFAULT_PROVIDER=mock`,
  `DB_CONNECTION=sqlite`, array cache, file sessions, log mailer).
- No `.env`, XAMPP/global config, Runtime Manager, installer or Windows service
  was changed or started.
- Port 8000 remained the pre-existing project-root PHP server (PID 18580); it
  was inspected only and was neither stopped nor restarted.
- Port 3306 remained listening but was never connected to, queried, migrated,
  seeded, truncated or modified.
- Ports 8093/8094 were verified free and were not used. Port 8095 was free before
  use; after the run, PID 18532 was identity-verified and stopped, and 8095 was
  confirmed free again.
- Synthetic identifiers only: two `.invalid` test users, one synthetic CV, one
  empty CV, one synthetic job. No real CV, Gmail OAuth, real AI credential,
  email, browser automation or application submission was used.
- No password, session token, CSRF token, `APP_KEY` or secret is present in the
  evidence JSON or this report.

## Implemented changes

| File | Change | Reason |
|---|---|---|
| `backend/app/Services/Ai/Providers/MockProvider.php` | Added strict resume-analysis JSON shape with deterministic extraction from explicit CV labels, `analysis_mode`, `provider_note`, `missing_info`, and no inferred qualifications | The default mock provider previously returned no usable resume-analysis structure, so the credential-free journey could not be accepted |
| `backend/app/Services/ResumeAnalysisService.php` | Parses mock provenance keys and persists `generated_by_provider`, `generated_by_model`, `is_mock` | Users must be able to distinguish mock placeholder analysis from real AI output |
| `backend/app/Models/ResumeAnalysis.php` | Added provenance fields to fillable/casts | Model/storage alignment |
| `backend/database/migrations/2026_11_30_070000_add_provenance_to_resume_analyses.php` | New nullable provider/model columns, boolean `is_mock`, index | Schema for provenance |
| `backend/app/Http/Controllers/Api/V1/ResumeController.php` | Verifies DOCX OOXML structure when PHP `fileinfo` reports `application/zip`; keeps extension + MIME checks | A real DOCX was rejected as `application/zip`, a demonstrated upload defect |
| `backend/app/Services/JobMatchingService.php` | Optional explicit analysis snapshot override | Ensures eligibility evidence uses the exact selected resume analysis, not an unrelated later record |
| `backend/database/migrations/2026_11_30_070100_create_eligibility_assessments_table.php` | New `eligibility_assessments` table linking user, job, resume and analysis, with status/score/data/provenance | Turns in-memory eligibility into reviewable persisted evidence |
| `backend/app/Models/EligibilityAssessment.php` | New owner-scoped model with JSON casts and relations | Persistence model |
| `backend/app/Services/EligibilityAssessmentService.php` | Deterministic assessment creation, ownership guard, analysis requirement, evidence policy provenance | Reuses `JobMatchingService`; excludes AI suggestions from eligibility claims |
| `backend/app/Http/Controllers/Api/V1/EligibilityAssessmentController.php` | `POST`/`GET /jobs/{job}/eligibility` and `GET /eligibility-assessments/{id}` with 403 isolation and 404 for no own record | Live HTTP creation and evidence review |
| `backend/routes/api.php` | Registered the authenticated eligibility routes | HTTP surface |
| `frontend/src/pages/Profile.vue` | Amber mock-analysis badge showing provider/model and a verification warning | Prevents mock output from being mistaken for real AI assessment |
| `backend/tests/Feature/Profile/ProfileResumeEligibilityEvidenceTest.php` | Focused gap tests for upload validation, ownership, extraction, provenance, unknown handling, persistence and cross-user isolation | Regression coverage for demonstrated gaps |

All pre-existing uncommitted/untracked work was preserved. Nothing was staged,
committed, pushed or destructively reset.

## Automated verification

- Focused new suite: **4 tests / 73 assertions PASS**.
- Affected regression suites (`tests/Feature/Profile`, `ResumeAnalysis`, `Jobs`,
  `ApplicationPreparation`, `Documents`): **81 tests / 616 assertions PASS**.
- Frontend production build (`npm run build` from `frontend\`): **exit 0**.
- Prior saved-search evidence was not overwritten and its accepted tests were
  not rerun because no related source changed.

## Live HTTP evidence

Evidence file:
`...\LiveHttp-ProfileEligibility-20261130-0b1c67c6e1\evidence\live-http-profile-eligibility-evidence.json`

Supporting artifacts in the same `evidence\` directory: acceptance script,
synthetic DOCX generator, read-only DB query script, synthetic CV, empty CV,
invalid text upload, and server PID file. The first diagnostic root
`LiveHttp-ProfileEligibility-20261130-ecb3b8640f` was preserved after an aborted
CSRF-after-register attempt; it is not used as acceptance evidence.

The accepted run captured **43 steps** (42 HTTP steps including the built SPA
bundle, plus 1 clearly labelled read-only CLI DB query). Expected negative HTTP
states were asserted: 422 for invalid/empty/analysis-not-ready cases, 403 for
cross-user access, and 404 for another user's missing evidence.

### Verified journey

- Sanctum CSRF cookie + register/logout/login sessions for two synthetic users;
  CSRF token refreshed after session regeneration.
- Profile GET/update and education/experience/skills persist, verified by a
  second profile GET.
- Invalid `.txt` upload rejected with 422; empty DOCX upload accepted for
  storage but analysis correctly rejected with 422.
- Synthetic DOCX upload returned 201 with correct user association, original
  name, MIME and size; owner download returned 200.
- Extracted fields: skills `PHP`, `Laravel`, `MySQL`, `Docker`; education
  `BSc Computer Science | Synthetic University | 2019`; experience
  `Synthetic Systems | Backend Developer | 2020-2024`; achievement
  `Synthetic Cloud Certificate`; no `AWS` was invented.
- Analysis response and persisted record both showed
  `generated_by_provider=mock`, `generated_by_model=mock-model`, `is_mock=true`,
  `analysis_mode=mock`, explicit provider note, and verification notes.
- Latest/history analysis endpoints returned the same single persisted record.
- Synthetic job creation and HTTP job search returned the selected job; job
  detail exposed seven structured eligibility categories.
- Eligibility before analysis returned 422; after analysis, stored evidence was
  created with id 1, user 1, job 1, resume 2, analysis 1, score 84 and status
  `likely_ineligible`.
- Evidence review showed matched skills `PHP`, `Laravel`, `Docker`; missing
  required skill `AWS`; required-skills status `missing` with AWS in the
  evidence text; education `met`/`inferred`; experience `met`; language
  `unknown`; and a non-empty reason for the conservative summary.
- Provenance on the stored evidence explicitly stated that profile fields and
  resume-analysis extracted fields are used, AI suggestions are excluded, and
  unevidenced requirements are missing/unknown rather than confirmed.
- Latest and by-id evidence retrieval succeeded for the owner. Cross-user
  checks returned 403 for by-id evidence and resume-analysis start, 403 for
  eligibility creation with another user's resume, and 404 for the other
  user's latest evidence.
- The served production `Profile-*.js` bundle returned 200 and contained the
  mock-analysis badge text.
- Read-only DB evidence confirmed 2 users, 2 resumes, 1 resume analysis and 1
  eligibility assessment with the expected associations.
- Log scan found no mail transport attempt; no send/deliver/email or
  application-submission endpoint was invoked.

## Status matrix

| Capability / requirement | Implemented | Automated Tested | Live Tested | Accepted | Blocked | Not Tested |
|---|---|---|---|---|---|---|
| Profile personal info, skills, education, experience | Yes | Yes | Yes | Yes | — | Desktop UI |
| Resume upload validation, storage, owner download/delete | Yes | Yes — including DOCX MIME fix | Yes | Yes | — | PDF upload in this milestone |
| DOCX text extraction and structured mock analysis | Yes | Yes | Yes, mock only | Yes, credential-free path | Real AI credentials unavailable | Real provider output quality |
| Unknown/unverified handling and no fabricated qualifications | Yes | Yes | Yes | Yes | — | Human verification of synthetic CV facts |
| Provider/model/mock provenance and UI warning | Yes | Yes | Yes via API + served bundle | Yes | — | Browser DOM interaction |
| Persisted, explainable eligibility evidence | Yes | Yes | Yes | Yes | — | UI panel reading the stored endpoint |
| Cross-user isolation | Yes | Yes | Yes — all expected 403/404s | Yes | — | Admin role bypass paths |
| Gmail/employer communication and application submission | Existing, not changed | Prior automated evidence only | No | No | Owner OAuth approval required | Live send and submission |
| Browser automation / desktop / runtime infrastructure | No change | Prior evidence only | No | No | Existing Stage G, Chromium/WebView2 and installer gates | All live desktop paths |

## Limitations

1. `MockProvider` performs deterministic extraction from explicit CV labels. It
   is a credential-free wiring aid, not a real AI assessment.
2. Eligibility evidence retrieval was verified at API level. `Jobs.vue` still
   computes a fresh assessment on job detail and does not yet render the stored
   evidence endpoint; this is the next small product gap.
3. The first diagnostic attempt aborted at a 419 because the acceptance client
   did not refresh CSRF after registration. This was an acceptance-harness
   correction, not a product defect; the preserved root was not reused.
4. No real job board, real CV, Gmail OAuth, browser DOM, real email, application
   submission, auto-send, Runtime Manager, installer or Stage G work was used.

## Next milestone recommendation

Wire the already-accepted stored eligibility evidence into the Jobs evidence
review panel and re-run the frontend build plus a short credential-free HTTP
check of the new panel/API. Keep real AI, Gmail OAuth, browser automation,
desktop/runtime infrastructure, auto-send and auto-submit outside scope until
their existing owner gates are explicitly reopened.
