# Live HTTP Core Journey Acceptance (2026-11-29)

## Environment

- Fresh disposable root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\LiveHttp-Core-20261129-e2cd0a86`
- Laravel 12 served through `php artisan serve --host=127.0.0.1 --port=8088`.
- Disposable **SQLite** database in the acceptance root (migrated with
  `artisan migrate --force`); `APP_ENV=testing`, local fallback so no protected
  database is involved. **Port 3306 was never connected to or modified.**
- Synthetic user `synthetic.seeker@example.invalid` and synthetic jobs only.
- No Runtime Manager, installer or service was started or changed.

## Method

Real HTTP requests with a persistent Sanctum session (`/sanctum/csrf-cookie`,
login, then authenticated endpoints). Responses were parsed from actual HTTP
bodies; binary exports were written to evidence files and opened/validated.
No feature test, no direct service call and no in-process kernel request was
used for these results.

## Results

19 HTTP steps, all 200/201. Evidence:
`evidence/live-http-journey-evidence-02.json`; scripts
`evidence/seed.php`, `evidence/live-http-journey-02.ps1`; exported files
`evidence/live-core-cover-letter.pdf` (24,562 B) and
`evidence/live-core-cover-letter.docx` (7,534 B).

| Step | Endpoint | Status |
|---|---|---|
| login | `POST /api/v1/auth/login` | 200 |
| discover | `GET /api/v1/jobs?page=1&per_page=15` | 200 |
| create synthetic job | `POST /api/v1/jobs` | 201 |
| job detail | `GET /api/v1/jobs/{id}` | 200 |
| recommended | `GET /api/v1/jobs/recommended?per_page=50` | 200 |
| create application | `POST /api/v1/applications` | 201 |
| prepare | `POST /api/v1/applications/{id}/preparation` | 201 |
| readiness / workflow | `GET .../readiness`, `GET .../workflow` | 200 / 200 |
| execution prepare | `POST .../execution/prepare` | 201 |
| confirm without approval | `POST .../execution/confirm` | 200 |
| confirm without evidence | `POST .../execution/confirm` | 200 |
| confirm with approval + evidence | `POST .../execution/confirm` | 200 |
| application after approval | `GET /api/v1/applications/{id}` | 200 |
| export PDF / DOCX | `GET .../export/cover-letter/{pdf,docx}` | 200 / 200 |
| SPA shell / entry bundle / applications bundle | `GET /`, bundles | 200 / 200 / 200 |

### Verified checks

- Authentication and user-owned authorization: login established a session;
  all later calls used it.
- Discovery returned 2 synthetic jobs; a new job was created over HTTP and
  returned 201; eligibility statuses were
  `met,missing,unknown,unknown,unknown,met,met`; matched skills `PHP,Laravel`
  (no fabricated data).
- Mock provenance survived the API response: `generated_by_provider=mock`,
  `is_mock_draft=true`, zero invented skills, 2 missing-information items.
- Amber mock-draft badge: the served Applications bundle
  `/build/assets/Applications-Pv3WGM3i.js` contained both
  `Mock-generated draft` and `text-amber-700` (served over HTTP).
- Approval safety: without explicit approval → `awaiting_user_action`; with
  approval but no evidence → `awaiting_user_action`; with both →
  `submitted_confirmed`, evidence verification `user_reported_unverified`.
  Application status after approval remained `draft` — no automatic submission.
- Export integrity: PDF starts `%PDF-1.7`; DOCX starts `PK\x03\x04`, and its
  `word/document.xml` contains `Mock-generated draft` (2,285 bytes XML).

## Status

- **Implemented:** no new product code for WP1; evidence scripts only.
- **Automated Tested:** previous 183 tests not repeated; affected WP2 changes
  later re-ran 150 tests / 984 assertions with no failures.
- **Live Tested:** YES — complete journey over real HTTP, as above.
- **Accepted:** credential-free Discover → Assess → Prepare → Approve → Export
  at HTTP level.
- **Blocked:** real AI provider live, Gmail live, browser automation live,
  installed-desktop journey — unchanged external gates.
- **Not Tested:** real browser DOM interaction (badge was verified in the
  served bundle plus API provenance), actual external submission, real e-mail.

## Limitation

`execution/prepare` returned `execution_status=failed` because no Python worker
was running in this disposable environment. The approval gate still behaved
honestly; this is recorded rather than suppressed. After WP2 the SPA was
rebuilt, so the bundle hash in this evidence predates the final build; the
assertion was valid at capture time.

## Next milestone

Saved-search execution → alert → job navigation → follow-up draft workflow
(Work Package 2), completed in `Saved-Search-Alert-Followup-Draft-Acceptance.md`.
