# Stage 3C-5X-P2-R4 — Secure Admin Credential Replacement

**Date:** 2026-11-21
**Decision:** **FAIL — SAFE REPLACEMENT UNSUPPORTED; NO CREDENTIAL CHANGED**

The existing `provision-db-admin` command explicitly refuses to overwrite an existing `DbAdmin` record. Per the stage instruction, I did not overwrite the record, invent a workaround, authenticate to MariaDB, or request a new password in chat. The compromised credential remains in the protected store and must be treated as unsafe for use.

---

## 1. Process identity verification

| Check | Value | Result |
|---|---|---|
| PID / process | 13428 / mysqld | Match |
| Executable | `C:\ApplyMate-Integration-Test\install\runtime\mariadb\bin\mysqld.exe` | Match |
| Start time | 2026-11-21 10:25:04 | Match |
| Command line | `--defaults-file=C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini` only | Match |
| Port | `127.0.0.1:3307` owned by PID 13428 | Match |
| Install ID | SHA-256 `baef91cde1be0e93137e04d760765317cabfd668b925c7316c6465c73ce8c4e4` | Unchanged |
| Helper | SHA-256 `855bb216dea15ee883a92a85cf771263959b627b19051561e7acbbc1f8f3ea9b` | Unchanged |
| `my.ini` | SHA-256 `c4073c88f8ef1700dedbfe16449c2203bb247e7d07521751d1378378835aa3c5` | Unchanged |
| Wondershare PID 13028 / port 8090 | Untouched | Match |
| Port 3306 | A listener exists (XAMPP) but was not contacted | Match |
| `provision-status` | `worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable` (exit 0) | APP_KEY present and stable; all other records valid |

---

## 2. Implementation gap — exact finding

`runtime-manager/src/provisioning.rs`, `provision_db_admin()`:

```rust
match secrets.load_db_admin_password(&install_id) {
    Ok(None) => {}
    Ok(Some(_)) => return Err(ProvisionError::AlreadyProvisioned),
    Err(SecretStoreError::InstallIdMismatch) => return Err(ProvisionError::StateUnavailable),
    Err(_) => return Err(ProvisionError::StateUnavailable),
}
...
secrets.create_db_admin_password(&install_id, 1, &password)
```

- The command **refuses** any replacement while `db_admin.v1.bin` exists; it always writes revision 1 via `create`.
- The lower-level store **does** provide `ProtectedSecretStore::replace(kind, expected_install_id, revision, plaintext)`, which validates existence, install-id binding, envelope, kind, DPAPI unprotect and safe path before an atomic replacement.
- A sibling pattern already exists: `provision_db_shutdown_generated()` reads the existing record, selects revision 1 or 2, then uses `create` or `replace_db_shutdown_password`.

Therefore: **replacement is technically supported by the store but not exposed by the `provision-db-admin` command.**

On-disk state (no content disclosed): `db_admin.v1.bin`, 422 bytes, modified 11:42:26, SHA-256 `b44fcd38170b252eed1be0f6d684f64aa172fd6144687334b638b69185f32521`. It was not read, changed or deleted.

---

## 3. Minimal correction proposed (NOT IMPLEMENTED)

Add a narrowly scoped replacement command following the already-approved shutdown-password pattern — no new architecture, no new secret kind, no change to envelope/DPAPI/install validation:

1. Add `RuntimeSecrets::replace_db_admin_password(install_id, revision, password)` delegating to `ProtectedSecretStore::replace(SecretKind::DbAdmin, …)`.
2. Add `provisioning::replace_db_admin<I: SecretInput>(state_dir, input)` that:
   - loads the existing `DbAdmin` record and requires exactly one valid record (fail closed on missing/mismatch/corrupt);
   - reads the new value only through the existing echo-suppressed `ConsoleSecretInput` seam;
   - computes `revision = current_revision + 1` (bounded, checked);
   - calls `replace_db_admin_password`, which re-validates install id/kind/envelope/DPAPI and atomically replaces the file;
   - drops the plaintext, prints only the fixed `format_status` output.
3. Register `replace-db-admin --state-dir <dir>` in `ProvisionCommand`, `PROVISION_COMMANDS`, and `main.rs` dispatch/help.
4. Focused tests: refuses when no record exists; refuses on install-id mismatch/corrupt record; increments revision; preserves all other record kinds; debug/output redaction; secret never in argv/env.

This requires an owner-approved source change in a later stage. It was not performed here.

---

## 4. Credential replacement result — NOT PERFORMED

- No new password was requested in ChatGPT.
- No local hidden-prompt command was run for a replacement value.
- `db_admin.v1.bin` was not overwritten or deleted.
- No DPAPI write of any kind occurred.

The previously entered password is treated as compromised solely by declaration; this stage did not verify, change or use it.

---

## 5. DPAPI verification (read-only)

`provision-status` exit 0 confirms all six existing records still load and decrypt: `worker_token`, `db_probe`, `runtime_control`, `db_shutdown`, `app_key`, `app_db`. The `DbAdmin` record's file integrity hash was recorded in §2 without reading its contents.

---

## 6. MariaDB and other state

- PID 13428 still running; port 3307 still bound by it.
- No MariaDB authentication, SQL, account or privilege change.
- No Laravel, PHP server or Worker started; no Runtime Manager Start lifecycle.
- No XAMPP/port 3306 access; no queue-job access.
- No `.env`, config cache, config, source or Git change. Git: staged 0, tracked modified 18, untracked 39,092 (+1 report); HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
- No file deleted. No plaintext credential file created in this stage. No secret displayed.

---

## 7. Decision

**FAIL.**

Safe replacement is unsupported by the current `provision-db-admin` command. The compromised credential was left in place, no new password was collected, and no authentication or shutdown was attempted. MariaDB remains running and unchanged.

**Stop point:** owner approval required for the minimal replacement command described in §3; a new password must then be entered locally through the echo-suppressed prompt, never in chat.
