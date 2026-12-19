# Gmail OAuth Owner Setup Readiness (2026-11-30)

## Objective

Prepare ApplyMate for owner-configured Gmail OAuth live acceptance without
modifying `.env`, source code, Google Cloud settings, credentials or OAuth
configuration.

This report is a read-only readiness review. No live OAuth URL was generated,
no Google OAuth/token/revoke/Gmail API request was made, no mailbox was read,
and no token was exchanged.

## Findings summary

| Area | Status | Evidence |
|---|---|---|
| Application implementation | PRESENT | `GmailOAuthService`, `EmailMonitoringController`, routes, SPA `/email`, read-only Gmail client |
| Required local env keys | MISSING | Presence-only scan found all three keys absent from root `.env`, root `.env.example`, `backend/.env` and process env. `backend/.env.example` contains placeholder lines only. |
| Absolute redirect URI | NOT VERIFIABLE | No owner-approved stable origin exists in repository evidence. |
| `gmail.readonly` scope | PRESENT in code | `GmailOAuthService::SCOPE` is only `https://www.googleapis.com/auth/gmail.readonly`; `GmailApiClient` uses GET-only profile/history/metadata requests. |
| Gmail send permission | NOT REQUESTED | No send/modify/delete/trash/compose path exists in the Gmail client or OAuth service. |
| Token encryption at rest | PRESENT | `EmailAccountConnection` casts `tokens` as `encrypted:array` and hides `tokens`. |
| Token exposure in API responses | NOT EXPOSED | `connectionSummary()` omits token fields; callback returns connection summary only. |
| Token logging | NOT FOUND | Source review found no `Log::`, `logger(`, `info(`, `dd(`, `dump(` or `var_dump` in email services/controller. |
| Email page UX | PRESENT | Connect, manual callback, sync, disconnect, message review, association, correction and draft generation are implemented. |

## Exact required environment variables

Configure these three owner-managed values through a secure deployment method.
Do not commit real values and do not paste them into reports, logs or chat.

| Variable | Required | Purpose |
|---|---|---|
| `GMAIL_CLIENT_ID` | Yes | Google OAuth Web application client ID |
| `GMAIL_CLIENT_SECRET` | Yes | Google OAuth client secret |
| `GMAIL_REDIRECT_URI` | Yes | Exact absolute URI authorized in Google Cloud and used by both authorization and token exchange |

Source evidence:

- `backend/config/services.php:45-50` reads all three keys.
- `GmailOAuthService::isConfigured()` requires all three to be non-empty.
- `GmailOAuthService::authorizationUrl()` and `handleCallback()` send
  `redirect_uri` verbatim to Google.

## Callback flow and redirect URI format

The implementation uses a two-step callback contract:

1. Google redirects the browser to the configured `GMAIL_REDIRECT_URI`.
2. That URI must be the deployed SPA route `/email`.
3. The SPA manually accepts the returned `code` and `state`.
4. The SPA posts them to Laravel `POST /api/v1/email/oauth/callback`.
5. Laravel validates the single-use, user-bound state and exchanges the code
   using the same `GMAIL_REDIRECT_URI`.

Required format:

```text
<scheme>://<host>[:<port>]/email
```

Examples of shape only; no value is approved:

```text
https://app.example.com/email
https://mail.example.com:8443/email
```

The redirect URI must match exactly in:

- scheme
- host
- port, if present
- path `/email`
- trailing-slash convention
- absence of query string or fragment

Do not use the API path `/api/v1/email/oauth/callback` as the Google redirect
URI. Do not use Runtime Manager port 8000 or a temporary acceptance-server
port unless the owner explicitly confirms that origin is the intended stable
Gmail OAuth origin.

## Scope and security verification

### Read-only scope

- `GmailOAuthService::SCOPE` is exactly
  `https://www.googleapis.com/auth/gmail.readonly`.
- `GmailApiClient` issues GET requests only to `/profile`, `/history`,
  `/messages` and `/messages/{id}?format=metadata`.
- No send, modify, trash, delete, label-write or compose path exists.
- Existing tests assert the authorization URL contains `gmail.readonly` and does
  not contain `gmail.send`.

### Token storage

- `EmailAccountConnection` uses `encrypted:array` for tokens.
- `tokens` is in `$hidden`, so API responses do not expose raw token values.
- `connectionSummary()` returns only id, provider, email address, status, scope,
  timestamps and error fields.
- `disconnect()` revokes remotely when configured, then clears local tokens,
  expiry and error state.

### State protection

- State is `bin2hex(random_bytes(32))`.
- State is cached under `gmail-oauth-state:{user.id}` for 600 seconds.
- `handleCallback()` reads and deletes the cached state before comparison.
- State comparison uses `hash_equals`.
- Invalid, expired or replayed state returns `422`.

### Email page UX

`EmailMonitoring.vue` explains and supports:

- Read-only Gmail connection.
- Connection status and last sync time.
- Synchronization.
- Disconnect.
- Manual OAuth code/state callback completion.
- Message classification, association, correction and draft generation.
- Explicit statement that ApplyMate does not send email.

The page also reports when Gmail OAuth is not configured by the owner.

## Missing owner-managed Google Cloud configuration

The owner must complete or supply all of the following. No item may be inferred
or auto-created by ApplyMate.

1. **Google Cloud project**
   - Dedicated project selected or created.
   - Project name and ID recorded privately.
2. **Gmail API**
   - Gmail API enabled in the project.
   - Status confirmed as Enabled.
3. **OAuth consent screen**
   - App name, user support email and developer contact email.
   - Audience chosen as Internal or External.
   - If External, testing status and test users documented.
4. **Data access scope**
   - Only `https://www.googleapis.com/auth/gmail.readonly`.
   - No send, modify, delete, trash, compose or label-write scope.
   - Any sensitive-scope verification requirement understood and recorded.
5. **OAuth client**
   - Client type: Web application.
   - Exact authorized redirect URI: `<stable-origin>/email`.
   - Authorized JavaScript origin only if SPA and API are not same-origin; use
     the exact SPA origin, no wildcards.
6. **Test users**
   - Dedicated synthetic/test Gmail account nominated by the owner.
   - Account added and verified in Google Auth Platform.
   - No personal or production mailbox used without explicit authorization.
7. **Testing/publishing decision**
   - Testing or Production status recorded.
   - Test-user list currency confirmed.
   - Any verification, quota or consent restriction accepted.
8. **Local configuration**
   - `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET` and `GMAIL_REDIRECT_URI` stored
     through a secure deployment method.
   - Values never committed, printed, logged or pasted into reports or chat.
9. **Explicit live-execution approval**
   - Owner sends the exact phrase `START LIVE GMAIL OAUTH ACCEPTANCE` only after
     all gates pass.

## Current configuration status

Presence-only scan result:

| Location | `GMAIL_CLIENT_ID` | `GMAIL_CLIENT_SECRET` | `GMAIL_REDIRECT_URI` |
|---|---|---|---|
| root `.env` | MISSING | MISSING | MISSING |
| root `.env.example` | MISSING | MISSING | MISSING |
| `backend/.env` | MISSING | MISSING | MISSING |
| `backend/.env.example` | PLACEHOLDER ONLY | PLACEHOLDER ONLY | PLACEHOLDER ONLY |
| audited shell process environment | MISSING | MISSING | MISSING |

No credential value was read, printed, copied, encoded or stored. `EMPTY` and
`INVALID FORMAT` were not encountered because the keys are absent, not blank or
malformed.

The exact redirect URI cannot be derived from code. The stable application
origin that serves the SPA `/email` route is unknown and must be supplied by
the owner.

## Existing automated evidence

Prior `Feature/EmailMonitoring` evidence records:

- 12 tests / 56 assertions, exit 0.
- Passing frontend build.

Those tests were mock/fake only. They were not rerun in this readiness review
because no Gmail-related source changed.

## Readiness decision

**NOT READY for live Gmail OAuth acceptance.**

The implementation is code-ready for owner configuration, but live acceptance is
blocked until the owner supplies the Google Cloud project, Gmail API status,
consent screen, OAuth client, exact redirect URI, test account, testing/publishing
decision, local configuration and explicit live-execution approval.

Do not generate or open a live OAuth authorization URL. Do not connect to Gmail,
exchange tokens, read mailbox content or revoke tokens until all gates pass and
the owner sends `START LIVE GMAIL OAUTH ACCEPTANCE`.

## Safety and state preservation

- No `.env` file was modified.
- No source code, Google Cloud setting or OAuth configuration was changed.
- No credential value was read, printed, copied, encoded or stored.
- No external OAuth, token, revoke or Gmail API request was made.
- Port 3306 was not accessed.
- Port 8000 was inspected only and was not used or modified.
- No destructive Git operation was performed; staged count remained 0.
- Existing reports and untracked files were preserved.
