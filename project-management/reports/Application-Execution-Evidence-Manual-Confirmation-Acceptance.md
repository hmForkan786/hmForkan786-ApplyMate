# Application Execution Evidence & Manual Submission Confirmation Acceptance (2026-11-30)

## Objective and selected milestone

Improve the existing application execution experience on `/jobs/:id` so users can
review execution requirements, record manual submission evidence and explicitly
confirm an application outcome.

This milestone uses existing execution contracts only. No automatic external
submission, e-mail, browser automation, queue execution or employer
communication was introduced.

## Preliminary inspection findings

Inspected only the execution routes/controller/service, Application model,
execution frontend service, JobDetails.vue and existing execution tests.

### Existing execution contract

```http
GET  /api/v1/applications/{application}/execution
POST /api/v1/applications/{application}/execution/prepare
PATCH /api/v1/applications/{application}/execution
POST /api/v1/applications/{application}/execution/confirm
```

- `GET` returns the persisted execution state. If none exists, it returns an
  `unknown` state with a warning.
- `POST /prepare` builds a deterministic field mapping, may queue read-only
  browser form analysis, and returns `201`.
- `PATCH` updates reviewed field mappings and manual notes.
- `POST /confirm` requires:
  - `explicit_user_confirmation: true`
  - `outcome`: `submitted`, `failed`, `awaiting_user_action` or `unknown`
  - evidence for a `submitted` outcome
- `submitted` without evidence remains `awaiting_user_action`.
- Explicit confirmation without evidence does not record submission.
- Explicit confirmation with evidence records `submitted_confirmed` and stores
  an `evidence_record`.
- `failed` and `unknown` outcomes are recorded safely.
- Confirm does not change Application status or `applied_date`.
- Confirm does not submit anything to an employer.

No backend code was changed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added execution status labels, manual requirements, recorded evidence display, apply URL, warnings/errors, review notes, outcome recording and refresh of application detail after confirmation |
| `project-management/reports/Application-Execution-Evidence-Manual-Confirmation-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, service, migration or lifecycle behaviour
was changed.

### Execution evidence UI

- Displays execution status using presentation labels:
  - `prepared` → Prepared
  - `awaiting_user_action` → Awaiting manual submission
  - `submitted_confirmed` → Manually confirmed by the user
  - `failed` → Execution blocked
  - `unknown` → Execution result unknown
- Displays apply URL, warnings, errors and manual requirements.
- Displays recorded evidence type, description, verification and timestamp.
- Allows saving execution review notes.
- Allows recording an outcome with explicit confirmation and evidence.
- Prevents concurrent confirmation requests.
- Refreshes execution and application detail after confirmation.
- Clearly states that recording an outcome only updates internal tracking and
  does not submit an application.

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner prepares execution | `201`, execution state created | PASS |
| Owner reviews execution state | `200`, persisted state returned | PASS |
| Owner saves review notes | `200`, notes persist | PASS |
| Confirm without evidence | `200`, remains `awaiting_user_action`, evidence null | PASS |
| Confirm with evidence | `200`, `submitted_confirmed`, evidence persisted | PASS |
| Confirm without explicit approval | `200`, remains `awaiting_user_action` | PASS |
| Failed outcome | `200`, status `failed` | PASS |
| Application status after confirmation | Remains `draft`, `applied_date` null | PASS |
| Cross-user execution show | `403` | PASS |
| Cross-user execution prepare | `403` | PASS |
| Cross-user execution review | `403` | PASS |
| Cross-user execution confirm | `403` | PASS |
| Anonymous execution show | `401` | PASS |
| Missing application execution | `404` | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationExecutionAssistantTest\|ApplicationTest'` | **OK — 19 tests, 142 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8112.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Execution-Evidence-20261130-d1e2f3a4b5`
- Evidence file: `evidence\execution-evidence-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8112`
- Server PID 11068 was identity-verified, stopped after the run, and port 8112
  was free again.
- **29 captured steps and 40 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job with a safe public apply URL.
3. Owner tracked the job as a `draft` application.
4. Owner prepared execution assistance; response was `201` and status
   `awaiting_user_action`.
5. Execution state reloaded successfully.
6. Execution review notes persisted.
7. Confirm without evidence remained `awaiting_user_action` and evidence was
   null.
8. Confirm with evidence returned `submitted_confirmed` and persisted evidence.
9. Confirm without explicit approval remained `awaiting_user_action`.
10. Failed outcome returned `failed`.
11. Application status remained `draft` and `applied_date` remained null.
12. Cross-user execution show, prepare, review and confirm returned `403`.
13. Anonymous execution show returned `401`.
14. Missing application execution returned `404`.
15. `/jobs/{id}` returned the SPA shell.
16. Built `JobDetails-*.js` contained "Recorded execution evidence" and
    "Record outcome".
17. Exactly one application existed and no mail log was written.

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
- **Automated Tested:** yes — 19 focused backend tests / 142 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 29 steps / 40 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. `POST /execution/prepare` can queue
  browser-worker activity and remains available only through the backend API; the
  Job Details UI does not call it. Gmail live OAuth, browser automation live
  qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review, large
  application lists, real e-mail/push delivery, real Gmail content and actual
  external application submission.

## Known limitations

- Execution preparation that has not been started is reported as not started.
  The UI does not call `POST /execution/prepare` because that endpoint can queue
  browser-worker activity.
- Recorded execution evidence is user-provided and is not independently
  verified.
- Confirming an outcome does not change Application status or `applied_date`.
- The UI does not expose document export buttons for execution evidence.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Execution-Evidence-Manual-Confirmation-Acceptance.md`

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
application timeline/status history, follow-up/interview preparation and
execution evidence/manual confirmation. Capabilities #10, #11 and #12 keep
their existing BLOCKED / NOT ACCEPTED live statuses. No employer submission or
e-mail occurred.

## Next recommended milestone

Add application analytics and reporting on `/jobs/:id` using the existing
analytics and application data, with explicit user confirmation and no
automatic submission, while preserving all existing lifecycle rules.
