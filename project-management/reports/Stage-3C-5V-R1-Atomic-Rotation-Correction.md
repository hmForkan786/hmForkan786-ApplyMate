# Stage 3C-5V-R1 — Atomic Rotation Correction

**Date:** 2026-11-21
**Status:** CORRECTED AND VERIFIED — no APP_KEY generated, no helper/service launched
**Corrects:** Limitation §5.1 of `Stage-3C-5V-APP-KEY-Delivery-Implementation.md`
**Architecture:** unchanged; no approved decision was altered.

---

## 1. Defect being corrected

The 3C-5V rotation was a two-step composition:

```text
1. create_previous_app_key(old_current)   // live file created
2. replace_app_key(new_current, rev + 1)  // live file replaced
```

Two problems followed from this:

1. **Partial state on error.** If step 2 failed, step 1 was not undone: a previous key existed while the current key was unchanged. A retry then refused with `AlreadyProvisioned`, and the caller could not tell a completed rotation from a half-finished one.
2. **Inaccurate error reporting.** Every store failure was mapped to `AlreadyProvisioned` or `StateUnavailable`, so a failed rotation was indistinguishable from a duplicate request or a broken state directory.

The correction replaces this composition with one staged, ordered commit inside the protected store, plus a secret-free rotation-state classifier.

---

## 2. Implemented changes

| File | Change |
|---|---|
| `runtime-manager/src/win.rs` | Added `atomic_move_new()`: `MoveFileExW` with `MOVEFILE_WRITE_THROUGH` and **without** `MOVEFILE_REPLACE_EXISTING`, so a destination that already exists is an error rather than being clobbered. |
| `runtime-manager/src/protected_secret.rs` | Added `rotate_current_to_previous()` (staged two-record commit), the `rollback_rotation()` compensation path, `envelope_bytes()` and `temp_path()` helpers (shared with `write_new_file`), and the `PreviousExists` / `RotationRollbackFailed` error classes. |
| `runtime-manager/src/runtime_secrets.rs` | Added `AppKeyRotationState` (`missing` / `stable` / `completed` / `interrupted` / `invalid`), `app_key_rotation_state()` and `rotate_app_key_to_previous()`. |
| `runtime-manager/src/provisioning.rs` | `rotate_app_key()` rewritten to use the transactional primitive; `provision_app_key()` now refuses orphan/interrupted state; added `RotationFailed`, `RotationInterrupted`, `PreviousKeyExists`; `ProvisionStatus` and `format_status()` gained `app_key_rotation`. |
| `runtime-manager/src/main.rs` | No change. Existing `rotate-app-key` / `clear-app-key-previous` / `provision-status` entry points keep their names and argument shapes. |
| Laravel backend | **No change.** No protocol, envelope, kind, file-name, PHP or lifecycle contract was touched. |

No new secret kind, file name, command, environment variable or argv path was introduced.

---

## 3. Commit protocol

`rotate_current_to_previous(install_id, new_revision, new_plaintext)`:

1. **Guards, before any mutation**
   - previous path must not exist → `PreviousExists`
   - current record must exist, validate, decrypt and match the install id
   - `new_revision > current.revision` and non-zero → `InvalidRevision`
   - new plaintext must differ from the current plaintext → `InvalidPayload`
2. **Stage both records** — DPAPI-protect both payloads and write two private temp files with the existing current-user DACL. Live paths are still untouched. Staging failure removes both temp files and returns `WriteFailed`.
3. **Commit 1/2 — previous record** via `atomic_move_new`. Non-replacing, so a concurrently created previous key can never be overwritten. Failure removes the temp files and returns `ReplaceFailed`; live state is unchanged.
4. **Commit 2/2 — current record** via the existing `atomic_replace`.
5. **Compensation** — if commit 2/2 fails, `rollback_rotation()` removes the previous record created in step 3 and returns `ReplaceFailed` (pre-rotation state restored) or `RotationRollbackFailed` (removal itself failed).

### Why the rollback delete is not "automatic deletion of a previous key"

`rollback_rotation()` runs only on the error path of the call that created the record, and its inputs make the file unambiguous:

- the entry guard proved no previous record existed;
- the commit used a non-replacing move, so the file at that path is the one this call created;
- the new current record was never installed, so the file cannot be an established previous key.

A previously established previous key is rejected at the entry guard and is never read for deletion. The only owner-facing deletion of a real previous key remains `clear-app-key-previous`.

### Reachable states

| State | current | previous | Data safety |
|---|---|---|---|
| Before | old | absent | normal |
| Staged, not committed | old | absent | normal |
| After commit 1/2 (error or crash) | old | old (identical) | old ciphertext decrypts with current |
| After commit 2/2 | new | old | old via previous, new via current |
| Compensated error | old | absent | exactly pre-rotation |

There is no state in which the old key is unavailable and no state in which two distinct rotations are half-applied.

---

## 4. Interrupted-rotation detection

`app_key_rotation_state()` reads and validates both records, then compares them with the existing constant-time helper:

- `missing` — no current key;
- `stable` — current only;
- `completed` — current and previous present and **distinct** (a real completed rotation);
- `interrupted` — current and previous present and **identical** (the record left by a crash between commit 1/2 and commit 2/2);
- `invalid` — any envelope, DPAPI, install-id or format failure.

Behaviour:

| Command | `interrupted` | `completed` |
|---|---|---|
| `rotate-app-key` | `provision_rotation_interrupted` | `provision_previous_key_exists` |
| `provision-app-key` | `provision_state_unavailable` | `provision_state_unavailable` |
| `provision-status` | reports `app_key_rotation=interrupted` | reports `app_key_rotation=completed` |
| `clear-app-key-previous` | allowed (explicit recovery) | allowed (explicit removal) |

Recovery is therefore explicit: `clear-app-key-previous`, then `rotate-app-key`. Nothing is auto-repaired or auto-deleted at startup or during `serve`.

---

## 5. Error taxonomy

| Condition | Store result | Provision result | Token |
|---|---|---|---|
| Previous record already exists | `PreviousExists` | `PreviousKeyExists` | `provision_previous_key_exists` |
| Current commit failed, rollback succeeded | `ReplaceFailed` | `RotationFailed` | `provision_rotation_failed` |
| Current commit failed, rollback failed | `RotationRollbackFailed` | `RotationInterrupted` | `provision_rotation_interrupted` |
| Revision exhausted or non-increasing | `InvalidRevision` | `RotationFailed` | `provision_rotation_failed` |
| Replacement equals current key | `InvalidPayload` | `RotationFailed` | `provision_rotation_failed` |
| Missing/invalid/unreadable state | `NotFound` / other | `StateUnavailable` | `provision_state_unavailable` |

All tokens are fixed ASCII identifiers and cannot contain key material.

---

## 6. Decision compliance

| Decision | Status after R1 |
|---|---|
| 1 — `AppKey` / `app_key.v1.bin` / envelope / CSPRNG | Unchanged |
| 2 — SID + process identity + fallback | Unchanged |
| 3 — allowlisted `app_key` command | Unchanged |
| 4 — config-cache fail-closed | Unchanged |
| 5 — manual rotation, max one previous, same channel, explicit removal, revision restoration | **Strengthened**: rotation is now one staged transaction; rollback restores the exact prior revision; previous removal is still explicit-only |
| 6 — D-02, no secrets in argv/env | Unchanged |
| 7 — zero-token challenge, nonce/replay | Unchanged |
| 8 — separate `PreviousAppKey` / `app_previous_key.v1.bin` | Unchanged |

No architecture conflict was encountered.

---

## 7. Tests and exact results

New focused tests (7):

`protected_secret::tests`
1. `rotation_promotes_current_to_previous_atomically` — previous promoted, current at revision + 1.
2. `rotation_refuses_existing_previous_without_touching_it` — `PreviousExists`; both records byte-identical afterwards.
3. `failed_current_commit_rolls_back_the_transaction` — current file held with `share-read-no-delete` so the rename-over fails; asserts `ReplaceFailed`, then current unchanged, previous absent, revision unchanged.
4. `rotation_rejects_revision_regression_and_identical_key` — `InvalidRevision` and `InvalidPayload`, no previous record.

`provisioning::tests`
5. `failed_rotation_rolls_back_and_keeps_the_current_key_usable` — end-to-end through `ProvisionError::RotationFailed`; status returns to `stable`.
6. `interrupted_rotation_is_detected_and_requires_explicit_recovery` — status `interrupted`; rotate refuses; provision refuses; explicit clear then rotate reaches `completed`.
7. `exhausted_revision_counter_fails_without_mutation` — `u64::MAX` revision returns `RotationFailed` with no previous record.

Updated tests:
- `app_key_provisioning_rotation_and_explicit_removal` now asserts `Completed`, `PreviousKeyExists` and `Stable` instead of a generic error.
- `debug_and_error_output_contain_no_secret_material` covers the three new error variants.

Commands and results:

```text
cargo check --offline --tests
  Finished `dev` profile — no warnings, no errors

cargo test --offline --lib protected_secret::
  test result: ok. 21 passed; 0 failed; 391 filtered out

cargo test --offline --lib provisioning::
  test result: ok. 21 passed; 0 failed; 391 filtered out

cargo test --offline        (full Rust regression)
  lib                 412 passed; 0 failed
  auth integration      1 passed
  control integration  15 passed
  db integration       19 passed
  ipc integration      30 passed
  job integration      11 passed
  logs integration     13 passed
  quarantine            1 passed
  replay               17 passed
  preflight            51 passed
  doc-tests             0
  -------------------------------------
  total               570 passed; 0 failed
```

Previous stage full-suite count was 563; the increase is exactly the 7 new tests. No other test changed status.

PHP tests were not re-run because no PHP, Blade, route, provider or config file was modified in R1.

---

## 8. Residual limitations

1. **Crash window remains inherent.** With two protected files, a hard process kill between commit 1/2 and commit 2/2 leaves `previous == current`. This state is safe for decryption, is reported as `interrupted`, and blocks further rotation until the owner runs `clear-app-key-previous`. It is deliberately not auto-healed.
2. **Orphaned staging files.** A crash during staging can leave protected `.app_key.*.tmp` / `.app_previous_key.*.tmp` files in the secrets directory. They are DPAPI-protected with the same private DACL as live records and contain no plaintext; they are not cleaned automatically.
3. **Single-writer assumption.** The transaction assumes the documented one-shot provisioning CLI is the only writer of these records. The non-replacing previous commit and the entry guard make an accidental overwrite fail closed, but there is no cross-process lock.
4. **Plaintext memory.** Keys are still held as `String`/`Vec<u8>` and dropped without cryptographic wiping; no `zeroize` dependency is approved.
5. **Real filesystem/DPAPI path.** Tests use the mock DPAPI provider and the real Windows file APIs; no production DPAPI record was read, written or rotated.

---

## 9. Git status

| | Before R1 | After R1 |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,080 | 39,081 (+1 = this report) |

`runtime-manager/` is not tracked in this repository, so the four amended Rust files (`win.rs`, `protected_secret.rs`, `runtime_secrets.rs`, `provisioning.rs`) are part of the existing untracked tree and do not change the tracked-modified count. No tracked file was modified in R1.

No staging, commit, push, reset, stash or discard. No `.gitignore`, Git config, Windows setting, `.env`, `.qodo`, XAMPP or POC change. The six pending queue jobs were not accessed.

---

## 10. Safety confirmation

- No APP_KEY was generated, printed, stored or rotated in the isolated environment.
- No Stage 3C-5Q DPAPI record was read, modified or deleted.
- The helper executable was not launched; `serve` was not started; no MariaDB, PHP, Python or Worker process was started.
- No database, account, grant, queue or Worker task was touched.
- No plaintext key appears in any CLI output, error token, `Debug` render or test assertion.
- `Get-Process '*applymate*'` returned 0.

**Stop point:** atomic rotation correction implemented and verified. Await review and approval before any rotation is performed against a real state directory.
