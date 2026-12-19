# Stage 3C-4D — Production Readiness Probe Design Audit

Status: **DESIGN AND AUDIT ONLY**. No probe was executed, no endpoint was called, no database was contacted, and no source file was modified. This document is the only new file.

## 1. Source audit findings

### 1.1 Runtime-manager source

| File | Verified current state |
|---|---|
| `readiness.rs` | `HealthEvidence::{Healthy, Unhealthy(String)}`, `HealthProbe::probe(role, port)`. `NoHealthProbe` always returns `Unhealthy("health_probe_unavailable")`. `RegistryReadiness::classify()` calls `ProcessRegistry::verify_for_action()` first and consults health **only** when verification is `Verified` and the verified port matches. `ready = Verified && Healthy`. `HelperReadiness = RegistryReadiness<SystemProcessInspector, SystemListenerInspector, NoHealthProbe>`. |
| `process_registry.rs` | Fresh verification via `verify_for_action()`; classifications `Verified`, `NotRegistered`, `Stale`, `Mismatched`, `Ambiguous`. No PID/path/hash exposed in results. Exact `register`/`replace`/`remove` semantics. |
| `orchestration.rs` | One canonical `LifecycleStateMachine`. `LifecycleStatus` carries identifier-free `ReadinessReport` with per-service `verification`, `health`, `registered`, `ready`. Status reads do not mutate lifecycle state. |
| `server.rs` | Status/health read a detached snapshot; `start`/`stop` remain `NOT_IMPLEMENTED`; APPLYRM2 auth/session/replay/frame bounds unchanged. Status JSON contains no PID, path, hash, token, session, reservation, recovery or quarantine ID. |
| `identity.rs` | `ProcessIdentity` schema v3; all fields required; pivot on PID + path + start FILETIME + command hash. Parent PID advisory. |
| `inspect.rs`, `adoption.rs` | Read-only live process inspection and classifier; `VerifiedRunning` requires loopback listener ownership by the same PID. |
| 4A audit doc | Mandates: no PID-only action, pinned executables, reverse-order graceful shutdown, no forced termination without separate approval, one canonical lifecycle owner. |

Conclusion: the **precondition chain is already correct** — identity verification precedes health, and health alone cannot produce readiness. What is missing is a real, safe `HealthProbe` implementation and a secret/config source.

### 1.2 Canonical health endpoints (read-only inspection)

- **Laravel** (`backend/bootstrap/app.php`): framework health route `health: '/up'`; `Route::get('/v1/health', HealthController::class)` under `/api` prefix. `HealthController` returns static JSON: `success=true`, `app=ApplyMate`, `version=1.0.0`, `status=healthy`, `timestamp` (ISO-8601). It performs **no database or dependency check**.
- `backend/app/Http/Middleware/EnforceTrustedHost.php` forces host validation; `bootstrap/app.php` trusts only `127.0.0.1` and `localhost`, subdomains disabled. This is active **only when `APP_ENV` is not `local`** (spec blocker: production `APP_ENV` still undecided).
- PHP built-in server's `/up` returns 200 while up and 503 during maintenance; it is a framework endpoint, not a custom route.
- **Python Worker** (`worker/main.py`): `GET /health` is **unauthenticated** and returns `status=ok`, `worker=applymate-browser`, `version=1.1.0`, `uptime_seconds`. `WORKER_TOKEN` (default `"change-me"`) is checked only on `POST /tasks` via `X-WORKER-TOKEN`. Therefore the current `/health` **cannot** be described as an authenticated endpoint.
- Asset layout: `backend/public/build/manifest.json` and `frontend/dist/index.html` exist; the R3C spec records divergent build inventories. The packaged runtime must use one canonical build (open decision).

No source in either project was modified.

## 2. MariaDB probe design

Precondition: `verify_for_action(MariaDbServer)` is `Verified` on the expected loopback port (listener owner already matched).

Probe steps:

1. Open a TCP connection to `127.0.0.1:<expected_port>` only; no DNS, no hostname, no redirect.
2. Authenticate using a dedicated least-privilege local probe account from the isolated runtime configuration.
3. Execute a harmless `SELECT 1`, then verify expected database identity, for example compare configured database name and server version token against `SELECT DATABASE(), VERSION()`. Reject mismatch.
4. Close the connection; map every outcome to a typed failure class (§7).

Credential handling:

- Credentials come from a current-user-only runtime config directory created with the existing `win::create_private_dir` / `create_private_file` DACL helpers. They are **never** command-line arguments (visible in Process Explorer/WMI), never environment variables inherited broadly, never in IPC/status, and never in log lines.
- Recommended at-rest protection: Windows DPAPI (`CryptProtectData`) or the OS credential store; decrypt in memory only for the probe and zeroize after use.
- Use a dedicated account with no rights beyond connecting and reading the probe metadata; do not reuse the application DB account.
- If a MySQL/MariaDB Rust client dependency is required, adding it needs explicit dependency approval (no dependency is added by this audit).

Bounds: connect 2 s, query 2 s, total 5 s. No credential appears in any error string.

Do not use `mysqladmin ping` alone: it can report reachability even when authentication failed.

## 3. Laravel probe design

Precondition: `verify_for_action(LaravelListener)` is `Verified` on the expected loopback port.

Required checks, in order:

1. `GET http://127.0.0.1:<port>/up` with `Host: 127.0.0.1`. Require HTTP 200; 503 means maintenance mode → not ready. Reject redirects and any non-loopback location.
2. `GET http://127.0.0.1:<port>/api/v1/health` with the same Host. Require 200 and strict JSON match: `success == true`, `app == "ApplyMate"`, `version == "1.0.0"`, `status == "healthy"`, and a parseable ISO-8601 `timestamp`. Reject HTML, partial JSON, extra error fields, wrong app/version, or any non-2xx status.
3. `GET /` (SPA entry) with the same Host. Require 200 HTML containing the expected application root element and references to built assets.
4. Resolve required asset paths from the canonical build manifest (for example `backend/public/build/manifest.json`) and verify at least one required JS and one required CSS asset return 200 with an expected content type. Do not download unbounded payloads.

Host policy: send exactly `127.0.0.1`; never a dynamic or external host. Rely on `EnforceTrustedHost` plus a non-local `APP_ENV`. A 400 response indicates host rejection and fails closed.

Bounds: connect 2 s, per-response 3 s, total sequence 8 s. No cookies, tokens or authorization headers are sent.

No false readiness: a process that listens but returns an error page, wrong version, missing assets, or maintenance status is `Unhealthy`, never `Ready`.

## 4. Python Worker probe design

Precondition: `verify_for_action(PythonWorker)` is `Verified` on the expected loopback port.

Current source limitation: `GET /health` is unauthenticated. Design requirement:

1. Add an authenticated readiness endpoint (recommended: `GET /health/ready`) in the **worker project**, requiring `X-WORKER-TOKEN` and rejecting the default `"change-me"`. This is a source change to another project and requires explicit approval; it is **not** done here.
2. Until that endpoint exists, the production probe must return `Unhealthy("worker_health_auth_unavailable")`; it must never treat the current unauthenticated `/health` as sufficient.
3. When available: send `X-WORKER-TOKEN` from the isolated runtime secret store, over loopback only, with `Host: 127.0.0.1`.
4. Validate response: `status == "ok"`, `worker == "applymate-browser"`, `version == expected pinned version`, `uptime_seconds` a non-negative integer. Reject role or version mismatch.
5. Compare the token using constant-time equality on the helper side where applicable. Never place the token in a URL, log, error message, status field, or IPC response.

Bounds: connect 2 s, response 3 s, total 5 s. No redirects.

## 5. Shared probe architecture

- Keep the existing `HealthProbe` seam. Add a production implementation (e.g. `ProductionHealthProbe`) that owns only non-secret configuration handles plus secret references, and performs bounded loopback I/O.
- Improve `HealthEvidence` to carry a typed `ProbeFailure` classification token instead of a free-form string; reduce it to `HealthClass::{Healthy, Unhealthy}` before it reaches `LifecycleStatus`.
- Probe order and combination remain exactly as implemented: `RegistryReadiness::classify()` verifies first, then probes, then sets `ready`. Health evidence never authorizes readiness by itself.
- All probes: loopback only, no DNS, no redirects, bounded timeouts, typed non-sensitive results, fail closed, no lifecycle mutation, no registry mutation, no reservation change.
- Probes are synchronous with explicit timeouts; no new async runtime or heavy dependency is assumed.
- Readiness caching: not authorized. Fresh verification and fresh health probing on each readiness decision. Any caching would need explicit approval and must be diagnostics-only.

## 6. Credential and secret-handling design

- One isolated runtime config directory under user data, created with current-user-only DACL via existing `win` helpers. Never the user's `.env`, never XAMPP configuration.
- Secrets: MariaDB probe password, worker token, expected version/config tokens. Generated at provisioning, stored protected (DPAPI/credential store recommended), decrypted only in memory for the probe.
- Least privilege: dedicated DB account; worker token scoped to health/tasks only.
- Logging: extend `logging::redact` with DB/worker token patterns; log classification tokens only (for example `db_auth_failed`), never values. Error messages returned to IPC are fixed classification strings.
- No secret appears in argv, environment inherited by children, IPC `status`/`health`, or `Response::data`.

## 7. Failure classification matrix

| Failure class | Source | Readiness effect | IPC exposure |
|---|---|---|---|
| `identity_unverified` | registry `Stale`/`Mismatched`/`Ambiguous`/`NotRegistered` | Unhealthy path not entered; `ready=false` | `verification` class only |
| `port_not_listening` | listener inspection | not ready | class token |
| `connection_refused` / `timeout` | probe transport | not ready | class token |
| `host_rejected` | Laravel 400 from host enforcement | not ready | class token |
| `http_status` | non-2xx from endpoint | not ready | class token |
| `response_schema` | JSON/shape/version/app mismatch | not ready | class token |
| `maintenance_mode` | `/up` 503 | not ready | class token |
| `asset_missing` | SPA entry/asset failure | not ready | class token |
| `db_auth_failed` / `db_query_failed` / `db_identity_mismatch` | MariaDB probe | not ready | class token |
| `worker_auth_unavailable` / `token_mismatch` / `worker_version_mismatch` | Worker probe | not ready | class token |
| `ambiguous` | any uncertainty or inspection error | fail closed | class token |

No PID, executable path, hash, credential, token or raw HTTP body is exposed.

## 8. Timeout and retry recommendations (require approval)

| Probe | Connect | Response/query | Total | Retries |
|---|---|---|---|---|
| MariaDB | 2 s | 2 s | 5 s | 2 retries, 250/500 ms backoff |
| Laravel | 2 s | 3 s per request | 8 s | 2 retries for transport errors only |
| Worker | 2 s | 3 s | 5 s | 2 retries for transport errors only |

Do not retry schema/version/auth mismatches — they are deterministic failures. Re-run full identity verification on every retry. No automatic restart of any service. These values are recommendations, not approved decisions.

## 9. Security threat analysis

- **Port hijack / stale listener**: registry verifies loopback listener owner before any probe; probe targets only the verified port.
- **DNS rebinding / Host header abuse**: numeric loopback address, fixed `Host: 127.0.0.1`, no redirects, TrustedHost enforcement requires non-local `APP_ENV`.
- **Credential leakage**: never argv/env/IPC/logs; DPAPI at rest; redaction extended; constant-time comparison for worker token.
- **False health from static endpoint**: strict schema/version/timestamp validation, SPA asset checks, DB query for MariaDB.
- **TOCTOU**: identity + listener + health can change after inspection; future process-control code must revalidate immediately before any action. Health results are never cached as authority.
- **Unauthenticated worker health**: explicit blocker until an authenticated endpoint is approved and implemented.
- **Malicious version/role response**: validate pinned worker version and Laravel app/version tokens.
- **Log injection**: raw probe bodies are never logged; only fixed classification tokens.
- **Queue jobs**: no probe reads or processes jobs; queue remains out of scope.

## 10. Exact future files expected to change

New (proposed): `src/probes/mod.rs`, `src/probes/mariadb.rs`, `src/probes/laravel.rs`, `src/probes/worker.rs`, `src/health_config.rs` (secret references), `src/probe_failure.rs` (typed tokens).

Modified: `src/readiness.rs` (production `HealthProbe`), `src/orchestration.rs` (typed failure tokens in readiness report), `src/server.rs` (any new status tokens), `src/logging.rs` (redaction patterns), `src/lib.rs`, `Cargo.toml` (DB/HTTP client dependencies — approval required).

External project change requiring separate approval: `worker/main.py` (authenticated readiness endpoint) and runtime config templates. Laravel source should **not** need changes; use existing `/up`, `/api/v1/health`, `/`, and build manifest.

Must remain unchanged: IPC authentication/session/replay/frame bounds, `start`/`stop` `NOT_IMPLEMENTED`, canonical lifecycle owner, private recovery/quarantine/reservation IDs.

## 11. Unresolved decisions requiring explicit approval

1. MariaDB credential mechanism: DPAPI/credential store vs protected option file, and which local account.
2. Approval of a MySQL/MariaDB client dependency and an HTTP client dependency.
3. Adding an authenticated worker health endpoint (`/health/ready`) and rejecting the `"change-me"` default.
4. Pinned expected worker version and Laravel app/version tokens used for validation.
5. Canonical SPA asset source (`backend/public/build` vs `frontend/dist`) given the recorded divergence.
6. Production `APP_ENV` (non-local) so TrustedHost enforcement is active.
7. Exact timeout and retry values (§8).
8. Whether any health caching is permitted (recommended: none for authorization).
9. Secret storage location and rotation policy.
10. Whether Laravel `/api/v1/health` should be extended to include DB/queue checks (recommended: no; keep static and use dedicated MariaDB probe).

## 12. Recommended implementation sequence

1. Obtain approvals in §11.
2. Add typed `ProbeFailure` tokens and `HealthConfig`/secret loading with DACL + DPAPI handling; unit-test redaction.
3. Implement MariaDB probe with a mockable transport trait; no real connection in early tests.
4. Implement Laravel probe (`/up`, `/api/v1/health`, `/`, assets) with a mockable HTTP trait.
5. Implement Worker probe after the authenticated endpoint is approved; keep `Unhealthy` until then.
6. Wire `ProductionHealthProbe` into `HelperReadiness`; keep registry verification as the unconditional first step.
7. Update status classification tokens and logging redaction; keep IPC read-only.
8. Validate with isolated mock transports, then with disposable local services only under a separate approval.
9. Do not begin process control, packaging, or Stage 3C-4E.

## 13. Audit-only confirmation

- No source file was modified; no Laravel or Worker source was modified; this document is the only created file.
- No process/service was launched, stopped, restarted, adopted, or terminated.
- No HTTP request was sent and no database connection was made.
- No queue job, `.env`, `.qodo`, XAMPP configuration, runtime-state file, Windows setting, or dependency was accessed or modified.
- No IPC command or authentication behavior changed. Nothing was staged, committed, or pushed.
