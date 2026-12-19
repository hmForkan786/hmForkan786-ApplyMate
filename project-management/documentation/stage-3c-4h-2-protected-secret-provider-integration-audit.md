# Stage 3C-4H-2 — Protected Secret Provider Integration Audit

Status: **STRICTLY READ-ONLY**. No provider integration, provisioning, rotation, Worker change, IPC change, or secret access was performed. This document is the only new file.

## 1. Existing implementation findings

### Secret storage foundation (already implemented)

- `protected_secret.rs`: DPAPI CurrentUser protect/unprotect, versioned envelope (`v`, `kind`, `alg`, `install_id`, `revision`, payload), strict validation, current-user DACL, reparse-point rejection, hidden same-directory temp file, `FlushFileBuffers`, `MoveFileExW(REPLACE_EXISTING|WRITE_THROUGH)`, fixed error tokens, redacted `Debug`. `create()` refuses an existing destination; `replace()` requires an existing valid record.
- `runtime_secrets.rs`: typed facade with `load_worker_token`, `load_db_probe_password`, `create_*`, `put_*`. `system()` uses `%APPDATA%\ApplyMate\runtime-state\secrets`. It has **no generation, provisioning, CLI, or IPC entry point**.
- `win.rs`: `protect_current_user`, `unprotect_current_user`, `flush_file`, `is_reparse_point`, `atomic_replace`, DACL and private file/dir helpers.

### Existing provider interfaces and callers (still fail closed)

- `SecretProvider::worker_token() -> Option<String>`; `NoSecretProvider` returns `None`. Called by `WorkerHealthProbe::probe_worker`, which sends the token only in `X-WORKER-TOKEN` over loopback `/health/ready`.
- `DbSecretProvider::db_probe_secret() -> Option<DbProbeSecret>`; `NoDbSecrets` returns `None`. Called by `DbHealthProbe::probe_mariadb`; `DbProbeSecret` validates forbidden usernames, non-empty password/database/identity, redacts `Debug`, and password access is `pub(crate)`.
- `HelperHealthProbe::production()` in `worker_probe.rs` constructs `UreqWorkerTransport + NoSecretProvider`, `MysqlDbTransport + NoDbSecrets`, and `UreqLaravelTransport + FileManifestProvider`. It is the only production composition used by `server.rs` through `HelperReadiness`.
- `HelperOrchestrator` is the sole lifecycle owner; status snapshots are identifier-free; APPLYRM2 token/session/replay/frame bounds unchanged; `start`/`stop` remain `NOT_IMPLEMENTED`.
- `main.rs` has only `provision` (control token) and `serve` commands — no secret command.
- Worker Python currently loads `WORKER_TOKEN` from environment (`os.getenv` after `load_dotenv`) and fails closed on missing/placeholder values. `.env.example` documents no default token.

**Conclusion:** the storage foundation exists, but no production provider reads it and the Worker still uses environment-based configuration. Provider integration is genuinely not present.

## 2. Worker token integration design

### Preferred path: direct protected-file read by the Worker

1. Runtime Manager loads the protected worker token through a future `ProtectedWorkerSecrets` implementing the existing `SecretProvider`, using `RuntimeSecrets::load_worker_token(install_id)`. Missing/corrupt → `None` → Worker readiness fails closed.
2. The Python Worker is changed (separate approval) to read the **same** DPAPI-protected blob from the well-known per-user secrets directory and unprotect it with CurrentUser DPAPI (via `ctypes` calls to `CryptUnprotectData`, or a narrowly scoped native bridge if approved). No `--token` argument, no `WORKER_TOKEN` environment variable, no `.env` modification, no persistent plaintext file.
3. `WorkerHealthProbe` behavior is unchanged: token goes only into `X-WORKER-TOKEN`; never in URL, status, logs, or errors.
4. Non-secret configuration (host/port) may remain in the environment or `.env.example`; the token must not.

### Restricted named pipe / other IPC mechanism assessment

- A second authenticated pipe for token delivery would require a new IPC command/endpoint, which this stage forbids and which would expand attack surface.
- It is also **circular**: the Worker would need a credential to authenticate a secret request before it has the secret.
- APPLYRM2's existing `hello`→session→action model protects the Desktop→helper control channel; extending it to delivery of a secret to a child process changes its guarantees and trust model. **Not recommended.** If ever considered, it would need current-user DACL, per-process authentication, no logging, and explicit approval.
- Decision: **no new IPC**; direct DPAPI file read is the preferred non-circular design.

### Availability across lifecycle events

- Startup: helper and Worker each read the protected blob independently; no shared in-memory secret.
- Helper restart: reload from protected file; no assumption about prior memory.
- Worker restart: reload from protected file; no argv/env.
- Shutdown / Desktop close: Browser Dashboard may remain available; helper and services continue; secrets stay in protected storage. Desktop close must not delete or rotate secrets.
- Failure: missing, corrupt, wrong-kind, wrong-install-id, or placeholder → fail closed with no default.

### Rotation

- Explicit user-approved rotation generates a new revision and atomically writes a new blob.
- Runtime Manager can detect revision changes on next load/probe; Worker reads its own revision at startup.
- During transition, old/new tokens may mismatch: probes return 401 and fail closed until Worker is **manually restarted** (no automatic restart authorized). No acceptance of both old and new tokens.

## 3. MariaDB probe integration design

- Future `ProtectedDbSecrets` implements `DbSecretProvider`, using `RuntimeSecrets::load_db_probe_password(install_id)` plus non-secret username/database/server-identity policy from a protected or provisioned config record.
- Construct `DbProbeSecret` via the existing validated constructor; forbidden usernames and empty password still rejected; no root/app/admin credentials.
- `DbHealthProbe` is unchanged: TCP-only 127.0.0.1 verified port, no socket/pipe, bounded timeouts, `SELECT ?`, `SELECT DATABASE()`, `SELECT VERSION()`, `SHOW GRANTS FOR CURRENT_USER()`.
- **USAGE-only grant policy is untouched**: exactly one `GRANT USAGE ON *.*` row with validated quoted grantee; no SELECT/write/admin/grant-option privileges.
- Credential load errors, envelope errors, and connection/auth/query failures produce fixed tokens; no plaintext or driver text. Missing secret → `None` → fail closed.
- Rotation is separated from startup: normal `serve` only reads; provisioning/rotation are explicit commands. Actual database password change still requires a separate administrator flow with a transient credential not stored by the helper.

## 4. Provisioning and rotation workflow (design only)

### Automatic vs explicit

| Operation | Automatic? | Notes |
|---|---|---|
| Helper startup loads protected secrets | Yes | Read-only, fail closed. |
| Worker startup reads protected token | Yes (after Worker source change) | Read-only, fail closed. |
| First-run worker token generation | **No** | Explicit `provision`-class command; CSPRNG (`win::random_bytes`), reject placeholders. |
| MariaDB probe password generation | **No** | Explicit command; dedicated account, USAGE only. |
| Secret rotation | **No** | Explicit; new revision, atomic write, manual service restart. |
| Restart of Worker/helper after rotation | **No** | User-controlled; no automatic restart. |

### Recovery cases

- Missing/corrupt/tampered blob → fail closed; no regeneration at startup.
- DPAPI unprotect failure (e.g. after Windows account password reset or account migration) → fixed failure; explicit re-provisioning required.
- Backup/restore: blobs are user+machine bound; restore must validate kind/install id/revision; mismatch fails closed.
- Update/uninstall: installers must not contain production secrets; uninstall policy (delete vs preserve `secrets\`) requires explicit decision.

## 5. Security threat analysis

- **Same-user process access:** DPAPI CurrentUser does not stop another process running as the same user from unprotecting. Mitigations: DACLs, no argv/env, short plaintext lifetime; risk accepted.
- **Named Pipe authentication:** existing pipe has current-user DACL and APPLYRM2 session auth for control; no secret is carried there. Do not add a secret-delivery command.
- **IPC exposure:** status/health responses are secret-free; no new IPC commands; APPLYRM2 unchanged.
- **Memory / zeroization:** `RuntimeSecrets::load_string` creates a `String`; plaintext lifetime is process/session scoped. Zeroization is limited in Rust `String`/`Vec`; future providers should minimize copies and drop promptly. Irreducible risk in crash dumps and same-user memory inspection.
- **Logs / panic / diagnostics:** existing redacting `Debug` and fixed error tokens must be preserved; never format secret values into log or panic messages.
- **Concurrent startup/rotation:** store writes are atomic with prior-file preservation; a rotation concurrent with a probe can yield stale-token mismatch. Fail closed; do not accept both revisions.
- **Stale revision detection:** envelope `revision` and `install_id` are validated on read; no silent fallback to prior plaintext.
- **APPLYRM2 sufficiency:** the existing protocol can remain untouched; it is a control channel, not a secret-delivery channel.

## 6. Failure and recovery behavior

- Provider load failure → probe not called, `HealthEvidence::Unhealthy("...secret_unavailable")`, no readiness.
- Worker token mismatch → 401 from Worker, failed probe, no readiness.
- DB credential invalid → auth failure token, USAGE grant check never bypassed.
- Helper crash → new session reloads protected files; no old in-memory secret or Job Object trusted.
- Rotation mismatch → fail closed until manual restart of dependent process.

## 7. Exact proposed files and implementation stages

### Stage A — Runtime Manager secret providers (needs approval)

Files: `src/worker_secret_provider.rs` (new), `src/db_secret_provider.rs` (modify: add `ProtectedDbSecrets`), `src/server.rs` (wire providers), `src/lib.rs`, `src/logging.rs` (redaction patterns).
Interfaces: `ProtectedWorkerSecrets: SecretProvider`, `ProtectedDbSecrets: DbSecretProvider`, both taking `Arc<RuntimeSecrets>` + install id.
Invariants: no generation, no IPC, no plaintext logging, existing probe logic unchanged.
Tests: mock secret store; missing/corrupt/wrong-install → `None`; exact token/password delivery; redacted `Debug`; probes unchanged.
Excluded: provisioning commands, Worker changes, DB access.

### Stage B — Provisioning commands (needs explicit approval)

Files: `src/main.rs`, `src/runtime_secrets.rs`, `src/protected_secret.rs`, docs.
Interfaces: explicit CLI commands for first-run generation and rotation; no secret printed.
Invariants: CSPRNG, placeholder rejection, atomic writes, refuse overwrite, audit-friendly fixed messages.
Tests: command-level with isolated state dirs and synthetic values.
Excluded: automatic startup, automatic restart, queue/database access.

### Stage C — Python Worker protected read (needs explicit approval)

Files: `worker/main.py` (and possibly a narrowly scoped native bridge), `worker/docs/...`.
Interfaces: read/unprotect protected blob at startup; no env/argv token.
Invariants: token never in argv/env/logs/status; placeholder rejection; fail closed.
Tests: isolated mock DPAPI seam; no real service start in CI.
Excluded: Runtime Manager probe changes, Laravel changes, packaging.

### Stage D — End-to-end isolated verification (needs approval)

Files: test-only harnesses. Tests: helper+worker using synthetic protected blobs in disposable dirs; rotation mismatch; restart reload; APPLYRM2 regression. Excluded: production services, real MariaDB, real secrets.

## 8. Open decisions requiring user approval

1. Approve direct Worker DPAPI file read (vs any new IPC secret channel).
2. Approve Stage A/B/C/D sequencing and which stage may proceed first.
3. Approve explicit provisioning/rotation command names and authorization model.
4. Approve Worker Python modification approach (ctypes vs native bridge).
5. Approve MariaDB account naming/password ownership and who performs DB-side password changes.
6. Approve backup/restore and uninstall behavior for `secrets\`.
7. Approve whether revision mismatch may ever accept both old/new tokens (recommended: no).
8. Approve real-DPAPI integration test environment.

## 9. Remaining limitations

- No production secret currently exists; both providers remain fail closed.
- Worker still uses environment-based token; integration requires explicit Worker source change.
- `revision` is compared for install identity but not yet used to coordinate hot rotation across processes; mismatch fails closed rather than negotiating.
- DPAPI same-user limitation and crash-dump plaintext exposure are irreducible with this design.
- No real MariaDB or Worker end-to-end test was performed.

## 10. Final PASS/BLOCKED assessment

**Foundation: PASS** — DPAPI CurrentUser protected storage, envelope validation, DACLs, atomic replacement, and redaction are implemented and tested.

**Integration: BLOCKED** — pending explicit user approval for provider wiring, provisioning commands, and the Python Worker protected-read change. No integration or provisioning was performed in this audit.

## 11. Audit-only confirmation

- No source, Worker, config, Cargo, or IPC file modified; no dependency added.
- No production secret generated, retrieved, written, or rotated; no production secret file accessed.
- No MariaDB connection, process launch/stop, queue access, `.env`/XAMPP/runtime-state modification, or Windows setting change.
- Nothing staged, committed, or pushed.

## 12. Git status

Baseline before this document: **0 staged**, **13 modified**, **90 untracked**. After creating this document: **0 staged**, **13 modified**, **91 untracked** (the new audit document). `git status --porcelain` is otherwise unchanged.
