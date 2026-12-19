# Stage 3C-5X-P4-R8-R27 — Explicit First-Run CLI Entrypoint Integration

**Final verdict: PASS** — the supported explicit first-run CLI entrypoint is implemented and offline-validated. No live provisioning was performed and no Runtime Manager binary was executed.

Date: 2026-11-24  
Final read-only verification snapshot: `2026-11-24T20:14:23.8528828+06:00`

---

## 1. R26 blocker resolution

R26 was blocked because the approved R24 artifact contained `FirstRunCoordinator::preflight()` and `execute()` as internal library APIs but exposed no supported CLI command, startup hook, or IPC route. R27 resolves that integration blocker by adding a narrow, explicit `first-run` route to the existing Runtime Manager CLI.

The route delegates to the existing packaged coordinator. It does not reimplement provisioning, datadir initialization, identity checks, or state/token handling. The legacy 20-command provisioning whitelist is unchanged, and `first-run` is not routed through the partial legacy `provision` command.

R27 did not run the new command. The live acceptance sequence remains separately gated.

---

## 2. Exact CLI syntax

Read-only preflight:

```text
applymate-runtime-manager.exe first-run --isolated-root <dir>
```

Explicit execution opt-in:

```text
applymate-runtime-manager.exe first-run --isolated-root <dir> --execute
```

Execution is enabled only by the literal `--execute` token. No environment variable, existing state, prior command, or other condition can enable mutation.

Meaningful process exit codes introduced by this route:

| Code | Result class |
|---:|---|
| `0` | Preflight passed or execution completed |
| `2` | Invalid arguments |
| `3` | Invalid installation identity |
| `4` | Unsafe path |
| `5` | Conflicting or partial state |
| `6` | Preflight blocked |
| `7` | Execution failed |

Existing unknown-command and provisioning-error behavior remains unchanged.

---

## 3. Default preflight behavior

Default mode parses and validates arguments, canonicalizes and validates the isolated root, verifies the approved installation identity, and invokes `FirstRunCoordinator::preflight()` only.

Preflight output is structured and secret-free:

```text
first-run mode=preflight result=<category> state=<state> state_class=<state_class> identity=<identity> datadir=<datadir> blocker=<stage> state_provision=<bool> initializer=<bool>
```

It distinguishes:

- `preflight_passed`
- `preflight_blocked`
- `invalid_arguments`
- `invalid_installation_identity`
- `unsafe_path`
- `state_conflict`

Preflight never creates or modifies state files, never generates tokens, credentials, DPAPI secrets, or AppKey material, never executes MariaDB initialization, and never starts a database or helper process. Preflight never reports `initialization_completed`; it reports the actual R24 state, such as `initialization_eligible`.

---

## 4. Explicit execution behavior

With `--execute`, the command validates all arguments and installation identity before invoking `FirstRunCoordinator::execute()` exactly once. It reuses the R22 state provisioner, R23 datadir initializer, R24 artifact verifier, state classification, and post-initialization verification. No security check is duplicated or bypassed.

Execution output is secret-free:

```text
first-run mode=execute result=<category> state=<state> ...
```

Failures report the exact stable stage and code, for example:

```text
first-run mode=execute result=execution_failed stage=datadir_initialization code=<stable_code>
```

There is no retry loop and no silent continuation after a failed stage. `R27` did not invoke this mode.

---

## 5. Argument validation

The strict parser accepts only:

- exactly one `--isolated-root <absolute-directory>`
- optional, single `--execute`

It rejects:

| Condition | Stable code |
|---|---|
| No arguments | `missing_isolated_root` |
| `--isolated-root` with no value | `missing_isolated_root_value` |
| Duplicate `--isolated-root` | `duplicate_isolated_root` |
| Duplicate `--execute` | `duplicate_execute` |
| Unknown option, including `--execute=<value>` | `unknown_argument` |
| Unexpected positional argument | `unexpected_positional_argument` |
| Empty, relative, NUL-containing, or parent-traversal path | `malformed_isolated_root` |

No arbitrary executable path, port, credential, server identity, MariaDB argument, or initialization argument is accepted. A project-wide source search found no existing interactive confirmation mechanism to reuse; the explicit `--execute` opt-in preserves non-interactive automation while making mutation deliberate.

---

## 6. Installation identity and path-security checks

The production validator applies these checks before any coordinator call:

1. Require an absolute, syntactically safe caller path.
2. Reject a reparse point at the supplied isolated root before canonicalization.
3. Canonicalize the isolated root.
4. Require the canonical root to equal the approved R20 installation:
   ```text
   C:\ApplyMate-Integration-Test\R16-Isolated
   ```
5. Reuse the existing R24 `validate_request()` policy for layout, containment, XAMPP/R11/R8 rejection, parent traversal, reparse-chain checks, and authoritative config filename.
6. Require the existing Install ID to equal the approved non-secret identity:
   ```text
   45f25f78443b8524
   ```
7. Derive state, install, config, and datadir paths only from the canonical approved root; no caller-supplied derived paths are accepted.

The Install ID and approved root are identifiers, not credentials. No secret or credential is hardcoded.

---

## 7. Exact source files changed

| File | Change |
|---|---|
| `runtime-manager/src/first_run_cli.rs` | **New.** Strict first-run parser, production validator/coordinator adapters, stable result categories/exit codes, secret-free outcome formatting, and 17 focused unit tests. |
| `runtime-manager/src/first_run.rs` | Updated module comment to reflect the explicit CLI route; made `validate_request` crate-visible so the CLI reuses the existing R24 policy instead of duplicating it. |
| `runtime-manager/src/lib.rs` | Added `pub mod first_run_cli;`. |
| `runtime-manager/src/main.rs` | Added `CommandKind::FirstRun`, dispatch, usage/help lines, documentation, and a command-routing assertion. |

Inspected and reused without modification:

- `runtime-manager/src/provisioning.rs`
- `runtime-manager/src/mariadb_init.rs`
- existing R22/R23/R24 test suites

No PHP, CSS, HTML, Tauri, installer, migration, or worker files were changed.

---

## 8. Offline test results

All test commands sourced `vcvars64.bat` only to provide the MSVC linker. `--offline` was used throughout. No MariaDB utility and no Runtime Manager CLI command was executed.

| Command | Result |
|---|---|
| `cargo test --offline --quiet --lib first_run_cli::tests` | **17 passed, 0 failed** |
| `cargo test --offline --quiet --lib` | **538 passed, 0 failed** |
| `cargo test --offline --quiet --test state_provisioning --test mariadb_init --test first_run` | **38 passed, 0 failed** (R22 `9`, R23 `15`, R24 `14`) |
| `cargo test --test ipc` | **Not run** — excluded because it can spawn the Runtime Manager binary |

Focused R27 coverage included all required cases: missing arguments, missing value, duplicate flags, unknown arguments, positional arguments, default preflight selection, no execution call in default mode, explicit execution selection, execution opt-in requirement, invalid path rejection, XAMPP/R11/R8 rejection, path traversal rejection, reparse-point escape rejection when creatable, legacy command compatibility, preflight failure exit status, execution failure exit status, and secret-free output.

The 17 focused tests used temporary directories and mocked validator/coordinator boundaries. No real MariaDB initialization utility was invoked. The reparse test skipped gracefully if symlink creation was not permitted; in this run it executed and passed.

Pre-existing compiler warnings were observed in unrelated modules (`laravel_probe`, `process_registry`, `port_alloc`, `worker_probe`); there were no warnings attributable to the new first-run CLI code and no test failures.

---

## 9. Existing CLI compatibility results

- `provisioning::PROVISION_COMMANDS` remains `20` entries.
- `provision-status` and other legacy commands remain recognized.
- `serve` remains distinct from provisioning.
- `first-run` is explicitly **not** in the legacy provisioning whitelist.
- `first-run` is dispatched from a separate `CommandKind::FirstRun` route.
- Existing `provision` behavior, strict argument parsing, and secret-handling paths were not changed.
- Usage/help output lists the new command without removing existing commands.

Compatibility was verified by the R27 unit test `legacy_provision_command_whitelist_is_unchanged`, by the full 538-test library suite, and by source inspection of `main.rs`.

---

## 10. `cargo fmt --check` result

```text
cargo fmt --check
```

Result: **PASS**, no diff, exit `0`. `cargo fmt` was applied before the final check.

---

## 11. x64 Release artifact path and SHA-256

Separate x64 Release build command:

```text
CARGO_TARGET_DIR=C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target
cargo build --offline --locked --release --target x86_64-pc-windows-msvc
```

Result: **success**, exit `0`.

| Property | Value |
|---|---|
| Artifact path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Length | `4,088,832` bytes |
| PE machine | `0x8664` (x64) |
| Executed | **No** |
| Installed or copied into R20 | **No** |

The prior R24 artifact at `runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` remained unchanged at SHA-256 `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF`.

Read-only byte scan of the new artifact found the expected supported-route strings, including `first-run` (`5` hits), `--isolated-root` (`2`), `--execute` (`1`), `isolated_root_outside_policy` (`1`), `install_id_mismatch` (`1`), and `execution_completed` (`1`). No command was executed to produce this evidence.

---

## 12. Remaining live acceptance requirements

R27 completes only the CLI integration. Live acceptance still requires a separate explicit authorization and must use the new artifact hash recorded above.

Before execution, re-run the read-only Stage 0 gate with the new artifact and verify:

- new artifact SHA-256 and x64 PE,
- approved root and Install ID,
- absent/conflict-free state files,
- empty datadir and authoritative config,
- port `3313` free,
- no R20 singleton or R20 pipes,
- PID `15988` still the R11 helper.

Then, under separate approvals:

1. Run the default read-only `first-run --isolated-root ...` command and confirm `preflight_passed` / `initialization_eligible`.
2. Only after that evidence, run the explicit `first-run --isolated-root ... --execute` command.
3. Verify state provisioning, MariaDB initialization, server startup/version, root bootstrap, database/account provisioning, grant verification, and Laravel connectivity in the existing dependency order.
4. Preserve partial state on any failure; no silent retry, cleanup, overwrite, or force-kill.

Worker startup, Tauri integration, installer finalization, and any R11/R8/XAMPP/port-3306 action remain outside authorization.

---

## 13. Confirmation that no binary or command was executed

Confirmed:

- The Runtime Manager binary was **not** executed.
- The new `first-run` command was **not** invoked, in preflight or execute mode.
- The legacy `provision` command was **not** invoked.
- No internal coordinator method was called through an ad hoc harness, reflection, or unsafe workaround.
- `mariadb-install-db.exe` and `mysql_install_db.exe` were **not** executed.
- No MariaDB server was started, stopped, or connected to.
- No database, account, grant, credential, DPAPI secret, AppKey, or token was created or modified.
- No named pipe was opened as a client or used for communication.
- No service, scheduled task, listener, or process was started or stopped.
- Test commands ran library/integration test harnesses with mocked boundaries, not the Runtime Manager CLI.
- The Release build compiled the artifact but did not run or install it.

---

## 14. Confirmation of untouched resources

Final read-only verification at `2026-11-24T20:14:23.8528828+06:00`:

| Resource | Observation |
|---|---|
| R20 Install ID | `install_id=45f25f78443b8524`; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` — unchanged |
| R20 state files | Only `install.id` present; `control.token`, `runtime.json`, `helper.log`, `runtime-state.v2`, `mariadb-identity.json`, and `secrets` absent — unchanged |
| R20 datadir | `0` entries — unchanged |
| R20 authoritative config | SHA-256 `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` — unchanged |
| R16 binary | SHA-256 `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` — unchanged |
| PID `15988` | Exists; image `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe`; SHA-256 `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`; owner SID `S-1-5-21-2084447576-299464282-1451329343-1001` — unchanged, untouched |
| Relevant named pipes | Only `ApplyMate.RuntimeManager.a304d6e20cea167d` and `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d`; no R20 pipes — untouched |
| Port `3313` | `0` listeners — unchanged |
| Port `3306` | One `mysqld.exe` listener, PID `6948`, owner `OFFICE-DESKTOP\Admin` / SID `S-1-5-21-2084447576-299464282-1451329343-1001`; image path not readable with current token — not connected to, modified, stopped, or attributed to ApplyMate |
| Port `3307` | `0` listeners |
| R11 binary | SHA-256 `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — unchanged |
| R8 binary | SHA-256 `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` — unchanged |
| XAMPP | No R27 command referenced or wrote any XAMPP path; XAMPP rejection was tested only with a synthetic string in a unit test |
| Backups / protected queue jobs | Not accessed, modified, deleted, or used |
| Git state | Staged entries `0`; no commit, push, stash, reset, stage, or ref change was performed |

The only repository changes made by R27 are the four source files listed in section 7 and this report. A new build artifact was created in the temporary R27 target directory; it was not installed into R20.

---

## 15. Final verdict

**PASS.**

The R26 critical entrypoint gate is resolved: the existing `FirstRunCoordinator` is now exposed through a supported, explicit, documented CLI route. Default mode is read-only preflight; mutation requires literal `--execute`. Strict argument, path, root, and Install ID validation is enforced before coordinator invocation, and all offline validation passed.

This does **not** authorize live provisioning. The new Release artifact must be reviewed and separately authorized before any first-run command is executed. Stopping immediately after this report as required.
