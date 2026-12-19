# Stage G — Runtime Lifecycle Regression

Date: 2026-11-29

## Tests executed

### Rust (`runtime-manager`, release profile)

| Command | Result |
|---|---|
| `cargo test --release --lib` | **582 passed, 0 failed** |
| focused `registered_worker_url_uses_registry_without_orchestrator_lock` | **ok** |

Existing lifecycle tests include `failed_startup_is_reported_accurately`,
startup-plan rollback/retry, quarantine cleanup, and protected-secret rollback;
all pass unchanged.

### PHP (`backend`)

| Command | Result |
|---|---|
| `php -d opcache.enable_cli=0 vendor/bin/phpunit --filter RuntimeDatabaseConfigTest --no-coverage --do-not-cache-result` | **12 tests, 36 assertions, OK** |

Covers: DB config from protected channel, fail-closed delivery failure, config
-cache fail-closed, malformed/incomplete pipe responses, concurrent bootstrap,
no password in diagnostics, empty/partial/invalid worker pairs, bounded stalled
pipe read.

## Honest status reporting verified

- A failed start is reported as `START_PARTIAL` / `START_FAILED` with the
  failing service code; it is never reported as ready.
- `STOP_BLOCKED` with `activity_laravel_unknown` is the honest result when no
  fresh activity observation exists; no child is force-terminated to obtain a
  clean stop.
- Duplicate start after a failed start returns `START_FAILED`, not a duplicate
  process tree.

## Live lifecycle phases

See `Stage-G-Final-Reacceptance.md` and
`evidence\stage-g-final-evidence*.json` for cold start ×3, full start,
duplicate start, graceful stop and restart results in the fresh disposable root.
