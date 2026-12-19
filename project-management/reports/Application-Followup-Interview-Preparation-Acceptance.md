# Application Follow-up & Interview Preparation Acceptance (2026-11-30)

## Objective and selected milestone

Extend `/jobs/:id` with an integrated Follow-up and Interview Preparation
workspace, reusing existing application detail, follow-up draft and interview
preparation endpoints.

This is an internal preparation feature only. No e-mail, message, Gmail access,
application submission or browser automation was introduced.

## Preliminary inspection findings

Inspected only the application update endpoint, FollowUpController,
InterviewPreparationController, Application model fields, frontend application
service, JobDetails.vue and existing application/workflow tests.

### Existing follow-up contract

```http
GET  /api/v1/applications/{application}/follow-up
POST /api/v1/applications/{application}/follow-up
PATCH /api/v1/applications/{application}/follow-up
```

- `GET` returns `{ "draft": { "subject", "body", "status": "saved_draft", "draft_only": true, "sent_at": null } }` or `{ "draft": null }`.
- `POST` generates a draft through the existing AI provider abstraction and
  returns `201`.
- `PATCH` updates `subject` and `body`.
- Follow-up records are drafts only. There is no send endpoint and no delivery
  state.

### Existing interview preparation contract

```http
GET  /api/v1/applications/{application}/interview-preparation
POST /api/v1/applications/{application}/interview-preparation
PATCH /api/v1/applications/{application}/interview-preparation
```

- `GET` returns `{ "preparation": { "id", "content", "notes", ... } }` or
  `{ "preparation": null }`.
- `POST` generates JSON content through the existing AI provider abstraction and
  returns `201`.
- `PATCH` updates `notes` and/or `content`.
- Generated content may include behavioral questions, technical questions,
  question/answer items and missing information.

### Existing application fields

The Application model already supports:

- `follow_up_date`
- `interview_date`
- `interview_notes`
- `notes`

These are edited through the existing
`PUT /api/v1/applications/{id}` endpoint. No schema change was required.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added Follow-up and Interview Preparation section with follow-up date/interview date display, follow-up draft generation/edit/save, interview preparation generation/edit/save, loading/error/success states and draft-only messaging |
| `project-management/reports/Application-Followup-Interview-Preparation-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, service, migration or AI provider was
changed.

### UI behaviour

- Follow-up date and interview date are displayed from the persisted application.
  They continue to be edited in the Application notes and materials section to
  avoid duplicate controls.
- Follow-up draft:
  - loads existing draft
  - generates a draft with explicit confirmation
  - edits subject and body
  - saves with explicit action
  - displays "Saved draft only - not sent."
- Interview preparation:
  - loads existing preparation
  - generates content with explicit confirmation
  - displays questions, categories, suggested answers and missing information
  - edits notes and saves with explicit action
  - labels generated answers as drafts requiring review
- Loading, empty, error and success states are provided.
- Cross-user and anonymous access are handled by the backend.
- Application status remains unchanged by follow-up or interview preparation
  actions.

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner updates follow-up and interview fields | `200`, fields persist and reload | PASS |
| Owner generates follow-up draft | `201`, `status: saved_draft`, `draft_only: true` | PASS |
| Owner saves follow-up draft | `200`, subject and body persist | PASS |
| Follow-up draft reloads | `200`, persisted subject and body | PASS |
| Owner generates interview preparation | `201`, content present | PASS |
| Owner saves interview preparation | `200`, notes and content persist | PASS |
| Interview preparation reloads | `200`, persisted notes | PASS |
| Cross-user follow-up | `403` | PASS |
| Cross-user interview preparation | `403` | PASS |
| Anonymous follow-up | `401` | PASS |
| Invalid follow-up date | `422` | PASS |
| Existing application status | Remains unchanged | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationTest\|ApplicationWorkflowTest'` | **OK — 15 tests, 89 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8111.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Followup-Interview-20261130-c0d1e2f3a4`
- Evidence file: `evidence\followup-interview-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8111`
- Server PID 11068 was identity-verified, stopped after the run, and port 8111
  was free again.
- **26 captured steps and 40 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job.
3. Owner tracked the job as a `draft` application.
4. Owner saved follow-up date, interview date and interview notes.
5. All supported fields persisted and reloaded.
6. Owner generated a follow-up draft; response was `201`, `status: saved_draft`
   and `draft_only: true`.
7. Owner saved edited follow-up subject and body; both persisted and reloaded.
8. Owner generated interview preparation; response was `201` with content.
9. Owner saved interview notes and edited content; both persisted and reloaded.
10. Cross-user follow-up access returned `403`.
11. Cross-user interview preparation access returned `403`.
12. Anonymous follow-up generation returned `401`.
13. Invalid follow-up date returned `422`.
14. `/jobs/{id}` returned the SPA shell.
15. Built `JobDetails-*.js` contained "Follow-up and interview preparation",
    "Generate follow-up draft" and "Generate interview preparation".
16. Exactly one application existed and no mail log was written.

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
- **Automated Tested:** yes — 15 focused backend tests / 89 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 26 steps / 40 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review, large
  application lists, real e-mail/push delivery, real Gmail content and actual
  external application submission.

## Known limitations

- Follow-up records are drafts only. There is no send endpoint and no delivery
  state.
- Interview preparation content does not include provider/model provenance;
  generated answers are labeled as drafts requiring review.
- Follow-up date and interview date continue to be edited in the Application
  notes and materials section to avoid duplicate controls.
- The UI does not expose document export buttons for generated drafts, although
  backend export endpoints remain available.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Followup-Interview-Preparation-Acceptance.md`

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
readiness, document export/resume management, guided workflow orchestration,
application timeline/status history and follow-up/interview preparation.
Capabilities #10, #11 and #12 keep their existing BLOCKED / NOT ACCEPTED live
statuses. No employer submission or e-mail occurred.

## Next recommended milestone

Add application execution evidence and manual submission confirmation controls
on `/jobs/:id` using the existing execution endpoints, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.
