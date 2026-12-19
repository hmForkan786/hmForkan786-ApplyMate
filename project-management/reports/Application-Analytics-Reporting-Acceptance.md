# Application Analytics & Reporting Acceptance (2026-11-30)

## Objective and selected milestone

Add a user-facing Application Analytics & Reporting experience using the
existing owner-scoped analytics endpoint and Analytics page.

This is a read-only reporting milestone. No application status mutation,
execution confirmation, application submission, e-mail, Gmail access, browser
automation, queue execution or AI generation was introduced.

## Preliminary inspection findings

Inspected only the analytics route/controller/service, Analytics.vue, frontend
analytics service/type, existing analytics tests and prior acceptance reports.

Existing backend contract:

```http
GET /api/v1/analytics/applications?from=YYYY-MM-DD&to=YYYY-MM-DD
```

`AnalyticsController::index` validates optional `from` and `to` dates and calls
`ApplicationAnalyticsService::summarize(user, from, to)`.

The service aggregates the authenticated user's applications by `created_at`.
It returns:

- `total_applications`
- `by_status`
- `applications_over_time`
- `interview_count`
- `offer_count`
- `rejected_count`
- `interview_rate`
- `offer_rate`
- `rejection_rate`
- `response_rate`
- `prepared_count`
- `preparation_rate`
- `ready_count`
- `readiness_rate`
- `definitions`
- `insufficient_data`

No backend code or schema change was required.

## Implemented

No new implementation was required for this milestone. The existing
Application Analytics page and endpoint already provide the requested
user-facing reporting experience.

Existing implementation verified:

| File | Role |
|---|---|
| `backend/app/Http/Controllers/Api/V1/AnalyticsController.php` | Sanctum-authenticated analytics endpoint |
| `backend/app/Services/ApplicationAnalyticsService.php` | Owner-scoped aggregation from persisted applications |
| `frontend/src/pages/Analytics.vue` | Analytics page with date range, stat cards, status distribution, activity bars, definitions and empty state |
| `frontend/src/services/job.ts` | `getApplicationAnalytics(params)` client |
| `frontend/src/types/job.ts` | `ApplicationAnalytics` type |

## Metric definitions

- `total_applications`: applications created by the authenticated user within
  the selected date range.
- `by_status`: count of applications grouped by current status.
- `applications_over_time`: applications grouped by `created_at` date.
- `interview_count`: applications with an interview date or status
  `interview`/`offer`.
- `offer_count`: applications with status `offer`.
- `rejected_count`: applications with status `rejected`.
- `interview_rate`: `interview_count / total_applications * 100`.
- `offer_rate`: `offer_count / total_applications * 100`.
- `rejection_rate`: `rejected_count / total_applications * 100`.
- `response_rate`: applications that moved beyond `draft`/`saved` or have an
  applied date, divided by total applications.
- `prepared_count`: applications with an `ApplicationPreparation` record.
- `preparation_rate`: `prepared_count / total_applications * 100`.
- `ready_count`: applications assessed as `ready`.
- `readiness_rate`: `ready_count / total_applications * 100`.

Important distinctions:

- Status distribution uses current application status only.
- Time-based metrics use `created_at`.
- Manually recorded execution outcomes are not counted as employer submissions.
- Interview attendance is not inferred from an interview date.
- Offers and rejections come only from application status.
- Empty data returns `insufficient_data: true`.

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner loads analytics with applications | `200`, totals and status distribution correct | PASS |
| Date range filtering | `200`, only in-range applications counted | PASS |
| Another user loads analytics | `200`, zero totals and `insufficient_data: true` | PASS |
| Anonymous analytics | `401` | PASS |
| No application data | `200`, `insufficient_data: true`, null rates | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='ApplicationAnalyticsTest'` | **OK — 5 tests, 45 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 173 modules transformed** |
| Git diff check | **PASS** |
| Staged files | **0** |

The frontend build emitted the same pre-existing non-fatal Vite advisory about
the auth store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8113.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Analytics-Reporting-20261130-e2f3a4b5c6`
- Evidence file: `evidence\analytics-reporting-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8113`
- Server PID 11068 was identity-verified, stopped after the run, and port 8113
  was free again.
- **19 captured steps and 40 assertions PASS.**

Verified over real HTTP with synthetic users and jobs:

1. Synthetic owner and other user registered with CSRF cookies and `.invalid`
   e-mails.
2. Owner created five synthetic jobs.
3. Owner tracked five applications with statuses `draft`, `applied`,
   `interview`, `offer` and `rejected`.
4. Analytics returned `total_applications: 5`.
5. Status counts were correct: one each for draft, applied, interview, offer and
   rejected.
6. Interview count was at least 2.
7. Offer count was 1 and rejection count was 1.
8. Date-range filtering returned 5 in-range applications.
9. Other user's analytics returned total 0 and `insufficient_data: true`.
10. Anonymous analytics returned `401`.
11. `/analytics` returned the SPA shell.
12. Built `Analytics-*.js` contained "Applications by status" and
    "Applications over time".
13. Five applications existed and no mail log was written.

Safety observations:

- Port 8000 remained PID 10224 and port 3306 remained PID 8312 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- `.env`, XAMPP/global Windows configuration, unrelated processes, protected
  roots and the Git index were not modified.
- No real user data, Gmail token, external mail, browser automation or
  application submission was used.

## Status breakdown

- **Implemented:** yes, using the existing Analytics page and endpoint
- **Automated Tested:** yes — 5 focused backend tests / 45 assertions and
  strict frontend build PASS
- **Live Tested:** yes — isolated SQLite HTTP, 19 steps / 40 checks
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated.
- **Not Tested:** real browser DOM interaction, responsive visual review,
  large application lists, real e-mail/push delivery, real Gmail content and
  actual external application submission.

## Known limitations

- Analytics uses `created_at` for time-based metrics.
- Status distribution uses current status only.
- Manually recorded execution outcomes are not counted as employer submissions.
- Interview attendance is not inferred from interview dates.
- Rates are null when there is insufficient data.
- No new backend endpoint or schema change was introduced.

## Files created and modified

Created:

- `project-management/reports/Application-Analytics-Reporting-Acceptance.md`

Modified:

- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The credential-free in-app workflow now covers discovery, exact job details,
saved jobs, notifications, saved-search alerts, explicit application tracking,
status management, application notes/materials, application preparation with
readiness, document export/resume management, guided workflow orchestration,
application timeline/status history, follow-up/interview preparation, execution
evidence/manual confirmation and application analytics/reporting. Capabilities
#10, #11 and #12 keep their existing BLOCKED / NOT ACCEPTED live statuses.
No employer submission or e-mail occurred.

## Next recommended milestone

Add application document export and resume management controls on `/jobs/:id`
using the existing export and resume endpoints, with explicit user confirmation,
while preserving all existing lifecycle rules.
