# Gmail OAuth Google Cloud Setup Guide (2026-11-30)

## Purpose

This is an owner-execution guide for completing the Google-side configuration of
ApplyMate's existing read-only Gmail OAuth integration. It does not rebuild
application functionality and does not perform any Google Cloud action.

No browser automation, external OAuth request, authorization URL generation,
token request, Gmail API request or mailbox access was performed while preparing
this guide.

## Non-negotiable safety rules

- Work only in the Google Cloud Console owned/approved by the owner.
- Never place the OAuth Client Secret, access token, refresh token or
  authorization code in ChatGPT, a report, a log, a screenshot, source code or a
  shell command argument.
- Do not commit, stage or push credentials.
- Do not create fake credentials or invent a redirect URI.
- Use only `https://www.googleapis.com/auth/gmail.readonly`.
- Do not request `gmail.send`, `mail.google.com`, modify, delete or compose
  scopes.
- Do not publish the app merely to remove test restrictions.
- Use a dedicated synthetic/test Gmail account, not a personal production
  mailbox.
- Do not send test emails.
- Do not change XAMPP, Apache, port 8000, port 3306 or any unrelated project
  configuration.

## Prerequisite gate — Stage B

Before Google Cloud work, read
`Gmail-OAuth-Callback-Configuration.md`. The exact Google redirect URI is:

`<owner-approved stable application origin>/email`

The origin is not present in the repository. The owner must first confirm the
stable origin. Do not use port 8000 or a temporary acceptance-server port unless
explicitly confirmed as the intended stable Gmail OAuth origin.

**Owner confirmation required before Stage C:**

- stable origin: `<scheme>://<host>[:<port>]`
- exact redirect URI to authorize: `<stable-origin>/email`
- whether SPA and API are same-origin

---

## Stage C — Google Cloud Project

Official console: <https://console.cloud.google.com/>

Owner steps:

1. Sign in with the Google account that will own the ApplyMate OAuth project.
2. Open the project selector.
3. Create a new dedicated project, or select an existing dedicated project.
   Suggested name: `ApplyMate Gmail Integration`.
4. Confirm the correct project is selected on the project dashboard.
5. Record the project name and project ID in the owner's private setup notes.
   Do not publish account passwords, client secrets or other private data.

Rules:

- Do not create duplicate projects unnecessarily.
- Do not use a personal/shared production project unless the owner explicitly
  approves it.

**Wait for owner confirmation:** project selected, project name/ID recorded
privately.

---

## Stage D — Enable Gmail API

Official API link:
<https://console.cloud.google.com/apis/library/gmail.googleapis.com>

Owner steps:

1. In the selected project, open **APIs & Services**.
2. Open **Library**.
3. Search for **Gmail API**.
4. Open **Gmail API**.
5. Click **Enable**.
6. Return to the enabled APIs list and verify Gmail API status is **Enabled**.

Record in private setup notes:

- Gmail API: ENABLED / NOT ENABLED

Do not claim scope approval merely because Gmail API is enabled. API enablement
and OAuth scope approval are separate checks.

**Wait for owner confirmation:** Gmail API enabled.

---

## Stage E — OAuth Consent Screen

Google Cloud UI labels may change. Use the current navigation rather than
assuming an outdated menu. Typical sections are:

- Google Auth Platform → Branding
- Google Auth Platform → Audience
- Google Auth Platform → Data Access
- Google Auth Platform → Clients

### E1. Branding

Owner supplies approved values only:

- Application name: `ApplyMate`
- User support email: owner-approved Google account
- Developer contact email: owner-approved contact email

Do not invent email addresses. Do not record personal account passwords.

### E2. Audience

For initial development/testing:

- Use **External** with **Testing** if the test Gmail account is outside the
  relevant Google Workspace organization.
- Use **Internal** only if the owner confirms the test account belongs to the
  relevant Google Workspace organization.
- Add the dedicated test Gmail account to the test-user list.
- Verify the account appears in the authorized test-user list.
- Do not publish the app merely to avoid test restrictions.

Record privately:

- Audience: INTERNAL / EXTERNAL
- Publishing state: TESTING / PRODUCTION
- Test user registered: YES / NO
- Any sensitive-scope warning or verification requirement: exact text or short
  description

### E3. Data Access / Scopes

Add only:

`https://www.googleapis.com/auth/gmail.readonly`

This matches `backend/app/Services/Email/GmailOAuthService.php:20`. Do not add
send, modify, delete, compose or full-mail scopes.

Record privately:

- Requested scopes: `gmail.readonly` only / other scopes present
- Sensitive/restricted scope warning: PRESENT / ABSENT / NOT SEEN
- Verification claim: NONE / GOOGLE-GRANTED (with evidence)

Do not claim production verification unless Google actually grants it.

**Wait for owner confirmation:** consent screen configured, audience decided,
test user added, scope list verified as read-only only.

---

## Stage F — OAuth Client

Navigate to:

Google Auth Platform → Clients

Owner steps:

1. Click **Create Client**.
2. Application type: **Web application**.
3. Suggested name: `ApplyMate Local Web Client`.
4. Authorized JavaScript origins:
   - Current ApplyMate API calls are same-origin by default, so normally no
     separate JavaScript origin is required.
   - If SPA and API are deployed on different origins, add only the exact SPA
     origin supplied in Stage B.
   - Do not add arbitrary localhost ports or wildcard origins.
5. Authorized redirect URIs:
   - Add exactly the URI derived in
     `Gmail-OAuth-Callback-Configuration.md`: `<stable-origin>/email`.
   - Preserve exact scheme, host, port, path and trailing-slash convention.
   - Do not use the backend API path `/api/v1/email/oauth/callback` as the
     browser redirect URI.
6. Create the client.
7. Securely store the Client ID and Client Secret in the owner's local secret
   manager or secure local editor.
8. Never paste the Client Secret into ChatGPT, a terminal command, a report, a
   screenshot, source code or Git.

Record privately:

- OAuth client type: WEB APPLICATION / OTHER
- Authorized redirect URI: exact string
- Client ID: stored securely YES / NO
- Client Secret: stored securely YES / NO

Do not report the Client Secret value.

**Wait for owner confirmation:** Web application client created with the exact
redirect URI.

---

## Stage G — Dedicated Test Gmail Account

Requirements:

1. Owner-controlled, separate test account.
2. Added to the OAuth consent screen test users when the app is in Testing mode.
3. Not a personal production mailbox.
4. Not another person's mailbox without permission.
5. No test emails are sent.
6. Use existing harmless messages only if explicitly authorized.

Record only these non-sensitive flags in project reports:

| Item | Allowed value |
|---|---|
| Test account availability | YES / NO |
| Added to test users | YES / NO |
| Account authorization status | VERIFIED / NOT VERIFIED |

Do not print the account password. Avoid putting the complete Gmail address in
public reports.

**Wait for owner confirmation:** test account available and registered.

---

## Stage H — Local Laravel Configuration

Existing keys only:

- `GMAIL_CLIENT_ID`
- `GMAIL_CLIENT_SECRET`
- `GMAIL_REDIRECT_URI`

These are already read by `backend/config/services.php:45-50`. Do not introduce
new environment variable names. Do not edit source code.

Owner should enter values locally through a secure local editing method. Never
place secrets in:

- PowerShell command arguments
- shell history
- source files
- Git-tracked files
- reports
- screenshots
- logs

Current verified state before this guide:

| Location | Client ID | Client Secret | Redirect URI |
|---|---|---|---|
| `backend/.env` | MISSING | MISSING | MISSING |
| `backend/.env.example` | MISSING | MISSING | MISSING |
| root `.env` | MISSING | MISSING | MISSING |
| root `.env.example` | MISSING | MISSING | MISSING |
| audited process environment | MISSING | MISSING | MISSING |

No value content was read or printed.

### Config cache strategy

At inspection time:

- `backend/bootstrap/cache/config.php`: absent
- `backend/bootstrap/cache/env.php`: absent

Therefore no cache refresh is currently required. If the owner's deployment later
uses config cache, clear and rebuild it using the deployment's existing approved
procedure. The minimum safe command for clearing a Laravel config cache is:

`php artisan config:clear`

Do not modify unrelated configuration.

### Presence-only verification after owner configuration

Allowed output only:

- `GMAIL_CLIENT_ID`: PRESENT / MISSING
- `GMAIL_CLIENT_SECRET`: PRESENT / MISSING
- `GMAIL_REDIRECT_URI`: PRESENT / MISSING
- Redirect URI format: VALID / INVALID / NOT VERIFIABLE

Never display actual values. This guide does not perform that verification yet
because the owner has not completed local configuration in this work package.

**Wait for owner confirmation:** local keys configured securely; presence-only
verification requested.

---

## Stage I — Final Google-side verification

Before live OAuth, each item must have a non-secret status:

| Requirement | Expected | Status vocabulary |
|---|---|---|
| Google Cloud project | Selected | VERIFIED / NOT VERIFIABLE / MISSING |
| Gmail API | Enabled | VERIFIED / NOT VERIFIABLE / MISSING |
| OAuth consent screen | Configured | VERIFIED / NOT VERIFIABLE / MISSING |
| Audience | Correct | VERIFIED / NOT VERIFIABLE / MISSING |
| Gmail readonly scope | Configured | VERIFIED / NOT VERIFIABLE / MISSING |
| OAuth client | Created | VERIFIED / NOT VERIFIABLE / MISSING |
| Client ID | Present locally | PRESENT / MISSING |
| Client Secret | Present locally | PRESENT / MISSING |
| Redirect URI | Exact match | VALID / INVALID / NOT VERIFIABLE |
| Test Gmail account | Added | VERIFIED / NOT VERIFIABLE / MISSING |
| Testing/publishing status | Documented | VERIFIED / NOT VERIFIABLE / MISSING |
| Owner approval | Confirmed | VERIFIED / MISSING |

A Google-side item must not be marked VERIFIED from local source code alone.
Source evidence can verify only the application contract.

## Live OAuth gate

Do not generate an authorization URL, request tokens, connect to Gmail, read
mailbox content or revoke credentials until every mandatory item passes and the
owner sends the exact confirmation phrase:

`START LIVE GMAIL OAUTH ACCEPTANCE`

Until that exact phrase is received, final status remains:

**BLOCKED — OWNER INPUT REQUIRED**

## Stage execution record

| Stage | Owner action | Evidence supplied in this work package |
|---|---|---|
| A | Inspect callback contract | Completed from source |
| B | Confirm stable origin / exact redirect URI | NOT RECEIVED |
| C | Select or create Google Cloud project | NOT RECEIVED |
| D | Enable Gmail API | NOT RECEIVED |
| E | Configure consent screen | NOT RECEIVED |
| F | Create OAuth Web client | NOT RECEIVED |
| G | Register dedicated test Gmail account | NOT RECEIVED |
| H | Configure local Laravel env keys securely | NOT RECEIVED |
| I | Final verification and live-approval phrase | NOT RECEIVED |
