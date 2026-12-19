# Application Document Export and Resume Management Acceptance (2026-11-30)

## Objective and selected milestone

Implement user-controlled Application Document Export and Resume Management within
`/jobs/:id`, reusing the existing resume, document export and application
preparation APIs.

This is a document preparation feature only. No automatic employer upload,
e-mail or application submission was introduced.

## Preliminary inspection findings

Inspected only the resume endpoints/controller, document export
endpoints/controller/service, Application model, JobDetails.vue, frontend resume
and application services, and existing document export tests.

### Existing resume contract

`GET /api/v1/profile/resumes` returns:

```json
{ "resumes": [ { "id": 1, "original_name": "resume.pdf", "mime_type": "application/pdf", "size": 123, "created_at": "..." } ] }
```

`POST /api/v1/profile/resumes` accepts a multipart `file` and allows only PDF
and DOCX files up to 5 MB. Uploads are stored privately under `resumes/{user_id}`.
`GET /api/v1/profile/resumes/{id}/download` is owner-only.

### Existing export contract

```http
GET /api/v1/applications/{application}/export/cover-letter/pdf
GET /api/v1/applications/{application}/export/cover-letter/docx
GET /api/v1/applications/{application}/export/resume/pdf
GET /api/v1/applications/{application}/export/resume/docx
```

All four are Sanctum-authenticated and owner-scoped. They return binary
responses with `Content-Disposition: attachment`. Resume exports generate a
draft from profile/application preparation data. Cover-letter exports use
preparation content when available and still generate a PDF/DOCX when content is
empty.

No backend code was changed.

## Implemented

| File | Change |
|---|---|
| `frontend/src/services/application.ts` | Added `exportApplicationDocument(id, kind, format)` using the existing export endpoints with `responseType: 'blob'` |
| `frontend/src/pages/JobDetails.vue` | Added an Application Documents and Resume section: current resume, resume selection/save, cross-user resume rejection handling, document availability and export buttons with loading/error states |
| `project-management/reports/Application-Document-Export-and-Resume-Management-Acceptance.md` | This report |
| `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md` | Dated addendum |
| `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md` | Dated addendum |

No backend controller, route, model, service, migration or storage behaviour
was changed.

### Resume management

- Lists the authenticated user's resumes through the existing profile API.
- Shows resume name and MIME type.
- Shows the currently associated application resume.
- Allows selecting an owned resume and saving it through the existing
  `PUT /api/v1/applications/{id}` endpoint.
- Rejects association of another user's resume with `422`.
- Preserves the original resume file and existing resume upload/download
  ownership rules.
- Does not upload or delete resumes from Job Details.

### Document export

- Cover-letter PDF and DOCX exports are enabled only when preparation content
  contains a cover letter.
- Resume PDF and DOCX exports are always available because the backend generates
  a draft from profile and preparation data.
- Export buttons show loading state and prevent concurrent exports.
- Export failures show an inline error without losing application data.
- Export links use the existing owner-scoped endpoints and browser download
  behaviour.

## Endpoint contracts reused

### Resume list

```http
GET /api/v1/profile/resumes
```

Returns `{ "resumes": [ { "id", "original_name", "mime_type", "size", "created_at" } ] }`.

### Resume association

```http
PUT /api/v1/applications/{id}
Content-Type: application/json
```

Request:

```json
{ "resume_id": 42 }
```

`200 OK` returns the updated application. `422` is returned for a missing or
foreign resume.

### Document exports

```http
GET /api/v1/applications/{id}/export/cover-letter/pdf
GET /api/v1/applications/{id}/export/cover-letter/docx
GET /api/v1/applications/{id}/export/resume/pdf
GET /api/v1/applications/{id}/export/resume/docx
```

All require Sanctum authentication and ownership. Cross-user access returns
`403`; anonymous access returns `401`.

## Authorization and isolation results

| Case | Expected | Result |
|---|---|---|
| Owner lists own resumes | `200`, owner's resumes only | PASS |
| Another user's resumes are not visible | Owner resume absent from other user's list | PASS |
| Owner associates an owned resume | `200`, `resume_id` persists and reloads | PASS |
| Another user's resume cannot be associated | `422` | PASS |
| Owner exports cover-letter PDF | `200`, PDF prefix `%PDF` | PASS |
| Owner exports cover-letter DOCX | `200`, DOCX/zip prefix `PK` | PASS |
| Owner exports resume PDF | `200`, PDF prefix `%PDF` | PASS |
| Owner exports resume DOCX | `200`, DOCX/zip prefix `PK` | PASS |
| Another user exports owner's document | `403` | PASS |
| Anonymous export | `401` | PASS |
| Existing application status after exports | Remains `draft` | PASS |
| Existing notes/materials/preparation remain functional | Unchanged | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='DocumentExportTest\|ApplicationTest'` | **OK — 16 tests, 53 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8108.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Doc-Export-Resume-20261130-f7a8b9c0d1`
- Evidence file: `evidence\doc-export-resume-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8108`
- Server PID 11068 was identity-verified, stopped after the run, and port 8108
  was free again.
- **28 captured steps and 30 assertions PASS.**

Verified over real HTTP with synthetic users and a job:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Synthetic resume rows were created for both users.
3. Owner created a synthetic job and tracked it as a `draft` application.
4. Owner prepared the application, generating cover-letter content.
5. Owner associated the owned resume; `resume_id` persisted and reloaded.
6. Association of the other user's resume returned `422`.
7. Owner's resume list contained only the owner's resume.
8. The other user's resume list contained only the other user's resume and not
   the owner's resume.
9. Cover-letter PDF returned `200` with `%PDF` prefix.
10. Cover-letter DOCX returned `200` with `PK` prefix.
11. Resume PDF returned `200` with `%PDF` prefix.
12. Resume DOCX returned `200` with `PK` prefix.
13. Cross-user export returned `403`.
14. Anonymous export returned `401`.
15. `/jobs/{id}` returned the SPA shell.
16. Built `JobDetails-*.js` contained "Application documents and resume",
    "Save resume association" and "Cover letter PDF".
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
- **Automated Tested:** yes — 16 focused backend tests / 53 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 28 steps / 30 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review,
  actual resume upload/download in this milestone, large application lists, real
  e-mail/push delivery, real Gmail content and actual external application
  submission.

## Known limitations

- Job Details associates existing resumes; it does not upload, delete or
  download resume files directly.
- Cover-letter exports are enabled in the UI only when preparation content
  contains a cover letter.
- Exported documents are generated drafts and require user review.
- Resume export uses profile/application preparation data rather than the stored
  resume file.
- Installer evidence remains stale after the SPA rebuild; that closed workstream
  was not reopened.

## Files created and modified

Created:

- `project-management/reports/Application-Document-Export-and-Resume-Management-Acceptance.md`

Modified:

- `frontend/src/services/application.ts`
- `frontend/src/pages/JobDetails.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The credential-free in-app workflow now covers discovery, exact job details,
saved jobs, notifications, saved-search alerts, explicit application tracking,
status management, application notes/materials, application preparation with
readiness and document export/resume management. Capabilities #10, #11 and #12
keep their existing BLOCKED / NOT ACCEPTED live statuses. No employer submission
or e-mail occurred.

## Next recommended milestone

Add application workflow orchestration and guided application steps on
`/jobs/:id` using the existing workflow endpoint, with explicit user
confirmation and no automatic submission, while preserving all existing
lifecycle rules.
