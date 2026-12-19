# ApplyMate First-Run Guide

From a fresh checkout to the first administrator account. All commands run
from the canonical `backend/` directory unless noted otherwise.

## Prerequisites

- PHP 8.4 (packaged runtime under `runtime/php/`, or a system PHP ≥ 8.2)
  with the extensions in `backend/.env.example` / `config` requirements.
- Composer dependencies installed: `composer install` (in `backend/`).
- A reachable MariaDB/MySQL database named in `backend/.env`
  (`DB_*` keys). For the packaged desktop runtime the Runtime Manager
  provisions this automatically; this guide is for manual/server installs.
- `backend/.env` copied from `backend/.env.example` with real values and
  `php artisan key:generate` executed.

## 1. Migrate

```bash
php artisan migrate
```

The RBAC data migration (`2026_12_04_100001_seed_rbac_defaults`) seeds the
default roles (`super-admin`, `admin`, `moderator`, `user`) and every
permission in `config/rbac.php` on a fresh database.

## 2. (Re)apply RBAC defaults — optional, idempotent

```bash
php artisan db:seed
```

`DatabaseSeeder` always runs `RolesAndPermissionsSeeder`, which is
idempotent: permissions/roles are created-if-missing and role grants are
synced to `config/rbac.php`. Re-running it is safe and will not duplicate
rows or fail on unique constraints. Manual permission grants made in the
admin UI that are not in `config/rbac.php` are removed by a re-seed — treat
`config/rbac.php` as the source of truth.

The demo user `test@example.com` is created **only** when
`APP_ENV` is `local` or `testing` — never in production.

## 3. Create the first administrator

Interactive (prompts for name, email, password + confirmation; the password
is never echoed and nothing is hardcoded):

```bash
php artisan applymate:create-admin
```

Non-interactive with options (password still only via option or env —
prefer env so it does not land in shell history):

```bash
APPLYMATE_ADMIN_PASSWORD='…' php artisan applymate:create-admin \
    --name='…' --email='…'
# or:
php artisan applymate:create-admin --name='…' --email='…' --password='…'
```

- The command creates exactly one **new** user; it never modifies existing
  accounts and refuses an already-registered email.
- By default the new user gets the `admin` role (plus the legacy
  `is_admin` flag). Add `--super-admin` only for the break-glass account:
  it bypasses every permission check.
- The legacy command name `app:create-admin-user` remains as an alias.

## 4. Verify

1. Start the backend (`php artisan serve` or your process manager).
2. Open the SPA and sign in with the new admin credentials.
3. Confirm Admin Dashboard / User Management are visible and that
   `GET /api/v1/auth/me` reports the expected `role_names`.

## Notes

- **Rate limits** are env-configurable (`API_RATE_LIMIT_PER_MINUTE`,
  `API_IMPORT_RATE_LIMIT_PER_MINUTE`, `API_AI_RATE_LIMIT_PER_MINUTE`); see
  `backend/config/rate_limits.php`.
- Regular self-registration (`POST /api/v1/auth/register`) creates standard
  users only — it never grants admin roles.

## Packaged Windows desktop install (per-PC local database)

The installer builds a per-user desktop install under
`%LOCALAPPDATA%\Programs\ApplyMate` with its own local database under
`%APPDATA%\ApplyMate`. Registration in the desktop UI creates a standard
`user` only, and there is no UI flow to create the first Super Admin. On each
PC, while ApplyMate is running, create the first Super Admin from a normal
PowerShell window as the same Windows user (no Windows administrator/UAC
rights required):

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\create-super-admin.ps1
```

The `create-super-admin` tools are also available at:

- `F:\ApplyMate-backup\2026-12-18\tools\create-super-admin\create-super-admin.cmd`
- `F:\ApplyMate-backup\2026-12-18\tools\create-super-admin\create-super-admin.ps1`

The script reads the local runtime port and the DPAPI-protected `APP_KEY`,
then invokes the shipped `applymate:create-admin --super-admin` command. The
password is prompted hidden and is not placed in command-line arguments or
written to disk. Use `-Check` to verify the runtime and command wiring without
creating an account. This creates one new account only and does not modify
existing users. Each PC has its own local database and encrypted settings, so
accounts and API connections must be created on the PC where they are used.
