# Gmail OAuth Google-Side Configuration Acceptance (2026-11-30)

## Final status

**BLOCKED — OWNER INPUT REQUIRED**

Gmail live acceptance is **not** accepted and is **not** ready to start. No
Google-side configuration evidence was supplied in this work package, the exact
application origin is unknown, and the local Laravel Gmail keys remain absent by
presence-only verification.

No authorization URL was generated. No Google OAuth, token, revoke or Gmail API
request was made. No mailbox content was read. No secret value was read, printed
or stored.

## Reports produced

- `Gmail-OAuth-Callback-Configuration.md` — verified callback contract and the
  unresolved origin decision.
- `Gmail-OAuth-Google-Cloud-Setup-Guide.md` — owner-only staged Google Cloud
  configuration guide.
- This report — current acceptance status and readiness gate.

## Application implementation — already present

| Area | Status | Evidence |
|---|---|---|
| Config wiring | PRESENT | `backend/config/services.php:45-50` reads `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET`, `GMAIL_REDIRECT_URI`. |
| OAuth authorization URL builder | PRESENT | `GmailOAuthService.php:35-53` builds Google URL with read-only scope, offline access, consent prompt and user-bound state. |
| Callback/token exchange | PRESENT | `GmailOAuthService.php:55-114`; controller `:48-61`; route `POST /api/v1/email/oauth/callback`. |
| State protection | PRESENT | Random 32-byte state, 600-second TTL, single-use `Cache::forget` before `hash_equals`. |
| Token storage | PRESENT | `EmailAccountConnection.php:13-42` uses `encrypted:array` cast and hides tokens; API summary omits tokens. |
| Disconnect/revoke | PRESENT | `GmailOAuthService.php:161-183`; controller `:64-73`; SPA button in `EmailMonitoring.vue`. |
| Read-only API client | PRESENT | `GmailApiClient.php:9-15,31-105` uses GET-only profile/history/metadata reads. |
| SPA integration | PRESENT | `/email` route; `EmailMonitoring.vue` connect/manual callback/sync/disconnect UI. |
| Existing automated evidence | PRESENT | Prior `Feature/EmailMonitoring` evidence: 12 tests / 56 assertions, mock/fake only; not rerun because no Gmail source changed. |

This confirms implementation only. It does not verify Google Cloud configuration
or live Gmail behaviour.

## Google-side and owner configuration status

| Requirement | Status | Evidence | Remaining action |
|---|---|---|---|
| Google Cloud project selected | NOT VERIFIABLE | No console export, project ID, screenshot or owner confirmation supplied. | Owner selects/creates a dedicated project and records name/ID privately. |
| Gmail API activated | NOT VERIFIABLE | No Google-side evidence supplied. Code-level API client existence is not proof. | Owner enables Gmail API and confirms status Enabled. |
| OAuth consent screen configured | NOT VERIFIABLE | No branding, audience, test-user or publishing evidence supplied. | Owner follows Stage E of the setup guide. |
| Audience correct | NOT VERIFIABLE | No Internal/External or Testing/Production decision supplied. | Owner records the decision; use External Testing unless Workspace Internal is confirmed. |
| Gmail `readonly` scope configured in code | PRESENT | `GmailOAuthService.php:20` requests only `https://www.googleapis.com/auth/gmail.readonly`; tests assert no `gmail.send`. | None for code. |
| Gmail `readonly` scope approved on Google side | NOT VERIFIABLE | No scope-approval or sensitive-scope warning evidence supplied. | Owner configures/confirms only the read-only scope in Data Access. |
| OAuth client created | MISSING | No client evidence supplied; no credentials in env/config. | Owner creates Web application client using the exact approved redirect URI. |
| Client ID locally configured | MISSING | Presence-only scan found the key absent in `backend/.env`, root `.env`, both examples and process env. | Owner stores the real value locally through a secure method. |
| Client Secret locally configured | MISSING | Same presence-only scan; no value read. | Owner stores the real value locally; never paste or commit it. |
| `GMAIL_REDIRECT_URI` locally configured | MISSING | Same presence-only scan; no absolute URI in code. | Owner supplies the stable origin and configures `<origin>/email`. |
| Authorized redirect URI exact match | NOT VERIFIABLE | Code sends `GMAIL_REDIRECT_URI` verbatim in authorization and token exchange; no configured URI or Google authorized list to compare. | Owner authorizes exactly `<stable-origin>/email` and configures the same string. |
| Authorized JavaScript origin need | NOT VERIFIABLE | API base is same-origin by default (`api.ts:11-21`); no split-origin evidence supplied. | Owner confirms same-origin; if split, add only the exact SPA origin. |
| Dedicated test Gmail account availability | MISSING | No approved test mailbox recorded. | Owner nominates a dedicated synthetic/test account; no personal mailbox. |
| Test account added to test users | MISSING | No test-user-list evidence supplied. | Owner adds and verifies the account in Google Auth Platform. |
| Testing/publishing status documented | MISSING | No decision supplied; prior owner-gate report also records it missing. | Owner records Testing/Production and accepts restrictions. |
| Explicit live-execution approval | MISSING | Exact phrase `START LIVE GMAIL OAUTH ACCEPTANCE` not received. | Owner sends the exact phrase only after all gates pass. |
| Live OAuth readiness | BLOCKED | Multiple mandatory items above are MISSING or NOT VERIFIABLE. | Do not start until every mandatory item passes. |

Status vocabulary used: `PRESENT`, `MISSING`, `INVALID`, `NOT VERIFIABLE`,
`VERIFIED`. `INVALID` was not encountered because credential keys are absent,
not malformed. No Google-side item was marked VERIFIED from local source alone.

## What the owner completed in this work package

**Nothing is evidenced as completed in this work package.** The owner has not
supplied the stable origin, Google Cloud project evidence, Gmail API status,
consent-screen evidence, OAuth client evidence, test-account evidence, local
configuration confirmation or live-execution phrase.

This is not a claim that the owner did nothing outside the session; it means
there is no repository evidence or owner confirmation available to verify those
items now. No already-verified application work was requested again.

## Exact next action

The next necessary owner action is **Stage B**:

> Confirm the stable application origin that will serve the SPA `/email` route,
> in the form `<scheme>://<host>[:<port>]`, and confirm whether SPA and API are
> same-origin.

After that, the exact redirect URI will be:

`<stable-origin>/email`

Only then should the owner proceed through Stages C–I in
`Gmail-OAuth-Google-Cloud-Setup-Guide.md`, one confirmation at a time. Do not
send Client ID or Client Secret to ChatGPT.

## Live readiness decision

| Question | Answer |
|---|---|
| Can live Gmail OAuth begin safely? | **NO** |
| Is Gmail live acceptance PASS? | **NO — not attempted** |
| Final status | **BLOCKED — OWNER INPUT REQUIRED** |
| Required trigger phrase before any live action | `START LIVE GMAIL OAUTH ACCEPTANCE` |
| Permitted scopes | `gmail.readonly` only |
| Send/submission automation | prohibited |

## Safety and state preservation

- No `.env` file was read for values or modified.
- No source file, Apache configuration, XAMPP service, port 8000 process or port
  3306 connection was changed or used.
- No destructive Git operation was performed; staged count remained 0.
- Existing reports and untracked files were preserved.
- No browser automation or Google Cloud Console automation was used.
- No OAuth URL, token, revoke request, Gmail API call, mailbox content or secret
  value was produced or stored.
