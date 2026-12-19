# Stage 3C-4F — MariaDB & Laravel Readiness Probe Design Audit

Status: **READ-ONLY AUDIT AND DESIGN PROPOSAL ONLY**. No probe was implemented, no dependency added, no endpoint called, no database contacted. This document is the only new file. WorkerHealthProbe is not rewritten or weakened by this proposal.

## 1. Current architecture findings

| Component | Verified current state |
|---|---|
| `identity.rs` | `ProcessIdentity` v3: PID, canonical executable path, start FILETIME, UTF-16LE command-line hash, role, expected port, advisory parent PID. No PID-only authorization. |
| `process_registry.rs` | `verify_for_action(role)` performs fresh process + loopback listener inspection; returns identifier-free `Verified`, `NotRegistered`, `Stale`, `Mismatched`, `Ambiguous`. |
| `readiness.rs` | `HealthProbe::probe(role, port) -> HealthEvidence`. `RegistryReadiness::classify()` calls verification first and consults health only after `Verified` with matching port. `ready = Verified && Healthy`. `HelperReadiness` uses `HelperHealthProbe`. |
| `worker_probe.rs` | `WorkerHealthProbe` targets `http://127.0.0.1:<port>/health/ready`, sends `X-WORKER-TOKEN`, redirects disabled, 5 s global / 2 s connect / 3 s response / 3 s body timeouts, 2048-byte body cap, strict five-field JSON parser, fixed failure tokens, mockable `WorkerHttpTransport` and `SecretProvider`. `NoSecretProvider` fails closed. |
| `HelperHealthProbe` | Dispatches Python Worker to `WorkerHealthProbe`; MariaDB and Laravel currently return fixed `production_probe_unavailable`. |
| `orchestration.rs` | `HelperOrchestrator` is the only lifecycle state owner. `LifecycleStatus` carries identifier-free progress and readiness. Status reads do not mutate state. |
| `startup_plan.rs` / `port_alloc.rs` | Approved order MariaDB → Laravel → Python Worker; ranges 3307–3317, 8080–8090, 8100–8110. Plans hold advisory reservations; recovery/quarantine IDs stay private. |
| `runtime_state.rs` | Schema v2, secret-free, read-only from the helper today; not a lifecycle or identity owner. |
| `server.rs` | APPLYRM2 auth/session/replay/frame bounds unchanged; `start`/`stop` remain `NOT_IMPLEMENTED`; status contains no private identifiers. |
| `Cargo.toml` / `Cargo.lock` | Only added dependency is `ureq 3.1.4` with `default-features = false` (HTTP-only, no TLS/async). |

### Canonical backend facts (`backend/` treated as the application source)

- `backend/bootstrap/app.php`: framework health route `GET /up`; API `GET /api/v1/health`; trusted hosts `^127\.0\.0\.1$` and `^localhost$`, subdomains disabled; `EnforceTrustedHost` forces eager validation. **TrustHosts is inactive when `APP_ENV=local`**, and `backend/.env.example` sets `APP_ENV=local` — packaged runtime must use a non-local value (open decision).
- `backend/app/Http/Controllers/Api\V1\HealthController.php`: returns `success=true`, `app=ApplyMate`, `version=1.0.0`, `status=healthy`, ISO-8601 `timestamp`. It performs **no DB or dependency check**.
- `backend/routes/web.php`: `GET /` renders `app.blade.php` with `Cache-Control: no-store`; fallback serves the SPA shell for client routes while excluding `api/*`, `build/*`, `assets/*`, etc.
- `backend/resources/views/app.blade.php`: uses `@vite(['resources/css/app.css','resources/js/app.js'])` when `public/build/manifest.json` exists; otherwise renders an "assets not built" message.
- `backend/public/build/manifest.json` and hashed assets exist (including `assets/app-BzKAfN5L.js` ~176 KB and `assets/app-CCgLNn7u.css` ~28 KB). The legacy root tree is **not** used as application source.
- `backend/config/database.php`: mysql/mariadb driver, defaults `DB_HOST=127.0.0.1`, `DB_PORT=3306`, `DB_DATABASE=laravel`, `DB_USERNAME=root`; `backend/.env.example` uses `DB_DATABASE=applymate`, `DB_USERNAME=root`, empty password — unsuitable for production and must not be reused for probe credentials.
- No MariaDB config files (`*.cnf`/`*.ini`) exist in the repository; the R3C spec only defines an intended runtime directory layout.

## 2. MariaDB probe design

New `MariaDbHealthProbe<DbTransport, DbSecrets>` implementing `HealthProbe`, dispatched by `HelperHealthProbe` for `ServiceRole::MariaDb`.

Sequence (fresh on every call):

1. `RegistryReadiness::classify()` has already verified the MariaDB process identity and loopback listener ownership at the verified port. The probe itself never selects a port or host.
2. Open a TCP connection only to `127.0.0.1:<verified_port>`. No DNS, hostname, external address, or config-supplied port override.
3. Authenticate with a **dedicated least-privilege probe account** supplied by a typed secret provider. Never `root`, never an empty password, never the Laravel app account.
4. Execute harmless `SELECT 1`, then a bounded identity query such as `SELECT DATABASE(), VERSION()` (or equivalent configured identity columns). Validate expected database name and server/version token from non-secret policy config.
5. Close the connection and return `HealthEvidence::Healthy` only if all checks pass; otherwise a fixed token:
   `db_credential_unavailable`, `db_connect_timeout`, `db_query_timeout`, `db_auth_failed`, `db_query_failed`, `db_identity_mismatch`, `db_response_invalid`.
6. Bounds: connect 2 s, query 2 s, overall 5 s. No retries inside the probe; orchestration retries are separate caller decisions.

The probe performs no lifecycle, registry, reservation, or state mutation. It never returns raw SQL errors, host strings, usernames, or database names to IPC/status.

## 3. Laravel probe design

New `LaravelHealthProbe<HttpTransport>` implementing `HealthProbe`, dispatched for `ServiceRole::Laravel`. It reuses the same loopback HTTP transport pattern as the Worker probe (no new HTTP dependency) without modifying Worker behavior.

Sequence:

1. Verification precondition as above; target only `http://127.0.0.1:<verified_port>`.
2. Send `Host: 127.0.0.1` exactly (no port, no external host). Redirects disabled (`max_redirects(0)`); any 3xx is rejected.
3. `GET /up` — require HTTP 200. 503 means maintenance mode; any non-200 is not ready.
4. `GET /api/v1/health` — require HTTP 200 and strict JSON with `success` true, `app == "ApplyMate"`, `version == expected`, `status == "healthy"`, parseable ISO-8601 `timestamp`. Reject HTML, partial JSON, wrong values, extra error fields.
5. `GET /` — require HTTP 200 HTML containing `<div id="app">` and `@vite` asset references for `resources/css/app.css` and `resources/js/app.js`.
6. Resolve expected asset paths from `backend/public/build/manifest.json` at configuration load (not per probe) and require the referenced JS and CSS paths to return HTTP 200 with expected content type. Read only a bounded prefix; do not download full assets.
7. Bounded timeouts: connect 2 s, response 3 s, control-body cap 8 KiB, asset-prefix cap 64 KiB, overall 8 s.

Fixed failure tokens: `laravel_credential_not_applicable`, `laravel_connect_timeout`, `laravel_response_timeout`, `laravel_http_401`, `laravel_http_status`, `laravel_redirect_rejected`, `laravel_maintenance`, `laravel_response_malformed`, `laravel_app_mismatch`, `laravel_version_mismatch`, `laravel_asset_missing`, `laravel_host_rejected`.

No response body is exposed through IPC/status. An HTTP response from an unverified process is never consulted.

## 4. Credential and secret-provider boundary

- Reuse/extend the existing `SecretProvider` trait with a dedicated method or a separate typed `DbSecretProvider` returning a record that includes username, database name, expected identity token and a password reference. Keep the password as an opaque reference until the DB client call; never clone it into status, errors, or logs.
- No DPAPI, Credential Manager, secret generation, or production provisioning in this stage. `NoDbSecrets` (or equivalent) fails closed.
- The Laravel probe requires no secret; its existing endpoint is unauthenticated by design.
- Worker token handling stays exactly as implemented.
- No credential in argv, environment, IPC payloads, status output, logs, `.env`, XAMPP configuration, or runtime-state files.

## 5. Combined readiness rules

- `HelperHealthProbe` dispatches all three roles; MariaDB and Laravel probes, once implemented, plug into the same `HealthProbe` seam.
- `RegistryReadiness` requires fresh `Verified` identity **and** `Healthy` evidence per service. A port reservation or a single HTTP/DB success never produces readiness.
- Overall `ready = true` requires lifecycle `Ready`, complete `StartupProgress`, and all three `ServiceReadiness::ready == true`. A Worker success alone never produces overall Ready; MariaDB or Laravel success alone never does either.
- `HelperOrchestrator` remains the only lifecycle state owner and the only component that advances lifecycle state. Probes remain read-only evidence sources.
- Recovery/quarantine ownership and retryable cleanup are unchanged.

## 6. Security and failure analysis

- **PID reuse / identity change**: start-filetime + canonical path + command hash + listener owner rechecked every call; mismatch yields `Mismatched`/`Ambiguous`, no probe.
- **Listener ownership change between verification and connection**: registry checks listener immediately before health; a race remains possible (TOCTOU) — see below.
- **Port reassignment / race**: allocator reservations are advisory only; a bind race can still occur. Probe targets only the verified port and rejects a listener owned by another PID.
- **Credential exposure**: dedicated account, opaque secret reference, no argv/env/IPC/logs/status; fixed error tokens.
- **Connection/query timeouts**: bounded per stage and overall; timeouts fail closed and never retry automatically.
- **HTTP redirects / hostile Host**: max_redirects 0, 3xx rejected, fixed `Host: 127.0.0.1`, eager Laravel host enforcement requires non-local `APP_ENV`.
- **Oversized/malformed responses**: hard body/prefix caps and strict parsers; unknown JSON fields and nested values rejected where applicable.
- **Stale evidence**: no caching of health or verification results; every readiness decision re-probes.
- **Partial startup/shutdown**: failures leave plan/recovery/quarantine ownership intact; cleanup uses existing exact-ID APIs only; no automatic restart.
- **Helper restart**: new session; old IPC sessions rejected; state schema validated; no Job Object or persisted PID is trusted as ownership.
- **APPLYRM2**: authentication, per-helper session, nonce replay cache and 4096-byte frame bound unchanged; no new commands.
- **Irreducible TOCTOU**: verification and probing are separate OS observations. A process can exit, be replaced, or transfer a listener between them. This design cannot eliminate that window; future process-control code must revalidate immediately before each action. Health evidence is never an authorization token.

## 7. Exact proposed source files for a future implementation stage

New: `src/db_probe.rs`, `src/laravel_probe.rs`, `src/loopback_http.rs` (shared transport without changing Worker semantics), `src/probe_config.rs`, `src/db_secret_provider.rs`.

Modified: `src/worker_probe.rs` (only to share the transport trait/config types, preserving all Worker tests), `src/readiness.rs` (dispatch), `src/server.rs` (production wiring), `src/lib.rs` (modules), `Cargo.toml`/`Cargo.lock` (only if a DB client crate is approved).

No changes proposed to Laravel, Worker Python, `.env`, XAMPP, runtime-state files, IPC protocol, or lifecycle ownership.

## 8. Required tests

- MariaDB: verified success; missing identity; PID reuse; listener mismatch; missing/insecure credentials; auth failure; query failure; DB identity mismatch; connect timeout; query timeout; malformed result; no credential in logs/errors; no lifecycle mutation.
- Laravel: verified success; each endpoint failure (503, 400 host rejection, 401, 500, redirect); malformed JSON; wrong app/version; missing `<div id="app">`; missing/incorrect asset; malformed timestamp; oversized body; no response from unverified process; no lifecycle mutation.
- Combined: Worker-only readiness does not produce overall Ready; MariaDB-only and Laravel-only do not; all three valid does; status remains identifier-free; APPLYRM2 auth/replay still green.

All tests must use mock DB/HTTP transports and synthetic process/listener evidence. No real services or network.

## 9. Dependency recommendations (not applied)

- HTTP: reuse the already-approved `ureq 3.1.4` (HTTP-only). No new HTTP dependency.
- Database: a MySQL/MariaDB client crate is required for an authenticated `SELECT 1`; no such crate is present or approved. Recommend selecting and approving one exact-pinned, minimal, synchronous pure-Rust client in the implementation stage. Do **not** implement a custom database wire protocol.
- No async runtime, no TLS, no compression, no new IPC dependencies.

## 10. Open decisions requiring user approval

1. Approve a specific MariaDB/MySQL client crate and exact version.
2. Define the DbSecretProvider shape and the future protected provisioning path (DPAPI/Credential Manager deferred).
3. Confirm non-local `APP_ENV` for the packaged Laravel runtime so TrustedHost enforcement is active.
4. Confirm `backend/public/build` is the canonical SPA asset source and the asset-verification strategy (manifest + bounded prefix).
5. Confirm expected MariaDB identity tokens (database name, version/server identity) and the least-privilege account policy.
6. Confirm timeout values (proposed 2/2/5 s MariaDB; 2/3/8 s Laravel).
7. Confirm that queue/scheduler services remain out of scope for readiness.
8. Confirm no health caching as authority.

## 11. Audit-only confirmation

- No source file was modified; no Cargo dependency added; no Laravel, Worker, config, `.env`, `.qodo`, XAMPP, runtime-state or queue file touched.
- No process/service launched, stopped, adopted or terminated; no HTTP request or database connection made.
- No IPC or APPLYRM2 behavior changed; nothing staged, committed or pushed.

## 12. Git status

Baseline before this document: **0 staged**, **13 modified**, **82 untracked**. After creating this document: **0 staged**, **13 modified**, **83 untracked** (the new audit document). `git status --porcelain` is otherwise unchanged.
