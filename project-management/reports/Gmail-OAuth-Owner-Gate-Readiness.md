# Gmail OAuth Owner-Gate Readiness (2026-11-30)

## Verdict

**BLOCKED — live Gmail OAuth acceptance is not authorized or configured.**

Stage 1 readiness review is complete. Stage 3 live OAuth was **not started**: no
authorization URL was generated, no consent screen was opened, no token request
was made, no Gmail API request was sent, and no mailbox data was accessed.

This is an integration acceptance readiness report, not a Gmail redevelopment or
credential-provisioning exercise. No secret value was read, encoded, printed or
stored in this report.

## Implemented

No product source was changed for this milestone. The existing implementation
was inspected and reused as-is:

- `backend/config/services.php` reads owner-provided env keys:
  `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET`, `GMAIL_REDIRECT_URI`.
- `backend/app/Services/Email/GmailOAuthService.php` builds the Google
  authorization request with `gmail.readonly`, `access_type=offline` and
  `prompt=consent`, exchanges the code, refreshes tokens and revokes on
  disconnect.
- `backend/routes/api.php` exposes user-authenticated email endpoints under
  `/api/v1/email`, including `/oauth/authorize` and `/oauth/callback`.
- `frontend/src/router/index.ts` exposes the SPA route `/email` for the
  employer-email page.
- `frontend/src/pages/EmailMonitoring.vue` redirects the browser to the Google
  authorization URL and provides OAuth code/state input fields that post to the
  API callback endpoint.

## Derived redirect URI contract

No absolute redirect URI is hard-coded in the repository. The implementation
passes `GMAIL_REDIRECT_URI` verbatim from configuration to Google and also sends
the same value during the token exchange, so the value must match the Google
OAuth client's authorized redirect URI exactly.

The only redirect target derivable from the application code is the SPA
`email-monitoring` route, path `/email`, where the user manually supplies the
returned `code` and `state`. The host, scheme and port are owner/deployment
specific and are not present in code. Therefore:

- Do **not** invent a redirect URI in this report.
- Owner must provide the exact absolute `GMAIL_REDIRECT_URI`.
- That absolute URI must point to the deployed SPA `/email` route and be
  authorized in the Google OAuth client.
- The existing port-8000 Runtime Manager/SPA server was inspected only. It was
  not used for OAuth, and no local URI was approved, configured or exercised.

## Exact owner-provided requirements

| # | Requirement | Exact details needed from owner | Current status |
|---|---|---|---|
| 1 | Google OAuth application/client configuration | Authorized Google Cloud project and OAuth client; owner-provided `GMAIL_CLIENT_ID` and `GMAIL_CLIENT_SECRET`. Values must be supplied through deployment env/config, never pasted into reports or logs. | **Missing** — presence-only checks found no values in process env or `.env`/`.env.example` files; value contents were not read. |
| 2 | Authorized redirect URI | Exact absolute URI to set as `GMAIL_REDIRECT_URI`, matching an authorized redirect URI on the OAuth client and pointing to the SPA `/email` route. | **Missing** — no owner-provided URI found; code contains no absolute URI to copy. |
| 3 | OAuth consent-screen configuration | Approved app name/branding, user type, requested scope `https://www.googleapis.com/auth/gmail.readonly`, and authorized test users. | **Missing** — no consent-screen evidence supplied. |
| 4 | Test Gmail account | Dedicated synthetic/test Gmail account explicitly authorized by the owner for this acceptance. No personal or production mailbox may be used without explicit authorization. | **Missing** — no approved test account supplied. |
| 5 | `gmail.readonly` scope approval | Gmail API enabled for the project and the read-only scope approved for the OAuth client/test users. No send, modify, delete or compose scope may be granted. | **Missing** — no scope approval evidence supplied. |
| 6 | Google testing/publishing restrictions | Confirmation whether the app remains in testing, the test-user list is current, sensitive-scope verification status is understood, and any verification/quota/consent restrictions are accepted for the test account. | **Missing** — no publishing/testing decision supplied. |
| 7 | Explicit live-execution approval | Explicit instruction to run the live flow with the approved client, redirect URI, consent screen and test account. | **Missing** — roadmap and current gate check still record live Gmail acceptance as blocked. |

## Automated tested

- Presence-only checks were run for `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET`
  and `GMAIL_REDIRECT_URI` in the shell environment and in `.env`/`.env.example`
  files. Only counts/presence flags were recorded; no value was displayed.
- No Gmail-related automated suite was rerun. There was no relevant source
  change, and the existing `Feature/EmailMonitoring` evidence remains recorded
  in `Phase-6.16E-Email-Monitoring-Employer-Communication-Acceptance.md`.

## Live tested

**None.** Stage 3 was deliberately stopped before execution because requirements
1–7 above are missing. No OAuth URL, token endpoint, revoke endpoint or Gmail
API endpoint was contacted by this milestone.

## Accepted

- **Stage 1 readiness review:** accepted as complete. The exact missing owner
  requirements are listed above.
- **Existing Gmail implementation:** remains accepted only at the previously
  recorded mock/automated level. No new live acceptance was granted.

## Blocked

Live Gmail OAuth acceptance is blocked by all of the following:

1. No owner-provided OAuth client ID/client secret configuration.
2. No owner-approved absolute redirect URI matching the SPA `/email` route.
3. No consent-screen approval or documented test-user configuration.
4. No approved test Gmail account.
5. No confirmed `gmail.readonly` scope approval.
6. No decision on Google testing/publishing restrictions.
7. No explicit instruction to run live OAuth.

## Not tested

- Live Google consent/authorization.
- Live token exchange, refresh and revocation against Google.
- Real Gmail profile/message metadata reads.
- Real Gmail history-based incremental sync.
- Real mailbox classification/application association/correction/drafting.
- Browser DOM interaction for the callback form.
- Any personal or production mailbox.

## Environment and evidence safety

- Project root was not modified except for report files.
- No `.env` file was read for values or modified; only key-presence flags were
  recorded.
- XAMPP Apache ports 80/443 were inspected only.
- Port 8000 PID 18580 (`php.exe`) was inspected only and was not used.
- Port 3306 PID 3936 (`mysqld.exe`) was inspected only; it was never contacted.
- Ports 8093–8096 were checked and remained free. No acceptance server was
  started, so no process identity/stop verification was required.
- No destructive Git operation was performed; staged count remained 0.
- No live OAuth success was simulated, and no token, secret or mailbox content
  was printed or stored.

## Recommendation

Do not start Stage 3 until the owner supplies all seven requirements above.
After that, run the live acceptance in a dedicated disposable SQLite workspace
with the approved test account, still respecting read-only scope, no auto-send
and no application submission. Until then, treat capability #11 as
**NOT ACCEPTED live**.
