# Gmail OAuth Current Configuration Audit (2026-11-30)

## Verdict

**READ-ONLY AUDIT COMPLETE. Gmail Live Acceptance cannot safely begin.**

The application-side Gmail OAuth integration is implemented: configuration keys,
backend routes, callback handling, connection/disconnection logic and the SPA
`/email` page are present. However, the owner-provided credentials and all
Google-side configuration evidence are absent from the repository and from the
audited process environment.

No secret value was read, printed, copied, encoded or stored. For credential
items this report uses only `PRESENT`, `MISSING`, `EMPTY`, `INVALID FORMAT` or
`NOT VERIFIABLE`.

No external OAuth request was made. No authorization URL was generated. Google,
Gmail, XAMPP, port 3306, `.env`, configuration and source code were not modified.

## Scope and method

Inspect only:

- `backend/config/services.php`
- `backend/.env`, `backend/.env.example`, root `.env`, root `.env.example`
  (presence-only key checks; values were never displayed)
- shell process environment (presence-only checks)
- `backend/routes/api.php`
- `backend/app/Http/Controllers/Api/V1/EmailMonitoringController.php`
- `backend/app/Services/Email/GmailOAuthService.php`
- `backend/app/Services/Email/GmailApiClient.php`
- `frontend/src/services/api.ts`, `frontend/src/services/email.ts`
- `frontend/src/router/index.ts`, `frontend/src/pages/EmailMonitoring.vue`
- existing project reports and owner-gate documentation

Presence-only scan result for all three credential keys:

| Location | `GMAIL_CLIENT_ID` | `GMAIL_CLIENT_SECRET` | `GMAIL_REDIRECT_URI` |
|---|---|---|---|
| `backend/.env` | MISSING | MISSING | MISSING |
| `backend/.env.example` | MISSING | MISSING | MISSING |
| root `.env` | MISSING | MISSING | MISSING |
| root `.env.example` | MISSING | MISSING | MISSING |
| audited shell process environment | MISSING | MISSING | MISSING |

`backend/bootstrap/cache/config.php` and `backend/bootstrap/cache/env.php` were
absent, so no cached configuration override was found. The keys were not merely
empty; the key lines themselves were absent.

## Requirement table

| Requirement | Status | Evidence | Remaining Action |
|---|---|---|---|
| 1. Google OAuth Client ID | MISSING | `backend/config/services.php:47` reads `GMAIL_CLIENT_ID`; presence-only scan found the key absent in all four `.env`/`.env.example` files and in the process environment. No value was read. | Owner supplies the real client ID through deployment env/config only; never in a report or log. |
| 2. Google OAuth Client Secret | MISSING | `backend/config/services.php:48` reads `GMAIL_CLIENT_SECRET`; presence-only scan found the key absent in all four `.env`/`.env.example` files and in the process environment. No value was read. | Owner supplies the real client secret through deployment env/config only. |
| 3. Absolute `GMAIL_REDIRECT_URI` | MISSING | `backend/config/services.php:49` reads the key. `GmailOAuthService.php:44-52` sends it verbatim to Google and `:72-78` reuses it during token exchange. No absolute URI is hard-coded and the key is absent everywhere checked. | Owner supplies the exact absolute URI pointing at the deployed SPA `/email` route and authorizes the same URI in the Google OAuth client. |
| 4. Google OAuth consent-screen configuration | MISSING | No consent-screen evidence is stored in the repository. `Gmail-OAuth-Owner-Gate-Readiness.md:59` records this as missing; roadmap and next-plan addenda repeat the gate. | Owner configures/approves app branding, user type and authorized test users in Google Cloud. |
| 5. `gmail.readonly` scope configuration | NOT VERIFIABLE | Code-level configuration is PRESENT: `GmailOAuthService.php:20` requests only `https://www.googleapis.com/auth/gmail.readonly`, and `GmailApiClient.php:9-15,31-105` uses GET-only profile/history/message-metadata reads. No stored evidence proves Gmail API enablement or Google-side scope approval for the client/test users. | Owner confirms Gmail API enablement and that only the `gmail.readonly` scope is approved; no send/modify scope may be granted. |
| 6. Authorized redirect URI consistency with actual application callback | NOT VERIFIABLE | Code contract is present: Google receives `GMAIL_REDIRECT_URI`; the SPA route is `/email` (`frontend/src/router/index.ts:84-87`); the page manually accepts `code`/`state` (`EmailMonitoring.vue:180-189`) and posts to `/api/v1/email/oauth/callback` (`email.ts:70`). No configured URI and no Google authorized-URI evidence exist to compare. | Owner supplies and authorizes one exact URI matching the deployed `/email` address; do not use the API callback path as the browser redirect target. |
| 7. Google OAuth testing/publishing status | NOT VERIFIABLE | No stored decision, screenshot, export or report confirms testing vs published, test-user list currency, sensitive-scope verification or quota/consent restrictions. `Gmail-OAuth-Owner-Gate-Readiness.md:62` records this as missing. | Owner records the testing/publishing decision and accepts the restrictions for the dedicated test account. |
| 8. Approved test Gmail account availability | MISSING | No approved test mailbox is recorded in the repository. `Gmail-OAuth-Owner-Gate-Readiness.md:60` and `Phase-6.16-Owner-Dependency-Register.md:7` record the test account/OAuth app as blocked. | Owner nominates a dedicated synthetic/test Gmail account and explicitly authorizes read-only live use. No personal or production mailbox is authorized by this audit. |
| 9. Existing Gmail OAuth callback route and frontend integration | PRESENT | `backend/routes/api.php:239-249` defines authenticated `/api/v1/email` routes including `POST /oauth/authorize` and `POST /oauth/callback`. `EmailMonitoringController.php:43-61` builds the URL and handles `code`/`state`. `frontend/src/pages/EmailMonitoring.vue:38-64` redirects to Google and posts the manual callback; `api.ts:11-21` confirms `/api/v1` base URL. | None. This is already verified by repository evidence; live use remains gated by items 1-8 and explicit live-execution approval. |
| 10. Existing Gmail connection/disconnection implementation | PRESENT | `GmailOAuthService.php:55-114` validates single-use state, exchanges the code and stores tokens on `EmailAccountConnection`; `:161-183` revokes remotely and clears local tokens. `EmailMonitoringController.php:64-73` exposes disconnect; `EmailMonitoring.vue:80-91,163-178` exposes sync/disconnect UI. `Gmail-OAuth-Security-Reacceptance.md` records encrypted tokens, no token exposure and no send path. | None. This is already verified by repository evidence; live behaviour is still untested. |

Status vocabulary note: `EMPTY` and `INVALID FORMAT` were not encountered because
the three credential keys are absent, not blank or malformed. `NOT VERIFIABLE`
means the repository cannot prove a Google-side fact without an external check,
which this read-only audit did not perform.

## Clearly separated results

### Already configured

- Backend config wiring for `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET` and
  `GMAIL_REDIRECT_URI` in `backend/config/services.php`.
- Authenticated Gmail OAuth routes and controller methods in the backend.
- SPA `/email` route and email-settings page with connect, manual callback,
  sync, classification correction, association, follow-up draft and disconnect
  UI.
- Code-level read-only scope constant and GET-only Gmail API client.
- User-bound, random, single-use OAuth state and encrypted token storage
  implementation.

These are code/configuration capabilities only. They do **not** mean live OAuth
is configured.

### Missing owner input

- Google OAuth client ID.
- Google OAuth client secret.
- Exact absolute redirect URI for the deployed SPA `/email` route.
- Consent-screen configuration evidence.
- Approved dedicated test Gmail account.
- Explicit live-execution approval for Gmail live acceptance.

This list matches the seven owner-gate items already recorded in
`Gmail-OAuth-Owner-Gate-Readiness.md`; this audit did not re-request verification
for items already implemented in the repository.

### Configured but not verifiable

- `gmail.readonly` is configured in code, but Google-side Gmail API enablement
  and scope approval cannot be verified offline.
- The redirect-URI code contract is clear, but consistency between the Google
  authorized URI and the deployed SPA callback cannot be verified until an
  absolute URI and Google client evidence exist.
- Testing/publishing state and sensitive-scope restrictions cannot be verified
  from stored project evidence.

### Ready for live OAuth

**None.** No live-ready requirement set exists. Items 9 and 10 are
implementation-ready, but the credential, Google-side configuration, test
account and execution-approval gates are all outstanding.

## Existing documentation checked

- `project-management/reports/Gmail-OAuth-Owner-Gate-Readiness.md`
- `project-management/reports/Gmail-OAuth-Security-Reacceptance.md`
- `project-management/reports/ApplyMate-Product-Roadmap-Current-State.md`
- `project-management/reports/ApplyMate-Next-Product-Milestone-Plan.md`
- `project-management/reports/ApplyMate-Product-Integration-Usability-Audit.md`
- `project-management/reports/Phase-6.16-Owner-Dependency-Register.md`
- `project-management/reports/Phase-6.16E-Email-Monitoring-Employer-Communication-Acceptance.md`

No Google Cloud console export, OAuth client export, consent-screen approval
record, authorized-redirect-URI list, test-user list or approved test-account
record was found in the repository.

## Safety and state preservation

- No `.env` file was modified; no credential value was displayed.
- No configuration, source file, Google Cloud setting or XAMPP service was
  changed.
- No external OAuth, token, revoke or Gmail API request was made.
- No authorization URL was generated and no mailbox data was accessed.
- Port 3306 was not accessed. No server was started or stopped.
- Git staged count was 0 before this report and remains 0; this report is the
  only new file created by the audit.

## Final decision

**Gmail Live Acceptance can safely begin: NO.**

Do not start it until the owner supplies the missing credentials, exact
authorized redirect URI, consent-screen/scope approval evidence, approved test
Gmail account, testing/publishing decision and explicit live-execution approval.
After those gates close, live acceptance must still remain read-only, with no
auto-send and no application submission.
