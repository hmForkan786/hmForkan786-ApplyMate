# Application Preparation and Execution Assistant Acceptance (2026-11-30)

## Objective and selected milestone

Implement a user-controlled Application Preparation and Execution Assistant within
`/jobs/:id`, reusing the existing preparation, readiness, execution and document
export APIs.

This is an internal preparation and assistance workflow. No automatic external
application submission, e-mail, browser automation or employer communication was
introduced.

## Preliminary inspection findings

Inspected only the preparation, execution, readiness and document export routes,
controllers, services, ApplicationPreparation model, frontend application/job
services, Applications.vue and existing tests.

Existing supported operations:

- `GET /api/v1/applications/{application}/preparation`
- `POST /api/v1/applications/{application}/preparation`
- `POST /api/v1/applications/{application}/preparation/regenerate`
- `PATCH /api/v1/applications/{application}/preparation`
- `GET /api/v1/applications/{application}/readiness`
- `POST /api/v1/applications/{application}/readiness`
- `GET /api/v1/applications/{application}/execution`
- `POST /api/v1/applications/{application}/execution/prepare`
- `PATCH /api/v1/applications/{application}/execution`
- `POST /api/v1/applications/{application}/execution/confirm`
- `GET /api/v1/applications/{application}/export/cover-letter/pdf`
- `GET /api/v1/applications/{application}/export/cover-letter/docx`
- `GET /api/v1/applications/{application}/export/resume/pdf`
- `GET /api/v1/applications/{application}/export/resume/docx`

Preparation uses the existing AI provider abstraction and stores provider/model
provenance plus `is_mock_draft`. Missing information is returned by the AI and
is not fabricated by the frontend. Readiness is deterministic and based on
persisted profile, resume, eligibility, cover letter and stored checklist
progress.

Execution state distinguishes `prepared`, `awaiting_user_action`,
`submitted_confirmed`, `failed` and `unknown`.

## External side-effect analysis

- `GET /preparation`, `GET /readiness`, `GET /execution` and `PATCH /execution`
  do not submit applications or send e-mail.
- `POST /execution/prepare` creates a `BrowserTask` and dispatches
  `RunBrowserTask`. Although the service describes this as read-only form
  analysis, it can trigger browser-worker activity. It was therefore **not**
  exposed or called from Job Details in this milestone.
- `POST /execution/confirm` only records a user-reported outcome. It does not
  submit an application. It requires explicit user confirmation and evidence for
  a `submitted` outcome.
- No execution endpoint was used to click, submit or upload anything to an
  employer.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added an Application Preparation and Execution Assistant section for an existing application: load/save/regenerate AI preparation, mock-draft and provenance display, missing-information display, readiness checklist with progress updates, execution status display, execution review notes, and explicit outcome recording |
| `project-management/reports/Application-Preparation-and-Execution-Assistant-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, service, migration or AI provider was
changed.

### Preparation workspace

- Loads persisted preparation through `GET /preparation`.
- "Prepare application materials" calls `POST /preparation` with explicit
  confirmation.
- "Regenerate" calls `POST /preparation/regenerate` with explicit confirmation.
- Generated content is displayed as an AI draft, including:
  - summary
  - skills to highlight
  - experience bullets
  - cover letter
  - missing information
- Mock drafts are clearly labeled.
- Provider and model provenance are displayed.
- Preparation notes and editable content can be saved with `PATCH /preparation`.
- Missing information is displayed as returned by the backend; it is not
  fabricated by the frontend.

### Readiness checklist

- Loads readiness through `GET /applications/{id}/readiness`.
- Displays readiness status, summary, completed/total counts and checklist
  items.
- Checklist progress is saved through `POST /applications/{id}/readiness`.
- The checklist reflects backend assessment and persisted progress, not merely
  button clicks.

### Execution assistant

- Loads execution state through `GET /applications/{id}/execution`.
- Displays execution status, apply URL, warnings, errors and manual actions.
- Allows saving execution review notes through `PATCH /execution`.
- Allows recording an explicit outcome through `POST /execution/confirm`, with
  confirmation and evidence.
- Does **not** call `POST /execution/prepare`, because that endpoint can
  trigger browser-worker activity. Execution assistance that has not been
  started is reported as not started, with a link to the Applications page.

## Endpoint contracts reused

### Preparation

```http
GET  /api/v1/applications/{application}/preparation
POST /api/v1/applications/{application}/preparation
POST /api/v1/applications/{application}/preparation/regenerate
PATCH /api/v1/applications/{application}/preparation
```

- `POST` and regenerate accept optional `type`, defaulting to `full`.
- `PATCH` accepts `content` and `notes`.
- All require Sanctum authentication and ownership.
- `POST`/regenerate return `422` for service `RuntimeException`.

### Readiness

```http
GET  /api/v1/applications/{application}/readiness
POST /api/v1/applications/{application}/readiness
```

- `POST` accepts `completed_items`, an array of strings.
- Returns `403` for another user's application and `401` anonymously.

### Execution

```http
GET  /api/v1/applications/{application}/execution
PATCH /api/v1/applications/{application}/execution
POST /api/v1/applications/{application}/execution/confirm
```

- `PATCH` accepts `field_mapping`, `manual_notes` and
  `manual_actions_required`.
- `POST /confirm` requires `explicit_user_confirmation: true` and an
  `outcome` of `submitted`, `failed`, `awaiting_user_action` or `unknown`.
- `submitted` requires evidence.

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner prepares an application | `201`, preparation record created | PASS |
| Preparation content persists and reloads | `200`, same record | PASS |
| Edited preparation notes persist | `200`, notes updated | PASS |
| Preparation is marked as mock draft | `is_mock_draft: true`, provider `mock` | PASS |
| Owner loads readiness | `200`, readiness assessment returned | PASS |
| Owner saves readiness progress | `200`, preparation checklist updated | PASS |
| Another user reads owner's preparation | `403` | PASS |
| Another user reads owner's readiness | `403` | PASS |
| Anonymous preparation | `401` | PASS |
| Anonymous readiness | `401` | PASS |
| Invalid application id for preparation | `404` | Not explicitly live-tested; existing route-model binding behavior preserved |
| Missing information is not fabricated | Returned by backend AI response | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationPreparation\|ApplicationExecution\|ApplicationReadiness\|ApplicationWorkflow'` | **OK — 29 tests, 244 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8107.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Prep-Execution-20261130-e6f7a8b9c0`
- Evidence file: `evidence\prep-execution-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8107`
- Server PID 11068 was identity-verified, stopped after the run, and port 8107
  was free again.
- **25 captured steps and 32 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job and tracked it as a `draft` application.
3. Initial preparation was `null`.
4. Preparation returned `201`, `is_mock_draft: true`, a summary and provider
   `mock`.
5. Preparation reloaded successfully.
6. Edited summary and notes persisted.
7. Readiness returned a status and checklist.
8. Readiness progress was saved.
9. Cross-user preparation returned `403`.
10. Cross-user readiness returned `403`.
11. Anonymous preparation returned `401`.
12. Anonymous readiness returned `401`.
13. `/jobs/{id}` returned the SPA shell.
14. Built `JobDetails-*.js` contained "Prepare application materials",
    "Readiness checklist" and "Execution assistance status".
15. Exactly one application existed and no mail log was written.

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
- **Automated Tested:** yes — 29 focused backend tests / 244 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 25 steps / 32 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Execution preparation that can trigger
  browser-worker activity was intentionally not exposed. Gmail live OAuth,
  browser automation live qualification, Runtime Manager/installer/Stage G,
  production hosting and desktop live acceptance remain separately blocked or
  owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review, live
  execution review/confirm flow, resume upload/download in this milestone,
  large application lists, real e-mail/push delivery, real Gmail content and
  actual external application submission.

## Known limitations

- Execution assistance that has not been started is reported as not started.
  The UI does not call `POST /execution/prepare` because that endpoint can
  queue browser-worker activity.
- Execution review notes and outcome recording are available only when an
  execution record already exists.
- Preparation regeneration replaces generated content but preserves separately
  saved checklist progress.
- The UI does not expose document export buttons, although the backend export
  endpoints remain available.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Preparation-and-Execution-Assistant-Acceptance.md`

Modified:

- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The credential-free in-app workflow now covers discovery, exact job details,
saved jobs, notifications, saved-search alerts, explicit application tracking,
status management, application notes/materials and application preparation with
readiness. Capabilities #10, #11 and #12 keep their existing BLOCKED / NOT
ACCEPTED live statuses. No employer submission or e-mail occurred.

## Next recommended milestone

Add application document export and resume management controls on `/jobs/:id`
using the existing export and resume endpoints, with explicit user confirmation,
while preserving all existing lifecycle rules and no automatic submission.
