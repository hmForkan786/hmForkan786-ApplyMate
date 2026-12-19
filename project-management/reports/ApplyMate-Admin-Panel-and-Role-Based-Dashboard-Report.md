# ApplyMate — Admin Panel White Screen & Role-Based Dashboard Report

**Date:** 2026-12-04
**Scope:** Admin white-screen root cause, single login → role-based dashboards, authorization, admin page rendering. No Priority 3 work.
**Final verdict:** **PARTIAL** — the structural defect is fixed and all non-admin live checks pass, but a real authorized admin account is unavailable; admin live evidence uses a controlled in-browser admin-state override, not a real admin login.

---

## 1. White-screen root cause

Investigation steps:

- Reviewed router, admin route metadata, sidebar config, auth store, API client, backend admin routes/middleware, Vite output, and deployed assets.
- Launched the real desktop app, logged in with the synthetic disposable account, simulated admin via state, captured browser console/network events, and visited every admin URL: `/ai-settings`, `/job-sources`, `/backup`, `/updates`, `/admin`.
- All existing admin page chunks loaded with HTTP 200. No JavaScript exception (`Runtime.exceptionThrown`) occurred. Pages rendered their headings and forms; expected backend 403 responses were handled, not fatal.
- `/admin` had **no route definition**. It fell through to the catch-all (404 page in the current build; in older builds the catch-all rewrote it to Dashboard). There was no Admin Dashboard component and no role-based destination: even an admin always landed on the regular User Dashboard.

**First actual failure:** the navigation target itself did not exist as a functional admin page. The white/blank admin screen is a missing-route/missing-destination defect, not a JS runtime crash, Sanctum failure, or broken asset. Admin pages previously tested only with simulated state masked this gap.

No Laravel backend error was involved in the observed flow; the only relevant log entries were from earlier unauthorized CLI diagnostics.

---

## 2. Exact files changed

- `frontend/src/router/index.ts` — added `/admin` (`name: admin-dashboard`) with `requiresAuth` + `requiresAdmin`; catch-all unchanged (already a 404 page).
- `frontend/src/pages/auth/Login.vue` — added role-aware destination resolution after successful login; generic `/` redirect is resolved by role; admin-only requested redirects are rejected for regular users.
- `frontend/src/pages/AdminDashboard.vue` (new) — admin overview and capability cards with explicit implemented / partial / not-implemented labels.
- `frontend/src/components/navigation/SidebarNav.vue` — added admin-only “Admin Dashboard” link.

Generated output refreshed: `backend/public/build/*` and the isolated install copy. No backend, database, `.env`, or auth-flow source changed.

---

## 3. Admin and user route architecture

- One login page: `frontend/src/pages/auth/Login.vue`, one auth store, one Laravel Sanctum session. No JWT, no second login, no local-token state.
- After login: store already verifies the session with `GET /api/v1/auth/me`; the resolved `user.is_admin` selects the destination.
- Admin: `/admin` → `AdminDashboard.vue`; admin-only links `/ai-settings`, `/job-sources`, `/backup`, `/updates`.
- Regular user: `/` → existing `Dashboard.vue`; all existing user routes/workflows unchanged.
- Valid explicit redirects are preserved only for internal paths the user is authorized to reach; admin-only targets are denied to regular users at login resolution.
- Unknown routes still render `NotFound.vue` (404), not a Dashboard rewrite.

---

## 4. Login redirection behavior

| Scenario | Result | Evidence |
|---|---|---|
| Regular user login with no explicit target | **PASS** → User Dashboard | Prior live runs: `/` , `Dashboard - ApplyMate` |
| Regular user login with `redirect=/jobs` | **PASS** → `/jobs` | Live desktop: `/jobs`, `Discover Jobs - ApplyMate` |
| Simulated admin login with generic `/` redirect | **PASS** → Admin Dashboard | Live desktop: `/admin`, `Admin Dashboard - ApplyMate` |
| Regular user requesting admin redirect | **PASS** — falls back to User Dashboard | Logic verified; route meta `requiresAdmin` checked on resolved target |

Priority 1 CSRF, session persistence, logout and 401 handling were preserved; no auth store or interceptor change was needed.

---

## 5. Role and permission verification

| Check | Result | Evidence |
|---|---|---|
| Admin links visible only to admins | **PASS** | Non-admin `nav` admin href list `[]`; simulated admin list `/admin,/ai-settings,/job-sources,/backup,/updates` |
| Regular user direct `/admin` | **PASS** — rejected, redirected to `/` | Live desktop: `/` , `Dashboard - ApplyMate` |
| Regular user admin API access | **PASS** — backend 403 | In-page fetch: `/ai/usage` 403, `/backups` 403; `/auth/me` 200, `/ai/settings` 200 |
| User data ownership | **PASS** | Existing backend feature suite passes (372 tests) |
| Backend authorization authoritative | **PASS** | Frontend hiding is not the only control; admin middleware returns 403 |
| No privilege from frontend state/localStorage | **PASS** | `is_admin` comes only from `/auth/me`; no write path in frontend code |

The simulated admin override changed only the in-browser response used for UI verification; no database record, session, or role was modified.

---

## 6. Admin and user dashboard evidence

- **Admin Dashboard:** screenshot `tmp/admin-dashboard.png` (98,449 bytes) shows heading “Admin Dashboard”, system overview (Backend `healthy`, AI requests `Unavailable` with admin-access note, Role `Administrator`), and capability cards. Active sidebar item `Admin Dashboard`. No white screen.
- **Admin capabilities:** AI provider configuration, job source management, backup/restore and update management marked *implemented* with working links; system health marked *partial* (public health endpoint only); user management and system settings marked *not implemented* because no backend endpoints exist. No functionality was invented.
- **User Dashboard:** preserved; regular user login with explicit redirect landed on `/jobs` and all 13 user links remain registered and working from the earlier audit.
- **AI Settings:** with simulated admin, `/ai-settings` rendered provider, fallback provider, model, API key entry (masked existing value), base URL, temperature, max tokens, Save settings and Test connection. No key value was displayed.

---

## 7. Backend authorization tests

- Full backend suite: **PASS** — 372 tests, 2265 assertions (`php -d opcache.enable_cli=0 vendor/bin/phpunit`, `APP_ENV=testing`).
- Includes existing AI admin tests: non-admin cannot update AI settings or run provider test; admin-only endpoints return JSON 403; secret masking assertions pass.
- No backend files were changed in this task.

---

## 8. Live desktop acceptance evidence

| Test | Result |
|---|---|
| Single login page | **PASS** — one Login.vue / Sanctum flow |
| Regular user login → User Dashboard | **PASS** |
| Admin login → Admin Dashboard | **PASS (simulated admin state only)** |
| Admin route authorization | **PASS** (non-admin denied; simulated admin allowed) |
| Regular user admin URL access | **PASS** — rejected |
| Regular user admin API access | **PASS** — 403 |
| User data ownership | **PASS** — backend suite |
| Admin page rendering | **PASS (simulated admin state only)** |
| Admin AI Settings rendering | **PASS (simulated admin state only)** |
| Admin navigation | **PASS** — all admin links present and navigable with simulated admin |
| User navigation | **PASS** |
| Browser refresh | **PASS** — `/admin` restored after reload with override; `/email` retained in earlier audit |
| Back/forward navigation | **PASS** in earlier audit |
| Session persistence | **PASS** — cookie restored after desktop restart (Priority 1 evidence preserved) |
| Logout | **PASS** — simulated admin logout returned to `/login` |
| Unknown route | **PASS** — 404 page |
| Frontend production build | **PASS** — 5.29s / 5.99s, exit 0 |
| Relevant backend tests | **PASS** — 372 / 2265 |

---

## 9. AI Settings integration

- Existing endpoints used: `/api/v1/ai/providers`, `/api/v1/ai/settings`, `/api/v1/ai/usage`, `/api/v1/ai/test`.
- No new endpoint invented. OpenRouter selection, model, encrypted credential entry/update, fallback provider and provider status are supported by the existing page and backend.
- Saved API keys remain masked; no key was printed, logged, screenshotted or committed. Protected ports 8000/3306 were not accessed for credentials.
- No live AI request was made in this task; Priority 2 live acceptance remains separately pending.

---

## 10. Admin account and credential safety

- Inspected available isolated data: the only disposable account is `prompt1.user@example.test` (non-admin). Project seeder creates a non-admin `test@example.com`; no admin credentials are provisioned.
- The earlier “admin” used in tests was a controlled in-browser `is_admin = true` override — explicitly **not** a real admin account.
- No account was created, promoted, or modified; no protected or production database was touched.
- No credentials, cookies or session tokens were exposed.

**Blocker:** a disposable authorized admin account in the isolated environment is required to convert the simulated admin results into live verification.

---

## 11. Environment safety and process cleanup

- Ports 3306 (PID 15728) and 8000 (PID 3464) untouched; isolated ports 3313/8080/8100 unchanged.
- No XAMPP, R11/R8, R16, `%APPDATA%\ApplyMate`, or `C:\Program Files\ApplyMate` access. No `.env` or global environment change.
- Process cleanup: desktop PIDs 19316, 16392 and 1692 were each ownership-verified (isolated `ApplyMate.exe`, creation times checked) and closed via `CloseMainWindow`. CDP override helper PID 532 was verified by command line (`cdp-fetch-admin.ps1`) and stopped. No unrelated process was terminated. No isolated desktop process remains.
- No destructive Git operation, stage, commit or push. HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; dirty count 216 (pre-existing uncommitted work preserved).
- Disk checked before builds. Final C: free **11,571,900,416 bytes** (~10.78 GiB).

---

## 12. Remaining limitations

- **Live admin login not verified** with a real authorized account; all admin UI evidence uses a controlled response override. This is the reason for PARTIAL, not PASS.
- User management and global system settings are explicitly not implemented (no backend endpoints); the Admin Dashboard labels them accordingly.
- System diagnostics are partial (application health only).
- Existing admin page API actions (backup create/restore, update install/rollback) were not executed; only page rendering and authorization boundaries were verified.

**Conclusion:** the white-screen/missing-destination defect is repaired with a real Admin Dashboard and role-based login routing; all non-admin and boundary checks pass live. Owner authorization and a safe isolated admin test account are needed for final live Admin PASS. Priority 3 was not started.
