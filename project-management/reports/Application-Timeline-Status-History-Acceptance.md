# Application Timeline & Status History Acceptance (2026-11-30)

## Objective and selected milestone

Implement a user-facing Application Timeline & Status History section inside the
existing authenticated `/jobs/:id` Job Details page.

The section displays genuine persisted application status history. It does not
fabricate events, infer past statuses or introduce a new event system.

## Preliminary inspection findings

Inspected only the application detail API, ApplicationStatusHistory model,
Application model relationship, status update endpoint, JobDetails.vue
application state and existing ApplicationTest.

Persisted history contract:

- `GET /api/v1/applications/{id}` returns `application.status_histories`.
- `ApplicationStatusHistory` has `id`, `application_id`, `from_status`,
  `to_status`, `notes`, `created_at` and `updated_at`.
- `Application::statusHistories()` returns records ordered by
  `created_at desc, id desc`.
- `ApplicationController::store` creates an initial history record:
  - `from_status: null`
  - `to_status: draft`
  - `notes: Application created.`
- `ApplicationController::updateStatus` creates a history record from the
  previous status to the new status, including optional notes.
- `status_histories` is loaded by `show()` and `updateStatus()`.

No backend change was required.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Loads full application detail (including status histories), sorts histories chronologically, and renders an Application Timeline section with loading, empty and error states |
| `project-management/reports/Application-Timeline-Status-History-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, migration or lifecycle behaviour was
changed.

### UI behaviour

- The timeline is shown only when an application exists.
- Histories are sorted oldest to newest by `created_at`, then `id`.
- Each event shows:
  - `from_status → to_status` for status changes
  - `Created as {status}` for the creation event
  - event timestamp
  - notes when present
- Loading state is shown while application detail is loading.
- Empty state is shown when no history records exist.
- Error state preserves the rest of Job Details.
- The section refreshes after tracking and status updates because application
  detail is reloaded.
- Status labels use the existing application status values.

## Endpoint contract reused

```http
GET /api/v1/applications/{id}
```

`200 OK`:

```json
{
  "application": {
    "id": 7,
    "user_id": 1,
    "job_listing_id": 42,
    "status": "applied",
    "status_histories": [
      {
        "id": 2,
        "application_id": 7,
        "from_status": "draft",
        "to_status": "applied",
        "notes": "Synthetic timeline status update",
        "created_at": "2026-11-30T11:10:00.000000Z",
        "updated_at": "2026-11-30T11:10:00.000000Z"
      },
      {
        "id": 1,
        "application_id": 7,
        "from_status": null,
        "to_status": "draft",
        "notes": "Application created.",
        "created_at": "2026-11-30T11:00:00.000000Z",
        "updated_at": "2026-11-30T11:00:00.000000Z"
      }
    ]
  }
}
```

The API returns histories newest first; the UI sorts them chronologically.

Error responses:

| Status | Condition |
|---|---|
| `401` | Anonymous request |
| `403` | Application belongs to another user |
| `404` | Application id does not exist |

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner reads application timeline | `200`, histories returned | PASS |
| Creation event persisted | `from_status: null`, `to_status: draft` | PASS |
| Status update event persisted | `from_status: draft`, `to_status: applied`, notes present | PASS |
| Chronological order | Creation first, status update second | PASS |
| Cross-user application detail | `403` | PASS |
| Anonymous application detail | `401` | PASS |
| Missing application | `404` | PASS |
| Existing Job Details functionality | Unchanged | PASS |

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

A disposable SQLite-backed Laravel server was used on verified-free port 8110.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Timeline-History-20261130-b9c0d1e2f3`
- Evidence file: `evidence\timeline-history-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8110`
- Server PID 11068 was identity-verified, stopped after the run, and port 8110
  was free again.
- **20 captured steps and 25 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job.
3. Owner tracked the job as a `draft` application.
4. Owner updated status to `applied` with notes.
5. Application detail returned `200` with exactly two history events.
6. First event was `draft → applied` with the supplied notes and a timestamp.
7. Second event was creation as `draft` with `from_status: null`.
8. Cross-user application detail returned `403`.
9. Anonymous application detail returned `401`.
10. Missing application returned `404`.
11. `/jobs/{id}` returned the SPA shell.
12. Built `JobDetails-*.js` contained "Application timeline" and the timeline
    description.
13. Exactly one application existed and no mail log was written.

Safety observations:

- Port 8000 remained PID 10224 and port 3306 remained PID 8312 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- `.env`, XAMPP/global Windows configuration, unrelated processes, protected
  roots and the Git index were not modified.
- No real user data, Gmail token, external mail, browser automation or
  application submission was used.

## Status breakdown

- **Implemented:** yes
- **Automated Tested:** yes — 9 focused backend tests / 35 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 20 steps / 25 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review, large
  application lists, real e-mail/push delivery, real Gmail content and actual
  external application submission.

## Known limitations

- Timeline data depends on persisted `ApplicationStatusHistory` records.
- The API returns histories newest first; the UI sorts them chronologically.
- The UI does not display interview preparation or follow-up history beyond
  persisted status history.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Timeline-Status-History-Acceptance.md`

Modified:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The credential-free in-app workflow now covers discovery, exact job details,
saved jobs, notifications, saved-search alerts, explicit application tracking,
status management, application notes/materials, application preparation with
readiness, document export/resume management, guided workflow orchestration and
application timeline/status history. Capabilities #10, #11 and #12 keep their
existing BLOCKED / NOT ACCEPTED live statuses. No employer submission or e-mail
occurred.

## Next recommended milestone

Add application follow-up and interview preparation integration on `/jobs/:id`
using the existing follow-up and interview preparation endpoints, with explicit
user confirmation and no automatic submission, while preserving all existing
lifecycle rules.
