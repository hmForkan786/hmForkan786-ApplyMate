# ApplyMate — Sidebar Navigation & AI Settings Route Audit

**Date:** 2026-12-04
**Scope:** Navigation defect investigation and repair only. No Priority 3 work, no AI credential work, no unrelated features.

## 1. Root cause of the AI Settings redirect

- `frontend/src/router/index.ts` registers `/ai-settings` with `meta: { requiresAuth: true, requiresAdmin: true }`.
- `frontend/src/components/navigation/SidebarNav.vue` defined `adminOnly` on only two links (`/backup`, `/updates`). The AI Settings link and the Job Sources link were rendered for every authenticated user even though their routes are admin-only.
- The router guard correctly enforces `requiresAdmin` by returning `{ name: 'dashboard' }` when `auth.user?.is_admin` is false. A non-admin user therefore saw the AI Settings item, clicked it, and was immediately redirected to Dashboard.
- **Root cause:** authorization metadata was inconsistent between the sidebar menu configuration and the route definitions. The route was correct; the menu visibility was wrong.
- A second defect was found: the router catch-all redirected every unknown path to Dashboard, masking missing/broken route definitions instead of showing a not-found page.

No backend endpoint, Sanctum behavior, session logic, or layout architecture was at fault.

---

## 2. Exact files changed

- `frontend/src/components/navigation/SidebarNav.vue` — added `adminOnly: true` to the AI Settings and Job Sources links so menu visibility matches route authorization.
- `frontend/src/router/index.ts` — replaced the catch-all Dashboard redirect with a real `not-found` route and page component.
- `frontend/src/pages/NotFound.vue` (new) — minimal 404 page with a link back to Dashboard.

Generated output refreshed: `backend/public/build/*` (frontend production build) and the isolated install's `public/build/*`. No backend source, tests, `.env`, global environment, or protected resources were modified.

---

## 3. Full sidebar navigation audit table

Tests were run in the real Tauri desktop window against the isolated managed backend (`http://127.0.0.1:8080`) using the disposable synthetic account, with Chrome DevTools Protocol used only to read URLs/titles and click links.

| # | Sidebar item | Target | Result | Evidence |
|---|---|---|---|---|
| 1 | Dashboard | `/` | **PASS** | Click → `/`, title `Dashboard - ApplyMate` |
| 2 | Discover Jobs | `/jobs` | **PASS** | Click → `/jobs`, `Discover Jobs - ApplyMate` |
| 3 | Saved Searches | `/saved-searches` | **PASS** | Click → `/saved-searches`, `Saved Searches - ApplyMate` |
| 4 | Saved Jobs | `/saved-jobs` | **PASS** | Click → `/saved-jobs`, `Saved Jobs - ApplyMate` |
| 5 | Analytics | `/analytics` | **PASS** | Click → `/analytics`, `Analytics - ApplyMate` |
| 6 | Recommended | `/recommended` | **PASS** | Click → `/recommended`, `Recommended Jobs - ApplyMate` |
| 7 | Applications | `/applications` | **PASS** | Click → `/applications`, `Applications - ApplyMate` |
| 8 | Notification Inbox | `/notifications` | **PASS** | Click → `/notifications`, `Notifications - ApplyMate` |
| 9 | My Profile | `/profile` | **PASS** | Click → `/profile`, `My Profile - ApplyMate` |
| 10 | Settings | `/settings` | **PASS** | Click → `/settings`, `Settings - ApplyMate` |
| 11 | Job Preferences | `/preferences` | **PASS** | Click → `/preferences`, `Job Preferences - ApplyMate` |
| 12 | AI Settings | `/ai-settings` | **PASS (fixed)** | Before fix: non-admin saw link and was redirected to Dashboard. After fix: link hidden for non-admin; with an admin state it opens `/ai-settings`, title `AI Settings - ApplyMate` and renders the full settings form. Real admin credential not available — see §8. |
| 13 | Job Sources | `/job-sources` | **PASS (fixed)** | Same adminOnly defect; after fix, hidden for non-admin and opens `/job-sources` with admin state. |
| 14 | Browser Auto | `/browser-automation` | **PASS** | Click → `/browser-automation`, `Browser Automation - ApplyMate` |
| 15 | Employer Emails | `/email` | **PASS** | Click → `/email`, `Employer Emails - ApplyMate`; page refresh stayed on `/email` |
| 16 | Notifications (dropdown) | dropdown → `/notifications` | **PASS** | Button click opened dropdown; `Open inbox` link targets `/notifications` |
| — | Backup & Restore | `/backup` | **PASS** | `adminOnly` already correct; hidden for non-admin, opens with admin state |
| — | Update Manager | `/updates` | **PASS** | `adminOnly` already correct; hidden for non-admin, opens with admin state |

Additional checks:

| Check | Result | Evidence |
|---|---|---|
| Direct `/ai-settings` as non-admin | **PASS** — redirects to Dashboard as designed | `/ai-settings` → `/`, `Dashboard - ApplyMate` |
| Direct `/job-sources`, `/backup`, `/updates` as non-admin | **PASS** — all redirect to Dashboard | Each → `/` |
| Unknown route `/no-such-page` | **PASS** — shows 404 page, no Dashboard rewrite | `/no-such-page`, title `Page Not Found - ApplyMate` |
| Back / forward navigation | **PASS** | `/updates` → back `/backup` → forward `/updates` |
| Page refresh on implemented route | **PASS** | `/email` remained `/email`, `Employer Emails - ApplyMate` after reload |
| Redirect loops | **PASS — none observed** | URL/title stable after each navigation; no repeated redirects |
| Blank/broken pages among visible links | **PASS — none found** | All 13 non-admin sidebar links resolved to their registered components |

---

## 4. Fixed routes

- `/ai-settings` — sidebar visibility now matches `requiresAdmin`; route and lazy component were already correct.
- `/job-sources` — same visibility fix applied.
- `/:pathMatch(.*)*` — no longer redirects to Dashboard; renders `NotFound.vue`.

The AI Settings page provides the existing intended UI: active provider, fallback provider, model, API key entry (masked existing value), base URL, temperature, max tokens, Save settings and Test connection. It uses the existing `/api/v1/ai/settings`, `/api/v1/ai/providers`, `/api/v1/ai/test` and `/api/v1/ai/usage` endpoints; no new endpoint was invented. No API key value was displayed or captured in screenshots/logs.

---

## 5. Unimplemented routes

No sidebar item points to an unimplemented page. All 13 non-admin links and all four admin routes have registered components. No dummy pages or fake data were created.

The only new page is the minimal `NotFound.vue`, required so broken URLs are visible rather than silently rewritten to Dashboard.

---

## 6. Authentication and authorization test results

| Test | Result |
|---|---|
| Non-admin sees only permitted sidebar links | **PASS** — AI Settings, Job Sources, Backup & Restore and Update Manager hidden after fix |
| Admin-only route visited by non-admin | **PASS** — redirected to Dashboard (no page/component leak) |
| Admin state sees all admin links | **PASS** — `/ai-settings`, `/job-sources`, `/backup`, `/updates` all visible |
| Admin navigation to those routes | **PASS** — all four opened with correct titles |
| Session restoration / guarded refresh | **PASS** — reload on `/email` restored authenticated page |
| Sanctum session architecture | **Unchanged** — Priority 1 fixes preserved |
| Unauthenticated access | **Unchanged** — existing guard sends to `/login` with `redirect` query |

Admin-state tests used a **test-only, in-browser Pinia state change** via CDP (`auth.user.is_admin = true`) because no real admin credential is available in the isolated environment. No backend record, session, or configuration was altered. Backend admin-only API operations were therefore not live-verified.

---

## 7. Frontend build and test results

| Check | Result |
|---|---|
| `npm run build` from `frontend/` | **PASS** — 6.13s, exit 0 |
| Backend suite `php -d opcache.enable_cli=0 vendor/bin/phpunit` | **PASS** — 372 tests, 2265 assertions |
| Frontend unit test framework | Not present in repository; no frontend unit suite available to run |

Screenshots and traces (isolated run only): `tmp/nav-ai-settings.png`, `tmp/nav-audit-out2.txt`, `tmp/nav-direct-out.txt`, `tmp/admin-nav-out.txt`, `tmp/nav-history-out.txt`, `tmp/nav-refresh-out.txt`, `tmp/notif-out.txt`.

---

## 8. Environment safety verification

- Ports 3306 (PID 15728) and 8000 (PID 3464) untouched; isolated ports 3313/8080/8100 unchanged.
- No XAMPP interaction; no R11/R8 resources; no `%APPDATA%\ApplyMate`; no `C:\Program Files\ApplyMate`.
- No global environment or `.env` changes; no secrets read, displayed or logged.
- Process cleanup: desktop PID 12444 was ownership-verified (isolated `ApplyMate.exe`, created 17:51:10+06:00) and closed gracefully via `CloseMainWindow`; no isolated desktop process remains.
- No file deletions, build-artifact removal, Git staging, commit, push, or destructive operation. HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; dirty count 215 (pre-existing uncommitted work preserved).
- Disk checked before build: C: free **11,744,737,424 bytes** (~10.94 GiB) at final check.

---

## 9. Remaining limitations / blockers

- **BLOCKED (not a navigation defect):** a real admin account was unavailable, so AI Settings was navigated and rendered with a simulated admin state only. The backend admin-only settings writes and connection test were not exercised live. The OpenRouter credential configured by the owner is not available in the accessible secure configuration (see `Phase-6.16-Real-AI-Integration-Report.md` §16).
- Notification dropdown content depends on backend notification data; only dropdown behavior and the inbox link were verified, not every notification action.
- No frontend unit test suite exists; verification is live desktop evidence plus production build.

---

## 10. Sidebar vertical scrolling implementation

### Files changed

Only `frontend/src/components/navigation/SidebarNav.vue` was changed for scrolling. No route, authentication, layout, CSS entrypoint, or dependency changes were made.

### Layout and scrollbar implementation

- Header (logo/branding): added `shrink-0` so it stays fixed at the top.
- Navigation container: changed from `flex-1` to `mt-4 min-h-0 flex-1 space-y-1 overflow-y-auto px-3`, added `tabindex="0"` for keyboard scrolling, and applied the scoped `sidebar-scroll` class.
- Notifications block and account footer: added `shrink-0` so they remain fixed at the bottom.
- Scoped CSS uses native scrolling only: `scrollbar-width: thin`, `scrollbar-color: #475569 #0f172a` (slate-700 thumb on slate-900 track), `overscroll-behavior: contain`, plus WebKit scrollbar width 6px and matching track/thumb colors. No JavaScript scrolling logic and no `overflow: hidden`.
- `min-height: 0` on the flex child allows the nav to shrink below its content height so `overflow-y: auto` actually engages.

### Live desktop results

| Check | Result | Evidence |
|---|---|---|
| Short desktop window (1300x560, viewport 1284x521) | **PASS** | Nav `clientHeight=271`, `scrollHeight=568`, `overflowY=auto`, `minHeight=0px`; last link bottom 676 vs nav bottom 363 before scrolling |
| Mouse wheel over sidebar | **PASS** | Real OS `MOUSEEVENTF_WHEEL` over nav → `scrollTop` 0→271, document `scrollTop` remained 0 |
| Touchpad-style small wheel deltas | **PASS** | Three small wheel events (−120 each) → nav `scrollTop` 297 (bottom), document 0 |
| Keyboard scrolling | **PASS** | Focused nav (`tabindex=0`), pressed `End` → nav `scrollTop` 0→297 (bottom), document 0 |
| Visible slim scrollbar | **PASS** | Screenshot `tmp/sidebar-scrolled.png` shows the scrollbar thumb on the dark navy sidebar |
| Logo/header fixed while scrolling | **PASS** | Header top remained 0; screenshot shows branding visible after scroll |
| Lower menu items accessible | **PASS** | After scrolling, Notification Inbox, My Profile, Settings, Job Preferences, Browser Auto and Employer Emails are visible |
| Active item visible after navigation | **PASS** | Clicked Employer Emails while scrolled; `/email` loaded and `a.router-link-active` text `Employer Emails` was inside the nav viewport |
| Page content does not scroll with sidebar | **PASS** | `document.scrollingElement.scrollTop = 0` after wheel and keyboard scrolling |
| No horizontal scrolling | **PASS** | `nav.scrollWidth <= nav.clientWidth` at both short and normal heights |
| Normal/resized window (1300x820, viewport 1284x781) | **PASS** | Nav `clientHeight=531`, `scrollHeight=568` (still independently scrollable, no clipping), header top 0, no horizontal scroll |
| Responsive breakpoint behavior | **PASS** | At viewport width <1024px the mobile drawer behavior is unchanged; desktop sidebar appears at >=1024px |

Initial CDP-synthesized wheel events scrolled the document because the test window was narrower than the desktop breakpoint and the sidebar was off-screen; after widening the window, real OS wheel and keyboard events both scrolled only the nav, as reported above.

### Build and tests

- `npm run build` from `frontend/`: **PASS** (6.05s, exit 0).
- Backend suite: unchanged by this task (no backend files modified); last full run in this session PASSED (372 tests, 2265 assertions).
- Frontend unit test suite: not present in the repository; no frontend unit tests available to run.

### Remaining issues

- Physical laptop touchpad hardware was not available; touchpad scrolling was verified through small wheel events, which use the same browser wheel path.
- No frontend unit test framework exists for automated scroll assertions; verification is live desktop evidence plus production build.

**Conclusion:** the AI Settings redirect and the Job Sources permission mismatch are fixed; all implemented sidebar destinations were individually verified in the desktop application; unknown routes now show a 404 page; the sidebar now scrolls natively and independently while the header and footer stay fixed. Priority 3 was not started.
