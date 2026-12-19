# ApplyMate — Apache VirtualHost Implementation Acceptance

## Verdict

**PARTIAL.**

Apache is running with the validated `applymate.local` VirtualHost active, and the Windows hosts mapping is present. However, the required HTTP acceptance checks do **not** pass:

- ApplyMate URLs reach Laravel but return HTTP 500 because `RuntimeDatabaseConfigServiceProvider` cannot obtain runtime database configuration.
- `startup.local` does not resolve in DNS.
- `localhost` reaches the original startup Laravel project but returns HTTP 500 due to its pre-existing database credential failure.

No PASS is claimed.

## 1. Verified backups preserved

| Target | Backup path | SHA-256 |
|---|---|---|
| `C:\xampp\apache\conf\extra\httpd-vhosts.conf` | `C:\xampp\apache\conf\extra\httpd-vhosts.conf.applymate-backup-20261126-141241-136` | `322C131D908644DAF81ECAD2B13926CAFDD1129E86D33523074A99640800EAE2` |
| `C:\Windows\System32\drivers\etc\hosts` | `C:\Users\Admin\Documents\ApplyMate-Backups\hosts-backup-20261126-141455-214\hosts` | `5DA7FE68556FA95D60AF5B70C78EA1288224A84F39C076E90EC10F26789930BF` |

Both backups remain preserved. No backup was overwritten or deleted.

## 2. Pending restart recovery

Previous elevated restart shell:

- PID: `13568`
- Output file: `C:\Users\Admin\.local\share\opencode\shell\beed2855c0cd69ea1be73fdeefd18b13a66b077e\sh_216f036a2001zc4fLElt88vGV5.out`
- Output file length: `0`
- Explicit elevated-process exit code: **not captured**; the waiting shell had not written its result.

Process-state inspection showed the restart had in fact completed:

- Old Apache PIDs `11156`, `13604` were gone.
- New Apache PIDs were `6872` (parent) and `19216` (child).
- Parent `6872` owned listeners on `0.0.0.0:80`, `:::80`, `0.0.0.0:443`, and `:::443`.

No second restart was launched after this state was observed.

Earlier reload/restart attempts:

| Method | Result |
|---|---|
| `httpd.exe -k graceful` | Failed: `No installed service named "Apache2.4"`; exit code `2` |
| `httpd.exe -k restart` | Failed: `No installed service named "Apache2.4"`; exit code `2` |
| Non-elevated manual stop/start | Failed: `Access is denied` stopping PID `11156` |
| UAC-elevated manual stop/start | Restart confirmed by new process set; explicit output not written |

## 3. Apache process identity

Executable used for the restart:

`C:\xampp\apache\bin\httpd.exe`

Process state after recovery:

| PID | Parent PID | Role | Listeners |
|---:|---:|---|---|
| `6872` | gone | Apache parent | ports 80 and 443 |
| `19216` | `6872` | Apache child | none directly |

Read-only WMI returned blank `ExecutablePath` fields because the current session lacks permission to read full process paths for the elevated Apache instance. Identity was established from:

- the exact executable path used by the UAC-elevated restart command,
- the process name `httpd.exe`,
- the parent/child relationship,
- ownership of Apache’s port-80 and port-443 listeners,
- absence of any other `httpd.exe` processes.

No unrelated process was terminated.

## 4. Apache configuration validation

### `httpd.exe -t`

```text
Syntax OK
```

Exit code: `0`

### `httpd.exe -S`

```text
VirtualHost configuration:
*:80                   is a NameVirtualHost
         default server startup.local (C:/xampp/apache/conf/extra/httpd-vhosts.conf:44)
         port 80 namevhost startup.local (C:/xampp/apache/conf/extra/httpd-vhosts.conf:44)
                 alias localhost
         port 80 namevhost applymate.local (C:/xampp/apache/conf/extra/httpd-vhosts.conf:55)
*:443                  www.example.com (C:/xampp/apache/conf/extra/httpd-ssl.conf:121)
```

Exit code: `0`

Confirmed:

- `applymate.local` is registered on port 80.
- `applymate.local` maps to `C:/xampp/htdocs/Laravel/ApplyMate/backend/public`.
- `startup.local` is still the default server and still points to its original project.
- `localhost` remains an alias of `startup.local`.
- No Apache syntax errors exist.
- `startup.local` configuration block remains byte-for-byte unchanged; SHA-256 of the block is `7729F6AAEA0CEFD10CEDDB768961F885669E44BF705362E20010E5D548C77E5F`.
- Hosts file contains exactly one `127.0.0.1 applymate.local` entry at line 33; hosts SHA-256 after edit is `EE9A6AA1A0F786ACC88A30A73896CC74ABB41C156CEE515FA976ED744AA2BA90`.

## 5. HTTP acceptance tests

Tests used loopback HTTP requests with redirects followed and proxy disabled.

| # | URL | HTTP status | Final URL | Content type | Response summary | Relevant error |
|---:|---|---:|---|---|---|---|
| 1 | `http://applymate.local/` | **500 Internal Server Error** | `http://applymate.local/` | `text/html; charset=utf-8` | Laravel “Internal Server Error” page. | `runtime_database_config_unavailable` at `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php:51`. Initial 30s attempt timed out; 90s retry returned 500 in ~666 ms. |
| 2 | `http://applymate.local/up` | **500 Internal Server Error** | `http://applymate.local/up` | `text/html; charset=utf-8` | Laravel “Internal Server Error” page. | Same `runtime_database_config_unavailable` failure. |
| 3 | `http://applymate.local/api/v1/health` | **500 Internal Server Error** | `http://applymate.local/api/v1/health` | `application/json` | `{"message":"Server error. Please try again later."}` | Same provider failure prevents the static health JSON from resolving. |
| 4 | `http://startup.local/` | **No HTTP status** | None | None | Request failed before HTTP response. | DNS resolution error: `startup.local : DNS name does not exist` / `The remote name could not be resolved: 'startup.local'`. |
| 5 | `http://localhost/` | **500 Internal Server Error** | `http://localhost/` | `text/html; charset=utf-8` | Laravel “Server Error” page from the original startup project. | Startup Laravel log shows `SQLSTATE[HY000] [1045] Access denied for user 'startup'@'localhost' (using password: YES)`. |

Apache access log confirms recent requests:

```text
127.0.0.1 - - [26/Nov/2026:15:20:25 +0600] "GET / HTTP/1.1" 500 820068
127.0.0.1 - - [26/Nov/2026:15:20:55 +0600] "GET /up HTTP/1.1" 500 820079
127.0.0.1 - - [26/Nov/2026:15:20:57 +0600] "GET /api/v1/health HTTP/1.1" 500 51
::1 - - [26/Nov/2026:15:21:00 +0600] "GET / HTTP/1.1" 500 6665
127.0.0.1 - - [26/Nov/2026:15:21:34 +0600] "GET / HTTP/1.1" 500 819431
```

ApplyMate Laravel log relevant entries were filtered and showed:

```text
local.ERROR: runtime_database_config_unavailable
... RuntimeDatabaseConfigServiceProvider.php:51
```

No secret values were reported.

## 6. Confirmation about startup.local and localhost

- The Apache `startup.local` VirtualHost block was not modified.
- `httpd.exe -S` still shows `startup.local` as the default port-80 vhost with alias `localhost`.
- `startup.local` does not resolve via DNS in this environment; no hosts entry for it was added or changed.
- `localhost` still reaches the original startup Laravel project, which returns 500 because of its pre-existing database credential failure.

## 7. Remaining blockers

1. ApplyMate Laravel cannot boot HTTP routes because runtime database configuration is unavailable. This affects `/`, `/up`, and `/api/v1/health`.
2. `startup.local` hostname resolution remains absent; this was not changed during implementation.
3. The original `localhost` startup project has a pre-existing database credential failure.
4. The elevated restart shell’s explicit exit code was not captured; restart completion was verified from process state instead.

## 8. Safety confirmation

Confirmed:

- No second restart was launched while the previous elevated operation was pending.
- No unrelated service or process was restarted.
- No Apache configuration edit was made during this recovery beyond the already-approved vhost addition.
- No PHP configuration or DLL file was modified.
- No MySQL connection or port-3306 action was performed.
- No R16, R11, or R8 resource was accessed.
- No `.env`, token, password, or certificate content was read.
- No migration, seeder, or database write was run.
- No file was deleted or cleaned up.
- All verified backups remain preserved.
- Fixed project root unchanged.

## 9. Final verdict

**PARTIAL** — Apache is running with the approved VirtualHost active and configuration validation passes, but one or more required HTTP acceptance checks fail. The next milestone, Laravel backend and local runtime integration testing, should not be treated as accepted until the runtime database configuration blocker is resolved and the ApplyMate health endpoints return their expected responses.
