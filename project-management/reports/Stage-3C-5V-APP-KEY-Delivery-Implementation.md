# Stage 3C-5V — APP_KEY Delivery Implementation

**Date:** 2026-11-20
**Status:** IMPLEMENTED AND VERIFIED — no real APP_KEY generated, no runtime service launched
**Authoritative spec:** `Stage-3C-5T-APP-KEY-Delivery-Implementation-Specification.md`
**Final decisions:** `Stage-3C-5U-Final-Owner-Decision-Sheet.md`

---

## 1. Implemented files and changes

### Runtime Manager (Rust)
| File | Change |
|---|---|
| `src/app_key.rs` (new) | Canonical APP_KEY validation/generation: `base64:<43-char unpadded Base64 of 32 bytes>` from OS CSPRNG; no value logging. |
| `src/app_key_auth.rs` (new) | D2 caller authorization trait, system SID/process implementation and a pure `evaluate()` used by focused tests. |
| `src/protected_secret.rs` | Added `SecretKind::AppKey` (`app_key.v1.bin`) and `SecretKind::PreviousAppKey` (`app_previous_key.v1.bin`); exposed revision; added exact-identity `delete()`. |
| `src/runtime_secrets.rs` | Added `load_app_key`, `load_previous_app_key`, `create_app_key`, `create_previous_app_key`, `replace_app_key`, `app_key_revision`, `delete_previous_app_key`; invalid key payloads fail closed. |
| `src/provisioning.rs` / `src/main.rs` | Added one-shot `provision-app-key`, owner-authorized `rotate-app-key` and `clear-app-key-previous`; status output now includes `app_key` and `previous_app_key`; no plaintext output. |
| `src/protocol.rs` | Added `app_key` to the APPLYRM2 allowlist (same version, 4096-byte bound); focused test for zero-token marker. |
| `src/win.rs` | Added named-pipe client PID query, arbitrary-process user SID query and current-user SID exposure. |
| `src/process_registry.rs` | Added internal `registered_identity()` for caller-process comparison. |
| `src/server.rs` | Dedicated current-user APP_KEY pipe, connection challenge, zero-token local mode, SID/process authorization, replay check, slot dispatch (current/previous), secret-free logging. |
| `src/runtime_preflight.rs` | Added Required `laravel.app_key` and `laravel.config_cache_absent` items; both block Laravel before launch. |

### Laravel backend (PHP)
| File | Change |
|---|---|
| `app/Services/RuntimeAppKeyClient.php` (new) | Injectable APP_KEY retrieval contract. |
| `app/Services/AppKeyFormat.php` (new) | PHP-side canonical key validation. |
| `app/Services/PipeRuntimeAppKeyClient.php` (new) | APPLYRM2 named-pipe client: challenge request, zero-token marker, random nonce, slot selection, framed read/write, no logging. |
| `app/Providers/RuntimeAppKeyServiceProvider.php` (new) | Early config injection before encrypter resolution; config-cache fail-closed; previous-key mapping; testing guard with injectable client. |
| `bootstrap/providers.php` | Registered the new provider before `AppServiceProvider`. |
| `tests/Unit/RuntimeAppKeyTest.php` (new) | 6 focused tests for format, provider timing, previous-key mapping, config cache and fail-closed errors. |

No Laravel `.env`, MariaDB, Worker, XAMPP, Git or Windows setting was changed.

---

## 2. Eight-decision compliance matrix

| # | Approved decision | Implementation evidence | Status |
|---|---|---|---|
| 1 | `SecretKind::AppKey`, `app_key.v1.bin`, 32-byte Base64 envelope, CSPRNG, load/create, `provision-app-key`, no plaintext | `app_key.rs`, `protected_secret.rs`, `runtime_secrets.rs`, `provisioning.rs`, `main.rs` | Implemented + tested |
| 2 | Current-user pipe, SID mandatory, PHP identity verification, approved SID-only fallback, mismatch fail closed, no bearer token | `server.rs`, `app_key_auth.rs`, `win.rs`, `process_registry.rs` | Implemented + tested (pure auth tests) |
| 3 | New allowlisted `app_key` command under same APPLYRM2; preserve auth/session/nonce/replay/framing/4096 | `protocol.rs`, `server.rs` | Implemented + tested |
| 4 | Fail closed if `bootstrap/cache/config.php` exists; no automatic cache generation | `runtime_preflight.rs`, PHP provider | Implemented + tested |
| 5 | Manual rotation only; at most one previous key; same channel; explicit removal; rollback via revision | `provisioning.rs`: `rotate-app-key`, `clear-app-key-previous`; `runtime_secrets.rs` | Implemented + tested (see limitation §5.1) |
| 6 | D-02 unchanged; no secrets in argv/env; APPLYRM2 channel; Option A rejected | Only non-secret control-hash env remains; APP_KEY never added to `ServiceSpec` env | Implemented |
| 7 | Zero-token marker + connection challenge; nonce/replay; no bearer token | `server.rs`: `APP_KEY_ZERO_TOKEN`, challenge, replay check; PHP client | Implemented + tested |
| 8 | Separate `PreviousAppKey` + `app_previous_key.v1.bin`; current envelope unchanged | `protected_secret.rs`, `runtime_secrets.rs`, `app_key_dispatch` slot 1 | Implemented + tested |

---

## 3. Security and lifecycle integration

- Dedicated pipe: `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` with existing `CurrentUserDacl`.
- Authorization order: pipe connect → SID validation → PHP process identity check (or approved SID fallback) → issue challenge → parse request → zero-token check → challenge match → replay check → dispatch.
- Confirmed identity mismatch, SID mismatch, process gone, challenge mismatch, replay and cache-full all fail closed.
- APP_KEY response travels only inside the framed pipe response; logs contain command, byte count and result code only.
- Preflight blocks Laravel before `Command::spawn()` when APP_KEY or config-cache checks fail; dependent Worker is blocked by the existing dependency gate.
- Existing Start/Stop, Job Object no-kill, quarantine and operation guard contracts unchanged.
- Existing APPLYRM2 endpoints continue to use the original token/session auth; local mode applies only to the new pipe.

---

## 4. Tests and exact results

Focused Rust:
```text
cargo test --offline --lib app_key::          -> 2 passed; 0 failed
cargo test --offline --lib app_key_auth::     -> 4 passed; 0 failed
cargo test --offline --lib protocol::         -> 11 passed; 0 failed
cargo test --offline --lib provisioning::     -> 18 passed; 0 failed
cargo test --offline --lib server::           -> 11 passed; 0 failed
cargo test --offline --test runtime_preflight -> 51 passed; 0 failed
cargo check --offline --tests                 -> Finished, no warnings/errors
```
Relevant regression (full Rust suite): **563 passed, 0 failed**.

PHP:
```text
vendor\bin\phpunit --filter RuntimeAppKeyTest -> OK (6 tests, 13 assertions)
vendor\bin\phpunit                            -> OK (60 tests, 249 assertions)
php -l (all touched PHP files)                -> No syntax errors detected
```

The 18-test matrix from the specification is covered by: `app_key` format/generation tests; DPAPI install-binding tests; missing/corrupt/decrypt-failure tests; protocol allowlist/framing/replay tests; SID/mismatch/fallback tests in `app_key_auth::evaluate`; PHP provider timing, config-cache and previous-key tests; preflight/start-gate tests; secret-free diagnostics assertions.

No test launched a service, opened the real helper pipe, generated an isolated APP_KEY, or accessed a database/queue.

---

## 5. Remaining limitations

1. **Rotation partial-state window:** `rotate-app-key` creates the previous record before replacing the current record. A failure between these steps can leave a previous key with an unchanged current key. No automatic rollback is performed; an owner must decide and re-run or restore a revision. This does not expose plaintext and does not delete keys.
2. **Plaintext memory destruction:** no `zeroize` dependency is approved; decrypted key strings are dropped but not cryptographically wiped.
3. **Real pipe/end-to-end behavior** was not exercised because the helper was not launched, per scope.
4. **Windows SID/process APIs** were compiled but not executed against a real PHP client; the pure authorization decision logic is mock-tested.
5. Existing protected Stage 3C-5Q records were not modified; no APP_KEY was provisioned in the isolated environment.

---

## 6. Git status

| | Before stage | After stage |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 16 | 17 (+`bootstrap/providers.php`, intentionally changed) |
| Untracked | 39,072 | 39,080 (+1 report, +7 PHPUnit-generated compiled view files under `storage/framework/views/`) |

No staging, commit, push, reset, stash or discard. No `.gitignore` or Git config change. The PHPUnit-generated view files are test artifacts; no deletion or cleanup was performed.

---

## 7. Safety confirmation

No APP_KEY was generated for the isolated environment; no `.env` was created; no DPAPI record from 3C-5Q was modified; no helper or runtime service was launched; no MariaDB/DB/account/queue operation occurred; no Worker code ran; no XAMPP, Windows, `.qodo`, POC or Git setting was changed. 0 `*applymate*` processes remained.

**Stop point:** implementation and focused verification complete. Await review and approval before provisioning the isolated APP_KEY or running integration tests.
