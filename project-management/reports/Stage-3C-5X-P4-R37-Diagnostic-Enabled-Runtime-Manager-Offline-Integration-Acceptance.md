# Stage 3C-5X-P4-R37 — Diagnostic-Enabled Runtime Manager Offline Integration Acceptance

**Final verdict: `PASS`**

Report time: `2026-11-25T13:35:04+06:00`  
Mode: offline integration acceptance only  
R34 installation `C:\ApplyMate-Integration-Test\R16-Isolated`: **not accessed, not modified**  
R36 artifact: verified, not rebuilt, not executed.

---

## 1. Final verdict

`PASS`

All required integration scenarios passed using isolated fixtures and mocked initializer seams. The full chain `MariaDB Initializer → FirstRunCoordinator → Runtime Manager CLI` was exercised through public seams without changing project source or starting any live process.

PASS conditions satisfied:

- R36 artifact verified at the expected hash and x64 PE architecture.
- All integration scenarios A–H passed, including a post-success validation-failure case.
- Child exit codes are reported separately from CLI exit codes.
- No child exit code is fabricated for spawn or observation failures.
- Synthetic secrets did not reach CLI output, serialized diagnostics, or persisted diagnostic fixtures.
- Default preflight remains read-only.
- Backward-compatibility suites passed.
- Full relevant Rust suite passed: `767 passed; 0 failed`.
- R27 artifact unchanged; R34 partial state and all protected resources untouched.

---

## 2. R36 artifact verification

Existing artifact only; no rebuild was performed.

| Field | Value |
|---|---|
| Path | `C:\Users\Admin\AppData\Local\Temp\opencode\r36-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Readable | Yes |
| Length | `4,135,424` bytes |
| SHA-256 | `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1` |
| Expected SHA-256 | Same — match |
| PE machine | `0x8664` (Windows x64) |
| COFF timestamp | `1795590345` = `2026-11-25T07:05:45Z` |
| Last write UTC | `2026-11-25T07:05:45.3467521Z` |
| Build identity | R36 isolated release target `x86_64-pc-windows-msvc` |
| Executed during R37 | No |

The artifact was read only for hash, size, PE header, and timestamp verification.

---

## 3. Source implementation review

Reviewed without modification:

- `project-management/reports/Stage-3C-5X-P4-R36-MariaDB-Initializer-Diagnostic-Preservation-Exit-Code-Reporting.md`
- `project-management/reports/Stage-3C-5X-P4-R35-MariaDB-Initialization-Failure-Diagnosis-Partial-State-Assessment.md`
- `project-management/reports/Stage-3C-5X-P4-R34-Reauthorized-Live-First-Run-Provisioning-Acceptance.md`
- `project-management/baselines/ApplyMate-Protected-Baseline-R32.md`
- `runtime-manager/src/diagnostics.rs`
- `runtime-manager/src/mariadb_init.rs`
- `runtime-manager/src/first_run.rs`
- `runtime-manager/src/first_run_cli.rs`
- `runtime-manager/src/lib.rs`
- `runtime-manager/tests/mariadb_init.rs`
- `runtime-manager/tests/first_run.rs`

The implementation matches the R36 documented contract:

- `Command::spawn()` with bounded concurrent stdout/stderr drains; no shell, environment injection, or `current_dir()`.
- `spawn`, observation, and nonzero-exit failures are distinct categories.
- Actual child status is retained and rendered as `child_exit=<integer>`; unavailable status is `child_exit=none`.
- `InitDiagnostic` carries timestamp, operation, redacted executable identity, SHA-256 pin, category, exit status, termination mode, bounded streams, OS error class/code, and final validation.
- `FirstRunFailure` and `FirstRunStatus` carry the diagnostic through the coordinator.
- CLI emits `cli_exit=<CLI code>` and `diag={...}` separately.
- Child success is `process_succeeded` until real post-verification promotes it to `datadir_verified`.

No implementation defect was found, so no affected acceptance test was stopped and no source was patched.

Source hashes were identical before and after R37:

| File | SHA-256 |
|---|---|
| `src/diagnostics.rs` | `320F171ACB0500C5C280E024320FFCDC01BB53F35189463247EB639A5D4F1F09` |
| `src/mariadb_init.rs` | `F549EDA06300826E6956CC8688905DAD9491515C909AFE624EACF0A285B60A5B` |
| `src/first_run.rs` | `4E54BE0F1FC2BF90CB8654BE8EB8205BB85FECEFB00233771824BEC805B7B579` |
| `src/first_run_cli.rs` | `67B4D741A89D738792D8F30B5697769B72791CC88CE1768AF01CDF86BC86D1BA` |
| `src/lib.rs` | `D4034F73E8253BD088F1C1CF0F5FCFAB45D6AA9C43569D9BFFF5CEFB967495D8` |
| `tests/mariadb_init.rs` | `3C41F062A1C5A40C0A236D4F1053DD6482024EEFD751A1670B30C7593541D183` |
| `tests/first_run.rs` | `445A77A1A4CC0231105EB885A05738C44E5EAB45BEE45E8A838CB92FEBFF6F5E` |

`cargo fmt --all -- --check` also passed with no diff.

---

## 4. Test fixture isolation evidence

A disposable harness was created outside the repository at:

`C:\Users\Admin\AppData\Local\Temp\opencode\r37-harness`

Dedicated fixture root:

`C:\Users\Admin\AppData\Local\Temp\opencode\r37-fixtures`

Each test created a unique subdirectory under that root containing:

- Synthetic `install.id`.
- Synthetic `control.token` record with synthetic token material only.
- Synthetic `runtime.json` and empty `helper.log`.
- Synthetic `appdata/mariadb/my.ini` using port `3313`, approved loopback bind, approved charset/collation/engine, and fixture-based basedir/datadir.
- Empty `appdata/database`.
- A fake executable path that was never created or launched.

No production or existing installation state was reused. No R16 path was present in the harness code, fixture paths, commands, or assertions. No real MariaDB executable, server, credential, or token was read or copied.

The harness implemented public seams only:

- `RequestValidator` returning the synthetic `FirstRunRequest`.
- `ArtifactVerifier` returning a synthetic executable path.
- `InitRunner` returning mocked `InitOutput` / `InitError` values.
- `DatadirInitializer` delegating to real `mariadb_init::initialize_datadir()` with the mock runner.
- `FirstRunCliCoordinator` delegating to real `FirstRunCoordinator`.

After the run, narrow cleanup removed only the harness-created subdirectories. Final fixture root child count: `0`.

---

## 5. Successful initializer result

Test: `a_successful_initializer_propagates_verified_diagnostic` — **PASS**

- Mock child launched through the initializer seam; initializer call count `1`.
- Child status `Some(0)` preserved as `child_exit=0`.
- Coordinator received the structured success diagnostic.
- CLI result: `execution_completed`, exit `0`.
- Diagnostic category: `none` (success).
- Initializer-stage final validation: `process_succeeded`.
- Coordinator/CLI final validation: `datadir_verified` after mock datadir markers were verified.

Companion test: `a_successful_child_without_datadir_validation_is_not_reported_as_success` — **PASS**

- Child returned `0`, but no initialized datadir markers were written.
- CLI result: `execution_failed`, exit `7`.
- Stage: `post_initialization_verification`.
- Code: `datadir_verification_incomplete`.
- Final validation: `failed`.
- Child exit remained `0`; success was not inferred from child exit alone.

---

## 6. Child exit `7` result

Test: `b_child_exit_seven_is_preserved_and_not_misclassified_as_spawn_failure` — **PASS**

- Mock child launched and returned `status = Some(7)`, `normal_exit = true`.
- Diagnostic category: `initializer_nonzero_exit`.
- Child code: `child_exit=7`.
- CLI status: `cli_exit=7`, `EXIT_EXECUTION_FAILED`.
- Failure code: `mariadb_init_process_failed`.
- `process_spawn_failed` did not appear in the output.
- Sanitized stderr context `keep this context` reached the final CLI output.
- Coordinator diagnostic final validation remained `not_evaluated`.

The CLI value `7` was not used as a substitute for the child value; both were independently asserted.

---

## 7. Different child and CLI exit-code result

Test: `c_child_and_cli_exit_codes_remain_distinct` — **PASS**

- Mock child returned `status = Some(42)`.
- CLI output contained `cli_exit=7`.
- CLI output contained `child_exit=42`.
- CLI process exit was `7`, not `42`.
- Captured diagnostic child code was `Some(42)`.
- No fabricated child code was generated.

This confirms the two values remain separately labeled and neither overwrites the other.

---

## 8. Spawn-failure result

Test: `d_spawn_failures_have_no_child_exit_and_keep_os_error_class` — **PASS**

Three synthetic spawn failures were exercised:

| Synthetic condition | OS error class | Category | Child exit |
|---|---|---|---|
| Executable not found | `not_found` | `process_spawn_failed` | `none` |
| Permission denied | `permission_denied` | `process_spawn_failed` | `none` |
| Other supported failure | `invalid_input` | `process_spawn_failed` | `none` |

For all three:

- CLI exit was `7`.
- CLI output contained `child_exit=none`.
- Captured diagnostic category was `ProcessSpawnFailed`.
- Captured `os_error.class` matched the expected class.
- No child exit status was invented.

---

## 9. Secret-redaction end-to-end result

Test: `e_secrets_are_redacted_across_initializer_coordinator_cli_and_persisted_output` — **PASS**

The complete path `Mock Child Output → Initializer → Coordinator → CLI` was exercised with synthetic values only.

Covered:

- Token-like value.
- Password assignment.
- Authorization header with bearer value.
- Credential-bearing CLI argument.
- Windows user path component.
- Multiline stderr.
- Invalid UTF-8 bytes.
- Empty stderr.
- Oversized stderr with truncation.

Verified:

- No raw synthetic secret appeared in CLI output.
- No raw synthetic secret appeared in serialized `report_fields()`.
- No raw synthetic secret appeared in a persisted diagnostic fixture written from CLI output.
- Redaction markers `[REDACTED]` and `<redacted>` were present.
- Useful non-secret context `keep=context` survived.
- Invalid UTF-8 output reported `invalid_stderr_utf8=true` while retaining safe text.
- Empty output reported `stderr_bytes=0` and was not classified as success.
- Oversized output reported `stderr_truncated=true` with `stderr_bytes=9033`.

The literal synthetic secret values are deliberately not reproduced in this report.

---

## 10. Abnormal termination result

Test: `f_abnormal_termination_invents_no_normal_exit_code` — **PASS**

- Mock child output had `status = None`, `normal_exit = false`.
- CLI output contained `child_exit=none` and `normal_exit=false`.
- CLI output contained `cli_exit=7`, so CLI status remained separately identifiable.
- Safe diagnostic context `abnormal termination context` was preserved.
- No normal child exit code was invented.

Under the implemented R36 contract, abnormal termination remains in category `initializer_nonzero_exit` with `normal_exit=false` and unavailable child code. No dedicated abnormal-termination category exists; this is recorded as a limitation in §18 rather than treated as a defect.

---

## 11. Observation-failure result

Test: `g_observation_failure_is_not_reported_as_a_child_exit` — **PASS**

- Mock observation failure used `io::ErrorKind::BrokenPipe`.
- Failure category: `process_observation_failed`.
- Code: `mariadb_init_process_observation_failed`.
- Stage: `datadir_initialization`.
- OS class: `broken_pipe`.
- Child status: `child_exit=none`.
- CLI status: `cli_exit=7`.
- Captured diagnostic child code: `None`.

The failure was not misclassified as a normal child exit or as a nonzero child exit with a known code.

---

## 12. Read-only preflight compatibility result

Test: `h_default_preflight_is_read_only_and_never_invokes_the_initializer` — **PASS**

- Command path used default mode without `--execute`.
- CLI result: `preflight_passed`, exit `0`.
- Output included `initializer=false`.
- Initializer call count: `0`.
- State provisioner call count: `0`.
- Full fixture tree snapshot was byte/path identical before and after.
- No datadir marker was created.
- No process, service, database connection, or credential generation occurred.

Companion test: `h_preflight_does_not_expose_an_initializer_diagnostic` — **PASS**

- Preflight output contained no `diag={...}` and no `child_exit=`.
- Initializer call count remained `0`.

---

## 13. Backward-compatibility test results

| Area | Command | Result |
|---|---|---|
| Formatting | `cargo fmt --all -- --check` | PASS, no diff |
| Diagnostics unit tests | `cargo test --lib diagnostics` | `14 passed; 0 failed` |
| R22 state provisioning | `cargo test --test state_provisioning` | `9 passed; 0 failed` |
| R23 initializer contract | `cargo test --test mariadb_init` | `22 passed; 0 failed` |
| R24 coordinator | `cargo test --test first_run` | `15 passed; 0 failed` |
| R27 CLI / whitelist | `cargo test --lib first_run_cli::tests` | `23 passed; 0 failed` |
| R37 integration harness | `cargo test --test integration -- --test-threads=1` | `10 passed; 0 failed` |

Confirmed unchanged:

- Approved MariaDB version metadata contract.
- Port `3313`, loopback bind, basedir, datadir, and config validation.
- R27 CLI argument syntax and exit constants.
- Existing provisioning whitelist.
- Default read-only preflight behavior.
- R22 Install ID preservation behavior.

---

## 14. Full test-suite results

Command: `cargo test -- --test-threads=1` with an isolated R37 debug target directory.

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

The standalone harness added `10 passed; 0 failed` outside the repository suite. No repository source was modified to create or run it.

---

## 15. R27 artifact preservation evidence

| Field | Value |
|---|---|
| Path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Length | `4,088,832` bytes — unchanged |
| SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` — unchanged |
| PE machine | `0x8664` |
| COFF timestamp | `1795529624` = `2026-11-24T14:13:44Z` |
| Last write UTC | `2026-11-24T14:13:44.4481779Z` |
| Action during R37 | Read-only hash/header verification |

R27 was not rebuilt, replaced, patched, copied over, or executed.

---

## 16. R34 partial-state preservation statement

The R34 installation at `C:\ApplyMate-Integration-Test\R16-Isolated` was treated as historical evidence only.

R37 performed:

- No directory listing of the R16 root.
- No hash, metadata, or content read of any R16 file.
- No `control.token` inspection.
- No datadir inspection or cleanup.
- No `first-run --execute` against R16.
- No retry, rollback, repair, or recovery.
- No Install ID, config, state, or credential modification.

The known R34 state remains `PARTIALLY_PROVISIONED` with `my.ini` present but no verified system tables.

---

## 17. Protected-resource safety confirmation

R32 remained authoritative. Confirmed:

- R11 not launched or contacted; remains `PROTECTED_AT_REST — NOT_ACTIVE`.
- R8 not launched or modified.
- XAMPP not modified or controlled.
- Port `3306` not connected to, stopped, restarted, or reconfigured.
- Port `3313` had no server start or connection attempt.
- MariaDB initializer and server were not executed.
- Backups, jobs, Laravel, Worker, database connections, migrations, and seeders were untouched.
- R27 and R36 release artifacts were not modified.
- Unrelated Git files were not modified; no stage, commit, reset, stash, or push occurred.
- No process, service, pipe, mutex, credential, or token was created outside the disposable synthetic fixture.

---

## 18. Remaining limitations

1. No live diagnostic run was performed. R37 validates the code path through mocks only; the real R34 root cause remains unknown and unrecovered.
2. Abnormal termination is represented by `normal_exit=false` and `child_exit=none` inside category `initializer_nonzero_exit`; there is no separate abnormal-termination category in R36.
3. Spawn failures were simulated with synthetic `io::ErrorKind` values, not actual OS-level `CreateProcess` failures.
4. Diagnostics are structured in memory and emitted through CLI/report strings; R37 persisted a fixture only to prove redaction, not to introduce a durable diagnostic store.
5. Synthetic fixtures cannot reproduce every real filesystem ACL, service, or dependency condition of the R16 installation.
6. The original R34 child stderr and numeric status remain permanently unavailable; R37 does not attempt to reconstruct them.

None of these limitations affects the offline integration verdict.

---

## 19. Recommended next phase

No live action is authorized by R37.

If the owner chooses to continue toward a real diagnostic run, the next phase should:

1. Begin with a fresh Stage 0 gate against the actual `PARTIALLY_PROVISIONED` R34 state, not the old empty-datadir gate.
2. Make an explicit decision about the `Partial` datadir; the existing initializer refuses it, so a blind retry is not a valid plan.
3. Authorize a single bounded diagnostic execution only after that decision, using the verified R36 artifact or a separately approved successor.
4. Capture `child_exit`, `normal_exit`, redacted stdout/stderr, OS error class/code, and final validation into a controlled evidence file.
5. Do not proceed to datadir repair, credential changes, server startup, database connection, Laravel startup, Worker startup, or migrations without further explicit authorization.

Until such a decision, preserve the R34 partial installation exactly as it currently exists.
