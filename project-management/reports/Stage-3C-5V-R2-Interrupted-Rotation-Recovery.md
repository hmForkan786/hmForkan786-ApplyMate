# Stage 3C-5V-R2 — Interrupted APP_KEY Rotation Recovery

**Date:** 2026-11-21
**Status:** VERIFIED — recovery gap found and corrected with the smallest scoped change
**Reference:** `Stage-3C-5V-R1-Atomic-Rotation-Correction.md`

---

## 1. Scenario

A crash occurs after the previous-key record is committed but before the current-key record is replaced:

| Record | Content |
|---|---|
| `app_key.v1.bin` | old key (unchanged revision) |
| `app_previous_key.v1.bin` | same old key |
| `provision-status` | `app_key_rotation=interrupted` |

Both files decrypt with the same key, so serving is safe, but further rotation is blocked until the duplicate previous record is removed.

---

## 2. Investigation

### 2.1 `app_key_rotation_state()`

`runtime-manager/src/runtime_secrets.rs`:

```rust
let current = match self.load_app_key(install_id) { ... };
match self.load_previous_app_key(install_id) {
    Ok(None) => Stable,
    Ok(Some(previous)) if constant_time_eq(previous, current) => Interrupted,
    Ok(Some(_)) => Completed,
    Err(_) => Invalid,
}
```

`load_app_key` / `load_previous_app_key` both go through `load_validated`, which enforces:

- file exists and is not a reparse point;
- schema version, algorithm and declared kind;
- installation-id match;
- DPAPI unprotect (current-user scope);
- non-empty plaintext;
- canonical `base64:<43-char unpadded Base64 of 32 bytes>` format.

So detection is correct and both records are validated. Detection alone, however, does not authorize a delete.

### 2.2 `clear-app-key-previous`

Path: `clear_previous_app_key()` → `delete_previous_app_key()` → `ProtectedSecretStore::delete(PreviousAppKey, install_id)`.

`delete` performs: existence check, reparse-point check, envelope parse, kind check, installation-id check, DPAPI unprotect, non-empty check, then `remove_file`.

It does **not**:

- read the current `AppKey` record at all;
- compare the previous key with the current key;
- distinguish an interrupted rotation from a completed one.

### 2.3 Sufficiency verdict

`clear-app-key-previous` **can** mechanically clear the interrupted state, but it does not satisfy the required recovery criteria:

| Requirement | `clear-app-key-previous` |
|---|---|
| Checks both records | No — previous only |
| Installation binding | Yes (previous only) |
| Envelope integrity | Yes (previous only) |
| Key equality before modifying | No |
| Cannot remove a distinct/valid previous key | **No** — it removes any valid previous key |
| Cannot remove the last readable key | **No** — if the current record is corrupt or missing, it still deletes the previous copy |

Deleting the last readable key would be unrecoverable. Recovery was therefore **insufficient** and the smallest scoped correction was implemented.

---

## 3. Implemented correction

No approved architecture, secret kind, envelope, file name, protocol field or Laravel contract changed.

| File | Change |
|---|---|
| `runtime-manager/src/protected_secret.rs` | Added `SecretStoreError::NotInterrupted` (`secret_rotation_not_interrupted`). |
| `runtime-manager/src/runtime_secrets.rs` | Added `RuntimeSecrets::recover_interrupted_rotation()`. |
| `runtime-manager/src/provisioning.rs` | Added `recover_interrupted_rotation()`, `ProvisionError::RotationNotInterrupted`, `ProvisionCommand::RecoverAppKeyRotation`; `PROVISION_COMMANDS` grows 9 → 10. |
| `runtime-manager/src/main.rs` | Added `recover-app-key-rotation` to the one-shot dispatch and help text. |
| Laravel / preflight | Unchanged. |

### 3.1 Recovery procedure (enforced in code, not by operator discipline)

```text
1. load current  (envelope + install id + DPAPI + key format)   -> must exist
2. load previous (envelope + install id + DPAPI + key format)   -> must exist
3. constant-time compare current == previous                    -> else NOT_INTERRUPTED
4. re-load both and re-compare immediately before mutation      -> else NOT_INTERRUPTED
5. delete previous via the validated store delete (re-checks kind,
   envelope, install id, DPAPI)                                 -> remove exactly one file
```

Any failure in steps 1–4 returns an error with **no file removed**. A distinct previous key (a completed rotation) fails step 3 and is never touched. A corrupt current record fails step 1, so the previous copy is retained even though it holds the only readable key.

### 3.2 Exact operation and resulting state

```powershell
ApplyMate.RuntimeManager.exe recover-app-key-rotation --state-dir <state-dir>
```

| Before | After |
|---|---|
| current = K, previous = K, state `interrupted` | current = K, previous absent, state `stable` |
| current = K2, previous = K1 (completed) | unchanged; `provision_rotation_not_interrupted` |
| current corrupt/missing, previous = K | unchanged; error; previous retained |
| previous corrupt / foreign install id | unchanged; error; both files retained |
| already stable (no previous) | unchanged; `provision_rotation_not_interrupted` |

After a successful recovery, `rotate-app-key` is available again. `clear-app-key-previous` remains the separate, explicit removal action for a **completed** rotation and was not changed.

### 3.3 Failure tokens

| Condition | Token |
|---|---|
| No interrupted state / nothing to recover | `provision_rotation_not_interrupted` |
| Previous record bound to another installation | `provision_state_unavailable` |
| Corrupt envelope, DPAPI failure, invalid format, unsafe path | `provision_secret_store_failed` |

All tokens are fixed ASCII identifiers; none can contain key material.

---

## 4. Laravel preflight determination

`runtime-manager/src/runtime_preflight.rs` exposes two APP_KEY-related Required items:

- `laravel.app_key` — status derived only from `load_app_key()` (presence, envelope, install id, DPAPI, format) of the **current** record;
- `laravel.config_cache_absent` — unrelated to rotation.

There is no rotation-state item, so **an interrupted rotation does not block Laravel**. This is correct for the current design:

- the current key is valid and is the key Laravel uses;
- the previous record duplicates the current key, so exposing it via `app.previous_keys` is a harmless no-op;
- no secret is exposed and no lifecycle contract is weakened;
- the ambiguous state is visible in `provision-status` (`app_key_rotation=interrupted`) and blocks further rotation until explicitly recovered.

A corrupt or missing **current** record does block Laravel through `laravel.app_key`, because that item becomes `Missing`/`Unknown`. No preflight change was made.

---

## 5. Focused tests

Seven new tests in `provisioning::tests`:

| Test | Proves |
|---|---|
| `recovery_accepts_only_the_interrupted_state_and_unblocks_rotation` | Interrupted state detected; recovery leaves current key byte-identical; repeated recovery is a safe no-op error; rotation becomes possible again |
| `recovery_never_deletes_a_distinct_previous_key` | Completed rotation → `RotationNotInterrupted`; both keys unchanged |
| `recovery_fails_closed_when_the_current_record_is_corrupt` | Current validation is mandatory; previous copy retained |
| `recovery_fails_closed_when_the_previous_record_is_corrupt` | Previous validation is mandatory; nothing removed |
| `recovery_rejects_install_mismatched_previous_record` | Installation binding enforced; foreign previous key retained |
| `recovery_never_removes_the_previous_copy_when_current_is_missing` | Recovery can never delete the last readable key |
| `recovery_command_parses_with_state_dir_only` | CLI accepts only `--state-dir`; unrelated arguments rejected |

Also updated: `debug_and_error_output_contain_no_secret_material` now covers `RotationNotInterrupted`.

### Results

```text
cargo test --offline --lib provisioning::
  test result: ok. 28 passed; 0 failed; 391 filtered out

cargo test --offline --lib protected_secret::
  test result: ok. 21 passed; 0 failed; 398 filtered out

cargo test --offline --test runtime_preflight
  test result: ok. 51 passed; 0 failed

cargo check --offline --tests
  Finished `dev` profile — no warnings, no errors
```

---

## 6. Regression results

```text
cargo test --offline        (full Rust regression)
  lib                 419 passed; 0 failed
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
  total               577 passed; 0 failed
```

577 = 570 (R1) + 7 new tests.

**Transient note:** the first full run reported one `ipc` failure (`status_health_and_logs_are_read_only`, 29/30). The test passed when run alone, the `ipc` suite passed 30/30 in isolation, and the confirming full run passed 577/0. R2 touches no server, pipe, framing or IPC code, so this is treated as a pre-existing timing flake, not a regression. It is recorded here rather than omitted.

PHP tests were not run: no PHP, Blade, route, provider or config file changed.

---

## 7. Residual limitations

1. **No cross-process lock.** Recovery re-reads both records immediately before deletion, but a second concurrent writer could still interleave. The documented model remains one owner and one one-shot CLI at a time.
2. **Equality is the only signal.** Recovery treats `previous == current` as an interrupted rotation. A deliberate owner action that copied the current key into the previous slot would also be recoverable; that is harmless because both records hold the same valid key.
3. **Explicit removal is unchanged.** `clear-app-key-previous` can still remove a distinct previous key by design (approved decision 5). Operators must use `recover-app-key-rotation` for recovery, not `clear-app-key-previous`.
4. **Hard-crash window.** As documented in R1, only a crash between the two commits produces this state. Recovery resolves it without touching the current key.

---

## 8. Git status

| | Before R2 | After R2 |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,081 | 39,082 (+1 = this report) |

`runtime-manager/` is untracked in this repository, so the amended Rust files do not change the tracked-modified count. No staging, commit, push, reset, stash or discard. No `.gitignore`, Git config, Windows setting, `.env`, `.qodo`, XAMPP or POC change.

---

## 9. Safety confirmation

- No APP_KEY was provisioned or rotated in the isolated environment (`C:\ApplyMate-Integration-Test`).
- The Stage 3C-5Q DPAPI records were not read, modified or deleted.
- Test keys exist only inside throwaway per-test temp state directories created by the test suite; they are never written to the default or isolated state directory.
- The helper executable was not launched; `serve` was not started; no MariaDB, PHP, Python or Worker process was started.
- No database, account, grant, queue job or Worker task was accessed.
- Windows, XAMPP, `.env`, `.qodo` and Git configuration were not modified.
- No files were deleted outside test temp directories; PHPUnit/compiled view artifacts were left in place.
- `Get-Process '*applymate*'` returned 0.

**Stop point:** recovery verified and corrected. Await review. No APP_KEY provisioning or integration testing performed.
