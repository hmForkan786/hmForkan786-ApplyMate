# Stage G Blocker — Root Cause Analysis

Date: 2026-11-29
Scope: cold-start IPC desynchronisation, Laravel readiness timeout, STOP_BLOCKED.
No protected path, port 3306, production secret or unrelated process was touched.

## Method

Four earlier full runs (`ReleaseQual-MSVC-20261127-01`) produced the same
symptoms. Diagnosis was performed with:

1. Framed client-side tracing in the **disposable installed copy** of
   `RuntimeConfigClient.php` (fixed codes only; no values logged).
2. Temporary sub-step logging in `runtime-manager/src/server.rs`, compiled into
   a **diagnostic helper binary** used only in a fresh disposable root
   (`StageG-Remediation-20261129-52df247e`).
3. Direct source inspection of protocol framing, named-pipe I/O, the
   orchestrator lifecycle lock and the activity monitor.
4. A controlled manual Laravel launch with the same installed PHP, `php.ini`,
   `APPLYMATE_STATE_DIR` and router — `/up` returned HTTP 200.

## Evidence 1 — the managed client stalls after a valid request

`evidence/stage-g-ipc-trace-before-fix.txt` (client PID 8224):

```
11:18:09 8224 OPEN
11:18:09 8224 FRAME1 CHALLENGE len=89
11:18:09 8224 WRITE bytes=175 flush=ok
11:18:09 8224 REQUEST_SENT
11:18:44 8224 OPEN          <-- ~35 s gap (PHP max_execution_time)
```

The request was correctly framed, written and flushed. The response frame
never arrived. The helper logged `response_sent CHALLENGE` but no `OK` and no
`REQUEST_TIMEOUT` for that connection — the server thread was stuck **inside**
request dispatch, not in framing.

## Evidence 2 — the stalled sub-step is `runtime_config_dispatch`

Diagnostic helper log (same root):

```
app_key_request_read   code=OK bytes=171
app_key_request_parsed cmd=runtime_config
app_key_replay_passed  cmd=runtime_config
... 24 s ...
app_key_dispatched     code=OK
```

Second instrumentation pass:

```
runtime_config_timing step=install_id ms=0
runtime_config_timing step=identity   ms=0
runtime_config_timing step=dpapi      ms=2
... 3 s ...
app_key_dispatched     code=OK
```

So file IO and DPAPI are fast. The delay is after those steps, in
`current_ports(config)`.

## Evidence 3 — why `current_ports` blocks

```rust
fn current_ports(config: &WorkerConfig) -> Option<[u16; 3]> {
    canonical_status(config).progress.map(...)
}

fn canonical_status(config: &WorkerConfig) -> LifecycleStatus {
    config.orchestrator.lock().unwrap_or_else(...).status_snapshot()
}
```

`runtime_config_dispatch` called `current_ports()` only to build the optional
`worker_url`. During `start`, the Start coordinator holds `config.orchestrator`
while it runs blocking loopback readiness probes (~3 s per HTTP attempt). The
managed Laravel boot issues three sequential protected-pipe calls (current app
key, previous app key fallback, runtime config). Each call waited for the
lifecycle lock, exceeding PHP's 5 s stream timeout and ultimately the 30 s
`max_execution_time` fatal error seen in `laravel.log`. The helper's own HTTP
readiness probe (5 s) then timed out, retried ten times and declared
`readiness_timeout`.

This is a **lock-contention/self-deadlock loop**, not an APPLYRM2 wire-protocol
defect. Framing, session handling, challenge/response correlation, message
boundaries and pipe modes were inspected and are correct.

## Evidence 4 — migrations are NOT the readiness root cause

- `artisan migrate --force` completed with exit 0 and all 31 migration files
  applied to the disposable datadir (201 datadir files, port 3313 only).
- The very next full start still returned `START_PARTIAL` / Laravel
  `readiness_timeout`.
- `HealthController::__invoke()` returns a fixed JSON payload and does not
  query the database; `/up` is a framework probe.
- The pre-migration `applymate.sessions` error was observed from manual probes
  against an unmigrated disposable DB; it is a separate, real prerequisite gap
  (migrations are not wired into first-run), not the cold-start timeout cause.

## Evidence 5 — STOP_BLOCKED is a consequence, not a separate defect

`activity.rs` treats a missing/stale observation source as unknown:
`activity_laravel_unknown`. Because Laravel never completed readiness, no fresh
Laravel activity observation existed, so `stop_response` correctly refused to
signal children. The helper reported `STOP_BLOCKED` honestly and terminated
nothing. No forced process kill was used to obtain a PASS.

## Root-cause table

| Failure | Proven cause | Evidence | Required correction |
|---|---|---|---|
| Apparent IPC desync / `CHALLENGE_INVALID` / silent response | Protected config handler waited on the orchestrator lifecycle lock held by readiness probing; PHP's non-terminating `fread` loop then hit `max_execution_time` | Client trace (OPEN → REQUEST_SENT → 35 s gap), helper timing logs, `server.rs::canonical_status`, `laravel.log` | Resolve worker URL from `ProcessRegistry` (no lifecycle lock); make PHP pipe reads bounded and fail closed |
| Laravel readiness timeout | Same lock contention during cold start; Laravel boots before the worker exists, so no worker URL is available yet | 10 × `laravel_timeout`, `/up` + `/api/v1/health` timeouts from managed process; manual server `/up` = 200 | Lock-free worker URL; empty pair means "worker not ready", already accepted by `RuntimeConfigClient::validate` |
| `STOP_BLOCKED` | No fresh Laravel activity observation after failed readiness | `activity_laravel_unknown`, `stop` code `STOP_BLOCKED`, zero child termination | No separate code change: correct with successful readiness; verify by live stop |
| Missing migrations (reported candidate) | Real but independent prerequisite gap; not the timeout cause | `migrate` exit 0, then same `START_PARTIAL`; health endpoint does not query DB | Document as separate owner decision; perform on disposable DB only when required |

## Conclusion

The two reported candidates were investigated independently. Missing migrations
was disproven as the cold-start timeout cause. The actual cause is lifecycle-lock
contention inside the protected config pipe, amplified by an unbounded PHP
`fread` retry. `STOP_BLOCKED` follows from the failed readiness. Minimal fixes
are recorded in `Stage-G-IPC-Remediation.md` and
`Stage-G-Laravel-Readiness-Remediation.md`.
