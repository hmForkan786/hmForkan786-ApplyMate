# Stage 3C-5T — Approved APP_KEY Delivery Implementation Specification

**Status: SPECIFICATION ONLY — no implementation, no key generated, no service executed**
**Date:** 2026-11-20
**Authoritative decisions:** Stage 3C-5S owner decisions D1–D6 (approved and immutable for this spec)
**Source authority:** current canonical Runtime Manager and Laravel backend source

---

## 0. Six approved owner decisions (restated verbatim)

- **D1 — APP_KEY protected storage:** Add SecretKind::AppKey; record filename `app_key.v1.bin`; approved envelope `base64:<43-character unpadded Base64 encoding of exactly 32 bytes>`; OS CSPRNG generation; `RuntimeSecrets::load_app_key()` and `create_app_key()`; one-shot `provision-app-key`; no plaintext output.
- **D2 — Retrieval authentication:** Dedicated current-user Named Pipe with existing CurrentUserDacl; validate caller Windows SID; verify caller is helper-launched PHP process where possible; approved SID-only fallback when process identity verification unavailable; SID validation mandatory; confirmed identity mismatch fails closed; no bearer-token delivery to PHP.
- **D3 — Transport:** Extend existing APPLYRM2; new allowlisted command under same protocol version; preserve authentication, session, nonce, replay, framing and size limits; apply D2 authorization.
- **D4 — Config cache:** Fail closed whenever `backend/bootstrap/cache/config.php` exists; no automatic config-cache generation; stale cached-key mismatch fails closed; no automatic Artisan command execution.
- **D5 — Rotation:** Manual rotation only with explicit owner authorization; retain at most one previous key; previous-key retrieval uses same protected channel and authorization; do not remove previous key until encrypted-data compatibility verified and removal explicitly authorized; rollback uses previous DPAPI record revision and Laravel restart; no scheduled/automatic rotation.
- **D6 — D-02:** Keep D-02 unchanged; no secrets in argv or process environment; DPAPI-protected APP_KEY delivery through approved authenticated APPLYRM2 channel; Option A environment injection rejected.

---

## 1. Exact source references

| Area | File / lines | Current fact |
|---|---|---|
| Secret kinds | `runtime-manager/src/protected_secret.rs:65-95` | Four kinds; no AppKey |
| Envelope | `src/protected_secret.rs:176-260` | `v/kind/alg/install_id/revision` header + DPAPI payload; install-id binding |
| Secret API | `src/runtime_secrets.rs:37-110` | Typed load/create methods for four kinds |
| Provisioning | `src/provisioning.rs`, `src/main.rs:90-205` | One-shot commands; stdin secrets; no plaintext output |
| Protocol | `src/protocol.rs:14-45,94-155,190-384` | APPLYRM2 magic, 4096-byte bound, allowlist, T/S/C/N/O/L/P fields, strict parsing |
| Auth | `src/auth.rs:58-85` | Token constant-time compare; token expiry |
| Replay | `src/replay.rs` | 5-minute window, capacity-bounded, fail closed |
| Server pipeline | `src/server.rs:333-425` | parse → auth → session → replay → dispatch; logging only cmd/bytes/code |
| Named pipe DACL | `src/win.rs:280-305,382-475` | CurrentUserDacl built from current-user SID |
| Process identity | `src/inspect.rs:18-27`, `src/identity.rs:128-145`, `src/process_registry.rs` | LiveIdentity/ProcessIdentity exact fields; fresh verification |
| Start lifecycle | `src/start_lifecycle.rs` | Laravel launched with control-hash digest env; identity registered before readiness |
| Laravel key | `config/app.php:90-108` | `'key' => env('APP_KEY')`, AES-256-CBC, `APP_PREVIOUS_KEYS` |
| Laravel provider | `app/Providers/AppServiceProvider.php`, `bootstrap/providers.php` | Existing provider registration hook |
| Encrypter timing | `vendor/.../EncryptionServiceProvider.php:16-43` | `encrypter` is a lazy singleton; config read at resolution; serializable-closure key read at provider registration |
| Config cache | `bootstrap/cache/`, `backend/bootstrap/cache/` | No `config.php` currently; only `packages.php`/`services.php` |

---

## 2. Secret storage contract (D1)

### Files and types
- Add `SecretKind::AppKey`; `as_str() = "app_key"`; `file_name() = "app_key.v1.bin"`.
- Store under `<state-dir>\secrets\app_key.v1.bin` via existing `ProtectedSecretStore`.
- Envelope: existing v1 format; `kind=app_key`, `alg=dpapi-currentuser`, `install_id` from isolated install, `revision >= 1`.
- Payload validation: exactly `base64:<43-character unpadded Base64>`; decode to exactly 32 bytes; canonical re-encode match; reject whitespace/prefix variants.
- Generation: OS CSPRNG 32 bytes; encode once; store DPAPI envelope; output only status (`app_key=present`), never value.

### API
- `RuntimeSecrets::load_app_key(&install_id) -> Result<Option<String>, SecretStoreError>`.
- `RuntimeSecrets::create_app_key(&install_id, revision, &key) -> Result<(), SecretStoreError>`.
- Provisioning command: `provision-app-key --state-dir <dir>` (no secret args, no stdin needed, no plaintext output).

### Failure behavior
| Condition | Result | Code |
|---|---|---|
| Missing file | Laravel preflight blocked | `app_key_missing` |
| Malformed envelope / bad format | fail closed | `app_key_invalid` |
| Install id mismatch | fail closed | `app_key_install_mismatch` |
| DPAPI decrypt failure | fail closed | `app_key_unavailable` |
| Revision unsupported | fail closed | `app_key_invalid` |

No fallback, no plaintext file, no default key, no `.env` write.

---

## 3. APPLYRM2 contract (D3)

### Command and schema
Use **one** new allowlisted command: `app_key`.

Request (all existing fields; no new field):
```text
APPLYRM2
T:0000000000000000000000000000000000000000000000000000000000000000
S:<32-hex connection challenge issued by helper>
C:app_key
N:<32-hex random nonce>
O:<slot>       // 0 = current key, 1 = previous key; other values rejected
L:0
```
- `T:` all-zero marker is **not a bearer token**; it is accepted only on the dedicated app-key pipe in local mode after D2 authorization.
- `S:` is a single-use, 32-hex challenge generated by the helper per pipe connection (not derived from any secret).
- `O:` slot selection is defined only for `app_key`; all other commands keep existing pagination semantics.
- Frame limits unchanged: `MAX_MESSAGE_BYTES = 4096`, `MIN_MESSAGE_BYTES = 12`, 4-byte little-endian length prefix.

Response:
```text
APPLYRM2-RESP
S:OK|C:OK|M:app key|D:{"key":"base64:...","previous":null}
```
or error responses with `C:` codes below. Response `data` contains plaintext key bytes over the pipe only; never logged.

### Error codes
`APP_KEY_MISSING`, `APP_KEY_INVALID`, `APP_KEY_INSTALL_MISMATCH`, `APP_KEY_UNAVAILABLE`, `APP_KEY_PREVIOUS_MISSING`, `INVALID_KEY_SLOT`, `CALLER_UNAUTHORIZED`, `CALLER_IDENTITY_MISMATCH`, `CHALLENGE_INVALID`, `REPLAY_DETECTED`, `REPLAY_CACHE_FULL`, plus existing framing/protocol errors.

### Authentication pipeline for this command only
1. Dedicated pipe accept.
2. D2 caller authorization (§4).
3. Helper issues connection challenge (`S:`).
4. Request parsed by existing `parse_request` (token shape check passes on zero marker).
5. Local-mode auth verifies `T` marker + connection challenge; existing `auth::verify` continues unchanged for all other commands/endpoints.
6. Existing `session_hex` current-session check is **replaced for this pipe only** by the connection-challenge check; no bearer token is delivered to PHP.
7. Existing replay cache `check_and_insert(nonce, monotonic_now_ms())` runs after auth, unchanged.
8. Dispatch `app_key` loads protected record and returns response; log only `cmd`, byte count and result code.

### Secret response handling / memory lifetime
- Decrypted key held in a local `String` for the response only; no cloning into global state; no persistence.
- No `zeroize` dependency is currently approved; plaintext remains in freed heap until reused — document as a residual limitation, not a claim of destruction.
- `Response.data` must not be included in any log statement. Current server logging already logs code/message only; preserve this.

### Replay behavior
- Same bounded 5-minute cache; nonce reuse ⇒ `REPLAY_DETECTED`; full cache ⇒ `REPLAY_CACHE_FULL`; challenge is single-use per connection even with a fresh nonce.

### [NEW OWNER DECISION REQUIRED] Circular authentication
D2/D3 require APPLYRM2 auth but forbid bearer-token delivery to PHP. The report does not state how PHP satisfies `T:`/`S:`. This spec proposes the connection-challenge local mode above so no bearer secret is delivered. **Owner must explicitly confirm** that this is an acceptable authenticated local mode under “extend APPLYRM2” before implementation. Do not substitute a token in env/argv/file.

---

## 4. Caller authorization (D2)

### Pipe
- Dedicated endpoint name: `Local\\ApplyMate.RuntimeManager.AppKey.<install_id>`.
- Create with existing `CurrentUserDacl` (`win.rs:280-305`); no world/service access.

### SID validation (mandatory)
- On connect, call `GetNamedPipeClientProcessId` to obtain caller PID.
- Open process with `PROCESS_QUERY_LIMITED_INFORMATION`; `OpenProcessToken(TOKEN_QUERY)`; `GetTokenInformation(TokenUser)`; compare SID bytes with the current-user SID from `win::current_user_sid()` (`win.rs:382-426`) using constant-length/constant-time-style byte compare.
- SID mismatch ⇒ `CALLER_UNAUTHORIZED` and close connection.

### PHP process identity verification
- Attempt `inspect_process(client_pid)` (`inspect.rs:125`) and compare with the registered `ProcessIdentity` for `ServiceRole::Laravel` (`process_registry.rs::verify_for_action`).
- Exact match (PID, canonical path, start FILETIME, command hash, loopback listener owner) ⇒ authorized.
- **Confirmed mismatch** (live inspection succeeded and any field differs from registered Laravel identity) ⇒ `CALLER_IDENTITY_MISMATCH`; fail closed.
- **Unavailable** (inspection error `AccessDenied`/`InspectionFailed`, or no registered Laravel identity) ⇒ approved SID-only fallback only if SID validation passed.
- `NotFound` (process gone) ⇒ fail closed; not SID fallback.
- Log only safe code (`caller_identity_unavailable` or mismatch code), never PID/path/hash.

### Fail-closed cases
SID mismatch; confirmed identity mismatch; process gone; challenge mismatch; replay; cache full; missing/invalid APP_KEY; config cache present; install-id mismatch.

---

## 5. Laravel bootstrap design (D4)

### Provider registration
- Add `app/Providers/RuntimeAppKeyServiceProvider.php`.
- Register it in `bootstrap/providers.php` **before** `AppServiceProvider`.
- In `register()`:
  1. assert no config cache file (§5.1);
  2. request current key via the app-key pipe (§3–4);
  3. `config(['app.key' => $key])`;
  4. request previous key if slot 1 is available and map to `config(['app.previous_keys' => [$prev]])`;
  5. throw a safe exception on any authorization/key error before encrypter resolution.
- Encrypter is a lazy singleton (`EncryptionServiceProvider.php:16-43`), so config set during registration is used when resolved. Test must prove this with a real Laravel bootstrap mock (no service start).

### 5.1 Config cache
- Helper preflight fails closed if `<install>\app\backend\bootstrap\cache\config.php` exists: `app_config_cache_present`.
- No Artisan command is run by helper; no automatic cache generation.
- Laravel provider repeats the check at boot; if a cached key differs from the protected key by `hash_equals`, fail closed with `app_cached_key_conflict` and no value in logs.
- If no `config.php`, `env('APP_KEY')` is irrelevant because provider sets config directly; no `.env` is needed.

### 5.2 No plaintext persistence
No `.env`, no `config.php` generated, no key in argv, env, logs, diagnostics, source tree or packaging.

---

## 6. Previous-key support and rotation (D5)

### Storage representation
`ProtectedSecretStore` currently overwrites a record on `replace()` and has no revision history. D5 requires at most one previous key and rollback via previous DPAPI revision. D1 defines only `app_key.v1.bin` with a single-key payload.

**[NEW OWNER DECISION REQUIRED]** Choose the exact representation:
- (a) add a second approved secret kind/file `app_key_previous.v1.bin` (same envelope/auth), or
- (b) extend `app_key.v1.bin` payload to contain current + optional previous key (changes D1 envelope).

This spec does not choose. Both require explicit owner approval; no implicit expansion of D1.

### Retrieval and mapping
- Slot 1 on `app_key` uses identical pipe, SID, process-identity, challenge and replay rules.
- If absent ⇒ `APP_KEY_PREVIOUS_MISSING` (non-fatal for normal boot; fatal only if rotation verification requires it).
- Map at most one value into `app.previous_keys`; validate with the same base64/32-byte rule.
- Never log or expose previous key values.

### Rotation workflow (manual, owner-authorized)
1. Owner explicitly authorizes rotation.
2. Operator provisions new DPAPI record (and previous-key representation chosen above) in isolated state dir.
3. Restart Laravel; provider loads new current key and one previous key.
4. Verify encrypted-data compatibility (test using isolated data only).
5. Only after explicit owner authorization, remove the previous key.

### Rollback
Restore previous DPAPI record revision, restart Laravel; no source edit; no automatic rollback.

### No automatic rotation
No scheduler, timer, automatic revision advance or silent key replacement.

---

## 7. Start lifecycle changes (D6 preserved)

- Add Required preflight item `laravel.app_key` (`depends_on ["laravel"]`) that validates DPAPI record presence/format/install-id without revealing value.
- Add Required preflight item `laravel.config_cache_absent` (`depends_on ["laravel"]`) per D4.
- Laravel Start must fail before `Command::spawn()` if either item is not Ready.
- Dependent Python Worker is blocked when Laravel is blocked (existing dependency gate).
- Existing MariaDB → Laravel → Worker and Stop Worker → Laravel → MariaDB orders unchanged.
- No new env var containing a secret; `APPLYMATE_RUNTIME_CONTROL_HASH` remains the only child env value and is a non-secret digest.

---

## 8. Required source files to change (future implementation)

| File | Change |
|---|---|
| `runtime-manager/src/protected_secret.rs` | Add AppKey kind (and previous-key kind if owner chooses option 6a) |
| `runtime-manager/src/runtime_secrets.rs` | Add load/create app-key methods |
| `runtime-manager/src/provisioning.rs`, `src/main.rs` | Add `provision-app-key` one-shot command |
| `runtime-manager/src/protocol.rs` | Add `app_key` to allowlist; document O-slot semantics |
| `runtime-manager/src/auth.rs` or new local auth module | Connection-challenge local-mode auth (owner confirmation required §3) |
| `runtime-manager/src/win.rs` | Add pipe client PID/SID helpers |
| `runtime-manager/src/server.rs` | Dedicated pipe instance; authorization; dispatch; secret-free logging |
| `runtime-manager/src/runtime_preflight.rs` | Add `laravel.app_key` and `laravel.config_cache_absent` items |
| `runtime-manager/src/start_lifecycle.rs` | Validate gate before Laravel launch |
| Laravel `app/Providers/RuntimeAppKeyServiceProvider.php` (new), `bootstrap/providers.php` | Early config injection and fail-closed checks |

No changes to MariaDB, Worker, Job Object, quarantine, operation guard or APPLYRM2 version.

---

## 9. Test matrix (specification only — not executed)

| # | Test | Expected |
|---|---|---|
| 1 | APP_KEY generation + envelope validation | 32 bytes; canonical base64; DPAPI envelope `app_key`; no plaintext output |
| 2 | DPAPI load + install binding | Load OK for isolated install id; mismatch fails closed |
| 3 | Missing credential | Preflight `app_key_missing`; no PHP launch |
| 4 | Corrupt/invalid envelope | `app_key_invalid`; fail closed |
| 5 | DPAPI decrypt failure | `app_key_unavailable`; fail closed |
| 6 | APPLYRM2 framing/auth allowlist/replay | 4096 bound enforced; `app_key` allowed; replay/nonce/challenge failures rejected |
| 7 | Valid SID | Authorized |
| 8 | Invalid SID | `CALLER_UNAUTHORIZED` |
| 9 | Matching PHP identity | Authorized via identity path |
| 10 | Identity unavailable + approved SID fallback | Authorized, safe code logged |
| 11 | Confirmed identity mismatch | `CALLER_IDENTITY_MISMATCH`; fail closed |
| 12 | Provider timing | Config key set before encrypter resolution |
| 13 | Config cache absent / present | Absent succeeds; present blocks before launch |
| 14 | Cached-key conflict | `app_cached_key_conflict`; no value logged |
| 15 | Previous-key mapping/rotation | At most one previous key; identical auth; removal only explicit |
| 16 | Start blocked before PHP launch | No process created on any key failure |
| 17 | Secret-free logs/IPC | No key/fragment/base64 in logs or diagnostics |
| 18 | No plaintext persistence | No `.env`, no `config.php`, no temp file |

---

## 10. Migration / rollback

- Migration: implement code, provision isolated APP_KEY, verify preflight, then allow Laravel start. XAMPP/development `.env` untouched.
- Rollback: revert code or leave APP_KEY unprovisioned ⇒ Laravel start blocked; restore prior DPAPI revision for key rollback. No destructive cleanup.
- No queue job, database, Worker or service operation.

---

## 11. Unresolved owner decisions

1. **Local-mode APPLYRM2 auth** (circular authentication): approve connection-challenge mode with zero-token marker and SID + process identity authorization, or specify an alternative that delivers no bearer secret to PHP.
2. **Previous-key storage representation**: choose (a) second SecretKind/file, or (b) extended `app_key.v1.bin` payload; both change D1/D5 details.

No other new decisions are introduced by this specification.

---

## 12. Recommended implementation order

1. Resolve §11 owner decisions.
2. Add secret kind/storage/provisioning + tests 1–5.
3. Add pipe/SID/process authorization + tests 7–11.
4. Add APPLYRM2 local-mode command/challenge/replay + test 6.
5. Add preflight/Start gate + test 16.
6. Add Laravel provider/config-cache logic + tests 12–14.
7. Add previous-key/rotation workflow + test 15.
8. Final secret-free diagnostics and no-plaintext-persistence verification + tests 17–18.

**Stop point:** specification complete. Await owner decisions and explicit implementation approval.
