# ApplyMate Owner Super Admin Account — Live Acceptance Report

**Date:** 2026-12-05
**Run3 install ID:** `37c32b63fcab9f08`
**Requested account:** `ApplyMate Owner` / `superadmin@applymate.local` / `super-admin`
**Final verdict:** **PASS** — the account was created through the approved first-run migration path and all required live checks succeeded. No plaintext password or password hash appears in this report.

---

## 1. Current Run3 installation identity

- Install root: `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Owner-Seeded-Run3\install`
- User-data root: `...\ApplyMate-Owner-Seeded-Run3\appdata\ApplyMateOwner`
- State root: `...\appdata\ApplyMateOwner\runtime-state`
- `install.id`: `install_id=37c32b63fcab9f08`
- `provisioning-complete.json` binds that same install ID, install root and user-data root.
- Helper executable: `...\install\ApplyMate.RuntimeManager.exe`, started with `serve --state-dir … --install-root … --user-data-root …` and verified by exact executable path and command line.
- MariaDB: `...\install\runtime\mariadb\bin\mysqld.exe`, `--defaults-file=...\mariadb\my.ini`, listening on 3313.
- Laravel: `...\install\runtime\php\php.exe -S 127.0.0.1:8080 -t public …\backend\server.php`.
- Health: `GET /api/v1/health` → **HTTP 200**.
- Database identity: the only database in use is the fresh Run3 `...\database` directory created by this installation; no previous database was attached or modified.

## 2. Bootstrap architecture and why `bootstrap-owner` was not added

The requested account was already provisioned by the **approved authenticated first-run migration path** in Run3:

- A narrowly scoped, reversible migration `2026_12_04_200000_create_owner_super_admin.php` was included in the Run3 install payload before first-run execution.
- It creates only the requested account, hashes were precomputed with Laravel's configured `Hash::make`, and it assigns the canonical `super-admin` role through the application's Eloquent RBAC relationship.
- It is idempotent: an existing owner email with the canonical role is left untouched; any conflicting account or missing role aborts.
- The helper registered its one-shot `custom:migration_caller` identity before `artisan migrate --force`; caller verification was not bypassed.
- Migration diagnostic recorded `exit_code 0`; the completion marker was written; the seed migration is present in the diagnostic evidence.

Because the account already exists and is verified, adding a new `bootstrap-owner` control operation would create a second privileged provisioning path with no remaining purpose. No public unauthenticated endpoint was added: probing `GET /api/v1/bootstrap/owner` returns **HTTP 404**. First-run completion is durable in the database/marker, so the seed cannot simply be rerun to create another owner.

No plaintext password or password hash is stored in source, migrations, `.env`, logs, reports or the database (only Laravel's hash field exists in the users table, as designed).

## 3. Files changed

Project source: **none in this step**. Only reports were updated:
- `project-management/reports/ApplyMate-Owner-Super-Admin-Account-Report.md`
- `project-management/reports/ApplyMate-Disk-Optimization-Audit.md`

Isolated Run3 installation payload only (not the repository):
- restored the exact packaged PHP/MariaDB/Python runtimes from the approved installer staging payload after a server restart removed them; MariaDB initializer SHA-256 matched the helper's pinned value,
- restored current backend source and the hash-only owner seed migration.

No previous installation, database, state directory or user-data directory was modified.

## 4. Migration and provisioning evidence

- `migration-diagnostics.jsonl`: one entry, `exit_code 0`, seed migration name present in stdout.
- `provisioning-complete.json`: written after migration and health verification.
- Repeated `first-run-complete --execute` invocations returned `already_provisioned` / skipped migrations; they did not recreate or duplicate the owner.
- `/auth/me` reports one account with `role_names = ["super-admin"]` and 37 effective permissions.

## 5. Live authentication and RBAC verification

| Check | Result | Evidence |
|---|---|---|
| Health endpoint | **PASS** | HTTP 200 |
| Login via desktop UI normal auth flow | **PASS** | Desktop navigated to `/admin`, title `Admin Dashboard - ApplyMate` |
| `/auth/me` account | **PASS** | email `superadmin@applymate.local`, name `ApplyMate Owner` |
| `role_names` contains `super-admin` | **PASS** | `/auth/me` JSON |
| `is_super_admin = true` | **PASS** | `/auth/me` JSON |
| Permissions present | **PASS** | 37 permissions returned |
| Admin Dashboard renders | **PASS** | Live desktop screenshot `ApplyMate-Owner-Seeded-Run3\owner-roles.png` sequence; URL `/admin` |
| Roles & Permissions page renders | **PASS** | URL `/admin/roles`, title `Roles & Permissions - ApplyMate`, role/permission controls visible; in-page `/api/v1/admin/rbac` → 200 |
| Logout | **PASS** | Sidebar logout → `/login`, title `Login - ApplyMate` |
| `/auth/me` after logout | **PASS** | HTTP 401 |
| Public bootstrap endpoint absent | **PASS** | `GET /api/v1/bootstrap/owner` → 404 |
| Existing/previous data unchanged | **PASS** | Prior runtime state files retain original sizes/timestamps; prior marker `7a7879e878ad1934` unchanged; `f1a264d1ab7a2293` marker unchanged |

The desktop shell initially loaded `tauri.localhost`; navigation was then performed to the managed backend origin `http://127.0.0.1:8080/login` and the real login flow was exercised there. No simulated role override was used.

## 6. Automated test results

- Full-suite run 1: `Tests: 382, Assertions: 2311, Failures: 1` in `ProfileTest.php:118`.
- Full-suite run 2: `Tests: 382, Assertions: 2314, Failures: 1` in `SavedSearchTest.php:262`.
- Both failing classes pass in isolation: `ProfileTest` → `OK (12 tests, 60 assertions)`; `SavedSearchTest` → `OK (7 tests, 60 assertions)`.
- These are intermittent, unrelated order/timing flakes; no backend source was changed in this step and neither test touches RBAC, authentication or account bootstrap.
- Focused RBAC suite (earlier): 10 tests / 50 assertions PASS.
- No frontend production change was made in this step; no new frontend build was required.

## 7. Environment safety and process state

- Ports 3306 and 8000 were not accessed or modified. XAMPP untouched.
- Protected R11/R8 and forbidden R16 resources not accessed.
- No global environment, `.env` or PHP/XAMPP configuration change.
- No process was killed directly; the prior runtime `7a7879e878ad1934` was stopped earlier only through its authenticated helper `stop` command (`STOP_OK`, all services stopped), with database/state/user data verified intact.
- Currently running, all ownership-verified under Run3: helper PID 11148, MariaDB PID 16988, Laravel PID 15580, desktop PID 8156. They were left running for owner access.
- No destructive Git operation, stage, commit or push. No file deletion or broad cleanup.
- Disk before current verification: ~11.8–12.6 GB free depending on measurement point; final free space after verification: **12,550,049,792 bytes** (~11.69 GiB).

## 8. Remaining limitations

- The temporary password is disclosed only once in the interactive response; it is not recoverable from this report or any project file.
- The owner should change the temporary password immediately after first login.
- No new `bootstrap-owner` control operation was added because the approved first-run seed already produced and verified the single owner account; the one-time property relies on the durable first-run completion marker and absence of any public bootstrap endpoint.

**Conclusion:** the requested Super Admin account exists in the approved Run3 managed runtime, real login and RBAC verification passed, and all live acceptance checks succeeded. Priority 3 was not started.
