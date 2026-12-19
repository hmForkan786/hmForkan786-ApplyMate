# Application Status Management Acceptance (2026-11-30)

## Objective and selected milestone

Implement explicit, user-controlled application status management from
`/jobs/:id` using the existing endpoint:

```http
PATCH /api/v1/applications/{id}/status
```

Status changes are internal tracking only. They do not submit an application to
an employer, send e-mail, trigger browser automation or change any external
system.

## Preliminary inspection findings

Inspected only the application status endpoint/controller, Application model,
application frontend service/type, Applications page, JobDetails.vue and
existing application tests.

- `Application::STATUSES` contains exactly:
  `draft`, `saved`, `ready`, `applied`, `assessment`, `interview`, `offer`,
  `rejected`, `withdrawn`.
- `ApplicationController::updateStatus` validates `status` with
  `Rule::in(Application::STATUSES)` and optional `notes`.
- It enforces ownership with `abort_if(auth user id !== owner id, 403)`.
- It sets `applied_date` to today when status becomes `applied` and no date
  exists.
- It creates an `ApplicationStatusHistory` record from the previous status to
  the new status.
- No explicit state-machine transition matrix exists in the current source.
  Therefore the backend accepts any value in `Application::STATUSES`; the
  frontend offers the same complete set and the backend remains authoritative.
- `JobDetails.vue` already tracked applications and displayed their status.
- The Applications page already supported status updates through the same
  service method.

No backend code was changed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added status select, confirmation, loading/concurrency guard, status error display, backend-authoritative update and refresh of the tracked application |
| `project-management/reports/Application-Status-Management-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, validation rule or lifecycle behaviour was
changed.

## Endpoint contract reused

```http
PATCH /api/v1/applications/{id}/status
Accept: application/json
Content-Type: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

Request:

```json
{
  "status": "applied",
  "notes": "Synthetic status update"
}
```

`200 OK`:

```json
{
  "application": {
    "id": 7,
    "user_id": 1,
    "job_listing_id": 42,
    "status": "applied",
    "applied_date": "2026-11-30",
    "status_histories": []
  }
}
```

Error responses:

| Status | Condition |
|---|---|
| `401` | Anonymous request |
| `403` | Application belongs to another user |
| `404` | Application id does not exist |
| `422` | Invalid status value |

The Job Details page uses the returned application as the new authoritative
state.

## UI behaviour

When an application exists:

- Current status is displayed.
- A status select offers all values from `Application::STATUSES`.
- "Update status" is disabled until a different status is selected.
- Updating requires `window.confirm`.
- The button shows "Updating…" and is disabled while the request is in flight.
- On success, the displayed application and selected status are refreshed from
  the API response.
- On failure, an inline error is shown and the selected status reverts to the
  persisted status.
- The Applications page link remains available.
- The UI states that status changes update the internal tracking record only.

When no application exists:

- The existing "Track Application" flow remains unchanged.
- No status controls are shown.

## Authorization and lifecycle results

| Case | Expected | Result |
|---|---|---|
| Owner updates status to an allowed value | `200`, status persists, `applied_date` set when becoming `applied` | PASS |
| Invalid status | `422` | PASS |
| Another user updates owner's application | `403` | PASS |
| Anonymous update | `401` | PASS |
| Missing application | `404` | PASS |
| Existing application creation and duplicate `409` | Unchanged | PASS |
| Save/Unsave | Unchanged | PASS |
| Stored eligibility evidence | Unchanged | PASS |
| Application history | Created by backend on status change | Existing behaviour preserved |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationTest'` | **OK — 9 tests, 35 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8104.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Status-Management-20261130-c3d4e5f6a7`
- Evidence file: `evidence\status-management-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8104`
- Server PID 11068 was identity-verified, stopped after the run, and port 8104
  was free again.
- **21 captured steps and 21 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job and tracked it as a `draft` application.
3. Owner updated status to `applied`; response was `200`, status persisted and
   `applied_date` was present.
4. Invalid status returned `422`.
5. Cross-user update returned `403`.
6. Anonymous update returned `401`.
7. Missing application returned `404`.
8. Persisted status remained `applied`.
9. `GET /jobs/{id}` returned the SPA shell.
10. Built `JobDetails-*.js` contained "Update status" and the status-change
    disclaimer.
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

- **Implemented:** yes — status select, confirmation, loading guard, backend
  update and refresh.
- **Automated Tested:** yes — 9 focused backend tests / 35 assertions and
  strict frontend build PASS.
- **Live Tested:** yes — isolated SQLite HTTP, 21 steps / 21 checks.
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, confirmation dialog automation,
  responsive visual review, large application lists, real e-mail/push delivery,
  real Gmail content and actual external application submission.

## Known limitations

- The backend has no explicit transition matrix; all values in
  `Application::STATUSES` are accepted. The frontend offers the same complete
  set and the backend remains authoritative.
- Status updates do not modify follow-up dates, interview notes or other
  lifecycle fields.
- The UI does not display status history, although the backend records it.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Status-Management-Acceptance.md`

Modified:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The job discovery → exact job → notification inbox → explicit application
tracking → status management workflow is now complete within the
credential-free in-app web/API scope. Capabilities #10, #11 and #12 keep their
existing BLOCKED / NOT ACCEPTED live statuses. No employer submission or
e-mail occurred.

## Next recommended milestone

Add application lifecycle notes and materials management on `/jobs/:id` using
the existing `PATCH /api/v1/applications/{id}` endpoint, with confirmation and
validation, while preserving all existing lifecycle rules and no automatic
submission behaviour.
