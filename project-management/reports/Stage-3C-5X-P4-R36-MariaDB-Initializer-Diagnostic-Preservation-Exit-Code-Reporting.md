# Stage 3C-5X-P4-R36 — MariaDB Initializer Diagnostic Preservation & Exit-Code Reporting

**Final verdict: `PASS`**

Report time: `2026-11-25T13:06:00+06:00`  
Engineering mode: **offline only**  
Approved historical root: `C:\ApplyMate-Integration-Test\R16-Isolated` — **not accessed during R36**  
R34 state: `PARTIALLY_PROVISIONED` — **unchanged**  
R35 verdict: `ROOT_CAUSE_NOT_RECOVERABLE` — R36 does not claim recovery of the original cause.

---

## 1. Scope and authorization boundary

R36 was limited to source inspection, Rust implementation, offline tests, an isolated Windows x64 Release build, artifact verification, and this report.

Explicitly **not performed**:

- No execution of the R27 artifact or any newly built artifact.
- No `first-run --execute`, no `mariadb-install-db.exe`, no `mysqld.exe`.
- No MariaDB initialization, retry, rollback, repair, cleanup, or recovery.
- No database connection, service/process startup, Laravel startup, Worker startup, migration, or job execution.
- No access to `C:\ApplyMate-Integration-Test\R16-Isolated`, including no listing, hashing, or metadata read.
- No inspection, calculation, or publication of `control.token` contents.
- No MariaDB troubleshooting and no configuration/datadir edit.

The R35 recommendation for a separately authorized diagnostic channel was implemented **in code only**. Any future live use remains a separate owner decision requiring a fresh Stage 0 against the actual partial state.

---

## 2. Baseline and protected-resource preservation

R32 remained the authoritative protection baseline. No protected resource was touched.

| Resource | R36 status |
|---|---|
| R34 partial state under `C:\ApplyMate-Integration-Test\R16-Isolated` | Untouched; no access |
| `control.token` | Never read or hashed |
| R11 | `PROTECTED_AT_REST — NOT_ACTIVE`; untouched |
| R8 | Untouched |
| XAMPP / external port `3306` | Untouched; no connection, stop, restart, or reconfiguration |
| Port `3313` | No listener check used for action; no server start or connection |
| Backups, jobs, R27 artifact, unrelated Git files | Untouched |
| Git state | No stage, commit, reset, stash, push, or ref operation |
| Existing uncommitted/unstaged work | Preserved; R36 changed only the listed Rust sources, tests, and this report |

R27 artifact verification is recorded in §13.

---

## 3. Evidence from R34/R35 and the gap addressed

| Item | Historical value |
|---|---|
| R34 verdict | `PARTIAL` |
| R34 state | `PARTIALLY_PROVISIONED` |
| R34 CLI stdout | `first-run mode=execute result=execution_failed stage=datadir_initialization code=mariadb_init_process_failed` |
| R34 CLI stderr | Empty |
| R34 CLI exit | `7` = `EXIT_EXECUTION_FAILED`, **not** a child exit code |
| R35 verdict | `ROOT_CAUSE_NOT_RECOVERABLE` |
| Lost evidence | Child stderr and numeric child exit status were discarded before the CLI boundary |

R34 proved the initializer launched, because `mariadb_init_process_failed` is emitted only after the child returned a non-success status and the child had written its generated `my.ini`. R35 could not recover the numeric status or stderr. R36 closes that observability gap for **future authorized runs** without changing or retrying the R34 execution.

---

## 4. Offline change inventory

| File | Change |
|---|---|
| `runtime-manager/src/diagnostics.rs` | New bounded, redacted, structured diagnostic model; stream drains; redaction; serialization; unit tests |
| `runtime-manager/src/lib.rs` | Registers the `diagnostics` module |
| `runtime-manager/src/mariadb_init.rs` | Adds diagnostic-bearing error/success variants; replaces `Command::output()` with `Command::spawn()` plus bounded concurrent stdout/stderr drains; preserves actual child status |
| `runtime-manager/src/first_run.rs` | Propagates diagnostics through `FirstRunFailure`, `FirstRunStatus`, and `format_status()`; records final validation outcome |
| `runtime-manager/src/first_run_cli.rs` | Emits `cli_exit=` and `diag={...}`; adds CLI diagnostic/exit-code tests |
| `runtime-manager/tests/mariadb_init.rs` | Offline runner tests for child exit, spawn, observation, success, redaction, truncation, invalid UTF-8, empty output, and abnormal termination |
| `runtime-manager/tests/first_run.rs` | Coordinator propagation and spawn-failure mapping tests |
| This report | R36 evidence and verdict |

No configuration, state file, datadir, credential, token, process, service, or unrelated source file was modified.

---

## 5. Structured diagnostic contract

`InitDiagnostic` is constructed only after raw child output has been bounded and redacted. It carries:

| Field | Rendered name / behavior |
|---|---|
| Timestamp | `ts_ms=<unix_ms>` |
| Operation | `operation=mariadb_initialize_datadir` |
| Executable identity | Redacted executable path plus pinned `exe_sha256=<INIT_EXE_SHA256>` |
| Category | `process_spawn_failed`, `process_observation_failed`, `initializer_nonzero_exit`, or `none` for success |
| Child exit | `child_exit=<integer>` when observed; `child_exit=none` when no child status exists |
| Termination mode | `normal_exit=true|false` |
| stdout | Redacted, bounded text, `stdout_bytes`, `stdout_truncated`, `invalid_stdout_utf8` |
| stderr | Redacted, bounded text, `stderr_bytes`, `stderr_truncated`, `invalid_stderr_utf8` |
| OS error | Safe `os_error=<class>` and `os_code=<raw_os_error>` when available |
| Final validation | `not_evaluated`, `process_succeeded`, `datadir_verified`, or `failed` |

`report_fields()` produces one stable, newline-free line suitable for CLI output and future reporting surfaces.

`process_observation_failed` is an additional category introduced so `wait()` or stream-drain failures do not fabricate a child exit code.

---

## 6. Process runner and exit-code propagation

Production `CommandInitRunner::run()` now:

1. Calls `Command::new(executable).args(args)` with piped stdout/stderr and no shell.
2. Uses `spawn()`; spawn failure becomes `InitError::SpawnFailed` with a diagnostic and `child_exit_code = None`.
3. Drains stdout and stderr concurrently on bounded threads, retaining at most `MAX_DIAGNOSTIC_BYTES = 4096` bytes per stream while counting all discarded bytes.
4. Calls `child.wait()`; wait/drain failure becomes `InitError::ProcessObservationFailed` with `child_exit_code = None`.
5. Preserves `status.success()`, `status.code()`, and normal/abnormal termination in `InitOutput`.
6. Constructs `InitError::ProcessFailed { status, diagnostic }` for non-success children or `InitSuccess { diagnostic, .. }` for successful children.

The numeric child code is never replaced by the CLI exit code. A child exit `7` is carried as `status = Some(7)` and rendered as `child_exit=7`. Spawn and observation failures never invent a child code.

No `current_dir()`, environment mutation, caller-supplied executable path, shell string, credential argument, or service action was added.

---

## 7. Redaction, bounding, and encoding safety

Diagnostics are sanitized at construction, before CLI display or any persisted/report surface can observe them.

- Raw child stdout/stderr is not retained in the diagnostic model.
- Each stream is capped at `4096` bytes; excess bytes are drained and counted.
- Truncation is explicit via `stdout_truncated` / `stderr_truncated` and original byte counts.
- Invalid UTF-8 is handled with lossy conversion plus `invalid_*_utf8=true`.
- Empty output is explicit via zero byte counts and empty text.
- Newlines, carriage returns, and tabs are inlined before output.
- Redaction layers cover:
  - Existing `logging::redact` token patterns.
  - Password, passwd, pwd, pass, secret, token, control token, plaintext, credential, API key, app key, and authorization assignments.
  - `Bearer` / `Basic` authorization values.
  - Credential-bearing CLI flags such as `--password=`, `--token=`, `--api-key=`, and `--auth=`.
  - Windows `Users\<name>` and `Users/<name>` path components.

Redaction is applied to multiline stderr and executable paths as well as single-line output. Synthetic secret values used in tests are replaced with redaction markers and do not reach the report.

---

## 8. Coordinator propagation and final validation

`FirstRunCoordinator` now carries diagnostics without changing its stage order or mutation boundaries:

- `InitError::diagnostic()` supplies already-redacted diagnostics to `init_failure()`.
- `FirstRunFailure.diagnostic` carries the diagnostic for CLI failure output.
- `FirstRunStatus.initializer_diagnostic` carries the diagnostic for successful execution status.
- `format_status()` appends `init_diag={...}` when a diagnostic exists.
- `init_failure()` maps spawn, observation, and process failures to `DatadirInitialization` without losing the child code or category.
- Post-verification failures attach the same diagnostic with `final_validation=failed`.
- A successful child process is only `process_succeeded`; it is promoted to `datadir_verified` only after the existing R24 state and datadir checks pass.

R22 Install ID preservation, R23 argument contract, R24 sequencing, read-only preflight, provisioning authorization boundaries, and datadir classification behavior remain unchanged.

---

## 9. CLI display and exit-status separation

`failure_outcome()` now emits:

```text
first-run mode=<mode> result=<category> stage=<stage> code=<code> cli_exit=<cli_exit> diag={...}
```

Key behavior:

- `cli_exit=7` remains the Runtime Manager CLI category `EXIT_EXECUTION_FAILED`.
- The child initializer code appears only as `child_exit=<integer>` inside `diag={...}`.
- A child exit `7`, `42`, or any other observed value is reportable independently of `cli_exit=7`.
- Spawn and observation failures render `child_exit=none`.
- The old raw `detail` string is not printed by the CLI.
- Successful status output can include `final_validation=datadir_verified` after real verification.
- R27 argument syntax (`--isolated-root <dir>` and optional `--execute`) and the legacy provision command whitelist are unchanged.

---

## 10. Contract preservation review

| Contract | Result |
|---|---|
| R22 Install ID preservation | Unchanged; no read or write of real state during R36 |
| R23 fixed args: `--config=`, `--datadir=`, `--port=3313` | Unchanged |
| Approved port, basedir, datadir, and config identity checks | Unchanged |
| R24 coordinator stage ordering and preflight/execute split | Unchanged |
| Read-only default preflight | Unchanged |
| Explicit `--execute` authorization boundary | Unchanged |
| R27 CLI syntax and exit constants | Unchanged |
| Legacy 20-command provisioning whitelist | Unchanged by test |
| No shell, environment injection, or `current_dir()` | Confirmed |
| No service, process startup, DB connection, Laravel, or Worker action | Confirmed |

The only intentional behavioral addition is the safe diagnostic channel.

---

## 11. Formatting and focused offline tests

Command environment: isolated `CARGO_TARGET_DIR=C:\Users\Admin\AppData\Local\Temp\opencode\r36-release-target`; Visual Studio x64 Build Tools environment initialized for the MSVC linker.

`cargo fmt --all -- --check`: **PASS** (no diff).

| Focused target | Result |
|---|---|
| `cargo test --lib diagnostics` | `14 passed; 0 failed` |
| `cargo test --test mariadb_init` | `22 passed; 0 failed` |
| `cargo test --test first_run` | `15 passed; 0 failed` |
| `cargo test --lib first_run_cli::tests` | `23 passed; 0 failed` |

Covered cases include spawn failure, observation failure, child exit `7`, child exit differing from CLI exit, success category, abnormal termination, token/password/header/CLI-flag/Windows-user redaction, multiline stderr, invalid UTF-8, empty output, oversized output, truncation counters, and absent fabricated child codes.

---

## 12. Full relevant Rust suite

Command: `cargo test -- --test-threads=1`.

Single-threading was used for deterministic execution of temporary-directory tests. All test binaries passed.

| Test binary | Passed | Failed |
|---|---:|---:|
| lib unit tests | 555 | 0 |
| main unit tests | 1 | 0 |
| `first_run` | 15 | 0 |
| `identity` | 15 | 0 |
| `install_layout` | 22 | 0 |
| `ipc` | 31 | 0 |
| `mariadb_config` | 15 | 0 |
| `mariadb_init` | 22 | 0 |
| `php_config` | 13 | 0 |
| `protected_secret_e2e` | 1 | 0 |
| `python_config` | 17 | 0 |
| `runtime_preflight` | 51 | 0 |
| `state_provisioning` | 9 | 0 |
| doc tests | 0 | 0 |
| **Total** | **767** | **0** |

---

## 13. Isolated Release build and artifact verification

Command: `cargo build --release --target x86_64-pc-windows-msvc` with the isolated R36 target directory.

| Item | Value |
|---|---|
| Target directory | `C:\Users\Admin\AppData\Local\Temp\opencode\r36-release-target` |
| R36 artifact | `C:\Users\Admin\AppData\Local\Temp\opencode\r36-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Build result | `Finished release profile [optimized]` |
| R36 length | `4,135,424` bytes |
| R36 SHA-256 | `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1` |
| R36 PE machine | `0x8664` (x64) |
| R27 artifact | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| R27 length | `4,088,832` bytes — unchanged |
| R27 SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` — unchanged |

The protected R27 historical artifact was not overwritten. The R36 artifact was not executed.

---

## 14. Deviations, warnings, and explicit no-live confirmation

- No build or test failures occurred.
- Four pre-existing non-fatal compiler warnings were observed: two unused `status` bindings in `laravel_probe.rs`, one unused `keys` binding in `process_registry.rs`, and one unused `ProductionHealthProbe` alias in `worker_probe.rs`. None was introduced by the diagnostic change and none affects the verdict.
- No MariaDB root-cause troubleshooting was attempted.
- No live diagnostic run was authorized or performed; the improved diagnostics are therefore verified only by mocked offline tests.
- No R16/state/datadir access occurred, so the R34 partial state is unchanged by construction.
- No real password, token, authorization value, or `control.token` content was read, displayed, hashed for publication, or written to this report.
- No process, service, listener, pipe, mutex, database record, backup, job, or protected installation was changed.

---

## 15. Final verdict

**`PASS`**

All PASS conditions are met:

1. Child process status is propagated without conversion to the CLI exit code; an observed child `7` is reportable as `child_exit=7`.
2. Spawn and observation failures explicitly report `child_exit=none` and never fabricate a child code.
3. stdout/stderr, executable identity, OS error class/code, timestamps, operation, truncation, invalid UTF-8, empty output, and final validation are preserved in a structured diagnostic.
4. Redaction and bounded capture occur before CLI/display/persistence surfaces.
5. Formatting check passed; focused diagnostics, initializer, coordinator, and CLI tests passed; all `767` relevant Rust tests passed with zero failures.
6. Isolated Windows x64 Release build succeeded; PE machine is `0x8664`; SHA-256 is `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1`.
7. R27 artifact remains unchanged at the expected hash and length.
8. R34 partial state and all R32-protected resources were untouched; no live provisioning, recovery, database, service, Laravel, or Worker action was performed.
