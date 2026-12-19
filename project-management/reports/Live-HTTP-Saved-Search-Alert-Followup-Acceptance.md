# Live HTTP Saved Search, Alert & Follow-up Acceptance (2026-11-30)

## Verdict

**ACCEPTED WITH DOCUMENTED LIMITATION.** All user-facing workflow steps were
executed as real HTTP requests against the product backend with a fresh,
disposable SQLite database. Every expected status and all ten acceptance checks
passed. Alert generation itself has **no HTTP endpoint** in the product; it was
executed by the existing `SavedSearchAlertService` through an acceptance-only CLI
harness against the **same database**. Therefore this is a live workflow
acceptance, not a pure end-to-end HTTP-only acceptance. No product source was
changed and no environment configuration was modified.

## Environment and safety

- Project root unchanged: `C:\xampp\htdocs\Laravel\ApplyMate`.
- Product backend used: `C:\xampp\htdocs\Laravel\ApplyMate\backend`.
- Isolated acceptance root (created fresh, verified absent first):
  `%LOCALAPPDATA%\ApplyMate-Acceptance\LiveHttp-SavedSearch-20261130-1c1255bcb3`.
- Database: acceptance-root `database.sqlite`; migrated with env-only overrides.
  **Port 3306 was never connected to, migrated, seeded, or modified.**
- Isolated loopback server: `http://127.0.0.1:8094`, PID recorded in
  `evidence/server-pid.txt`, started only for this run and stopped afterwards.
- Existing server on port 8000: PID **18580**, `php.exe`, command line pointed at
  the project-root Laravel app (Runtime Manager/SPA), not the product backend
  (`/api/v1/saved-searches` returned SPA HTML there). It was **inspected only**:
  not stopped, restarted or reconfigured.
- XAMPP Apache and MySQL were not stopped, restarted, reconfigured or modified.
  Rechecked after cleanup: port 8000 still PID 18580; port 3306 still listening;
  acceptance ports 8093/8094 had zero listeners.
- No `.env` secret was read or printed. No Gmail, real AI provider, browser
  automation or external mail service was used.

## Evidence

- Final evidence:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\LiveHttp-SavedSearch-20261130-1c1255bcb3\evidence\live-http-savedsearch-evidence.json`
- HTTP client: `evidence/live-http-savedsearch.ps1`
- Alert harness: `evidence/execute-alert.php`
- Migration/server logs: `evidence/migrate.log`, `evidence/server-stdout.log`,
  `evidence/server-stderr.log`
- A previously created disposable root
  `LiveHttp-SavedSearch-20261130-b211f7b9fd` is preserved as diagnostic evidence
  of a watermark second-boundary edge; it was not reused or overwritten.

## Actual requests and responses

All paths below are relative to `http://127.0.0.1:8094`. Credentials, cookies and
session tokens are deliberately omitted.

| # | Method | Path / operation | Status | Relevant result |
|---|---|---|---|---|
| 1–6 | GET/POST | `/sanctum/csrf-cookie`, `/api/v1/auth/register` (2 synthetic users) | 204/201 | Owner id 1, other id 2; `.invalid` synthetic e-mails |
| 7 | POST | `/api/v1/saved-searches` | 201 | id 1; criteria `q=PHP`, `country=DE`, `remote_type=remote`; alerts on, 60 min |
| 8–10 | POST | `/api/v1/jobs` ×3 | 201 | jobs 1–2 match; job 3 (`Data Scientist`, US, on_site) does not |
| 11 | GET | `/api/v1/jobs?q=PHP&remote_type=remote&country=DE&per_page=50` | 200 | `total=2`; ids `[2,1]`; id 3 excluded |
| 12 | GET | `/api/v1/jobs?q=Data&per_page=50` | 200 | id 3 exists, confirming deliberate exclusion above |
| 13 | CLI | `SavedSearchAlertService::processSearch()` ×2, same SQLite DB | exit 0 | alerts created per run `[2,0]`; linked jobs `[2,1]` |
| 14 | GET | `/api/v1/notifications` | 200 | 2 job alerts; `job_listing_id` 2 and 1; dedup keys `job_alert:1:2`, `job_alert:1:1` |
| 15–16 | GET | `/api/v1/jobs/2`, `/api/v1/jobs?q=Remote%20PHP%20Platform%20Engineer...` | 200/200 | Alert link resolves to job 2 by id and by query |
| 17–18 | GET | `/api/v1/jobs/1`, `/api/v1/jobs?q=Senior%20PHP%20Engineer...` | 200/200 | Alert link resolves to job 1 by id and by query |
| 19 | POST | `/api/v1/applications` | 201 | application 1 for alerted job 2, status `applied` |
| 20 | POST | `/api/v1/applications/1/follow-up` | 201 | `status=saved_draft`, `draft_only=true`, `sent_at=null`, mock-labelled subject/body |
| 21 | PATCH | `/api/v1/applications/1/follow-up` | 200 | edited subject/body returned; draft-only state unchanged |
| 22 | GET | `/api/v1/applications/1/follow-up` | 200 | edited body persisted; `sent_at` still null |
| 23–26 | GET/PATCH | other user on saved search 1, notification 1, application 1 follow-up (show/update) | **403 ×4** | ownership enforced |

## Acceptance checks

| Criterion | Result | Evidence |
|---|---|---|
| Search filters work | PASS | HTTP step 11 returned only the two PHP/remote/DE jobs |
| Matching jobs detected | PASS | ids 1 and 2 returned by HTTP search |
| Non-matching jobs excluded | PASS | job 3 excluded from filtered search but present in step 12 |
| No duplicate alerts on repeat | PASS | service runs `[2,0]`; notification count stayed 2 |
| Alert-to-job associations correct | PASS | notification `job_listing_id` 1/2 with matching dedup keys and eager-loaded job relation |
| Alert opens correct job | PASS | steps 15–18 returned the exact linked job by id and by title query |
| Ownership enforced | PASS | four 403 responses for the second synthetic user |
| Draft create/edit/persist | PASS | steps 20–22 |
| Draft-only state maintained | PASS | `saved_draft`, `draft_only=true`, `sent_at=null` on create, edit and reload |
| No e-mail sent | PASS | `MAIL_MAILER=log`, mail log absent (0 bytes), no mail transport attempt detected |

No `/send`, `/deliver` or `/api/v1/email/*` endpoint was invoked. The follow-up
content was explicitly labelled as mock/placeholder text.

## Status breakdown

- **Implemented:** no new product code; existing saved-search, notification and
  follow-up-draft modules were reused as-is.
- **Automated Tested:** earlier focused/regression suites (4 tests / 37
  assertions and 150 tests / 984 assertions) remain the automated evidence.
  They were **not repeated** because this task changed no product source.
- **Live Tested:** YES — 25 HTTP steps with expected statuses plus one clearly
  labelled CLI alert execution against the same disposable database.
- **Accepted:** live workflow at API/HTTP level for synthetic data, with the
  alert-execution limitation stated above.
- **Blocked:** pure HTTP-only alert execution (no product endpoint exists);
  Gmail OAuth live, browser automation live and desktop journey remain blocked
  by unchanged owner/runtime gates. Workstream 1 Stage G is not reopened.
- **Not Tested:** real browser DOM interaction, real AI provider output quality,
  Gmail delivery/classification, real external application submission,
  long-duration scheduler behaviour.

## Next milestone recommendation

The next independent, credential-free capability is **live HTTP acceptance of
Profile → Resume Analysis → Eligibility evidence** (roadmap capabilities #3 and
#6) using fresh synthetic data. Employer communication remains deferred until
the owner approves Gmail OAuth; browser automation and desktop work remain
blocked by their existing gates. No Runtime Manager, installer, service,
auto-send or submission-automation work is included.
