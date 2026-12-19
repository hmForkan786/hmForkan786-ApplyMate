# Saved Search, Alert & Follow-up Draft Acceptance (2026-11-29)

## Implemented (smallest complete gap)

Existing modules were reused; only demonstrated gaps were fixed.

| File | Change | Reason |
|---|---|---|
| `backend/app/Services/Ai/Providers/MockProvider.php` | Selects JSON shape from the system prompt: application-preparation draft **or** follow-up draft (`subject`, `body`, `missing_information`) | The single preparation-shaped mock response produced empty follow-up drafts |
| `backend/database/migrations/2026_11_29_100100_add_job_listing_id_to_notifications.php` | Adds nullable `job_listing_id` to notifications | Alerts contained only text; no structured way to open the matching job |
| `backend/app/Models/Notification.php` | Fillable `job_listing_id` + `jobListing()` relation | Expose the linked job through the existing API |
| `backend/app/Services/SavedSearchAlertService.php` | Passes `$job->id` when creating job alerts | Persist the navigation target with the stable dedup key |
| `backend/app/Http/Controllers/Api/V1/NotificationController.php` | Eager-loads `jobListing` | Alert list can render a job link without N+1 queries |
| `backend/app/Http\Controllers\Api\V1\FollowUpController.php` | Adds `status=saved_draft`, `draft_only=true`, `sent_at=null` to show/generate/update responses | A saved draft must never be mistaken for a sent e-mail |
| `frontend/src/components/navigation/SidebarNav.vue` | "Open matching job" button on alerts with `job_listing_id` | User can navigate from the alert to the job search |

No send endpoint, no auto-submit, no Gmail OAuth and no external e-mail service
was introduced. Authorization (`user_id` scoping on saved searches, notifications
and applications) was preserved and tested.

## Workflow evidence (automated)

- Saved search created via `POST /api/v1/saved-searches`; execution via
  `SavedSearchAlertService::processSearch()` found a newly created matching job
  and produced exactly one alert.
- Repeat execution produced **0** additional alerts (stable dedup key
  `job_alert:<search>:<job>` plus DB unique index).
- Notification contains `job_listing_id`, exposed as
  `data.0.job_listing_id` and `data.0.job_listing.title` by
  `GET /api/v1/notifications`; a second user saw 0 alerts and received 403 on
  `PATCH /notifications/{id}/read`.
- Follow-up draft generated with the credential-free mock provider:
  `subject`/`body` non-empty, contains `Mock-generated draft`,
  `status=saved_draft`, `draft_only=true`, `sent_at=null`; `missing_information`
  reported by `EmailFollowUpService`.
- Draft edited with `PATCH /api/v1/applications/{id}/follow-up`; subject/body
  persisted, state remained `saved_draft` and `sent_at` stayed null; only one
  draft row exists per application.
- Owner-scoping: other user got 403 on show/generate/update.

## Test results

| Suite | Result |
|---|---|
| Focused `SavedSearchAlertFollowupTest` | **OK — 4 tests, 37 assertions** |
| Affected regression: SavedSearch, Notifications, Jobs, Applications, Documents, ApplicationPreparation, Ai, Unit | **OK — 150 tests, 984 assertions** |
| `npm run build` (`frontend/`) | **exit 0** |

## Status

- **Implemented:** yes — structured alert-to-job link, mock follow-up shape,
  explicit draft-only state.
- **Automated Tested:** yes — 154 tests / 1,021 assertions in focused + regression.
- **Live Tested:** NO — this workflow was not exercised against the running HTTP
  server; WP1 was the live HTTP package.
- **Accepted:** at automated/API level for synthetic data.
- **Blocked:** Gmail live (owner OAuth), real AI provider, desktop runtime —
  unchanged.
- **Not Tested:** real e-mail delivery (intentionally absent), real browser
  notification dropdown DOM, real employer thread classification.

## Residual risk

Alert execution is service/scheduler-driven; there is no dedicated HTTP
"execute now" endpoint, so live alert generation was not claimed. Mock follow-up
text is a placeholder, not writing-quality output.

## Next milestone recommendation

Live HTTP verification of the saved-search → alert → follow-up workflow using a
disposable database (add a synthetic "run now" harness only if an owner-approved
endpoint is desired), then the employer-communication workflow once Gmail OAuth
owner dependencies close. No runtime infrastructure or submission automation.

---

## Dated addendum 2026-11-30 — residual "execute now" gap closed

The residual risk above (no dedicated HTTP "execute now" endpoint) is now
closed. Full evidence is in `Saved-Search-Manual-Alert-Check-Acceptance.md`.

- Added `POST /api/v1/saved-searches/{savedSearch}/check` behind Sanctum and
  the existing ownership rule. Cross-user access remains `403`; invalid ids
  return `404`; disabled alerts return `422`; anonymous requests return `401`.
- The endpoint calls `SavedSearchAlertService::processSearch()` directly and
  returns its actual created-notification count. It does not count all matching
  jobs, duplicate matching logic, send e-mail, push notifications or submit an
  application.
- Added a per-search `Check Now` action to `SavedSearches.vue` with loading
  locking, explicit zero-result messaging, per-card API errors and refreshes of
  the existing saved-search and unread-alert APIs. The list is preserved on
  failure.
- Automated: 8 focused tests / 46 assertions and 27-test affected regression
  PASS. `npm run build` PASS.
- Live: 25 steps / 34 checks on isolated SQLite HTTP, including first check
  `2`, repeat check `0`, two correct dedup keys, `403`/`404`/`401`/`422` paths,
  zero applications and no mail log. Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\SavedSearch-CheckNow-20261130-c4e8a1f0b2`.
- Status: **IMPLEMENTED / AUTOMATED TESTED / LIVE TESTED / ACCEPTED** for the
  credential-free in-app scope. Gmail live OAuth, browser automation, Runtime
  Manager/installer/Stage G and desktop live work remain unchanged and blocked.
