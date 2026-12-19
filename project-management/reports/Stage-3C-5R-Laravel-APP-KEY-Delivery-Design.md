# Stage 3C-5R — Secure Laravel APP_KEY Delivery Design

**Status: DESIGN ONLY — no source/config/credential change, no service launched**
**Date:** 2026-11-20

---

## 1. Existing architecture findings

| Finding | Source |
|---|---|
| Laravel reads the application key from `env('APP_KEY')`; cipher `AES-256-CBC`; `APP_PREVIOUS_KEYS` supported for rotation. | `config/app.php:90-108` |
| No Laravel-side DPAPI/ProtectedData code exists; no PHP bootstrap/provider retrieves secrets from the helper. | search of `app/`, `config/`, `bootstrap/` |
| Runtime config cache is absent in both canonical and backend payloads (`bootstrap/cache/config.php` not present); only `packages.php`/`services.php` exist. | `bootstrap/cache/`, `backend/bootstrap/cache/` |
| Runtime Manager has four DPAPI secret kinds: worker token, DB probe, runtime control, DB shutdown — **no APP_KEY kind**. | `runtime-manager/src/protected_secret.rs:65-95` |
| `RuntimeSecrets` exposes typed load/create methods only for those four kinds. | `runtime-manager/src/runtime_secrets.rs:37-110` |
| Provisioning commands are one-shot CLI commands; passwords/tokens are never accepted via argv; generated tokens are not printed. | `runtime-manager/src/provisioning.rs`, `src/main.rs:90-205` |
| Laravel `ServiceSpec` uses `php -c <php.ini> artisan serve --host 127.0.0.1 --port <port>`; only a **non-secret** control-hash digest is currently added to the child environment. | `runtime-manager/src/service_spec.rs:270-292` |
| `EnvVar::new()` rejects secret-like key/value words, but the denylist does not include the bare substring `key`; `APP_KEY` would pass mechanical validation. This is a gap in the validator, not permission to pass a secret. | `src/service_spec.rs:75-110`, `:348-356` |
| Approved D-02 explicitly requires **“no secrets in argv/env”** and “argument and environment values are non-secret only.” | `stage-3c-5a-1-implementation-decisions.md:61,78,81,390` |
| System requirements prohibit secrets in diagnostics, environment dumps and command output. | `system-requirements-and-diagnostics.md:138` |
| Stage 3C-5Q confirmed no APP_KEY delivery mechanism exists and no `.env` was created. | `Stage-3C-5Q-Isolated-DPAPI-Credential-Provisioning.md` |

**Conclusion:** the missing APP_KEY is a genuine architecture gap. Any solution needs a new DPAPI secret kind/provisioning path and either an explicit amendment of D-02 (environment injection) or a new authenticated local retrieval channel (Laravel-side bootstrap).

---

## 2. Option comparison

### Option A — Inject `APP_KEY` into the Laravel child environment at process creation

| Property | Assessment |
|---|---|
| Laravel 12 support | Yes, if no config cache exists; `env('APP_KEY')` is read at config load. |
| Config caching | **Incompatible with an existing config cache** — cached config bypasses `env()`. Isolated payload currently has no `config.php`, but the helper must fail closed if one appears. Regenerating cache would require running Artisan, which is outside the approved lifecycle. |
| Same-user process exposure | Process environment is readable by other same-user processes with sufficient handle rights; weaker than DPAPI at rest. |
| Command-line / argv | No secret in argv. |
| Filesystem / ACL | No plaintext file; secret exists in DPAPI record at rest. |
| DPAPI CurrentUser | Compatible: helper decrypts under the same Windows user that launches PHP. |
| Restart | Each start decrypts fresh; same persisted record gives stable key. |
| Failure/recovery | Missing/invalid/decrypt failure must block Laravel Start before launch; no fallback. |
| Plaintext persistence | Avoided. |
| Conflict | **Directly conflicts with approved D-02 “no secrets in argv/env.”** Requires explicit owner decision to amend D-02. |
| Testability | High with mocked secret provider and spec builder; no service start. |

### Option B — Protected runtime-generated env/config file with strict ACLs

| Property | Assessment |
|---|---|
| Laravel support | Yes only if plaintext is written to `.env` or config cache; both are baked into Laravel config. |
| Config caching | A config cache would make the key persistent in plaintext PHP. |
| Same-user exposure | A CurrentUser-DACL file is still readable by any process running as the owner; no stronger than env, and persistent. |
| DPAPI at rest | Only if the file stores a DPAPI envelope — but PHP has no DPAPI reader in this repository. |
| Feasibility | Would require either plaintext persistence (violates required property) or new PHP-side DPAPI/COM/PowerShell execution (new mechanism and risk). |
| Recommendation | **Not recommended.** |

### Option C — Laravel-side secure bootstrap/provider retrieving the key through an authenticated local mechanism

| Property | Assessment |
|---|---|
| Laravel support | A provider registered early can set `config(['app.key' => $key])` before the encrypter is resolved; Laravel 12 supports this. Must be verified with tests. |
| Config caching | Provider override can win over a cached config value at runtime, but a stale cached key must be treated as a conflict/fail-closed state. |
| Same-user exposure | No plaintext env or file; key exists only in helper memory, transport memory and PHP memory. Strongest option. |
| Command-line / argv | None. |
| DPAPI CurrentUser | Helper decrypts; retrieval channel must be bound to the current user and the helper-owned Laravel process. |
| Restart | Helper decrypts per request; stable key across restarts. |
| Failure/recovery | Provider throws on missing/invalid/unauthorized retrieval → Laravel boot fails closed. |
| Plaintext persistence | Avoided. |
| Conflict | Requires a **new local retrieval channel** and likely a compatible APPLYRM2 command extension; new owner decision required. Circular auth risk: PHP needs credentials to call the helper, and delivering those credentials recreates the problem. Windows pipe client-SID validation plus process-identity checks would need design/approval. |
| Testability | Medium-high with injected provider/channel mocks; no service start. |

### Option D — Existing Laravel-native `.env` / config-cache approach

| Property | Assessment |
|---|---|
| Support | Fully supported by Laravel, but plaintext `.env` and/or `bootstrap/cache/config.php` contain the key. |
| DPAPI at rest | None after generation. |
| Security | Violates required properties; no owner approval sought for plaintext `.env` in 3C-5Q. |
| Recommendation | **Rejected.** |

---

## 3. Recommended approach

**Recommend Option C as the target design**, with Option A documented as the smaller but contract-conflicting fallback.

Rationale:
- Option C is the only approach that keeps the key DPAPI-protected at rest, avoids plaintext files and environment injection, and remains correct under Laravel config caching via an early provider override.
- It does not weaken D-02; it adds a narrowly scoped, authenticated local retrieval path that must be separately approved.
- Option A is simpler and testable but requires amending the approved “no secrets in argv/env” decision; that is an owner decision, not an implementation detail.

The recommendation is **not** an approval. The local retrieval channel design below is a proposal only.

---

## 4. Proposed design (Option C)

### 4.1 Runtime Manager changes

1. Add `SecretKind::AppKey` with file `app_key.v1.bin`; envelope/format validation: Laravel key format `base64:<43-char base64 of 32 bytes>` (or approved equivalent), no plaintext echo.
2. Add `RuntimeSecrets::load_app_key()` / `create_app_key()` using the existing DPAPI store and install-id binding.
3. Add one-shot provisioning command `provision-app-key --state-dir <dir>` that generates the key from OS CSPRNG and stores only the DPAPI envelope; no plaintext output.
4. Add a Required preflight item `laravel.app_key` (`depends_on ["laravel"]`) that reports only present/valid/missing/install-mismatch/invalid — never the value.
5. Add a local retrieval seam behind an injectable trait. Preferred transport: a dedicated current-user named pipe using the existing `CurrentUserDacl`; require caller identity/SID validation and, where possible, verify the caller is the helper-launched PHP process. Avoid bearer-token delivery to PHP.
6. Extend APPLYRM2 only in an explicitly compatible way (new allowlisted command under the same version) **if** the owner approves; otherwise use a separate narrowly scoped local channel with its own approval.
7. Laravel Start must fail closed before process launch when the APP_KEY record is missing, invalid, mismatched or undecryptable.

### 4.2 Laravel changes

1. Add an early service provider (e.g. `AppServiceProvider::register()` or a dedicated `RuntimeAppKeyProvider`) that requests the key through the local channel and calls `config(['app.key' => $key])` before encrypter resolution.
2. If config cache exists with a different key, fail closed and log a safe code (no value). Do not silently use the cached key.
3. Preserve `APP_PREVIOUS_KEYS` support for rotation via protected storage (design detail to approve).
4. No `.env` file, no key in argv, no key in logs or diagnostics.

### 4.3 Rotation and recovery

- Generate a new DPAPI record revision; Laravel retrieves the new key on next restart.
- For encrypted data continuity, expose previous keys through the same protected channel and map them into `app.previous_keys`; rotation policy requires owner approval.
- Rollback: restore previous DPAPI record revision (outside source), restart Laravel; no source edit required.
- Config cache: if ever enabled, it must be invalidated by an approved maintenance step; the provider must detect mismatch and fail closed.

---

## 5. Test plan (proposed only — not executed)

| # | Test | Expected |
|---|---|---|
| 1 | Valid protected APP_KEY retrieval | Provider receives canonical key; config set; no value in logs |
| 2 | Missing credential | Laravel boot/Start blocked with `app_key_missing`; no process start |
| 3 | Invalid DPAPI envelope | `app_key_invalid`; fail closed |
| 4 | Install-id mismatch | `app_key_install_mismatch`; fail closed |
| 5 | DPAPI decryption failure | `app_key_unavailable`; fail closed |
| 6 | Config-cache compatibility | With no cache: success; with stale cache: safe mismatch failure; provider override proven by mock |
| 7 | Process launch failure | No half-started Laravel; existing partial-start semantics preserved |
| 8 | Restart and key consistency | Same protected record yields same key across mock restarts |
| 9 | Secret-free diagnostics | No key/fragment/base64 in logs, IPC or test output |
| 10 | No plaintext persistence | No `.env`, no config.php with key, no temp file; only `app_key.v1.bin` envelope |

Tests use mocks for DPAPI provider, retrieval channel, config repository and launcher. No service starts.

---

## 6. Migration and rollback

- Migration: add new secret kind + provisioning command + provider; provision the isolated key; verify preflight; then allow Laravel start. No change to existing Worker/DB credentials.
- Rollback: remove provider/preflight item from source (normal Git revert) or simply leave APP_KEY unprovisioned so Laravel start is blocked; restore any prior DPAPI revision if rotation occurred.
- XAMPP/development `.env` files are never read, copied or modified.

---

## 7. Unresolved owner decisions

1. Approve the new `SecretKind::AppKey`, envelope format and `provision-app-key` command.
2. Approve Option C’s local retrieval channel and its authentication/authorization model (current-user pipe; caller identity binding; no bearer-token delivery to PHP).
3. Decide whether to extend APPLYRM2 with a new allowlisted command or use a separate local channel.
4. Approve config-cache policy: fail closed if `bootstrap/cache/config.php` exists, or add an approved controlled cache-generation step.
5. Approve rotation policy and protected previous-key delivery.
6. If Option C is considered too large, explicitly approve amending D-02 to permit env injection (Option A) before any implementation.

---

## 8. Safety verification

Read-only only: no source, config, secret, `.env`, DPAPI record, database, registry, Git state or process was changed. No APP_KEY was generated. No service was launched. No queue job was inspected.

**Stop point:** design report created. Await explicit owner approval before any implementation.
