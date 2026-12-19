# ApplyMate Product Integration & Usability Audit (2026-11-30)

## Verdict

**ACCEPTED WITH ONE REAL USER-FACING INTEGRATION GAP.**

Ten accepted journeys were checked as one Personal Job Assistant flow: router,
persistent sidebar, pages, API services and backend authorization. Nine journeys
are coherent and complete at the accepted web/mock scope. One journey is not
complete for a real SPA user:

> After profile and resume analysis, the user has no UI action that creates
> persisted eligibility evidence for a job. The backend owner-scoped
> `POST /api/v1/jobs/{job}/eligibility` exists, but the frontend has no caller
> for it. The Jobs panel can only read evidence that was already created by an
> HTTP/CLI setup step.

This is a missing user-facing handoff, **not** a defect in the read-only Jobs
evidence panel and **not** an owner-gated capability. Gmail live OAuth, browser
automation live qualification and desktop/Stage G release qualification remain
separately blocked and are not counted as product defects here.

## Scope and method

- Read the current roadmap, next-plan and accepted evidence reports listed below.
- Inspected actual wiring: `frontend/src/router/index.ts`, `App.vue`,
  `AppLayout.vue`, `SidebarNav.vue`, the journey pages, `frontend/src/services`,
  `backend/routes/api.php` and the relevant `Api/V1` controllers/services.
- No product source was changed. No test was rerun. No protected acceptance root
  was touched, no server was started/stopped, port 3306 was never contacted, no
  credential/secret was read or printed, and no destructive Git operation was
  performed.

### Evidence basis

- `Core-Journey-Credential-Free-Acceptance.md`
- `Live-HTTP-Core-Journey-Acceptance.md`
- `Live-HTTP-Saved-Search-Alert-Followup-Acceptance.md`
- `Saved-Search-Alert-Followup-Draft-Acceptance.md`
- `Live-HTTP-Profile-Resume-Eligibility-Acceptance.md`
- `Jobs-Eligibility-Evidence-Review-Acceptance.md`
- `Gmail-OAuth-Owner-Gate-Readiness.md`
- `Gmail-OAuth-Security-Reacceptance.md`
- `ApplyMate-Product-Roadmap-Current-State.md`
- `ApplyMate-Next-Product-Milestone-Plan.md`

## Journey-by-journey result

| # | Journey | Actual entry and continuity | API / authorization evidence | Result |
|---|---|---|---|---|
| 1 | Entry / profile | `/login`, `/register` render outside the sidebar; all app routes use `AppLayout` with persistent `SidebarNav`. `/profile` is linked in the sidebar. Login keeps the intended destination via `redirect`. | `/v1/auth/*` and `/v1/profile/*` are Sanctum-authenticated; profile/education/experience/resume controllers scope records to the current user. Dashboard has loading/error/empty states. | ✅ Complete |
| 2 | Resume / analysis | `Profile.vue` uploads PDF/DOCX, shows each resume with Analyze/Download/Delete, renders latest analysis with explicit mock badge and approved-suggestion action. | `profile.ts` calls `/profile/resumes`, `/profile/resume-analysis/analyze|latest|history|apply-suggestions`; resume ownership is enforced; analysis provenance is persisted. | ✅ Complete |
| 3 | Discovery / filtering | `/jobs` owns filter state, syncs it to the route query, uses backend filtering/sorting/pagination, supports save-search, save-job, recommended jobs and preferences. | `job.ts` calls `/jobs`, `/jobs/recommended`, `/jobs/saved`, `/jobs/{id}/save`; job routes are authenticated. | ✅ Complete |
| 4 | Saved searches / alerts | Jobs “Save search” creates criteria; `SavedSearches.vue` lists/runs/renames/toggles frequency/deletes and empty state links back to Jobs. Sidebar notification dropdown shows alerts and “Open matching job”. | `savedSearch.ts` CRUD is user-owned; notifications are user-scoped with `job_listing_id`; live acceptance proved dedup and ownership 403s. Alert generation is service/scheduler-driven — accepted limitation, not a UI defect. | ✅ Complete, with accepted limitation |
| 5 | Job details / eligibility | Job card expands detail, fresh evidence-based assessment, readiness checklist, “Track in ApplyMate” and safe external apply link. | `GET /jobs/{id}` and `GET /jobs/{id}/readiness`; `JobController` returns authenticated match data; no fabricated qualification claims. | ✅ Complete |
| 6 | Stored evidence review | “Review stored evidence” opens a dedicated read-only panel with loading/empty/401/403/404/generic states, Matched/Missing/Unverified, provenance, associations and mock labelling. | `eligibility.ts` exposes **only** `GET /jobs/{id}/eligibility`; backend latest/show endpoints are owner-scoped. Panel never POSTs. | ⚠️ Read path complete; **creation handoff missing** |
| 7 | Preparation | `/applications` creates applications from Jobs, loads preparation via workflow action, shows cover letter, missing info, mock badge, regenerate and material editing. | `application.ts` calls preparation/readiness/workflow endpoints; all application endpoints enforce `user_id` ownership. | ✅ Complete |
| 8 | Explicit approval | Execution assistant shows external apply URL, warnings, manual actions, editable mapping, explicit confirmation checkbox, outcome/evidence fields and audit history. | `ApplicationExecutionController::confirm()` requires `explicit_user_confirmation === true`; submitted outcome requires user evidence; no auto-submit endpoint. | ✅ Complete |
| 9 | Export / retrieval | Preparation panel exposes cover-letter PDF/DOCX and resume DOCX; Profile exposes resume download; workflow Export action opens the PDF in a new tab. | Export routes are authenticated and ownership-checked; live accepted evidence validated `%PDF` and `PK` document signatures. | ✅ Complete |
| 10 | History / follow-up drafts | Applications page shows status timeline, overdue/interview badges, interview prep, follow-up draft generate/edit/save; Dashboard surfaces overdue follow-ups. | Follow-up endpoints are owner-scoped and expose `saved_draft`, `draft_only=true`, `sent_at=null`; live acceptance proved create/edit/persist and no mail send. | ✅ Complete |

## The single actual gap

**Stored eligibility evidence has no user-facing creation entry point.**

Code evidence:

- `backend/routes/api.php` registers authenticated
  `POST /v1/jobs/{job}/eligibility` and `GET /v1/jobs/{job}/eligibility`.
- `EligibilityAssessmentController::store()` validates `resume_id`, verifies
  resume ownership and calls `EligibilityAssessmentService::assessAndStore()`.
- `EligibilityAssessmentService` requires a completed analysis for that exact
  resume, links the assessment to user/job/resume/analysis and records
  evidence-policy provenance.
- `frontend/src/services/eligibility.ts` contains only
  `getLatestEligibilityEvidence()` — an HTTP GET.
- `Jobs.vue` explicitly comments that nothing there creates or recomputes an
  assessment; its only control is “Review stored evidence”.
- The accepted live evidence for this panel states that one setup POST created
  the record and that all subsequent panel checks were GET-only. No accepted
  report claims a UI creation path.

User impact: a real user can finish Profile → Resume → Analysis and see a fresh
job match, but when they choose **Review stored evidence** for a job with no
prior assessment they receive the honest empty message and cannot proceed from
the SPA. This prevents journey 6 from completing from a fresh account.

This finding does **not** ask the read-only panel to create evidence on open or
on GET. The accepted read-only contract stays unchanged.

## Capabilities kept outside the defect list

- **Gmail live OAuth:** still blocked by the seven owner inputs in
  `Gmail-OAuth-Owner-Gate-Readiness.md` (OAuth client ID/secret, exact absolute
  redirect URI to SPA `/email`, consent screen, approved test account,
  `gmail.readonly` approval, testing/publishing decision and explicit live
  execution approval). No live OAuth was performed or simulated. Code-level
  security reacceptance passed only for the existing mock/automated scope.
- **Browser automation live qualification:** still blocked by Chromium/WebView2
  provenance and Stage G gates. Not a defect in the ten-journey web flow.
- **Desktop / Stage G release qualification:** still blocked; installer evidence
  is stale after the SPA rebuild. This is a release gate, not a product-journey
  gap.
- **Alert generation over HTTP:** no “run now” product endpoint exists. This was
  already accepted as a documented limitation via the scheduler/service path;
  it is not a new gap.

## Recommended single credential-free milestone

**Add one explicit, user-initiated “Create stored evidence” action for a job,
using the existing backend POST endpoint.**

Minimum safe scope:

1. Keep `getLatestEligibilityEvidence()` and the Jobs panel strictly GET/read-only.
2. Add a narrow frontend service call for
   `POST /jobs/{job}/eligibility { resume_id }`.
3. From expanded job detail, offer a separate control only when no stored
   evidence exists; let the user choose one of their own resumes with a
   completed analysis, or route them to Profile when none is available.
4. On 201, clear the 404 state and load the existing read-only panel. Handle
   422 (analysis not ready), 401/419 (session expired), 403/404 (access) and
   generic failures with the panel's existing messaging pattern.
5. Do not auto-create on page load, on GET, on analysis completion, on export or
   on application creation. Do not change backend authorization, add Gmail,
   browser automation, auto-send, auto-submit or runtime/installer work.

Acceptance criteria for that milestone: a fresh synthetic user with profile,
analyzed resume and one job clicks the explicit action once; the POST returns
201; the existing panel GET then returns the same owner-scoped record; repeated
panel GETs create no new row; mock provenance remains visible; frontend build
passes; no email or application submission occurs.

## Final decision

Approve this one small credential-free UI handoff milestone. No other
credential-free product milestone is justified after it; all remaining work is
owner-gated and should stay closed until explicitly reopened.
