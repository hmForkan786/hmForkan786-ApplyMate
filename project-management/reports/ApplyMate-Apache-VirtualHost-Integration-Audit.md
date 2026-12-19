# ApplyMate — Dedicated Apache Virtual Host Integration Audit

## Status

**Phase 1 complete. No implementation performed.**

This report contains read-only findings and the exact proposed change list only. No Apache, PHP, hosts-file, Laravel, or project file was modified. Apache was not stopped or restarted. No MySQL resource, protected runtime, token, password, certificate, or `.env` content was accessed.

Project root: `C:\xampp\htdocs\Laravel\ApplyMate`

Target:

- URL: `http://applymate.local`
- DocumentRoot: `C:/xampp/htdocs/Laravel/ApplyMate/backend/public`

## 1. Active Apache configuration

### Active main config

`C:\xampp\apache\conf\httpd.conf`

Relevant active lines:

| Line | Directive |
|---:|---|
| 39 | `ServerRoot "C:/xampp/apache"` |
| 60 | `Listen 80` |
| 163 | `LoadModule rewrite_module modules/mod_rewrite.so` |
| 228 | `ServerName localhost:80` |
| 252 | `DocumentRoot "C:/xampp/htdocs"` |
| 286 | `DirectoryIndex index.php index.pl index.cgi index.asp index.shtml index.html index.htm ...` |
| 521 | `Include conf/extra/httpd-vhosts.conf` |
| 537 | `Include "conf/extra/httpd-xampp.conf"` |
| 545 | `Include conf/extra/httpd-ssl.conf` |

Findings:

- Port 80 is active globally.
- `mod_rewrite` is loaded, so Laravel `.htaccess` rewriting can work once the correct DocumentRoot is used.
- `DirectoryIndex` already includes `index.php`.
- The vhost config file is already included; no global include change is needed.
- No change to `httpd.conf` is proposed.

### Parsed vhost state

Read-only command: `httpd.exe -S`

Output confirms:

```text
*:80     startup.local              C:/xampp/apache/conf/extra/httpd-vhosts.conf:44
*:443    www.example.com            C:/xampp/apache/conf/extra/httpd-ssl.conf:121
ServerRoot: "C:/xampp/apache"
Main DocumentRoot: "C:/xampp/htdocs"
```

Loaded module check confirms:

```text
rewrite_module (shared)
php_module (shared)
```

There is currently **no** `applymate.local` virtual host.

## 2. Loaded VirtualHost configuration files

Active vhost sources:

1. `C:\xampp\apache\conf\extra\httpd-vhosts.conf` — loaded by `httpd.conf:521`
2. `C:\xampp\apache\conf\extra\httpd-ssl.conf` — loaded by `httpd.conf:545`

Copies under `C:\xampp\apache\conf\original\extra\` exist but are not loaded. No change to those original copies is proposed.

## 3. Existing `startup.local` configuration

File: `C:\xampp\apache\conf\extra\httpd-vhosts.conf`

Current active block, lines 44–53:

```apache
<VirtualHost *:80>
    ServerName startup.local
    ServerAlias localhost
    DocumentRoot "C:/xampp/htdocs/Laravel/startup/public"
    <Directory "C:/xampp/htdocs/Laravel/startup/public">
        Options Indexes FollowSymLinks
        AllowOverride All
        Require all granted
    </Directory>
</VirtualHost>
```

This block must be preserved exactly as it is.

Important detail: because it is the first name-based vhost and includes `ServerAlias localhost`, it remains the default vhost for unmatched port-80 requests. Adding `applymate.local` after it will not alter `startup.local` or `localhost`.

No change to lines 44–53 is proposed.

## 4. Apache hosts-file mapping

File: `C:\Windows\System32\drivers\etc\hosts`

Relevant current lines:

| Line | Content | Meaning |
|---:|---|---|
| 19 | `# localhost name resolution is handled within DNS itself.` | Comment |
| 20 | `#\t127.0.0.1       localhost` | Comment; localhost resolved by DNS |
| 21 | `#\t::1             localhost` | Comment |
| 22–31 | Unrelated `127.0.0.1` entries | Not ApplyMate-related |

Exact match search for `applymate.local`: **NONE**.

`startup.local` also has no explicit hosts-file entry; it is used as the Apache `ServerName`, while `localhost` is the active alias for browser access.

To make `http://applymate.local` resolve locally, one hosts entry is needed. No existing hosts line should be changed.

## 5. Laravel rewrite configuration in ApplyMate public directory

File: `C:\xampp\htdocs\Laravel\ApplyMate\backend\public\.htaccess`

Current content is the standard Laravel front-controller rewrite:

- `RewriteEngine On` at line 6
- Authorization header forwarding at lines 8–10
- `X-XSRF-Token` forwarding at lines 12–14
- trailing slash normalization at lines 16–19
- front-controller rewrite to `index.php` at lines 21–24

`backend/public/index.php` exists.

Because the new vhost will set `DocumentRoot` directly to `backend/public` and use `AllowOverride All`, this `.htaccess` should work without modification.

No change to `.htaccess` or `index.php` is proposed.

## 6. Laravel route relevant to acceptance

Source: `backend/routes/api.php:13`

```php
Route::get('/v1/health', HealthController::class)->name('api.v1.health');
```

Source: `backend/bootstrap/app.php:14–16` loads `routes/api.php` through Laravel’s API routing, so the expected URL is:

`http://applymate.local/api/v1/health`

`HealthController` returns static JSON only:

```json
{"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy","timestamp":"..."}
```

It does not query the database or read protected resources.

The framework `/up` endpoint is expected at:

`http://applymate.local/up`

## 7. PHP cURL extension finding

### Apache PHP module configuration

File: `C:\xampp\apache\conf\extra\httpd-xampp.conf`

| Line | Directive |
|---:|---|
| 20 | `LoadModule php_module "C:/xampp/php/php8apache2_4.dll"` |
| 41 | `PHPINIDir "C:/xampp/php"` |

### php.ini entries

File: `C:\xampp\php\php.ini`

| Line | Entry |
|---:|---|
| 764 | `extension_dir = "C:\xampp\php\ext"` |
| 919 | `extension=curl` |

### Exact warning text

From `C:\xampp\apache\logs\error.log`:

```text
PHP Warning:  PHP Startup: Unable to load dynamic library 'curl'
(tried: C:\xampp\php\ext\curl (The specified module could not be found),
 C:\xampp\php\ext\php_curl.dll (The specified procedure could not be found))
in Unknown on line 0
```

The warning appears 76 times in the current error log.

### Verification performed

| Check | Result |
|---|---|
| `C:\xampp\php\ext\php_curl.dll` | Exists; version `8.4.24` |
| `C:\xampp\php\php8ts.dll` | Exists; version `8.4.24` |
| `C:\xampp\php\libssh2.dll` | Exists; version `1.11.1` |
| `C:\xampp\php\nghttp2.dll` | Exists; version `1.69.0.0` |
| `php_curl.dll` direct dependencies | `php8ts.dll`, `libssh2.dll`, `nghttp2.dll`, `KERNEL32.dll`, `ADVAPI32.dll`, `WS2_32.dll`, `VCRUNTIME140.dll` |
| `C:\xampp\apache\bin\libssh2.dll` | Exists; size `380928`, older/different than the PHP-directory copy (`419840`) |
| `C:\xampp\apache\bin\nghttp2.dll` | Exists; size `158208`, older/different than the PHP-directory copy (`227328`) |
| CLI `extension_loaded('curl')` | `curl loaded` |
| Apache module PHP version header | `PHP/8.4.24` |

Interpretation:

- The exact observed failure is not a missing `php_curl.dll`; the file exists.
- PHP tries the bare name `curl` first, which is not a file, then `php_curl.dll`, which fails to initialize with Windows error “The specified procedure could not be found”.
- The CLI can load cURL successfully with the same `php.ini` and PHP version.
- A read-only search found both PHP-directory and Apache-bin copies of `libssh2.dll` and `nghttp2.dll`, with different sizes. This makes an Apache-process DLL search-order mismatch a plausible contributor: Apache may resolve one or both dependencies from `C:\xampp\apache\bin` rather than the matching copies in `C:\xampp\php`.
- This remains an interpretation, not a proven root cause. The available evidence still does not justify changing PHP configuration in this task.

No PHP configuration change is proposed.

## 8. Proposed minimal changes

### Change 1 — Add `applymate.local` vhost

File:

`C:\xampp\apache\conf\extra\httpd-vhosts.conf`

Action:

Insert a new vhost block **after** the existing `startup.local` block ending at line 53. Do not edit lines 44–53.

Proposed lines:

```apache
<VirtualHost *:80>
    ServerName applymate.local
    DocumentRoot "C:/xampp/htdocs/Laravel/ApplyMate/backend/public"
    <Directory "C:/xampp/htdocs/Laravel/ApplyMate/backend/public">
        Options Indexes FollowSymLinks
        AllowOverride All
        Require all granted
    </Directory>
</VirtualHost>
```

Rationale:

- Uses a separate `ServerName`; no `ServerAlias localhost`, so `startup.local`/`localhost` behavior is unchanged.
- Points directly at ApplyMate’s Laravel public directory.
- `AllowOverride All` preserves the existing Laravel `.htaccess` front-controller behavior.
- No SSL vhost change is required because the objective is HTTP only.
- No global Apache setting is changed.

### Change 2 — Add local hostname mapping

File:

`C:\Windows\System32\drivers\etc\hosts`

Action:

Append one line; do not modify any existing line.

Proposed line:

```text
127.0.0.1 applymate.local
```

Note:

- Editing the Windows hosts file generally requires administrator privileges.
- No DNS or network change is needed.

### Files explicitly not proposed for change

- `C:\xampp\apache\conf\httpd.conf`
- `C:\xampp\apache\conf\extra\httpd-ssl.conf`
- `C:\xampp\apache\conf\extra\httpd-xampp.conf`
- `C:\xampp\php\php.ini`
- `C:\xampp\apache\conf\original\extra\httpd-vhosts.conf`
- `C:\xampp\apache\conf\original\extra\httpd-ssl.conf`
- `C:\xampp\htdocs\Laravel\ApplyMate\backend\public\.htaccess`
- `C:\xampp\htdocs\Laravel\ApplyMate\backend\public\index.php`
- any `.env`, token, credential, certificate, database, migration or project source file

## 9. Post-approval implementation and verification plan

This section is a plan only. No action has been taken.

After explicit owner approval:

1. Back up the two files before editing:
   - `C:\xampp\apache\conf\extra\httpd-vhosts.conf`
   - `C:\Windows\System32\drivers\etc\hosts`
2. Insert the proposed vhost block after line 53 of `httpd-vhosts.conf`.
3. Append the proposed hosts line.
4. Run read-only validation:
   - `httpd.exe -S` should show `applymate.local` on `*:80` in addition to `startup.local`.
   - Confirm the `startup.local` block is byte-for-byte unchanged.
5. Apache must reload/restart for the vhost change to take effect. This requires explicit owner approval; it is **not** part of Phase 2 until approved.
6. After approval and reload/restart, test:
   - `http://applymate.local/` reaches ApplyMate.
   - `http://applymate.local/up` returns Laravel’s expected health response.
   - `http://applymate.local/api/v1/health` returns the expected JSON, if the route resolves as registered.
   - `http://localhost/` and `http://startup.local/` still reach the original `startup` project.
   - No protected resource is touched.

## 10. Safety confirmation

Confirmed for this phase:

- No Apache config file was edited.
- No hosts file entry was added.
- No Apache restart or reload was performed.
- No MySQL connection was opened.
- No migration, seeder, or database write was run.
- No R16, R11, R8, protected runtime, token, password, certificate, or `.env` content was accessed.
- No source file was modified.
- The only created file is this report.
