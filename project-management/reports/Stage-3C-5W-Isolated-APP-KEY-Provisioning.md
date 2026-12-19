# Stage 3C-5W — Isolated APP_KEY Provisioning

**Date:** 2026-11-21
**Decision:** **FAIL — BLOCKED BEFORE PROVISIONING**
**Reason:** the isolated Runtime Manager binary and the isolated Laravel backend predate the approved Stage 3C-5V/R1/R2 APP_KEY implementation. The `provision-app-key` command does not exist in the isolated executable.

No APP_KEY was generated. No state record was created or modified. No service was started.

---

## 1. Preflight results

### 1.1 Isolated helper identity

| Check | Result |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| Size | 3,812,864 bytes |
| Last write | 2026-11-20 20:27:09 |
| SHA-256 | `b3ba97e5321d6c189af29cb1b0abf2c109fb3917b681f3e3c8c2572e306bceff` |
| Recorded 3C-5P hash | `b3ba97e5321d6c189af29cb1b0abf2c109fb3917b681f3e3c8c2572e306bceff` |
| Match | **Yes** — unmodified 3C-5P build |

### 1.2 APP_KEY command availability in the isolated helper

Static ASCII scan of the exact binary:

| Symbol | Present |
|---|---|
| `provision-app-key` | **No** |
| `rotate-app-key` | **No** |
| `clear-app-key-previous` | **No** |
| `recover-app-key-rotation` | **No** |
| `app_key.v1.bin` | **No** |
| `app_previous_key.v1.bin` | **No** |
| `provision-status` | Yes |
| `provision-worker-token` | Yes |

Behavioral confirmation — the isolated helper's read-only status command:

```text
ApplyMate.RuntimeManager.exe provision-status --state-dir <isolated-state>
-> provision-status worker_token=present db_probe=present runtime_control=present db_shutdown=present
```

There is no `app_key=`, `previous_app_key=` or `app_key_rotation=` output because the 3C-5V status fields are not compiled into this build.

**Conclusion:** the approved `provision-app-key` implementation is **not available in the isolated executable**.

### 1.3 Isolated Laravel backend

Path: `C:\ApplyMate-Integration-Test\install\app\backend`

| Check | Result |
|---|---|
| `artisan` | Present |
| `vendor\autoload.php` | Present |
| `public\index.php` | Present |
| `bootstrap\providers.php` | Present, but registers only `App\Providers\AppServiceProvider::class` |
| `app\Providers\RuntimeAppKeyServiceProvider.php` | **Absent** |
| `app\Services\PipeRuntimeAppKeyClient.php` | **Absent** |
| `app\Services\RuntimeAppKeyClient.php` | **Absent** |
| `app\Services\AppKeyFormat.php` | **Absent** |
| Laravel framework | `^12.0` |
| `.env` | **Absent** (correct for this stage) |
| `bootstrap\cache\config.php` | **Absent** (correct) |

**Conclusion:** the isolated backend contains none of the Stage 3C-5V Laravel integration, so the protected retrieval channel is also absent.

### 1.4 Isolated state directory and DPAPI records

State dir: `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state`

| File | Size | Last write |
|---|---|---|
| `control.token` | 138 | 2026-11-20 20:38:04 |
| `helper.log` | 0 | 2026-11-20 20:38:04 |
| `install.id` | 28 | 2026-11-20 20:38:04 |
| `mariadb-identity.json` | 355 | 2026-11-20 20:39:56 |
| `runtime.json` | 39 | 2026-11-20 20:38:04 |
| `secrets\worker_token.v1.bin` | 458 | 2026-11-20 20:38:30 |
| `secrets\runtime_control.v1.bin` | 461 | 2026-11-20 20:38:30 |
| `secrets\db_probe.v1.bin` | 486 | 2026-11-20 20:38:46 |
| `secrets\db_shutdown.v1.bin` | 489 | 2026-11-20 20:38:46 |

- All four existing DPAPI records load and decrypt successfully (`provision-status` returned `present` for each).
- `install.id` is well-formed (`install_id=` + 16 lowercase hex characters; 28 bytes).
- **No `app_key.v1.bin` and no `app_previous_key.v1.bin` exist** — the APP_KEY record set is in its clean initial state.

### 1.5 Rotation state

- File-level: no current and no previous APP_KEY record → the source-level classifier would report `missing` (clean initial provisioning state).
- Because the isolated helper lacks `app_key_rotation`, this cannot be reported by the installed binary.

### 1.6 Configuration cache

`bootstrap\cache\config.php` is absent. No configuration cache exists in the isolated backend. No cache was generated.

### 1.7 Preflight verdict

**FAIL.** Two hard prerequisites are not met:

1. the isolated helper does not implement `provision-app-key`;
2. the isolated backend does not implement the approved retrieval provider/client.

The stage instruction is explicit: if any prerequisite fails, stop without making changes and provide a correction report. This report is that stop.

---

## 2. Provisioning result

**Not performed.**

- No key was generated.
- No DPAPI record was written.
- No revision was created.
- No `.env` was created or modified.
- No configuration cache was created.

Attempting to invoke `provision-app-key` against the isolated binary would fail at argument dispatch (`CommandKind::Unknown` → usage, exit code 2), which is why it was not attempted after the static and behavioral preflight.

---

## 3. DPAPI verification result

The existing 3C-5Q credentials were re-verified read-only and remain usable:

```text
provision-status worker_token=present db_probe=present runtime_control=present db_shutdown=present
```

This proves CurrentUser DPAPI decryption works for this Windows user in the isolated state directory. No APP_KEY record exists, so no APP_KEY DPAPI verification was possible or performed.

---

## 4. Install ID and revision verification

- `install.id` is present and well-formed; its value is not disclosed here.
- The four existing records are bound to it and loaded successfully through the install-id validation path.
- APP_KEY revision: **not applicable** — the record does not exist.

---

## 5. APP_KEY rotation state

- Intended initial state: `missing` → after approved provisioning, `stable`.
- Actual isolated state: no APP_KEY files exist (clean).
- Reported state from the installed helper: **unavailable** (command not present).
- No interrupted, foreign or invalid APP_KEY state exists.

---

## 6. Configuration-cache status

- `bootstrap\cache\config.php`: **absent**.
- No cache file was created, read, modified or deleted.

---

## 7. Files created or modified

| Path | Change |
|---|---|
| `C:\xampp\htdocs\Laravel\ApplyMate\project-management\reports\Stage-3C-5W-Isolated-APP-KEY-Provisioning.md` | Created (this report) |

No file under `C:\ApplyMate-Integration-Test` was created, modified or deleted. State-directory timestamps remained at their 2026-11-20 values. No source file, `.env`, `.qodo`, XAMPP file, Git configuration or Windows setting was changed.

---

## 8. Commands executed and results

| Command / inspection | Result |
|---|---|
| `Get-Item` / `Get-FileHash` on isolated helper | SHA-256 matches the recorded 3C-5P build |
| ASCII scan of helper for command literals | All APP_KEY commands and file names **absent** |
| `ApplyMate.RuntimeManager.exe provision-status --state-dir <isolated>` | Exit 0; four credentials `present`; no APP_KEY fields |
| Directory listings of state dir and `secrets` | Four DPAPI records; no APP_KEY records |
| Backend file existence checks | Backend core present; APP_KEY provider/client files **absent** |
| `bootstrap\providers.php` read | Only `AppServiceProvider` registered |
| `bootstrap\cache\config.php` check | Absent |
| `.env` check | Absent |
| `Get-Process '*applymate*'` | 0 |
| `git status` (source repo) | Staged 0, modified 17, untracked 39,082, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |

No focused provisioning test could be run, because the command under test is absent from the isolated binary. The source-level APP_KEY suite remains verified from Stage 3C-5V/R1/R2 (577 Rust tests passed at the end of R2), but that does not change the isolated environment.

---

## 9. Blockers and security concerns

### Blocker 1 — isolated helper is pre-APP_KEY

The binary is the exact 3C-5P build. It predates Stage 3C-5V, R1 and R2. It cannot provision, read, rotate, clear or recover an APP_KEY. It also cannot expose the protected APP_KEY pipe.

### Blocker 2 — isolated backend is pre-APP_KEY

`RuntimeAppKeyServiceProvider`, `RuntimeAppKeyClient`, `PipeRuntimeAppKeyClient`, `AppKeyFormat` are absent, and `bootstrap/providers.php` does not register the provider. Even with a new helper, Laravel could not retrieve the key.

### Security note — do not use the source debug binary

`runtime-manager\target\debug\applymate-runtime-manager.exe` (a prior-stage test artifact) does contain `provision-app-key`, but it is:

- a debug build, not the recorded release build;
- not installed in the isolated root;
- not verified against the recorded hash.

Using or copying it would violate the recorded-build prerequisite and the stage's authorization boundary. It was not used.

### Security note — no state risk

No APP_KEY records exist, so there is no risk of overwriting, recovering or rotating anything. The four existing DPAPI records are untouched.

---

## 10. Proposed correction (requires owner approval)

To make Stage 3C-5W executable, the isolated environment must be brought up to the approved implementation. This is a build/installation action, outside the current provisioning authorization.

1. Rebuild the helper from the canonical source with the approved 3C-5P procedure (`cargo build --offline --locked --release --target x86_64-pc-windows-msvc`, `CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target`).
2. Record the new SHA-256 and PE metadata.
3. Replace `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` only after confirming the old hash and obtaining explicit approval.
4. Copy the Stage 3C-5V backend files into the isolated payload:
   - `app\Providers\RuntimeAppKeyServiceProvider.php`
   - `app\Services\RuntimeAppKeyClient.php`
   - `app\Services\PipeRuntimeAppKeyClient.php`
   - `app\Services\AppKeyFormat.php`
   - updated `bootstrap\providers.php`
5. Re-run the 3C-5W preflight, then provision and verify.

No step above was performed.

---

## 11. Decision

**FAIL — provisioning not performed.**

The completion criterion (a valid test-only APP_KEY securely provisioned and verified in the isolated environment) was **not** met. The development environment, all existing user data, the isolated state records, the six pending queue jobs and all processes remain untouched.

**Stop point:** awaiting owner approval for the helper rebuild and backend payload refresh before re-attempting Stage 3C-5W.
