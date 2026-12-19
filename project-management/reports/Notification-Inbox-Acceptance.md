# Notification Inbox Acceptance (2026-11-30)

## Objective and selected milestone

Implement the dedicated authenticated Notification Inbox at `/notifications`
using the existing notification list, unread-count and read APIs. It must be
the user-facing destination for alerts created by the saved-search Check Now
workflow.

Scope was limited to the in-app notification workflow. No second notification
system, schema change, e-mail, push delivery, Gmail integration or application
submission automation was introduced.

## Preliminary inspection findings

Inspected only the notification model/migrations, notification controller and
routes, existing notification tests/reports, frontend notification usage,
sidebar navigation, Settings page, router and Jobs page query handling.

### Database/model

`backend/app/Models/Notification.php` and the two notification migrations show:

- `id`, `user_id`, `type`, `title`, `message`, `application_id`,
  `job_listing_id`, `dedup_key`, `read_at` and timestamps.
- `user()`, `application()` and `jobListing()` relations.
- Index on `['user_id', 'read_at']` and unique key
  `['user_id', 'dedup_key']` (`notif_dedup`).
- `read_at` is cast to `datetime`; `null` means unread.

No migration was needed.

### Verified existing API contracts

All four routes are inside the `auth:sanctum` group in `backend/routes/api.php`:

```http
GET  /api/v1/notifications?page=1
GET  /api/v1/notifications/unread-count
PATCH /api/v1/notifications/{notification}/read
POST /api/v1/notifications/read-all
```

`NotificationController` behaviour verified from source:

| Endpoint | Contract |
|---|---|
| `GET /notifications` | User-scoped `where('user_id', auth id)`, eager-loads `jobListing`, `latest()`, `paginate(20)`; returns Laravel paginator JSON (`data`, `current_page`, `last_page`, `per_page`, `total`, `from`, `to`) |
| `GET /notifications/unread-count` | User-scoped count where `read_at` is null; returns `{"unread": <number>}` |
| `PATCH /notifications/{id}/read` | Loads by id; `403 Forbidden.` when `notification.user_id !== auth id`; otherwise sets `read_at = now()` and returns `{"notification": {...}}` |
| `POST /notifications/read-all` | User-scoped update of all null `read_at`; returns `{"message":"All notifications marked as read."}` |

Laravel route-model binding supplies `404` for an invalid notification id, and
`auth:sanctum` supplies `401` for anonymous requests. Because the safe
read-all API already exists and is owner-scoped, the inbox exposes it.

### Existing frontend findings

- `SidebarNav.vue` already had a bell dropdown with unread badge, notification
  preview, individual read, read-all and "Open matching job" actions using a
  `/jobs?q=<title>` query.
- `Settings.vue` already linked to `/notifications`, but no route existed; the
  catch-all redirected it to the dashboard.
- No dedicated `Notifications.vue` page existed.
- `Jobs.vue` hydrates a `q` route query into its keyword filter. There is no
  per-job detail route in `router/index.ts`, so the established valid job
  navigation pattern is the filtered Jobs page.

## Implemented

| File | Change |
|---|---|
| `frontend/src/services/notification.ts` | New typed thin client for the four existing APIs; no persistence or delivery logic |
| `frontend/src/pages/Notifications.vue` | New authenticated inbox page with pagination, read/unread display, individual and all read actions, related job navigation and all UI states |
| `frontend/src/router/index.ts` | Adds authenticated `/notifications` route |
| `frontend/src/components/navigation/SidebarNav.vue` | Adds one explicit sidebar link, preserves the existing bell dropdown and unread badge, adds "Open inbox", and refreshes unread/preview data after inbox read events |
| `frontend/src/pages/Settings.vue` | Clarifies the existing `/notifications` link description |
| `backend/tests/Feature/Notifications/NotificationInboxContractTest.php` | New 9-test contract suite for the APIs and saved-search compatibility |

No backend controller, model, migration or route was changed. No Git staging,
commit or history operation was performed.

### Inbox behaviour

- Route `/notifications` has `meta: { requiresAuth: true }`.
- Only the existing owner-scoped APIs are called; the page never filters or
  trusts a user id from client data.
- Notification cards show type, Read/Unread state, title, message and localized
  creation date/time.
- Related job information is shown only when `job_listing_id` and the eager-
  loaded `job_listing` object are both present. "Open job" navigates to the
  Jobs page filtered by the exact job title, matching the established sidebar
  behaviour.
- Individual "Mark as read" is offered only for unread rows. "Mark all as
  read" is offered only when the unread count is greater than zero.
- After read operations, the page refreshes `GET /notifications/unread-count`
  and dispatches `applymate:notifications-updated`; the sidebar listens for
  that event and refreshes its badge/preview without a page reload.
- Loading, empty, error with Retry, per-action error and Load more states are
  implemented. A failed API action keeps the current list and shows an inline
  message.
- Pagination uses the API `page` parameter, appends unique ids for later pages
  and uses `last_page` to control "Load more"; it does not download the whole
  history.

## Endpoint contracts used

### List notifications

```http
GET /api/v1/notifications?page=1
Accept: application/json
X-XSRF-TOKEN: <spa-csrf-token>
```

`200 OK`:

```json
{
  "data": [
    {
      "id": 18,
      "user_id": 1,
      "type": "job_alert",
      "title": "New job matches",
      "message": "1 new jobs match your saved search.",
      "application_id": null,
      "job_listing_id": 7,
      "dedup_key": "job_alert:1:7",
      "read_at": null,
      "created_at": "2026-11-30T10:49:10.000000Z",
      "job_listing": {
        "id": 7,
        "title": "PHP Inbox Role 5",
        "company_name": "Synthetic Inbox Corp"
      }
    }
  ],
  "current_page": 1,
  "last_page": 2,
  "per_page": 20,
  "total": 22,
  "from": 1,
  "to": 20
}
```

### Unread count

`GET /api/v1/notifications/unread-count` → `200 OK`:

```json
{ "unread": 22 }
```

### Mark one read

`PATCH /api/v1/notifications/{id}/read` → `200 OK`:

```json
{
  "notification": {
    "id": 18,
    "read_at": "2026-11-30T10:50:31.000000Z"
  }
}
```

### Mark all read

`POST /api/v1/notifications/read-all` → `200 OK`:

```json
{ "message": "All notifications marked as read." }
```

## Authorization results

| Case | Expected | Result |
|---|---|---|
| Owner lists own notifications | `200`, only owner rows, job relation present | PASS |
| Other user lists inbox | `200`, zero rows, unread `0` | PASS |
| Owner marks own notification read | `200`, `read_at` set, unread decreases | PASS |
| Other user marks owner notification read | `403`, row remains unread | PASS |
| Other user calls read-all | `200`, only their own rows updated | PASS |
| Anonymous list/unread/read/read-all | `401` for all four APIs | PASS |
| Invalid notification id | `404` | PASS |
| Empty owner inbox | `200`, `data: []`, `total: 0`, unread `0` | PASS |
| Saved-search alert appears in inbox | `job_alert`, correct dedup key and job relation, unread `1` | PASS |

## Automated Tested

| Check | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='NotificationInboxContractTest'` | **OK — 9 tests, 58 assertions** |
| Affected regression: `NotificationInboxContractTest`, `NotificationTest`, `SavedSearchManualAlertCheckTest`, `SavedSearchAlertFollowupTest`, `SavedSearchTest` | **OK — 35 tests, 220 assertions** |
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS — 171 modules transformed** |

The focused suite excludes only the unrelated `TrackRuntimeActivity` middleware
because several HTTP requests are intentionally issued in one test. Auth,
routing, controller and ownership behaviour remain fully exercised.

The build emitted the same pre-existing non-fatal Vite advisory about the auth
store import pattern.

## Live Tested

A disposable SQLite-backed Laravel server was used on verified-free port 8101.

- Evidence root:
  `%LOCALAPPDATA%\ApplyMate-Acceptance\Notification-Inbox-20261130-d7b4e2a9c1`
- Evidence file: `evidence\notification-inbox-evidence.json`
- HTTP harness: `evidence\run-acceptance.ps1`
- Isolated base: `http://127.0.0.1:8101`
- Server PID 11068 was identity-verified against `backend/server.php`, stopped
  after the run, and port 8101 was free again.
- **34 captured steps and 66 assertions PASS.**

Verified over real HTTP with synthetic users and jobs:

1. Two users registered with CSRF cookies and `.invalid` e-mails.
2. Owner created an alerts-enabled saved search and 22 synthetic PHP jobs.
3. The existing saved-search Check Now endpoint created **22** alerts. No
   notification was inserted directly by the harness.
4. Page 1 returned 20 rows and `last_page: 2`; page 2 returned the remaining 2
   rows and `current_page: 2`. Job relations were present and alerts were
   initially unread.
5. Unread count started at **22**.
6. Other user's inbox had 0 rows and unread 0.
7. Cross-user mark-read returned `403` and did not change the owner's row.
8. Anonymous list, unread, mark-read and read-all all returned `401`.
9. Invalid notification id returned `404`.
10. Owner mark-one-read returned `read_at`; unread became **21** and the list
    showed 1 read / 19 unread on page 1.
11. Owner read-all returned the expected message; unread became **0**.
12. `GET /notifications` served the SPA shell.
13. Built `Notifications-*.js` contained `Mark all as read`, the unread refresh
    path and `Open job`; built `Settings-*.js` linked to notifications.
14. Zero applications were created and no mail log was written.

Safety observations:

- Port 8000 remained PID 18580 and port 3306 remained PID 3936 throughout.
- Port 3306 was never contacted; only the fresh SQLite file in the acceptance
  root was used.
- `.env`, XAMPP/global Windows configuration, unrelated processes, protected
  roots and the Git index were not modified.
- No real user data, Gmail token, external mail, browser automation or
  application submission was used.

## Status breakdown

- **Implemented:** yes — authenticated inbox page, navigation integration,
  typed API client, unread refresh and focused tests.
- **Automated Tested:** yes — 9 focused tests / 58 assertions, 35-test affected
  regression, strict frontend build PASS.
- **Live Tested:** yes — isolated SQLite HTTP, 34 steps / 66 checks.
- **Accepted:** **ACCEPTED for the credential-free in-app web/API scope.**
- **Blocked:** none for this milestone. Gmail live OAuth, browser automation
  live qualification, Runtime Manager/installer/Stage G, production hosting and
  desktop live acceptance remain separately blocked or owner-gated and are
  unchanged.
- **Not Tested:** real browser DOM interaction, responsive visual review, very
  large notification volumes beyond the two-page synthetic case, real e-mail or
  push delivery (intentionally absent), real Gmail content and actual
  application submission.

## Known limitations

- There is no per-job detail route in the current SPA. Valid job references
  navigate to `/jobs?q=<exact job title>`, the same pattern already used by the
  sidebar dropdown.
- Mark-all updates all owner rows on the backend, but the page only rewrites
  currently loaded rows locally; it relies on the refreshed unread count and
  API for any unloaded page.
- The inbox does not poll for notifications created in another tab; it refreshes
  on load and after its own read operations.
- Pagination is explicit via "Load more"; no infinite scroll was added.
- Rebuilding the SPA changed `backend/public/build` hashes; installer payload
  evidence would need regeneration in a separately approved release task.

## Files created and modified

Created:

- `frontend/src/services/notification.ts`
- `frontend/src/pages/Notifications.vue`
- `backend/tests/Feature/Notifications/NotificationInboxContractTest.php`
- `project-management/reports/Notification-Inbox-Acceptance.md`

Modified:

- `frontend/src/router/index.ts`
- `frontend/src/components/navigation/SidebarNav.vue`
- `frontend/src/pages/Settings.vue`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`

Generated by the frontend build:

- `backend/public/build` assets and manifest hashes changed; not staged.

## Roadmap status

The saved-search → alert → destination workflow is now complete within the
credential-free in-app web/API scope. Capabilities #10, #11 and #12 keep their
existing BLOCKED / NOT ACCEPTED live statuses. Application tracking behaviour
is unchanged; no application was created during acceptance.

## Next recommended milestone

Add a stable job-detail/deep-link route (for example `/jobs/:id`) so
notification "Open job" and the sidebar's "Open matching job" can navigate to
the exact job instead of a title-filtered list. This is credential-free and
does not reopen Gmail, browser automation, Runtime Manager, installer, Stage G,
e-mail or submission automation.
