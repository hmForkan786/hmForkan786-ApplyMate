# Stage 3D-3 — Canonical Backend Reconciliation & Runtime Integration

**Date:** 2026-11-21
**Decision:** **PASS** — canonical `backend/` now contains the Stage 3C runtime integration, backed up originals, and a fully passing test suite.
**Scope:** source reconciliation inside `backend/` only; root divergent tree used as read-only reference.

---

## 1. Original versus reconciled architecture

### Before
- `backend/` was Laravel `v12.72.0` / Sanctum `v4.4.0` with hardened bootstrap (TrustHosts, `EnforceTrustedHost`, `SecurityHeaders`, JSON 401 handling), 25 controllers, full migrations, and a production SPA build.
- It registered only `AppServiceProvider`. It had **no** APP_KEY provider, protected DB-config provider, runtime activity store, runtime middleware, runtime control controller, or `/api/v1/runtime/*` routes.
- Those implementations existed only in the divergent **root** Laravel tree (`app/`, `routes/`, `bootstrap/providers.php`), which is not the packaging source.
- `backend/config/sanctum.php` already used `Sanctum::currentRequestHost()` and `backend/config/services.php` already contained the `browser_worker` block — no change was needed there.

### After
- APP_KEY is supplied early by `RuntimeAppKeyServiceProvider` from the protected APPLYRM2 pipe; previous-key mapping and config-cache fail-closed are active.
- MariaDB connection settings are supplied early by `RuntimeDatabaseConfigServiceProvider` from the protected `runtime_config` pipe; no `.env` password, argv, environment secret, or SQLite fallback.
- Dashboard leases are stored in a locked runtime-local JSON store, expire into `unknown` (never silently to zero), and are checked by the middleware and control endpoints.
- `/api/v1/runtime/{activity,status,drain,exit,session/*}` routes exist with helper-header auth for control endpoints and Sanctum auth for browser lease endpoints.
- Canonical hardening in `bootstrap/app.php` was preserved; only the activity middleware was appended.

---

## 2. Files added

Copied from the root reference (verified hash match at copy time):

| Path |
|---|
| `backend/config/runtime.php` |
| `backend/app/Services/AppKeyFormat.php` |
| `backend/app/Services/RuntimeAppKeyClient.php` |
| `backend/app/Services/PipeRuntimeAppKeyClient.php` |
| `backend/app/Services/RuntimeConfigClient.php` |
| `backend/app/Providers/RuntimeAppKeyServiceProvider.php` |
| `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php` |
| `backend/app/Support/RuntimeActivity.php` |
| `backend/app/Support/PhpSelfExit.php` |
| `backend/app/Http/Middleware/TrackRuntimeActivity.php` |
| `backend/app/Http/Controllers/Api/V1/RuntimeControlController.php` |
| `backend/tests/Unit/RuntimeAppKeyTest.php` |
| `backend/tests/Feature/Api/V1/RuntimeControlExitTest.php` |

New tests authored in this stage:

| Path | Coverage |
|---|---|
| `backend/tests/Unit/RuntimeDatabaseConfigTest.php` | Protected DB config population, delivery failure fail-closed, local-fallback disabled, config-cache fail-closed, secret-free diagnostics |
| `backend/tests/Feature/Api/V1/RuntimeLeaseTest.php` | Lease register/heartbeat/release, unknown lease, expiry, lease isolation, Sanctum authentication, control-header-only rejection |

## 3. Files modified

| Path | Change |
|---|---|
| `backend/bootstrap/providers.php` | Registered `RuntimeDatabaseConfigServiceProvider`, `RuntimeAppKeyServiceProvider`, then `AppServiceProvider` |
| `backend/bootstrap/app.php` | Added `TrackRuntimeActivity` import and appended it after `statefulApi()`; all existing hardening preserved |
| `backend/routes/api.php` | Added the `/v1/runtime` route group between health and dashboard routes; all existing routes preserved |

Additional canonical-only adjustments to copied files (documented deviations from the root reference):

| Path | Adjustment | Reason |
|---|---|---|
| `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php` | Added `bootstrap/cache/config.php` fail-closed check before protected fetch | Runtime config cannot be applied when configuration is cached |
| `backend/app/Support/RuntimeActivity.php` | `admission_open` is now false when any lease is stale/unknown | Prevents an expired lease from leaving the runtime appearing safe to stop |
| `backend/app/Services/RuntimeConfigClient.php` | Removed `final` only | Allows a PHPUnit test double; no behavior change |

No root-tree file, `.env`, Tauri file, installer file, `runtime-manager` source, migration, or Composer file was modified.

---

## 4. Backups

Directory (unique, created before any canonical modification):

```text
C:\xampp\htdocs\Laravel\ApplyMate\project-management\backups\Stage-3D-3-Canonical-Backend-20261121-131304-5c2973d3\
```

| Backup file | Original canonical file | SHA-256 verified |
|---|---|---|
| `bootstrap__providers.php` | `backend/bootstrap/providers.php` | `2ef405f988a6ef3f5222bfbdd89352a6ad7b2e9e21aa25e236ac5dff58358953` |
| `bootstrap__app.php` | `backend/bootstrap/app.php` | `283d2c6ec01ac638d1b57738356e4d22fa379602f0f0d184836744cfdbcda99d` |
| `routes__api.php` | `backend/routes/api.php` | `dfe8f906d09c287cdef1c52392f9f62c691b706d6021feec0244238ea204c03f` |

Re-verified after reconciliation: all three backups still match their exact originals. No backup was overwritten. No `.env`, credential, DPAPI, or database file was backed up.

---

## 5. Dependencies and migration compatibility

- `backend/composer.json` and `backend/composer.lock` were **not changed**. No new Composer dependency was required for runtime integration.
- `composer validate --no-check-publish --no-interaction` → `./composer.json is valid`, exit 0.
- Backend migrations (29) are a superset of the root tree (12); no migration was added, changed, or run. Runtime reconciliation introduces no schema requirement.
- Frontend API compatibility was checked statically: `runtimeLease.ts` calls `/runtime/session/{register,heartbeat,unknown,release}` and the reconciled routes expose all four under `/api/v1/runtime`. `frontend/dist` and `backend/public/build` were not modified.

---

## 6. Security and authentication behavior

- APP_KEY is validated with `base64:<43 chars>` canonical form; previous key mapping is supported; a config cache throws `app_config_cache_present` before any key fetch.
- Database credentials arrive only through the SID-validated, challenge-authenticated APPLYRM2 pipe; delivery failure throws `runtime_database_config_unavailable`; no fallback to SQLite.
- Runtime control endpoints require `X-Runtime-Control` whose SHA-256 matches the non-secret digest in config; missing/invalid headers receive 401.
- Browser lease endpoints require Sanctum authentication; a valid control header alone receives 401.
- Leases are opaque 16–64 hex client IDs; heartbeat for an unknown ID does not create a lease; releasing one lease does not affect another; expired or `unknown` leases report `state=unknown`, zero active leases, and `admission_open=false`.
- Unreadable activity storage reports `unknown` and `isDraining()=true`; it never reports zero activity.
- PHP self-exit remains disabled in tests via `runtime.self_exit_enabled=false`; no process was signalled.
- Desktop and Browser Dashboard cookie/session stores remain separate (Sanctum stateful sessions per surface).

---

## 7. Test results

All PHP commands used `php -d opcache.enable_cli=0` because the local PHP 8.4.24 CLI has OPcache enabled; without this, a corrected file could be served from CLI OPcache during the same session. This is an environment detail, not a source defect.

### PHP syntax
18 changed/new PHP files checked with `php -l`: **18/18 clean**, 0 failures.

### Focused PHPUnit
| Test file | Result |
|---|---|
| `tests/Unit/RuntimeAppKeyTest.php` | **OK (6 tests, 13 assertions)** |
| `tests/Unit/RuntimeDatabaseConfigTest.php` | **OK (5 tests, 15 assertions)** |
| `tests/Feature/Api/V1/RuntimeControlExitTest.php` | **OK (7 tests, 16 assertions)** |
| `tests/Feature/Api/V1/RuntimeLeaseTest.php` | **OK (7 tests, 29 assertions)** |

Focused total: **25 tests, 73 assertions**.

One transient failure occurred first in `RuntimeLeaseTest::test_expired_lease_is_reported_unknown_and_blocks_stop` because CLI OPcache served the pre-fix `RuntimeActivity.php`. After the canonical `admission_open` fix and disabling CLI OPcache, the test passed. Recorded here rather than omitted.

### Full canonical backend suite
```text
php -d opcache.enable_cli=0 vendor/bin/phpunit
OK (280 tests, 1641 assertions)
```
Exit 0. No failures, errors, or warnings.

---

## 8. Remaining blockers

These prevent declaring full production authority yet, although the **code** source of truth is now canonical:

1. **Stage 3C integration not accepted** — full lifecycle tests never passed end-to-end.
2. **P3 MariaDB account provisioning incomplete** — admin bootstrap succeeded but application/probe/shutdown accounts remain blocked on owner-local hidden input.
3. **Runtime payloads absent from repository** — PHP/MariaDB/Python/Chromium packages are external to the repo.
4. **WebView2 and signing decisions open** — O-B2, O-B3, O-J1, O-L1.
5. **Tauri desktop integration not implemented** — Stage 3D-5.

---

## 9. Authority statement

`backend/` is now the **authoritative implementation source** for APP_KEY delivery, protected database configuration, runtime activity leases, runtime control APIs, and the related middleware. The divergent root tree is reference-only and was not modified.

**Full production authority remains BLOCKED** by the integration, provisioning, payload, WebView2, and signing items in §8. This stage does not claim that the packaged application has been built or tested.

---

## 10. Safety confirmation

- Only `backend/` source/config/tests were changed; root tree untouched.
- No `.env`, `.qodo`, DPAPI record, database, migration, queue job, XAMPP instance, Windows setting, Tauri file, installer, or `runtime-manager` source was created, modified, started, or stopped.
- MariaDB P2 PID 13428 / port 3307 and P3 PID 16532 / port 3308 were not contacted. Wondershare PID 13028 / port 8090 untouched.
- No signing key generated; no global formatting, deletion, staging, commit, reset, stash, push, or destructive command used.
- Test run created `backend/storage/app/runtime-activity.json` as a non-secret test artifact; it was left in place per the no-deletion rule.
- Git after stage: staged 0, tracked modified 21, untracked 39,115, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No Git history operation.
