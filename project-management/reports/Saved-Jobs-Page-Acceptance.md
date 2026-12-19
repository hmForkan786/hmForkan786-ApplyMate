# Dedicated Saved Jobs Page Acceptance (2026-11-30)

## Selected milestone

**Complete the dedicated Saved Jobs page** — the long-standing user-facing gap
first recorded in `Phase-6.11-Final-Closure-Report.md` and
`Phase-6.9-Browser-Admin-Final-Acceptance.md` as "no dedicated Saved Jobs page".

Why this milestone was selected:

- It closes a real, documented gap rather than repeating an accepted audit.
- It has direct value for an individual job seeker: bookmarked roles become a
  reusable shortlist instead of only a toggle on the Discover Jobs list.
- The owner-scoped backend API (`GET /jobs/saved`, `POST /jobs/{id}/save`,
  `DELETE /jobs/{id}/save`) already exists, so no credentials, owner decision,
  Gmail OAuth, browser automation or runtime/installer work is needed.
- It is not a documentation-only or infrastructure milestone.

## Scope and acceptance criteria

1. A signed-in user can reach `/saved-jobs` from the main navigation.
2. The page lists only that user's bookmarked jobs, newest bookmark first.
3. The page shows title, company, location, work arrangement, employment type,
   salary when present, source/lifecycle information and posting date.
4. The user can filter the shortlist locally by text or work arrangement.
5. The user can open the existing job-detail flow through Discover Jobs.
6. The user can explicitly remove a bookmark after confirmation; removal does
   not change any application, e-mail or external submission.
7. Empty, no-match, loading and error states are explicit.
8. Focused automated test and production frontend build pass.
9. Live HTTP acceptance passes against a disposable SQLite backend without
   touching port 3306, port 8000, XAMPP services, `.env` or protected roots.

## Implemented

| File | Change | Reason |
|---|---|---|
| `frontend/src/pages/SavedJobs.vue` | New authenticated page using the existing `listSavedJobs()` / `unsaveJob()` service calls | Closes the missing dedicated Saved Jobs surface |
| `frontend/src/router/index.ts` | Adds `/saved-jobs` (`name: saved-jobs`, auth required) | Makes the page addressable and protected |
| `frontend/src/components/navigation/SidebarNav.vue` | Adds a "Saved Jobs" link and bookmark icon | Makes the shortlist discoverable in the normal workflow |
| `backend/tests/Feature/Jobs/SavedJobsPageContractTest.php` | New focused API-contract test | Pins newest-first order, source relation, owner isolation and removal semantics consumed by the page |

No backend application source was changed. The existing owner-scoped API,
bookmark deduplication, job discovery, application workflow, Gmail read-only
integration and Tauri/Runtime Manager code were reused unchanged.

Explicit non-goals: no auto-apply, no e-mail send, no Gmail OAuth, no AI
provider credential, no browser automation, no Runtime Manager/installer/Stage G
work, and no new backend endpoint.

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='SavedJobsPageContractTest'` | **OK — 1 test, 21 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 168 modules transformed**, including a dedicated `SavedJobs` chunk |
| Built bundle label check | `backend/public/build/assets/SavedJobs-*.js` contains the "Saved Jobs" heading |
| Direct application submission paths invoked by the new page | None |

The build emitted the same pre-existing non-fatal Vite advisory about the auth
store being both dynamically and statically imported. It is unrelated to this
milestone.

The frontend has no unit-test runner; strict `vue-tsc`, production build and the
served-bundle label check are the automated frontend evidence.

## Live Tested

A disposable SQLite-backed Laravel server was started only for this acceptance.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\SavedJobs-Page-20261130-a7f3c1d9e2`
- Evidence file: `evidence\saved-jobs-acceptance.json`
- HTTP client: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8097` (verified free before use)
- Server PID 18596 was identity-verified against `backend/server.php`, stopped
  after the run, and port 8097 was free again.
- 21 captured steps and 14 acceptance checks passed.

Verified over real HTTP:

1. Two synthetic users registered with CSRF cookies and `.invalid` e-mails.
2. Two synthetic jobs were created through `POST /api/v1/jobs`.
3. The owner saved job A then job B; `GET /api/v1/jobs/saved` returned ids
   `[2, 1]` with matching titles, proving newest-first order.
4. `GET /saved-jobs` returned the SPA shell with HTTP 200, so the history route
   is served correctly by Laravel.
5. The built `SavedJobs` asset contained the user-facing heading.
6. The other user's saved feed was empty and their `DELETE` on the owner's
   bookmark returned `saved: false` without removing the owner's bookmark.
7. The owner removed job B; the feed then contained only job A.
8. `GET /api/v1/applications` returned zero applications; no application was
   created and no e-mail or external submission path was called.

Safety observations:

- Port 8000 remained PID 18580 and port 3306 remained PID 3936 throughout.
- Port 3306 was never contacted; the acceptance database was a fresh SQLite
  file inside the acceptance root.
- XAMPP Apache/MySQL, global Windows configuration, unrelated processes,
  `.env` files, protected acceptance roots and Git index were not modified.
- No secret, Gmail token, real user data or external network job source was
  used. Synthetic credentials were generated inside the disposable harness and
  are not recorded in the report.

## Status breakdown

- **Implemented:** yes — dedicated route, authenticated page, navigation entry,
  focused API-contract test.
- **Automated Tested:** yes — 1 test / 21 assertions plus strict frontend build.
- **Live Tested:** yes — 21 steps / 14 checks on an isolated loopback server.
- **Accepted:** **ACCEPTED for the credential-free web/API scope** at the
  demonstrated level (real HTTP API and served SPA shell with synthetic data).
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G and desktop journey
  remain separately blocked and unchanged.
- **Not Tested:** real browser DOM interaction, touch/responsive visual review,
  real AI provider output, real Gmail content, long bookmark lists at scale,
  production hosting and actual application submission.

## Known limitations

- The page uses the existing saved-jobs API, which returns job objects but not
  the bookmark timestamp; "saved at" is therefore not displayed.
- Local filtering is intentionally client-side and does not add a new backend
  search endpoint.
- "Open details" returns to Discover Jobs with the exact title as `q`; it does
  not introduce a separate job-detail page.
- No dedicated browser automation was run; acceptance used real HTTP plus the
  built asset check, consistent with previous accepted workflow packages.
- Rebuilding the SPA changed `backend/public/build` hashes; any later
  installer/payload evidence must be regenerated before release. That
  workstream remains closed here.

## Remaining work

- Optional future: a backend "check now" endpoint for saved-search alert
  generation, closing the documented alert-execution limitation.
- Optional future: a dedicated notification inbox route (the current Settings
  link to `/notifications` is outside this milestone).
- Owner-gated: Gmail live OAuth, Chromium/WebView2 provenance, Runtime
  Manager/installer/Stage G and desktop live acceptance.

## Roadmap status

Capability #1 (job discovery), #2 (normalization/dedup/source health) and the
user-facing integration area gain a dedicated saved-job shortlist. Capability
#9 (application tracking) is unchanged; no application state was touched.
Capabilities #10, #11 and #12 keep their existing BLOCKED/NOT ACCEPTED live
statuses. See the dated addenda in `ApplyMate-Product-Roadmap-Current-State.md`
and `ApplyMate-Next-Product-Milestone-Plan.md`.

## Next recommended milestone

**User-triggered saved-search alert check** (`POST /saved-searches/{id}/check`):
one explicit, owner-scoped action that runs the existing
`SavedSearchAlertService::processSearch()` on demand and returns the created
alert count. It closes the remaining documented limitation that alert
generation has no product HTTP endpoint, needs no owner credentials, and must
stay in-app only — no e-mail, auto-send or auto-submit.
