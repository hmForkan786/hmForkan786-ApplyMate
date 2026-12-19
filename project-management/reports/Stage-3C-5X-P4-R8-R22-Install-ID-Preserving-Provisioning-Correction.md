# Stage 3C-5X-P4-R8-R22 — Install ID-Preserving Provisioning Correction

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R22  
**Type:** Source correction, offline tests, separate Release build; no installation or live execution  
**Verdict:** **PASS** — first-run provisioning now preserves an existing valid Install ID, rejects conflicting/malformed state before any writes, and all permitted validation passed.

---

## 1. Exact files changed

| File | Change |
|---|---|
| `runtime-manager/src/state.rs` | Added an explicit internal `InstallIdPolicy`, moved `provision()` to the preserving policy, added `provision_with_install_id_policy()`, reordered preflight before any filesystem creation, and changed the write order so `control.token` is written last. |
| `runtime-manager/tests/state_provisioning.rs` | New focused integration test file with 9 tests using unique temporary directories. No real installation path is referenced. |

Files intentionally **not** changed:

- `runtime-manager/src/main.rs` — CLI routing and syntax unchanged.
- `runtime-manager/src/win.rs` — existing `CurrentUserDacl`, `create_private_dir()`, `create_private_file()`/`CREATE_NEW`, and CSPRNG primitives reused unchanged.
- All MariaDB, DPAPI, lifecycle, Tauri, installer, application payload, and configuration files.

A separate Release artifact was generated under `runtime-manager/target/`; it was not installed or executed.

---

## 2. Install ID preservation implementation

### Policy

`state.rs` now exposes:

```rust
pub enum InstallIdPolicy {
    GenerateNew,
    PreserveExisting,
}
```

- `GenerateNew` generates a fresh 16-character lowercase hex ID only when no `install.id` exists. It refuses to overwrite an existing ID, preserving `CREATE_NEW` semantics.
- `PreserveExisting` validates and reuses an existing valid `install.id` byte-for-byte, without rewriting the file.

The existing public wrapper keeps all callers compatible:

```rust
pub fn provision(state_dir: &Path) -> Result<PathBuf, String> {
    provision_with_install_id_policy(state_dir, InstallIdPolicy::PreserveExisting)
}
```

Therefore the supported CLI command `provision --state-dir <dir>` now preserves the R20 Install ID by default. No CLI option was added.

### Resolution logic

Before any provisioning file is touched:

1. If `install.id` is absent, generate a new 8-byte CSPRNG value and encode it as 16 lowercase hex characters.
2. If `install.id` is present, call `state::install_id()`:
   - valid value → reuse the exact string and set `must_write_install = false`;
   - malformed value → fail with `install id is malformed; refusing to provision`.
3. Generate the 32-byte control token only after ID resolution succeeds.
4. When `must_write_install` is false, no write API is called on `install.id`, so its bytes, timestamps, and DACL are left untouched.

Existing callers (`main.rs:97`, `tests/ipc.rs:152/599/934`, `server.rs:1456`) continue to call `provision()` and inherit the preserving behavior.

---

## 3. Preflight conflict detection behavior

All checks now run **before** `CurrentUserDacl` directory creation and before any RNG-generated secret material is written:

| Existing state | Result |
|---|---|
| `control.token` present | Immediate refusal: `token already provisioned; refusing to overwrite`. No changes. |
| `runtime.json` present without token | Immediate refusal: `runtime.json already present; refusing to overwrite`. No changes. |
| `helper.log` present without token | Immediate refusal: `helper.log already present; refusing to overwrite`. No changes. |
| `install.id` malformed, token absent | Immediate refusal: `install id is malformed; refusing to provision`. No changes. |
| `install.id` valid, no other provisioning files | Accepted; ID preserved; remaining files created. |
| No ID and no provisioning files | Accepted; new ID and remaining files created. |
| Any other partial combination involving `runtime.json`/`helper.log`/malformed ID | Refused before writes. |

No file is silently overwritten, deleted, truncated, renamed, or replaced. Preflight refusals do not even create the state directory if it was absent.

---

## 4. Partial-state handling

The write order was changed from:

```text
control.token → install.id → runtime.json → helper.log
```

to:

```text
install.id (only when absent) → runtime.json → helper.log → control.token
```

Rationale: `control.token` is the existing “already provisioned” guard. Writing it last ensures that an interruption before token creation does **not** poison the directory with a token-only state. The resulting partial states are handled as follows:

| Interruption point | Resulting files | Next supported behavior |
|---|---|---|
| After new `install.id` only | `install.id` only | Retry succeeds under `PreserveExisting`; ID reused and remaining files created. |
| After `runtime.json` | ID + `runtime.json` | Refused as conflicting partial state; no automatic cleanup. |
| After `helper.log` | ID + `runtime.json` + `helper.log` | Refused as conflicting partial state; no automatic cleanup. |
| After `control.token` | All four files | Token guard refuses further provisioning, as before. |

No automatic delete, overwrite, cleanup, or rollback was added.

---

## 5. File permission and token-format verification

Preserved behavior:

- State directory and files continue to use `CurrentUserDacl` with exactly one current-user ACE.
- All four files continue to be created through `write_private()` → `create_private_file()` with `CREATE_NEW`.
- No permission was weakened; no machine-wide ACL or plaintext secret logging was introduced.
- Install ID format remains `install_id=<16 lowercase hex chars>\n`.
- Token format remains:

```text
v=1
token_hex=<64 lowercase hex chars>
issued_unix_ms=<u64>
expires_unix_ms=<issued + 365 days>
```

- `runtime.json` remains exactly:

```text
{"schema":1,"runtime_state":"stopped"}
```

The focused test `current_user_only_permissions_are_enforced_on_created_state` checks the state directory and all four created files for a single DACL ACE via `GetNamedSecurityInfoW`/`GetAclInformation`, and also checks the current-user DACL directly.

The focused test `successful_provisioning_creates_all_four_files_with_expected_formats` verifies the token schema through both raw field parsing and `state::load_token()`, verifies the 365-day lifetime, verifies lowercase hex, and verifies the unchanged runtime schema.

---

## 6. Focused test results

Command:

```text
cargo test --test state_provisioning
```

Result:

```text
running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Tests executed:

| # | Test | Coverage |
|---:|---|---|
| 1 | `valid_existing_install_id_is_reused_and_bytes_unchanged` | Valid existing ID reused; byte-for-byte unchanged; all four files created. |
| 2 | `missing_install_id_generates_valid_lowercase_hex_id` | Missing ID generates valid 16-character lowercase hex. |
| 3 | `malformed_install_id_fails_before_creating_token_or_other_files` | Malformed ID refuses before any file creation/modification. |
| 4 | `existing_control_token_refuses_without_modifications` | Existing token refusal; byte-for-byte state unchanged. |
| 5 | `existing_runtime_json_refuses_without_modifications` | Existing runtime file refusal; no token created. |
| 6 | `existing_helper_log_refuses_without_modifications` | Existing log refusal; no token created. |
| 7 | `unsupported_partial_states_fail_before_writes` | Four conflicting combinations refuse without writes. |
| 8 | `successful_provisioning_creates_all_four_files_with_expected_formats` | All four files, token format, install format, runtime schema. |
| 9 | `current_user_only_permissions_are_enforced_on_created_state` | Single-ACE current-user DACL on directory and all files. |

All fixtures were created under unique process-specific temporary directories. The real R20 installation path was never used.

---

## 7. Full relevant test results

Validation commands were run from `runtime-manager/` with the MSVC x64 build environment initialized via `vcvars64.bat`.

| Command | Result |
|---|---|
| `cargo fmt --check` | **PASS** — no diffs. |
| `cargo test --test state_provisioning` | **PASS** — 9 passed, 0 failed. |
| `cargo test --lib` | **PASS** — 521 passed, 0 failed. |
| `cargo test --test install_layout` | **PASS** — 22 passed, 0 failed. |
| `cargo test --test mariadb_config` | **PASS** — 15 passed, 0 failed. |
| `cargo test --test php_config` | **PASS** — 13 passed, 0 failed. |
| `cargo test --test python_config` | **PASS** — 17 passed, 0 failed. |
| `cargo test --test runtime_preflight` | **PASS** — 51 passed, 0 failed. |

Total permitted tests: **648 passed, 0 failed** (9 focused + 521 lib + 118 non-executing integration tests).

Not run: `cargo test --test ipc`. That suite calls `state::provision()` but then spawns `env!("CARGO_BIN_EXE_applymate-runtime-manager")`, i.e. the newly built Runtime Manager binary. The R22 safety restrictions explicitly prohibit executing the R16 or R22 Runtime Manager binary, so the suite was excluded by design. No provisioning regression was observed in the library-level or non-spawning integration coverage.

Build-environment note: an initial test invocation failed with `linker 'link.exe' not found` because the plain shell PATH did not include the Visual Studio MSVC linker. Re-running inside the `vcvars64.bat` x64 developer environment resolved it. No source change was required for this environment issue.

---

## 8. x64 Release artifact path and SHA-256

Built with:

```text
cargo build --release --target x86_64-pc-windows-msvc
```

Artifact:

```text
C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe
```

SHA-256:

```text
981C21B16055BFDFB557B30B8A60A8010DADB5C4BFA8412C8C18575FC7FD777C
```

The artifact was **not installed, copied into the R20 installation, or executed**.

---

## 9. Remaining crash-recovery limitations

This correction is **not transactional**. Evidence:

- Each file still uses individual `CREATE_NEW` creation; there is no multi-file transaction, staging directory, rename commit, or `FlushFileBuffers` in this path.
- A crash after `install.id` is written but before `control.token` leaves an ID-only state. This is retry-safe under `PreserveExisting`: the next run reuses the ID and completes.
- A crash after `runtime.json` or `helper.log` is written but before `control.token` leaves a conflicting partial state. The next run refuses it before writes; recovery requires a separately approved manual decision. Nothing is deleted automatically.
- A crash after `control.token` is written leaves the normal complete bundle; the existing token guard then refuses re-provisioning.

No transactionality is claimed. No automatic partial-file cleanup was implemented.

---

## 10. Real R20 installation and Install ID untouched

Read-only verification after implementation:

| Item | Result |
|---|---|
| `C:\ApplyMate-Integration-Test\R16-Isolated\state\install.id` | Present; content `install_id=45f25f78443b8524`; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0`. |
| `control.token` in R20 state | Absent. |
| `runtime.json` in R20 state | Absent. |
| `helper.log` in R20 state | Absent. |
| `runtime-state.v2` in R20 state | Absent. |
| `mariadb-identity.json` in R20 state | Absent. |
| `state\secrets\` | Absent. |
| R16 executable hash | Unchanged: `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378`. |
| Provisioning against R20 path | None. |
| MariaDB datadir under R20 | Not initialized or modified. |

The approved Install ID `45f25f78443b8524` was not modified, renamed, backed up, replaced, or read for any purpose other than the read-only verification above.

---

## 11. Live-process, service, pipe, database, credential, backup, and Git safety confirmation

| Item | Confirmation |
|---|---|
| R16 Runtime Manager binary | Not executed; hash unchanged. |
| R22 Runtime Manager binary | Built only; not executed, installed, or copied to R20. |
| `provision` / provisioning commands | Not run against the real installation. |
| PID `15988` | Read-only query only. Still `ApplyMate.RuntimeManager.R11.exe` from `C:\ApplyMate-Integration-Test\install\`; not attached, signalled, or stopped. |
| Runtime Manager processes | Only the pre-existing R11 process was observed. No R16 or R22 process. |
| Named pipes | Only pre-existing R11 pipes (`a304d6e20cea167d`) were observed. No R16-ID pipe; no pipe connection was opened. |
| Port `3313` | `0` listeners; untouched. |
| XAMPP `3306` | Existing listener still present; untouched. |
| Services / scheduled tasks / startup entries | None created, started, stopped, or modified. |
| MariaDB | Not initialized, started, connected to, or shut down. |
| Database / DB connection | None. |
| Credentials / DPAPI secrets / APP_KEY | None generated for or applied to the real installation; no secret values exposed. Test fixtures were synthetic and isolated. |
| Backups / protected files / queue jobs | Untouched; no processing performed. |
| R11 / R8 / XAMPP / application payload | Unmodified. |
| Files deleted / broad cleanup | None. |
| Git index and history | No stage, commit, reset, stash, push, or ref mutation. Staged entries: `0`. |
| Pre-existing working-tree changes | Left as-is. Only the two R22 files listed in section 1 were authored by this task. |

---

## 12. Final verdict

**PASS.**

The R22 objective is met within scope:

- an existing valid Install ID is reused without rewriting its bytes;
- missing IDs are generated in the original format;
- malformed IDs and every conflicting partial state are rejected before any filesystem write;
- existing token refusal, current-user DACLs, `CREATE_NEW`, token format, and runtime schema are preserved;
- no CLI options were added;
- focused tests, library tests, non-spawning integration tests, formatting, and x64 Release build all passed;
- the real R20 installation and its approved Install ID are unchanged.

Work stops with this report. The new artifact was not installed and no provisioning, live lifecycle, or acceptance activity was performed.
