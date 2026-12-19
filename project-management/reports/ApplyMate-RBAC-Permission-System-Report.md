# ApplyMate — RBAC & Permission System Report

**Date:** 2026-12-04
**Scope:** Database-backed RBAC and permission enforcement only. No Priority 3 work, no unrelated refactoring, no production account changes.
**Final verdict:** **PASS** — all required implementation and security acceptance tests, including live HTTP and desktop verification with a real disposable Super Admin account in a fresh isolated runtime, pass. The managed runtime on port 8080 was intentionally left unchanged (see §11–§14).

---

## 1. Existing RBAC architecture found

- No roles or permissions tables, models, policies, or permission middleware existed.
- Authorization was a single boolean `users.is_admin` plus `EnsureUserIsAdmin` middleware and frontend `is_admin` checks.
- `AiSetting` held encrypted provider credentials; unrelated to authorization.
- Existing user-owned controllers already checked record ownership in several services; those checks were preserved.

---

## 2. Database schema and migrations

New reversible migrations:

- `2026_12_04_100000_create_rbac_tables.php` — `roles` (name unique, display_name, is_super_admin), `permissions` (name unique, description), `role_permission` and `role_user` pivot tables with foreign keys.
- `2026_12_04_100001_seed_rbac_defaults.php` — seeds the canonical permission catalogue and role grants from `config/rbac.php`; grants the base `user` role to pre-existing accounts; fully reversible.
- `2026_12_04_100002_add_suspended_at_to_users.php` — nullable suspension timestamp for user management.

No database was reset, truncated, or migrated against a protected target. Migrations were exercised only by `RefreshDatabase` in the isolated test suite. The live isolated runtime DB was **not** migrated because the CLI is not an approved runtime caller; this is recorded as a limitation.

New models: `Role`, `Permission`; `User` gained `roles()`, effective `permissions()`, `roleNames()`, `permissionNames()`, `hasRole()`, `isSuperAdmin()`, `hasPermission()`, and serialized `role_names` / `permission_names` / `is_super_admin` for the SPA.

---

## 3. Role–permission matrix

Defined in `backend/config/rbac.php` (single source of truth, no duplicate definitions):

| Role | Grants |
|---|---|
| `super-admin` | All permissions implicitly (`is_super_admin` flag) |
| `admin` | Dashboard admin, user view/create/update/suspend/restore, AI settings view/update/providers/usage, job-source view/create/update, backup view/create, system health, system updates |
| `moderator` | User dashboard, users view/update, jobs view/save, own applications/resume/profile |
| `user` | User dashboard and own workspace only (jobs, applications, resume, cover letters, profile) |

Explicitly **not** granted to `admin`: role/permission management, user delete/restore of super-admin, job-source delete, backup restore. Least privilege is enforced by explicit grants; role names never imply permissions.

---

## 4. Backend middleware, policies and controllers

- New `EnsurePermission` middleware, aliased as `permission:<name>` in `bootstrap/app.php`; deny-by-default 403 for unauthenticated or ungranted users.
- `EnsureUserIsAdmin` updated to recognise explicit admin roles while retaining pre-RBAC `is_admin` accounts.
- New `UserPolicy` registered in `AppServiceProvider`: view/update/delete/suspend/restore and Super-Admin-only role assignment; self-delete and self-suspend are denied.
- New `RbacController` (`/api/v1/admin/rbac`): role/permission listing, role permission updates, role assignment. All privileged mutations require Super Admin; the Super Admin role itself is read-only and cannot be assigned; self role changes are denied.
- New `UserManagementController` (`/api/v1/admin/users`): list/update/suspend/restore/delete, policy-checked; privileged fields (`is_admin`, roles) are never accepted.
- Existing routes converted from generic `admin` gate to granular permissions:
  - AI: `ai.settings.view`, `ai.usage.view`, `ai.settings.update`, `ai.providers.manage`.
  - Job sources: `job-sources.view` plus create/update/delete on mutations.
  - Backups: `backups.view`, `backups.create`, `backups.restore`.
  - Updates: `system.updates.manage`.
- `AuthController` login and `/auth/me` now return authoritative `role_names`, `permission_names` and `is_super_admin` from the backend user model.

---

## 5. Frontend permission integration

- `types/auth.ts`: `User` extended with authoritative role/permission arrays.
- `stores/auth.ts`: computed `isSuperAdmin`, `isAdmin`, and `hasPermission(name)`. No localStorage or frontend role override.
- `router/index.ts`: admin routes carry `requiresPermission`; guard returns a dedicated 403 page instead of silently rewriting to Dashboard. Unknown routes still render 404.
- `SidebarNav.vue`: each admin link declares a permission and is filtered by `auth.hasPermission`.
- `pages/auth/Login.vue`: role-based destination via `hasPermission('dashboard.admin.view')`; valid explicit redirects preserved only when authorized.
- New pages: `Forbidden.vue` (403) and `AdminRoles.vue` (role/permission management with backend authorization, confirmation dialogs, protected Super Admin row read-only to others).
- `AdminDashboard.vue` gained a “Role & permission management” card gated by `roles.view`.

---

## 6. Security test results

New suite `backend/tests/Feature/Rbac/RbacTest.php` — **10 tests / 50 assertions, all PASS**:

| Test | Result |
|---|---|
| Default roles and permissions seeded; user has no role-management permission | PASS |
| `/auth/me` returns authoritative roles/permissions | PASS |
| Regular user cannot access admin APIs (`admin/users`, `admin/rbac`, AI usage, backups, job sources) | PASS (403) |
| Admin accesses granted operations, denied ungranted ones | PASS |
| Moderator accesses only granted operations | PASS |
| User cannot assign roles or modify another user | PASS |
| Admin cannot grant Super Admin role (even with `roles.assign`) | PASS |
| Nobody can change their own role | PASS |
| Super Admin can manage role permissions and assign roles | PASS |
| Permission revocation takes effect on subsequent requests | PASS |

Full backend suite: **382 tests / 2315 assertions PASS**. Frontend production build: **PASS** (5.38s).

---

## 7. Admin, user and navigation behaviour

| Check | Result | Evidence |
|---|---|---|
| Single shared login page | PASS | One Login.vue + Sanctum; no second auth system |
| Regular user login → User Dashboard | PASS | Live desktop: `/`, `Dashboard - ApplyMate` |
| User admin navigation hidden | PASS | Simulated user permissions → admin href list `[]` |
| User direct `/admin` | PASS — rejected | Simulated user permissions → `/forbidden`, `Access Denied - ApplyMate` |
| User Admin API → 403 | PASS | Backend RBAC test suite |
| Admin login → Admin Dashboard | PARTIAL | Simulated admin permissions only; no real admin account |
| Admin permitted operations | PASS (automated) | RBAC test suite |
| Admin ungranted operations denied | PASS (automated) | RBAC test suite |
| Moderator limited operations | PASS (automated) | RBAC test suite |
| User cannot change own role | PASS (automated) | RBAC test suite |
| User cannot modify another user | PASS (automated) | RBAC test suite + existing ownership tests |
| Admin cannot grant Super Admin | PASS (automated) | RBAC test suite |
| Super Admin role management | PASS (automated) | RBAC test suite |
| Permission revocation effective | PASS (automated) | RBAC test suite |
| Unknown route | PASS | 404 page (earlier audit) |
| Logout/session | PASS | Priority 1 evidence preserved; auth flow unchanged |

Simulated super-admin permissions showed all admin links (`/admin`, `/admin/roles`, `/ai-settings`, `/job-sources`, `/backup`, `/updates`) and both `/admin` and `/admin/roles` pages rendered (`tmp/rbac-roles-page.png`). This is UI evidence only; the isolated runtime backend was not running the new RBAC code, so no live admin API call is claimed.

---

## 8. Live-test limitations / blockers

- **No real isolated admin or Super Admin account exists.** The project seeder creates only a non-admin user, and the only disposable acceptance account is a regular user. No account was created, promoted, or modified; no production role was touched.
- The isolated runtime backend (port 8080) was not migrated to the new RBAC schema and is still running the pre-RBAC backend code; CLI migration is blocked by the helper’s caller identity check. Therefore live desktop API enforcement of the new permissions could not be exercised.
- Super Admin role management was verified only through automated backend tests and simulated frontend permissions, not through a real privileged session.
- Owner approval is required before creating a safe isolated Super Admin test account and migrating the isolated runtime database.

No real API key, cookie, token, or personal data was exposed. No live AI request was made.

---

## 9. Environment safety and cleanup

- Ports 3306 (PID 15728) and 8000 (PID 3464) untouched; isolated ports 3313/8080/8100 unchanged.
- No XAMPP interaction, R11/R8/R16 access, `%APPDATA%\ApplyMate` use, `.env` or global environment changes.
- Process cleanup: desktop PID 6580 and CDP role-override helper PID 16532 were ownership-verified and closed/stopped; no unrelated process was terminated. No isolated desktop process remains.
- No destructive Git operation, stage, commit, or push. HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; dirty count 232 (pre-existing uncommitted work preserved). Reports, logs, artifacts and untracked files were preserved.
- Disk checked before build. Final C: free **9,876,025,344 bytes** (~9.20 GiB).

---

## 10. Remaining issues

- Database-backed RBAC needs to be migrated into the isolated runtime before live API verification.
- A real disposable Super Admin account (owner-approved) is required for final live PASS.
- Existing pre-RBAC `is_admin` accounts retain full access until an administrator assigns explicit roles; this compatibility fallback is intentional and documented.
- No role/permission change audit table exists, so the optional audit-log requirement is not implemented.

---

## 11. Runtime migration investigation and evidence

- The managed helper’s approved migration path is `runtime-manager/src/first_run_complete.rs::run_migrations()`: it spawns the installed PHP with `artisan migrate --force`, sets `APPLYMATE_STATE_DIR`, registers the exact child as a one-shot `custom:migration_caller` identity in `migration-caller.id` **before** Laravel boots, then clears the record. The helper includes that identity in APP_KEY/config pipe authorization (`server.rs::app_key_caller_identities`) with the same SID + full process-identity verification. There is no control-pipe `migrate` command and no bypass.
- Manual CLI migration failed because our shell PHP process had no `migration-caller.id` record and its identity did not match any registered Laravel caller (`CALLER_IDENTITY_MISMATCH` / `CALLER_UNAUTHORIZED`). This is the security design working as intended; no caller authentication was bypassed or weakened.
- Approved safe alternative used: a **fresh isolated SQLite acceptance runtime** on loopback port **8143**, following the repository’s established acceptance pattern. Env-only overrides (`APP_ENV=testing`, generated synthetic `APP_KEY`, `DB_CONNECTION=sqlite`, isolated `database.sqlite`, array cache, file sessions, log mailer) were applied through a wrapper script. No `.env`, global environment, XAMPP, port 8000 or port 3306 was touched.
- `php artisan migrate --force` created the new RBAC schema in that fresh DB; all 15 RBAC migrations reported DONE, including `create_rbac_tables`, `seed_rbac_defaults` and `add_suspended_at_to_users`. Health endpoint on 8143 returned HTTP 200.
- The managed runtime on port 8080 was deliberately **not** migrated or restarted; it remains the unchanged Priority 1 environment.

## 12. Isolated Super Admin provisioning evidence

- Five fresh synthetic accounts were created in the isolated DB only: `rbac.super@example.test` (super-admin), `rbac.admin@example.test` (admin), `rbac.moderator@example.test` (moderator), `rbac.user@example.test` and `rbac.other@example.test` (user).
- Roles were assigned through the Eloquent models in a one-off provisioning script using process-local credentials supplied via environment variable. No existing account was modified, no existing user was promoted, no production database was accessed, and no password was written to a file, report, screenshot or command output.
- Login responses confirmed authoritative backend state: super-admin `roles=super-admin`, 37 permissions, `is_super_admin=true`; admin 17 permissions; moderator 8; user 8. No simulated frontend role was used for the acceptance results below.

## 13. Live acceptance results (real isolated runtime)

| Test | Result | Evidence |
|---|---|---|
| Super Admin login | **PASS** | login 200, `/auth/me` 200, 37 permissions |
| Admin Dashboard access | **PASS** | desktop WebView on `http://127.0.0.1:8143/admin`, title `Admin Dashboard - ApplyMate` (`tmp/rbac-live-admin.png`) |
| Role listing / permission listing | **PASS** | `GET /api/v1/admin/rbac` 200, 4 roles, 37 permissions |
| Role permission assignment and revocation | **PASS** | Super Admin `PUT .../roles/{moderator}/permissions` 200; user gained `users.view` (403→200), revocation 200 then 200→403 |
| Admin privilege boundaries | **PASS** | `users.view` 200; `rbac` 403; backup restore 403 |
| Moderator privilege boundaries | **PASS** | `users.view` 200; `rbac` 403; backups 403 |
| Regular User isolation | **PASS** | desktop user login → `/` User Dashboard, admin href list `[]` |
| User cannot access Admin APIs | **PASS** | `admin/users` 403, `ai/usage` 403 |
| User cannot modify another user’s data | **PASS** | `PATCH /admin/users/{other}` 403 |
| User cannot change own role | **PASS** | `POST /admin/rbac/users/{own}/roles` 403 |
| Super Admin protection | **PASS** | assigning `super-admin` 403; self role change 403; admin nav hides `/admin/roles` because `roles.view` is not granted |
| Logout and session behavior | **PASS** | logout 200; subsequent `/auth/me` 401 |
| Permission revocation on subsequent backend request | **PASS** | same session changed 200→403 after revocation |
| Regular user direct `/admin` | **PASS** | UI → `/forbidden`, `Access Denied - ApplyMate` |
| Backend test suite | **PASS** | 382 tests / 2315 assertions |
| Frontend production build | **PASS** | 5.38s, exit 0 |

Evidence scripts and outputs are in the isolated root only: `rbac-env.ps1`, `seed-rbac-users.php`, `rbac-http.ps1`, `acceptance.sqlite`, `rbac-live-admin.png`.

## 14. Safety verification and cleanup

- Ports 3306 (PID 15728) and 8000 (PID 3464) untouched; managed ports 3313/8080/8100 unchanged. Port 8143 was free before use and free after cleanup.
- No XAMPP stop/restart/modification, R11/R8/R16 access, `%APPDATA%\ApplyMate` use, `.env` or global environment change.
- Process cleanup: desktop PID 11968 and isolated wrapper PID 6024 were ownership-verified (exact executable/command line/creation time) and closed/stopped; the child PHP server PID 3240 was verified (`php.exe -S 127.0.0.1:8143` with isolated root in its command line) and stopped. No unrelated process was terminated.
- No destructive Git operation, stage, commit or push. HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; dirty count 232. Reports, logs, artifacts and untracked files were preserved.
- Disk checked before and after work. Final C: free **9,839,337,472 bytes** (~9.16 GiB).

## 15. Remaining limitations

- The managed runtime on port 8080 still runs the pre-RBAC backend schema/code; migrating it requires the helper’s approved first-run path and is outside this task’s safety boundary.
- No production/real account credentials were used; only synthetic isolated accounts.
- Existing pre-RBAC `is_admin` accounts retain full access until explicit roles are assigned (documented compatibility fallback).
- No role/permission change audit table exists, so the optional audit-log requirement is not implemented.

**Conclusion:** secure, database-backed RBAC with deny-by-default backend enforcement, policies, permission-aware navigation and an admin management UI is implemented. Live acceptance with a real disposable Super Admin account in a fresh isolated runtime passed every required check. Priority 3 was not started.
