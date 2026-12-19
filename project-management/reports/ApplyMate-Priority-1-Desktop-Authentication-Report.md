# ApplyMate Priority 1 — Desktop Authentication, Dashboard Navigation & Session Persistence

**Date:** 2026-12-04
**Scope:** Complete the remaining Priority 1 desktop authentication work only. Isolated Prompt 10 acceptance environment. No real user accounts or data used.
**Final verdict:** **PASS** — every required Priority 1 acceptance test passed with live desktop evidence.

---

## 1. Root cause of each failure

The previous report's suggested causes were not assumed correct. The flow was traced with a Chrome DevTools Protocol (CDP) capture attached to the real Tauri WebView, plus controlled A/B HTTP probes against the isolated Laravel backend.

### 1.1 Post-login navigation failure and session loss (primary cause)

CDP capture of the previous UI login showed:

```
POST /api/v1/auth/login           -> 200  (Set-Cookie: new laravel_session)
GET  /api/v1/auth/me              -> 401
GET  /api/v1/dashboard            -> 401
POST /api/v1/runtime/session/release -> 401/419 (repeated continuously)
```

Root cause chain:

1. The global Axios 401/419 interceptor called `auth.setUser(null)` **unconditionally**.
2. `setUser(null)` called `releaseDashboardLease()`, which issues an authenticated POST to `/api/v1/runtime/session/release`.
3. When that lease request failed (401/419), it re-entered the same interceptor, which again called `setUser(null)` → another release request → **infinite request loop**.
4. Each 401/419 response from the loop set a fresh `laravel_session` and `XSRF-TOKEN` cookie. Those responses overwrote the authenticated session cookie set by the successful login in the WebView cookie store.
5. Subsequent authenticated GET requests therefore carried a new, unauthenticated session and returned 401. The route guard redirected back to Login, which is why the form appeared empty again after submit.

This was confirmed by the earlier CDP trace: after login 200 and a successful `/runtime/session/register` 200, a `/runtime/session/release` 419 was followed immediately by `/notifications/unread-count` 401 and `/dashboard` 401.

### 1.2 Session-authenticated GET requests rejected (second cause)

Curl A/B probes with the disposable account against `http://127.0.0.1:8080`:

| Probe | CSRF | Login | Set-Cookie on login | `/auth/me` |
|---|---|---|---|---|
| No `Referer` header | 204 | **401** | no | 401 |
| `Referer: http://127.0.0.1:8080/` | 204 | **200** | yes (2) | **200** |

Raw CDP headers from the WebView showed:

- POST requests: `Origin: http://127.0.0.1:8080` present.
- GET requests: `Referer` empty/absent (no `Origin` is sent on same-origin GET XHRs).

Laravel Sanctum's `EnsureFrontendRequestsAreStateful::fromFrontend()` uses `referer ?: origin`. The SPA document was served with `Referrer-Policy: no-referrer`, so same-origin GET XHRs carried neither value. Sanctum therefore did not apply its stateful session middleware to GET requests (`/auth/me`, `/dashboard`, `/notifications/*`), and `auth:sanctum` rejected them with 401 even when the correct authenticated cookie was sent. Cookie hashes confirmed the browser sent the login-issued session cookie on `/auth/me` (hashes matched; values were never printed).

### 1.3 Session not restored after desktop restart

A consequence of 1.1 and 1.2. On restart, `auth.init()` called `/auth/me`, which was a GET without Referer → 401 → guest state → Login. With the fixes below, restart restores the session.

### 1.4 UI logout not verified

Previously blocked because no stable authenticated UI state was reachable. After 1.1/1.2 were fixed, the sidebar logout control was reachable and verified.

### 1.5 Previously fixed causes retained

The earlier Priority 1 fixes remain in place and were not replaced: Tauri loads the SPA from the helper-reported Laravel origin; helper process verification uses `PROCESS_VM_READ` and the correct x64 PEB command-line offset; Tauri IPC uses one connection per framed request; install assets are refreshed.

---

## 2. Exact files changed

| File | Change |
|---|---|
| `frontend/src/services/api.ts` | Added `suppressAuthRedirect()`, `waitForBackend()`, and the lease-endpoint exemption in the 401/419 interceptor. |
| `frontend/src/stores/auth.ts` | Retryable single-shot `init()`, `connectionError`, authoritative `/auth/me` verification after login, no-op `setUser(null)` when already guest, state updates on register/logout. |
| `frontend/src/router/index.ts` | Guard waits for backend readiness before resolving session state. |
| `frontend/src/pages/auth/Login.vue` | Displays backend connection error from the auth store. |
| `backend/app/Http/Middleware/SecurityHeaders.php` | `Referrer-Policy` changed from `no-referrer` to `same-origin`, with explanatory comment. |
| `backend/tests/Feature/Security/TransportSurfaceTest.php` | Two header assertions updated to `same-origin`. |

Previously changed and retained: `src-tauri/src/lib.rs`, `src-tauri/src/helper_lifecycle.rs`, `src-tauri/tauri.conf.json`.

Generated/installed artifacts refreshed: `backend/public/build/*`, isolated install `public/build/*`, isolated install `SecurityHeaders.php`, isolated install `ApplyMate.exe`.

No `.env`, global environment, XAMPP, protected resources, or Git history were modified.

---

## 3. What was fixed

- The 401/419 interceptor no longer clears auth for best-effort dashboard-lease traffic; a failing lease POST can no longer re-enter the interceptor or overwrite the authenticated session cookie.
- `setUser(null)` is now a no-op for an existing guest, stopping the repeated release-request storm.
- Successful login is confirmed with a fresh authoritative `GET /api/v1/auth/me` before the user is marked authenticated and before navigation; a failed verification leaves the user on Login.
- Router initialization waits for the managed backend and runs once; interceptor redirects are suppressed during restoration so they cannot cancel navigation.
- `Referrer-Policy: same-origin` preserves cross-origin referrer suppression while allowing Sanctum to identify the same-origin SPA on GET requests.
- Backend-unavailable errors are shown clearly on the login form without exposing secrets.

Laravel Sanctum, the session cookie architecture, and the existing Tauri/helper connectivity design were preserved.

---

## 4. Automated test results

| Test | Result |
|---|---|
| Frontend production build (`npm run build` from `frontend/`) | **PASS** — built in 8.90s |
| Tauri release build (`cargo build --release`) | **PASS** — shell SHA-256 prefix `D30A6A868089DE76` |
| Backend auth suite (`php artisan test --filter=Auth`, `APP_ENV=testing`) | **PASS** — 35 tests, 124 assertions |
| Full backend suite (`php artisan test`, `APP_ENV=testing`) | **PASS** — 361 tests, 2205 assertions |

Note: the earlier `APP_ENV=local` CSRF test failures were a test-environment mismatch; with `APP_ENV=testing` all auth and transport tests pass.

---

## 5. Live desktop acceptance results

Environment: isolated Prompt 10 runtime (MariaDB 3313, Laravel 8080, worker 8100), isolated WebView profile `webview2-acceptance`, process-local CDP port 9335/9336. Disposable account `prompt1.user@example.test` reused; no credentials written to any file or report.

| Acceptance test | Result | Evidence |
|---|---|---|
| Login page rendering | **PASS** | PID 2984 at 16:46:07+06:00; CDP URL `http://127.0.0.1:8080/login?redirect=/`, title `Login - ApplyMate` |
| CSRF initialization | **PASS** | `GET /sanctum/csrf-cookie` → 204; login request carried `X-XSRF-TOKEN` (value not logged) |
| Valid UI login | **PASS** | Credentials typed through UI Automation into `login-email` / `login-password`; Sign in invoked at 16:46:40+06:00; `POST /api/v1/auth/login` → 200 |
| Login → Dashboard navigation | **PASS** | URL became `http://127.0.0.1:8080/`, title `Dashboard - ApplyMate`; screenshot `acceptance-dashboard.png` (84,561 bytes) |
| Current-user retrieval | **PASS** | `GET /api/v1/auth/me` → 200 in the same desktop request chain |
| Desktop application restart | **PASS** | PID 2984 closed gracefully; relaunch PID 17452 at 16:47:14+06:00 |
| Session restoration after restart | **PASS** | URL restored to `/`, title `Dashboard - ApplyMate`; screenshot `acceptance-restored.png` (80,683 bytes) |
| Protected route access | **PASS** | After re-login, redirect query honored: `/settings` → title `Settings - ApplyMate` |
| UI logout | **PASS** | Sidebar `Log out` invoked at 16:47:49+06:00; URL became `/login`, title `Login - ApplyMate` |
| Access after logout | **Rejected** | In-page `fetch`: `/api/v1/auth/me` → 401, `/api/v1/dashboard` → 401 |
| Session expiry handling | **PASS** | Deleted `laravel_session` via CDP, navigated to `/settings` → redirected to `/login?redirect=/settings` |
| HTTP 401 redirect | **PASS** | Protected page after logout/expiry redirects to Login with `redirect` query; no login endpoint redirect |
| No authentication redirect loop | **PASS** | URL remained stable at `/login?redirect=/settings` after 12 seconds and after reload; no repeated `/auth/me` calls observed |
| Backend authentication tests | **PASS** | 35 tests / 124 assertions; full suite 361 / 2205 |
| Frontend production build | **PASS** | 8.90s |
| Tauri release build | **PASS** | SHA-256 prefix `D30A6A868089DE76` |

CDP network trace for the successful UI login (redacted, statuses only):

```
GET  /sanctum/csrf-cookie                 -> 204
POST /api/v1/auth/login                   -> 200
GET  /api/v1/auth/me                      -> 200
POST /api/v1/runtime/session/register     -> 200
GET  /api/v1/notifications/unread-count   -> 200
GET  /api/v1/dashboard                    -> 200
GET  /api/v1/health                       -> 200
```

Evidence files (isolated run only): `tmp/cdp-acceptance.log`, `tmp/acceptance-dashboard.png`, `tmp/acceptance-restored.png`, `tmp/cdp-final.log`, `tmp/cdp-reload.log`, `tmp/cdp-delete2-out.txt`.

---

## 6. Login → Dashboard → Restart → Session Restore → Logout evidence

- **16:46:07+06:00** — desktop launched (PID 2984), Login rendered from `http://127.0.0.1:8080/login?redirect=/`.
- **16:46:40+06:00** — UI credentials submitted; CSRF 204, login 200, `/auth/me` 200, dashboard 200.
- **16:46:48+06:00** — screenshot shows authenticated Dashboard for `Prompt1`; sidebar visible; backend status `Connected`.
- **16:47:14+06:00** — desktop restarted (PID 17452) with the same WebView profile.
- **16:47:20+06:00** — screenshot shows authenticated Dashboard again, no Login screen.
- **16:47:49+06:00** — UI logout invoked; Login page restored; in-page API probes returned 401/401.
- **16:49:04+06:00** — re-login honored the prior `redirect=/settings` destination, confirming protected-route flow.
- After cookie deletion, protected navigation returned to Login cleanly and stayed there.

No password, cookie value, CSRF token, or authorization header was written to these records. Cookie comparisons used one-way hashes only.

---

## 7. Session expiry and 401 handling results

- **PASS** — Removing the Sanctum session cookie in the isolated WebView and navigating to a protected route produced a single clean redirect to Login with `redirect=/settings`.
- **PASS** — URL remained unchanged after 12 seconds and after a page reload: no redirect loop.
- **PASS** — HTTP 401 from `/auth/me` and `/dashboard` after logout is handled by the router guard; the login POST itself is public and returned 200 without any authentication redirect.
- **PASS** — `auth.init()` is single-shot (`initialized` guard), and backend readiness is checked before it runs.
- **Observation (non-blocking):** on an expired-session page reload, the interceptor may resolve guest state before the guard's own `/auth/me` call; the outcome is still a clean Login redirect, so no additional change was made.

---

## 8. Process cleanup results

| Process | Verification | Action |
|---|---|---|
| PID 15356 (from previous report) | Inspected: `conhost.exe`, started 16:21:23+06:00, not an ApplyMate desktop process | Left untouched |
| PID 2984 | Ownership verified: isolated `ApplyMate.exe`, created 16:46:07+06:00 | Closed gracefully via `CloseMainWindow`, exited |
| PID 17452 | Ownership verified: isolated `ApplyMate.exe`, created 16:47:15+06:00 | Closed gracefully via `CloseMainWindow`, exited |
| CDP capture helpers (PIDs 2528, 18356, 8968, 2728) | Verified command line contained `cdp-capture.ps1` | Stopped only when still running; otherwise already gone |

No process was terminated by name alone. At completion, no isolated `ApplyMate.exe` process remains running. The managed helper/runtime (ports 3313/8080/8100) was left running as required.

---

## 9. Protected environment verification

| Check | Result |
|---|---|
| Port 3306 | PID 15728, unchanged, untouched |
| Port 8000 | PID 3464, unchanged, untouched |
| Isolated ports | 3313 PID 17240, 8080 PID 18112, 8100 PID 17508 — unchanged |
| XAMPP Apache/MySQL | Not stopped, restarted, modified, or connected to |
| `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\` | Not used |
| R11/R8 resources | Not used |
| `%APPDATA%\ApplyMate` | Not used as test data |
| `C:\Program Files\ApplyMate` | Not used as a test target |
| `.env` / global environment / PHP config | Not modified; all overrides were process-local |
| WebView profile | Isolated `tmp\webview2-*` folders only |
| Git | HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; working tree dirty count 201; no stage, commit, push, reset, or destructive operation |
| Secrets | No credentials, tokens, cookies, or headers exposed in logs or reports |

---

## 10. Final disk space

`C:` free at completion: **11,736,739,840 bytes** (~10.9 GiB). Builds were run after checking available space.

---

## 11. Remaining limitations

- Testing used only the isolated disposable account; no real user account or production data was touched.
- Cross-browser, cross-machine, or hosted-deployment session behavior was not tested (outside Priority 1 desktop scope).
- Invalid-credential UI validation messages were not re-exercised in this round; the 422 handling path was left unchanged.
- CDP remote debugging was enabled only through a process-local environment variable for the isolated WebView profile; no global configuration was changed.

**Conclusion:** All required Priority 1 acceptance tests pass with live desktop evidence. Priority 2 was not started.
