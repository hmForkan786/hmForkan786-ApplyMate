# Stage 3C-5X-P3-R5 — Runtime Manager Database Provisioning Correction

**Date:** 2026-11-21
**Decision:** **PASS** — source corrections and automated tests complete.
**Scope:** `runtime-manager/` only. No build or replacement of the installed Release executable was performed.

---

## 1. Exact changed files

| Path | Change |
|---|---|
| `runtime-manager/src/db_accounts.rs` | **New** — testable account-provisioning module with explicit target validation, injected SQL executor, driver-official literal escaping, grant verification and redaction |
| `runtime-manager/src/provisioning.rs` | Added 4 secret-free error tokens; new `provision-mariadb-identity` command; rewired `provision-db-accounts` and `verify-db-grants` to the protected DbAdmin credential; strengthened shutdown-account provisioning; 9 new tests |
| `runtime-manager/src/main.rs` | CLI dispatch/help for `provision-mariadb-identity`; removed interactive admin input from account/grant commands |
| `runtime-manager/src/mariadb_identity.rs` | Added `MariaDbIdentity::from_explicit()` with loopback/port/path validation and `path_within()` helper |
| `runtime-manager/src/db_shutdown.rs` | `PinnedPortMysqlShutdownSqlExecutor` now also implements `DbAccountExecutor` for identity/grant verification |
| `runtime-manager/src/lib.rs` | Registered `pub mod db_accounts;` |

`Cargo.lock` unchanged (`b429d824…e47935`). No dependency was added.

---

## 2. Correction 1 — protected DbAdmin credential

- `provision_db_accounts` and `verify_db_grants` no longer accept `SecretInput`; the corresponding `ConsoleSecretInput` instantiations were removed from `main.rs`.
- Both load `SecretKind::DbAdmin` from `RuntimeSecrets` via `install_for(state_dir)`; missing/invalid record → `provision_admin_credential_unavailable`, with no prompt fallback.
- Target is always `127.0.0.1` plus the port explicitly recorded in validated identity metadata; 3306 and 3307 are rejected by `db_accounts::validate_target()` before any connection.
- Account creation creates only the `applymate` database, `applymate_app`, `applymate_probe`, and the configured shutdown account; grants remain scoped (app on `applymate.*`, probe `USAGE` only, shutdown `SHUTDOWN` only).
- SQL literals use `mysql::Value::as_sql(false)` (driver's official escaper), not hand-written quoting.
- `SHOW GRANTS` output is redacted (`IDENTIFIED BY PASSWORD …` → `<redacted>`) before printing; no plaintext credential, hash, or secret-bearing SQL appears in output.

## 3. Correction 2 — explicit MariaDB identity metadata

New command:

```text
provision-mariadb-identity --state-dir <dir> --host 127.0.0.1 --port 3308 \
  --install-root <path> --user-data-root <path> --isolated-root <path> \
  --config-path <path> --data-dir <path> --server-identity <id>
```

`MariaDbIdentity::from_explicit()` enforces:
- host exactly `127.0.0.1`;
- port in `3308–3317`; explicit rejection of `3306` and `3307`;
- non-empty, non-`unconfigured` expected server identity;
- valid shutdown account name;
- no `\xampp\` in any path;
- install root, user-data root, config path and data directory all contained in the explicit isolated root; config file must be `my.ini`.

Provisioning additionally requires `--state-dir` to equal `--user-data-root`, binding the record to that directory's install ID. Writes use the existing atomic temp-file + rename mechanism. An identical existing record is idempotent; a differing record returns `provision_identity_conflict` and is never overwritten. No port or path is derived from machine `%APPDATA%` or 3307.

## 4. Correction 3 — shutdown-account provisioning

- Reads the administrator credential from `SecretKind::DbAdmin` in the new DPAPI state.
- Requires valid v2 identity metadata and calls `validate_target()` (rejecting 3306/3307 and non-loopback).
- Verifies `SELECT VERSION()` against the identity's expected server identity **before** creating any account.
- Uses the exact host/port recorded in the validated identity (never a fallback).
- Creates the dedicated shutdown account via the existing isolation-gated `IsolatedAccountProvisioner` with fixed SQL granting only `SHUTDOWN ON *.*`.
- Verifies effective grants afterwards and rejects over-privileged results.
- Missing identity → `StateUnavailable`; missing admin credential → `provision_admin_credential_unavailable`; 3307 identity → `provision_database_target_invalid`; over-privileged grants → `provision_database_operation_failed`.

All existing DPAPI CurrentUser protection, install-ID binding, atomic replacement, loopback-only access, APPLYRM2 protections and process-identity safeguards remain intact.

---

## 5. Test results

Focused suites (serial):

| Suite | Result |
|---|---|
| `db_accounts::` | 8 passed, 0 failed |
| `provisioning::tests::identity_metadata` | 3 passed, 0 failed |
| `provisioning::tests::shutdown_provisioning` | 5 passed, 0 failed |
| `provisioning::tests::db_provisioning_diagnostics` | 1 passed, 0 failed |
| `mariadb_identity::` | 3 passed, 0 failed |

Focused total: **20 passed**.

Full Rust suite (`cargo test --offline -- --test-threads=1`): **622 passed, 0 failed** (605 before this stage + 17 new tests across modules).

Tests use fake/mock SQL executors and per-test temporary DPAPI state directories. No test connected to MariaDB.

### Commands and checks
- `cargo check --offline --locked` → success, no warnings.
- Targeted `rustfmt --edition 2021 --config skip_children=true` on the six changed files → exit 0; unrelated modules were not formatted.
- `cargo fmt --check` → still reports only the two known pre-existing files: `tests/ipc.rs` and `tests/runtime_preflight.rs`. These were not modified.
- CLI help (debug binary, no arguments) confirms `provision-mariadb-identity`, `provision-db-accounts [protected DbAdmin credential]`, `verify-db-grants [protected DbAdmin credential]`, and `provision-db-shutdown-account`.

---

## 6. Safety confirmation

No real database was contacted. No SQL was executed against any MariaDB instance.

- P2 PID 13428 still running on port 3307; P3 PID 16532 still running on port 3308. Neither was touched.
- XAMPP port 3306 listener untouched and not contacted; Wondershare PID 13028 / port 8090 untouched.
- No MariaDB process started, stopped, restarted or killed.
- No live DPAPI record read or written; tests used isolated temporary state directories only.
- No `.env`, application data, database data directory, runtime configuration, queue job, Tauri or installer file was created or modified.
- No signing key generated; no process termination; no deletion; no global formatting.
- No Git staging, commit, reset, stash, push or history change. Git: staged 0, tracked modified 21, untracked 39,117 (this report adds one further untracked file after the recorded check), HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
- Installed Release executable was neither built nor replaced in this stage.

---

## 7. Remaining blockers / next authorized step

1. A separate approval-gated step must build and install a Release executable containing these corrections before real provisioning can run.
2. After that, an authorized stage may run `provision-mariadb-identity` with explicit v2 paths and `provision-db-accounts` / `provision-db-shutdown-account` against the running isolated v2 instance on port 3308.
3. Stage 3C end-to-end acceptance remains outstanding.

No blocker affects the source correction itself; all automated validation passed.
