# Phase 6.12B — Windows Runtime Manager Live Acceptance

## Objective

Verify the existing Runtime Manager and its five managed processes in a live disposable environment.

## Scope

- Runtime Manager helper built from current source.
- MariaDB, Laravel, Python Worker, Queue Worker, Scheduler.
- Disposable user state and database only.

## Evidence

- Runtime Manager tests: PASS, 60 tests across two suites.
- Live disposable run: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\LiveRun-20261127-02`
- MariaDB: `mysqld.exe` on port 3313; `SELECT VERSION()` returned `10.11.20-MariaDB`.
- Laravel: migrations completed against `applymate_live`.
- Queue: `Artisan::queue('inspire')` processed by `queue:work`.
- Python Worker: staged Python 3.12 runtime; `/health` and `/health/ready` returned ready.
- Worker control: status, drain, and graceful exit verified.
- Scheduler: `schedule:run` executed `job-sources:scheduled`.
- MariaDB graceful shutdown succeeded and port 3313 closed.
- No port 3306 or protected resource was used.

## Changes made

No Runtime Manager source change was required in this closure pass.

## Final verdict

PASS
