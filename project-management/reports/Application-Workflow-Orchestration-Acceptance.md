# Application Workflow Orchestration Acceptance (2026-11-30)

## Objective and selected milestone

Implement a guided Application Workflow on `/jobs/:id` using the existing
application workflow endpoint and services.

The workflow organizes existing preparation, readiness, execution, tracking,
resume, document and eligibility capabilities into one read-only guided view.
No duplicate preparation, readiness, execution or document system was introduced.

## Preliminary inspection findings

Inspected only the workflow controller/service, frontend job workflow service,
JobDetails.vue and existing workflow tests.

- `GET /api/v1/jobs/{job}/workflow` accepts an optional `application_id`.
- `GET /api/v1/applications/{application}/workflow` is owner-scoped.
- `ApplicationWorkflowService::summarize()` is read-only. It does not create,
  update or delete records.
- The workflow derives state from existing records:
  - job discovery and match
  - readiness assessment
  - resume availability and analysis
  - application tracking
  - readiness completion
  - preparation and cover letter
  - document export availability
  - review/confirmation state
  - manual external application state
  - optional interview preparation and follow-up
- Workflow steps include `key`, `label`, `completed`, `optional`, `status`,
  `action` and `reason`.
- `manual_approval_required` is always `true`.
- The disclaimer states that workflow progress is derived from existing records
  and external application is always manual.

No backend code was changed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/pages/JobDetails.vue` | Added an Application Workflow section: load/refresh workflow, progress bar, ordered steps with status badges and reasons, action buttons that scroll to existing sections, and missing-prerequisite explanations |
| `project-management/reports/Application-Workflow-Orchestration-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, service or lifecycle behaviour was changed.

### Workflow UI behaviour

- Loads `GET /api/v1/applications/{id}/workflow` when an application exists.
- Displays current stage, completed/total counts and progress bar.
- Displays readiness label and deterministic match score.
- Displays each step's label, status, completion and reason.
- Provides action buttons for existing workflow actions such as tracking,
  preparation and document export.
- Action buttons scroll to the relevant existing Job Details section.
- Refreshes after successful application tracking, status updates, notes
  updates, preparation saves, readiness updates and resume association.
- Preserves all existing Job Details sections.

## Endpoint contract reused

```http
GET /api/v1/jobs/{job}/workflow
GET /api/v1/applications/{application}/workflow
```

`GET /api/v1/jobs/{job}/workflow` accepts an optional `application_id` query
parameter. If omitted, the backend looks up an application for the current user
and job.

`GET /api/v1/applications/{application}/workflow` requires Sanctum
authentication and ownership.

`200 OK` returns:

```json
{
  "workflow": {
    "job_id": 42,
    "application_id": 7,
    "application_status": "draft",
    "current_stage": "resume_available",
    "completed_count": 4,
    "total_count": 18,
    "readiness_status": "needs_preparation",
    "readiness_label": "Needs preparation",
    "match_score": 82,
    "eligibility": "potentially_eligible",
    "steps": [
      {
        "key": "application_created",
        "label": "Application tracked in ApplyMate",
        "completed": true,
        "optional": false,
        "status": "completed",
        "action": null,
        "reason": "Application record exists."
      }
    ],
    "pending_actions": [],
    "prepared_documents": {
      "cover_letter": false,
      "resume_export": false,
      "interview_prep": false,
      "follow_up": false
    },
    "manual_approval_required": true,
    "disclaimer": "Workflow progress is derived from existing records. External application is always manual; ApplyMate never submits applications automatically."
  }
}
```

Invalid job id returns `404`; cross-user application workflow returns `403`;
anonymous access returns `401`.

## Side-effect analysis

- `GET /jobs/{job}/workflow` and `GET /applications/{application}/workflow` are
  read-only.
- They do not create applications, prepare materials, export documents, submit
  applications, send e-mail or trigger browser automation.
- Workflow state is derived from existing persisted records and deterministic
  readiness assessment.

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner loads workflow for own application | `200`, workflow attached | PASS |
| Owner loads job workflow before tracking | `200`, `application_id: null` | PASS |
| Workflow reflects tracked application | `application_created` completed | PASS |
| Cross-user application workflow | `403` | PASS |
| Invalid job id | `404` | PASS |
| Anonymous workflow | `401` | PASS |
| Existing Job Details features | Unchanged | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationWorkflow\|ApplicationPreparation\|ApplicationReadiness\|ApplicationExecution'` | **OK — 29 tests, 244 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8109.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Workflow-Orchestration-20261130-a8b9c0d1e2`
- Evidence file: `evidence\workflow-orchestration-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8109`
- Server PID 11068 was identity-verified, stopped after the run, and port 8109
  was free again.
- **20 captured steps and 22 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created a synthetic job.
3. Workflow before tracking returned `200` with `application_id: null`.
4. Owner tracked the job as an application.
5. Workflow after tracking returned `200` with the application attached and
   `application_created` completed.
6. Cross-user application workflow returned `403`.
7. Invalid job workflow returned `404`.
8. Anonymous workflow returned `401`.
9. `/jobs/{id}` returned the SPA shell.
10. Built `JobDetails-*.js` contained "Application workflow" and
    "Refresh workflow".
11. Exactly one application existed and no mail log was written.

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
- **Live Tested:** yes — isolated SQLite HTTP, 20 steps / 22 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review, large
  application lists, real e-mail/push delivery, real Gmail content and actual
  external application submission.

## Known limitations

- Workflow steps are presentation guidance derived from backend state; they do
  not introduce new lifecycle states.
- Workflow action buttons scroll to existing sections rather than invoking
  separate workflow mutations.
- The UI does not display interview preparation or follow-up drafts unless they
  are created through their existing endpoints.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Workflow-Orchestration-Acceptance.md`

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
readiness, document export/resume management and guided workflow orchestration.
Capabilities #10, #11 and #12 keep their existing BLOCKED / NOT ACCEPTED live
statuses. No employer submission or e-mail occurred.

## Next recommended milestone

Add application timeline and status history visibility on `/jobs/:id` using
the existing application detail and status history data, while preserving all
existing lifecycle rules and no automatic submission behaviour.
