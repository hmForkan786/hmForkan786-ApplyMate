# Stage 3C-5S — APP_KEY Delivery Owner Decision Sheet

**Status: DECISION PREPARATION ONLY — no selection made**
**Date:** 2026-11-20
**Source:** `project-management/reports/Stage-3C-5R-Laravel-APP-KEY-Delivery-Design.md`
**Exact source section:** `## 7. Unresolved owner decisions` (six numbered items)

This sheet extracts the six decisions **verbatim**, preserves their meaning, and adds only evidence-based consequence analysis from the Stage 3C-5R report. Labels:

- **[REPORT FACT]** — stated directly in Stage 3C-5R.
- **[INTERPRETATION]** — explanatory consequence derived from report text; not a new option or decision.
- **[MISSING INFO]** — detail the report does not provide; owner must define before implementation.

No option is selected. No source, configuration, credential, `.env`, DPAPI record, service or Git state was changed.

---

## Decision 1

**Original wording (§7 item 1, verbatim):**
> Approve the new `SecretKind::AppKey`, envelope format and `provision-app-key` command.

### Available options exactly as documented
- Add `SecretKind::AppKey` with file `app_key.v1.bin`.
- Envelope/format validation: `base64:<43-char base64 of 32 bytes>` **(or approved equivalent)**.
- Add `RuntimeSecrets::load_app_key()` / `create_app_key()` using the existing DPAPI store and install-id binding.
- Add one-shot provisioning command `provision-app-key --state-dir <dir>` that generates the key from OS CSPRNG and stores only the DPAPI envelope; no plaintext output.
- [MISSING INFO] The report does not define what qualifies as an “approved equivalent” envelope/key format.

### Technical consequences — [REPORT FACT]
- Runtime Manager currently has four DPAPI secret kinds and no APP_KEY kind.
- The new kind would join the existing protected-secret architecture (install-id bound envelope, no plaintext echo).
- The provisioning command would be one-shot; generated secrets are not printed.
- A Required preflight item `laravel.app_key` (`depends_on ["laravel"]`) is part of the proposed design.
- Laravel Start must fail closed before process launch when the APP_KEY record is missing, invalid, mismatched or undecryptable.

### Security implications — [REPORT FACT]
- Key remains DPAPI-protected at rest.
- No plaintext file, argv secret or log output.
- Plaintext persistence avoided.
- [INTERPRETATION] Approving the secret kind alone does not define delivery to Laravel; that is Decisions 2/3/6.

### Compatibility with approved decisions
- [REPORT FACT] Compatible with the existing DPAPI secret architecture and D-02’s “no secrets in argv/env” constraint.
- [REPORT FACT] It is part of the recommended Option C design.

### Report recommendation
- [REPORT FACT] Included in the proposed Option C design (§4.1 items 1–4).

### Separate owner approval consequence
- [REPORT FACT] This decision itself requires approval.
- [MISSING INFO] “Approved equivalent” format and final envelope validation rules must be specified if the default format is not accepted.

---

## Decision 2

**Original wording (§7 item 2, verbatim):**
> Approve Option C’s local retrieval channel and its authentication/authorization model (current-user pipe; caller identity binding; no bearer-token delivery to PHP).

### Available options exactly as documented
- Option C’s local retrieval channel with:
  - “a dedicated current-user named pipe using the existing `CurrentUserDacl`”;
  - “caller identity/SID validation”;
  - “where possible, verify the caller is the helper-launched PHP process”;
  - “Avoid bearer-token delivery to PHP.”
- [MISSING INFO] Exact SID/process-identity validation mechanics and the fallback when caller-process verification is not possible are not specified.

### Technical consequences — [REPORT FACT]
- A provider registered early can set `config(['app.key' => $key])` before the encrypter is resolved; Laravel 12 supports this, but it must be verified with tests.
- Provider override can win over a cached config value at runtime, but a stale cached key must be treated as a conflict/fail-closed state.
- Helper decrypts per request; stable key across restarts.
- Provider throws on missing/invalid/unauthorized retrieval → Laravel boot fails closed.
- Testability: medium-high with injected provider/channel mocks; no service start.

### Security implications — [REPORT FACT]
- No plaintext env or file; key exists only in helper memory, transport memory and PHP memory.
- Report calls this the **strongest option**.
- Circular authentication risk is explicitly documented: PHP needs credentials to call the helper, and delivering those credentials recreates the secret-delivery problem.
- Windows pipe client-SID validation plus process-identity checks “would need design/approval.”

### Compatibility with approved decisions
- [REPORT FACT] Does not weaken D-02; adds a narrowly scoped, authenticated local retrieval path that must be separately approved.
- [REPORT FACT] Requires a new local retrieval channel.

### Report recommendation
- [REPORT FACT] Option C is the recommended target design (§3).

### Separate owner approval consequence
- [REPORT FACT] New local retrieval channel and its auth model require explicit approval.
- [MISSING INFO] If rejected, Decision 6 (D-02 amendment for Option A) must be resolved before implementation.

---

## Decision 3

**Original wording (§7 item 3, verbatim):**
> Decide whether to extend APPLYRM2 with a new allowlisted command or use a separate local channel.

### Available options exactly as documented
- Extend APPLYRM2 “in an explicitly compatible way (new allowlisted command under the same version)” **if** the owner approves.
- Otherwise, “use a separate narrowly scoped local channel with its own approval.”

### Technical consequences — [REPORT FACT]
- APPLYRM2 already has an allowlist and versioned framing; a new command under the same version is described as a compatible extension.
- A separate local channel is the alternative if the APPLYRM2 extension is not approved.
- Option C’s conflict note states a compatible APPLYRM2 command extension is “likely” and that a new owner decision is required.

### Security implications — [REPORT FACT]
- APPLYRM2 extension would reuse existing authenticated/session/replay/framing protections.
- Separate channel needs its own approval and current-user binding.
- [INTERPRETATION] Either choice still depends on Decision 2’s authentication/authorization model.

### Compatibility with approved decisions
- [REPORT FACT] APPLYRM2 option preserves protocol version and security protections.
- [REPORT FACT] Separate channel avoids changing APPLYRM2 but still requires approval.
- [REPORT FACT] Neither option reintroduces secrets into env/argv.

### Report recommendation
- [REPORT FACT] No explicit preference between the two transport choices. The report says APPLYRM2 extension is conditional on owner approval, otherwise use a separate channel.

### Separate owner approval consequence
- [REPORT FACT] Both paths require approval; APPLYRM2 under its own approval, separate channel “with its own approval.”
- [MISSING INFO] New command name, request/response schema and pipe endpoint details are not specified.

---

## Decision 4

**Original wording (§7 item 4, verbatim):**
> Approve config-cache policy: fail closed if `bootstrap/cache/config.php` exists, or add an approved controlled cache-generation step.

### Available options exactly as documented
- Fail closed if `bootstrap/cache/config.php` exists.
- Add an approved controlled cache-generation step.

### Technical consequences — [REPORT FACT]
- Laravel reads `APP_KEY` via `env('APP_KEY')`; config caching bypasses `env()`.
- Isolated and backend payloads currently have no `config.php` (only `packages.php` and `services.php`).
- Option A is incompatible with an existing config cache; regenerating cache would require running Artisan, outside the approved lifecycle.
- Option C provider override can win over a cached value, but a stale cached key must be treated as conflict/fail-closed.
- If config cache is ever enabled, it must be invalidated by an approved maintenance step; the provider must detect mismatch and fail closed.

### Security implications — [REPORT FACT]
- A config cache would persist the key in plaintext PHP.
- Plaintext persistence is avoided under the fail-closed option.
- [INTERPRETATION] A controlled cache-generation step would create a plaintext artifact and therefore needs stronger lifecycle/ACL controls.

### Compatibility with approved decisions
- [REPORT FACT] Fail-closed is consistent with D-02 and no-plaintext constraints.
- [REPORT FACT] Controlled cache generation is not part of the current approved lifecycle.

### Report recommendation
- [REPORT FACT] The report leans toward fail-closed behavior for stale cache, but does not choose between “fail if any `config.php` exists” and “add a controlled cache-generation step.”

### Separate owner approval consequence
- [REPORT FACT] A controlled cache-generation step requires owner approval.
- [MISSING INFO] Who generates the cache, when, with what command, and how the plaintext artifact is protected are not specified.

---

## Decision 5

**Original wording (§7 item 5, verbatim):**
> Approve rotation policy and protected previous-key delivery.

### Available options exactly as documented
- Generate a new DPAPI record revision; Laravel retrieves the new key on next restart.
- For encrypted-data continuity, expose previous keys through the same protected channel and map them into `app.previous_keys`.
- Rollback: restore previous DPAPI record revision (outside source), restart Laravel; no source edit required.
- [MISSING INFO] The report does not define rotation cadence, number/retention limit for previous keys, who authorizes a rotation event, or the exact authorization rules for retrieving previous keys.

### Technical consequences — [REPORT FACT]
- `APP_PREVIOUS_KEYS` is supported by Laravel configuration (`config/app.php:90-108`).
- Rotation is through protected storage and the same retrieval channel proposed in Decisions 2/3.
- Rollback is a DPAPI-record revision restore, not a source change.

### Security implications — [REPORT FACT]
- Previous keys are secrets; exposing them increases the protected-channel surface.
- No plaintext file/argv/log output is proposed.
- [INTERPRETATION] A longer previous-key history increases exposure if the retrieval channel is compromised.

### Compatibility with approved decisions
- [REPORT FACT] Compatible with D-02 if the same protected channel from Decision 2 is used.
- [REPORT FACT] Incompatible with plaintext `.env`/config-cache rotation approaches.

### Report recommendation
- [REPORT FACT] The report proposes this design but explicitly says “rotation policy requires owner approval.” It does not recommend a specific policy.

### Separate owner approval consequence
- [REPORT FACT] Rotation policy and protected previous-key delivery require approval.
- [MISSING INFO] Policy details listed above must be supplied before implementation.

---

## Decision 6

**Original wording (§7 item 6, verbatim):**
> If Option C is considered too large, explicitly approve amending D-02 to permit env injection (Option A) before any implementation.

### Available options exactly as documented
- Proceed with Option C (the recommended target design).
- If Option C is considered too large, amend D-02 to permit environment injection (Option A) before any implementation.

### Technical consequences — [REPORT FACT]
- Option A injects `APP_KEY` into the Laravel child environment from the DPAPI-protected store at process creation.
- Laravel 12 supports it if no config cache exists.
- Config caching is incompatible with an existing cache; helper must fail closed if one appears.
- Regenerating cache would require running Artisan, outside the approved lifecycle.
- Each start decrypts fresh; same persisted record gives stable key.
- Missing/invalid/decrypt failure must block Laravel Start before launch; no fallback.
- Testability is high with mocked secret provider and spec builder; no service start.

### Security implications — [REPORT FACT]
- No secret in argv; no plaintext file.
- Process environment is readable by other same-user processes with sufficient handle rights; weaker than DPAPI at rest.
- Directly conflicts with approved D-02 “no secrets in argv/env.”
- Plaintext persistence is avoided.

### Compatibility with approved decisions
- [REPORT FACT] Option A **requires amending D-02**.
- [REPORT FACT] Option C does not weaken D-02.
- [REPORT FACT] System requirements prohibit secrets in diagnostics, environment dumps and command output.

### Report recommendation
- [REPORT FACT] Option C is recommended as the target design; Option A is documented as the smaller but contract-conflicting fallback.
- [REPORT FACT] The recommendation is not an approval.

### Separate owner approval consequence
- [REPORT FACT] Amending D-02 requires explicit owner approval before any implementation.
- [MISSING INFO] The report does not provide the exact amended D-02 wording or scope.

---

## Compact owner response table

All selections intentionally blank.

| Decision ID | Original wording (short) | Selected option | Owner approval status | Notes |
|---|---|---|---|---|
| Decision 1 | Approve `SecretKind::AppKey`, envelope format, `provision-app-key` |  |  |  |
| Decision 2 | Approve Option C local retrieval channel and auth model |  |  |  |
| Decision 3 | Extend APPLYRM2 or use separate local channel |  |  |  |
| Decision 4 | Config-cache policy: fail closed or controlled generation step |  |  |  |
| Decision 5 | Rotation policy and protected previous-key delivery |  |  |  |
| Decision 6 | If Option C too large, amend D-02 for Option A |  |  |  |

**End of decision sheet. Await owner selections. No implementation performed.**
