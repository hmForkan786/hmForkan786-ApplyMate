# ApplyMate Local-First, Hosting-Ready Architecture (2026-11-30)

## Final status

**ARCHITECTURE COMPATIBLE — LOCAL FIRST, HOSTING READY BY CONFIGURATION.**

ApplyMate remains a local XAMPP/Laravel/Vite application. The same source can be
deployed later to one HTTPS same-origin domain through environment and web-server
configuration; no architectural redesign is required. The actual domain has not
been supplied, so no production URL was invented and no hosting change was made.

Production hosting is **documented and prepared**, not deployed or live-tested.
Gmail live OAuth remains **BLOCKED — OWNER INPUT REQUIRED**.

No `.env` value was read or printed. No secret, token, OAuth code, Google Cloud
change, port-3306 connection, XAMPP/Apache change, Runtime Manager change,
installer change, auto-send or application submission was involved. Existing
untracked files and reports were preserved; Git staged count remained 0.

---

## 1. Current local architecture

### 1.1 Laravel-served SPA (primary local arrangement)

- Laravel serves the Vue build from `backend/public/build`.
- `backend/routes/web.php:7-11` serves the SPA shell at `/`.
- `backend/routes/web.php:19-27` is a GET-only SPA history fallback. It excludes
  `api/*`, `sanctum/*`, `storage/*`, `build/*`, `spa/*` and `assets/*`, so unknown
  API paths still return JSON 404 instead of the HTML shell.
- `backend/resources/views/app.blade.php:15-16` uses `@vite` with
  `resources/js/app.js` and `resources/css/app.css`.
- Vite builds to `../backend/public/build` with `base: '/build/'` and a manifest
  (`frontend/vite.config.ts:9,24-35`).

### 1.2 Vite development server

- `frontend/vite.config.ts:16-22` proxies `/api`, `/sanctum` and `/up` to
  `VITE_API_PROXY_TARGET`, defaulting to `http://127.0.0.1:8000`.
- `frontend/.env.example` keeps `VITE_API_URL` empty for this arrangement.
- `frontend/src/bootstrap.ts` and the centralized API config use a relative base
  URL, so the browser calls the Vite origin and Vite forwards them to Laravel.

### 1.3 Versioned API and authentication

- Laravel API routes are under `/api/v1` (`backend/routes/api.php`).
- Sanctum SPA middleware is enabled in `backend/bootstrap/app.php:48`.
- CSRF is fetched from `/sanctum/csrf-cookie` before stateful POST requests;
  `X-Requested-With` and `withCredentials` are set globally.
- No bearer-token workaround was added; local session auth remains unchanged.

---

## 2. Production same-origin target

Target shape, using a placeholder because the owner has not supplied a domain:

- Frontend: `https://<owner-domain>`
- Backend API: `https://<owner-domain>/api/v1`
- CSRF: `https://<owner-domain>/sanctum/csrf-cookie`
- SPA return route: `https://<owner-domain>/email`

Deployment contract:

1. Document root is `backend/public`.
2. Static requests are served normally from `build/` and `storage/`.
3. Non-file GET requests fall through to Laravel's SPA shell.
4. `api/*`, `sanctum/*`, `build/*`, `storage/*`, `spa/*` and `assets/*` are never
   rewritten to the SPA shell.
5. HTTPS is terminated at the web server/load balancer.
6. Laravel runs with `APP_ENV=production` and `APP_DEBUG=false`.
7. `VITE_API_URL` stays empty in the frontend build because API calls are
   same-origin relative paths.
8. Sanctum state, host trust and session cookie settings are set from the exact
   production origin.

Same-origin deployment means no permissive CORS is needed. Existing CORS
configuration lists explicit first-party local origins and
`supports_credentials=true`; no wildcard origin or header was added.

---

## 3. Environment configuration contract

### 3.1 Frontend (`VITE_*`)

| Variable | Purpose | Local development | Production / Tauri | Secret? |
|---|---|---|---|---|
| `VITE_API_URL` | Backend origin prepended to `/api/v1`, `/sanctum` and download URLs | Leave empty; Vite proxy/same-origin handles paths | Leave empty for same-origin hosting; set only for an approved split-origin or Tauri backend origin | No — public URL only |
| `VITE_API_PROXY_TARGET` | Vite dev proxy target for `/api`, `/sanctum`, `/up` | Existing local backend URL | Not used by production build; do not bake a temporary port into business logic | No |

`VITE_*` values are embedded in the browser bundle. Gmail credentials, AI keys,
database credentials, OAuth tokens and worker tokens must never use this prefix.

### 3.2 Backend

| Variable | Purpose | Local posture | Production posture | Secret? |
|---|---|---|---|---|
| `APP_URL` | Canonical application origin for Laravel/Sanctum URL generation | Existing local origin | Exact `https://<owner-domain>` | No |
| `APP_ENV`, `APP_DEBUG` | Environment and error detail | `local`, debug may be on | `production`, debug off | No |
| `APP_TRUSTED_HOSTS` | Comma-separated regex host bodies accepted by host protection | Default `^127\.0\.0\.1$,^localhost$` | Exact production hostname pattern; never a wildcard | No |
| `SANCTUM_STATEFUL_DOMAINS` | Hosts that receive stateful SPA cookies | Existing explicit local origins | Exact production hostname, no scheme | No |
| `SESSION_DRIVER` | Session store | Existing local driver | Owner-approved production store | No |
| `SESSION_DOMAIN` | Cookie domain | Usually `null` for loopback | `null` for one exact host; only set for a deliberate subdomain design | No |
| `SESSION_SECURE_COOKIE` | HTTPS-only cookie flag | `false` for local HTTP | `true` for HTTPS hosting | No |
| `SESSION_SAME_SITE`, `SESSION_HTTP_ONLY`, `SESSION_PATH` | Cookie scope/access attributes | `lax`, `true`, `/` defaults | Keep explicit and least-privileged; `lax` fits same-origin | No |
| `DB_*`, `QUEUE_CONNECTION`, `CACHE_STORE` | Persistence and background work | Existing local/XAMPP values | Owner-provided hosting values | Yes for credentials |
| `BROWSER_WORKER_URL`, `BROWSER_WORKER_TOKEN` | Read-only worker link | Existing local values | Only if worker is deployed; token stays backend-only | Token is secret |
| `GMAIL_CLIENT_ID`, `GMAIL_CLIENT_SECRET`, `GMAIL_REDIRECT_URI` | Existing read-only Gmail OAuth config keys | Owner-supplied, backend-only | Same keys, production-specific exact redirect URI | ID/URI public-ish, secret is secret |
| `APPLYMATE_*` update/runtime keys | Existing packaged-runtime contract | Preserved as-is | Preserved as-is; no installer work here | Depends on key |

`backend/.env.example` now documents `APP_TRUSTED_HOSTS`, session security flags
and the three existing Gmail keys as empty placeholders. No actual `.env` was
modified.

### 3.3 Config cache

No `backend/bootstrap/cache/config.php` or `env.php` was present at inspection
time, so no refresh was needed. If the deployment enables config caching, clear
and rebuild it through the deployment's approved procedure after changing env
variables.

---

## 4. Frontend API URL strategy

The API origin is now centralized in `frontend/src/config/api.ts`:

- `API_ROOT` is the single `VITE_API_URL` reader.
- `API_V1_ROOT` is `${API_ROOT}/api/v1`.
- `frontend/src/services/api.ts` uses `API_V1_ROOT` for the axios instance.
- `frontend/src/services/auth.ts` uses `API_ROOT` for the CSRF cookie request.
- `frontend/src/services/profile.ts` uses `API_ROOT` for resume download URLs.
- `frontend/src/bootstrap.ts` uses `API_ROOT` for global axios defaults.

No component contains an environment-specific domain or port. User-entered
example URLs in settings/job-source forms are product data, not application API
configuration.

---

## 5. Sanctum, CSRF and host compatibility

### Verified implementation

- `config/sanctum.php:28-32` builds the stateful list from
  `SANCTUM_STATEFUL_DOMAINS`, Laravel defaults and `Sanctum::currentRequestHost()`.
- `config/session.php:159,172,202` makes domain, secure flag and same-site mode
  environment-driven.
- `bootstrap/app.php` enables `statefulApi()` and keeps `EnforceTrustedHost`.
- Host patterns are parsed from `APP_TRUSTED_HOSTS` at bootstrap; the default is
  loopback only. `subdomains: false` remains in force.
- Existing focused security tests pass: 33 tests / 160 assertions.

### Production requirements

- Set `APP_URL` to the exact HTTPS origin.
- Set `APP_TRUSTED_HOSTS` to the exact escaped hostname body for the owner's
  domain. Do not use `.*`, a bare domain suffix or a permissive subdomain pattern.
- Set `SANCTUM_STATEFUL_DOMAINS` to the exact hostname (no `https://`).
- Set `SESSION_SECURE_COOKIE=true`; keep `SESSION_HTTP_ONLY=true`.
- Keep `SESSION_SAME_SITE=lax` for same-origin. Do not switch to `none` unless a
  separately approved cross-site architecture requires it.
- Keep CORS explicit; same-origin requests should not depend on it.

Authentication and authorization were not weakened to make an environment work.

---

## 6. Gmail OAuth local and production configuration

### 6.1 Existing secure implementation

- `backend/config/services.php:45-50` reads only `GMAIL_CLIENT_ID`,
  `GMAIL_CLIENT_SECRET` and `GMAIL_REDIRECT_URI`.
- `GmailOAuthService.php` requests only `gmail.readonly`, uses user-bound
  single-use state, sends `access_type=offline` and `prompt=consent`, and sends
  the configured redirect URI verbatim on authorization and token exchange.
- Tokens use Laravel's `encrypted:array` cast and are hidden from API output.
- Revoke/disconnect remains available; no send/modify scope exists.
- Follow-up messages remain drafts; no auto-send or auto-submission was added.

### 6.2 Callback contract

- Google's browser return target is the SPA `/email` route, not the backend API
  callback path.
- The SPA presents manual `code`/`state` inputs and posts them to
  `POST /api/v1/email/oauth/callback`.
- Laravel validates state and exchanges the code server-side.
- The redirect URI must match Google's authorized URI exactly: scheme, host,
  port, path and trailing slash.

This contract is usable locally and in future same-origin production as long as
the configured origin is stable and the URI is registered exactly.

Local example shape, not an approved value:

`GMAIL_REDIRECT_URI=<local-app-origin>/email`

Production example shape, not an approved value:

`GMAIL_REDIRECT_URI=https://<owner-domain>/email`

No URL was invented, no authorization URL was generated and no token request was
made.

### 6.3 Optional backend-owned callback migration (documentation only)

The current manual `code`/`state` handoff is functional but less reliable than a
backend-owned browser callback because the authorization code appears in the
browser URL and must be transferred by the user. A backend-owned callback would
materially improve reliability and reduce code exposure. It is **not implemented**
here.

Required migration if the owner later approves it:

1. Register a provider-facing GET callback route owned by Laravel and make the
   authorization request use a session/cookie-bound state value.
2. Exchange the code immediately on that route; do not expose the code to the
   SPA URL or a manual form.
3. Redirect the browser back to `/email` with only a non-secret status flag.
4. Update Google's authorized redirect URI and `GMAIL_REDIRECT_URI` to the exact
   backend callback path.
5. Update OAuth tests and re-run read-only acceptance.
6. Keep `gmail.readonly`, encrypted tokens, user binding and revoke unchanged.

Compatibility impact: the exact Google redirect URI changes, the current manual
form becomes obsolete, and owner Google Cloud configuration must be redone. Do
not start this migration without explicit owner approval.

---

## 7. Tauri desktop compatibility

- `src-tauri/tauri.conf.json:6-8` points `frontendDist` to
  `../backend/public/build`, so the same Vue build is used.
- `src-tauri/src/lib.rs:120-197` exposes six Runtime Manager IPC commands;
  `frontend/src/services/runtime.ts` calls them through `invoke`. No Runtime
  Manager or installer source was changed.
- API calls remain business-logic-agnostic: the desktop build selects a backend
  origin with `VITE_API_URL` at build time instead of rewriting services.
- Current CSP is `default-src 'self'` (`tauri.conf.json:23-25`). If a Tauri build
  targets a backend on a different origin, an exact `connect-src` origin must be
  approved in a separate change; wildcards are not acceptable.
- With `VITE_API_URL` empty, relative API paths point at the Tauri document
  origin. That is suitable only when the packaged backend is served on the same
  origin; otherwise set the explicit approved backend origin for the build.
- Full hosted-backend desktop acceptance is not performed in this task.

---

## 8. Future hosting migration checklist

1. Owner supplies the production domain and confirms HTTPS termination.
2. Set `APP_URL`, `APP_TRUSTED_HOSTS`, `SANCTUM_STATEFUL_DOMAINS`,
   `SESSION_SECURE_COOKIE`, `SESSION_DOMAIN` and session driver on the host.
3. Supply backend secrets only in the hosting environment; never in Vue, Git,
   reports or logs.
4. Build frontend with `VITE_API_URL` empty:
   `cd frontend && npm run build`.
5. Verify `backend/public/build/manifest.json` contains
   `resources/js/app.js` and `resources/css/app.css`.
6. Point the web root at `backend/public`; route only non-file paths to Laravel;
   protect `api/*`, `sanctum/*`, `build/*`, `storage/*`, `spa/*`, `assets/*`.
7. Run migrations and start the approved queue/scheduler processes using the
   deployment's existing operating procedure. Do not run destructive DB reset.
8. Clear/rebuild Laravel config cache if used, then verify health, CSRF cookie,
   login, SPA refresh on `/email`, API 404 behaviour and secure cookies.
9. For Gmail, register exactly `https://<owner-domain>/email` and configure the
   same `GMAIL_REDIRECT_URI`; keep `gmail.readonly`.
10. Re-run focused acceptance after domain/hosting is available; do not claim
    production PASS from offline source evidence alone.

---

## 9. Known limitations and owner-dependent steps

- Production domain is unknown; all production URLs remain placeholders.
- Host trust, session cookies and Sanctum production values must be verified on
  the real host.
- Gmail client credentials, consent screen, test account and live-execution
  approval are still owner-gated.
- Tauri CSP/backend origin needs a separate approval if the desktop build uses a
  split origin.
- Runtime Manager, installer, Stage G, Chromium/WebView2 and desktop live
  acceptance remain outside this task.
- No live hosting deployment, OAuth authorization, mailbox read, send or
  application submission was performed.

---

## 10. Final report

### Implemented

- Centralized frontend API origin in `frontend/src/config/api.ts` and updated
  its four consumers.
- Environment-driven host trust via `APP_TRUSTED_HOSTS` with a safe loopback
  default and no wildcard relaxation.
- Example configuration contract updated for frontend, backend session flags and
  backend-only Gmail keys.
- README frontend environment guidance corrected for same-origin production.

### Tested

| Check | Result |
|---|---|
| `cd frontend && npm run build` (`vue-tsc -b && vite build`) | **PASS** — 165 modules transformed, build completed |
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage --filter='TrustedHostTest\|StatefulSessionTest\|TransportSurfaceTest\|AuthenticationTest'` | **PASS** — 33 tests, 160 assertions |
| Direct `import.meta.env.VITE_API_URL` reads in frontend source | Only `frontend/src/config/api.ts` |
| Git staged files | 0 before and after |

The build emitted a pre-existing Vite advisory about a dynamically imported auth
store also being statically imported elsewhere. It is non-fatal and unrelated to
the API origin change.

### Documented

- Local Laravel-served SPA, Vite proxy, production same-origin and Tauri paths.
- Exact environment variable purposes and secret boundaries.
- Sanctum/CSRF/session/host-trust contract.
- Gmail local/production OAuth contract and optional backend-callback migration.
- Tauri API endpoint and CSP limitations.
- Future hosting migration checklist.

### Pending

- Owner domain and hosting origin.
- Production env values, host allowlist and secure-cookie verification.
- Gmail Google Cloud setup and local credential configuration.
- Tauri split-origin CSP decision, if applicable.

### Blocked

- Live Gmail OAuth acceptance: `BLOCKED — OWNER INPUT REQUIRED`.
- Production deployment acceptance: not attempted.
- Runtime Manager/installer/Stage G and desktop live acceptance: unchanged gates.

### Verdict

**Architecture compatibility: PASS for local-first, hosting-ready design.**
**Current local configuration: functional and preserved.**
**Production hosting readiness: configuration/documentation ready; deployment
acceptance pending the owner's domain and host.**
**Gmail live OAuth: NO — must not begin until every owner gate passes and the
owner sends `START LIVE GMAIL OAUTH ACCEPTANCE`.**
