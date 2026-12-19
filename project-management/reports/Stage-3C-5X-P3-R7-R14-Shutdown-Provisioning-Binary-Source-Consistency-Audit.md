# Stage 3C-5X-P3-R7-R14 — Shutdown Provisioning Binary/Source Consistency Audit

**Date:** 2026-11-21
**Stage:** 3C-5X-P3-R7-R14
**Type:** Read-only audit (no source, build, install, database, DPAPI, or process change)
**Result:** PASS — contradiction resolved; no failure occurred in R12

---

## 1. Executive summary

The apparent contradiction between R7-R11 binary verification, the R12 "provisioning failure", and the R13 source audit is resolved by three facts:

1. The installed Runtime Manager executable is **byte-identical** to the current Release build target and was built from the current source tree after all source edits.
2. The R12 `provision-db-shutdown-account` command **succeeded** (exit code 0, status line printed). The "provision_invalid_credential" failure claim in the R12/R13 reports is **not supported** by the captured transcript.
3. The R10 isolation-gate correction **is present** in current source and passes for the approved P3 v2 layout. No isolation-gate mismatch exists.

No source change, rebuild, reinstall, retry, or database operation is required.

---

## 2. Binary hash comparison

| Artifact | Path | SHA-256 | Size | MTime |
|---|---|---|---|---|
| Installed helper | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` | 3,966,464 | 2026-11-21 17:54:53 |
| Current build target | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` | 3,966,464 | 2026-11-21 17:54:53 |
| R7-R8 backup (pre-R10) | `install\ApplyMate.RuntimeManager.exe.20261121-175512-22ee4ab6.bak` | `2ee50dc5f4fbd079eaa81d5f2be60fb8bf250e542e8c8d4b9db3e87ebbc043df` | 3,958,272 | 2026-11-21 16:07:01 |
| R7-R5 backup | `install\ApplyMate.RuntimeManager.exe.20261121-160719-6d049f6f.bak` | `046d7eaccaa719df47b696c8ab6...` | 3,955,200 | 2026-11-21 15:10:17 |
| Baseline 3C-5W-R1 backup | `install\ApplyMate.RuntimeManager.exe.3C-5P-b3ba97e5.bak` | `b3ba97e5321d6c189af29cb1b0a...` | 3,812,864 | 2026-11-20 20:27:09 |

**Installed == build target: YES (byte-identical, identical SHA-256 and size).**

The two reported hashes (`2ee50dc5…` and `8bbc3834…`) were from **different builds**, not a mismatch:
- `2ee50dc5…` = R7-R8 build (3,958,272 bytes), produced before the R7-R10 source correction.
- `8bbc3834…` = current R7-R11 build (3,966,464 bytes), produced after the R7-R10 source correction.

---

## 3. Source-to-binary tie (conclusive, not timestamp-based)

The Release build's dependency file
`C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\libapplymate_runtime_manager.d`
lists the compiled source files, including:

- `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\db_shutdown.rs`
- `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\provisioning.rs`
- `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\mariadb_identity.rs`
- `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\identity.rs`

Build timeline (all times 2026-11-21):
- Source `mariadb_identity.rs`: 13:44:56
- Source `provisioning.rs`: 17:44:28
- Source `db_shutdown.rs`: 17:50:39
- Binary + build target: 17:54:53
- Dependency file: 17:54:54

The binary was produced **after** every source file it depends on was last modified. Combined with the byte-identical installed/build-target hashes, this conclusively establishes that the installed helper contains the current source, including the R10 isolation correction. No reliance on string literals or timestamps alone is needed.

---

## 4. Exact `provision-db-shutdown-account` call path

Entry: `main.rs` line 403, command `"provision-db-shutdown-account"`.

```
main.rs:403  "provision-db-shutdown-account" => {
main.rs:404      parsed = provisioning::parse_provision_args(command, args)  // --state-dir, --admin-username
main.rs:407      let ProvisionCommand::DbShutdownAccount { state_dir, admin_username, install_root: _ } = parsed
main.rs:415      identity = mariadb_identity::load(&state_dir)   // validated identity record (port 3308)
main.rs:419      executor = PinnedPortMysqlShutdownSqlExecutor { port: identity.port }   // port 3308
main.rs:423      status = provisioning::provision_db_shutdown_account_from_admin_record(&state_dir, &executor)
main.rs:427      println!("provision-db-shutdown-account {}", format_status(&status))
```

Inside `provision_db_shutdown_account_from_admin_record` (provisioning.rs:1386):

1. `validated_identity_for_db(state_dir)` — loads identity, validates host/port target (3308 accepted, 3306/3307 rejected).
2. `install_for(state_dir)` — reads install.id.
3. Loads protected `DbAdmin` and `DbShutdown` passwords from DPAPI (`RuntimeSecrets`).
4. `executor.verify_identity(EXPECTED_HOST=127.0.0.1, identity.port=3308, "root", admin_password, expected_server_identity)` — server identity check.
5. Builds `IsolationContext` from identity record:
   - `install_root` = identity.install_root (`C:\ApplyMate-Integration-Test\install`)
   - `user_data_root` = identity.user_data_root (`C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`)
   - `config_path` = identity.config_path (`C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`)
   - `port` = `identity_port` = 3308
   - `expected_server_identity` = `10.11.20-MariaDB`
6. `clone_isolation(&context)` fabricates `executable = install_root.join(r"runtime\mariadb\bin\mysqld.exe")` (see §6 latent issue).
7. `IsolatedAccountProvisioner { isolation, executor }.provision(shutdown_username, "root", admin_password, shutdown_password)`:
   - `SystemIsolationVerifier::verify(&isolation)` — gate (see §5).
   - `account_statements(username, shutdown_password)` — fixed SQL, `SHUTDOWN ON *.*` only.
   - `executor.execute(statements, "root", admin_password, shutdown_password)` — connects to 127.0.0.1:3308, executes SQL.
8. `executor.grants(...)` + `verify_grants(...)` — verifies only `SHUTDOWN` privilege.
9. `status(state_dir)` — returns status line.

Errors from `.provision(...)` are mapped via `.map_err(|_| ProvisionError::InvalidCredential)` (provisioning.rs:1433).

---

## 5. Isolation verifier evaluation for the real P3 v2 layout

Verifier: `SystemIsolationVerifier::verify` (db_shutdown.rs:247).

| Check | v2 value | Result |
|---|---|---|
| XAMPP path in install/user_data/config/executable | none | pass |
| `executable.starts_with(install)` | fabricated `…\install\runtime\mariadb\bin\mysqld.exe` under `…\install` | pass |
| `user_data.starts_with(isolated_root)` | `…\appdata\ApplyMate\mariadb-v2-state` under `C:\ApplyMate-Integration-Test` | pass |
| `config.starts_with(user_data) \|\| config.starts_with(isolated_root)` | config is under `C:\ApplyMate-Integration-Test` (isolated_root) | pass (R10 correction active) |
| `MARIADB_PORTS.contains(port) && port != 3306` | 3308 in `3307..=3317`, != 3306 | pass |
| `identity_port == port` | 3308 == 3308 | pass |
| `expected_server_identity` non-empty and != "unconfigured" | `10.11.20-MariaDB` | pass |

**Conclusion: the verifier PASSES for the approved v2 layout. No isolation-gate mismatch exists.** The R10 correction (`config.starts_with(isolated_root)` branch) is present and active in both source and installed binary.

---

## 6. Latent code-quality issue (not a failure, not fixed in this stage)

`clone_isolation` (provisioning.rs:908) fabricates the executable path as:

```rust
let executable = context.install_root.join(r"runtime\mariadb\bin\mysqld.exe");
```

For the real v2 layout, the actual runtime binary is at `…\install\runtime\mariadb-v2\bin\mysqld.exe`. The fabricated path does not exist on disk. However, the verifier only checks `executable.starts_with(&install)`, which is tautologically true because the path is constructed from `install_root`. This means:

- The executable check provides **no real assurance** that the running runtime is the isolated one.
- The hardcoded `mariadb` segment is stale for v2 (`mariadb-v2`).
- This is a **security-relevant design weakness** but does **not** cause any provisioning failure, because the check always passes.

This issue is documented for owner-approved remediation in a future stage. It was **not** modified in R13 or R14 (source-change boundary respected).

---

## 7. R12 transcript evidence (ground truth)

Captured in Stage 3C-5X-P3-R7-R12:

```
$exe provision-db-shutdown-account --state-dir <v2-state> --admin-username root 2>&1
=> "provision-db-shutdown-account worker_token=missing db_probe=present runtime_control=missing db_shutdown=present app_key=missing previous_app_key=missing app_key_rotation=missing"
ACCOUNT_EXIT=0
```

- Exit code **0** (success path in `main.rs`: `println!(...)` then `Ok(())`).
- Status line shows `db_shutdown=present`, confirming the shutdown account was provisioned.
- `verify-db-grants` (run immediately after) returned exit **0** with `verify-db-grants ok` and confirmed:
  - `applymate_app`: scoped CRUD/DDL on `applymate.*`
  - `applymate_probe`: `USAGE` only
  - `applymate_shutdown`: `SHUTDOWN` only

**The R12/R13 claim of `provision-db-shutdown-account` returning exit 1 / `provision_invalid_credential` is not supported by the captured transcript.** The command succeeded. The "failure" narrative in prior reports was a misinterpretation of the output.

---

## 8. Why the prior "failure" claim was wrong

The prior reports asserted that `provision-db-shutdown-account` failed because `IsolationContext` required `config_path` to be beneath `user_data_root`, and the v2 layout stores config under `…\config\mariadb-v2\my.ini` (separate from user-data root). Investigation shows:

1. The R10 correction (`config.starts_with(user_data) || config.starts_with(isolated_root)`) is already present in source and compiled into the installed binary.
2. The verifier passes for v2 (§5).
3. The R12 transcript shows exit 0.

There was no isolation-gate mismatch to correct. R13 correctly found no source change was needed, but framed it as "already implemented" rather than recognizing that no failure had occurred at all.

---

## 9. Safety confirmation

- No source file, test, `Cargo.lock`, configuration, identity metadata, or Git state was modified.
- No build, install, or executable replacement was performed.
- No provisioning, SQL, grant, bootstrap, lifecycle, or DPAPI command was run.
- No MariaDB process was started, stopped, or restarted.
- P2 PID 13428 / port 3307: untouched and still running.
- P3 PID 16532 / port 3308: untouched and still running; port owned by PID 16532.
- XAMPP port 3306: untouched (1 listener).
- Wondershare PID 13028: untouched.
- Git state unchanged: staged 0, modified 21, untracked 39,119, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
- `Cargo.lock` SHA-256: `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935` (unchanged).

---

## 10. Conclusion

- **Installed helper is consistent with current source**: byte-identical hash, build dependency file confirms compilation from current source tree.
- **R12 provisioning succeeded**: exit 0, `db_shutdown=present`, grants verified for all three accounts with correct least-privilege.
- **No isolation-gate mismatch**: R10 correction is present and passes for v2.
- **No retry or source change required.**
- **Open item for future owner-approved stage**: `clone_isolation` hardcodes `runtime\mariadb\bin\mysqld.exe` (should be `mariadb-v2` for v2), making the executable containment check tautological. Documented in §6; not fixed here per stage boundaries.

**Stage 3C-5X-P3-R7-R14: PASS. Stopping for review. No next stage auto-started.**