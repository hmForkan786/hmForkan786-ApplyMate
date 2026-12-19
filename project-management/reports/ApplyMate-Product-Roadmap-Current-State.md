# ApplyMate — Product Roadmap Current State (2026-11-29)

Audit basis: actual repository code, `backend/tests`, `frontend/src`, `worker/`,
`src-tauri/`, and existing project-management acceptance reports. Presence of a
page, class or old summary is **not** treated as acceptance. Statuses describe
evidence, not aspirations.

## Capability audit

| # | Capability | Implemented | Automated Tested | Live Tested | Accepted | Blocked | Not Tested |
|---|---|---|---|---|---|---|---|
| 1 | International job discovery & source integration | Yes — 6 adapters (`Lever`, `Greenhouse`, `Ashby`, `Workable`, `JsonApi`, `Rss`), `JobImportService`, `JobSourceController`, saved searches | Yes — `Feature/JobImport` 49, `Feature/Jobs` 44; Phase-6.8 287 tests | Yes — real Lever import + dedup proven (Phase-6.16C) | PASS WITH ACCEPTED LIMITATIONS | Chromium vendor SHA provenance; some public board slugs unavailable externally | Playwright live extraction |
| 2 | Job normalization, deduplication & source health | Yes — `url_hash`, `dedup_hash`, `JobListing::dedupHashFor`, health/status fields, `UrlSafety` | Yes — `JobImportTest` (duplicate categories, hash keys) | Yes — real Lever import with duplicate detection | PASS WITH ACCEPTED LIMITATIONS | none specific | cross-source dedup at scale |
| 3 | User profile & qualification management | Yes — `ProfileController`, `EducationController`, `ExperienceController`, models, `frontend/src/pages/Profile.vue` + `Preferences.vue` | Yes — `Feature/Profile` 12 | Yes — core workflow acceptance (Phase-6.15E / 6.16I) | PASS | none | real user data (synthetic only) |
| 4 | Eligibility assessment | Yes — evidence-based categories/statuses (met/missing/unknown), surfaced via `GET /api/v1/jobs/{id}`, `/recommended`, and persisted evidence in `Jobs.vue`; no fabrication guard | Yes — `Feature/Jobs/JobEligibilityAssessmentTest` 5; frontend build/bundle checks | Yes — mock-AI workflow + Jobs evidence panel HTTP | PASS WITH ACCEPTED LIMITATIONS | real AI provider credentials | complex real-world eligibility cases |
| 5 | AI job matching & ranking | Yes — `JobMatchingService`, `/jobs/recommended`, `Recommended.vue` (score, sponsorship, eligibility labels) | Yes — `Feature/Jobs/JobMatchingTest` 9 | Yes — mock provider; real providers blocked | PASS WITH ACCEPTED LIMITATIONS | real OpenAI/OpenRouter/Ollama credentials | ranking quality with a real provider |
| 6 | Resume/CV analysis & preparation | Yes — `ResumeAnalysisService`, `ResumeTextExtractor`, `ResumeAnalysisController`, tests + UI hooks | Yes — `Feature/ResumeAnalysis` 7 | Yes — Phase-6.15E workflow | PASS | none | large/real PDF corpus |
| 7 | Cover letter generation | Yes — `ApplicationPreparationService`, `DocumentExportService` (PDF + DOCX), export API | Yes — `Feature/Documents` 7, `ApplicationPreparationTest` 5 | Yes — Phase-6.15E (200, 7,508-byte DOCX) | PASS WITH ACCEPTED LIMITATIONS | real AI credentials for generation quality | independent human quality review |
| 8 | Application preparation & approval gate | Yes — `ApplicationWorkflowService`, `ApplicationReadinessService`, `ApplicationExecutionService::confirm()` requiring `explicit_user_confirmation` + evidence; never auto-submits | Yes — `Feature/Applications` 38 (workflow, readiness, execution) | Yes — Phase-6.15F review/confirm gate | PASS WITH ACCEPTED LIMITATIONS | none | real external submission (by design not automated) |
| 9 | Application tracking & history | Yes — `ApplicationController`, analytics, notifications, `Applications.vue`, `Analytics.vue` | Yes — `Feature/Applications` 38, `Feature/Notifications` 7 | Yes — Phase-6.15F | PASS | none | long-term data volume |
| 10 | Playwright browser automation | Yes — `worker/launcher.py`, `main.py`, `BrowserTaskController`, `RunBrowserTask`, UI page | Yes — `Feature/BrowserAutomation` 18 + python worker tests | **No** — Phase-6.16C explicitly "browser not tested" | NOT ACCEPTED | Chromium SHA provenance, WebView2 decision, Stage G runtime | live extraction on a real job site |
| 11 | Gmail OAuth & employer communication intelligence | Yes — `GmailOAuthService`, `GmailApiClient`, classification/follow-up services, `EmailMonitoring.vue`, 12 tests | Yes — `Feature/EmailMonitoring` 12 (mock Gmail); security review rechecked 2026-11-30 | **No** — live acceptance BLOCKED; owner gate rechecked and still closed | NOT ACCEPTED (live) | owner OAuth app + test account + scopes | real Gmail sync/classification |
| 12 | Windows desktop integration with product workflow | Yes — Tauri shell, Runtime Manager IPC, `HealthStatus.vue`, `runtimeLease.ts` | Yes — 2/2 installed-shell launch/shutdown, 586 Rust lib tests | Partial — Stage G reached `START_OK`/HTTP 200 but stop unverified | NOT ACCEPTED | Stage G residual (graceful shutdown, intermittent readiness) | full interactive desktop journey |

## Summary

- All 12 capabilities have real implementation and automated test coverage; none
  is accepted solely from a name or page.
- 9 capabilities are accepted with limitations in web/mock scope.
- 3 are not accepted for live use: browser automation, Gmail live, desktop journey.
- The most valuable *implementable* gap is not another feature: it is a single
  credential-free, end-to-end proof of the core job-seeker chain (discover →
  assess → prepare → explicit approval → export) before the desktop journey can
  be qualified.

## Next milestone

`ApplyMate-Next-Product-Milestone-Plan.md`: **Credential-free core-journey acceptance**.
No infrastructure, signing, OAuth or submission-automation work is included.

---

## Dated addendum 2026-11-29 — core journey milestone implemented

- The milestone plan's documented gap (credential-free preparation) was a real
  defect: MockProvider did not return JSON. Fixed, with mock-draft provenance
  stored in ApplicationPreparation and shown in Applications.vue.
- New CoreJourneyAcceptanceTest proves Discover → Assess → Prepare → Approve →
  Export end-to-end at the API/feature-test level with synthetic data.
- Test results: focused 2/53; affected regression 96/770; adjacent regression
  85/471; frontend production build exit 0. See
  Core-Journey-Credential-Free-Acceptance.md.
- Capability #8 (application preparation/approval) now has journey-level
  automated evidence; capabilities #1, #2, #4, #5, #7 also gain journey-level
  evidence. None of these become *live* accepted: browser/desktop remains untested.
- Capabilities #10, #11 and #12 remain unchanged: NOT ACCEPTED live, with the
  same owner/runtime blockers.
- Regression note: rebuilding the SPA changed `backend/public/build` hashes;
  Workstream 1 installer/payload evidence must be regenerated before release.

### Next milestone recommendation

Live local web-server verification of the five-step journey (synthetic user,
real HTTP requests, mock badge visible, exported files open), then the
saved-search-alert + follow-up-draft workflow. No infrastructure, OAuth,
signing or submission automation is included.

---

## Dated addendum 2026-11-29 — live HTTP journey + saved-search workflow

- **Live HTTP acceptance achieved** for Discover → Assess → Prepare → Approve →
  Export against a disposable SQLite-backed Laravel server on 8088; 19 HTTP
  steps all 200/201, mock provenance and amber badge verified, PDF/DOCX content
  opened and checked. See Live-HTTP-Core-Journey-Acceptance.md.
- **Saved-search workflow implemented and automated-tested**: new-job alerts
  carry job_listing_id, expose it through the notification API and UI, dedup
  is preserved; follow-up drafts now use the mock provider's correct JSON shape
  and are explicitly marked saved_draft / draft_only with sent_at=null.
  See Saved-Search-Alert-Followup-Draft-Acceptance.md.
- Capabilities #1, #2, #4, #5, #7, #8 now have live HTTP or journey-level
  evidence; #9 (tracking) and #3 (profile) remain accepted at earlier scope.
- Capabilities #10 (browser automation), #11 (Gmail live) and #12 (desktop)
  remain NOT ACCEPTED live with unchanged owner/runtime blockers.
- Regression after these changes: 150 tests / 984 assertions PASS plus focused
  4 tests / 37 assertions; frontend production build exit 0.
- Workstream 1 installer evidence remains stale because the SPA was rebuilt;
  requalification is still required before release (not performed here).

### Next milestone recommendation

Live HTTP verification of the saved-search → alert → follow-up workflow with a
disposable database, followed by the employer-communication workflow when Gmail
OAuth owner dependencies close. No infrastructure or auto-send work.

---

## Dated addendum 2026-11-30 — live HTTP saved-search workflow accepted

- The saved-search → alert → follow-up workflow now has live HTTP evidence for
  all user-facing steps against the product backend on an isolated loopback port
  with a fresh disposable SQLite database. See
  Live-HTTP-Saved-Search-Alert-Followup-Acceptance.md.
- Verified over real HTTP: synthetic registration, saved-search creation with
  explicit q/country/remote_type filters, filtered job discovery (2 matches,
  1 deliberate exclusion), notification listing with correct job_listing_id
  and dedup keys, alert-to-job navigation by id and title query, follow-up
  draft generation/edit/persist with saved_draft/draft_only/null sent_at,
  and four ownership 403s.
- Alert generation has no HTTP endpoint; the existing SavedSearchAlertService
  was invoked through an acceptance-only CLI harness against the same SQLite
  database. Result: first run created 2 alerts, second created 0 duplicates.
  This is recorded as a limitation, not hidden.
- No product source was changed; prior automated results were not repeated.
  XAMPP Apache/MySQL and the existing port-8000 Runtime Manager server were
  inspected only and remained untouched. Port 3306 was never contacted.
- Capabilities #1, #2, #4, #5, #7, #8 and now #9 gain/keep live HTTP workflow
  evidence in web scope. Capabilities #10, #11 and #12 remain NOT ACCEPTED live
  with unchanged owner/runtime blockers.
- Workstream 1 Stage G remains BLOCKED and is not reopened; installer evidence
  remains stale after the earlier SPA rebuild.

### Next milestone recommendation

Live HTTP acceptance of Profile → Resume Analysis → Eligibility evidence
(capabilities #3 and #6) with fresh synthetic data. Gmail OAuth requires owner
approval; browser automation and desktop work remain blocked by existing gates.

---

## Dated addendum 2026-11-30 — Jobs stored evidence review accepted

- The documented Jobs UI gap is closed. `Jobs.vue` now renders the persisted
  assessment from `GET /api/v1/jobs/{id}/eligibility` only; it never creates or
  recomputes evidence. Matched, Missing and Unverified requirements, supporting
  evidence, provenance, associations, status and timestamps are shown, with an
  explicit Mock-generated badge when applicable.
- See `Jobs-Eligibility-Evidence-Review-Acceptance.md`. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\JobsEligibilityPanel-20261130-131040-31502a77f209`.
- Automated: `npm run build` exit 0 (`vue-tsc -b` + `vite build`). The frontend
  has no unit-test runner, so the focused automated evidence is strict
  type-check/build plus served-bundle label assertions.
- Live: 28 captured steps and 10/10 checks passed against a disposable SQLite
  backend on verified-free port 8093. One one-time setup POST created evidence;
  three subsequent panel-style GETs returned the same record and the DB still
  held exactly one assessment. 401/404/403 states, job/resume/analysis
  associations, mock provenance and served bundle labels were verified.
- Capability #4 now has user-facing stored-evidence review in web/mock scope.
  Capabilities #3 and #6 keep their accepted web/mock status. Capabilities
  #10, #11 and #12 remain NOT ACCEPTED live with unchanged owner gates; Stage G
  is not reopened and installer evidence remains stale after the SPA rebuild.
- Three earlier diagnostic roots were preserved, not reused: a serialization
  failure root, a port-key abort root, and a root where an optional anonymous
  check recorded 500 before the accepted rerun returned the expected 401.
- XAMPP Apache/MySQL and the port-8000 Runtime Manager server were inspected
  only. Port 3306 was never contacted; the acceptance server was
  identity-verified and stopped, and port 8093 is free again.

### Next milestone recommendation

No credential-free product gap remains in the current 12-capability roadmap.
The next product milestone is an owner-gate decision: enable Gmail OAuth
acceptance of employer communication if owner approval exists, or qualify
browser automation if Chromium/WebView2 provenance is approved. Do not reopen
Runtime Manager/installer/Stage G, auto-send or submission automation without
explicit approval.

---

## Dated addendum 2026-11-30 — profile/resume/eligibility live HTTP accepted

- The recommended credential-free Profile → Resume Upload → Resume Analysis →
  Job Eligibility → Evidence Review journey is now accepted with documented
  limitations. Evidence:
  `Live-HTTP-Profile-Resume-Eligibility-Acceptance.md`.
- Implemented gaps: deterministic mock resume-analysis JSON with explicit CV
  extraction and no invented qualifications; provenance fields and UI warning;
  persisted, user-owned eligibility evidence linked to user/job/resume/analysis;
  and a real DOCX upload validation fix for PHP's `application/zip` detection.
- Live evidence: 43 captured steps (42 HTTP + 1 read-only CLI DB query), 12
  acceptance checks plus `no_application_submission`, all passing. Expected
  422/403/404 negative states were asserted; no direct service call substituted
  for a workflow step.
- Automated checks after the source changes: focused 4 tests / 73 assertions,
  affected regression 81 tests / 616 assertions, frontend build exit 0.
- Capabilities #3 and #6 gain live HTTP evidence in web scope and are **ACCEPTED
  for the credential-free mock path**. Real AI output, Gmail/employer
  communication, browser DOM, desktop and application submission remain
  NOT ACCEPTED live.
- Capabilities #10, #11 and #12 keep their existing BLOCKED/NOT TESTED status.
  Stage G is not reopened; installer evidence remains stale after the SPA rebuild.
- XAMPP Apache/MySQL and the port-8000 server were inspected only; port 3306 was
  never contacted. The acceptance server was identity-verified and stopped; all
  acceptance ports are free again.

### Next milestone recommendation

Wire the stored eligibility evidence into the Jobs evidence review panel, then
re-run the frontend build and a short credential-free HTTP check. Do not reopen
Runtime Manager/installer/Stage G, browser automation, Gmail OAuth, auto-send or
submission automation without explicit owner approval.

---

## Dated addendum 2026-11-30 — Gmail OAuth owner gate rechecked; live still blocked

- Stage 1 readiness and Stage 2 security reacceptance are complete. Evidence:
  `Gmail-OAuth-Owner-Gate-Readiness.md` and
  `Gmail-OAuth-Security-Reacceptance.md`.
- The exact owner requirements are: Google OAuth client ID/client secret, exact
  authorized absolute `GMAIL_REDIRECT_URI` pointing at the SPA `/email` route,
  consent-screen configuration with `gmail.readonly`, an approved test Gmail
  account, scope approval, a testing/publishing decision, and explicit approval
  to execute live OAuth. None are present.
- Presence-only checks found no `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET` or
  `GMAIL_REDIRECT_URI` values in process env or `.env`/`.env.example` files. No
  secret value was read or printed. No absolute redirect URI was invented; code
  supplies only the `/email` SPA path and expects the owner to supply the full
  URI.
- Stage 3 live Gmail acceptance was **not started**. No authorization URL,
  token exchange, revoke call, Gmail API call or mailbox content was used. A
  `Gmail-Live-Integration-Acceptance.md` report was therefore not created.
- Security review found no new source defect and no weakened control. State is
  user-bound, random and single-use with 600-second TTL; invalid/replayed state
  is rejected; tokens are encrypted and omitted from API responses; scope is
  read-only; ownership is enforced; disconnect clears tokens after a guarded
  revoke attempt; sync deduplicates and records rate-limit/history state.
- Existing `Feature/EmailMonitoring` evidence remains 12 passed / 56 assertions
  from Phase 6.16E and was **not rerun** because no Gmail source changed.
  Explicit state-expiry time travel, live Gmail history/401/429, real token
  lifecycle and real mailbox quality remain NOT TESTED.
- Capability #11 remains **NOT ACCEPTED live**. Capabilities #10 and #12 keep
  their unchanged gates. Stage G is not reopened; installer evidence remains
  stale after the SPA rebuild.
- XAMPP Apache, port 8000 PID 18580 and port 3306 PID 3936 were inspected only;
  no server was started or stopped, port 3306 was never contacted, ports
  8093–8096 remained free, and staged Git count remained 0.

### Next milestone recommendation

The independent owner-gate readiness/security work is now complete. No further
credential-free product milestone remains in the current 12-capability roadmap.
Do not simulate live OAuth success. Next action is an owner decision: supply the
seven Gmail requirements and authorize live acceptance, or approve the
Chromium/WebView2 gates before browser automation qualification. Keep Runtime
Manager/installer/Stage G, auto-send and submission automation closed.

---

## Dated addendum 2026-11-30 — product integration/usability audit

- A coherent ten-journey SPA/API audit is recorded in
  `ApplyMate-Product-Integration-Usability-Audit.md`.
- Result: nine journeys are complete at the accepted web/mock scope. One real
  user-facing gap remains, so the previous "no further credential-free
  milestone" conclusion is superseded only for this handoff.
- The gap is not in the accepted read-only Jobs evidence panel. The backend
  owner-scoped `POST /api/v1/jobs/{job}/eligibility` exists, but
  `frontend/src/services/eligibility.ts` and `Jobs.vue` expose only the GET/read
  path. A fresh SPA user therefore cannot create stored eligibility evidence
  after Profile → Resume → Analysis; the panel honestly returns its empty 404
  state with no in-app next action.
- This is a product integration handoff, not an owner gate. Gmail live OAuth,
  browser automation live qualification and desktop/Stage G release
  qualification remain separately BLOCKED and were not counted as defects.
- The audit changed no product source, reran no accepted test, touched no
  protected acceptance root, contacted no port 3306, started/stopped no server
  and read/printed no secret.

### Next milestone recommendation

Add one explicit, user-initiated UI action that calls the existing eligibility
POST with a user-owned, analyzed resume, while keeping the Jobs panel GET-only
and never auto-creating evidence. After that milestone, no further
credential-free product milestone is justified; wait for the existing owner
gates. Keep Runtime Manager/installer/Stage G, auto-send, auto-submit, Gmail
live OAuth and browser automation closed until explicitly reopened.

---

## Dated addendum 2026-11-30 — explicit stored evidence creation accepted

- The audited handoff gap is closed. `frontend/src/services/eligibility.ts` now
  has a narrow POST helper while `getLatestEligibilityEvidence()` and the Jobs
  review panel remain strictly GET-only.
- `frontend/src/pages/Jobs.vue` adds a guarded, explicit `Create stored evidence`
  action from expanded job detail. It offers only the signed-in user's resumes
  with a completed analysis, re-checks with GET immediately before POST,
  disables the control during the in-flight request, then forces a fresh GET and
  opens the existing read-only panel with the persisted record.
- Backend authorization and the append/latest-wins duplicate policy were not
  changed. No Gmail, browser automation, desktop, auto-send, auto-submit or
  email work was performed.
- Focused regression suite (PHPUnit with the four affected test classes) —
  **13 tests, 238 assertions, OK**. The exact command is recorded in
  `Explicit-Stored-Eligibility-Evidence-Creation-Acceptance.md`.
- `php artisan test` from `backend` still fails before PHPUnit with the known
  protected `runtime_database_config_unavailable` guard; no protected runtime
  config was supplied or read.
- `npm run build` passed with strict `vue-tsc`; the served Jobs bundle contains
  the new creation labels.
- Live isolated HTTP acceptance passed: 21 steps, 31/31 checks, one successful
  owner POST, two read-only GETs returning assessment #1, 401/403/404 isolation,
  and final SQLite counts 2 users / 1 resume / 1 analysis / 1 assessment.
  Evidence root: `ApplyMate-Acceptance\
  ExplicitStoredEvidenceCreation-20261130-140336-1559b17ac107`.
- Ports 80/443, 8000 and 3306 were inspected only; port 8096 was verified free,
  used by an identity-verified PHP server, stopped, and free again. No secret,
  protected acceptance root, Gmail token or external submission was used.

### Next milestone recommendation

Freeze credential-free product work. No further unblocked product milestone is
justified by repository evidence. The next action is an owner decision on Gmail
OAuth inputs/approval or Chromium/WebView2 and Stage G gates; keep Runtime
Manager/installer/Stage G, auto-send and submission automation closed.

---

## Dated addendum 2026-11-30 — Google Cloud setup package prepared; owner gate still blocked

- A read-only setup package was prepared. Reports:
  `Gmail-OAuth-Callback-Configuration.md`,
  `Gmail-OAuth-Google-Cloud-Setup-Guide.md`, and
  `Gmail-OAuth-Google-Side-Configuration-Acceptance.md`.
- Callback contract verified from source: Google's browser return target must be
  the deployed SPA `/email` route; the SPA then posts manual `code`/`state` to
  Laravel `POST /api/v1/email/oauth/callback` for token exchange.
  `GMAIL_REDIRECT_URI` is sent verbatim to both Google requests and must match
  the OAuth client's authorized URI exactly, including scheme, host, port, path
  and trailing slash.
- The stable application origin is not present in repository evidence. No URL
  was invented; the required URI remains `<stable-origin>/email`. The next owner
  action is to confirm that origin and whether SPA/API are same-origin.
- No Google Cloud project, Gmail API activation, consent screen, OAuth client,
  test account, local credential configuration or live-execution approval was
  evidenced in this work package. Presence-only checks still found no
  `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET` or `GMAIL_REDIRECT_URI` keys.
- No source, `.env`, XAMPP, Apache, port 8000 or port 3306 change was made. No
  authorization URL, token request, Gmail API call or mailbox read occurred.
  Git staged count remained 0.
- Final status: **BLOCKED — OWNER INPUT REQUIRED**. Gmail live acceptance is not
  PASS and must not start until the owner completes Stages B–I and sends the
  exact phrase `START LIVE GMAIL OAUTH ACCEPTANCE`.

---

## Dated addendum 2026-11-30 — local-first, hosting-ready architecture compatibility

- `ApplyMate-Local-First-Hosting-Ready-Architecture.md` records the compatibility
  review, environment contract, production migration checklist and final report.
- Frontend API origin is centralized in `frontend/src/config/api.ts`. The four
  previous direct `import.meta.env.VITE_API_URL` readers now share `API_ROOT`/
  `API_V1_ROOT`; no component contains a domain or port.
- Laravel host protection is now environment-driven through `APP_TRUSTED_HOSTS`.
  The default remains loopback-only, subdomains stay disabled and no wildcard was
  added. Production must set the exact hostname pattern.
- Example files document frontend proxy/API variables, backend session cookies,
  host trust and the three backend-only Gmail keys. Existing `.env` files were
  not read for values or modified.
- Focused checks: `npm run build` PASS; backend security/auth filter PASS with
  33 tests / 160 assertions. No port 3306, port-8000 process, XAMPP service,
  Google Cloud action, live OAuth or submission was touched. Git staged count
  remained 0.
- Status: local-first architecture **COMPATIBLE**; production hosting
  **CONFIGURATION READY / DEPLOYMENT PENDING**; Gmail live OAuth
  **BLOCKED — OWNER INPUT REQUIRED**.

---

## Dated addendum 2026-11-30 — dedicated Saved Jobs page accepted

- The long-standing "no dedicated Saved Jobs page" limitation from
  `Phase-6.9-Browser-Admin-Final-Acceptance.md` and
  `Phase-6.11-Final-Closure-Report.md` is closed. Evidence:
  `Saved-Jobs-Page-Acceptance.md`.
- Implemented `frontend/src/pages/SavedJobs.vue`, the authenticated
  `/saved-jobs` route and a sidebar entry. The page reuses the existing
  owner-scoped `GET /jobs/saved` and `DELETE /jobs/{id}/save` APIs; it only
  reads/removes bookmarks and never creates an application or sends e-mail.
- A new focused backend contract test pins newest-first order, source relation,
  owner isolation and removal semantics: **1 test, 21 assertions PASS**.
  `npm run build` passed with strict `vue-tsc` (168 modules).
- Live isolated SQLite HTTP acceptance passed: **21 steps, 14 checks**, two
  synthetic users, two bookmarked jobs, newest-first feed `[2, 1]`, SPA route
  200, built-page asset label, other-user isolation and owner-only removal.
  Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\SavedJobs-Page-20261130-a7f3c1d9e2`.
- Capability #1/#2 and the user-facing integration area gain a reusable
  shortlist surface. No application, tracking, Gmail, browser, desktop or
  installer state was changed. Capabilities #10, #11 and #12 remain unchanged.
- Ports 8000 and 3306 were inspected only and kept their original owning PIDs;
  port 8097 was verified free, identity-checked, stopped and free again. No
  `.env`, XAMPP/global config, protected root or Git index change occurred.

### Next milestone recommendation

Add one explicit, owner-scoped saved-search "check now" action backed by the
existing `SavedSearchAlertService::processSearch()` and an in-app result count.
Keep it HTTP-only, e-mail-free and submission-free. Gmail live OAuth, browser
automation, Runtime Manager/installer/Stage G and desktop work stay closed.

---

## Dated addendum 2026-11-30 — saved-search manual alert check accepted

- The previous "check now" recommendation is implemented and accepted. Evidence:
  `Saved-Search-Manual-Alert-Check-Acceptance.md` and the dated addendum in
  `Saved-Search-Alert-Followup-Draft-Acceptance.md`.
- Added authenticated `POST /api/v1/saved-searches/{savedSearch}/check`. It
  reuses `SavedSearchAlertService::processSearch()` unchanged and returns that
  service's actual created-alert count, not a count of matching jobs.
- Ownership is unchanged (`403` cross-user), with `401` anonymous, `404` invalid
  id, `422` disabled alerts, and safe `500`/`503` service failures. No e-mail,
  push, Gmail, auto-send or application submission path was introduced.
- `SavedSearches.vue` now has per-search `Check Now` with a loading lock,
  explicit zero-result message, per-card API errors and refreshes of the
  existing saved-search and unread-alert APIs.
- Automated: focused suite **8 tests / 46 assertions PASS**; affected regression
  **27 tests / 183 assertions PASS**; strict `npm run build` PASS (168 modules).
- Live isolated SQLite HTTP acceptance: **25 steps / 34 checks PASS**, first
  check created 2 alerts, repeat created 0, dedup keys were correct, cross-user
  and invalid/disabled/anonymous paths returned expected statuses, no
  application was created and no mail log was written. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\SavedSearch-CheckNow-20261130-c4e8a1f0b2`.
- Ports 8000 and 3306 kept their original PIDs (18580 and 3936); port 3306 was
  never contacted; port 8099 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- Capabilities #1/#2 and in-app notification visibility gain an explicit
  user-triggered path. Capabilities #10, #11 and #12 remain unchanged.
  Application tracking state was not touched.

### Next milestone recommendation

Add a dedicated authenticated notification inbox route/page backed by the
existing notifications list/read APIs. This would give newly created alerts a
complete destination and close the broken Settings link to `/notifications`,
without introducing a new notification system or any owner-gated work.

---

## Dated addendum 2026-11-30 — dedicated notification inbox accepted

- The previous inbox recommendation is implemented and accepted. Evidence:
  `Notification-Inbox-Acceptance.md`.
- Added authenticated `/notifications` route and `Notifications.vue`. It uses
  only the existing owner-scoped APIs: paginated list (20/page), unread count,
  individual read and read-all. No backend controller, model, migration or route
  was changed and no second notification system was introduced.
- The page shows title, message, creation time, job information when present,
  Read/Unread state, Mark as Read, Mark All as Read, Load more, empty/error/retry
  states and an inline unread refresh after reads. Failed read/list requests
  preserve the current list.
- Sidebar gained one explicit link plus an "Open inbox" action in the existing
  bell dropdown; the existing unread badge is preserved. The Settings link now
  has a real destination instead of falling through the SPA catch-all.
- Automated: focused suite **9 tests / 58 assertions PASS**; affected regression
  **35 tests / 220 assertions PASS**; strict `npm run build` PASS (171 modules).
- Live isolated SQLite HTTP acceptance: **34 steps / 66 checks PASS**. Saved-
  search Check Now created 22 alerts; the inbox paged them as 20 + 2, unread
  went 22 → 21 → 0, other-user isolation/cross-user `403`/anonymous `401`/
  invalid `404` all held, SPA route and built assets were present, and no
  application or mail log was created. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Notification-Inbox-20261130-d7b4e2a9c1`.
- Ports 8000 and 3306 kept their original PIDs (18580 and 3936); port 3306 was
  never contacted; port 8101 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- In-app notification visibility now has a complete user-facing destination.
  Capabilities #10, #11 and #12 remain unchanged. Application tracking was not
  touched.

### Next milestone recommendation

Add a stable job-detail/deep-link route (for example `/jobs/:id`) so the
inbox's "Open job" and the sidebar's "Open matching job" navigate to the exact
listing instead of a title-filtered Jobs page. Keep it credential-free.

---

## Dated addendum 2026-11-30 — Job Details deep-link accepted

- The previous job-detail/deep-link recommendation is implemented and accepted.
  Evidence: `Job-Details-Deep-Link-Acceptance.md`.
- Added authenticated `/jobs/:id` route and `JobDetails.vue`. It reuses the
  existing `GET /api/v1/jobs/{id}` API and returns the exact job, match and
  safe apply URL. No backend endpoint, model, migration, policy or discovery
  logic was changed.
- The page provides loading, not-found, unauthorized and API-error states,
  Save/Unsave, related job metadata, safe apply link, deterministic match and
  GET-only stored eligibility evidence review/creation.
- Notifications now opens `/jobs/{job_listing_id}`; Saved Jobs opens
  `/jobs/{id}`; Discover Jobs links job titles and adds "Open details" while
  retaining inline discovery/detail behaviour.
- Automated: 22 focused backend tests / 231 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 19 steps / 22 checks PASS, including
  exact job payload, Save/Unsave, invalid id `404`, anonymous `401`, SPA route
  shell and built assets. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Job-Details-20261130-a1b2c3d4e5`.
- Ports 8000 and 3306 kept their original PIDs (18580 and 3936); port 3306 was
  never contacted; port 8102 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- In-app job discovery now has an exact, refreshable destination. Capabilities
  #10, #11 and #12 remain unchanged. Application tracking was not touched.

### Next milestone recommendation

Add an explicit "Track application" action on Job Details using the existing
application endpoints, preserving 409 duplicate handling and no automatic
submission behaviour. Keep it credential-free.

---

## Dated addendum 2026-11-30 — explicit application tracking accepted

- The previous explicit tracking recommendation is implemented and accepted.
  Evidence: `Explicit-Application-Tracking-Acceptance.md`.
- `JobDetails.vue` now has an explicit, confirmed "Track Application" action
  using the existing `POST /api/v1/applications` endpoint. No backend
  controller, route, model, validation or lifecycle behaviour was changed.
- Tracking creates a `draft` application only. Duplicate tracking returns the
  existing `409` response and displays that application. The page shows status
  and links to `/applications`.
- Invalid/missing job ids return `422`; anonymous tracking returns `401`;
  another user's application returns `403`. Job details remain usable after
  API failure.
- Automated: 14 focused backend tests / 116 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 21 steps / 24 checks PASS, including
  `201` first track, `409` duplicate, cross-user `403`, anonymous `401`,
  validation `422`, SPA route and built assets. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Explicit-Tracking-20261130-b2c3d4e5f6`.
- Ports 8000 and 3306 kept their original PIDs (18580 and 3936); port 3306 was
  never contacted; port 8103 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts and explicit application
  tracking. Capabilities #10, #11 and #12 remain unchanged. No employer
  submission or e-mail occurred.

### Next milestone recommendation

Add explicit status transition controls on `/jobs/:id` using the existing
`PATCH /api/v1/applications/{id}/status` endpoint, with confirmation and
validation, while preserving all existing lifecycle rules and no automatic
submission behaviour.

---

## Dated addendum 2026-11-30 — application status management accepted

- The previous status-management recommendation is implemented and accepted.
  Evidence: `Application-Status-Management-Acceptance.md`.
- `JobDetails.vue` now offers all values from `Application::STATUSES`, requires
  confirmation, prevents concurrent updates and refreshes from the API response.
  No backend code was changed.
- Valid owner update returned `200`, persisted `applied` and set `applied_date`.
  Invalid status returned `422`; cross-user returned `403`; anonymous returned
  `401`; missing application returned `404`.
- Automated: 9 focused backend tests / 35 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 21 steps / 21 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Status-Management-20261130-c3d4e5f6a7`.
- Ports 8000 and 3306 kept their original PIDs (18580 and 3936); port 3306 was
  never contacted; port 8104 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking
  and status management. Capabilities #10, #11 and #12 remain unchanged. No
  employer submission or e-mail occurred.

### Next milestone recommendation

Add application lifecycle notes and materials management on `/jobs/:id` using
the existing `PATCH /api/v1/applications/{id}` endpoint, with confirmation and
validation, while preserving all existing lifecycle rules and no automatic
submission behaviour.

---

## Dated addendum 2026-11-30 — application notes and materials accepted

- The previous notes/materials recommendation is implemented and accepted.
  Evidence: `Application-Notes-and-Materials-Acceptance.md`.
- `JobDetails.vue` now edits notes, cover letter, resume association,
  follow-up date, interview date/time, interview notes, source and external
  application URL through the existing `PUT /api/v1/applications/{id}` endpoint.
  No backend code or schema was changed.
- Supported fields persisted and reloaded. Empty notes became `null`. Invalid
  external URL returned `422`; cross-user returned `403`; anonymous returned
  `401`. Application status remained `draft`.
- Automated: 9 focused backend tests / 35 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 21 steps / 29 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Notes-Materials-20261130-d4e5f6a7b8`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8106 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management and application notes/materials. Capabilities #10, #11 and
  #12 remain unchanged. No employer submission or e-mail occurred.

### Next milestone recommendation

Add application preparation and execution-assistant controls on `/jobs/:id`
using the existing preparation and execution endpoints, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application preparation and execution assistant accepted

- The previous preparation/execution recommendation is implemented and accepted.
  Evidence: `Application-Preparation-and-Execution-Assistant-Acceptance.md`.
- `JobDetails.vue` now loads and generates AI preparation, displays mock-draft
  and provider/model provenance, saves preparation content/notes, loads and
  updates deterministic readiness, and displays existing execution assistance
  state. `POST /execution/prepare` is intentionally not called because it can
  queue browser-worker activity.
- Automated: 29 focused backend tests / 244 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 25 steps / 32 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Prep-Execution-20261130-e6f7a8b9c0`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8107 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials and application preparation with
  readiness. Capabilities #10, #11 and #12 remain unchanged. No employer
  submission or e-mail occurred.

### Next milestone recommendation

Add application document export and resume management controls on `/jobs/:id`
using the existing export and resume endpoints, with explicit user confirmation,
while preserving all existing lifecycle rules and no automatic submission.

---

## Dated addendum 2026-11-30 — application document export and resume management accepted

- The previous document export/resume recommendation is implemented and
  accepted. Evidence:
  `Application-Document-Export-and-Resume-Management-Acceptance.md`.
- `JobDetails.vue` now lists owned resumes, associates an owned resume with an
  application, rejects foreign resumes, and exports cover-letter/resume PDF and
  DOCX through the existing endpoints. No backend code or storage behaviour was
  changed.
- Automated: 16 focused backend tests / 53 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 28 steps / 30 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Doc-Export-Resume-20261130-f7a8b9c0d1`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8108 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness and document export/resume management. Capabilities #10, #11 and #12
  remain unchanged. No employer submission or e-mail occurred.

### Next milestone recommendation

Add application workflow orchestration and guided application steps on
`/jobs/:id` using the existing workflow endpoint, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application workflow orchestration accepted

- The previous workflow recommendation is implemented and accepted. Evidence:
  `Application-Workflow-Orchestration-Acceptance.md`.
- `JobDetails.vue` now loads and displays the existing read-only workflow
  summary, including current stage, progress, step status and reasons. Action
  buttons scroll to existing sections. No backend code was changed.
- Automated: 29 focused backend tests / 244 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 20 steps / 22 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Workflow-Orchestration-20261130-a8b9c0d1e2`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8109 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness, document export/resume management and guided workflow orchestration.
  Capabilities #10, #11 and #12 remain unchanged. No employer submission or
  e-mail occurred.

### Next milestone recommendation

Add application timeline and status history visibility on `/jobs/:id` using the
existing application detail and status history data, while preserving all
existing lifecycle rules and no automatic submission behaviour.

---

## Dated addendum 2026-11-30 — application timeline and status history accepted

- The previous timeline recommendation is implemented and accepted. Evidence:
  `Application-Timeline-Status-History-Acceptance.md`.
- `JobDetails.vue` now displays persisted `ApplicationStatusHistory` records in
  chronological order. No backend code was changed.
- Automated: 9 focused backend tests / 35 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 20 steps / 25 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Timeline-History-20261130-b9c0d1e2f3`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8110 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness, document export/resume management, guided workflow orchestration
  and application timeline/status history. Capabilities #10, #11 and #12 remain
  unchanged. No employer submission or e-mail occurred.

### Next milestone recommendation

Add application follow-up and interview preparation integration on `/jobs/:id`
using the existing follow-up and interview preparation endpoints, with explicit
user confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application follow-up and interview preparation accepted

- The previous follow-up/interview recommendation is implemented and accepted.
  Evidence: `Application-Followup-Interview-Preparation-Acceptance.md`.
- `JobDetails.vue` now supports follow-up draft generation/editing/saving and
  interview preparation generation/editing/saving through existing endpoints.
  No backend code was changed.
- Automated: 15 focused backend tests / 89 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 26 steps / 40 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Followup-Interview-20261130-c0d1e2f3a4`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8111 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness, document export/resume management, guided workflow orchestration,
  application timeline/status history and follow-up/interview preparation.
  Capabilities #10, #11 and #12 remain unchanged. No employer submission or
  e-mail occurred.

### Next milestone recommendation

Add application execution evidence and manual submission confirmation controls
on `/jobs/:id` using the existing execution endpoints, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.

---

## Dated addendum 2026-11-30 — application execution evidence and manual confirmation accepted

- The previous execution evidence recommendation is implemented and accepted.
  Evidence: `Application-Execution-Evidence-Manual-Confirmation-Acceptance.md`.
- `JobDetails.vue` now displays execution status, manual requirements, recorded
  evidence, review notes and explicit outcome recording. No backend code was
  changed.
- Automated: 19 focused backend tests / 142 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 29 steps / 40 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Execution-Evidence-20261130-d1e2f3a4b5`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8112 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness, document export/resume management, guided workflow orchestration,
  application timeline/status history, follow-up/interview preparation and
  execution evidence/manual confirmation. Capabilities #10, #11 and #12 remain
  unchanged. No employer submission or e-mail occurred.

### Next milestone recommendation

Add application analytics and reporting on `/jobs/:id` using the existing
analytics and application data, with explicit user confirmation and no
automatic submission, while preserving all existing lifecycle rules.

---

## Dated addendum 2026-11-30 — application analytics and reporting accepted

- The previous analytics recommendation is implemented and accepted. Evidence:
  `Application-Analytics-Reporting-Acceptance.md`.
- The existing Analytics page and `/api/v1/analytics/applications` endpoint were
  verified. No backend code or schema was changed.
- Automated: 5 focused backend tests / 45 assertions PASS; strict
  `npm run build` PASS (173 modules).
- Live isolated SQLite HTTP acceptance: 19 steps / 40 checks PASS. Evidence
  root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Analytics-Reporting-20261130-e2f3a4b5c6`.
- Ports 8000 and 3306 kept their original PIDs (10224 and 8312); port 3306 was
  never contacted; port 8113 was verified free, identity-checked, stopped and
  free again. No `.env`, XAMPP/global config, protected root or Git index change.
- The credential-free in-app workflow now covers discovery, exact job details,
  saved jobs, notifications, saved-search alerts, explicit application tracking,
  status management, application notes/materials, application preparation with
  readiness, document export/resume management, guided workflow orchestration,
  application timeline/status history, follow-up/interview preparation, execution
  evidence/manual confirmation and application analytics/reporting. Capabilities
  #10, #11 and #12 remain unchanged. No employer submission or e-mail occurred.

### Next milestone recommendation

No new credential-free milestone is selected. The next product work depends on
owner-gated Gmail live OAuth acceptance or a separately approved scope.
Gmail live OAuth remains BLOCKED until the owner sends
`START LIVE GMAIL OAUTH ACCEPTANCE` with all required inputs.
