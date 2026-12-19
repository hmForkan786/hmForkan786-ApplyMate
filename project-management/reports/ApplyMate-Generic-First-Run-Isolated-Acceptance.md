# ApplyMate — Isolated Generic First-Run Acceptance

**Date:** 2026-11-26  
**Type:** Disposable local acceptance with fixtures and mocks  
**Fixed project root:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**Implementation acceptance report:** `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md`  
**Final verdict:** **PASS**

This is isolated acceptance only. It verifies that Generic First-Run Provisioning can initialize identity, user state, runtime configuration paths, and retry/fail-closed behavior without R16-specific assumptions. It is **not** production provisioning, live MariaDB acceptance, live named-pipe acceptance, installer acceptance, or final release acceptance.

No source code was changed for this task. The original seven product goals and all unrelated working-tree changes were preserved.

---

## 1. Disposable test environment

### Target selection

Before creating the test root, the exact base path was checked:

```text
C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run
```

Observed result: `BASE_EXISTS=False`.

A new unique run directory was then created; its absence was checked immediately before creation. Nothing was overwritten.

### Recorded test paths

| Purpose | Exact path |
|---|---|
| Acceptance root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442` |
| Redirected `TEMP` / `TMP` | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442\tmp` |
| Redirected `APPDATA` | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442\env-appdata` |
| Logs | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442\logs` |
| Path manifest | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442\acceptance-paths.txt` |

The selected root is outside the project root and outside `%APPDATA%\ApplyMate`. It is not `C:\Program Files\ApplyMate`, not the development runtime state, and not any existing user installation state.

### Environment isolation

For every test command, the spawned process received:

```powershell
$root = 'C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Generic-First-Run\Run-20261126-183701-4c0aa442'
$env:TEMP = Join-Path $root 'tmp'
$env:TMP = $env:TEMP
$env:APPDATA = Join-Path $root 'env-appdata'
```

This redirected Rust `temp_dir()` fixtures, PHP temporary files, and APPDATA-based resolution into the disposable root. Rust commands also used the VS Build Tools environment because `link.exe` is not on the default `PATH`:

```text
C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat
```

A post-run check confirmed focused fixture directories such as `applymate-generic-first-run-*` were created under the acceptance `tmp` directory.

---

## 2. Scenario results

| # | Scenario | Result | Evidence |
|---:|---|---|---|
| 1 | New generic installation root accepted | **PASS** | `generic_install_root_is_accepted_with_separate_user_state` passed. Explicit `--install-root` and separate `--user-data-root` produced `FirstRunLayout::UserData`, preflight exit `0`, and zero execute calls. |
| 2 | Relative installation root rejected | **PASS** | `relative_install_root_is_rejected` passed with `malformed_install_root`. |
| 3 | New installation identity generated in isolated test state | **PASS** | `new_installation_provisions_state_and_datadir_once`, `missing_install_id_generates_valid_lowercase_hex_id`, and `successful_provisioning_creates_all_four_files_with_expected_formats` passed. |
| 4 | Existing valid identity preserved | **PASS** | `existing_install_id_is_preserved` and `valid_existing_install_id_is_reused_and_bytes_unchanged` passed; bytes were identical before and after. |
| 5 | Existing control token never overwritten | **PASS** | `existing_control_token_is_never_overwritten` passed with zero state and initializer calls and unchanged token bytes. |
| 6 | Required state directories created correctly | **PASS** | `new_installation_provisions_state_and_datadir_once` and `current_user_only_permissions_are_enforced_on_created_state` passed; fixture state directories were created under the acceptance root. |
| 7 | Invalid path and reparse-point cases fail closed | **PASS** | `path_containment_and_reparse_boundaries_are_enforced`, `override_outside_user_data_is_rejected`, `config_and_data_overrides_outside_user_data_are_rejected`, and `equal_user_data_path_overrides_are_rejected` passed. |
| 8 | Interrupted provisioning can safely retry | **PASS** | `partial_state_blocks_execution_until_it_is_repaired` passed: partial state returned `PartiallyProvisioned` with `0` state calls and `0` init calls; the repaired retry completed with `1` and `1`. |
| 9 | Conflicting identity is rejected | **PASS** | `conflicting_mariadb_identity_fails_before_mutation` passed with `identity_record_conflict`, zero state calls, and zero initializer calls. |
| 10 | Missing MariaDB payload produces a clear failure | **PASS** | `missing_mariadb_payload_fails_before_coordinator` passed with output `code=runtime_payload_missing` and zero coordinator calls. |
| 11 | Development and production paths remain separate | **PASS** | `development_and_production_roots_are_separate` passed; the XAMPP development root produced `xampp_path_rejected` and the production policy root is `C:\Program Files\ApplyMate`. |
| 12 | R16-specific paths and IDs are not required | **PASS** | `r16_hardcoding_is_absent_from_production_cli` passed; the production CLI source contains no R16 root or ID requirement. No R16 path was accessed. |
| 13 | Laravel configuration delivery follows the Runtime Manager named-pipe contract | **PASS** | `helper_pipe_name_matches_laravel_client_contract` passed; backend `test_provider_populates_mysql_connection_from_protected_channel` passed with a fake protected client. No live pipe was opened. |
| 14 | Laravel continues to fail closed when Runtime Manager configuration is unavailable | **PASS** | `test_protected_delivery_failure_fails_closed`, `test_local_fallback_does_not_override_disabled_flag`, `test_config_cache_fails_closed_before_protected_fetch`, `test_malformed_pipe_response_fails_closed`, and `test_incomplete_pipe_response_fails_closed` passed. AppKey malformed/incomplete frame tests also passed. |

All 14 required isolated scenarios passed using disposable fixtures and mocks.

---

## 3. Identity creation and preservation evidence

The following test names and assertions were observed in the final Runtime Manager log:

```text
test missing_install_id_generates_valid_lowercase_hex_id ... ok
test successful_provisioning_creates_all_four_files_with_expected_formats ... ok
test valid_existing_install_id_is_reused_and_bytes_unchanged ... ok
test existing_install_id_is_preserved ... ok
test existing_control_token_is_never_overwritten ... ok
test malformed_install_id_fails_before_creating_token_or_other_files ... ok
test current_user_only_permissions_are_enforced_on_created_state ... ok
```

Interpretation:

- An absent install ID is generated as a valid lowercase hexadecimal ID.
- A valid existing install ID is reused byte-for-byte rather than regenerated.
- A malformed existing install ID fails before token or other file creation.
- A pre-existing control token is unchanged.
- Required state files are created with current-user-only permissions.
- All fixture paths were under the recorded disposable acceptance root.

No protected token content was opened, printed, copied, or derived. Evidence is from test assertions and pass/fail names only.

---

## 4. Retry and fail-closed evidence

### Safe retry

`partial_state_blocks_execution_until_it_is_repaired` demonstrated two phases inside separate disposable fixtures:

1. Partial state with an install ID and `runtime.json` returned `PartiallyProvisioned`, with `0` state-provisioning calls and `0` datadir-initialization calls.
2. A repaired fixture with a valid install ID completed with `InitializationCompleted`, `1` state-provisioning call, and `1` initializer call.

### Fail-closed boundaries

The following failures occurred before coordinator execution or mutation:

- `relative_install_root_is_rejected` — malformed relative root.
- `override_outside_user_data_is_rejected` — state override outside user data.
- `config_and_data_overrides_outside_user_data_are_rejected` — config/data override escape.
- `equal_user_data_path_overrides_are_rejected` — state/data collision.
- `path_containment_and_reparse_boundaries_are_enforced` — traversal, overlap, and reparse point.
- `conflicting_mariadb_identity_fails_before_mutation` — foreign install root in identity record.
- `missing_mariadb_payload_fails_before_coordinator` — absent packaged executable.
- Laravel runtime-config tests — unavailable config, disabled local fallback, config cache present, and malformed/incomplete pipe frames.

No destructive retry, overwrite, or fallback path was observed.

---

## 5. MariaDB and named-pipe limitations

### MariaDB

No MariaDB server was started and no datadir was initialized in a real runtime. The only MariaDB behavior exercised was:

- payload presence validation;
- authoritative `my.ini` path and filename validation;
- approved-port policy checking through existing tests;
- datadir classification and initialization through mocks;
- conflict and missing-payload fail-closed paths.

Exact missing prerequisites for live acceptance:

- an approved packaged install root with the verified `mariadb-install-db.exe`, `mysqld.exe`, PHP, Python, and `app\backend` / `app\worker` payload;
- a disposable but real user-data root with valid state and MariaDB identity;
- protected AppDb/helper records provisioned by the existing approved commands;
- a real helper process running under the same Windows account as the Laravel host.

These prerequisites were deliberately not created. The XAMPP database was not used as a substitute.

### Named pipe

No live ApplyMate named pipe was opened. Verification was limited to:

- the Rust/Laravel pipe-name contract test;
- Laravel fake-client configuration delivery;
- malformed and incomplete frame rejection;
- required test-owned helper processes and temporary pipes inside the isolated IPC suite.

Live named-pipe delivery remains blocked by the absence of a real provisioned state directory and production helper process.

---

## 6. Validation commands, counts, and failures

### Focused Generic First-Run tests

Command: `cargo test --test generic_first_run` in `runtime-manager`, with redirected environment.

**Result: 17 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out.**

Log: `focused-generic-first-run.log`

### Full Runtime Manager tests

Command: `cargo test` in `runtime-manager`, with redirected environment.

Two default-parallel attempts were made. Both failed only in the IPC log-bound test:

```text
test logs_are_bounded_and_redacted ... FAILED
test result: FAILED. 30 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

Failure detail:

```text
panicked at tests\ipc.rs:852:5:
tail must be bounded to 64 entries
```

Logs: `runtime-manager-full.log`, `runtime-manager-full-rerun.log`

Focused retry command: `cargo test --test ipc logs_are_bounded_and_redacted -- --exact`

**Focused retry result: 1 passed, 0 failed, 30 filtered out.**  
Log: `ipc-log-focused-rerun.log`

Final full command: `cargo test -- --test-threads=1` in `runtime-manager`, with redirected environment.

**Final result: 822 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out.**  
Log: `runtime-manager-full-serial.log`

| Target | Final result |
|---|---:|
| `src\lib.rs` unit tests | 581 passed |
| `src\main.rs` unit tests | 1 passed |
| `tests\first_run.rs` | 15 passed |
| `tests\generic_first_run.rs` | 17 passed |
| `tests\identity.rs` | 15 passed |
| `tests\install_layout.rs` | 22 passed |
| `tests\ipc.rs` | 31 passed |
| `tests\mariadb_config.rs` | 15 passed |
| `tests\mariadb_init.rs` | 22 passed |
| `tests\php_config.rs` | 13 passed |
| `tests\protected_secret_e2e.rs` | 1 passed |
| `tests\python_config.rs` | 17 passed |
| `tests\recovery.rs` | 12 passed |
| `tests\runtime_preflight.rs` | 51 passed |
| `tests\state_provisioning.rs` | 9 passed |
| Doc-tests | 0 passed |

The two parallel failures are recorded as a pre-existing IPC test-order/timing flake. The isolated IPC test and the complete serial run passed. No source change was made to mask or alter that test.

### Tauri shell tests

Command: `cargo test` in `src-tauri`, with redirected environment.

**Result: 1 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out**, plus `0` main tests and `0` doc-tests.  
Log: `src-tauri-full.log`

### Focused Laravel runtime configuration tests

Command: `php vendor/bin/phpunit tests/Unit/RuntimeDatabaseConfigTest.php tests/Unit/RuntimeAppKeyTest.php` in `backend`, with redirected environment.

**Result: OK (16 tests, 43 assertions).**  
Log: `laravel-focused-runtime.log`

### Backend PHPUnit tests

Command: `php vendor/bin/phpunit` in `backend`, with redirected environment.

**Result: OK (287 tests, 1669 assertions).**  
Log: `backend-phpunit-full.log`

### Root Laravel tests

Command: `php vendor/bin/phpunit` in the project root, with redirected environment.

**Result: OK (60 tests, 249 assertions).**  
Log: `root-phpunit-full.log`

### Frontend checks

Not run. No frontend source change was required or made in this task.

### Warnings

The same five pre-existing Rust compiler warnings seen in the earlier implementation phase remain in unrelated modules. No new warning was introduced by this acceptance task.

---

## 7. Protected-resource confirmation

During this task, no action:

- accessed `C:\ApplyMate-Integration-Test\R16-Isolated\`;
- accessed R11 or R8 protected resources or processes;
- connected to, stopped, restarted, or modified port `3306`;
- connected to any existing database;
- started or initialized MariaDB;
- created real production user state;
- accessed `.env`, production protected tokens, passwords, certificates, or secret content;
- ran migrations or seeders;
- modified Apache or PHP configuration;
- modified production project configuration;
- deleted, moved, or cleaned up any existing file.

The required offline IPC suite spawned isolated test-owned helper processes and temporary pipes under the acceptance root only. Where test fixtures removed files, they removed only files they had created inside the disposable acceptance directory.

Unrelated pre-existing working-tree changes were not staged, reverted, modified, moved, or deleted.

---

## 8. Remaining blockers

These are outside the isolated acceptance scope and do not change the verdict:

1. **Live MariaDB initialization and database provisioning** — blocked by the absence of an approved packaged runtime payload, real isolated user state, MariaDB identity, and protected DB credentials.
2. **Live named-pipe configuration delivery** — blocked by the absence of a real provisioned state directory and a helper process running under the correct Windows account.
3. **HTTP acceptance for `applymate.local`** — blocked because runtime database configuration requires the live helper channel; no HTTP acceptance was run here.
4. **Installer and release acceptance** — explicitly out of scope.
5. **Default-parallel IPC flake** — `logs_are_bounded_and_redacted` failed twice under parallel execution and passed in focused and serial runs. No source change was made in this task; serial execution was used for the final full-suite evidence.

The XAMPP database was not used as a substitute for any blocked scenario.

---

## 9. Final verdict

**PASS**

All 14 required isolated scenarios passed with disposable fixtures and mocks. No source changes were required. Live MariaDB, live named-pipe, installer, and release acceptance remain unclaimed and blocked by the prerequisites listed above. ApplyMate's original seven product goals were preserved.
