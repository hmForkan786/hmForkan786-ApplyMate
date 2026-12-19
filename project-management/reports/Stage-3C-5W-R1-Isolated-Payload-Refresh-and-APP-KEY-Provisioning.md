# Stage 3C-5W-R1 — Isolated Payload Refresh and APP_KEY Provisioning

**Date:** 2026-11-21
**Decision:** **PASS**
**Scope:** rebuild the Runtime Manager release, refresh the isolated payload with the approved Stage 3C-5V implementation, then provision and verify a test-only APP_KEY.

No MariaDB, Laravel, PHP request, Python Worker or Runtime Manager `serve` process was started. No database, queue job or application data was accessed. No secret value appears in this report.

---

## 1. Canonical source verification

Verified directly in `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src` and the Laravel backend.

| Element | Evidence |
|---|---|
| `SecretKind::AppKey` | `protected_secret.rs:84`; token `app_key`; file `app_key.v1.bin` (`:118`) |
| `SecretKind::PreviousAppKey` | `protected_secret.rs:85`; token `app_previous_key`; file `app_previous_key.v1.bin` (`:119`) |
| `provision-app-key` | `provisioning.rs` command table + `provision_app_key()` |
| `rotate-app-key` | `provisioning.rs` + staged `rotate_current_to_previous()` transaction |
| `clear-app-key-previous` | `provisioning.rs` + validated `delete()` |
| `recover-app-key-rotation` | `provisioning.rs` + `RuntimeSecrets::recover_interrupted_rotation()` |
| APPLYRM2 `app_key` command | `protocol.rs:45`, `ALLOWED_COMMANDS` |
| Connection challenge / zero-token mode | `server.rs`: `APP_KEY_ZERO_TOKEN`, `CHALLENGE`, `handle_app_key_connection()` |
| Dedicated pipe | `server.rs:203` — `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` |
| SID / process identity validation | `app_key_auth.rs` |
| APP_KEY format | `app_key.rs`: `base64:` + 43-char unpadded Base64 of 32 CSPRNG bytes; strict re-encode check |
| Laravel provider/client | `app/Providers/RuntimeAppKeyServiceProvider.php`, `RuntimeAppKeyClient.php`, `PipeRuntimeAppKeyClient.php`, `AppKeyFormat.php` |
| Config-cache fail-closed | Provider checks `bootstrap/cache/config.php` before retrieving |
| Interrupted rotation recovery | `runtime_secrets.rs` + R2 tests |

Canonical source matches the approved 3C-5V/R1/R2 implementation. No discrepancy.

`Cargo.lock` SHA-256 before build: `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935`
`Cargo.lock` SHA-256 after build: same (unchanged).

---

## 2. Release build

Procedure from Stage 3C-5P, with no source, dependency or lockfile change:

```text
vcvars64.bat (x64)
set CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target
cargo build --offline --locked --release --target x86_64-pc-windows-msvc
```

| Item | Result |
|---|---|
| Outcome | `Finished release profile [optimized]` — success |
| Output | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Size | 3,859,968 bytes |
| Timestamp | 2026-11-21 10:01:20 |
| PE signature / machine | `0x00004550` / `0x8664` (Windows x64) |
| SHA-256 | `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` |

Static capability scan of the build:

| Literal | Present |
|---|---|
| `provision-app-key` | Yes |
| `rotate-app-key` | Yes |
| `clear-app-key-previous` | Yes |
| `recover-app-key-rotation` | Yes |
| `app_key.v1.bin` | Yes |
| `app_previous_key.v1.bin` | Yes |
| `app_key_rotation` | Yes |
| `RuntimeManager.AppKey.` | Yes |

No network access and no package installation. The debug executable was not used.

---

## 3. Isolated executable replacement

| Item | Value |
|---|---|
| Destination | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| Old SHA-256 | `b3ba97e5321d6c189af29cb1b0abf2c109fb3917b681f3e3c8c2572e306bceff` (matches recorded 3C-5P build) |
| New SHA-256 | `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` |
| Copy verification | New destination hash equals fresh build hash exactly |
| Backup | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.3C-5P-b3ba97e5.bak` |
| Backup SHA-256 | `b3ba97e5321d6c189af29cb1b0abf2c109fb3917b681f3e3c8c2572e306bceff` (3,812,864 bytes) |
| Backup pre-existence | None; created fresh, not overwritten |
| Processes before replacement | 0 `*applymate*` |
| Post-copy PE / capabilities | `0x8664`; all APP_KEY commands and pipe prefix present |

The backup was retained. No process was terminated.

---

## 4. Isolated Laravel backend refresh

Source: `C:\xampp\htdocs\Laravel\ApplyMate`
Destination: `C:\ApplyMate-Integration-Test\install\app\backend`

| File | Action | SHA-256 (source = destination) |
|---|---|---|
| `app\Providers\RuntimeAppKeyServiceProvider.php` | Created | `aaa6bc9a4a5aa0a16e7deafa96a7565d7ddd4e3b65c21a88441e633d4d8f8388` |
| `app\Services\RuntimeAppKeyClient.php` | Created | `02b7b16e44261ab7faf6ae78762540f663950dbdbfefd3686d7dc67c79679c46` |
| `app\Services\PipeRuntimeAppKeyClient.php` | Created | `827b59e751a3decf7d048fad094bada0e752cac998ad5f092899cb7d6933bcef` |
| `app\Services\AppKeyFormat.php` | Created | `6112e1e1f84807ca2f6b6985cf9378d8a41e809699b052ac317660880e126401` |
| `bootstrap\providers.php` | Replaced with approved source | `04b459a70ec7a547ae5e2dcff614fe4052cbf5f8c851e056e81ef34938474f2c` |

`bootstrap\providers.php` before: SHA-256 `2ef405f9…358953`, registering only `AppServiceProvider`.
After:

```php
return [
    App\Providers\RuntimeAppKeyServiceProvider::class,
    App\Providers\AppServiceProvider::class,
];
```

Nothing else in the backend was copied or changed. No `.env`, secret, Git metadata, development configuration or machine configuration was copied.

### PHP syntax (isolated PHP 8.4 runtime)

All five files: `No syntax errors detected` (exit 0 each), using
`C:\ApplyMate-Integration-Test\install\runtime\php\php.exe -l`.

### Backend state

- `bootstrap\cache\config.php`: **absent**
- `.env`: **absent**
- No configuration cache was generated.

---

## 5. Re-run of Stage 3C-5W preflight

| Check | Result |
|---|---|
| Isolated executable hash equals fresh build | Yes — `855bb216…f3ea9b` |
| APP_KEY commands available | Yes (static scan) |
| `provision-status` reports APP_KEY state | Yes — `app_key=missing previous_app_key=missing app_key_rotation=missing` |
| Backend APP_KEY files present | All four present, hashes match source |
| Provider registration correct | Yes |
| `install.id` unchanged | Yes — SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4`, mtime 2026-11-20 20:38:04 |
| Existing four DPAPI records valid | Yes — all `present` |
| APP_KEY current/previous absent | Yes — both files absent |
| Configuration cache absent | Yes |
| `.env` absent | Yes |
| Application/runtime service running | No — 0 `*applymate*` processes |

Preflight: **PASS**. Provisioning proceeded.

---

## 6. APP_KEY provisioning

Command (exact approved interface, `--state-dir` only):

```powershell
ApplyMate.RuntimeManager.exe provision-app-key --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state
```

Result:

```text
EXIT=0
provision-app-key worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```

- Output length 164 characters, fixed-format, secret-free.
- Key generated by `app_key::generate_app_key()`: OS CSPRNG, 32 bytes, canonical `base64:` representation.
- Stored through `RuntimeSecrets::create_app_key()` → `ProtectedSecretStore::create(SecretKind::AppKey, …)` at revision 1.
- The plaintext was dropped immediately after storage and never printed, logged, or written to argv/env/report.
- The command refuses to overwrite: `load_app_key` present → `AlreadyProvisioned`; orphan previous → `StateUnavailable`.

Created record:

| Item | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state\secrets\app_key.v1.bin` |
| Size | 469 bytes |
| Timestamp | 2026-11-21 10:02:55 |
| `app_previous_key.v1.bin` | Absent |

No `.env`, configuration cache, rotation, clear or recovery action was performed.

---

## 7. DPAPI, install ID and key-format verification

`provision-status` returns `app_key=present` only when the full load chain succeeds. Source-verified chain:

1. **File safety** — exists, regular file, not a reparse point.
2. **Envelope** — schema version, algorithm and declared kind.
3. **Installation binding** — envelope install id equals the isolated `install.id`.
4. **DPAPI** — CurrentUser unprotect of the payload.
5. **Format/length** — `load_validated` → `validate_app_key`:
   - `base64:` prefix;
   - strict unpadded Base64 decode;
   - decoded length exactly 32 bytes (`KEY_BYTES`);
   - canonical re-encode equality (no padding or non-canonical bits).

Therefore `app_key=present` proves: the record exists, CurrentUser DPAPI decryption succeeds, the install id matches, the envelope is intact, and the key is a valid 32-byte Laravel key.

Repeated status checks:

```text
RUN1 (exit 0): worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
RUN2 (exit 0): identical
CONTAINS_BASE64=False
```

No key material, prefix fragment or reversible encoding was emitted.

### Install ID and revision

- `install.id`: unchanged, 28 bytes, hash `baef91cd…ce8c4e4`, bound successfully by all five records.
- APP_KEY revision: **1**. Verified by construction — the only write in `provision_app_key()` is `create_app_key(&install_id, 1, …)`. There is no revision display command; the envelope revision was not decrypted separately, to avoid handling plaintext outside the approved store.

---

## 8. Rotation, configuration cache and channel availability

| Item | Result |
|---|---|
| Rotation state | `stable` |
| Previous-key record | `missing` (absent) |
| Configuration cache | Absent; none created |
| `.env` | Absent; none created |
| Existing four DPAPI records | All `present` (unchanged hashes/timestamps) |
| `helper.log` | 0 bytes |

Protected retrieval channel availability (structural):

- `app_key` is in `ALLOWED_COMMANDS`;
- `RuntimeManager.AppKey.<install_id>` pipe literal present in the installed build;
- zero-token connection challenge (`CHALLENGE`, `APP_KEY_ZERO_TOKEN`) present;
- Laravel provider/client files installed and syntax-valid;
- config-cache fail-closed path installed.

The channel was **not** exercised end-to-end, because that requires starting `serve` and Laravel, which this stage prohibits. End-to-end retrieval belongs to Stage 3C-5X.

---

## 9. Commands executed and actual results

| Command / inspection | Result |
|---|---|
| Source scans (`SecretKind`, commands, protocol, server, auth, provider) | All approved elements present |
| `Get-FileHash Cargo.lock` before/after | Identical (`b429d824…e47935`) |
| `cargo build --offline --locked --release --target x86_64-pc-windows-msvc` | Success, 19.25 s |
| PE header read of build and installed copy | `0x8664` both |
| Static capability scan | All APP_KEY commands/records present |
| Backup copy + hash | Created; 3C-5P hash preserved |
| Copy build → install + hash | Exact match |
| Backend copy ×5 + hash comparison | All match source |
| `php.exe -l` ×5 | No syntax errors |
| `provision-status` (pre-provision) | `app_key=missing previous_app_key=missing app_key_rotation=missing` |
| `provision-app-key --state-dir …` | Exit 0; `app_key=present`, `app_key_rotation=stable` |
| `provision-status` ×2 (post-provision) | Identical, exit 0, no secret material |
| File/hash/timestamp checks | As reported above |
| `Get-Process '*applymate*'` | 0 |
| `git status` counts | See §11 |

No test suite was re-run: no source file was modified in this stage, and the approved implementation was already verified in R2 (`577 passed, 0 failed`). This stage verified the built artifact and its behavior instead.

---

## 10. Files created or modified

| Path | Change |
|---|---|
| `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` | Replaced with new release build |
| `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.3C-5P-b3ba97e5.bak` | Created (old executable retained) |
| `C:\ApplyMate-Integration-Test\install\app\backend\app\Providers\RuntimeAppKeyServiceProvider.php` | Created |
| `C:\ApplyMate-Integration-Test\install\app\backend\app\Services\RuntimeAppKeyClient.php` | Created |
| `C:\ApplyMate-Integration-Test\install\app\backend\app\Services\PipeRuntimeAppKeyClient.php` | Created |
| `C:\ApplyMate-Integration-Test\install\app\backend\app\Services\AppKeyFormat.php` | Created |
| `C:\ApplyMate-Integration-Test\install\app\backend\bootstrap\providers.php` | Replaced with approved source |
| `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state\secrets\app_key.v1.bin` | Created (DPAPI CurrentUser, 469 bytes) |
| `C:\xampp\htdocs\Laravel\ApplyMate\project-management\reports\Stage-3C-5W-R1-Isolated-Payload-Refresh-and-APP-KEY-Provisioning.md` | Created (this report) |

No other file was created, modified or deleted. The source repository was not modified; the only source-repo addition is this report. `build-target`, `install`, `appdata` and the state records live entirely under `C:\ApplyMate-Integration-Test`.

---

## 11. Git state

| | Before R1 | After R1 |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 17 | 17 |
| Untracked | 39,083 | 39,084 (+1 = this report) |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |

No staging, commit, push, reset, stash, checkout or discard. No `.env`, `.qodo`, XAMPP, Windows setting or Git configuration change.

---

## 12. Failures and deviations

- **No failures.** Build, replacement, backend refresh, preflight, provisioning and verification all succeeded.
- **Deviation (documented, not a safety issue):** the protected retrieval channel is verified structurally, not end-to-end, because starting `serve`/Laravel is outside this stage's authorization.
- **Deviation (report naming):** the owner did not specify a report path; this report follows the established `Stage-3C-5W-R1-…` convention.
- The earlier Stage 3C-5W failure is resolved: the isolated helper and backend now contain the approved APP_KEY implementation.
- The pre-existing `runtime-manager\target\debug` executable was not used or copied.

---

## 13. Safety confirmation

- No MariaDB, Laravel, PHP request, Python Worker or Runtime Manager `serve` process was started; 0 `*applymate*` processes before and after.
- No database connection, migration, account or grant change; no queue job inspected, processed, retried or deleted.
- No `.env` created or modified; no configuration cache generated.
- No package installed; build used `--offline --locked`; `Cargo.lock` unchanged.
- No APP_KEY rotated, cleared or recovered; provisioning was the initial single write.
- No secret displayed, logged, echoed into argv/env, or written to any report/plaintext file.
- Existing 3C-5Q DPAPI records untouched and still `present`.
- No process stopped or terminated; no file deleted; backup retained.
- No Git, Windows, XAMPP or `.qodo` change.

---

## 14. Decision

**PASS.**

The isolated environment now contains the approved Stage 3C-5V runtime and Laravel APP_KEY implementation, and a fresh test-only APP_KEY is securely provisioned at revision 1 in the CurrentUser DPAPI store with:

- `app_key=present`
- `previous_app_key=missing`
- `app_key_rotation=stable`

Pending keys, rotation and recovery were not used. The original development environment, databases, queue jobs and user data remain untouched.

**Stop point:** isolated APP_KEY provisioning complete. Await review and authorization for Stage 3C-5X runtime integration testing.
