# Stage G — Laravel Readiness Remediation

Date: 2026-11-29

## Findings

1. The disposable database was a fresh, dedicated MariaDB datadir on port 3313
   under the acceptance root. Its identity record bound install root, user-data
   root, config path, datadir, port and server identity; no other database was
   used. Port 3306 was never contacted.
2. `artisan migrate --force` on that disposable DB exited 0 and applied all
   migration files. This did **not** fix `START_PARTIAL`, so missing migrations
   was disproven as the cold-start readiness cause.
3. `HealthController` returns a fixed JSON object and does not query the
   database; the readiness probe requires `/up` = 200, a valid
   `/api/v1/health` payload, the SPA shell and manifest assets.
4. The readiness timeout was caused by the protected config handler waiting on
   the lifecycle lock (`Stage-G-Blocker-Root-Cause-Analysis.md`), not by the
   health endpoint or schema.

## Decision

- No health check was weakened and no service is reported healthy unless a
  real probe succeeds.
- No migration command or schema change was added to product code. Migrations
  remain a documented separate prerequisite (owner decision). For live
  acceptance they were executed only against the disposable datadir with
  `artisan migrate --force`, never `migrate:fresh`.
- The PHP client now accepts the helper's empty worker fields during cold
  start (worker starts after Laravel) and fails closed on a silent pipe.

## Evidence

- `evidence\stage-g-final-evidence*.json` — IPC readiness, HTTP responses and
  process identities in the fresh reacceptance root.
- `<userdata>\helper.log` — readiness probe outcomes.
- `<install>\app\backend\storage\logs\laravel.log` — pre-fix fatal
  `Maximum execution time` at `RuntimeConfigClient.php:195`.

## Remaining owner decision

Whether first-run should wire forward-only migrations remains unresolved. This
workstream did not silently add it; the live disposable DB was migrated as a
separate, explicitly recorded prerequisite.
