# Stage 3C-5X-P4-R8-R18 — Isolated Installation & Identity Verification

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R18  
**Type:** Isolated identity-only installation and offline verification  
**Verdict:** **PASS** — the approved R16 artifact was installed into a new dedicated directory, and all required offline identity/resource-separation checks passed. The helper was not executed and no live acceptance was performed.

---

## 1. Pre-install safety gate results

All gates were evaluated read-only before any directory or file was created.

| Gate | Result |
|---|---|
| Source artifact exists | Yes |
| Source SHA-256 recalculated | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Source hash matches approved R16 hash | Yes |
| PE signature / machine / magic | `PE` / `0x8664` / `0x020B` (x64 PE32+) |
| Proposed target `C:\ApplyMate-Integration-Test\R16-Isolated\` | Absent; no existing content to overwrite |
| R11 executable present and hash unchanged | Yes: `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| PID `15988` read-only query | Present: `ApplyMate.RuntimeManager.R11.exe`, path `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe`, created `2026-11-24T14:35:23.7112570+06:00` |
| Process references to proposed target | `0` after excluding the verification shell and its parent |
| Service references to proposed target | `0` |
| Scheduled-task references to proposed target | `0` |
| Accessible startup references to proposed target | `0` |
| Existing ApplyMate pipes (names only) | `ApplyMate.RuntimeManager.a304d6e20cea167d`, `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` |
| Named-pipe connection attempted | No |
| Distinct install ID available | Yes — generated cryptographically; see section 5 |
| Distinct state/config/log/runtime paths available | Yes — new sibling tree under `R16-Isolated` |
| Distinct database resources | Applicable: no database configured in the isolated install, so no endpoint/port collision |
| Git staged entries before install | `0` |

No collision or safety issue was found. Installation proceeded.

---

## 2. Source artifact path and SHA-256

| Property | Value |
|---|---|
| Source path | `C:\Users\Admin\AppData\Local\Temp\opencode\r16-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 before copy | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| SHA-256 after copy | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Original unchanged | Yes |

The source artifact was copied, never moved, modified, or executed.

---

## 3. Installed artifact path and SHA-256

| Property | Value |
|---|---|
| Isolated root | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Installed executable | `C:\ApplyMate-Integration-Test\R16-Isolated\install\ApplyMate.RuntimeManager.R16.exe` |
| SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Matches approved R16 hash | Yes |
| Matches source artifact | Yes |
| Size | `4,023,296` bytes |
| Executed | No |

Only three files were created in the isolated root:

```text
config\isolated-install.json
install\ApplyMate.RuntimeManager.R16.exe
state\install.id
```

No token, credential, DPAPI, backup, R11 state, or runtime payload file was copied.

---

## 4. PE architecture verification

| Check | Source artifact | Installed artifact |
|---|---|---|
| DOS signature | `MZ` | `MZ` |
| PE signature | `PE` | `PE` |
| COFF machine | `0x8664` | `0x8664` |
| Optional header magic | `0x020B` | `0x020B` |
| Architecture conclusion | x64 PE32+ | x64 PE32+ |

The installed binary is byte-identical to the verified R16 x64 Release artifact.

---

## 5. Unique install identity

A fresh 8-byte cryptographic random value was generated and encoded as 16 lowercase hex characters. It was checked against known R11 install IDs before being written.

| Identity | Value | Source |
|---|---|---|
| R16 isolated install ID | `45f25f78443b8524` | `R16-Isolated\state\install.id` |
| R11 active install ID | `a304d6e20cea167d` | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state\install.id`; matches observed R11 pipe names |
| R11 secondary state ID | `9d26cf0f5680e2fa` | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state\install.id` |

Verification:

```text
R16_ID_FORMAT_OK=True
IDS_DISTINCT_FROM_ACTIVE_R11=True
IDS_DISTINCT_FROM_SECONDARY_R11_STATE=True
```

The R16 install ID is distinct from both R11 identity records. It was generated locally for this isolated install and not copied from R11.

---

## 6. Named pipe and mutex isolation evidence

Names are derived from the existing source code, not guessed:

- `state::pipe_name`: `\\.\pipe\ApplyMate.RuntimeManager.{install_id}`
- `server.rs`: App Key pipe `\\.\pipe\ApplyMate.RuntimeManager.AppKey.{install_id}`
- `server.rs:161`: singleton mutex `Local\ApplyMate.RuntimeManager.{install_id}`

| Resource | R16 isolated value | R11 active value | Distinct |
|---|---|---|---|
| Control pipe | `\\.\pipe\ApplyMate.RuntimeManager.45f25f78443b8524` | `\\.\pipe\ApplyMate.RuntimeManager.a304d6e20cea167d` | Yes |
| App Key pipe | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.45f25f78443b8524` | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` | Yes |
| Singleton mutex | `Local\ApplyMate.RuntimeManager.45f25f78443b8524` | `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Yes |

Additional checks:

- Existing ApplyMate pipe names were enumerated by name only.
- No existing pipe name contained the R16 isolated install ID: `NEW_PIPE_COLLISION_COUNT=0`.
- No connection was made to any named pipe.
- No R16 helper was launched, so no new pipe or mutex object was created.

The mutex name is source-derived and distinct by virtue of the distinct install ID. Live kernel mutex object enumeration was not attempted because safe read-only enumeration was not available without touching process handles.

---

## 7. State/configuration/log/runtime path isolation

Created isolated directories:

```text
C:\ApplyMate-Integration-Test\R16-Isolated\
C:\ApplyMate-Integration-Test\R16-Isolated\install\
C:\ApplyMate-Integration-Test\R16-Isolated\state\
C:\ApplyMate-Integration-Test\R16-Isolated\config\
C:\ApplyMate-Integration-Test\R16-Isolated\logs\
C:\ApplyMate-Integration-Test\R16-Isolated\appdata\
C:\ApplyMate-Integration-Test\R16-Isolated\runtime\
C:\ApplyMate-Integration-Test\R16-Isolated\runtime\mariadb\bin\
C:\ApplyMate-Integration-Test\R16-Isolated\runtime\mariadb\config\
C:\ApplyMate-Integration-Test\R16-Isolated\runtime\mariadb\data\
```

Non-secret configuration file:

```text
C:\ApplyMate-Integration-Test\R16-Isolated\config\isolated-install.json
```

It records the isolated executable, state, log, config, install, user-data, and MariaDB runtime/config/data paths, plus the derived pipe and mutex names.

| Path class | R16 isolated path | Existing R11 path | Distinct |
|---|---|---|---|
| Install root | `...\R16-Isolated\install` | `C:\ApplyMate-Integration-Test\install` | Yes |
| State dir | `...\R16-Isolated\state` | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state` / `runtime-state` | Yes |
| Config dir | `...\R16-Isolated\config` | R11 shared integration `config` area | Yes |
| Logs dir | `...\R16-Isolated\logs` | R11 state/log locations | Yes |
| User data | `...\R16-Isolated\appdata` | `C:\ApplyMate-Integration-Test\appdata` | Yes |
| Runtime | `...\R16-Isolated\runtime\mariadb\*` | R11 install/runtime payload area | Yes |

The new tree is a sibling of the existing `install` and `appdata` directories, not a child or alias of either.

---

## 8. Database isolation evidence

The isolated config explicitly contains:

```text
"database": {
  "provisioned": false,
  "endpoint": "none",
  "port": null,
  "credentials": "none",
  "xampp_connection": false
}
```

Offline verification results:

```text
CONFIG_DB_PROVISIONED_FALSE=True
CONFIG_DB_ENDPOINT_NONE=True
CONFIG_DB_PORT_NULL=True
CONFIG_XAMPP_FALSE=True
CONFIG_HAS_XAMPP_PATH_PATTERN=False
CONFIG_HAS_3306=False
CONFIG_HAS_3308=False
CONFIG_HAS_TOKEN_HEX=False
CONFIG_HAS_PASSWORD_VALUE=False
SECRET_LIKE_FILE_COUNT=0
```

No database connection, query, migration, DML, schema operation, queue action, or HTTP request was performed. No production/XAMPP database endpoint or credential material is present in the isolated installation.

A live database identity and port remain unset because provisioning and helper execution were intentionally not performed.

---

## 9. R11/R8 preservation evidence

| Item | Before install | After install | Result |
|---|---|---|---|
| R11 executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | Unchanged |
| R11 process `15988` name | `ApplyMate.RuntimeManager.R11.exe` | Same | Unchanged |
| R11 process path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` | Same | Unchanged |
| R11 process creation time | `2026-11-24T14:35:23.7112570+06:00` | Same | Unchanged |
| R8 executable SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` | Same | Unchanged |
| R11 install tree recursive post-install snapshot | Not captured as a pre-install baseline | 13,548 files; manifest SHA-256 `093B10EB9C420109CC8D8EF3B0B855E758B62A5E00BA866CB81BBC51CFA13CEF` | Snapshot recorded |
| Write operations targeting R11/R8 paths | None | None | Preserved |

No attach, signal, suspend, restart, termination, or IPC interaction with PID `15988` occurred. Its state was queried only with a read-only process lookup.

The full recursive R11 install-tree manifest was computed after installation only; no pre-install content baseline was captured. It is therefore a post-install snapshot, not a before/after comparison. Preservation is evidenced by the unchanged R11 binary hash, unchanged process identity, and the absence of any write operation against R11/R8 paths.

---

## 10. Confirmation that no helper was launched

| Check | Result |
|---|---|
| Process references to `R16-Isolated` or `ApplyMate.RuntimeManager.R16.exe` | `0` |
| Processes named `*R16*` | `0` |
| Helper-like process count after install | `1` — the existing R11 helper only |
| New R16 pipe collision count | `0` |
| Service references to target | `0` before and after |
| Scheduled-task references to target | `0` before and after |
| Accessible startup references to target | `0` before and after |
| Windows startup entries created | None by this task |

No helper executable was run, directly or indirectly.

---

## 11. Exact unverified items and blockers

No blocker prevented the identity-only isolated installation.

Unverified by design or tooling limitation:

1. **Live listener state:** No R16 pipe listener or mutex object exists because the binary was not executed.
2. **Token provisioning:** No `control.token` was generated; provisioning requires executing the helper, which is prohibited here.
3. **Live database identity/port:** Not configured and not provisioned. This is intentional; the isolated config records no DB endpoint or credentials.
4. **Runtime payload readiness:** No MariaDB/PHP/Python runtime payload was copied; the install is identity-verification only.
5. **Kernel mutex object enumeration:** Not attempted; mutex isolation is established by distinct source-derived names.
6. **ProgramData Startup folder enumeration:** Access was denied for all users; accessible startup locations were checked and showed `0` target references. No startup entry was created by this task.
7. **Full recursive R11 file-content before/after manifest:** No pre-install baseline was captured. A post-install snapshot was recorded: 13,548 files, manifest SHA-256 `093B10EB9C420109CC8D8EF3B0B855E758B62A5E00BA866CB81BBC51CFA13CEF`. R11 binary hash and process identity were unchanged, and no write operation targeted R11/R8.

These items do not affect the verified offline identity and resource-separation result. Live Start/Stop, R13 DB acceptance, and provisioning remain out of scope.

---

## 12. Final verdict

**PASS.**

- Approved R16 artifact hash verified before and after copy.
- Installed executable is byte-identical to the source artifact and x64 PE32+.
- Fresh R16 install ID is distinct from R11 identities.
- Derived control pipe, App Key pipe, and singleton mutex names are distinct from R11.
- State, config, logs, user data, and runtime paths are isolated.
- No DB endpoint or credential material is configured.
- R11 and R8 binaries and the R11 helper process remain unchanged.
- No helper, service, task, or startup entry was created.

This is a PASS for **offline isolated installation and identity verification only**. It is not a live acceptance result.

---

## 13. Confirmation of no live state change

| Item | Confirmation |
|---|---|
| R16 binary | Copied and hashed only; never executed |
| Helper process | None launched; no attach, signal, suspend, restart, or termination |
| PID `15988` | Read-only process query only; no interaction |
| Named pipes | Enumerated by name only; no connection and no IPC |
| Services | No start, stop, install, or reconfiguration |
| Scheduled tasks / startup | None created or modified |
| Database | No connection, query, migration, DML, schema change, or queue action |
| HTTP | No request sent |
| R11/R8 installations | Not modified; binary hashes unchanged |
| Credentials / DPAPI / backups | Not accessed, copied, exposed, rotated, or changed |
| XAMPP | Not accessed or modified |
| Git | No stage, commit, reset, stash, push, or ref mutation; staged entries remained `0` |
| Cleanup | No broad or destructive deletion performed |
| Secrets | No password, token, APP_KEY, DPAPI value, session, or SID value exposed |

**End of R18. Do not execute the installed binary, perform Live Start/Stop, or run R13 DB acceptance without separate owner authorization.**
