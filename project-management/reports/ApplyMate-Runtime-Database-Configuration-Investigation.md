# ApplyMate — Runtime Database Configuration Failure Investigation

## Verdict

**BLOCKED.**

The investigation completed successfully and identified the exact failure point, but the ApplyMate runtime remains blocked. Laravel is fail-closed because its expected Runtime Manager provisioning artifacts and helper endpoint are absent in this local XAMPP environment.

No fix was implemented. No database, `.env`, protected secret, certificate, R16, R11, or R8 resource was accessed.

## 1. Exact error origin

### Originating class and method

`App\Providers\RuntimeDatabaseConfigServiceProvider::register()`

File:

`backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php`

Relevant lines:

- `:23-32` — resolves or binds `RuntimeConfigClient`.
- `:34-40` — fails closed with `app_config_cache_present` if `bootstrap/cache/config.php` exists.
- `:42-45` — calls `$client->fetch()`.
- `:46-52` — catches any `RuntimeException` from the client and rethrows `runtime_database_config_unavailable` unless the explicit local fallback is enabled.
- `:54-65` — on success, overwrites Laravel's MySQL connection settings from the runtime payload.
- `:67-71` — on success, optionally configures the browser worker URL/token.

The reported HTTP error is produced at:

```php
throw new RuntimeException('runtime_database_config_unavailable');
```

`backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php:51`

The underlying client exception is deliberately not propagated, so the HTTP log shows only the fixed identifier. This is intentional: diagnostics contain no secret values.

### Every condition that triggers the reported exception

The provider converts any `RuntimeException` from `RuntimeConfigClient::fetch()` into `runtime_database_config_unavailable` when `runtime.local_fallback` is not enabled.

Client-side failure conditions are in `backend/app/Services/RuntimeConfigClient.php`:

| Condition | Underlying exception | Source |
|---|---|---|
| No `APPLYMATE_STATE_DIR`, no `backend/app/bootstrap/runtime-state-path.php`, and no `APPDATA` | `RUNTIME_CONFIG_UNAVAILABLE` | `:120-143` |
| `install.id` missing from resolved state dir | `RUNTIME_CONFIG_INSTALL_MISMATCH` | `:145-150` |
| `install.id` malformed | `RUNTIME_CONFIG_INSTALL_MISMATCH` | `:151-157` |
| Named pipe cannot be opened | `RUNTIME_CONFIG_UNAVAILABLE` | `:31-36` |
| Challenge frame missing, short, long, or unreadable | `RUNTIME_CONFIG_INVALID` / `RUNTIME_CONFIG_UNAVAILABLE` | `:40-44`, `:173-195` |
| Challenge value is not a 32-character lowercase hex string | `CHALLENGE_INVALID` | `:41-44` |
| Request frame cannot be written completely | `RUNTIME_CONFIG_UNAVAILABLE` | `:159-170` |
| Helper response code is not `OK` | `RUNTIME_CONFIG_UNAVAILABLE` | `:59-62`, `:198-207` |
| Response payload is not valid JSON object/array | `RUNTIME_CONFIG_INVALID` | `:63-66` |
| Connection is not `mysql` | `RUNTIME_CONFIG_INVALID` | `:78-90` |
| Host is not `127.0.0.1` | `RUNTIME_CONFIG_INVALID` | `:85-90` |
| Port is not an integer in `3307..3317` | `RUNTIME_CONFIG_INVALID` | `:23-24`, `:85-90` |
| Database name is not a simple identifier | `RUNTIME_CONFIG_INVALID` | `:87-90` |
| Username or password is missing/empty/not a string | `RUNTIME_CONFIG_INVALID` | `:88-90` |
| Worker URL/token is partially present, non-loopback, out of approved port range, or a placeholder | `RUNTIME_CONFIG_INVALID` | `:93-103` |

Helper-side conditions that cause the helper response code not to be `OK` are in `runtime-manager/src/server.rs`:

| Condition | Helper error | Source |
|---|---|---|
| Install identity unavailable from state dir | `RUNTIME_CONFIG_UNAVAILABLE` | `:475-481` |
| Isolated MariaDB identity unavailable | `RUNTIME_CONFIG_UNAVAILABLE` | `:482-490` |
| Identity port outside approved range | `RUNTIME_CONFIG_UNAVAILABLE` | `:491-493` |
| DPAPI-protected application DB password unavailable/empty | `RUNTIME_CONFIG_UNAVAILABLE` | `:494-503` |
| Caller authorization fails | authorization error code | `:524-533` |
| Challenge generation/delivery fails | `APP_KEY_UNAVAILABLE` / `REQUEST_TIMEOUT` | `:535-542` |
| Unsupported command, bad zero-token marker, bad challenge, or replay detection | protocol error code | `:554-580` |

A separate fail-closed condition exists before the fetch: presence of `backend/bootstrap/cache/config.php` throws `app_config_cache_present` at `RuntimeDatabaseConfigServiceProvider.php:37-40`. That is not the reported error.

### Why the local escape hatch did not apply

`backend/config/runtime.php:4-8` defines `runtime.local_fallback` from `APPLYMATE_ALLOW_LOCAL_DATABASE_FALLBACK`, defaulting to `false`.

`RuntimeDatabaseConfigServiceProvider.php:46-49` returns successfully without runtime config only when both `app.env === 'local'` and `runtime.local_fallback` is truthy. Because the HTTP response still contains `runtime_database_config_unavailable`, the effective Apache/PHP runtime did not have that fallback active.

## 2. Expected configuration source

### Laravel side

Laravel does **not** obtain the production database configuration from plain `.env` values in this path.

- `backend/config/database.php:19` defaults `database.default` to `sqlite`.
- `backend/config/database.php:47-55` defines the generic MySQL connection defaults, including port `3306`.
- `RuntimeDatabaseConfigServiceProvider.php:54-65` overrides the MySQL connection at provider-registration time with runtime-delivered values.

The provider is registered early:

- `backend/bootstrap/providers.php:3-6` lists `RuntimeDatabaseConfigServiceProvider` first, before `RuntimeAppKeyServiceProvider` and `AppServiceProvider`.

The companion APP_KEY provider uses the same architecture:

- `backend/app/Providers/RuntimeAppKeyServiceProvider.php:25-29` binds `PipeRuntimeAppKeyClient`.
- `:31-37` permits a checked-in local `.env` APP_KEY only under the same explicit fallback flag.
- `:39-42` also fails closed when a config cache exists.
- `:44-52` fetches current and previous APP_KEY values through the protected pipe.

### Runtime Manager side

The approved source is a SID-validated, challenge-authenticated local named pipe:

`\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>`

Client construction:

- `backend/app/Services/RuntimeConfigClient.php:31` builds the pipe name from the install ID.
- `:46-57` sends an `APPLYRM2` request with zero-token marker, challenge response, `C:runtime_config`, nonce, and options.
- `:67-68` validates and returns the payload.

Helper dispatch:

- `runtime-manager/src/server.rs:524-533` authorizes the calling process identity.
- `:535-565` issues the challenge, parses the request, enforces the zero-token marker and challenge match.
- `:567-580` performs replay protection.
- `:582-586` routes `runtime_config` to `runtime_config_dispatch`.
- `runtime_config_dispatch` at `:475-521` builds the payload.

The emitted payload is fixed in shape:

- `connection: mysql`
- `host: 127.0.0.1`
- `port: <mariadb-identity.port>`
- `database: applymate`
- `username: applymate_app`
- `password: <DPAPI-protected AppDb secret>`
- `charset: utf8mb4`
- `collation: utf8mb4_unicode_ci`
- optional worker URL/token from the helper's current port map

See `runtime-manager/src/server.rs:511-521`.

### State and secret locations

The state directory is non-secret and resolved in this order:

1. `getenv('APPLYMATE_STATE_DIR')` — `RuntimeConfigClient.php:120-125`
2. `backend/app/bootstrap/runtime-state-path.php` — `RuntimeConfigClient.php:127-135`
3. `%APPDATA%\ApplyMate\runtime-state` — `RuntimeConfigClient.php:137-142`

The same resolution rule is used by the APP_KEY client at `backend/app/Services/PipeRuntimeAppKeyClient.php:91-115`.

Required non-secret files in that state directory:

- `install.id` — `runtime-manager/src/state.rs:11-14`, read at `:397-407`
- `mariadb-identity.json` — `runtime-manager/src/mariadb_identity.rs:15-18`, path/load at `:226-236`
- `runtime.json` and `helper.log` are runtime state files — `runtime-manager/src/state.rs:11-14`

Required protected secret:

- `secrets/app_db.v1.bin` — directory derived at `runtime-manager/src/runtime_secrets.rs:51-55`; file name at `runtime-manager/src/protected_secret.rs:120-130`

Provisioning creates a current-user-only state directory and writes `install.id` before the control-token guard:

- `runtime-manager/src/state.rs:268-337`

### Expected relationship

The intended runtime relationship is:

1. **Runtime Manager** is installed as a packaged payload under an approved install root. Default policy root is `C:\Program Files\ApplyMate` (`runtime-manager/src/install_layout.rs:20-51`), with required runtime directories and executables listed at `:53-67`.
2. **First-run/provisioning** creates the user-specific `%APPDATA%\ApplyMate\runtime-state`, protected DPAPI secrets, and the non-secret MariaDB identity. Provisioning commands are documented in `runtime-manager/src/main.rs:69-96`.
3. **MariaDB** is an isolated instance on an allocated loopback port in `3307..3317`, never port 3306. The client enforces this at `RuntimeConfigClient.php:23-24` and `:85-90`; the helper reads the allocated port from `mariadb-identity.json` at `server.rs:482-493`.
4. **Laravel Backend** boots under Apache/PHP, resolves the same state directory, reads `install.id`, opens the helper pipe, passes the SID challenge, and receives DB settings plus the protected password in memory only.
5. **Browser worker** and runtime-control credentials are provisioned in the same protected store; preflight treats them as Laravel prerequisites at `runtime-manager/src/runtime_preflight.rs:352-435`.

## 3. Expected vs actual filesystem state

All checks below were metadata-only. No protected content was opened.

| Path | Expected role | Actual state |
|---|---|---|
| `C:\Program Files\ApplyMate` | Default packaged install root | **Absent** |
| `C:\Users\Admin\AppData\Roaming\ApplyMate` | Default user-data root | **Absent** |
| `C:\Users\Admin\AppData\Roaming\ApplyMate\runtime-state` | Default runtime state dir | **Absent** |
| `...\runtime-state\install.id` | Non-secret install identity required before pipe construction | **Absent** because parent dir is absent |
| `...\runtime-state\mariadb-identity.json` | Non-secret isolated MariaDB identity and port | **Absent** because parent dir is absent |
| `...\runtime-state\secrets\app_db.v1.bin` | DPAPI-protected application DB password | **Absent** because parent dir is absent |
| `backend\app\bootstrap\runtime-state-path.php` | Optional non-secret path override used by isolated test payload | **Absent** |
| `backend\bootstrap\cache\config.php` | Must be absent for runtime-delivered config | **Absent** — correct |
| `\\.\pipe\*ApplyMate*` | Runtime Manager helper endpoint | **No ApplyMate named pipes found** |

Current shell check:

```text
APPLYMATE_STATE_DIR=
APPDATA=C:\Users\Admin\AppData\Roaming
```

The Apache process environment could not be read directly, so an Apache-only `APPLYMATE_STATE_DIR` override cannot be completely excluded. However:

- no override path file exists,
- no override is visible in the current user session,
- the default state directory is absent,
- no ApplyMate helper pipe exists at all.

Therefore the helper channel would fail even if an override pointed elsewhere.

### Immediate missing prerequisite

The exact immediate failure in the default resolution path is:

`C:\Users\Admin\AppData\Roaming\ApplyMate\runtime-state\install.id`

`RuntimeConfigClient::installId()` checks this file before attempting to open the named pipe (`RuntimeConfigClient.php:145-157`). Because the parent state directory is absent, `fetch()` throws `RUNTIME_CONFIG_INSTALL_MISMATCH`, which the provider converts to `runtime_database_config_unavailable`.

More broadly, the missing prerequisite is: **Runtime Manager packaged installation and user-specific first-run provisioning were never performed for this local XAMPP run.**

## 4. Apache execution-context findings

### Process identity

Current Apache processes:

| PID | Parent PID | Name | Owner | ExecutablePath |
|---:|---:|---|---|---|
| `6872` | `11056` | `httpd.exe` | `OFFICE-DESKTOP\Admin` | blank via CIM |
| `19216` | `6872` | `httpd.exe` | `OFFICE-DESKTOP\Admin` | blank via CIM |

Listeners on ports 80 and 443 are owned by PID `6872`.

The blank `ExecutablePath` is a permission limitation when reading full paths from an elevated process. The process owner was readable.

### PHP module context

`httpd.exe -M` reports:

```text
php_module (shared)
```

Apache PHP configuration:

- `C:\xampp\apache\conf\extra\httpd-xampp.conf:17-20` loads `php8ts.dll` and `php8apache2_4.dll`.
- `:22-24` maps `.php` to `application/x-httpd-php`.
- `:40-42` sets `PHPINIDir "C:/xampp/php"`.

ApplyMate vhost:

- `C:\xampp\apache\conf\extra\httpd-vhosts.conf:55-63` maps `applymate.local` to `C:/xampp/htdocs/Laravel/ApplyMate/backend/public`.

### Access assessment

- Apache runs as the same Windows account (`OFFICE-DESKTOP\Admin`) whose `APPDATA` is `C:\Users\Admin\AppData\Roaming`.
- No access-denied evidence was found for the relevant project path.
- The required `%APPDATA%\ApplyMate` tree does not exist, so access is moot: there is no `install.id`, identity record, or protected secret for Apache to read.
- No named pipe is present for the SID-validated helper channel.
- No permission or ownership change was made.

## 5. Problem classification

This is primarily a **provisioning and integration** problem, not a pure PHP configuration bug and not a permission problem.

- **Provisioning:** the packaged install root, user-data state directory, install identity, MariaDB identity, and protected AppDb credential are absent.
- **Integration:** the Apache-only VirtualHost work made Laravel reachable but did not start or provision the Runtime Manager helper that Laravel requires during provider registration.
- **Configuration:** `local_fallback` is correctly disabled in the effective runtime; enabling it would be a development escape hatch, not the approved packaged-runtime architecture.
- **Permission:** no evidence of ACL denial was found; the required paths do not exist.
- **Database connectivity:** not evaluated and not implicated at this stage. No database connection was attempted.

## 6. Relevant tests and what they prove

Existing source tests confirm the intended fail-closed behavior:

- `backend/tests/Unit/RuntimeDatabaseConfigTest.php:73-85` — provider populates MySQL config from a trusted client payload.
- `:87-94` — protected delivery failure throws `runtime_database_config_unavailable`.
- `:96-104` — `local_fallback=false` does not override the failure.
- `:106-117` — config cache presence throws `app_config_cache_present` before fetch.
- `:130-155` — malformed and incomplete pipe frames fail closed.
- `:158-190` — concurrent provider bootstrap succeeds only with mocked runtime clients.
- `:193-202` — diagnostics never contain the DB password or username.
- `backend/tests/Fixtures/RuntimeConcurrentBootstrap.php:28-43,56-66` — fixture asserts MySQL port `3308` and both runtime providers initialize.

Helper-side readiness/prerequisite checks are defined at:

- `runtime-manager/src/runtime_preflight.rs:352-435`
- `runtime-manager/src/first_run.rs:380-484`
- `runtime-manager/src/main.rs:69-96`

The hard-coded isolated first-run CLI route (`runtime-manager/src/first_run_cli.rs:18-19`, `:238-282`) is not a general local-install provisioning flow and was not used.

## 7. Smallest safe implementation plan

No fix was applied. The smallest safe plan, requiring owner approval before execution, is:

1. **Provision the approved runtime state in the correct user profile.**
   - Create/populate `%APPDATA%\ApplyMate\runtime-state` through approved Runtime Manager provisioning, preserving an existing `install.id` if one later appears.
   - Required non-secret files: `install.id`, `mariadb-identity.json`, `runtime.json`.
   - Required protected secrets: at minimum `app_db.v1.bin`, plus APP_KEY and runtime-control records needed by the companion providers.

2. **Install or explicitly point to the packaged payload.**
   - Either use the approved `C:\Program Files\ApplyMate` install layout, or pass consistent non-secret overrides to the helper and Laravel.
   - Do not substitute XAMPP MySQL/port 3306 for the isolated MariaDB instance.

3. **Start the Runtime Manager helper under the same Windows user.**
   - The helper must serve `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` so SID authorization and challenge validation succeed for Apache's process identity.
   - Do not weaken authorization or use a bearer token/argv secret.

4. **Make Laravel resolve the same state directory.**
   - Either rely on `%APPDATA%\ApplyMate\runtime-state`, or use one explicit non-secret override/path file consistently.
   - Keep `backend/bootstrap/cache/config.php` absent.
   - Keep `APPLYMATE_ALLOW_LOCAL_DATABASE_FALLBACK` disabled unless the owner explicitly authorizes a temporary non-packaged development mode.

5. **Only then restart/reload Apache if a PHP-visible environment change requires it.**
   - No Apache restart is needed for the provisioning artifacts themselves.
   - Any vhost/environment change must preserve the existing `startup.local` and `localhost` behavior.

6. **Do not run migrations, seeders, or database writes as part of this fix unless separately authorized.**

## 8. Tests required after the fix

Run these after approval and implementation:

1. **Source-level, no database writes**
   - `RuntimeDatabaseConfigTest`
   - Runtime APP_KEY tests
   - Runtime Manager state/provisioning/server unit tests covering `runtime_config_dispatch`

2. **Runtime Manager read-only checks**
   - `provision-status` for the exact state directory.
   - Unified runtime preflight report; Laravel MariaDB prerequisites must be `Ready`, not guessed.
   - Confirm `laravel.config_cache_absent` is `Ready`.

3. **Filesystem metadata checks**
   - `install.id`, `mariadb-identity.json`, and protected secret files exist with the expected current-user ACLs.
   - No protected content is printed.
   - Packaged install root or explicit override paths resolve consistently.

4. **Named-pipe metadata check**
   - The expected `ApplyMate.RuntimeManager.AppKey.<install_id>` pipe is present while the helper is running.
   - Do not log or display the install ID if policy treats it as sensitive in the deployed context.

5. **Apache validation**
   - `httpd.exe -t` → `Syntax OK`.
   - `httpd.exe -S` still shows `applymate.local`, unchanged `startup.local`, and `localhost` as the startup alias.

6. **HTTP acceptance**
   - `http://applymate.local/` → expected Vue shell, HTTP 200.
   - `http://applymate.local/up` → HTTP 200.
   - `http://applymate.local/api/v1/health` → `success: true`, `app: ApplyMate`, `version: 1.0.0`, `status: healthy` per `HealthController.php:23-31`.
   - `http://startup.local/` → preserved behavior once DNS/hosts is separately resolved.
   - `http://localhost/` → preserved startup-project behavior; its pre-existing DB credential failure is outside this fix.

7. **Log verification**
   - No new `runtime_database_config_unavailable` in `backend/storage/logs/laravel.log`.
   - No Apache 500 response for ApplyMate routes.

## 9. Safety confirmation

Confirmed for this investigation:

- Read-only investigation only.
- No source/configuration edits were made except creation of this report.
- No Apache restart, PHP config change, DLL change, or permission/ownership change.
- No database connection, port-3306 access, database process control, migration, seeder, or database file write.
- No `.env`, `control.token`, credential, private key, certificate, or protected runtime content was read.
- No R16, R11, or R8 resource was accessed.
- No cleanup or deletion was performed.
- All existing backups remain preserved.
- Fixed project root unchanged.

## 10. Final verdict

**BLOCKED** — the exact cause is confirmed: Apache-reachable Laravel cannot obtain runtime database configuration because the Runtime Manager state directory, install identity, isolated MariaDB identity, protected AppDb secret, and helper named pipe are not provisioned/present. The next milestone must not be treated as accepted until this prerequisite is provisioned through the approved path and ApplyMate HTTP acceptance passes.
