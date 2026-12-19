# Gmail OAuth Security Reacceptance (2026-11-30)

## Verdict

**Security design review PASS for the existing mock/automated scope; live Gmail
security behaviour NOT TESTED.**

Live OAuth execution remains **BLOCKED** by the owner gate recorded in
`Gmail-OAuth-Owner-Gate-Readiness.md`. No credentials, tokens, mailbox content
or secrets were used, read or printed. No product source was changed and no
existing security control was weakened.

## Implemented

Reviewed files, all used as-is:

- `backend/app/Services/Email/GmailOAuthService.php`
- `backend/app/Services/Email/GmailApiClient.php`
- `backend/app/Services/Email/GmailApiClientFactory.php`
- `backend/app/Services/Email/EmailSyncService.php`
- `backend/app/Services/Email/EmailClassificationService.php`
- `backend/app/Services/Email/EmailAssociationService.php`
- `backend/app/Services/Email/EmailFollowUpService.php`
- `backend/app/Models/EmailAccountConnection.php`, `EmailMessage.php`,
  `EmailSyncState.php`
- `backend/app/Http/Controllers/Api/V1/EmailMonitoringController.php`
- `backend/routes/api.php`
- `frontend/src/services/email.ts`, `frontend/src/pages/EmailMonitoring.vue`
- `backend/tests/Feature/EmailMonitoring/EmailMonitoringTest.php`

## Security control review

| Control | Code evidence | Automated evidence | Live Gmail evidence | Result |
|---|---|---|---|---|
| OAuth state is user-bound | `authorizationUrl(User $user)` derives cache key from `$user->id` via `stateKey()`; value is `bin2hex(random_bytes(32))` with 600-second TTL. | Existing test checks state exists at `gmail-oauth-state:{user.id}`. | None. | Verified by code. |
| State is single-use; invalid/expired/reused rejected | `handleCallback()` uses `Cache::get`, calls `Cache::forget` **before** comparison, then `hash_equals`; mismatch throws and controller returns 422. Expiry follows from the 600-second cache TTL. | Existing tests cover wrong state and replay of the same state. Explicit time-travel expiry is not covered. | None. | Verified by code; replay/invalid covered by prior test; expiry not live tested. |
| Tokens encrypted at rest | `EmailAccountConnection` casts `tokens` as `encrypted:array` and lists it in `$hidden`. | Existing test asserts raw original token column does not contain the synthetic access token and API `connection.tokens` is null. | None. | Verified by code and prior mock test. |
| Token values never exposed in API responses | `connectionSummary()` returns only id, provider, email, status, scope, timestamps and error fields; no `tokens` key. Message/category/draft responses contain no token fields. | Existing callback test asserts `connection.tokens` is null. | None. | Verified by code and prior mock test. |
| Token values not logged by application code | Source grep found no `Log::`, `logger(`, `info(`, `dd(`, `dump(` or `var_dump` in the email services or email controller. | Static source review only. | Not observed under real OAuth because live flow was blocked. | Verified by source review; framework-level live logging not exercised. |
| Gmail access is read-only | Requested scope constant is only `gmail.readonly`. `GmailApiClient` issues GET requests only to `/profile`, `/messages`, `/history` and `/messages/{id}?format=metadata`. No send, modify, trash, delete or label-write path exists. | Existing test asserts authorization URL contains `gmail.readonly` and does not contain `gmail.send`. | None. | Verified by code and prior mock test. |
| User ownership enforced | All email routes are under `auth:sanctum`. Connections and messages are queried by `user_id`; association requires the application to belong to the same user; follow-up re-checks application ownership. | Existing cross-user test expects 404 for message read and correction. | None. | Verified by code and prior mock test. |
| Disconnect/revoke is safe | `disconnect()` posts the access token and client credentials to Google's revoke URL, catches any revoke failure, then clears tokens, expiry and error, sets status `disconnected` and records `disconnected_at`. | Existing test uses a fake revoke response and asserts tokens are cleared and status disconnected. | None. | Verified by code and prior mock test. |
| Token refresh is safe and explicit | `ensureValidToken()` refreshes only when near expiry or when a refresh token exists; refresh failure marks status `error` and records a non-secret error string. | Existing test asserts refreshed access token is stored encrypted and refresh token preserved. | None. | Verified by code and prior mock test. |
| Sync is idempotent | Sync deduplicates by `email_account_connection_id` + `gmail_message_id` before fetching metadata. `EmailSyncState` records status, counts, errors, history id and rate-limit window. | Existing test imports 3 messages, then a second sync reports 3 skipped and adds no rows. | None. | Verified by code and prior mock test. |
| History handling | `GmailApiClient::listMessages()` uses `/history` with `startHistoryId` and `messageAdded` when a history id exists; sync stores the latest profile history id. | Fake client test proves dedupe on a second sync; it does not prove live Gmail history semantics. | None. | Code verified; live history API not tested. |
| Rate-limit state | 429 raises `GmailApiException`; sync sets `rate_limited_until` to now + 1 minute and later calls short-circuit while active. Pagination is bounded to 5 pages. | Source review; no dedicated rate-limit test in the existing suite. | None. | Verified by code; not live tested. |
| Classification is conservative | Rule-based classifier uses a 0.55 confidence threshold; low-confidence output is `UNKNOWN` with a manual-review explanation. | Existing test asserts `Hello there` classifies as `UNKNOWN` below threshold. | None. | Verified by code and prior mock test. |
| Application association is conservative | Automatic association requires a unique company-name match in the user's own applications; ambiguous or absent matches stay unassociated. | Existing sync test asserts one interview message associates with the synthetic application and the newsletter stays unassociated. | None. | Verified by code and prior mock test. |
| User correction wins | `correct()` stores `user_category` and `user_corrected`; UI and `effectiveCategory()` prefer the corrected value. | Existing test asserts correction overrides rule classification. | None. | Verified by code and prior mock test. |
| Follow-up draft is draft-only | `EmailFollowUpService` builds context from existing ApplyMate data, instructs the AI never to invent facts, returns `draft_only=true`; no send API exists. | Existing test asserts `draft_only=true` and a separate test requires association before drafting. | None. | Verified by code and prior mock test. |

## Automated tested

- Existing evidence: `Phase-6.16E-Email-Monitoring-Employer-Communication-Acceptance.md`
  records `php artisan test tests/Feature/EmailMonitoring/EmailMonitoringTest.php`
  → **12 passed / 56 assertions**, exit 0, plus a passing frontend build.
- Those tests were **not rerun** in this milestone because no Gmail-related
  source changed. This follows the instruction not to repeat previously passed
  automated tests without relevant code changes.
- New automated checks in this milestone were presence-only environment/config
  checks and source greps; they produced no secrets and no product artefacts.

## Live tested

**None.** No Google OAuth endpoint, Gmail API endpoint or revoke endpoint was
contacted. No token exchange, refresh, revocation, mailbox read, sync,
classification, association, correction or draft generation was performed
against a real account.

## Accepted

- **Stage 2 security review:** accepted as complete for code-level controls and
  existing mock evidence.
- **Existing implementation:** remains accepted only at the previously recorded
  mock/automated level for capability #11.
- **Live Gmail security behaviour:** not accepted.

## Blocked

Live acceptance remains blocked by the owner items in
`Gmail-OAuth-Owner-Gate-Readiness.md`: OAuth client, redirect URI, consent
screen, test Gmail account, `gmail.readonly` approval, testing/publishing
decision and explicit execution approval.

## Not tested

- Explicit OAuth state expiry with clock/time travel.
- Cross-user reuse of another user's state under live conditions.
- Real Google token exchange/refresh/revocation responses.
- Real 401/429 handling from Gmail.
- Real Gmail history-based incremental sync.
- Real mailbox metadata, classification quality, association accuracy or draft
  quality.
- Browser DOM interaction for the manual callback form.
- Framework/log pipeline behaviour with real tokens present.

## Findings

No new security defect was identified that requires a source change. Two
coverage gaps are recorded honestly rather than treated as failures:

1. State expiry is enforced in code by the 600-second cache TTL, but the
   existing automated suite does not time-travel to assert the expired path.
2. Live Gmail history, 401/429 and token lifecycle behaviour cannot be accepted
   until the owner gate is satisfied.

## Environment and evidence safety

- No product source, `.env`, XAMPP or global configuration was modified.
- No secret, token, client ID, client secret or mailbox content was printed.
- Apache ports 80/443, port 8000 PID 18580 and port 3306 PID 3936 were inspected
  only; no server was started or stopped and port 3306 was never contacted.
- Ports 8093–8096 remained free.
- No destructive Git operation was performed; staged count remained 0.

## Recommendation

Keep capability #11 as **NOT ACCEPTED live**. When the owner gate closes, rerun
this control checklist during the live acceptance and add focused automated
coverage only if the live run exposes a defect or if the owner explicitly asks
to close the two documented coverage gaps.
