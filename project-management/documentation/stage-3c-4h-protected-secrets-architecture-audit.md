# Stage 3C-4H — Protected Runtime Secrets Architecture Audit

Status: **READ-ONLY AUDIT**. No secret was generated, stored, retrieved, rotated, or provisioned; no DPAPI/Credential Manager code was implemented; no database or process was touched. This document is the only new file.

## 1. Current architecture findings

| Component | Current state |
|---|---|
| `SecretProvider` (`worker_probe.rs`) | `fn worker_token() -> Option<String>`; `NoSecretProvider` returns `None`. Worker readiness fails closed. Token is passed only in `X-WORKER-TOKEN` and never in URL/logs. |
| `DbSecretProvider` (`db_secret_provider.rs`) | `fn db_probe_secret() -> Option<DbProbeSecret>`; `NoDbSecrets` returns `None`. `DbProbeSecret` validates username (rejects root/app names), non-empty password/database/server identity, redacts all fields in `Debug`, and exposes password only `pub(crate)`. MariaDB readiness fails closed. |
| Probes | Worker, MariaDB (USAGE-only grant verification), and Laravel probes all require fresh `ProcessRegistry` verification before health probing. Health never authorizes lifecycle state. |
| `HelperOrchestrator` | Sole lifecycle owner. Server holds one shared orchestrator; status snapshots are identifier-free. |
| IPC | APPLYRM2 token/session/replay/frame bounds unchanged. `start`/`stop` remain `NOT_IMPLEMENTED`. |
| Existing provisioning (`state.rs`) | `provision` is explicit; generates control token + install id with `win::random_bytes`, writes current-user-DACL files outside the repository, refuses overwrite. Comment explicitly defers DPAPI/credential-store handling. |
| Windows primitives (`win.rs`) | `CurrentUserDacl`, `create_private_dir`, `create_private_file`, `random_bytes`, `sha256_hex` already exist. DPAPI/Credential Manager bindings do **not** exist. |
| Worker source (`worker/main.py`) | Currently reads `WORKER_TOKEN` from environment via `load_dotenv()`/`os.getenv`. Environment-based delivery is not acceptable for the production secret design. |

Conclusion: both providers are deliberately inert. A future implementation must add protected storage plus a bridge from that storage into each provider without changing probe logic or lifecycle ownership.

## 2. Protection options comparison

| Option | Strengths | Weaknesses | Verdict |
|---|---|---|---|
| DPAPI `CurrentUser` (`CryptProtectData` without `CRYPTPROTECT_LOCAL_MACHINE`) | Bound to same user + machine; Windows-managed keys; integrity MAC; survives helper/worker/desktop restarts; no key file to manage. Same user on same machine can unprotect. | Any process running as the same user can call `UnprotectData`; admin password reset can make blobs unrecoverable; roaming profile caveats. Not protection against malicious same-user code. | **Recommended** as the encryption primitive. |
| Windows Credential Manager (`CredWrite`/`CredRead`) | Per-user credential set; `CRED_PERSIST_LOCAL_MACHINE` persists across logon sessions on the same computer. | Legacy API quirks; credentials can be visible/edited in Windows Credential Manager UI by the same user; logon-session coupling (`ERROR_NO_SUCH_LOGON_SESSION`); Python access is awkward; not a better trust boundary for a local desktop app. | Not recommended as primary. Possible only with explicit approval. |
| Protected per-user file (DACL only) | Simple; uses existing `CurrentUserDacl`; easy to version. | Any same-user process can read plaintext; no integrity; no protection against offline file copy. | Necessary but insufficient alone. |
| DPAPI + protected file | File DACL blocks other users; DPAPI blocks offline reads and detects tampering; versioned envelope supports rotation/recovery. | Same-user process still can unprotect; plaintext exists briefly in process memory. | **Recommended combined design.** |

Microsoft evidence (checked 2026-11-19): `CryptProtectData` docs state that by default only a user with matching logon credentials on the same machine can decrypt, that a keyed MAC guards against tampering, and that `CRYPTPROTECT_LOCAL_MACHINE` widens access to any user on the machine (do not use it here). `DataProtectionScope.CurrentUser` docs state only the current user context can unprotect. `CredWrite` docs show credentials are associated with the current logon session and persist per user/machine depending on `CRED_PERSIST_*`.

## 3. Recommended storage design

One isolated, current-user-only runtime secret directory under the existing state root:

```
%APPDATA%\ApplyMate\runtime-state\
  control.token            # existing APPLYRM2 control token (unchanged)
  install.id               # existing non-secret install id
  secrets\
    worker_token.v1.blob
    db_probe.v1.blob
```

Envelope (all text fields non-secret; binary blob stored as bytes or base64):

```
v=1
kind=worker_token|db_probe
alg=dpapi-currentuser
install_id=<non-secret existing install id>
revision=<monotonic integer>
payload=<DPAPI blob bytes>
```

Rules:

- Use `CryptProtectData`/`CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN` and a **fixed, non-secret** description string; never place a secret in the DPAPI description, which can surface in diagnostics.
- Optional DPAPI entropy may bind the blob to the application/install id, but it is not a second key; loss of entropy must fail closed.
- Create the directory and files with `CurrentUserDacl` (`create_private_dir`/`create_private_file`).
- Atomic writes via temp file + rename; never overwrite in place.
- Version/revision mismatch, parse failure, unprotect failure, or tamper failure → fail closed with a fixed token; never fall back to a default credential.
- Keep plaintext lifetime short; zero/overwrite buffers where practical; never format secret structs with `Debug`.

**Key limitation explicitly accepted:** DPAPI CurrentUser does not defend against another process running as the same user. The design raises the bar against casual/local-offline disclosure, not against a hostile same-user process. ACLs and no argv/env reduce exposure but cannot eliminate that case.

## 4. Worker token lifecycle

1. **First-run generation (future explicit command only):** generate 32 random bytes with `win::random_bytes`, encode as hex/base64, reject placeholders (`change-me`, etc.), and write a DPAPI-protected `worker_token.v1.blob`. No automatic generation at helper startup.
2. **Storage/retrieval:** future `WorkerSecretProvider` reads and unprotects the blob; returns `Option<String>` to the existing `SecretProvider` trait. Missing/corrupt → `None`.
3. **Delivery to Worker without argv/env:** future Worker source change reads the same well-known protected blob path (derived from state dir/install id) and unprotects it with CurrentUser DPAPI. No `--token` argument, no `WORKER_TOKEN` environment variable, no `.env` modification. A non-secret config path may be passed by argv only if necessary; the secret itself never is.
4. **Probe matching:** `WorkerHealthProbe` already sends the provider token only in `X-WORKER-TOKEN`; no probe change needed.
5. **Restart recovery:** helper/desktop/worker can restart independently; the protected blob persists. Each helper start reloads it; no in-memory secret is assumed to survive a helper crash.
6. **Rotation:** explicit user-approved command generates a new revision, atomically writes a new blob, and reports that the Worker must be manually restarted. No automatic restart. During transition, helper may re-read blob revision on each probe; Worker uses old token until manual restart, so probes fail closed with `401` until both sides are aligned.
7. **Fail closed:** missing, malformed, wrong-kind, wrong-install, tampered, or placeholder token → no readiness.

## 5. MariaDB probe credential lifecycle

1. **Dedicated account:** e.g. `applymate_probe`; exactly `USAGE ON *.*` as already enforced by the probe. Never `root`, Laravel app credentials, or admin accounts. The existing `DbProbeSecret::new` username denylist and USAGE-only grant parser remain authoritative.
2. **Generation:** explicit provisioning only; CSPRNG password; never empty; never reused from Laravel `.env`.
3. **Storage/retrieval:** future `ProtectedDbSecrets` implements `DbSecretProvider`, loads `db_probe.v1.blob`, unprotects with CurrentUser DPAPI, validates username/database/server identity, and constructs `DbProbeSecret`. Missing/corrupt/invalid → `None`.
4. **Delivery to probe:** `DbProbeSecret` is passed through the existing typed provider into the mysql client options at call time; no argv/env, no connection string logging.
5. **Rotation:** local blob rotation can be explicit; changing the actual database password requires a separate user-approved administrative flow with a transient admin credential that must not be stored by this helper. Until both sides are updated, probes fail closed.
6. **Recovery:** helper restart re-reads the blob; no persisted PID/Job Object/in-memory password is trusted.

## 6. Secret exposure threat analysis

| Path | Risk | Mitigation |
|---|---|---|
| Command-line arguments | Visible in process listings/WMI. | Never pass either secret in argv. Worker reads protected file instead. |
| Environment variables | Inherited by children, visible in process environment tooling. | Do not set `WORKER_TOKEN` or DB password in env. Remove reliance on `os.getenv` for production Worker token. |
| Named Pipe IPC | Clients could request secrets. | No IPC command returns secrets; APPLYRM2 auth/session/replay unchanged; status data stays identifier-free and secret-free. |
| Rust `Debug` | Structs printed accidentally. | Existing `DbProbeSecret` redacts all fields; future secret structs must implement redacting `Debug`; never derive `Debug` on plaintext containers. |
| Logs / panic messages | Raw errors may contain secrets. | Fixed classification tokens only; no raw driver/HTTP errors; redaction patterns extended for token/password shapes; panic messages must not include secret values. |
| Temporary files | Plaintext temp data may persist. | Use DPAPI-protected temp blobs only; atomic rename; delete temp files; no plaintext temp files. |
| Crash dumps | Plaintext in process memory at crash. | Short plaintext lifetime; avoid copying secrets; document irreducible risk; restrict dump access via existing user-only state dir where applicable. |
| Process memory | Same-user injected process can read. | DPAPI + ACL reduce exposure; irreducible for same-user attackers. Zeroize buffers where practical. |
| Installer files | Secrets baked into installer. | Never include production secrets in installer/package; install creates empty protected state only. |
| Backups/updates | Encrypted blobs copied elsewhere; stale revisions restored. | Backups contain only DPAPI blobs tied to user+machine; restore must validate revision/kind/install id and fail closed on mismatch. |
| Uninstall/data preservation | Preserved secrets outlive app. | Explicit uninstall policy must decide whether to delete `secrets\`; preserved runtime data must not expose plaintext; document choice. |

## 7. Recovery and rotation design

- Helper crash: new session; reload protected blobs from disk; never trust in-memory secret or old Job Object.
- Worker restart: reads protected blob fresh; no command-line secret.
- Desktop closes while Browser Dashboard stays available: helper and services continue; secrets remain in protected files; Desktop close does not delete state.
- Rotation: explicit command, new revision, atomic write, manual Worker restart for token; coordinated DB admin action for password; probes fail closed until both sides align.
- Corruption/tamper: DPAPI MAC failure or version mismatch → fail closed, no default fallback.
- Admin password reset risk: DPAPI CurrentUser blobs may become unrecoverable; recovery is explicit re-provisioning, not silent regeneration.

## 8. Exact future implementation files

New (proposed): `src/protected_secret.rs` (DPAPI envelope/IO seam), `src/runtime_secrets.rs` (explicit provision/load/rotate commands), `src/worker_secret_provider.rs`.

Modified: `src/db_secret_provider.rs` (add `ProtectedDbSecrets`), `src/server.rs` (wire real providers), `src/main.rs` (explicit secret commands), `src/logging.rs` (redaction), `src/lib.rs` (modules), `Cargo.toml`/`Cargo.lock` (only if adding `crypt32`/`wincred` windows-sys features — requires separate approval). External project change requiring approval: `worker/main.py` to read protected blob instead of environment. No Laravel source change. No IPC command changes.

## 9. Required tests

- Mock secret store: DPAPI protect/unprotect seam returns synthetic blobs; no real Windows calls.
- Missing/corrupt/tampered/wrong-kind/wrong-install/wrong-revision → `None`/fail closed.
- Provider returns exact token/password to existing probe traits; redacting `Debug` contains no secret.
- Worker probe rejects placeholder/default tokens and sends token only in `X-WORKER-TOKEN`.
- DB probe rejects forbidden usernames, empty password, and retains USAGE-only grant verification.
- Restart/crash simulation: new provider instance reloads from store.
- Rotation simulation: old provider new-token mismatch fails closed; new provider succeeds.
- No secret in status JSON, IPC responses, logs, or error tokens.
- Existing APPLYRM2 auth/session/replay and all three probes remain green.

## 10. Decisions requiring explicit user approval

1. Approve DPAPI CurrentUser + protected file as the storage design (and explicitly accept same-user-process limitation).
2. Approve adding required `windows-sys` features (`Win32_Security_Cryptography` already present; verify `crypt32` linkage) or a narrowly scoped native helper.
3. Approve future Worker source change to read protected blob instead of `WORKER_TOKEN` env.
4. Approve explicit provisioning/rotation commands and who may invoke them.
5. Approve DB password rotation flow requiring transient admin credential outside helper storage.
6. Approve uninstall behavior: delete or preserve `secrets\` directory.
7. Approve backup/restore policy for DPAPI blobs and install-id binding.
8. Approve whether Credential Manager is ever used (recommended: no).
9. Approve test strategy for real DPAPI on the target machine (separate from mock tests).

## 11. Audit-only confirmation

- No source file modified; no `Cargo.toml`/`Cargo.lock` change; no dependency added.
- No secret generated, read, stored, or rotated; no DPAPI/Credential Manager call; no database or process touched.
- No `.env`, `.qodo`, XAMPP, queue, runtime-state, or Windows setting accessed for modification; no IPC change.
- Nothing staged, committed, or pushed.

## 12. Git status

Baseline before this document: **0 staged**, **13 modified**, **87 untracked**. After creating this document: **0 staged**, **13 modified**, **88 untracked** (the new audit document). `git status --porcelain` is otherwise unchanged.
