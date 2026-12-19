# Explicit Application Tracking Acceptance (2026-11-30)

## Objective and selected milestone

Add an explicit "Track Application" action to `/jobs/:id` that creates an
internal application tracking record using the existing application endpoints.

Tracking is user-initiated only. It does not submit an application to an
employer, send e-mail, upload a resume, trigger browser automation or change
application status automatically.

## Preliminary inspection findings

Inspected only the application routes/controller, application service/type,
JobDetails.vue, existing application tests and prior acceptance reports.

- `POST /api/v1/applications` already accepted `job_listing_id` and optional
  `resume_id`, `status`, `cover_letter`, `notes`, `source` and
  `external_application_url`.
- Validation required `job_listing_id` to exist in `job_listings`.
- Duplicate prevention already existed: if an application exists for the same
  user/job, the API returns `409` with the existing application.
- Default status is `draft`; status changes require a separate explicit
  `PATCH /api/v1/applications/{id}/status`.
- Ownership checks already returned `403` for another user's application.
- Anonymous requests returned `401`.
- No backend change was needed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added application state, existing-application lookup, explicit confirm-and-track action, loading/concurrency guard, `409` handling, status display, application error state and link to `/applications` |
| `project-management/reports/Explicit-Application-Tracking-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, migration, validation rule or lifecycle
behaviour was changed.

### UI behaviour

- If no application exists, Job Details shows "Track Application".
- Clicking requires `window.confirm` before any API request.
- The button shows "Tracking…" and is disabled while the request is in flight.
- Successful creation displays the returned status, initially `draft`, and a
  "View in Applications" link.
- If the API returns `409`, the page uses the returned existing application
  when present, otherwise refreshes the application list.
- Validation/server errors are shown inline without replacing the job details.
- Save/Unsave and stored eligibility evidence functionality remain intact.
- The UI states that tracking creates an internal record only and does not
  submit anything to the employer.

## Endpoint contract reused

```http
POST /api/v1/applications
Accept: application/json
Content-Type: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

Request:

```json
{ "job_listing_id": 42 }
```

`201 Created`:

```json
{
  "application": {
    "id": 7,
    "user_id": 1,
    "job_listing_id": 42,
    "status": "draft",
    "created_at": "2026-11-30T11:00:00.000000Z"
  }
}
```

`409 Conflict` for an existing application:

```json
{
  "message": "An application for this job already exists.",
  "application": {
    "id": 7,
    "user_id": 1,
    "job_listing_id": 42,
    "status": "draft"
  }
}
```

Other relevant responses:

| Status | Condition |
|---|---|
| `401` | Anonymous request |
| `422` | Missing or invalid `job_listing_id`, or invalid resume/status |
| `403` | Another user's application, via `GET /api/v1/applications/{id}` or ownership checks |
| `404` | Application id does not exist |

The Job Details page also calls `GET /api/v1/applications?per_page=50` on load
to detect an existing application for the displayed job. This is a best-effort
lookup using the existing list endpoint; creation and `409` handling remain
authoritative.

## Authorization and duplicate-handling results

| Case | Expected | Result |
|---|---|---|
| Authenticated user tracks valid job | `201`, `status: draft`, correct user and job | PASS |
| Duplicate tracking | `409`, same existing application returned | PASS |
| Existing application displayed | Status `draft` and Applications link shown | PASS |
| Another user cannot read owner's application | `403` | PASS |
| Anonymous tracking | `401` | PASS |
| Missing `job_listing_id` | `422` | PASS |
| Invalid `job_listing_id` | `422` | PASS |
| Invalid job id on Job Details page | not-found state, no tracking action used | Implemented |
| Job Details remains usable after API failure | inline error, job details preserved | Implemented |
| Existing lifecycle behaviour | Default `draft`; no automatic status change | PASS |
| Save/Unsave remains functional | Existing bookmark flow preserved | PASS |
| Stored eligibility evidence remains functional | GET-only review/create preserved | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationTest\|JobDetailTest'` | **OK — 14 tests, 116 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8103.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Explicit-Tracking-20261130-b2c3d4e5f6`
- Evidence file: `evidence\explicit-tracking-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8103`
- Server PID 11068 was identity-verified, stopped after the run, and port 8103
  was free again.
- **21 captured steps and 24 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job.
3. First track returned `201`, `status: draft`, correct `user_id` and
   `job_listing_id`.
4. Immediate duplicate returned `409` with the same application id.
5. Owner application show returned `200` and `status: draft`.
6. Other user reading the owner's application returned `403`.
7. Missing and invalid `job_listing_id` returned `422`.
8. Anonymous tracking returned `401`.
9. `GET /jobs/{id}` returned the SPA shell.
10. Built `JobDetails-*.js` contained "Track Application" and
    "View in Applications".
11. Exactly one application existed.
12. No mail log was written.

Safety observations:

- Port 8000 remained PID 18580 and port 3306 remained PID 3936 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- `.env`, XAMPP/global Windows configuration, unrelated processes, protected
  roots and the Git index were not modified.
- No real user data, Gmail token, external mail, browser automation or
  application submission was used.

## Status breakdown

- **Implemented:** yes — explicit tracking UI, existing-application detection,
  duplicate handling and Applications link.
- **Automated Tested:** yes — 14 focused backend tests / 116 assertions and
  strict frontend build PASS.
- **Live Tested:** yes — isolated SQLite HTTP, 21 steps / 24 checks.
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, confirmation dialog automation,
  responsive visual review, large application lists, real e-mail/push delivery,
  real Gmail content and actual external application submission.

## Known limitations

- Existing-application detection uses the first 50 applications from the
  existing list endpoint; creation and `409` handling remain authoritative.
- Tracking does not set `applied_date`; status remains `draft` until the user
  explicitly updates it elsewhere.
- No new application status or lifecycle rule was introduced.
- Rebuilding the SPA changed `backend/public/build` hashes; installer payload
  evidence would need regeneration in a separately approved release task.

## Files created and modified

Created:

- `project-management/reports/Explicit-Application-Tracking-Acceptance.md`

Modified:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The job discovery → exact job → notification inbox → explicit application
tracking workflow is now complete within the credential-free in-app web/API
scope. Capabilities #10, #11 and #12 keep their existing BLOCKED / NOT
ACCEPTED live statuses. No employer submission or e-mail was performed.

## Next recommended milestone

Add explicit status transition controls on `/jobs/:id` using the existing
`PATCH /api/v1/applications/{id}/status` endpoint, with confirmation and
validation, while preserving all existing lifecycle rules and no automatic
submission behaviour.
