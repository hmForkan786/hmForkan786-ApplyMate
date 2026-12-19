# Stage 3C-5U — Final APP_KEY Owner Decision Sheet

**Status: DECISION PREPARATION ONLY — no selection made**
**Date:** 2026-11-20
**Source:** `project-management/reports/Stage-3C-5T-APP-KEY-Delivery-Implementation-Specification.md` (read in full)
**Exact source section:** `## 11. Unresolved owner decisions`

Labels used below:

- **[REPORT FACT]** — directly stated in the Stage 3C-5T specification.
- **[INTERPRETATION]** — consequence derived from specification text; not a new option.
- **[MISSING INFO]** — not stated in the specification; owner must define before implementation.

No source, configuration, credential, DPAPI record, `.env`, service, database, queue or Git state was changed.

---

## Decision 7 — Local-mode APPLYRM2 Authentication

### Exact report wording — [REPORT FACT]
> **Local-mode APPLYRM2 auth** (circular authentication): approve connection-challenge mode with zero-token marker and SID + process identity authorization, or specify an alternative that delivers no bearer secret to PHP.

### Exact alternatives documented
1. **Connection-challenge mode with zero-token marker and SID/process authorization.** [REPORT FACT]
2. **Any alternative no-bearer-secret authentication method specified by the owner.** [REPORT FACT — §11 wording] **[MISSING INFO]** The report does **not** document any concrete second method; it only allows the owner to specify one. No details exist to clarify beyond “delivers no bearer secret to PHP.”

### How the documented connection challenge works — [REPORT FACT]
- A dedicated current-user pipe is created with the existing `CurrentUserDacl`: `Local\\ApplyMate.RuntimeManager.AppKey.<install_id>`.
- On connect, the helper obtains the caller PID with `GetNamedPipeClientProcessId`.
- The helper issues a **single-use 32-hex challenge** for that pipe connection, supplied as `S:`.
- The PHP client sends an APPLYRM2 request using existing fields only:
  - `T:` all-zero 64-hex marker (not a bearer token),
  - `S:` connection challenge,
  - `C:app_key`,
  - `N:` 32-hex random nonce,
  - `O:` key slot,
  - `L:0`.
- Local-mode auth verifies `T` marker + connection challenge; the normal `auth::verify` token check continues unchanged for all other commands/endpoints.
- The normal current-session check is **replaced for this pipe only** by the connection-challenge check.
- Existing replay cache `check_and_insert(nonce, monotonic_now_ms())` runs after authorization.
- Challenge is single-use per connection even with a fresh nonce.

### Zero-token marker interpretation — [REPORT FACT]
- `T:000…0` is **not a bearer token**.
- It is accepted **only** on the dedicated app-key pipe in local mode **after D2 caller authorization**.
- The specification explicitly says: “Do not substitute a token in env/argv/file.”

### SID validation — [REPORT FACT]
- Mandatory on every connection.
- Open caller process with `PROCESS_QUERY_LIMITED_INFORMATION`; `OpenProcessToken(TOKEN_QUERY)`; `GetTokenInformation(TokenUser)`; compare SID bytes with `win::current_user_sid()` using constant-length/constant-time-style byte compare.
- Mismatch ⇒ `CALLER_UNAUTHORIZED` and close connection.

### PHP process identity verification — [REPORT FACT]
- Attempt `inspect_process(client_pid)` and compare with the registered `ProcessIdentity` for `ServiceRole::Laravel`.
- Exact match: PID, canonical executable path, start FILETIME, command hash and loopback listener owner ⇒ authorized.
- Confirmed mismatch (live inspection succeeded, any field differs) ⇒ `CALLER_IDENTITY_MISMATCH`; fail closed.
- Unavailable (inspection `AccessDenied`/`InspectionFailed`, or no registered Laravel identity) ⇒ approved SID-only fallback **only if SID validation passed**.
- `NotFound` (process gone) ⇒ fail closed; not SID fallback.
- Logs contain only safe codes (`caller_identity_unavailable` or mismatch code), never PID/path/hash.

### Replay protection and nonce requirements — [REPORT FACT]
- Nonce is required, 32 hex characters, validated by existing `parse_request`.
- Same bounded 5-minute replay cache; reuse ⇒ `REPLAY_DETECTED`; full cache ⇒ `REPLAY_CACHE_FULL`.
- Challenge single-use per connection; a new nonce cannot reuse a consumed challenge.

### Preservation of existing APPLYRM2 protections — [REPORT FACT]
- Framing unchanged: `MAX_MESSAGE_BYTES = 4096`, `MIN_MESSAGE_BYTES = 12`, 4-byte little-endian prefix.
- One new allowlisted command under the same protocol version.
- Existing strict parser, nonce validation, replay cache and frame bounds remain.
- `auth::verify` continues unchanged for all other commands/endpoints.
- Existing current-session check is replaced **only** for this dedicated pipe by the connection challenge.

### Circular-authentication risk and failure behavior — [REPORT FACT / INTERPRETATION]
- **[REPORT FACT]** D2/D3 require APPLYRM2 authorization but forbid bearer-token delivery to PHP; the spec says the report did not state how PHP satisfies `T:`/`S:`, and owner confirmation is required.
- **[REPORT FACT]** Failure codes: `CALLER_UNAUTHORIZED`, `CALLER_IDENTITY_MISMATCH`, `CHALLENGE_INVALID`, `REPLAY_DETECTED`, `REPLAY_CACHE_FULL`, plus APP_KEY errors.
- **[REPORT FACT]** Fail-closed cases include SID mismatch, confirmed identity mismatch, process gone, challenge mismatch, replay, cache full, missing/invalid APP_KEY, config cache present and install-id mismatch.
- **[INTERPRETATION]** The residual risk is a same-user process that passes SID validation but is not the intended PHP process. Process identity verification is the primary mitigation; the approved SID-only fallback is weaker and should be used only when identity verification is genuinely unavailable.
- **[MISSING INFO]** No concrete alternative to the connection-challenge mode is documented. If the owner chooses alternative 2, the authentication method, message schema and security proof must be supplied.

### Recommendation (not a selection)
Recommend **alternative 1 — connection-challenge mode** **[INTERPRETATION based on report facts]**: it is the only concrete method documented, preserves APPLYRM2 framing/nonce/replay, introduces no bearer secret to PHP, and keeps existing endpoints unchanged. It still requires explicit owner confirmation under §11.

### Consequence requiring separate owner approval
- [REPORT FACT] Owner must explicitly confirm that connection-challenge local mode is acceptable under “extend APPLYRM2.”
- [REPORT FACT] If rejected, the owner must specify a concrete no-bearer-secret alternative; none exists in the report.

---

## Decision 8 — Previous-key Storage Representation

### Exact report wording — [REPORT FACT]
> **Previous-key storage representation**: choose (a) second SecretKind/file, or (b) extended `app_key.v1.bin` payload; both change D1/D5 details.

### Exact alternatives documented — [REPORT FACT]
- **(a)** add a second approved secret kind/file `app_key_previous.v1.bin` (same envelope/auth);
- **(b)** extend `app_key.v1.bin` payload to contain current + optional previous key (changes D1 envelope).

The specification does not choose. Both require explicit owner approval.

### DPAPI envelope compatibility — [REPORT FACT / INTERPRETATION]
- **[REPORT FACT]** Existing envelope v1: `v`, `kind`, `alg=dpapi-currentuser`, `install_id`, `revision`; payload for APP_KEY is exactly `base64:<43-char unpadded Base64 of 32 bytes>`.
- **[REPORT FACT]** Option (b) explicitly changes the D1 envelope.
- **[REPORT FACT]** Option (a) is described as “same envelope/auth” for the new file.
- **[INTERPRETATION]** Option (a) keeps the current `app_key.v1.bin` payload shape unchanged but adds a new `kind=app_key_previous` record; option (b) changes the payload schema of the already-approved record.
- **[REPORT FACT]** §11 states both change D1/D5 details, so neither is automatically approved by D1.

### Installation identity binding — [REPORT FACT / INTERPRETATION]
- **[REPORT FACT]** Every DPAPI record binds `install_id`; mismatch ⇒ `app_key_install_mismatch`; fail closed.
- **[INTERPRETATION]** Option (a) requires the previous-key record to carry the same install id and be validated by the same rule. Option (b) inherits binding from the single existing envelope.

### Key revision handling — [REPORT FACT / INTERPRETATION]
- **[REPORT FACT]** `ProtectedSecretStore` currently overwrites a record on `replace()` and has no revision history.
- **[REPORT FACT]** D5 requires rollback via previous DPAPI record revision.
- **[INTERPRETATION]** Option (a) could use two records with independent revisions; option (b) would need explicit revision semantics for current and previous fields inside one record. Neither behavior is fully specified.
- **[MISSING INFO]** Exact revision numbering and transition rules for both options are not documented.

### Maximum-one-previous-key enforcement — [REPORT FACT / MISSING INFO]
- **[REPORT FACT]** D5: retain at most one previous key; map at most one into `app.previous_keys`.
- **[REPORT FACT]** Slot `O:1` is the only previous-key slot; absent ⇒ `APP_KEY_PREVIOUS_MISSING`.
- **[MISSING INFO]** The report does not specify how a second previous key would be rejected or handled if introduced by an operator.

### Rotation and rollback — [REPORT FACT]
- Manual rotation only; explicit owner authorization.
- Operator provisions new DPAPI record and chosen previous-key representation.
- Restart Laravel; provider loads current + one previous key.
- Verify encrypted-data compatibility using isolated data only.
- Remove previous key only after explicit owner authorization.
- Rollback: restore previous DPAPI record revision and restart Laravel; no source edit; no automatic rollback.

### Migration compatibility — [REPORT FACT / INTERPRETATION]
- **[REPORT FACT]** Migration: implement code, provision isolated APP_KEY, verify preflight, then allow Laravel start; XAMPP/development `.env` untouched.
- **[INTERPRETATION]** Option (a) requires provisioning two records; option (b) requires a new payload parser and safe handling of existing single-key envelopes.
- **[MISSING INFO]** Migration of an already-provisioned single-key `app_key.v1.bin` to either representation is not specified.

### Corruption and partial-write recovery — [MISSING INFO]
The specification does **not** define:
- atomic-write guarantees for a new `app_key_previous.v1.bin` file (option a);
- detection/recovery for a partially written extended payload (option b);
- behavior when the previous-key record is corrupt but the current key is valid;
- whether a corrupt previous key blocks Laravel boot or is treated as `APP_KEY_PREVIOUS_MISSING`.
These must be defined before implementation; no answer is inferred here.

### Whether D1 envelope decision needs amendment — [REPORT FACT]
- **[REPORT FACT]** Option (b) explicitly changes the D1 envelope.
- **[REPORT FACT]** §11 says **both** options change D1/D5 details and require explicit owner approval.
- **[INTERPRETATION]** Even option (a) needs D1 expanded to authorize a second secret kind/file; neither option is covered by the current D1 wording alone.

### Recommendation (not a selection)
Recommend **option (a) — separate `SecretKind`/file** **[INTERPRETATION based on report facts]**: it leaves the approved single-key `app_key.v1.bin` envelope and payload validation unchanged, mirrors the existing DPAPI record pattern, and keeps current-key boot independent of previous-key corruption. It still requires owner approval because D1 currently authorizes only one APP_KEY secret kind. The owner must also define the missing revision/corruption details above.

### Consequence requiring separate owner approval
- [REPORT FACT] Owner must choose (a) or (b); both change D1/D5 details.
- [MISSING INFO] Revision numbering, corruption handling and migration of existing single-key records must be specified.

---

## Owner response table

Selections intentionally blank.

| Decision ID | Exact decision | Selected option | Owner approval status | Notes |
|---|---|---|---|---|
| Decision 7 — Local-mode APPLYRM2 Authentication | Approve connection-challenge mode with zero-token marker + SID/process authorization, or specify an alternative no-bearer-secret method |  |  |  |
| Decision 8 — Previous-key Storage Representation | Choose separate SecretKind/file or extended `app_key.v1.bin` payload |  |  |  |

**End of decision sheet. Await owner selections. No implementation performed.**
