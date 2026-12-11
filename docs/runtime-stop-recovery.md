# Runtime Stop Recovery (STOP_BLOCKED / activity_not_clear)

The Runtime Manager refuses to stop while dashboard or work activity is
possibly in progress. That refusal is deliberate and fail-closed: no false
"stopped" success is ever reported while a session might still be active.

## Symptoms

- In-app **Stop** returns `STOP_BLOCKED` with reasons such as
  `dashboard_sessions_active`, or the pipe client exits 3 with
  `STOP_BLOCKED` / `activity_not_clear`.
- **Start** may return `START_BLOCKED` when the runtime is already ready —
  that is expected idempotence, not an error.

## Recovery paths (in order)

1. **Log out of the dashboard, then Stop again.**
   Logout releases the dashboard lease immediately
   (`POST /api/v1/runtime/session/release`). With no active leases,
   requests, or in-flight work, Stop proceeds through the normal drain.

2. **Window was killed/crashed (stale lease).**
   If the shell window was closed abruptly, its final lease release may
   not have completed. The orphaned lease expires into `unknown` and
   blocks Stop fail-closed. Since the T-2 fix, `RuntimeActivity::snapshot()`
   prunes evidence that has been expired for at least 3× its TTL
   (dashboard leases: `runtime.lease_ttl_seconds`, default 60s → pruned
   ≈3 minutes after expiry; commands: `command_activity_ttl_seconds`,
   default 30s → ≈90 seconds after expiry). Wait for the grace window,
   then retry Stop — no restart required.
   Within the grace window the block is intentional: a still-alive
   dashboard heartbeats every ~20s and is never pruned.

3. **Immediate recovery via restart.**
   Restarting the managed runtime (Runtime Status → Start after a stop,
   or a fresh `first-run-complete`) begins a new start generation.
   `RuntimeActivity::refreshStartGeneration()` then clears the previous
   generation's leases/requests/commands atomically on the first request.
   Use this only when waiting out the grace window is not acceptable.

## Do not

- Do not edit the activity store file (`runtime-activity.json`) by hand —
  it is lock-guarded and its "unknown" state is a safety feature.
- Do not kill the Runtime Manager helper or services as a substitute for
  Stop; use the supported channels (in-app Stop, pipe client `stop`, or
  the orchestrator `stop`) so in-flight work drains gracefully.
- Do not treat `START_BLOCKED`/`STOP_BLOCKED` as corruption — check the
  reason codes first (`runtime_status` / `/runtime` page shows them).
