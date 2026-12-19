# Saved Search Manual Alert Check Acceptance (2026-11-30)

## Objective and selected milestone

Implement the previously documented missing product endpoint for user-initiated
saved-search alert execution. The gap was recorded in
`Saved-Search-Alert-Followup-Draft-Acceptance.md` (“no dedicated HTTP 'execute
now' endpoint”) and in the previous roadmap addendum.

The milestone closes that gap with one authenticated, owner-scoped action that
reuses the existing `SavedSearchAlertService::processSearch()` and returns the
actual number of in-app notifications created. No e-mail, push notification,
Gmail integration, auto-send or application submission was introduced.

## Confirmed service contract before implementation

`backend/app/Services/SavedSearchAlertService.php` exposes:

```php
public function processSearch(SavedSearch $search): int
```

Confirmed behaviour:

- Reads the saved search's structured criteria and user.
- Uses `last_alerted_at` as the per-search watermark; only jobs created after
  that timestamp are considered newly discovered.
- Applies the existing `JobSearchCriteriaService` filters and, when present,
  deterministic `min_match_score` matching.
- Creates notifications with stable dedup key
  `job_alert:<saved_search_id>:<job_listing_id>`; duplicate inserts are
  suppressed by the existing unique constraint.
- Updates `last_alerted_at` after the run.
- Returns the integer count of notifications actually created by that run,
  including `0`.

The endpoint therefore reports this return value directly and does not count
matching jobs or synthesize a number.

## Implemented

| File | Change |
|---|---|
| `backend/app/Http/Controllers/Api/V1/SavedSearchController.php` | Injects `SavedSearchAlertService` and adds `check()` with ownership, disabled-alert, service-failure and safe-response handling |
| `backend/routes/api.php` | Adds `POST /api/v1/saved-searches/{savedSearch}/check` to the authenticated saved-search group |
| `frontend/src/services/savedSearch.ts` | Adds `SavedSearchCheckResult` and `checkSavedSearch()` using the shared API client |
| `frontend/src/pages/SavedSearches.vue` | Adds per-search Check Now, loading lock, success/zero/error states, refreshed watermark and unread-alert count |
| `backend/tests/Feature/SavedSearch/SavedSearchManualAlertCheckTest.php` | Adds 8 focused endpoint tests |

### Endpoint contract

```http
POST /api/v1/saved-searches/{savedSearch}/check
Accept: application/json
Content-Type: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

Requires Sanctum SPA session authentication and ownership of the saved search.

Success (`201 Created`):

```json
{
  "message": "2 new in-app alerts created.",
  "alerts_created": 2,
  "saved_search": {
    "id": 1,
    "name": "Remote PHP check",
    "alerts_enabled": true,
    "last_alerted_at": "2026-11-30T10:42:25.000000Z"
  }
}
```

Zero-result success uses the same status with `"alerts_created": 0` and
`"message": "No new alerts created."`.

Defined error responses:

| Status | Condition | Message |
|---|---|---|
| `401` | Anonymous request | Laravel unauthenticated response |
| `403` | Saved search belongs to another user | `Forbidden.` |
| `404` | Saved search id does not exist | Laravel model-not-found response |
| `422` | Saved search has alerts disabled | `Enable alerts before checking this saved search.` |
| `500` | Service throws an unexpected exception | `The saved-search alert check could not be completed.` |
| `503` | Service encounters a database/schema query exception | `The saved-search alert check is temporarily unavailable.` |

Exception messages are logged server-side only and are not returned to the
client. The existing ownership convention is preserved: cross-user access is
`403`, matching show/update/delete for saved searches.

### Frontend behaviour

- `Check Now` is shown for every saved search and disabled when alerts are off.
- A per-search loading state shows `Checking…`; a guard prevents duplicate
  concurrent requests for the same id.
- Success shows the backend count/message; zero is stated explicitly.
- After success, the page refreshes saved searches through the existing
  `GET /saved-searches` API and unread alerts through the existing
  `GET /notifications/unread-count` API.
- API failures set a per-card error and keep the current saved-search list.
  `401/419`, `403/404`, `422` and generic failures have distinct user-facing
  messages.
- Existing Run, Rename, Alerts toggle, frequency and Delete behaviour was not
  changed.

## Alert service reuse

No alert matching, deduplication or persistence logic was duplicated in the
controller. The endpoint calls only:

```php
$alertsCreated = $this->alertService->processSearch($savedSearch);
```

A focused test mocks the service and returns `7` while two matching jobs exist;
the endpoint returns `7`, not `2`, and creates no notification itself. This is
direct evidence that the count comes from the service's created-alert result.

## Duplicate prevention evidence

- Live HTTP first check returned `2` alerts for two synthetic PHP jobs.
- Immediate repeat check returned `0` and the message `No new alerts created.`
- `GET /api/v1/notifications` returned exactly two `job_alert` rows with dedup
  keys `job_alert:1:<jobA>` and `job_alert:1:<jobB>`, both linked to the correct
  `job_listing_id`.
- Automated test `test_repeated_checks_do_not_create_duplicate_alerts` repeats
  the same contract and asserts the notification count stays at two.

## Authorization test results

| Test | Result |
|---|---|
| Authenticated owner can check and receives actual count | PASS |
| Service return value is used, not total matching jobs | PASS |
| Repeated checks create no duplicate alerts | PASS |
| Another user receives `403` and never invokes the service | PASS |
| Anonymous request receives `401` | PASS |
| Invalid saved search receives `404` | PASS |
| Disabled alerts receive `422` and never invoke the service | PASS |
| Service failure returns safe `500` without leaking exception detail | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='SavedSearchManualAlertCheckTest'` | **OK — 8 tests, 46 assertions** |
| Focused regression: `SavedSearchManualAlertCheckTest`, `SavedSearchTest`, `SavedSearchAlertFollowupTest`, `SavedJobsPageContractTest`, `NotificationTest` | **OK — 27 tests, 183 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 168 modules transformed** |

The focused test excludes only the unrelated `TrackRuntimeActivity` middleware
because several HTTP requests are intentionally issued in one test; auth,
routing, controller and service behaviour remain fully exercised. The frontend
build emitted the same pre-existing non-fatal Vite advisory about the auth store
import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8099.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\SavedSearch-CheckNow-20261130-c4e8a1f0b2`
- Evidence file: `evidence\saved-search-check-now-evidence.json`
- HTTP client: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8099`
- Server PID 15536 was identity-verified against `backend/server.php`, stopped
  after the run, and port 8099 was free again.
- **25 captured steps and 34 assertions PASS.**

Verified over real HTTP with synthetic users/jobs:

1. Two synthetic users registered with CSRF cookies and `.invalid` e-mails.
2. Owner created an alerts-enabled saved search; watermark was initialized.
3. Two synthetic PHP/remote jobs were created after the watermark.
4. Owner Check Now returned `alerts_created: 2` and a refreshed watermark.
5. Immediate repeat returned `alerts_created: 0` and the explicit zero message.
6. Owner notifications contained exactly two job alerts with correct dedup keys
   and linked job ids.
7. A disabled saved search returned `422` without creating alerts.
8. The other user received `403`; an invalid id received `404`; a CSRF-valid
   anonymous request received `401`.
9. The other user's notification list stayed empty.
10. `GET /saved-searches` served the SPA shell; the built `SavedSearches-*.js`
    asset contained both `Check Now` and the unread-count refresh path.
11. `GET /api/v1/applications` returned zero applications and the log mailer
    wrote no mail log.

Safety observations:

- Port 8000 remained PID 18580 and port 3306 remained PID 3936 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- XAMPP/global Windows configuration, unrelated processes, `.env` files,
  protected roots and the Git index were not modified.
- No real user data, Gmail token, Google Cloud action, external mail, browser
  automation or application submission was used.

## Status breakdown

- **Implemented:** yes — endpoint, UI action, safe error contracts, focused tests.
- **Automated Tested:** yes — 8 focused tests / 46 assertions; 27-test affected
  regression; strict frontend build.
- **Live Tested:** yes — 25 steps / 34 checks over isolated SQLite HTTP.
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G and desktop live
  acceptance remain separately blocked and unchanged.
- **Not Tested:** real browser DOM interaction, responsive visual review, long
  saved-search lists at scale, real production hosting, real e-mail delivery
  (intentionally absent), real Gmail content and actual application submission.

## Known limitations

- Manual checks require `alerts_enabled`; disabled searches return `422` rather
  than silently generating notifications.
- Matching remains bounded by the service's existing 200-job watermark window.
- The UI refreshes the existing unread count but does not add a new notification
  inbox page.
- No browser DOM automation was run; acceptance used real HTTP plus built-asset
  verification.
- Rebuilding the SPA changed `backend/public/build` hashes; installer payload
  evidence would need regeneration in any separately approved release task.

## Files created and modified

Created:

- `backend/tests/Feature/SavedSearch/SavedSearchManualAlertCheckTest.php`
- `project-management/reports/Saved-Search-Manual-Alert-Check-Acceptance.md`

Modified:

- `backend/app/Http/Controllers/Api/V1/SavedSearchController.php`
- `backend/routes/api.php`
- `frontend/src/services/savedSearch.ts`
- `frontend/src/pages/SavedSearches.vue`
- `project-management/reports/Saved-Search-Alert-Followup-Draft-Acceptance.md`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The saved-search/alert workflow capability now has a real product HTTP execution
endpoint, not only service/scheduler execution. Job discovery and in-app
notifications gain an explicit user-triggered path. Capabilities #10, #11 and
#12 keep their existing BLOCKED / NOT ACCEPTED live statuses. Application
tracking behaviour is unchanged; no application was created during acceptance.

## Next recommended product milestone

Add a dedicated authenticated notification inbox route/page (for example
`/notifications`) backed by the existing `GET /api/v1/notifications` and
`PATCH /api/v1/notifications/{id}/read` endpoints. This would give the newly
created alert count a complete destination, close the currently broken Settings
link to `/notifications`, and remain credential-free and in-app only. No
Runtime Manager, installer, Stage G, browser automation, e-mail send, Gmail OAuth
or submission automation should be reopened.
