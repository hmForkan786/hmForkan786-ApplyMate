# Application Notes and Materials Acceptance (2026-11-30)

## Objective and selected milestone

Extend application management so users can maintain private notes and relevant
materials for tracked job applications, integrated into `/jobs/:id`.

The implementation reused the existing application update endpoint and existing
resume storage. No new document storage system, external submission, e-mail or
automatic communication was introduced.

## Preliminary inspection findings

Inspected only the application update endpoint/controller, Application model,
application frontend service/type, JobDetails.vue, Applications.vue, resume
service/controller and existing application tests.

Existing `PATCH` is not supported by `PUT /api/v1/applications/{id}`. The
supported update endpoint is:

```http
PUT /api/v1/applications/{id}
```

`ApplicationController::update` already supports:

- `resume_id`
- `applied_date`
- `follow_up_date`
- `interview_date`
- `reminder_at`
- `interview_notes`
- `cover_letter`
- `notes`
- `source`
- `external_application_url`

The Application model has matching fillable fields and casts. Resume upload,
ownership and download already exist through `/api/v1/profile/resumes`.

No database change was required.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added notes/materials form for an existing application: notes, cover letter, resume association, follow-up date, interview date/time, interview notes, source and external application URL; explicit Save action, loading/concurrency guard, inline validation and success/error states, and form refresh after save |
| `project-management/reports/Application-Notes-and-Materials-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, migration, validation rule or lifecycle
behaviour was changed.

### Reused fields

| Field | Backend support | UI support |
|---|---|---|
| `notes` | `text`, nullable | textarea |
| `cover_letter` | `text`, nullable | textarea |
| `resume_id` | nullable integer, ownership validated | select from existing resumes |
| `follow_up_date` | nullable date | date input |
| `interview_date` | nullable timestamp | datetime-local input |
| `interview_notes` | text, nullable | textarea |
| `source` | string, max 80, nullable | text input |
| `external_application_url` | nullable URL, max 2048 | URL input |

Resume materials reuse the existing private resume storage and ownership rules.
Job Details does not upload or delete resumes; it associates an existing
resume with the application.

## Endpoint contract reused

```http
PUT /api/v1/applications/{id}
Accept: application/json
Content-Type: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

Request example:

```json
{
  "notes": "Private synthetic notes for this application.",
  "cover_letter": "Synthetic cover letter text.",
  "follow_up_date": "2026-12-15",
  "interview_date": "2026-12-20T10:30:00",
  "interview_notes": "Synthetic interview preparation notes.",
  "source": "manual",
  "external_application_url": "https://example.invalid/application/123"
}
```

`200 OK` returns the updated application, including the associated job and
resume. `422` is returned for invalid fields, including an invalid or foreign
resume and an invalid external URL. `403` is returned for another user's
application, and `401` for anonymous requests.

Empty text fields are converted to `null` by the existing
`ConvertEmptyStringsToNull` middleware.

## Authorization and data isolation results

| Case | Expected | Result |
|---|---|---|
| Owner saves notes and materials | `200`, fields persist and reload | PASS |
| Empty notes | `200`, stored as `null` | PASS |
| Another user updates owner's notes/materials | `403` | PASS |
| Anonymous update | `401` | PASS |
| Invalid external application URL | `422` | PASS |
| Existing application status | Remains `draft` | PASS |
| Notes not exposed by job discovery | Job discovery API unchanged and does not include application notes | PASS |
| Resume association | Uses existing owner-scoped resume list and backend ownership validation | Implemented |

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

A disposable SQLite-backed Laravel server was used on verified-free port 8106.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Notes-Materials-20261130-d4e5f6a7b8`
- Evidence file: `evidence\notes-materials-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8106`
- Server PID 11068 was identity-verified, stopped after the run, and port 8106
  was free again.
- **21 captured steps and 29 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job and tracked it as a `draft` application.
3. Owner saved notes, cover letter, follow-up date, interview date/time,
   interview notes, source and external application URL.
4. All supported fields persisted and were returned by a subsequent GET.
5. Application status remained `draft`.
6. Cross-user update returned `403`.
7. Empty notes returned `200` and were stored as `null`.
8. Invalid external URL returned `422`.
9. Anonymous update returned `401`.
10. `/jobs/{id}` returned the SPA shell.
11. Built `JobDetails-*.js` contained "Save notes and materials" and the
    private tracking label.
12. Exactly one application existed and no mail log was written.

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
- **Live Tested:** yes — isolated SQLite HTTP, 21 steps / 29 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review,
  resume upload/download in this milestone, large application lists, real
  e-mail/push delivery, real Gmail content and actual external application
  submission.

## Known limitations

- Resume materials reuse existing resume records; Job Details does not upload,
  delete or download files directly.
- Empty text fields become `null` through existing middleware.
- The UI does not display a resume download link, although existing resume
  download authorization remains available through the profile area.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Notes-and-Materials-Acceptance.md`

Modified:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The credential-free in-app workflow now covers discovery, exact job details,
saved jobs, notifications, saved-search alerts, explicit application tracking,
status management and application notes/materials. Capabilities #10, #11 and
#12 keep their existing BLOCKED / NOT ACCEPTED live statuses. No employer
submission or e-mail occurred.

## Next recommended milestone

Add application preparation and execution-assistant controls on `/jobs/:id`
using the existing preparation and execution endpoints, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.
