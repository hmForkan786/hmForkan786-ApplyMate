# Stage 3C-4F-1 — MariaDB Client Dependency & Credential Boundary Audit

Status: **READ-ONLY AUDIT**. No dependency was added, no Cargo file modified, no database contacted, and no credential generated or provisioned. This document is the only new file.

## 1. Inspected environment

| Item | Verified value |
|---|---|
| `runtime-manager/Cargo.toml` | `edition = 2021`, `rust-version = 1.90`. Dependencies: `ureq = "=3.1.4", default-features = false`, `windows-sys = "0.61.2"` with explicit Win32 features. |
| `runtime-manager/Cargo.lock` | lockfile v4; packages: `applymate-runtime-manager`, `ureq 3.1.4`, `ureq-proto 0.5.3`, `base64 0.22.1`, `log 0.4.35`, `percent-encoding 2.3.2`, `utf-8 0.7.6`, `http 1.5.0`, `httparse 1.9.5`, `bytes 1.12.2`, `itoa 1.0.19`, `windows-sys 0.61.2`, `windows-link 0.2.1`. No MySQL/MariaDB crate. |
| Toolchain | `rustc 1.100.0` (`0ef1bc386`, 2026-11-09), `cargo 1.100.0`, host/target `x86_64-pc-windows-msvc`. |
| Offline cache | `C:\Users\Admin\.cargo\registry\cache`: 729 `.crate` files. `ureq-3.1.4` and its transitive dependencies are present. **Zero** files matching `mysql`, `mariadb`, `sqlx`, `diesel`, or `odbc`. Sparse index has no MySQL/MariaDB entries. |
| Workspace | No `Cargo.lock` in the repository references a MySQL/MariaDB client. |

**Blocking fact:** no suitable synchronous MySQL/MariaDB client crate is available offline. Per the stage restrictions, nothing was downloaded and no dependency was added. Any implementation stage must first obtain explicit approval and make a verified exact-pinned crate available in the offline cache.

## 2. Candidate evaluation

| Candidate | Synchronous | Pure Rust | Offline | Notes / verdict |
|---|---|---|---|---|
| `mysql` (rust-mysql-simple / blackbeam line) | Yes | Yes (protocol in Rust) | **No** | Best architectural fit: synchronous `Conn`, parameterized statements, configurable connect/read/write timeouts, optional TLS (disable for loopback). Cannot be verified or pinned from this cache. **Recommended candidate, pending availability + exact-version verification.** |
| `mysql_async` | No | Yes | No | Requires an async runtime (Tokio/async-std). Rejected: no async runtime in this helper. |
| `sqlx` (mysql feature) | No (async API) | Mostly | No | Async-first; pulls Tokio/futures stack and a larger dependency tree. Rejected. |
| `diesel` (mysql backend) | Yes | No | No | MySQL backend links native `libmysqlclient`; conflicts with pure-Rust/portable goal. Rejected. |
| `mysqlclient-sys` / `libmysqlclient` bindings | Yes | No | No | Native C dependency and system library requirement. Rejected. |
| `mariadb` client bindings | Varies | Often wraps native libmariadb | No | Native dependency risk; not verifiable offline. Rejected pending evidence. |
| `mysql_common` alone | Yes | Yes | No | Protocol primitives only; would require implementing handshake/auth/command flow — effectively a custom database protocol. Rejected by policy. |

Maintenance/security posture cannot be established from the offline cache for any candidate because no source, index entry, or advisory metadata is present. That is itself a blocking gap: choosing a crate merely by name would be unsafe.

## 3. Exact version recommendation

**No exact version can be responsibly recommended from the available offline evidence.** The recommended crate family is `mysql` (synchronous, pure-Rust client), but the exact pinned version must be selected after:

1. the crate and its transitive dependencies are made available in the offline cache;
2. its `Cargo.toml` features are inspected (disable default TLS and any compression feature not needed for loopback);
3. its timeout API and parameterized-query API are verified against the actual source;
4. `cargo tree --offline` confirms no Tokio/async runtime and a minimal tree.

Any version written into `Cargo.toml` before those steps would be unverifiable and is therefore deferred to an approval-gated implementation stage.

## 4. Dependency-tree comparison (expected, unverified offline)

- **`mysql` with default TLS/compression disabled (candidate):** expected transitive crates include protocol/utility crates (e.g. `mysql_common`, hashing, byte-order, smallvec/either, socket/timeout helpers); no Tokio, no async futures. Approximate footprint: ~8–15 crates. Must be confirmed with `cargo tree --offline`.
- **`sqlx` + Tokio:** tens of crates including Tokio, futures, async-trait, TLS by default. Rejected.
- **native bindings:** small Rust tree but requires system `libmysqlclient`/`libmariadb`; rejected.

Current helper tree remains: `ureq 3.1.4` (HTTP-only), `windows-sys 0.61.2`, and their transitive crates listed above. `WorkerHealthProbe` and its hash (`00DE42A8…`) are unchanged by this audit.

## 5. Credential-provider design

Proposed typed boundary (not implemented):

```rust
pub struct DbProbeSecret {
    username: String,        // dedicated probe account, never root
    password_ref: OpaqueSecretRef, // reference only, not a plain loggable string
    database: String,        // expected application database name
    expected_server_version: String,
}

pub trait DbSecretProvider {
    fn db_probe_secret(&self) -> Option<DbProbeSecret>;
}
```

Rules:

- `NoDbSecrets` fails closed, mirroring `NoSecretProvider` in the Worker probe.
- Reject empty password, empty username, `root`, and any username/database equal to the Laravel application account configuration.
- The password is never in argv, environment variables, IPC requests/responses, status snapshots, logs, error messages, `.env`, XAMPP configuration, or runtime-state files.
- No DPAPI, Credential Manager, secret generation, or provisioning in this stage; provider implementation is a separately approved step.
- The probe never echoes connection strings or server error text; only fixed failure tokens are returned.

## 6. Query design

1. Open a synchronous TCP connection to `127.0.0.1:<verified_worker_port>` only, with connect/read/write timeouts (proposed 2 s each, overall 5 s).
2. Authenticate using only the dedicated probe account from `DbSecretProvider`.
3. Execute harmless `SELECT 1`.
4. Verify database identity with a parameterized query, e.g. `SELECT DATABASE() = ?` bound to the expected database, and a version/server identity query validated against policy config.
5. Verify least privilege with a non-mutating self-grant check such as `SHOW GRANTS FOR CURRENT_USER()` (if permitted by the server) parsed against a strict allowlist (only `SELECT` on the expected schema). If grants cannot be verified, fail closed rather than assuming least privilege. Do **not** read `mysql.user` or other system tables.
6. Return `Healthy` only when all checks pass; otherwise fixed tokens such as `db_secret_unavailable`, `db_connect_timeout`, `db_query_timeout`, `db_auth_failed`, `db_query_failed`, `db_identity_mismatch`, `db_privilege_mismatch`, `db_response_invalid`.

Parameterized statements are used wherever a value is supplied. No dynamic SQL concatenation from config or responses.

## 7. Risks and limitations

- No offline crate availability → implementation cannot start without approval and cache provisioning.
- No offline source/advisory metadata → maintenance and security posture unverified.
- Exact timeout API and parameterized-query ergonomics of the candidate must be confirmed from real source before committing to the design.
- Self-grant verification may be restricted by server configuration; fail-closed behavior is required.
- TOCTOU between listener verification and DB connection remains irreducible; future process-control code must revalidate immediately before any action.
- Health evidence remains non-authoritative and is never cached.

## 8. Open decisions requiring user approval

1. Approve fetching and pinning a specific `mysql` crate version (and make it available offline).
2. Approve its exact feature set (TLS off, compression off, no async).
3. Approve the `DbSecretProvider` shape and the later protected provisioning step.
4. Confirm expected database name, server version identity token, and least-privilege grant allowlist.
5. Confirm timeout values (2 s connect/read/write, 5 s overall) and whether `SHOW GRANTS` self-check is required.
6. Confirm queue/scheduler services remain out of scope.

## 9. Audit-only confirmation

- No source file modified; `Cargo.toml` and `Cargo.lock` unchanged (hashes `872F5273…` and `0A8559AF…`).
- No package downloaded or dependency added; no MariaDB/database connection; no real process launched or stopped.
- No `.env`, `.qodo`, XAMPP, runtime-state, Laravel, or Worker file accessed for modification; no secret generated or provisioned.
- No IPC change; nothing staged, committed, or pushed.

## 10. Git status

Baseline before this document: **0 staged**, **13 modified**, **83 untracked**. After creating this document: **0 staged**, **13 modified**, **84 untracked** (the new audit document). `git status --porcelain` is otherwise identical.
