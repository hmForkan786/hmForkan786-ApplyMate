# Stage 3C-5X-P4-R1 — Provision Missing Runtime Credentials

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R1
**Type:** Credential provisioning (owner-authorized)
**Verdict:** **PASS — all three missing credentials provisioned successfully**

---

## 1. Helper hash verification

| Check | Result |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` |
| Expected | `8bbc3834b2dd90cbe50bb5ad43afd413c2daebc493c2d9a9baa3892fc6bec46c` |
| Match | **Yes** |

---

## 2. Exact commands used (secret values omitted)

All commands targeted only `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`.

```
ApplyMate.RuntimeManager.exe provision-worker-token --state-dir <v2-state>
ApplyMate.RuntimeManager.exe provision-runtime-control --state-dir <v2-state>
ApplyMate.RuntimeManager.exe provision-app-key --state-dir <v2-state>
```

No interactive input was required. No secret value, password, or APP_KEY was passed via argv, environment, file, or log. All three commands generate cryptographically secure values internally and store them via DPAPI CurrentUser, bound to the existing install ID.

---

## 3. Credential status before and after

### Before

```
provision-status worker_token=missing db_probe=present runtime_control=missing db_shutdown=present app_key=missing previous_app_key=missing app_key_rotation=missing
```

### After

```
provision-status worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```

| Credential | Before | After | Exit code |
|---|---|---|---|
| worker_token | missing | present | 0 |
| runtime_control | missing | present | 0 |
| app_key | missing | present | 0 |
| db_probe | present | present (unchanged) | — |
| db_shutdown | present | present (unchanged) | — |
| app_db | present | present (unchanged) | — |
| db_admin | present | present (unchanged) | — |

### APP_KEY rotation state
- `previous_app_key=missing` (no prior key to rotate from — clean initial provision)
- `app_key_rotation=stable` (no interrupted rotation)

---

## 4. DPAPI and install-binding verification

- **Protected secret files:** 7 (was 4). New files: `worker_token.v1.bin`, `runtime_control.v1.bin`, `app_key.v1.bin`. All stored in `secrets/` under the state directory.
- **Install ID:** `install_id=a304d6e20cea167d` — unchanged. All new credentials are bound to this install ID.
- **Identity metadata:** Unchanged (port 3308, config path, user-data root, install root all identical to prior state).
- **DPAPI protection:** All credentials use the existing `RuntimeSecrets::for_state_dir` DPAPI CurrentUser store with install-ID binding. No plaintext files created. No `.env` created or modified. No Laravel config cache generated.
- **Existing credentials preserved:** `app_db.v1.bin`, `db_admin.v1.bin`, `db_probe.v1.bin`, `db_shutdown.v1.bin` remain untouched (4 original files unchanged).

---

## 5. Blocked provisioning operations

None. All three provisioning commands succeeded on the first attempt.

---

## 6. Confirmation that all existing processes and databases remain untouched

| Item | Status |
|---|---|
| P3 MariaDB PID 16532 (port 3308) | Untouched, still running |
| P2 MariaDB PID 13428 (port 3307) | Untouched, still running |
| XAMPP MariaDB (port 3306) | Untouched |
| Wondershare PID 13028 (port 8090) | Untouched |
| `applymate` database | Untouched (no SQL executed) |
| MariaDB accounts and grants | Untouched |
| Git state | Unchanged (staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`) |
| `Cargo.lock` | Unchanged (`b429d824…e47935`) |
| Canonical project files | Unchanged |
| `.env` | Not created or modified |
| Laravel config cache | Not generated |

---

## 7. Remaining prerequisite for live Start → Stop test

The three credentials are now provisioned. The remaining blocker from P4 is the **already-running P3 MariaDB (PID 16532, port 3308)**, which was not started by the current Runtime Manager instance. Owner approval is required to shut it down before a clean Start cycle can be attempted.

**Do not proceed to the live Start → Stop test automatically. Stopping for owner review.**