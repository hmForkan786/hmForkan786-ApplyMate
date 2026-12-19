# Stage G — Final Reacceptance (2026-11-29)

## Scope

Focused remediation of the three Stage G blockers and live reacceptance in
fresh disposable roots under `%LOCALAPPDATA%\ApplyMate-Acceptance\`. No
protected path, port 3306, production secret or unrelated process was used.

## Proven findings and fixes

| Failure | Proven cause | Minimal fix |
|---|---|---|
| Cold-start pipe desync | `runtime_config_dispatch` → `current_ports` → `orchestrator.lock()` held by readiness probing; PHP `fread` loop unbounded | `registered_worker_url` from `ProcessRegistry`; bounded `readExact` |
| Laravel `readiness_failed` (`laravel_asset_invalid`) | Vite CSS entry `app-tn0RQdqM.css` is legitimately 0 bytes; probe rejected empty body | Accept empty CSS body; still reject empty JavaScript |
| Python worker `identity_failed` | Embedded Python `_pth` has `#import site`; `-m launcher` and `main` import both fail | Absolute `launcher.py` argument + explicit `sys.path.insert` |
| Queue/scheduler `identity_failed` | AppKey pipe accepted only `LaravelListener`; supervised PHP children rejected | Authorize any registered helper-owned PHP role; SID check retained |
| Queue launch race | `identity_settle_ms` sleep happened before registry registration | Register identity first, settle only before verification |
| `STOP_BLOCKED` | Honest fail-closed result when no fresh activity observation exists | No behavior weakened; see limitations |

Files changed in the fixed project root:

- `runtime-manager/src/server.rs`
- `runtime-manager/src/laravel_probe.rs`
- `runtime-manager/src/service_spec.rs`
- `runtime-manager/src/start_lifecycle.rs`
- `backend/app/Services/RuntimeConfigClient.php`
- `backend/tests/Unit/RuntimeDatabaseConfigTest.php`
- `worker/launcher.py`

## Automated regression results

```
cargo test --release --lib                          → 586 passed, 0 failed
php -d opcache.enable_cli=0 vendor/bin/phpunit
  --filter RuntimeDatabaseConfigTest               → 12 tests, 36 assertions, OK
focused: registered_worker_url_..., empty_css_...,
         empty_javascript_..., worker_launcher_...,
         app_key_caller_identities_...              → all ok
```

## Live results (fresh roots)

| Phase | Result | Evidence |
|---|---|---|
| Cold start ×3 (hello/status/preflight) | **3/3 OK**, all helper PIDs verified under disposable install | `StageG-Final6-…/evidence/stage-g-final-evidence-07.json` (`cold`) |
| Full start | **START_OK**, `runtime_state=ready`, 5 services running, MariaDB 3313 / Laravel 8080 / worker 8100 healthy | same (`full.start`, `full.status`) |
| HTTP probes | `/up` 200 (1829 B), `/api/v1/health` 200 (111 B), `/` 200 (1329 B) | same (`full.http`) |
| Duplicate start | `START_BLOCKED`, no duplicate process tree or listener | same (`full.duplicate_start`, `duplicate_managed`) |
| Restart | **START_OK** and ready in second session | same (`restart`) |
| Graceful stop | Not fully verified: first session `STOP_BLOCKED` (`activity_laravel_unknown`); second `STOP_PENDING` with worker/Laravel/queue/scheduler stopped gracefully, MariaDB still present at check time | same (`full.stop`, `restart.stop`) |
| Queue job / scheduler task | **NOT TESTED** (workload probe not executed against a ready runtime) | — |
| Repeated sessions | Intermittent `readiness_timeout` observed in some later roots; not reproduced in the qualified full-start run | earlier evidence files retained |

Fixed helper SHA-256 used in the qualified run:
`607cdfe745435123422229c3540fa1297792b864b6132da0fa1d0c3996f430a4`.

## Security / isolation

Port 3306 untouched (protected listener PID 6764 unchanged); R16/R11/R8 not
accessed; only processes whose `Path` started with the disposable install were
stopped; no secret printed; synthetic data only; no previous evidence deleted;
no destructive Git command; no new acceptance target overwritten.

## Stage G verdict

**BLOCKED** — the original three blockers are fixed and the core lifecycle
reaches `START_OK`/ready with genuine HTTP health, but graceful stop is not yet
fully verified and queue/scheduler workload tests were not executed. These are
mandatory conditions for PASS, so they are not waived. No unhealthy service was
marked healthy and no forced termination was used to obtain a PASS.

## Next tasks

1. Make the stop path tolerant of activity-source arrival at a service boundary
   without treating unknown activity as clear; re-run Test D until all managed
   processes and listeners exit through `stop`.
2. Execute the prepared synthetic queue job and scheduler task against a ready
   runtime.
3. Re-run the flaky cold-start readiness sequence across several fresh roots
   and record stable results.
