# Stage 3C-5X-P4-R8-R21 — First-Run Provisioning Compatibility Review

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R21  
**Type:** Read-only source/configuration review; no provisioning, binary execution, or state mutation  
**Verdict:** **BLOCKED** — the review completed, but the approved R16 helper has no supported first-run provisioning path that preserves the existing isolated Install ID. The source-level change required is specified below but was not implemented.

---

## 1. Scope and preflight

This task was limited to read-only inspection of the R16 Runtime Manager source, the R19/R20/R18 reports, and the existing isolated installation state. No helper command was executed, no `provision` was run, no secret/token/runtime file was created, no MariaDB process/initialization/connection was attempted, and no named pipe was opened.

| Preflight gate | Result |
|---|---|
| Read R19/R20 context before review | **PASS** |
| Read R18 identity evidence | **PASS** |
| Inspect provision argument parsing | **PASS** — `src/main.rs`, `src/provisioning.rs` |
| Inspect Install ID generation/persistence/detection | **PASS** — `src/state.rs`, `src/provisioning.rs` |
| Inspect `control.token` / `runtime.json` generation and consumption | **PASS** — `src/state.rs`, `src/server.rs`, `src/auth.rs` |
| Inspect DPAPI secrets | **PASS** — `src/protected_secret.rs`, `src/runtime_secrets.rs` |
| Inspect MariaDB init accounts/grants/identity | **PASS** — `src/mariadb_bootstrap.rs`, `src/db_accounts.rs`, `src/mariadb_identity.rs`, `src/db_shutdown.rs` |
| Inspect rollback/failure handling | **PASS** — source-level only |
| R16 executable hash rechecked | **PASS** — `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| PID `15988` read-only query | Present, unchanged; not attached or signalled |
| R16 helper processes | `0` |
| Isolated named pipes containing R16 ID | `0`; no pipe connection attempted |
| Port `3313` listeners | `0` at `2026-11-24T10:56:02Z` |
| XAMPP `3306` listener | Still present; untouched |
| Git staged entries | `0` |

Review timestamps: `2026-11-24T10:54:43Z` (state/process/hash snapshot), `2026-11-24T10:56:02Z` (port snapshot).

The authoritative values under review remain:

```text
Isolated root:  C:\ApplyMate-Integration-Test\R16-Isolated\
State dir:      C:\ApplyMate-Integration-Test\R16-Isolated\state\
Install ID:     45f25f78443b8524
Control pipe:   \\.\pipe\ApplyMate.RuntimeManager.45f25f78443b8524
AppKey pipe:    \\.\pipe\ApplyMate.RuntimeManager.AppKey.45f25f78443b8524
Mutex:          Local\ApplyMate.RuntimeManager.45f25f78443b8524
```

Current state snapshot:

| Artifact | Present |
|---|---|
| `state\install.id` | Yes — `install_id=45f25f78443b8524` |
| `state\control.token` | No |
| `state\runtime.json` | No |
| `state\helper.log` | No |
| `state\runtime-state.v2` | No |
| `state\mariadb-identity.json` | No |
| `state\secrets\` | No |
| Staged helper-valid install payload | Yes |
| `appdata\mariadb\my.ini` | Yes |
| Initialized MariaDB datadir | No |

---

## 2. Bottom-line compatibility finding

There is **no supported command, argument, environment variable, or resume mode** in the approved R16 binary that creates the first-run state bundle while preserving an existing valid `install.id`.

The decisive source is `runtime-manager/src/state.rs:32-71`:

1. `CurrentUserDacl::new()` is created and `win::create_private_dir(state_dir, &dacl)` is called.
2. The only guard is `state_dir/control.token`; if it exists, provisioning refuses.
3. If `control.token` is absent, the helper generates **both** a fresh 32-byte control token and a fresh 8-byte Install ID.
4. It writes, in order:
   - `control.token`
   - `install.id`
   - `runtime.json`
   - `helper.log`

The existing Install ID is never read by `provision()`. `state::install_id()` at `state.rs:118-130` is used by other consumers, but `state::provision()` does not call it.

### R20 wording refinement

R20 section 12/14 described this as `provision` “would generate a new ID and overwrite” the approved ID. R21 source review refines that exact failure mode:

- `state::write_private()` (`state.rs:145-153`) calls `win::create_private_file()`.
- `win::create_private_file()` (`win.rs:578-600`) uses `CREATE_NEW`.

Therefore, with the current R16 source, the existing `install.id` is **not actually overwritten**: provisioning creates `control.token` first, then fails when it tries to create `install.id` with `CREATE_NEW`. The existing approved ID remains on disk, but the state directory is left partially provisioned with a fresh token, and the next `provision` invocation refuses because `control.token` now exists.

The practical compatibility conclusion is unchanged: the supported command cannot be used safely on this installation.

### Partial-state matrix

| Existing files before bare `provision` | Result | Left behind |
|---|---|---|
| None | Success | token + new ID + runtime.json + helper.log |
| `control.token` only | Immediate refusal | all existing files untouched |
| `install.id` only | Generates new ID and token, writes token, then fails creating `install.id` | new `control.token`; original `install.id`; no `runtime.json`; no `helper.log` |
| `runtime.json` only | Writes token and new ID, then fails creating `runtime.json` | new token and ID; original runtime.json; no helper.log |
| `helper.log` only | Writes token, new ID, runtime.json, then fails creating helper.log | those three plus original helper.log |
| All four | Immediate refusal | all untouched |

This is not idempotent, not resumable, and has no rollback.

---

## 3. Provision argument parsing

### Bare `provision`

`src/main.rs:28-35` routes the literal first argument `provision` to `CommandKind::ControlProvision`, not to the 20-command provisioning parser.

`src/main.rs:95-103` calls `state::provision(&state_dir)` after resolving the state directory via `state_dir_from()` / `option_value()` (`main.rs:479-505`).

Accepted forms:

```text
provision
provision --state-dir <dir>
provision --state-dir=<dir>
```

Behavior notes:

- If no `--state-dir` is supplied, the default is `%APPDATA%\ApplyMate\runtime-state` (`state.rs:24-30`), which is not the isolated state directory and must not be used for R16.
- The first `--state-dir` wins; duplicate options are not rejected.
- Unknown arguments are silently ignored by `option_value()`. Passing `--install-id`, `--preserve`, `--force`, or `--resume` would have no effect and must not be treated as support.
- `--state-dir=` is rejected; `--state-dir` followed by another `--...` token is rejected.
- The usage text at `main.rs:57-93` lists no ID-preservation option.

### The 20 typed provisioning commands

`provisioning.rs:239-264` defines the whitelist:

```text
provision-worker-token
provision-db-probe
provision-runtime-control
provision-db-shutdown
provision-db-shutdown-account
provision-app-db
provision-db-admin
bootstrap-mariadb-root
resume-mariadb-root-bootstrap
replace-db-admin
provision-db-shutdown-generated
provision-db-accounts
shutdown-mariadb
verify-db-grants
provision-mariadb-identity
provision-app-key
rotate-app-key
clear-app-key-previous
recover-app-key-rotation
provision-status
```

`parse_provision_args()` (`provisioning.rs:266-626`) is a strict whitelist. It accepts only:

```text
--state-dir
--username
--database
--server-identity
--install-root
--admin-username
--host
--port
--user-data-root
--isolated-root
--config-path
--data-dir
```

There is no `--install-id`, `--preserve`, `--force`, or generic `--resume`. The only resume-like command is `resume-mariadb-root-bootstrap`, and it is specific to a protected DB-admin candidate, not to state/token provisioning.

Search result for `--install-id`, `--preserve`, `--force`, `install_id_from`, and `INSTALL_ID` across `runtime-manager/**/*.rs`: **no matches**.

---

## 4. Install ID generation, persistence, detection, and blast radius

### Generation and format

`state.rs:42-45`:

- 8 CSPRNG bytes via `win::random_bytes(8)`.
- Lowercase hex via `auth::hex_encode` → 16 lowercase hex characters.
- Written as `install_id=<value>\n` to `state\install.id`.

The existing R18-approved value `45f25f78443b8524` matches this format and is reused by all downstream readers via `state::install_id()`.

### Detection

`state.rs:118-130`:

- Reads `state\install.id`.
- Finds a line beginning `install_id=`.
- Requires exactly 16 lowercase hex characters.
- Returns fixed errors for missing file, missing field, or malformed value.

`provision()` does not use this detection. It only checks `control.token.exists()`.

### Downstream consumers bound to the ID

Changing or transiently replacing the ID would affect:

- `state::pipe_name()` — control pipe name (`state.rs:132-138`).
- `server.rs:158-161` — singleton mutex name.
- `server.rs` AppKey pipe name.
- `RuntimeSecrets` / `ProtectedSecretStore` envelopes — each secret records `install_id` and reads fail with `secret_install_mismatch` on mismatch.
- `provisioning.rs:725-727` — all typed provisioning commands call `install_for()` → `state::install_id()`.
- `runtime_config_dispatch()` (`server.rs:447-490`) — DB config dispatch requires both the install ID and DPAPI-held app password.
- PHP clients `RuntimeConfigClient.php` and `PipeRuntimeAppKeyClient.php` derive pipe names from the same ID.

Consequently, the Install ID must be preserved **before** any DPAPI secret, identity record, or pipe name is generated. Generating secrets first and then restoring an older ID would orphan those secrets and break pipe derivation.

### Unsupported workaround explicitly rejected

A manual file shuffle such as moving `install.id` aside, running `provision`, deleting the newly generated ID, and restoring the original file is **not supported**:

- It requires manual deletion/overwrite of helper-owned private files.
- It relies on undocumented file surgery rather than a command.
- It transiently replaces the approved ID and creates a token under different provenance.
- It has no helper rollback if any step fails.
- It is outside the R21 constraints and must not be used as a “supported path.”

---

## 5. `control.token`, `runtime.json`, and `helper.log`

### `control.token`

Generated at `state.rs:42-55`:

```text
v=1
token_hex=<64 lowercase hex chars>
issued_unix_ms=<u64>
expires_unix_ms=<u64>   // issued + 365 days
```

- 32 CSPRNG bytes; never printed by the CLI (`main.rs:98-101`).
- File is created with a current-user-only DACL and `CREATE_NEW` (`win.rs:565-600`).
- `load_token()` (`state.rs:75-116`) validates version `1`, 64-hex token, and required timestamp fields.
- `server::run()` (`server.rs:158-160`) loads the token before the install ID and pipe/mutex setup.
- `auth::verify()` rejects expired tokens and mismatched supplied digests.
- `control_pipe_auth.rs` is complementary; it does **not** read `control.token`. It gates requests on kernel-reported client PID/SID identity before request parsing.

No token value was read or displayed during R21.

### `runtime.json`

Generated at `state.rs:62-67` with fixed content:

```json
{"schema":1,"runtime_state":"stopped"}
```

- Created with the same private DACL.
- No Rust source in `runtime-manager/src` reads this file.
- `runtime_state.rs:1-15` explicitly uses `runtime-state.v2` so Stage 1 `runtime.json` is never overwritten.
- Status responses are built from canonical lifecycle state, not from `runtime.json`.
- PHP clients consume `install.id`, not `runtime.json`.

`runtime.json` is therefore part of the first-run bundle and must be created by the supported flow, but it is not the modern lifecycle state file.

### `helper.log`

Created empty at `state.rs:68`; later logging appends to it. It is also written with `CREATE_NEW`, so it participates in the partial-state failures above.

---

## 6. DPAPI secret provisioning

`protected_secret.rs` implements CurrentUser DPAPI only (`alg=dpapi-currentuser`, `win::protect_current_user` / `win::unprotect_current_user`). It never uses machine scope.

Secrets live under `<state-dir>\secrets\` (`runtime_secrets.rs:51-60`) with these records:

| Kind | File |
|---|---|
| WorkerToken | `worker_token.v1.bin` |
| DbProbe | `db_probe.v1.bin` |
| RuntimeControl | `runtime_control.v1.bin` |
| DbShutdown | `db_shutdown.v1.bin` |
| AppKey | `app_key.v1.bin` |
| PreviousAppKey | `app_previous_key.v1.bin` |
| AppDb | `app_db.v1.bin` |
| DbAdmin | `db_admin.v1.bin` |

Envelope fields include schema, kind, algorithm, install ID, revision, and a DPAPI payload. Reads require the envelope install ID to match the expected ID; duplicates are refused by create operations. Debug formatting redacts the value.

Input handling is safe by design:

- Generated secrets (worker token, runtime control, app key, generated shutdown password) use OS CSPRNG and are dropped after storage.
- Owner-supplied passwords use `ConsoleSecretInput` (`provisioning.rs:628-662`), which disables console echo, reads one stdin line, and restores console mode even on read failure.
- No password is accepted in argv, environment, config, logs, or diagnostics.

R21 did not access, create, copy, or expose any secret material.

---

## 7. MariaDB initialization, identity, accounts, and grants

### Datadir initialization: not a helper command

The Runtime Manager has no `init-datadir`, `initialize`, `mariadb-install-db`, or equivalent command. `mariadb_bootstrap.rs:1-2` explicitly scopes bootstrap to an **already-running**, explicitly verified isolated MariaDB instance.

The staged installer `install\runtime\mariadb\bin\mariadb-install-db.exe` is present, but R21 did not execute it. R20 correctly left `appdata\database\` empty. Any datadir initialization remains an execution-required, separately approved action.

### Isolated configuration

`C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini` is contract-compliant and non-secret:

```text
bind-address=127.0.0.1
port=3313
basedir=C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb
datadir=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database
skip-name-resolve
```

No credential directive is present. Ports `3306` and `3307` are absent.

The duplicate `config\my.ini` uses older root-level staging paths and is not authoritative. `config\isolated-install.json` also remains non-authoritative for helper path rules and was not edited.

### Root bootstrap safety

`mariadb_bootstrap.rs`:

- `EXPECTED_SERVER_VERSION = "10.11.20-MariaDB"`.
- `validate_target()` requires `127.0.0.1`, rejects `3306` and `3307`, and requires the approved range.
- `verify_identity()` runs `SELECT VERSION()` over TCP with `prefer_socket(false)` before any mutation.
- `set_root_password()` runs `ALTER USER 'root'@'127.0.0.1' IDENTIFIED BY ...` with driver-provided SQL literal escaping.
- Order is validate target → verify identity → read hidden password → validate password policy → write DPAPI candidate → apply SQL.
- A post-DPAPI SQL failure returns `DpapiWrittenSyncPending`, which is never reported as a successful bootstrap.
- `resume-mariadb-root-bootstrap` reuses the protected candidate and never reads a new password.

### MariaDB identity record

`mariadb_identity.rs:109-165`:

- Requires host `127.0.0.1`.
- Rejects `3306` and `3307`; accepts only `3308..=3317` for the explicit identity path.
- Rejects `\xampp\` paths.
- Requires install root, user-data root, config path, and data dir under the supplied isolated root.
- Requires the config filename `my.ini`.
- Contains no password.
- Writes atomically via temp file + rename.

`provision_mariadb_identity()` (`provisioning.rs:1140-1189`) additionally requires canonical `state_dir == user_data_root` and refuses to overwrite a conflicting identity with a different binding.

The helper uses this record fail-closed for runtime DB config and shutdown. If the identity is missing, malformed, or does not match the validated layout, no DB password is dispatched and no shutdown channel is created.

### Accounts and grants

`db_accounts.rs:453-599` verifies identity first, then performs sequential SQL:

```sql
CREATE DATABASE IF NOT EXISTS `applymate`
CREATE USER IF NOT EXISTS '<app>'@'127.0.0.1' IDENTIFIED BY <escaped>
CREATE USER IF NOT EXISTS 'applymate_probe'@'127.0.0.1' IDENTIFIED BY <escaped>
CREATE USER IF NOT EXISTS '<shutdown>'@'127.0.0.1' IDENTIFIED BY <escaped>
GRANT SELECT,INSERT,UPDATE,DELETE,CREATE,ALTER,DROP,INDEX,REFERENCES ON `applymate`.* TO '<app>'@'127.0.0.1'
GRANT USAGE ON *.* TO 'applymate_probe'@'127.0.0.1'
GRANT SHUTDOWN ON *.* TO '<shutdown>'@'127.0.0.1'
```

Then `verify_grants()` rejects unexpected global privileges, `SHUTDOWN` on non-shutdown accounts, DB-scoped grants on probe/shutdown accounts, and missing expected grants. Evidence prints are redacted.

### Avoid legacy 3307/localhost paths

Source review found inconsistent secondary validators:

- `port_alloc.rs` `MARIADB_PORTS` is `3307..=3317`.
- Strict explicit identity, DB accounts, and bootstrap paths reject `3307`.
- Some legacy paths default to `3307` (`provisioning.rs:824-829`) or use host `localhost` for a shutdown account row (`db_shutdown.rs:390-403`), which is not equivalent to `127.0.0.1` under `skip-name-resolve`.

The staged config uses `3313`, which is outside that ambiguity. A future first-run procedure should use the strict explicit identity path and `provision-db-accounts`, and should avoid legacy `provision-db-shutdown` / `provision-db-shutdown-account` host assumptions unless separately verified.

---

## 8. Dependency order and offline-preparable vs execution-required steps

### Required ordering

| Order | Step | Reason |
|---:|---|---|
| 0 | Preserve approved Install ID before any secret | All DPAPI envelopes and pipe names bind to this ID |
| 1 | Create `control.token`, `runtime.json`, `helper.log` via supported state provisioning | `serve` immediately loads token and install ID |
| 2 | Provision ID-bound DPAPI secrets | All typed provisioning commands call `install_for()` |
| 3 | Initialize isolated MariaDB datadir | Required before any server can run |
| 4 | Start isolated MariaDB on `127.0.0.1:3313` with the validated defaults file | Bootstrap requires an already-running verified server |
| 5 | Bootstrap root credential via hidden input | Writes `db_admin` DPAPI record and applies it to SQL |
| 6 | Provision strict `mariadb-identity.json` | DB account/grant and shutdown paths require a valid identity |
| 7 | Provision app/probe/shutdown accounts and grants, then verify | Requires identity plus app/probe/shutdown/admin DPAPI records |
| 8 | Start helper `serve`, then authenticated lifecycle start | Canonical service order is MariaDB → Laravel → Python Worker |

`startup_plan.rs:88-93` pins `STARTUP_ROLE_ORDER = [MariaDB, Laravel, PythonWorker]`. Each service is launched only after the previous service passes fresh identity and health evidence; a port listener or PID alone is not readiness.

### Classification

| Step | Offline preparable | Execution required |
|---|---|---|
| Verified runtime/app payload under `install\` | Yes — already completed in R20 | No |
| Non-secret `my.ini` with loopback `3313` | Yes — already completed in R20 | No |
| Approved `install.id` preserved | Yes — already present from R18 | No |
| `control.token` / `runtime.json` / `helper.log` with private DACL | No | Yes — R16 helper |
| DPAPI worker/runtime/app/probe/app-db/shutdown/admin secrets | No | Yes — R16 helper, hidden stdin for owner input |
| MariaDB datadir initialization | Payload staged | Yes — MariaDB installer, not R16 helper |
| MariaDB service start | Config staged | Yes — isolated process/service execution |
| Root bootstrap | Plan only | Yes — R16 helper plus running MariaDB |
| `mariadb-identity.json` | Plan only | Yes — R16 helper |
| DB accounts/grants verification | Plan only | Yes — R16 helper plus running MariaDB |
| Helper `serve` and lifecycle acceptance | No | Yes — R16 helper and authenticated client |

Manual MariaDB start for provisioning is not the same as helper-managed lifecycle start. There is no `adopt` command. Before any lifecycle acceptance claim, a separately approved task must decide whether to shut the manually started instance down cleanly and let the helper own startup, or otherwise establish a supported registration path. This review does not claim that step.

---

## 9. Exact safe future procedure (not performed)

This procedure is valid **only after** a separately approved source change, rebuild, identity approval, and R22 authorization. Running the current approved binary’s `provision` against the existing state directory must not be used as a substitute.

Let:

```text
STATE=C:\ApplyMate-Integration-Test\R16-Isolated\state
INSTALL=C:\ApplyMate-Integration-Test\R16-Isolated\install
ISOLATED=C:\ApplyMate-Integration-Test\R16-Isolated
CONFIG=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini
DATA=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database
PORT=3313
IDENTITY=10.11.20-MariaDB
ADMIN=root
APP=applymate_app
DB=applymate
```

1. Re-verify approvals and preconditions:
   - approved source change and rebuilt binary hash;
   - R16 binary not running; PID `15988` untouched;
   - `STATE\install.id` still contains `install_id=45f25f78443b8524`;
   - `control.token`, `runtime.json`, `helper.log`, `secrets\`, and `mariadb-identity.json` absent;
   - port `3313` free; XAMPP `3306` untouched;
   - no pipe/mutex names containing the R16 ID.

2. Using the ID-preserving build, run:

   ```text
   ApplyMate.RuntimeManager.exe provision --state-dir STATE
   ```

   Verify success, then verify byte-for-byte that `STATE\install.id` is unchanged. Do not print or copy the token.

3. Provision ID-bound secrets (order shown is deterministic; generated values are never printed):

   ```text
   provision-worker-token --state-dir STATE
   provision-runtime-control --state-dir STATE
   provision-app-key --state-dir STATE
   provision-db-probe --state-dir STATE --username applymate_probe --database applymate --server-identity 10.11.20-MariaDB
   provision-app-db --state-dir STATE --username applymate_app --database applymate
   provision-db-shutdown-generated --state-dir STATE
   ```

   Owner-supplied values for `provision-db-probe` and `provision-app-db` must be entered only at the hidden local prompt, never in argv, environment, chat, or files.

4. Initialize the MariaDB datadir with an approved, isolated invocation of the staged `mariadb-install-db.exe`, targeting only `DATA` with the staged `INSTALL\runtime\mariadb` basedir and port `3313`. This is not an R16 helper command and was not executed in R21.

5. Start isolated MariaDB using `CONFIG` only, with no credentials in argv/environment and no connection to XAMPP or `3306`/`3307`.

6. Bootstrap the root credential (hidden prompt; writes the protected DbAdmin record):

   ```text
   bootstrap-mariadb-root --state-dir STATE --host 127.0.0.1 --port 3313
   ```

   If it reports `dpapi_record=present database_sync=failed`, use only:

   ```text
   resume-mariadb-root-bootstrap --state-dir STATE --host 127.0.0.1 --port 3313
   ```

   Do not invent a new password or overwrite the protected candidate.

7. Provision the strict non-secret identity:

   ```text
   provision-mariadb-identity --state-dir STATE --host 127.0.0.1 --port 3313 --install-root INSTALL --user-data-root STATE --isolated-root ISOLATED --config-path CONFIG --data-dir DATA --server-identity 10.11.20-MariaDB
   ```

8. Provision and verify least-privilege database accounts using the protected DbAdmin credential:

   ```text
   provision-db-accounts --state-dir STATE --admin-username root --username applymate_app --database applymate
   verify-db-grants --state-dir STATE --admin-username root
   ```

9. If needed for cleanup before lifecycle acceptance:

   ```text
   shutdown-mariadb --state-dir STATE
   ```

   This sends SQL `SHUTDOWN`, polls only briefly, and never force-kills. A timeout must be reported as failure, not success.

10. Only after all of the above, start helper `serve` with explicit isolated path overrides and proceed under a separately approved live lifecycle task. Do not claim lifecycle acceptance in the provisioning task.

---

## 10. Exact source-level change required

No implementation was made. The minimal safe change is in `runtime-manager/src/state.rs`, with one call-site change in `src/main.rs` or a compatibility wrapper.

### Required behavior

Add an install-ID policy to `src/state.rs`, for example:

```rust
pub enum InstallIdPolicy {
    GenerateNew,
    PreserveExisting,
}
```

Add a policy-taking function such as:

```rust
pub fn provision_with_install_id_policy(
    state_dir: &Path,
    policy: InstallIdPolicy,
) -> Result<PathBuf, String>
```

Keep `provision(state_dir)` as a compatibility wrapper if desired, so the existing callers in `main.rs:97`, `tests/ipc.rs:152`, `tests/ipc.rs:599`, `tests/ipc.rs:934`, and `server.rs:1456` need not change.

### Decision logic to insert before any file write

Move install-ID resolution **before** `write_private(control.token, ...)`:

- Keep the existing guard: if `control.token` exists, refuse.
- Add a preflight refusal if `runtime.json` or `helper.log` already exists, so a prior partial failure cannot be worsened.
- Under `PreserveExisting`:
  - if `install.id` is absent, generate a new 16-hex ID and write it with `CREATE_NEW`;
  - if `install.id` exists, call `install_id(state_dir)`;
  - if it validates, reuse that exact string and **skip the `install.id` write entirely**;
  - if it is malformed, fail before writing `control.token`.
- Under `GenerateNew`, retain the current unconditional generation behavior for callers that explicitly want it.
- Generate the control token only after install-ID resolution succeeds.
- Write `runtime.json` and `helper.log` only after ID resolution succeeds.
- Do not switch `install.id` writes to overwrite/truncate semantics.

Because `write_private()` uses `CREATE_NEW`, skipping the `install.id` write is essential when preserving an existing ID.

### CLI call site

In `src/main.rs:95-103`, either:

- call `state::provision_with_install_id_policy(&state_dir, InstallIdPolicy::PreserveExisting)`, or
- redefine `state::provision()` itself to preserve a valid existing ID.

Do **not** add `--install-id`, `--preserve`, or `--force` to the bare parser unless the generic `option_value()` behavior is first tightened to reject unknown arguments. A fixed policy is safer and requires no new user-supplied identity input.

### Tests that must be added

- Valid `install.id` + absent `control.token` → success; ID byte-for-byte unchanged; token/runtime/helper files created.
- Absent `install.id` → new 16-hex ID generated.
- Malformed `install.id` + absent token → fail before any file is created.
- All four files present → still refuse.
- `control.token` present but `install.id` absent → still refuse; no new ID generated.
- Existing `runtime.json` or `helper.log` + absent token → preflight refusal with no writes.

### Artifact governance

A source change means the installed binary is no longer the approved R16 artifact. A separately approved build, hash review, and identity re-verification are required before any execution. R21 did not modify source, rebuild, replace, or patch the installed binary.

---

## 11. Failure recovery limits

| Failure | Recovery limit |
|---|---|
| `provision` with existing `install.id` | Creates token, then fails on `CREATE_NEW`; no rollback; re-run refuses due token. Manual cleanup is unsupported. |
| `provision` interrupted after token write | State is partially provisioned; no temp files, transaction, or compensating deletes. |
| Duplicate DPAPI secret | Create operations refuse with already-provisioned semantics. Only some kinds have supported replacement/rotation commands; there is no generic secret reset command. |
| Install ID changed after secrets created | DPAPI envelopes report install mismatch and pipe names change; recovery requires rebuilding the identity flow, not pattern patching envelopes. |
| Root bootstrap DPAPI write succeeds but SQL fails | Reported as `BootstrapSyncFailed` / `dpapi_record=present database_sync=failed`; only `resume-mariadb-root-bootstrap` may reuse the candidate. |
| DB account/grant operation fails mid-sequence | SQL is sequential with no transaction or compensating rollback in source; `verify-db-grants` can detect drift but does not repair it. |
| MariaDB datadir initialization fails | Not covered by helper recovery; datadir may be partial. |
| `shutdown-mariadb` times out | Process may remain alive; helper explicitly does not force-kill. |
| Live lifecycle start fails | Readiness is evidence-based; a listener or PID is not sufficient. No adoption of an externally started MariaDB is provided by CLI. |

---

## 12. Remaining blockers

1. **No supported Install-ID-preserving first-run path** exists in the approved R16 binary.
2. The source-level change in section 10 is not implemented and requires separate approval, rebuild, and hash acceptance.
3. `control.token`, `runtime.json`, `helper.log`, DPAPI secrets, `mariadb-identity.json`, and DB accounts/grants are all absent and require execution-required steps.
4. MariaDB datadir is empty and there is no helper command to initialize it.
5. Manual MariaDB start for provisioning conflicts with helper-owned lifecycle startup unless a separately approved handoff is defined.
6. Legacy `3307` / `localhost` paths exist in secondary code paths and must be avoided.
7. `config\isolated-install.json` path fields remain inconsistent with helper rules and were not edited.
8. Non-contract staging duplicates at the isolated root remain; deletion was prohibited and they are not authoritative.
9. PID `15988`, R11, R8, XAMPP, services, scheduled tasks, production DB, backups, and queue jobs remain untouched.
10. No live lifecycle, first-request, DB connection, or readiness acceptance is claimed.

---

## 13. Final verdict

**BLOCKED.**

The read-only review completed and identified the decisive cause and exact source-level remedy. However, under the currently approved R16 binary there is no supported way to create the first-run state/secret/database provisioning bundle for `C:\ApplyMate-Integration-Test\R16-Isolated\` without losing the supported use of the approved Install ID `45f25f78443b8524`. Bare `provision` generates a fresh ID and leaves partial state when `install.id` already exists; it has no preserve, force, resume, or install-ID input.

No provisioning, binary execution, secret creation, MariaDB initialization/start, DB connection, pipe connection, service change, or state mutation was performed. Work stops with this report.

---

## 14. Safety confirmation

| Item | Confirmation |
|---|---|
| R16 Runtime Manager binary | Hash unchanged: `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378`; **not executed** |
| `provision` or any provisioning command | Not executed |
| `control.token` / `runtime.json` / `helper.log` | Not created, read for secret values, or modified |
| Credentials / DPAPI / APP_KEY / protected secrets | Not created, accessed, copied, exposed, rotated, or changed |
| MariaDB initialization / start / connection | None |
| Named-pipe connection / PID attach | None |
| PID `15988` | Read-only query only; unchanged |
| R11 / R8 / XAMPP / production DB | Unmodified and unconnected |
| Services / scheduled tasks / startup entries | None created or modified |
| Files deleted / broad cleanup | None |
| Canonical source | Not modified by R21 |
| Git state | No stage, commit, reset, stash, push, or ref mutation; staged entries `0` |
| Secrets in this report | None |
