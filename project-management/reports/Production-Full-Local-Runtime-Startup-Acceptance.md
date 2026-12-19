# Production — Full Local Runtime & IPC Acceptance (Stage G)

Date: 2026-11-29
Acceptance root: `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01`
Install root: `<root>\install-msvc`
User-data root: `<root>\userdata-msvc2` (state dir equals user-data root;
required by `provision-mariadb-identity`)

## Verdict

**BLOCKED** — the Runtime Manager control-plane IPC works and MariaDB starts,
but the managed Laravel service never reaches readiness. Because the startup
order halts at Laravel, the Python worker, queue worker and scheduler were not
started and therefore were not tested. Graceful stop is rejected while the
Laravel service is in an unknown activity state.

## Test environment

| Item | Value |
|---|---|
| Runtime Manager | installed `ApplyMate.RuntimeManager.exe`, version `0.1.0`, SHA-256 `C97B4437DB6FFCFB1728D32060A69A2264EA16B5B75309C5939EB8456241645E` |
| Helper launch | `serve --state-dir … --install-root … --user-data-root … --mariadb-runtime … --mariadb-config … --mariadb-data …`, `CreateNoWindow=$true`, redirected stdout/stderr |
| Helper PIDs observed | 15696, 17340, 15388, 18304 (all installed path, all stopped after the run) |
| MariaDB port | 3313 (verified free before provisioning; never 3306) |
| Laravel port | 8080 |
| Worker port | 8100 (never obtained a listener) |
| PHP config | `<userdata>\php\php.ini`, rendered from the shipped `config/php.ini.template` (extension_dir + fileinfo, mbstring, openssl, pdo_mysql) |
| Database | migrated with `artisan migrate --force` (exit 0, 31 migration files) during diagnosis; migrations are **not** wired into first-run/installer (known documentation gap) |

## IPC client inspection (`evidence\rm-ipc.ps1`)

- Targets only `\\.\pipe\ApplyMate.RuntimeManager.<install_id>` derived from the
  disposable `install.id`.
- Reads the multi-line `control.token` and uses only the `token_hex=` line;
  no secret value is printed.
- Implements the real client-first APPLYRM2 control contract: sends the request
  first, handles server `hello` → `session_hex`, then sends `S:<session>`.
- Read-only commands used (`hello`, `status`, `preflight`, `health`, `start`,
  `stop`); no destructive operations and no protected path.
- No change was made to the IPC contract to make a test pass.

## IPC operations actually executed

| Operation | Result |
|---|---|
| `hello` | `OK`, session established |
| `status` (before) | `OK`, `runtime_state=stopped`, `startup_order=[mariadb, laravel, python-worker, queue-worker, scheduler]` |
| `preflight` | `OK`, `overall=ready`, `total_items=28`, all five services eligible |
| `health` | `OK`, `helper=ok`, `version=0.1.0`, `lifecycle_state=failed` after the failed start |
| `start` | `START_PARTIAL` on every run |
| `status` (after) | `OK`, `runtime_state=failed`, MariaDB `healthy`, Laravel `unhealthy`, worker `unknown` |
| duplicate `start` | `START_FAILED` (startup already failed) |
| `stop` | `STOP_BLOCKED`, reason `activity_laravel_unknown` |

Evidence: `evidence\stage-g-runtime-evidence.json`,
`stage-g-runtime-evidence-fixcheck.json`,
`stage-g-runtime-evidence-migrated.json`,
`stage-g-runtime-evidence-inst16.json`, `evidence\rm-ipc.ps1`.

## Component results

### MariaDB — PASS (component)

- Managed `mysqld.exe` PIDs 16420 / 13404 / 17056 / 12192, all with installed
  path under `<root>\install-msvc\runtime\mariadb\bin\mysqld.exe`.
- Port 3313 listener present, `readiness: mariadb healthy / ready=true`.
- Initialised datadir at `<userdata>\database` (201 files), version
  `10.11.20-MariaDB`.
- 3306 was never connected to; its protected listener (mysqld PID 6764,
  started 15:13:46) was untouched.

### Laravel backend — BLOCKED

- Process created and verified (`php.exe`, installed path, port 8080), but
  HTTP probes timed out:
  - `http://127.0.0.1:8080/up` → timeout
  - `http://127.0.0.1:8080/api/v1/health` → timeout
  - `http://127.0.0.1:8080/health` → timeout
- Helper readiness: 10 retries (`laravel_timeout`) then `readiness_failed`.
- `laravel.log` contained `runtime_database_config_unavailable`,
  `Maximum execution time of 30 seconds exceeded` at
  `RuntimeConfigClient.php:195` (pipe `fread` loop), and a missing-table error
  before migrations were run.
- Diagnostic exception codes captured (fixed strings only, no values):
  `CHALLENGE_INVALID`, `RUNTIME_CONFIG_UNAVAILABLE`.
- A **manually launched** Laravel server with the same installed PHP, same
  `php.ini`, same `APPLYMATE_STATE_DIR` and the same router returned `/up` →
  **200**, and a direct `RuntimeConfigClient::fetch()` returned `OK` with the
  expected key set. Therefore the protected-pipe contract itself is reachable;
  the failure is specific to the managed cold-start sequence.
- Two shipped cold-start issues were identified and addressed only in the
  disposable install during diagnosis (source unit tests also added and
  passed, 11 tests / 34 assertions):
  1. `RuntimeConfigClient` rejected the helper's empty `worker_url`/
     `worker_token` strings during cold start (worker starts after Laravel).
  2. Migrations are not wired into first-run; `artisan migrate --force` had
     to be run separately for a usable database.
- Neither change made the managed start succeed. The remaining defect is a
  protected app-key/runtime-config pipe desynchronisation under the helper's
  readiness retry storm, causing Laravel readiness timeout. This requires a
  product fix and rebuild; it was **not** silently worked around.

### Python worker / queue worker / scheduler — NOT TESTED

Startup order stops at Laravel, so no worker process or listener on 8100 was
created. The pre-created probe scripts (`evidence\stage-probe.php`,
`stage-g-workload.ps1`) were not executed against a ready runtime.

### Desktop integration — PARTIAL

Stage D verified the installed shell opens the window
`ApplyMate - Desktop Shell (R3C-1)` and shuts down cleanly (2/2). Runtime
status visibility and desktop-side IPC health reporting were not tested
because the runtime never reached ready. No full interactive E2E is claimed.

## Process and port cleanup

After each failed run, only processes whose `Path` was verified to start with
`<root>\install-msvc` were stopped. Final check: ports 3313/8080/8100 = 0
listeners; 0 owned `mysqld`/`php`/`python`/Runtime Manager processes remained.
No unrelated process was terminated.

## Exit codes / timestamps

| Run (UTC) | Evidence | `start` | Ready? | `stop` |
|---|---|---|---|---|
| 09:52:35– | `stage-g-runtime-evidence.json` | `START_PARTIAL` | no | `STOP_BLOCKED` |
| 10:17:09–10:19:01 | `stage-g-runtime-evidence-fixcheck.json` | `START_PARTIAL` (44.0 s) | no | `STOP_BLOCKED` |
| 10:44:32–10:46:21 | `stage-g-runtime-evidence-migrated.json` | `START_PARTIAL` (43.9 s) | no | `STOP_BLOCKED` |
| 11:00:02–11:01:50 | `stage-g-runtime-evidence-inst16.json` | `START_PARTIAL` (43.8 s, 16 pipe instances) | no | `STOP_BLOCKED` |

## Limitations and required follow-up

1. Fix the managed cold-start pipe handshake so Laravel bootstrap cannot read a
   stale/desynchronised APPLYRM2 frame; add a bounded `fread` retry instead of
   spinning until `max_execution_time`.
2. Wire forward-only migrations into the supported first-run flow (currently a
   documented gap), or explicitly document them as a mandatory manual step.
3. Re-run the full Stage G workload (queue job, scheduler task, graceful stop)
   after the fix. Until then those items remain NOT TESTED.

## Evidence files

- `evidence\stage-g-runtime.ps1`, `evidence\stage-g-runtime16.ps1`
- `evidence\stage-g-runtime-evidence*.json` (four unique runs)
- `evidence\stage-g-workload.ps1`, `evidence\stage-probe.php` (prepared, not run)
- `evidence\diag-config-client.php`, `<userdata>\config-fetch-error.txt`
- `<userdata>\helper.log`, `<root>\logs\runtime-manager-serve*.log`

---

## Dated addendum 2026-11-29 — remediation and reacceptance

The original **BLOCKED** verdict above is preserved. Focused investigation
(Stage-G-Blocker-Root-Cause-Analysis.md) proved that the reported "cold-start
IPC desync" was lifecycle-lock contention in untime_config_dispatch, not a
wire-protocol defect. Four more cold-start defects were found and fixed in
fresh disposable roots:

1. empty Vite CSS entry rejected by the readiness probe;
2. embedded Python could not import launcher/main;
3. AppKey pipe authorized only LaravelListener, excluding supervised PHP
   children (queue worker and scheduler);
4. command identity was registered after the settle sleep, causing a launch
   race.

After these fixes and 586 passing Rust lib tests plus 12 passing PHP tests, a
fresh root achieved START_OK, untime_state=ready, five managed services,
and HTTP 200 on /up, /api/v1/health and /. Duplicate start was safely
blocked and restart also reached START_OK.

Graceful stop and queue/scheduler workload tests remain unverified; see
Stage-G-Final-Reacceptance.md. The stage verdict therefore remains
**BLOCKED**, now for the narrower residual reasons rather than the original
root causes.
