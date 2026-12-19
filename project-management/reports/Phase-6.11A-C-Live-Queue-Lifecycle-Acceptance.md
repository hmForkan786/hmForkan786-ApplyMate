# Phase 6.11A-C — Live Queue Lifecycle Acceptance

## Objective

Validate MariaDB, Laravel Queue, Python Worker, Scheduler, and graceful failure handling in a safe disposable runtime.

## Scope

- Disposable install root and user-data root under `%LOCALAPPDATA%\ApplyMate-Acceptance`.
- MariaDB port 3313 only.
- No protected XAMPP MySQL/MariaDB, port 3306, production data, or protected R11/R8/R16 resources.

## Environment used

- Live run root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\LiveRun-20261127-02`
- Install root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging`
- User data root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\LiveRun-20261127-02\user-data`
- Database: `applymate_live` on MariaDB 10.11.20, port 3313
- State dir: `user-data\runtime-state`

## Tests executed

### MariaDB

- `mysqld.exe` identity verified as `C:\...\runtime\mariadb\bin\mysqld.exe`.
- Port 3313 listener verified.
- `SELECT VERSION()` returned `10.11.20-MariaDB`.
- `SHOW DATABASES` succeeded.
- `CREATE DATABASE applymate_live` succeeded.
- `php artisan migrate --force` completed all migrations.
- Graceful shutdown via `mysqladmin shutdown` succeeded and port 3313 closed.

### Laravel Queue

- `Artisan::queue('inspire')` dispatched a queued job.
- `php artisan queue:work database --once --sleep=1 --tries=1` processed and completed the job.
- Queue connection used the disposable MariaDB database.

### Python Worker

- Worker started with staged Python 3.12 runtime and protected token.
- `/health` returned `200`.
- `/health/ready` returned `200` with `readiness: ready`.
- `/control/status` returned accepting state.
- `/control/drain` succeeded and admission closed.
- `/control/exit` succeeded and port 8100 closed.

### Scheduler

- `php artisan schedule:list` showed configured schedules.
- `php artisan schedule:run` executed `job-sources:scheduled`.

## Evidence

- MariaDB process identity and port were verified before connection.
- Worker token was loaded without printing secret material.
- Worker control operations were invoked with the protected token in-process.
- Queue and scheduler commands completed without errors.

## Failure handling

- Drain/exit sequence verified.
- MariaDB graceful shutdown verified.
- No protected process or database was touched.

## Remaining blockers

- None for the disposable live lifecycle.

## Known limitations

- Scheduler coverage included one due schedule, not every configured schedule.
- No worker crash/restart chaos test was run in this pass.

## Final verdict

PASS
