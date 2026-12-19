# Stage 3C-5X-P4-R8-R10 — Targeted Root-Cause Diagnosis

**Date:** 2026-11-24
**Type:** Diagnosis only; no implementation, no acceptance rerun
**Authoritative baseline:** `project-management/reports/Stage-3C-5X-P4-R8-R9-Final-Lifecycle-Acceptance.md`
**Evidence preserved:** `C:\Users\Admin\AppData\Local\Temp\opencode\r9-live-acceptance.out`, `r9-live-acceptance-attempt2.out`, `r9-acceptance-stderr.txt`, and `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state\helper.log`.

---

## 1. Executive verdict

Two blockers were re-examined from existing evidence only.

1. **Laravel readiness blocker — root cause established at the responsible layer.** The first HTTP request reached PHP immediately after the helper verified Laravel process identity, but Laravel spent roughly **11–13 s in pre-provider bootstrap** before it first opened the protected-config named pipe. Once opened, the protected config exchanges themselves took only about **140 ms**. The helper's first `/up` probe therefore received no response headers within its **3 s receive-response timeout** (`laravel_probe.rs:18`, `:139-143`, `:155-163`), and was classified as `laravel_timeout` internally, then reduced to the generic `readiness_failed` code in the Start response (`start_lifecycle.rs:588-591`). The **12 s outer readiness budget was never the binding limit**; this corrects the R9 report's wording at Section 5. The exact internal bootstrap sub-step (Composer autoload, filesystem scans, AV, etc.) is **not logged and remains unconfirmed**.

2. **Stop / `activity_unknown` blocker — root cause established.** The activity file was **not** the cause. Stop calls `ActivitySource::observe()` (`stop_lifecycle.rs:427-445`), which requires fresh HTTP observations from both Laravel and Worker (`control_client.rs:167-189`). The Worker was **never launched** because Start had already failed, so port 8100 had no listener and that required source could not be observed. Any observation error is mapped to `ActivityError::Unknown` and then to the generic reason `activity_unknown` (`activity.rs:114-121`). Laravel was also still slow/occupied after the failed start, so its control request was a plausible additional failure, but the Worker absence alone is sufficient to fail closed. The local JSON file was never read by the helper, was valid on attempt 2, and was only empty on attempt 1 because the excluded health probes created it via `fopen(...,'c+')` without writing a snapshot.

**Shared cause:** Only indirectly. The slow first Laravel response caused Start to fail, which prevented Worker launch and left Laravel occupied; Stop then failed closed because a required activity source was unavailable. The immediate mechanisms are distinct.

---

## 2. Laravel readiness timeline with measured durations

Times are UTC, derived from helper `ts_ms` values and PHP development-server stderr (local wall-clock times in stderr are UTC-6). Attempt 1's PHP stderr was overwritten by attempt 2, so its accept/close pair is taken from the preserved R9 report and historical observation; helper timestamps remain exact.

### Attempt 1 — helper PID 3632

| UTC time | Event | Duration / evidence |
|---|---|---|
| 14:21:43.055 | Laravel `process_created`, port 8080 | `helper.log` |
| 14:21:48.058 | Laravel `process_identity_verified` | 5.003 s after creation (fixed identity-settle window, `start_lifecycle.rs:61`) |
| 14:21:48 | PHP server accepted first HTTP connection | ~same second as identity verification (from preserved R9 evidence) |
| 14:21:51.060 | `readiness_failed code=readiness_failed attempts=1` | **3.002 s** after identity verification; matches the 3 s `timeout_recv_response` |
| 14:21:58.982 | First protected-config `CHALLENGE` on AppKey pipe | **10.924 s after verification**, **7.922 s after readiness already failed** |
| 14:21:59.124 | Protected-config exchange sequence completed | ~142 ms for DB config + current key + previous-key-missing sequence |
| 14:22:05 | PHP first connection closed | ~17 s after accept |
| 14:21:54.078 → 14:21:56.081 | Stop requested → `stop_blocked code=activity_unknown` | 2.003 s |

### Attempt 2 — helper PID 1700

| UTC time | Event | Duration / evidence |
|---|---|---|
| 07:09:06.381 | Laravel `process_created`, port 8080 | `helper.log` |
| 07:09:11.384 | Laravel `process_identity_verified` | 5.003 s after creation |
| 07:09:11 | PHP server accepted first HTTP connection (`127.0.0.1:54081`) | `r9-acceptance-stderr.txt:2` |
| 07:09:14.403 | `readiness_failed code=readiness_failed attempts=1` | **3.019 s** after verification; again the 3 s receive timeout |
| 07:09:24.123 | First protected-config `CHALLENGE` | **12.739 s after verification**, **9.720 s after readiness already failed** |
| 07:09:24.260 | `APP_KEY_PREVIOUS_MISSING`, sequence complete | ~137 ms for all protected-config pipe exchanges |
| 07:09:30 | First PHP connection closed (`54081`) | **19 s** after accept (`r9-acceptance-stderr.txt:3`) |
| 07:09:34 | Direct `GET /api/v1/health` returned HTTP 200 valid JSON | `PARTIAL_HEALTH status=200 ms=9993`, timestamp `2026-11-24T07:09:34+00:00` |
| 07:09:35.902 → 07:09:38.458 | Stop requested → `stop_blocked code=activity_unknown` | 2.556 s |

### Probe contract and observed failure

- First endpoint: `GET /up` (`laravel_probe.rs:27`, `:271-290`). Expected: HTTP 200; redirects and non-200 are rejected. Subsequent lanes require strict `/api/v1/health` JSON, SPA shell containing `<div id="app">`, and manifest-validated assets (`laravel_probe.rs:28-31`, `:293-364`).
- Transport: ureq global 8 s, connect 2 s, **receive-response 3 s**, receive-body 3 s, no redirects (`laravel_probe.rs:17-19`, `:137-145`).
- Actual: TCP was accepted and PHP began work, but no response headers arrived within 3 s. `UreqLaravelTransport` returned `ResponseTimeout` (`laravel_probe.rs:155-163`); lane A mapped it to `LaravelFailure::Timeout` / token `laravel_timeout` (`laravel_probe.rs:284-285`, `:59`). `RegistryReadiness` reduced that to an unhealthy `Readiness::Failed` (`readiness.rs:92-129`); `failure_code()` collapsed all probe failures to the generic `readiness_failed` code (`start_lifecycle.rs:588-591`). No richer token was logged by the helper.
- The request did eventually finish server-side (17 s / 19 s), and a later direct health request returned the exact expected payload. The HTTP status of the original `/up` completion was not logged, so that specific status remains unconfirmed.

---

## 3. Exact Laravel failure cause

### Confirmed chain

1. `public/index.php:6-18` defines the start time, loads `vendor/autoload.php`, loads `bootstrap/app.php`, and calls `handleRequest()`.
2. `bootstrap/providers.php:4-5` registers `RuntimeDatabaseConfigServiceProvider` first, then `RuntimeAppKeyServiceProvider`.
3. `RuntimeDatabaseConfigServiceProvider.php:45` calls `RuntimeConfigClient::fetch()`, which opens `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install-id>` at `RuntimeConfigClient.php:27-37`.
4. `RuntimeAppKeyServiceProvider.php:45-49` then calls `currentKey()` and `previousKey()`, which open the same pipe at `PipeRuntimeAppKeyClient.php:35-45`.
5. Helper log shows the first of these pipe challenges only at **14:21:58.982** / **07:09:24.123**, i.e. after ~11 s / ~13 s of Laravel-side work. The full exchange completed ~140 ms later in the exact provider order above (`runtime_config` → current `app_key` → previous `app_key` missing).

Therefore the consumed time was **before the protected-config pipe calls**, inside PHP request bootstrap up to `RegisterProviders`. It was not protected-config delivery, not MariaDB (already ready and listening before Laravel launch), not an HTTP client read problem, and not a database query: `/up` is Laravel's framework health route (`bootstrap/app.php:18`), and `HealthController::__invoke()` returns a static JSON payload with no SQL. No Laravel log entry exists at either attempt time; the latest application error is 2026-11-23 13:22:48 local, from an unrelated standalone probe.

### Not confirmed

The precise operation within bootstrap that consumed the ~11–13 s (autoload scanning, filesystem/registry I/O, antivirus, PHP opcache/JIT, or another provider/bootstrapper) is not recorded by the existing logs. The 12 s outer budget at `start_lifecycle.rs:58` and `:1158-1190` was not reached; the 3 s transport timeout fired first.

---

## 4. Activity-state lifecycle timeline

| Time / phase | Observation |
|---|---|
| Before attempt 1 | Prior `{"state":"exit_requested","requests":[],"leases":[]}` was moved to `runtime-activity.json.pre-R9-20261123-202115`; real path absent. |
| Attempt 1 probes | `/up` and `/api/v1/health` are explicitly excluded from activity tracking by `TrackRuntimeActivity.php:21-26`; no request count or write is produced by them. |
| After attempt 1 | `runtime-activity.json` existed as **0 bytes**, mtime 20:22:06 local. `RuntimeActivity::readLocked()` creates the file with `fopen($path,'c+')` (`RuntimeActivity.php:35-51`), and an empty/invalid payload is treated in memory as `accepting` at `:49`; `snapshot()` does not write the default back (`:174-214`). This is expected lazy initialization, not malformed state. |
| Before attempt 2 | The 0-byte file was moved to `runtime-activity.json.pre-R9-attempt1-20261124-130847`; real path absent. |
| Attempt 2 partial SPA request | `GET /` is tracked (not excluded). `beginRequest()` at `TrackRuntimeActivity.php:29` created/wrote the file. File created 13:09:31 local, last written 13:09:35 local. |
| After attempt 2 | File content is exactly `{"state":"accepting","requests":[],"leases":[]}`, 47 bytes. Not read-only; ACL permits Modify for Authenticated Users; attribute is Archive. All backups remain present. |
| Helper/Stop | The helper never reads this file. Its only activity observation is HTTP `GET /api/v1/runtime/activity` (`control_client.rs:174-180`, `RuntimeControlController.php:36-41`, `routes/api.php:18`). No direct path/identity validation exists in the helper (`grep` found no `runtime-activity` path in `runtime-manager/`). |

Path consistency: Laravel resolves `config('runtime.activity_path')` with fallback `storage_path('app/runtime-activity.json')` (`RuntimeActivity.php:19-22`); installed `config/runtime.php` has no override populated (`.env` is absent in the installed payload), and the observed file is at exactly that fallback path. File permissions, locking behavior, timestamps, and lifecycle transitions show no evidence of unreadable, stale, or malformed state.

---

## 5. Exact `activity_unknown` cause

```text
stop_lifecycle.rs:427-445   activity.observe() error -> reasons.push(error.code())
control_client.rs:167-189   Laravel activity GET + Worker control GET; any Err -> ActivityError::Unknown
activity.rs:114-121         ActivityError::Unknown.code() == "activity_unknown"
server.rs:1109-1141         production Stop passes HttpControlClient as the ActivitySource
```

- Start returned `running:1` with only `mariadb` in `running` state; there is no `service_launch_requested` for `worker` in either R9 attempt. Therefore port 8100 had no registered listener and `self.worker("/control/status", "GET")` necessarily failed.
- `HttpControlClient::observe()` calls Laravel first, then Worker, and returns `Err(Unknown)` on the **first** failure (`control_client.rs:174-189`). The helper log records `stop_blocked ... code=activity_unknown` but no source-specific diagnostic, so it is not directly logged whether Laravel or Worker was the first failing call. Either path yields the same generic reason; Worker absence is a confirmed sufficient cause.
- `observe_excluding()` exists to treat independently verified stopped roles as Known (`activity.rs:130-140`, used at boundary rechecks in `stop_lifecycle.rs:322-338`), but the **initial** Stop gate uses plain `observe()` with no exclusions. A worker that was never launched is therefore still demanded as a fresh observation.
- The activity file was not missing/malformed at the point of failure on attempt 2, and on attempt 1 its 0-byte state would still have been reported as `accepting` in memory by `snapshot()` had the endpoint responded. The failure is transport/observation-layer fail-closed behavior, not file validation.

---

## 6. Do the two failures share a common cause?

**Partially, but not identically.**

- Common upstream condition: the Laravel process was registered before it was actually warm enough to answer within the helper's bounded probe. Start failed, so Worker was never launched and Stop ran against a partially started runtime with a still-busy Laravel server.
- Blocker 1 immediate cause: Laravel bootstrap latency before protected-config pipe delivery exceeded the 3 s response-header timeout.
- Blocker 2 immediate cause: fail-closed activity aggregation could not obtain all required source observations; the un-launched Worker endpoint is a confirmed unavailable source, and Laravel was also not reliably reachable within its 2 s control-client timeout (`control_client.rs:16`, `:35-41`).
- This is not a single defect and not an activity-file defect.

---

## 7. Confirmed facts versus hypotheses

### Confirmed
- R8 helper preflight was Ready in both attempts; MariaDB started and verified ready before Laravel.
- First `/up` probe failed 3.002 s / 3.019 s after Laravel identity verification, matching the 3 s receive-response timeout.
- First protected-config pipe activity occurred 10.9 s / 12.7 s after verification and completed in ~140 ms.
- Later `/api/v1/health` returned valid expected JSON (HTTP 200) on attempt 2.
- Worker was never launched; Start reported only MariaDB running.
- Stop returned `activity_unknown` in both attempts and no service shutdown was attempted.
- Activity file was valid `accepting` after attempt 2; no helper code reads it directly.
- No application SQL error, Laravel exception, or config-cache error was logged at either attempt time.

### Hypotheses / unconfirmed
- Which specific bootstrap operation (autoload, filesystem, AV, opcache, etc.) caused the ~11–13 s pre-pipe delay.
- Whether the first `/up` request's eventual HTTP status was 200 (only its connection close is logged).
- Which activity endpoint (Laravel or Worker) produced the first `Err` passed to `ActivityError::Unknown`.
- Whether a historical file lock was held during the Stop window; current metadata shows a writable file and no residual lock state can be observed after the fact.

---

## 8. Smallest proposed corrections (description only — not implemented)

1. **Readiness:** Make the launched Laravel process reach a booted state before the helper starts its readiness clock / records `process_identity_verified`. A single internal warm-up request performed as part of service launch (still using the protected pipe and without weakening identity checks) would let the first external `/up` probe be answered within the existing 3 s/12 s budgets. Do not change timeout constants or readiness semantics as the primary fix.
2. **Stop:** At the initial Stop gate, use the already available process-identity evidence to exclude services that were independently verified as never started/already stopped (here, Worker) via the `observe_excluding()` path, while still requiring a fresh, successful Laravel activity observation. Emit source-specific reason codes instead of collapsing every transport failure to `activity_unknown`. This preserves the fail-closed gate; it only avoids demanding an observation from a service the helper knows was never launched.

---

## 9. Remaining evidence required before implementation

- Per-phase monotonic timing inside Laravel bootstrap (`public/index.php`, autoload, each bootstrapper, each provider, first route) to identify the exact ~11–13 s consumer. Must remain secret-free.
- Preserve separate PHP stderr/access logs per attempt, including HTTP status for the completed `/up` response.
- Add non-secret helper diagnostics that retain the Laravel probe token (`laravel_timeout`) and the failing activity source before mapping to generic codes.
- Confirm protected-pipe call timing with command-labelled events (`runtime_config`, `app_key` slot) rather than anonymous `CHALLENGE`/`OK`.
- After any proposed correction, one bounded acceptance run must re-establish full Start → Smoke → Graceful Stop evidence; none was performed for this diagnosis.

---

## 10. Safety confirmation

This task was read-only apart from creating this report. No source file, harness file, credential, DPAPI store, environment file, database record, queue job, activity-state file, log, backup, or runtime file was created, modified, renamed, or deleted by this diagnosis. No service was started or stopped; no process was terminated; no Runtime Manager Stop was retried. No rebuild, reinstall, provisioning, XAMPP/unrelated-service change, Git staging/commit/push/reset, or Tauri integration occurred. Final read-only check: Git working tree remained 93 entries with 0 staged, and the activity file remained the 47-byte `accepting` snapshot described above.
