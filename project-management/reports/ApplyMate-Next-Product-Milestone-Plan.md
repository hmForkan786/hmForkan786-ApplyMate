# ApplyMate — Next Product Milestone Plan

## Selected milestone

**Credential-free core-journey acceptance: Discover → Assess → Prepare → Approve → Export.**

Why selected: it targets the original product mission (help a job seeker find,
assess and prepare international applications), uses only already-implemented
capabilities, needs no owner credentials, does not touch runtime infrastructure,
and closes the documented gap F5 ("end-to-end workflow with a real HTTP AI
provider path" — use the local mock provider instead). It is a user-facing
product milestone, not infrastructure work.

## 1. Current implementation

- `JobImportService` + 6 adapters, dedup keys and source health; `GET /api/v1/jobs`.
- `JobMatchingService` and `GET /api/v1/jobs/{id}` / `/recommended` with
  evidence-based eligibility (met/missing/unknown, no fabrication).
- `ApplicationPreparationService` (mock AI provider available via
  `AiProviderFactory::make('mock')`), `ApplicationReadinessService`,
  `ApplicationWorkflowService`.
- `ApplicationExecutionService::confirm()` requires explicit user confirmation
  **and** user-supplied evidence; no automatic submission and no email sending.
- `DocumentExportService` exports cover letter and resume as PDF/DOCX.
- Frontend pages `Jobs.vue`, `Recommended.vue`, `Applications.vue` already call
  the matching, readiness, workflow, preparation, execution and export APIs.

## 2. Specific missing functionality

There is no single focused acceptance that proves the whole chain works with a
local, deterministic job source and the mock AI provider: existing tests cover
the stages in isolation (49 import, 44 discovery/matching/eligibility, 38
application/readiness/workflow/execution, 7 export), and the earlier
end-to-end report used provider-dependent paths. The journey-level evidence,
including the "missing/unknown evidence" display and the explicit approval
gate, has not been captured in one run.

## 3. Files/modules likely involved

- `backend/tests/Feature/Jobs/` — new journey-level feature test (new file,
  no existing test modified unless a defect is proven).
- `backend/app/Services/JobImport/`, `JobListing`, `JobMatchingService`,
  `ApplicationPreparationService`, `ApplicationReadinessService`,
  `ApplicationWorkflowService`, `ApplicationExecutionService`,
  `DocumentExportService` — used as-is; edit only for a proven defect.
- `frontend/src/pages/Jobs.vue`, `Recommended.vue`, `Applications.vue`,
  `services/job.ts`, `services/application.ts` — used as-is; minimal UI change
  only if the journey exposes a missing/ambiguous control.
- `backend/database/factories` / fixtures — synthetic job + profile only.

## 4. Dependencies

- Existing Laravel test DB and migrated schema.
- Existing `mock` AI provider (no credentials, no paid calls).
- Existing PHP/Composer and frontend toolchain already in the repository.
- No Runtime Manager, NSIS, Chromium, Gmail OAuth or Windows installer changes.

## 5. Implementation steps

1. Add one journey-level feature test that: imports a synthetic local job,
   verifies dedup on re-import, logs in a synthetic user with profile skills,
   requests job detail and recommendations, asserts eligibility statuses
   (met/missing/unknown) and no fabricated claims, creates an application,
   prepares materials with the mock provider, checks readiness/workflow,
   rejects confirmation without explicit approval/evidence, then confirms with
   explicit approval + evidence and exports PDF/DOCX.
2. Run only that focused test, then the affected existing feature suites
   (`Feature/Jobs`, `Feature/Applications`, `Feature/Documents`).
3. If a defect is found, apply the smallest source fix with a documented reason
   and a focused regression test; otherwise no product source change is made.
4. Optionally exercise the same journey against a local Laravel dev server with
   synthetic data and record HTTP status codes (no external network).

## 6. Focused automated tests

- New: `Feature/Jobs/CoreJourneyAcceptanceTest.php` (journey assertions above).
- Re-run only: `Feature/Jobs`, `Feature/Applications`, `Feature/Documents`,
  `Feature/ApplicationPreparation`.
- No need to re-run Workstream 1 build/install/runtime tests; they are unchanged.

## 7. Acceptance criteria

- Synthetic job imported twice → one listing, duplicate_count = 1.
- Eligibility contains at least one `met`, one `missing` and one `unknown`
  category derived from supplied evidence only.
- Preparation produces cover-letter content via the mock provider.
- Confirmation **without** `explicit_user_confirmation` or evidence is refused;
  no status becomes `submitted_confirmed`.
- Confirmation **with** explicit approval + evidence records
  `submitted_confirmed` and an audit event.
- PDF starts `%PDF`; DOCX starts `PK`; no secret or real user data appears in
  logs, responses or artifacts.

## 8. Risks and limitations

- Mock AI output is deterministic/low-fidelity; it proves wiring, not quality.
- No real job site, real Gmail or actual application submission is exercised.
- Desktop execution remains BLOCKED by Workstream 1 Stage G; this milestone is
  web/API-level until that owner decision is made.
- Existing duplicate frontend source trees (`resources/js`, `backend/resources/js`)
  are stale; the packaged build comes from `frontend/src`. Keep using
  `frontend/src` to avoid regression.

## Next concrete milestone after this one

Once core-journey acceptance is recorded, select the highest-value remaining
product gap from `ApplyMate-Product-Roadmap-Current-State.md` — likely the
live browser-automation journey only after Chromium/WebView2 owner gates close,
otherwise a deterministic saved-search alert and follow-up workflow acceptance.

---

## Dated addendum 2026-11-29 — plan executed, next recommendation

The previously selected "credential-free core journey" milestone is complete:
feature-level acceptance, live HTTP acceptance and PDF/DOCX content checks all
recorded. The follow-on saved-search/alert/follow-up-draft milestone is also
implemented and automated-tested.

Next recommendation: **live HTTP verification of the saved-search/alert/
follow-up workflow** using a disposable SQLite database and synthetic user,
including ownership 403s, dedup counts and draft-only state. Then, only after
owner Gmail OAuth credentials are approved, the employer-communication
classification and follow-up workflow. Do not add auto-send or auto-submit.

---

## Dated addendum 2026-11-30 — saved-search live HTTP milestone executed

The previously recommended live HTTP verification of saved search → alert →
follow-up draft is complete and accepted with one documented limitation: alert
generation is scheduler/service-driven, so it was executed through the existing
service against the same disposable SQLite database rather than over HTTP.
All other steps were real HTTP requests. Evidence:
Live-HTTP-Saved-Search-Alert-Followup-Acceptance.md.

Next recommendation: **credential-free live HTTP acceptance of Profile → Resume
Analysis → Eligibility evidence** using a fresh synthetic user and disposable
database. Defer employer communication until Gmail OAuth owner approval exists;
do not reopen Runtime Manager/installer/Stage G work, browser automation gates,
auto-send or submission automation.

---

## Dated addendum 2026-11-30 — profile/resume/eligibility milestone executed

The recommended credential-free live HTTP milestone is complete and accepted
with documented limitations. Evidence:
`Live-HTTP-Profile-Resume-Eligibility-Acceptance.md`. Mock analysis is explicitly
labelled and extracts only explicit CV text; eligibility evidence is persisted,
explainable and owner-isolated. Focused 4 tests / 73 assertions, affected
regression 81 tests / 616 assertions and the frontend build all passed.

Next recommendation: **wire the persisted eligibility evidence into the Jobs
review panel**, then re-run the frontend build and a short credential-free HTTP
check of the panel/API. Keep real AI credentials, Gmail OAuth, browser
automation, desktop/runtime infrastructure, auto-send and auto-submit out of
scope until their owner gates are reopened.

---

## Dated addendum 2026-11-30 — Jobs evidence panel milestone executed

The recommended Jobs review panel milestone is complete and accepted with
documented limitations. Evidence:
`Jobs-Eligibility-Evidence-Review-Acceptance.md`.

- Implemented: `frontend/src/types/eligibility.ts`,
  `frontend/src/services/eligibility.ts` and a read-only `Jobs.vue` panel.
  The panel uses only `GET /api/v1/jobs/{id}/eligibility`.
- Automated: `npm run build` exit 0; strict `vue-tsc` passed. No frontend unit
  runner exists, so no component test was added.
- Live: 28 steps / 10 checks passed with a fresh synthetic user, DOCX CV, job
  and one-time evidence setup on a disposable SQLite database. Three panel
  GETs reused the same assessment; DB counts stayed at 1 assessment.
- Verified: empty 404, anonymous 401, cross-user 404/403, matched/missing/
  unverified distinctions, mock provenance, resume/analysis associations,
  timestamps, and the served Jobs bundle labels.
- Not tested: browser DOM interaction, real AI output, Gmail OAuth, real email,
  application submission, browser automation and desktop/runtime paths.

### Next recommendation

No further credential-free product gap remains in the roadmap. The next
milestone should be an **owner-gate decision**:

1. With Gmail OAuth owner approval, accept employer-communication
   classification/follow-up in live web scope, still without auto-send.
2. With Chromium/WebView2 approval, qualify browser automation before any
   desktop journey acceptance.
3. Keep Runtime Manager/installer/Stage G, auto-send and submission automation
   closed until explicitly reopened; regenerate stale installer evidence only
   after the SPA is frozen.

---

## Dated addendum 2026-11-30 — Gmail owner-gate milestone prepared; live blocked

The recommended owner-gate decision was checked against code and configuration.
Result: the Gmail gate is still closed, so the independent safe work was
completed and live acceptance was stopped before execution.

- Evidence: `Gmail-OAuth-Owner-Gate-Readiness.md` and
  `Gmail-OAuth-Security-Reacceptance.md`.
- Implemented: no source changes; readiness checklist and security control
  review derived from the existing Gmail integration.
- Automated tested: no relevant rerun. Existing `Feature/EmailMonitoring`
  evidence remains 12 passed / 56 assertions from Phase 6.16E; presence-only
  env/config checks found no Gmail credentials or redirect URI.
- Live tested: none. No OAuth authorization, token exchange/revoke, Gmail API
  read, sync, classification, association, correction or draft generation was
  performed against a real account.
- Accepted: readiness and code-level security review only.
- Blocked: missing OAuth client, exact `GMAIL_REDIRECT_URI` for SPA `/email`,
  consent screen, approved test Gmail account, `gmail.readonly` approval,
  testing/publishing decision and explicit live-execution approval.
- Not tested: real Google/Gmail behaviour, real history/rate-limit handling,
  real token lifecycle, browser DOM callback interaction and real mailbox
  content quality.
- `Gmail-Live-Integration-Acceptance.md` was intentionally **not created**
  because live acceptance was not authorized or completed.

### Next recommendation

No independent product milestone remains in the current roadmap after this
readiness/security package. Wait for an owner decision:

1. If the seven Gmail requirements are supplied and live execution is approved,
   run the credential-free-isolated live acceptance with no send permission and
   no application submission, then create
   `Gmail-Live-Integration-Acceptance.md`.
2. If Chromium/WebView2 provenance is approved, qualify browser automation
   before any desktop journey acceptance.
3. Keep Runtime Manager/installer/Stage G, auto-send and submission automation
   closed until explicitly reopened.

---

## Dated addendum 2026-11-30 — integration audit selects one final credential-free handoff

The ten-journey audit in
`ApplyMate-Product-Integration-Usability-Audit.md` found nine complete journeys
and one actual user-facing gap: a fresh SPA user cannot create stored
eligibility evidence. The backend endpoint and ownership controls already
exist; the frontend exposes only the read path.

### Selected milestone

**Explicit, user-initiated stored-eligibility-evidence creation for a job.**

Why selected: it is the only demonstrated barrier to completing the stored
evidence journey, needs no credentials, changes no backend authorization and
does not weaken the accepted read-only Jobs panel.

### Scope

- Keep `getLatestEligibilityEvidence()` and the panel GET-only.
- Add a narrow frontend `POST /jobs/{job}/eligibility { resume_id }` call.
- Offer a separate action from expanded job detail only when no stored evidence
  exists; choose one of the user's resumes with a completed analysis or route to
  Profile when none is available.
- Handle 201, 404 empty, 422 no completed analysis, 401/419 session expiry,
  403/404 access failures and generic errors.
- Never auto-create on GET/page load/analysis/export/application creation. No
  Gmail, browser automation, auto-send, auto-submit, runtime or installer work.

### Acceptance criteria

A fresh synthetic user with profile, analyzed resume and one job clicks the
explicit action once; POST returns 201; the existing panel GET returns the same
owner-scoped record; repeated GETs create no new row; mock provenance remains
visible; frontend build passes; no email or application submission occurs.

### Next recommendation after this milestone

Freeze credential-free product work. Only reopen Gmail OAuth after all seven
owner inputs and explicit live-execution approval exist; only qualify browser
automation after Chromium/WebView2 gates close. Keep Runtime Manager/installer/
Stage G, auto-send and submission automation closed.

---

## Dated addendum 2026-11-30 — selected handoff completed and accepted

`Explicit-Stored-Eligibility-Evidence-Creation-Acceptance.md` records the
completed milestone. The selected handoff is no longer pending.

### Outcome

- Explicit creation is available only from expanded job detail and only when a
  fresh GET says no evidence exists.
- Resume choices come from the signed-in user's `GET /profile/resumes`
  intersected with `GET /profile/resume-analysis/history` rows whose status is
  `completed`. No other user's resume or unanalyzed resume can be selected.
- Existing `POST /api/v1/jobs/{job}/eligibility` is reused unchanged.
- A single in-flight guard plus disabled button prevent accidental duplicate
  clicks; a pre-POST GET guards stale state; the backend append/latest-wins
  duplicate policy is unchanged.
- After 201, the SPA forces a GET through the unchanged read-only service and
  displays the persisted record in the existing panel. The panel contains no
  POST path.

### Evidence

- Focused backend suite: **13 tests, 238 assertions, OK**.
- `npm run build`: **PASS** with strict `vue-tsc`.
- Isolated live HTTP SQLite acceptance: **21 steps, 31/31 checks PASS**;
  final DB counts 2 users / 1 resume / 1 analysis / 1 assessment; one successful
  owner POST and no email, submission or export call.
- Dedicated server PID 10452 on verified-free port 8096 was stopped; port was
  free again. Ports 80/443, 8000 and 3306 remained unchanged and were inspected
  only.

### Final decision

No next credential-free product milestone is justified. The next milestone must
be an owner-gate decision: Gmail live OAuth only after the seven owner inputs
and explicit approval, or browser automation only after Chromium/WebView2 and
Stage G gates are reopened. Runtime Manager/installer/Stage G, auto-send and
submission automation remain closed.

---

## Dated addendum 2026-11-30 — Google Cloud owner setup staged, not completed

The next owner-gated milestone is now **Complete Google Cloud Gmail OAuth setup
and live-readiness verification**, documented in:

- `Gmail-OAuth-Callback-Configuration.md`
- `Gmail-OAuth-Google-Cloud-Setup-Guide.md`
- `Gmail-OAuth-Google-Side-Configuration-Acceptance.md`

### Current decision

**BLOCKED — OWNER INPUT REQUIRED.** This is not a PASS and is not ready for live
OAuth.

### Verified application-side facts

- Google redirect target is the SPA `/email` route; the backend API callback is
  `POST /api/v1/email/oauth/callback` and receives manual `code`/`state` from the
  page.
- `GMAIL_REDIRECT_URI` is mandatory and is sent verbatim in authorization and
  token exchange; exact match is required.
- Existing read-only scope, state protection, encrypted token storage, revoke
  and read-only Gmail client remain unchanged.

### Next owner stage only

1. Confirm the stable application origin and same-origin/split-origin decision.
2. Use `<stable-origin>/email` as the exact redirect URI.
3. Complete Google Cloud project, Gmail API, consent screen, read-only scope,
   Web OAuth client and dedicated test-account steps from the setup guide.
4. Configure the three existing env keys locally through a secure method; never
   paste secrets into ChatGPT, Git, logs or reports.
5. After all gates pass and presence-only/consistency verification succeeds,
   send `START LIVE GMAIL OAUTH ACCEPTANCE`.

Until then, do not generate an authorization URL, request tokens, connect to
Gmail, read mailbox content or revoke credentials. Live acceptance remains
**NOT ACCEPTED**.

---

## Dated addendum 2026-11-30 — architecture compatibility closed; hosting remains owner-gated

The local-first/hosting-ready compatibility task is documented in
`ApplyMate-Local-First-Hosting-Ready-Architecture.md`.

### Outcome

- No new product development phase was opened. Existing Laravel 12, Vue 3, Vite,
  Sanctum, Gmail read-only integration and Tauri/Runtime Manager design were
  preserved.
- Centralized frontend API configuration and environment-driven trusted hosts
  close the two concrete compatibility gaps found in source.
- Production same-origin deployment is ready to be completed by configuration
  and deployment work once the owner supplies the domain. No domain was invented.

### Next sequence after this task

1. Owner supplies the production domain and hosting origin.
2. Configure `APP_URL`, `APP_TRUSTED_HOSTS`, `SANCTUM_STATEFUL_DOMAINS`, session
   cookies and backend secrets for that exact origin.
3. Build the frontend with `VITE_API_URL` empty and deploy `backend/public` with
   SPA history fallback that excludes API/Sanctum/build/storage prefixes.
4. Re-run focused hosting acceptance; do not claim production PASS offline.
5. Keep Gmail live OAuth blocked until its separate owner gates and the exact
   `START LIVE GMAIL OAUTH ACCEPTANCE` phrase are received.
6. Keep Runtime Manager/installer/Stage G, browser automation, auto-send and
   submission automation unchanged.

---

## Dated addendum 2026-11-30 — dedicated Saved Jobs page completed; next selection

The previously open "dedicated Saved Jobs page" gap is now implemented and
accepted. Evidence: `Saved-Jobs-Page-Acceptance.md`.

### Outcome

- `SavedJobs.vue`, `/saved-jobs` and a sidebar entry close the long-standing
  Phase 6.9/6.11 limitation using the existing owner-scoped saved-job API.
- Automated: 1 focused test / 21 assertions and strict frontend build PASS.
- Live: 21 steps / 14 checks on isolated SQLite HTTP, including newest-first
  feed, SPA route, owner isolation and bookmark-only removal.
- No application, e-mail, Gmail, AI provider, browser, desktop or installer
  behaviour was changed or invoked.

### Next milestone

**Explicit saved-search alert check now.** Add a single authenticated
`POST /api/v1/saved-searches/{savedSearch}/check` action that reuses
`SavedSearchAlertService::processSearch()`, returns the created in-app alert
count and updated watermark, and is callable from the Saved Searches page.

Acceptance criteria: owner-only access; disabled-alert or policy decision made
explicit; synthetic new jobs produce alerts once; repeat checks produce zero
duplicates; no e-mail, push, auto-send or application submission; focused tests
and isolated live HTTP acceptance pass. Gmail OAuth, Chromium/WebView2,
Runtime Manager/installer/Stage G, auto-send and submission automation remain
closed until separately reopened by the owner.

---

## Dated addendum 2026-11-30 — saved-search check now completed; next selection

The explicit saved-search alert check was implemented and accepted. Evidence:
`Saved-Search-Manual-Alert-Check-Acceptance.md`.

### Outcome

- `POST /api/v1/saved-searches/{savedSearch}/check` is authenticated,
  owner-scoped and a direct wrapper around
  `SavedSearchAlertService::processSearch()`; it returns the exact created-alert
  count from the service.
- `SavedSearches.vue` has a per-search `Check Now` action with loading locking,
  explicit zero-result and error states, and refreshes of the existing
  saved-search and unread-alert APIs.
- Automated: 8 focused tests / 46 assertions and 27-test affected regression
  PASS; strict frontend build PASS.
- Live: 25 steps / 34 checks on isolated SQLite HTTP; first check `2`, repeat
  `0`, correct dedup keys, no application and no mail log.
- Disabled searches return `422` instead of silently generating alerts.
  Cross-user remains `403`; unknown id `404`; anonymous `401`; service failures
  are safe `500`/`503` without leaking exception details.
- No email, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Dedicated notification inbox.** Add an authenticated `/notifications` page
using the existing `GET /api/v1/notifications` and
`PATCH /api/v1/notifications/{id}/read` endpoints. It should show the alerts
created by Check Now, mark individual/all notifications read, and give the
existing Settings link a working destination. Keep it in-app only: no new
notification system, no delivery channel, no Gmail, no application submission
and no owner-gated dependency.

---

## Dated addendum 2026-11-30 — notification inbox completed; next selection

The dedicated notification inbox was implemented and accepted. Evidence:
`Notification-Inbox-Acceptance.md`.

### Outcome

- `/notifications` is an authenticated route backed only by the existing
  owner-scoped list (20/page), unread-count, individual read and read-all APIs.
  No backend source, migration or duplicate notification persistence was added.
- The page shows saved-search alerts with title, message, time, related job
  detail, Read/Unread state, individual/all read actions, pagination, empty and
  error/retry states, and refreshes the unread count after reads.
- The sidebar has one explicit inbox link plus "Open inbox" in the existing
  notification dropdown; the existing unread badge stays authoritative. The
  Settings card now resolves to the inbox instead of the SPA catch-all.
- Automated: 9 focused tests / 58 assertions and 35-test affected regression
  PASS; strict frontend build PASS (171 modules).
- Live: 34 steps / 66 checks on isolated SQLite HTTP. Check Now created 22
  alerts, the inbox paged 20 + 2, unread moved 22 → 21 → 0, cross-user `403`,
  anonymous `401`, invalid id `404`, other-user inbox empty, SPA route and built
  assets present, zero applications and no mail log.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Stable job-detail/deep link.** Add an authenticated `/jobs/:id` route and
update the notification "Open job" action plus the sidebar's "Open matching
job" action to target the exact job listing rather than a title-filtered Jobs
page. This remains credential-free and does not reopen blocked workstreams.

---

## Dated addendum 2026-11-30 — job details deep-link completed; next selection

The job details deep-link was implemented and accepted. Evidence:
`Job-Details-Deep-Link-Acceptance.md`.

### Outcome

- `/jobs/:id` is an authenticated route backed by the existing
  `GET /api/v1/jobs/{id}` API. No backend source, migration or duplicate job
  system was added.
- `JobDetails.vue` shows exact job data, Save/Unsave, safe apply link,
  deterministic match and GET-only stored eligibility evidence review/creation.
  It has loading, not-found, unauthorized and API-error states.
- Notifications, Saved Jobs and Discover Jobs now navigate to the exact job
  route instead of title filters.
- Automated: 22 focused backend tests / 231 assertions and strict frontend build
  PASS (173 modules).
- Live: 19 steps / 22 checks on isolated SQLite HTTP, including exact payload,
  Save/Unsave, invalid id `404`, anonymous `401`, SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Track application from Job Details.** Add an explicit action on
`/jobs/:id` that creates a draft application via the existing application
endpoints, preserving 409 duplicate handling and no automatic submission.
Keep it credential-free and in-app only.

---

## Dated addendum 2026-11-30 — explicit application tracking completed; next selection

The explicit application tracking milestone was implemented and accepted.
Evidence: `Explicit-Application-Tracking-Acceptance.md`.

### Outcome

- `/jobs/:id` now has a confirmed "Track Application" action using the existing
  `POST /api/v1/applications` API. No backend source, migration or duplicate
  application system was added.
- Tracking creates a `draft` application only. Duplicate tracking returns `409`
  and displays the existing application. The page links to `/applications`.
- Invalid/missing job ids return `422`; anonymous tracking returns `401`;
  cross-user application access returns `403`. Job details remain usable after
  API failure.
- Automated: 14 focused backend tests / 116 assertions and strict frontend build
  PASS (173 modules).
- Live: 21 steps / 24 checks on isolated SQLite HTTP, including `201` first
  track, `409` duplicate, cross-user `403`, anonymous `401`, validation `422`,
  SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application status controls on Job Details.** Add explicit status transition
actions on `/jobs/:id` using the existing
`PATCH /api/v1/applications/{id}/status` endpoint, with confirmation and
validation, while preserving all existing lifecycle rules and no automatic
submission.

---

## Dated addendum 2026-11-30 — application status management completed; next selection

The application status management milestone was implemented and accepted.
Evidence: `Application-Status-Management-Acceptance.md`.

### Outcome

- `/jobs/:id` now offers all values from `Application::STATUSES` and updates via
  the existing `PATCH /api/v1/applications/{id}/status` API. No backend source,
  migration or lifecycle rule was changed.
- Valid owner update returned `200`, persisted `applied` and set `applied_date`.
  Invalid status returned `422`; cross-user returned `403`; anonymous returned
  `401`; missing application returned `404`.
- Automated: 9 focused backend tests / 35 assertions and strict frontend build
  PASS (173 modules).
- Live: 21 steps / 21 checks on isolated SQLite HTTP, including persisted
  status, invalid/cross-user/anonymous/missing handling, SPA route and built
  assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application lifecycle notes and materials on Job Details.** Add explicit
editing of notes, cover letter, resume, follow-up and interview fields on
`/jobs/:id` using the existing `PATCH /api/v1/applications/{id}` endpoint,
with confirmation and validation, while preserving all existing lifecycle
rules and no automatic submission.

---

## Dated addendum 2026-11-30 — application notes and materials completed; next selection

The application notes and materials milestone was implemented and accepted.
Evidence: `Application-Notes-and-Materials-Acceptance.md`.

### Outcome

- `/jobs/:id` now edits notes, cover letter, resume association, follow-up
  date, interview date/time, interview notes, source and external application
  URL through the existing `PUT /api/v1/applications/{id}` API. No backend
  source or schema was changed.
- Supported fields persisted and reloaded. Empty notes became `null`. Invalid
  external URL returned `422`; cross-user returned `403`; anonymous returned
  `401`. Application status remained `draft`.
- Automated: 9 focused backend tests / 35 assertions and strict frontend build
  PASS (173 modules).
- Live: 21 steps / 29 checks on isolated SQLite HTTP, including persisted
  fields, empty notes, invalid/cross-user/anonymous handling, SPA route and
  built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application preparation and execution assistant on Job Details.** Add explicit
controls for preparation, readiness and manual execution guidance on
`/jobs/:id` using the existing preparation and execution endpoints, with
confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application preparation and execution assistant completed; next selection

The application preparation and execution assistant milestone was implemented
and accepted. Evidence:
`Application-Preparation-and-Execution-Assistant-Acceptance.md`.

### Outcome

- `/jobs/:id` now loads/generates AI preparation, displays mock-draft and
  provider/model provenance, saves preparation content/notes, loads and updates
  deterministic readiness, and displays existing execution assistance state.
- `POST /execution/prepare` is intentionally not called because it can queue
  browser-worker activity.
- Automated: 29 focused backend tests / 244 assertions and strict frontend build
  PASS (173 modules).
- Live: 25 steps / 32 checks on isolated SQLite HTTP, including preparation
  creation, reload, save, readiness, cross-user and anonymous authorization,
  SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application document export and resume management on Job Details.** Add
explicit controls for cover-letter/resume export and resume association on
`/jobs/:id` using the existing export and resume endpoints, with confirmation
and no automatic submission, while preserving all existing lifecycle rules.

---

## Dated addendum 2026-11-30 — application document export and resume management completed; next selection

The application document export and resume management milestone was implemented
and accepted. Evidence:
`Application-Document-Export-and-Resume-Management-Acceptance.md`.

### Outcome

- `/jobs/:id` now lists owned resumes, associates an owned resume with an
  application, rejects foreign resumes, and exports cover-letter/resume PDF and
  DOCX through the existing endpoints. No backend code or storage behaviour was
  changed.
- Automated: 16 focused backend tests / 53 assertions and strict frontend build
  PASS (173 modules).
- Live: 28 steps / 30 checks on isolated SQLite HTTP, including owned/foreign
  resume association, resume ownership isolation, four export formats,
  cross-user and anonymous export rejection, SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application workflow orchestration on Job Details.** Add explicit guided
application steps on `/jobs/:id` using the existing workflow endpoint, with
confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application workflow orchestration completed; next selection

The application workflow orchestration milestone was implemented and accepted.
Evidence: `Application-Workflow-Orchestration-Acceptance.md`.

### Outcome

- `/jobs/:id` now loads and displays the existing read-only workflow summary,
  including current stage, progress, step status and reasons. No backend source
  or lifecycle rule was changed.
- Automated: 29 focused backend tests / 244 assertions and strict frontend build
  PASS (173 modules).
- Live: 20 steps / 22 checks on isolated SQLite HTTP, including workflow before
  and after tracking, cross-user `403`, invalid job `404`, anonymous `401`, SPA
  route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application timeline and status history on Job Details.** Add read-only
visibility of application status history and lifecycle events on `/jobs/:id`
using the existing application detail endpoint, with no automatic submission.

---

## Dated addendum 2026-11-30 — application timeline and status history completed; next selection

The application timeline and status history milestone was implemented and
accepted. Evidence: `Application-Timeline-Status-History-Acceptance.md`.

### Outcome

- `/jobs/:id` now displays persisted `ApplicationStatusHistory` records in
  chronological order. No backend source or lifecycle rule was changed.
- Automated: 9 focused backend tests / 35 assertions and strict frontend build
  PASS (173 modules).
- Live: 20 steps / 25 checks on isolated SQLite HTTP, including persisted
  history count and ordering, cross-user `403`, anonymous `401`, missing
  application `404`, SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application follow-up and interview preparation on Job Details.** Add explicit
controls for follow-up drafts and interview preparation on `/jobs/:id` using
the existing follow-up and interview preparation endpoints, with confirmation
and no automatic submission, while preserving all existing lifecycle rules.

---

## Dated addendum 2026-11-30 — application follow-up and interview preparation completed; next selection

The application follow-up and interview preparation milestone was implemented
and accepted. Evidence:
`Application-Followup-Interview-Preparation-Acceptance.md`.

### Outcome

- `/jobs/:id` now supports follow-up draft generation/editing/saving and
  interview preparation generation/editing/saving through existing endpoints.
  No backend code was changed.
- Automated: 15 focused backend tests / 89 assertions and strict frontend build
  PASS (173 modules).
- Live: 26 steps / 40 checks on isolated SQLite HTTP, including follow-up
  draft generation/save/reload, interview preparation generation/save/reload,
  cross-user and anonymous authorization, invalid date handling, SPA route and
  built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application execution evidence and manual submission confirmation on Job
Details.** Add explicit controls for recording execution outcomes on `/jobs/:id`
using the existing execution endpoints, with confirmation and no automatic
submission, while preserving all existing lifecycle rules.

---

## Dated addendum 2026-11-30 — application execution evidence and manual confirmation completed; next selection

The application execution evidence and manual confirmation milestone was
implemented and accepted. Evidence:
`Application-Execution-Evidence-Manual-Confirmation-Acceptance.md`.

### Outcome

- `/jobs/:id` now displays execution status, manual requirements, recorded
  evidence, review notes and explicit outcome recording through existing
  execution endpoints. No backend code was changed.
- Automated: 19 focused backend tests / 142 assertions and strict frontend build
  PASS (173 modules).
- Live: 29 steps / 40 checks on isolated SQLite HTTP, including confirm without
  evidence, confirm with evidence, non-explicit confirmation, failed outcome,
  cross-user and anonymous authorization, SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

**Application analytics and reporting on Job Details.** Add explicit read-only
analytics and reporting controls on `/jobs/:id` using the existing analytics and
application data, with no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application analytics and reporting completed; next selection

The application analytics and reporting milestone was implemented and accepted.
Evidence: `Application-Analytics-Reporting-Acceptance.md`.

### Outcome

- The existing Analytics page and `/api/v1/analytics/applications` endpoint were
  verified. No backend source or schema was changed.
- Automated: 5 focused backend tests / 45 assertions and strict frontend build
  PASS (173 modules).
- Live: 19 steps / 40 checks on isolated SQLite HTTP, including aggregation,
  status distribution, date-range filtering, cross-user isolation, anonymous
  `401`, SPA route and built assets.
- No e-mail, push, Gmail, auto-send, submission, browser automation, Runtime
  Manager, installer or Stage G work was introduced.

### Next milestone

No new credential-free milestone is selected. Gmail live OAuth remains BLOCKED
until the owner sends `START LIVE GMAIL OAUTH ACCEPTANCE` with all required
inputs. Any further product work requires a separately approved scope.
