# Stage 3C-5X-P2-R5 — Safe Admin Credential Replacement Implementation

**Date:** 2026-11-21
**Decision:** **PASS**

The narrowly scoped `replace-db-admin` command was implemented and tested. It was **not** executed against the real credential; no database, MariaDB process or existing DPAPI record was changed.

---

## 1. Files changed

| Path | Change |
|---|---|
| `runtime-manager/src/runtime_secrets.rs` | Added `db_admin_revision()` and `replace_db_admin_password()` |
| `runtime-manager/src/provisioning.rs` | Added `ProvisionCommand::ReplaceDbAdmin`, command registration, `replace_db_admin()`, 10 focused tests |
| `runtime-manager/src/main.rs` | Added CLI dispatch and help line for `replace-db-admin` |

No other source file, `Cargo.lock`, configuration, `.env` or report (other than this one) was changed. `Cargo.lock` SHA-256 remains `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935`.

---

## 2. New command registration

```text
ApplyMate.RuntimeManager.exe replace-db-admin --state-dir <dir>
```

- Added to `ProvisionCommand`, `is_provision_command` / `PROVISION_COMMANDS` (16 → 17), strict `parse_provision_args` (only `--state-dir`; unrelated arguments rejected), and `cmd_provision` dispatch/help.
- The new password is accepted **only** through the existing echo-suppressed `ConsoleSecretInput` seam. No argv, environment, file, SQL or chat input path exists.
- Existing `provision-db-admin` behavior is unchanged: it still refuses to overwrite an existing record.

---

## 3. Validation and revision behavior

`replace_db_admin()` performs, in order:

1. `install_for(state_dir)` — install ID binding.
2. `load_db_admin_password(install_id)` — requires exactly one existing, valid, DPAPI-decryptable `DbAdmin` record; missing → `StateUnavailable`; install mismatch → `StateUnavailable`; corrupt → `SecretStoreFailed`.
3. `db_admin_revision(install_id)` — reads the current envelope revision; requires a present value.
4. `next = revision.checked_add(1)` — overflow → `SecretStoreFailed`; no wrap.
5. Only then reads the new password from the echo-suppressed input; empty → `InvalidCredential`.
6. Calls `RuntimeSecrets::replace_db_admin_password(install, next, password)` → `ProtectedSecretStore::replace(SecretKind::DbAdmin, …)`.
7. Drops plaintext immediately and returns only `format_status(&status)` (fixed, secret-free).

The store's `replace` re-validates existence, safe path, kind, envelope, install ID and DPAPI payload before its atomic replace. The old file is never deleted before the replacement is committed.

---

## 4. Focused test results

`cargo test --offline --lib provisioning::tests::replace_db_admin -- --test-threads=1` → **9 passed, 0 failed**:

| Test | Proves |
|---|---|
| `rejects_missing_record` | Missing record rejected; nothing created |
| `succeeds_and_increments_revision_once` | Valid replacement succeeds; revision 1 → 2 exactly once; new value loadable; status/debug contain neither old nor new password |
| `preserves_other_records` | `db_probe` and `app_db` records byte-identical and still loadable after replacement |
| `rejects_corrupt_record_without_modification` | Corrupt record rejected; file byte-identical |
| `rejects_invalid_envelope_without_modification` | Invalid envelope rejected; file byte-identical |
| `rejects_foreign_install_without_modification` | Foreign install ID rejected with `StateUnavailable`; file byte-identical |
| `rejects_revision_overflow_and_preserves_record` | `u64::MAX` revision rejected; record unchanged |
| `preserves_original_when_input_fails` | Input failure leaves record and revision unchanged |
| `command_is_registered_with_state_dir_only` | CLI allowlisted; `--state-dir` only; unrelated args rejected |

Additional: `initial_admin_provisioning_still_refuses_overwrite` → passed (existing behavior preserved).

Protected secret store regression: `cargo test --offline --lib protected_secret:: -- --test-threads=1` → **21 passed, 0 failed**.

All tests used temporary per-test state directories; the real isolated state directory was never referenced by a test.

---

## 5. Full Rust regression

`cargo test --offline -- --test-threads=1`:

| Suite | Result |
|---|---|
| lib | 430 passed, 0 failed |
| auth | 1 passed |
| control | 15 passed |
| db | 19 passed |
| ipc | 30 passed |
| job | 11 passed |
| logs | 13 passed |
| quarantine | 1 passed |
| replay | 17 passed |
| preflight | 51 passed |
| doc-tests | 0 |
| **Total** | **588 passed, 0 failed** |

(578 at R3 + 10 new tests.)

Formatting: `cargo fmt --check` was run and **fails on pre-existing formatting differences across unrelated files** (control_client, db_shutdown pre-existing lines, job_object, start_lifecycle, stop_lifecycle, win, etc.). A global `cargo fmt` was deliberately not run because it would modify unrelated source files, which this stage prohibits. New code follows the surrounding style; this is recorded as a deviation, not hidden.

---

## 6. Real credential and environment untouched

| Item | Result |
|---|---|
| `db_admin.v1.bin` | Still present; SHA-256 `b44fcd38170b252eed1be0f6d684f64aa172fd6144687334b638b69185f32521`; mtime 11:42:26 — unchanged |
| Other six DPAPI records | Unchanged hashes; all load via `provision-status` |
| `replace-db-admin` executed? | **No** |
| Real password requested or received? | **No** |
| MariaDB | PID 13428 still running; port 3307 still owned by it; no SQL/login/account change |
| Wondershare PID 13028 / port 8090 | Untouched |
| Laravel / Worker / helper `serve` | Not started |
| XAMPP / port 3306 / six queue jobs | Not contacted |
| `.env`, config cache, `.qodo`, Git state | Unchanged |

Git: staged 0, tracked modified 18, untracked 39,093 (+1 report); HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, push, reset, stash, checkout or deletion.

---

## 7. Deviations and blockers

- `cargo fmt --check` fails due to pre-existing formatting in unrelated files; no global format was applied (see §5).
- None otherwise. No password was requested, displayed, logged, passed via argv/env, or written to a plaintext file.

---

## 8. Decision

**PASS.**

The safe replacement command is implemented and fully tested, with the real isolated DPAPI record untouched, MariaDB unchanged, and no execution of the command against real credentials.

**Stop point:** owner may now run `replace-db-admin --state-dir <isolated-state>` locally in an echo-suppressed terminal with a fresh, unique password — never in chat.
