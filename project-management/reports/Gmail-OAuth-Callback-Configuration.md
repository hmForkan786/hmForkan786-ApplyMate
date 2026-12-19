# Gmail OAuth Callback Configuration (2026-11-30)

## Verdict

**CALLBACK CONTRACT VERIFIED — EXACT REDIRECT URI BLOCKED BY OWNER INPUT.**

The source code proves how Gmail OAuth must return to ApplyMate, but it does not
contain the intended stable scheme, host or port. No URL has been invented. The
required redirect URI can only be written as:

`<owner-approved stable application origin>/email`

Example shape only, not an approved value:

`<scheme>://<host>[:<port>]/email`

No authorization URL was generated and no live OAuth request was made.

## Source evidence

| Topic | Evidence |
|---|---|
| Existing env keys | `backend/config/services.php:45-50` reads `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET`, `GMAIL_REDIRECT_URI`. |
| Configuration readiness check | `backend/app/Services/Email/GmailOAuthService.php:30-33` requires all three values to be non-empty. |
| Authorization request | `GmailOAuthService.php:35-53` sends `redirect_uri` verbatim to Google, with scope `gmail.readonly`, `access_type=offline`, `prompt=consent` and a user-bound random `state`. |
| Token exchange | `GmailOAuthService.php:55-114` validates single-use state, then sends the same `redirect_uri` verbatim during code exchange. |
| Backend API routes | `backend/routes/api.php:239-249` defines authenticated `/api/v1/email` routes including `POST /oauth/authorize` and `POST /oauth/callback`. |
| Controller behaviour | `backend/app/Http/Controllers/Api/V1/EmailMonitoringController.php:43-61` returns the Google URL from `/oauth/authorize` and accepts `code`/`state` at `/oauth/callback`, returning 422 on invalid state. |
| Frontend API base | `frontend/src/services/api.ts:11-21` uses relative `${API_ROOT}/api/v1`; default is same-origin. |
| Frontend service calls | `frontend/src/services/email.ts:67-78` maps `authorize` and `callback` to `/email/oauth/authorize` and `/email/oauth/callback`. |
| SPA return route | `frontend/src/router/index.ts:84-87` defines authenticated route `path: '/email'`, name `email-monitoring`. |
| Manual callback UI | `frontend/src/pages/EmailMonitoring.vue:38-64` redirects the browser to the Google URL; `:180-189` provides manual OAuth `code`/`state` inputs and a `Complete authorization` button. |

## Exact callback contract answers

### 1. Which route receives the Google authorization callback?

Two distinct routes are involved:

1. **Browser return target:** Google redirects the user to the configured
   `GMAIL_REDIRECT_URI`. For ApplyMate this must be the deployed SPA `/email`
   route, not a backend API path.
2. **Token-exchange callback:** after the user enters the returned `code` and
   `state` on `/email`, the SPA posts them to Laravel
   `POST /api/v1/email/oauth/callback`. Laravel validates state and exchanges the
   code for tokens.

The backend API callback path is therefore **not** the value to authorize as the
Google redirect URI.

### 2. Is the callback handled by Laravel or the SPA?

Both, with separate responsibilities:

- The SPA `/email` page is the browser destination and presents the manual
  `code`/`state` form.
- Laravel owns OAuth state validation, token exchange, token storage, refresh
  and revoke.

There is no automatic query-string parser in the current SPA page; the user
manually supplies the returned values.

### 3. Must the callback URL point to `/email`?

Yes. The only browser destination derivable from current source is the SPA
route `/email`. The scheme, hostname and port are deployment/owner-specific and
are not in the repository.

Do not use the Runtime Manager port 8000 or any temporary acceptance-server port
unless the owner explicitly confirms that origin is the intended stable Gmail
OAuth origin.

### 4. Does the application expect `GMAIL_REDIRECT_URI`?

Yes. It is a mandatory configuration value. The service refuses to build an
authorization URL unless all three Gmail config values are non-empty, and it
passes the redirect URI verbatim to both Google authorization and token
exchange.

### 5. Must the redirect URI match exactly?

Yes. It must match exactly:

- scheme (`http` or `https`)
- hostname
- port, if present
- path
- trailing slash convention
- no query string or fragment

`GmailOAuthService.php` does not normalize the value; it sends the configured
string verbatim in both OAuth requests. Google also requires an exact match
against the OAuth client's authorized redirect URI list.

## Authorized JavaScript origins

The current SPA uses same-origin API calls by default (`API_ROOT` falls back to
empty and the base URL becomes `/api/v1`). Therefore a separate Authorized
JavaScript origin is normally **not required** for this architecture.

If the owner deploys the SPA and API on different origins, then the exact SPA
origin must be added under Authorized JavaScript origins. Do not add arbitrary
localhost ports or wildcard origins.

## Origin decision required from owner

The exact application origin is **unknown** from repository evidence. The owner
must provide the stable origin that will serve the SPA `/email` page.

Required owner input:

1. Stable origin: `<scheme>://<host>[:<port>]`
2. Confirmation that the SPA route is exactly `/email` with no trailing slash,
   unless a different route convention is explicitly approved.
3. Confirmation whether the API is same-origin with the SPA. If not, provide the
   exact SPA origin for Authorized JavaScript origins.

After that input, the exact redirect URI is:

`<stable-origin>/email`

No concrete value is approved in this report.

## Consistency checklist for later verification

| Check | Expected result | Current status |
|---|---|---|
| `GMAIL_REDIRECT_URI` key exists locally | PRESENT | MISSING |
| Redirect URI is absolute | VALID: `http(s)://.../email` | NOT VERIFIABLE |
| Redirect URI points to SPA `/email` | Exact path `/email` | NOT VERIFIABLE |
| Same string exists in Google OAuth client authorized redirect URIs | Exact match | NOT VERIFIABLE |
| Same string is used in authorization and token exchange | Code sends config verbatim | PRESENT in code |
| Backend API callback route exists | `POST /api/v1/email/oauth/callback` | PRESENT |
| SPA callback form exists | `/email` code/state inputs | PRESENT |

## Final decision

**BLOCKED — OWNER INPUT REQUIRED.**

The next necessary owner action is to confirm the stable application origin.
Do not proceed to OAuth client creation with an invented redirect URI.
