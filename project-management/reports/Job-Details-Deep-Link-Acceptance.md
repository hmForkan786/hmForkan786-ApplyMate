# Job Details Deep-Link Acceptance (2026-11-30)

## Objective and selected milestone

Implement an authenticated, reusable Job Details route at `/jobs/:id` so users
can open the exact job listing from Notifications, Saved Jobs and Discover Jobs.

The existing job detail API was reused. No duplicate job management system, job
discovery change, eligibility logic change or application submission automation
was introduced.

## Preliminary inspection findings

Inspected only the relevant job API, model, frontend job service/type, Jobs.vue,
SavedJobs.vue, Notifications.vue, router, eligibility service and existing job
tests.

- Backend already exposed `GET /api/v1/jobs/{job}` through `JobController::show`.
- The route is inside the authenticated `v1/jobs` group and uses route-model
  binding, so an invalid id returns `404` and an anonymous request returns
  `401`.
- `show()` loads `source`, computes the deterministic match and safe apply URL,
  and returns the existing `job`, `match`, `apply_url` and `apply_url_safe`
  contract.
- Frontend `getJobDetail()` already called `/jobs/{id}`.
- Jobs.vue had a large inline detail panel; Notifications and SavedJobs both
  navigated by title filter (`/jobs?q=...`), which did not guarantee the exact
  listing.
- No per-job route existed.

No backend endpoint, model, migration, policy or discovery logic was added or
changed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | New authenticated exact-job page: loading/not-found/unauthorized/error states, title, company, location, work arrangement, employment type, salary, sponsorship, source, posting/deadline/expiry dates, description, requirements, skills, match, safe apply link, Save/Unsave, stored eligibility evidence review and explicit evidence creation |
| `frontend/src/router/index.ts` | Adds authenticated `/jobs/:id` route named `job-details` |
| `frontend/src/pages/Notifications.vue` | "Open job" now uses `/jobs/{job_listing_id}` and appears when a job id exists |
| `frontend/src/pages/SavedJobs.vue` | "Open details" now uses `/jobs/{id}` |
| `frontend/src/pages/Jobs.vue` | Job title and new "Open details" action link to `/jobs/:id`; inline discovery/detail behavior remains intact |
| `project-management/reports/Job-Details-Deep-Link-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

## Endpoint contract reused

```http
GET /api/v1/jobs/{id}
Accept: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

`200 OK`:

```json
{
  "job": {
    "id": 42,
    "title": "Exact PHP Role",
    "company_name": "Synthetic Detail Corp",
    "location": "Berlin",
    "country": "DE",
    "remote_type": "remote",
    "employment_type": "full-time",
    "salary_min": null,
    "salary_max": null,
    "description": "Synthetic job for deep-link acceptance.",
    "source": null,
    "source_url": null
  },
  "match": { "score": 0, "matched_skills": [], "missing_skills": [] },
  "apply_url": null,
  "apply_url_safe": false
}
```

Error responses:

| Status | Condition |
|---|---|
| `401` | Anonymous request |
| `404` | Job id does not exist |
| `200` | Valid authenticated request |

The controller applies the existing safe apply-URL handling and does not expose
internal source credentials or unrelated user data.

## Authorization and visibility results

| Case | Expected | Result |
|---|---|---|
| Authenticated user opens valid job | `200`, exact job payload | PASS |
| Invalid job id | `404` | PASS |
| Anonymous job detail request | `401` | PASS |
| Job detail remains available for all authenticated users | Existing `GET /jobs/{id}` behaviour preserved | PASS |
| Save bookmark | `200`, `saved: true` | PASS |
| Unsave bookmark | `200`, `saved: false` | PASS |
| Stored eligibility evidence review | GET-only review; no evidence created by opening page | Implemented |

## Frontend behaviour

- `/jobs/:id` loads the exact job from the route parameter on mount and when
  the parameter changes, supporting direct navigation and browser refresh.
- Invalid or non-numeric ids show a not-found state.
- `401`/`403` responses show an access-denied state.
- Other API failures show an inline error with Retry.
- Save/Unsave uses the existing owner-scoped bookmark APIs and updates the
  button state.
- Stored eligibility evidence is loaded only through the explicit review action.
- Resume selection and explicit evidence creation are available without
  auto-creating evidence on page load.
- Notifications and Saved Jobs now open the exact job route instead of a title
  search.
- Discover Jobs keeps its filters, search, pagination, inline detail, readiness
  and eligibility functionality; the new link is additive.

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='JobDetailTest\|SavedJobsPageContractTest\|JobDiscoveryTest\|JobLifecycleTest'` | **OK — 22 tests, 231 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8102.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Job-Details-20261130-a1b2c3d4e5`
- Evidence file: `evidence\job-details-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8102`
- Server PID 11068 was identity-verified, stopped after the run, and port 8102
  was free again.
- **19 captured steps and 22 assertions PASS.**

Verified over real HTTP with a synthetic user and job:

1. Synthetic user registered with a CSRF cookie and `.invalid` e-mail.
2. A synthetic job was created.
3. `GET /api/v1/jobs/{id}` returned `200` with the exact id and title.
4. Save returned `saved: true`; unsave returned `saved: false`.
5. Invalid job id returned `404`.
6. Anonymous job detail returned `401`.
7. `GET /jobs/{id}` returned the SPA shell, supporting direct URL entry.
8. Built `JobDetails-*.js` contained the expected labels.
9. Built Notifications, SavedJobs and Jobs assets all referenced the
   `job-details` route.
10. Zero applications were created and no mail log was written.

Safety observations:

- Port 8000 remained PID 18580 and port 3306 remained PID 3936 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- `.env`, XAMPP/global Windows configuration, unrelated processes, protected
  roots and the Git index were not modified.
- No real user data, Gmail token, external mail, browser automation or
  application submission was used.

## Status breakdown

- **Implemented:** yes — reusable `/jobs/:id` route and exact-job page,
  integration in Notifications, Saved Jobs and Discover Jobs.
- **Automated Tested:** yes — 22 focused backend tests / 231 assertions and
  strict frontend build PASS.
- **Live Tested:** yes — isolated SQLite HTTP, 19 steps / 22 checks.
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, browser refresh automation,
  responsive visual review, very large job lists, real e-mail/push delivery,
  real Gmail content and actual application submission.

## Known limitations

- There is no browser DOM automation; direct URL and refresh support is
  verified through route loading and the SPA shell, not an automated browser.
- The Job Details page intentionally does not duplicate every inline analytics
  and readiness control from Discover Jobs; it focuses on exact job review,
  bookmarking and stored eligibility evidence.
- Eligibility evidence creation depends on the user having a resume with a
  completed analysis; the backend returns the existing `422` otherwise.
- Rebuilding the SPA changed `backend/public/build` hashes; installer payload
  evidence would need regeneration in a separately approved release task.

## Files created and modified

Created:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/Job-Details-Deep-Link-Acceptance.md`

Modified:

- `frontend/src/router/index.ts`
- `frontend/src/pages/Notifications.vue`
- `frontend/src/pages/SavedJobs.vue`
- `frontend/src/pages/Jobs.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The saved-search → alert → inbox → exact job workflow is now complete within
the credential-free in-app web/API scope. Capabilities #10, #11 and #12 keep
their existing BLOCKED / NOT ACCEPTED live statuses. Application tracking
behaviour is unchanged; no application was created during acceptance.

## Next recommended milestone

Add an explicit "Track application" action on Job Details using the existing
application endpoints, preserving the current 409 duplicate handling and no
automatic submission behaviour. This remains credential-free and does not
reopen blocked workstreams.
