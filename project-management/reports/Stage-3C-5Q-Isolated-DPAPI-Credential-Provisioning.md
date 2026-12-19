# Stage 3C-5Q — Isolated DPAPI Credential Provisioning

**Status: PROVISIONED AND VERIFIED — no service launched, no database touched**
**Date:** 2026-11-20
**Target:** `C:\ApplyMate-Integration-Test`
**State dir:** `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state`

No plaintext secret, token, password, reversible encoding, or secret fragment appears in this report.

---

## 1. Credential categories provisioned

| Category | Required for | Storage / status |
|---|---|---|
| Helper control token + install id | APPLYRM2 IPC authentication and DPAPI record binding | `runtime-state\control.token`, `runtime-state\install.id` — created by existing `provision` command; private-file DACL protection (this is the existing design, not DPAPI) |
| Worker authentication token | Worker `/health/ready` and `/control/*` auth | `runtime-state\secrets\worker_token.v1.bin` — DPAPI CurrentUser, verified `Valid` |
| Laravel runtime-control credential | Laravel `/api/v1/runtime/*` control API; SHA-256 digest passed to PHP child | `runtime-state\secrets\runtime_control.v1.bin` — DPAPI CurrentUser, load verified |
| MariaDB probe password | Isolated DB health probe (USAGE-only account planned) | `runtime-state\secrets\db_probe.v1.bin` — DPAPI CurrentUser, load verified |
| MariaDB shutdown password | Dedicated `SHUTDOWN`-only account (planned) | `runtime-state\secrets\db_shutdown.v1.bin` — DPAPI CurrentUser, load verified |
| MariaDB identity record | Isolation binding (install root, user-data root, config path, port, expected server identity) | `runtime-state\mariadb-identity.json` — non-secret metadata, path-adjusted to isolated root |

**Not provisioned:** Laravel `APP_KEY` / `.env` (see §5), database accounts, privileges, database data directory.

---

## 2. Helper commands used

All commands were one-shot provisioning commands from the helper built in 3C-5P. No `serve` command was run.

```text
ApplyMate.RuntimeManager.exe provision --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state
ApplyMate.RuntimeManager.exe provision-worker-token --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state
ApplyMate.RuntimeManager.exe provision-runtime-control --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state
ApplyMate.RuntimeManager.exe provision-db-probe --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state --username applymate_probe --database applymate --server-identity 10.11.20-MariaDB   [password supplied via stdin, REDACTED]
ApplyMate.RuntimeManager.exe provision-db-shutdown --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state --username applymate_shutdown --server-identity 10.11.20-MariaDB --install-root C:\ApplyMate-Integration-Test\install   [password supplied via stdin, REDACTED]
ApplyMate.RuntimeManager.exe provision-status --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state
```

Passwords were generated as 64-char random hex in PowerShell memory, piped directly to the helper’s echo-suppressed stdin seam, and never appeared in argv, environment variables, temp files or output. No `provision-db-shutdown-account` command was run (it connects to a database).

### Identity metadata correction

The shutdown provisioning command used `--install-root` but no process-scoped `APPDATA` override, so the generated identity record captured the machine `%APPDATA%\ApplyMate` user-data root. The non-secret `mariadb-identity.json` was corrected in place inside the isolated state dir to:

- `user_data_root = C:\ApplyMate-Integration-Test\appdata\ApplyMate`
- `config_path = C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb\my.ini`

No DPAPI record, secret format or validation rule was changed by this correction.

---

## 3. DPAPI protection and verification

- Protection: existing `protected_secret.rs` envelope (`APPLYRM-SECRET`, `kind`, `alg=dpapi-currentuser`, install id, revision) and Windows DPAPI `CurrentUser` scope.
- Records contain `install_id=012…` matching the isolated `install.id`; revision 1; algorithm `dpapi-currentuser`.
- Verification without displaying values:
  - helper `provision-status` → `worker_token=present db_probe=present runtime_control=present db_shutdown=present` (this loads/decrypts each record).
  - An isolated verification utility linked against the canonical crate and called `ProtectedWorkerSecrets::worker_token_status()` directly: `worker_token_status=Valid`.
  - Same verifier reported `db_probe_load_ok=true`, `db_shutdown_load_ok=true`, `runtime_control_load_ok=true`.
  - Additional in-memory DPAPI unwrap + format checks returned `OK` for all four records; no plaintext was output.
- Identity record verified: schema 1, install root and user-data root inside isolated root, port 3307, expected server identity `10.11.20-MariaDB`.

Protected files (names only):

```text
runtime-state\secrets\worker_token.v1.bin      458 bytes
runtime-state\secrets\runtime_control.v1.bin   461 bytes
runtime-state\secrets\db_probe.v1.bin          486 bytes
runtime-state\secrets\db_shutdown.v1.bin       489 bytes
```

---

## 4. Laravel APP_KEY delivery status

**Gap:** no DPAPI-backed `APP_KEY` delivery mechanism exists in the Runtime Manager or Laravel integration. `config/app.php` reads `env('APP_KEY')`; `.env.example` has only an empty `APP_KEY=` placeholder. No real `.env` was created and no APP_KEY was generated.

Per the stage instruction, this gap is reported rather than filled with a new secret-delivery design. Owner approval/architecture work is required before a controlled integration test that needs Laravel encryption/sessions can proceed.

---

## 5. Safety verification

| Check | Result |
|---|---|
| Required protected credential records exist in isolated state dir | Yes (4 records) |
| DPAPI decryption/validation succeeds | Yes (CLI status + direct verifier) |
| Worker token status returns `Valid` | Yes, via existing `worker_token_status()` API |
| Database secret status valid where supported | Load OK for both probe and shutdown records; **no account/grant exists yet** |
| Installation identity and path validation | Yes, after non-secret identity metadata correction |
| No plaintext secret files created | Yes; 0 `.env` files, 0 plaintext credential files |
| No credentials outside isolated environment | Yes; all writes under isolated root |
| No database/service/queue operation | Yes; no SQL, no mysqld, no serve, no queue command |
| Existing processes unmodified | Yes; no helper/service process remains |
| Canonical source unchanged | Yes; source aggregate `1f6959fe702d8c1555550aa8cfb7eb6ce5f4792b37a47e0f46aa2d1ba7297409` before/after |
| Six pending Laravel queue jobs | Untouched; no database connection made |

---

## 6. Git status

| | Before stage | After stage |
|---|---|---|
| Staged | 0 | 0 |
| Tracked modified | 16 | 16 |
| Untracked | 39,067 | 39,068 (+1 = this report) |

No staging, commit, push, reset, stash or discard. The verification utility and all artifacts are inside the isolated root outside Git.

---

## 7. Missing prerequisites / remaining owner approvals

1. **APP_KEY delivery** — no approved DPAPI-backed mechanism; owner decision needed.
2. **MariaDB data directory** — not initialized; no accounts or privileges created.
3. **Database accounts** — probe (USAGE-only) and shutdown (`SHUTDOWN` only) still need isolated-instance provisioning under separate approval.
4. **Python wheels** — downloaded but not installed into the embeddable runtime.
5. **Laravel environment** — no real `.env` generated; requires separate authorization and APP_KEY path decision.
6. **Integration tests** — not started.

**Stop point:** credential material exists and is verified; no service, database, account or queue operation was performed. Await explicit owner approval for the next stage.
