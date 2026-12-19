# Stage 3C-5X-P4-R33 — Fresh Protected Baseline Verification & R29 Authorization Gate

**Final readiness verdict: `READY_FOR_EXPLICIT_EXECUTION_AUTHORIZATION`**

Date: 2026-11-25  
Fresh before snapshot: `2026-11-25T12:00:19.8139585+06:00`  
Port `3306` parent check: `2026-11-25T12:00:39.4847979+06:00`  
Read-only CLI preflight: `2026-11-25T12:00:54.1553615+06:00` → `2026-11-25T12:00:55.5532199+06:00`  
Fresh after snapshot: `2026-11-25T12:01:22.3888367+06:00`

This verdict means only that the evidence supports asking the owner for a separate execution decision. It does **not** authorize R29 retry or `first-run --execute`.

---

## 1. Final readiness verdict

`READY_FOR_EXPLICIT_EXECUTION_AUTHORIZATION`

All fresh checks passed against the officially adopted R32 baseline:

- R27 artifact path, hash, length, PE architecture, and readability are unchanged.
- R16 remains the approved, unchanged, unprovisioned installation.
- R11 remains `PROTECTED_AT_REST — NOT_ACTIVE`.
- R8 remains protected and unmodified.
- Port `3306` listener identity matches the R32 documented XAMPP-associated listener.
- Port `3313` is free.
- The default read-only `first-run` preflight passed with exit code `0`, identical in substance to R28.
- Before/after integrity comparison shows no installation, state, artifact, port, or protected-process change.

No new blocker was found. R29 remains `BLOCKED` until a separate explicit owner execution authorization is granted.

---

## 2. R32 baseline reference

Authoritative baseline reviewed:

```text
project-management/baselines/ApplyMate-Protected-Baseline-R32.md
```

R32 baseline status:

- Owner decision: R31 Option A — Accept Current Baseline.
- Baseline acceptance timestamp: `2026-11-25T11:26:59.3265470+06:00`.
- R11: `PROTECTED_AT_REST — NOT_ACTIVE`.
- Port `3306`: `PROTECTED_EXTERNAL_XAMPP_RESOURCE`.
- R16: `UNCHANGED — UNPROVISIONED`.
- R27 artifact: path/hash/PE as recorded; do not rebuild or replace.

Additional historical reports reviewed and preserved unchanged:

- `project-management/reports/Stage-3C-5X-P4-R32-Protected-Baseline-Adoption-Reauthorization-Readiness.md`
- `project-management/reports/Stage-3C-5X-P4-R29-Authorized-Live-First-Run-Provisioning-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R28-Isolated-First-Run-CLI-Read-Only-Preflight-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R30-Protected-Baseline-Investigation-Reauthorization-Assessment.md`
- `project-management/reports/Stage-3C-5X-P4-R31-Protected-Baseline-Change-Review-Owner-Approval.md`

No historical report was modified.

---

## 3. R27 artifact verification

| Check | Result |
|---|---|
| Path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Exists | Yes |
| Readable | Yes |
| SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Expected SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Match | **Yes** |
| Length | `4,088,832` bytes |
| PE architecture | `0x8664` |
| After-preflight hash | Same |
| Rebuilt or replaced | **No** |

The artifact was executed only once in the default read-only preflight mode. It was not rebuilt, patched, copied, or modified.

---

## 4. R16 identity and state verification

| Check | Result |
|---|---|
| Root exists | Yes: `C:\ApplyMate-Integration-Test\R16-Isolated` |
| Install ID | `install_id=45f25f78443b8524` |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` — matches |
| Install ID length | `28` bytes |
| Install ID last write UTC | `2026-11-24T09:59:59.5261624Z` — unchanged from R30 |
| R16 binary SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` — unchanged |
| `bind-address` | `127.0.0.1` |
| `port` | `3313` |
| `datadir` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| `basedir` | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` |
| Packaged initializer | `mariadb-install-db.exe`; SHA-256 `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4`; PE `0x8664` |
| Datadir entries | `0` before and after |
| State files | `install.id` only before and after |
| `control.token` | Absent before and after |
| `runtime.json` | Absent before and after |
| `helper.log` | Absent before and after |
| `runtime-state.v2` | Absent before and after |
| `mariadb-identity.json` | Absent before and after |
| `secrets` directory | Absent before and after |

Classification remains `UNCHANGED — UNPROVISIONED`. No file under the approved R16 root was repaired, created, deleted, or modified by R33.

---

## 5. R11/R8 protection evidence

### R11 — `PROTECTED_AT_REST — NOT_ACTIVE`

| Check | Result |
|---|---|
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Executable exists | Yes |
| SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — matches R32 |
| PID `15988` | Absent |
| `ApplyMate.RuntimeManager.R11.exe` process | None |
| Pipe `ApplyMate.RuntimeManager.a304d6e20cea167d` | Absent |
| Pipe `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` | Absent |
| Mutex `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Absent/inaccessible (`0x00000002`) |
| R20/R16 singleton mutexes | Absent/inaccessible (`0x00000002`) |

R11 was not launched, attached to, signalled, restarted, or required to reappear. The old PID is not treated as a permanent identity.

### R8

| Check | Result |
|---|---|
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R8.exe` |
| Executable exists | Yes |
| SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` — matches R29/R32 documented value |
| R8 process | None |

R8 was not launched, attached to, modified, or interacted with.

### Other protected observations

- Runtime Manager processes: none after the preflight exited.
- Services matching ApplyMate/R16/R20/MariaDB/MySQL: none.
- Database-related processes: only the external port `3306` `mysqld.exe` PID `8044`.

---

## 6. Port `3306` listener verification

| Field | Fresh result | R32 documented value | Match |
|---|---|---|---|
| Listener count | `1` | `1` | Yes |
| PID | `8044` | `8044` | Yes |
| Process name | `mysqld.exe` | `mysqld.exe` | Yes |
| Parent PID | `6608` | `6608` | Yes |
| Parent process | `xampp-control.exe` | `xampp-control.exe` | Yes |
| Start time UTC | `2026-11-25T04:54:04.7304877Z` | `2026-11-25T04:54:04Z` | Yes |
| Owner | `OFFICE-DESKTOP\Admin` | `OFFICE-DESKTOP\Admin` | Yes |
| Owner SID | `S-1-5-21-2084447576-299464282-1451329343-1001` | Same | Yes |
| Address / port | `::` / `3306` | `::` / `3306` | Yes |
| Executable path | Not readable with current token | Not available under R32 | Consistent limitation |
| SHA-256 / file version | Not available | Not available under R32 | Consistent limitation |

Classification remains `PROTECTED_EXTERNAL_XAMPP_RESOURCE`. The listener identity matches the accepted R32 baseline. No connection, stop, restart, reconfiguration, or configuration inspection was performed.

Historical PID `6948` replacement cause remains `UNKNOWN`.

---

## 7. Port `3313` availability

| Check | Result |
|---|---|
| Port `3313` listeners | `0` |
| Isolated MariaDB server started | No |
| Connection to `3313` | None |
| Port `3307` listeners | `0` |

Port `3313` remains available for the approved isolated MariaDB target.

---

## 8. Exact read-only CLI command and output

Exact command executed:

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated'
```

`--execute` was **not** included.

| Field | Result |
|---|---|
| Start timestamp | `2026-11-25T12:00:54.1553615+06:00` |
| Completion timestamp | `2026-11-25T12:00:55.5532199+06:00` |
| Duration | `1.398 s` |
| Exit code | `0` |
| Mode | `preflight` |
| Result | `preflight_passed` |
| State | `initialization_eligible` |
| State class | `preservable_install_id` |
| Identity class | `record_deferred` |
| Datadir class | `empty` |
| Blocker | `none` |
| State provision | `false` |
| Initializer invoked | `false` |

Complete stdout:

```text
first-run mode=preflight result=preflight_passed state=initialization_eligible state_class=preservable_install_id identity=record_deferred datadir=empty blocker=none state_provision=false initializer=false
```

Complete stderr:

```text
<empty>
```

The output is consistent with R28. No secret material, credential, token, or connection string was printed.

---

## 9. Before/after integrity comparison

The same read-only metadata snapshot procedure was used before and after the preflight. The tree digest covers path, length, creation UTC, last-write UTC, and attributes only. File contents were not hashed. This differs from R28's content-hash digest and is used only for before/after equality in R33.

| Evidence | Before | After | Result |
|---|---|---|---|
| Install ID | `install_id=45f25f78443b8524` | Same | Unchanged |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Same | Unchanged |
| Install ID last write UTC | `2026-11-24T09:59:59.5261624Z` | Same | Unchanged |
| R27 artifact SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` | Same | Unchanged |
| R27 artifact PE | `0x8664` | `0x8664` | Unchanged |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` | Same | Unchanged |
| State files | `install.id` only | `install.id` only | Unchanged |
| `control.token` | Absent | Absent | Not created |
| `runtime.json` | Absent | Absent | Not created |
| `helper.log` | Absent | Absent | Not created |
| `runtime-state.v2` | Absent | Absent | Not created |
| `mariadb-identity.json` | Absent | Absent | Not created |
| `secrets` directory | Absent | Absent | Not created |
| Datadir entries | `0` | `0` | Unchanged |
| R16 file count | `24,251` | `24,251` | Unchanged |
| R16 directory count | `3,676` | `3,676` | Unchanged |
| R16 metadata tree digest | `37710C22CB50DF6E80EB782B044FD9DDBDF3B804C4A14B52463D6A6AAB0738B2` | Same | Unchanged |
| Before/after manifest text | — | Identical | No metadata change |
| R11 executable SHA-256 | `22F08578…BB51EC` | Same | Unchanged |
| R8 executable SHA-256 | `73CC0095…771E9` | Same | Unchanged |
| Port `3306` listener | PID `8044`, parent `6608` | Same | Unchanged |
| Port `3313` | `0` listeners | `0` listeners | Unchanged |
| Port `3307` | `0` listeners | `0` listeners | Unchanged |
| Runtime Manager processes | None | None | No process left behind |

The preflight created or modified no installation state.

---

## 10. Remaining blockers and decision package

### Remaining blockers

No new blocker was identified.

Documented limitations, carried forward from R32, are not new blockers under the accepted baseline:

- Port `3306` executable path, version, and SHA-256 remain unavailable under the current token.
- Historical PID `6948` replacement cause remains `UNKNOWN`.
- R11 helper exit cause remains unknown; inactive status is accepted by the owner.
- The R33 tree digest is metadata-only, not R28's content-hash digest; it demonstrates before/after equality, not equivalence to the R28 digest.

### Execution authorization decision questions

| # | Question | Answer |
|---:|---|---|
| 1 | Is the R32 baseline still valid? | Yes — all fresh observations match the accepted baseline. |
| 2 | Does the R27 binary still match the approved artifact? | Yes — hash `DD04…40CC6`, length `4,088,832`, PE `0x8664`. |
| 3 | Is R16 still the approved unprovisioned target? | Yes — Install ID and state match; datadir empty; no token/runtime/identity/secrets. |
| 4 | Does the default CLI preflight pass? | Yes — `preflight_passed`, exit `0`, no stderr. |
| 5 | Are ports `3306` and `3313` acceptable? | Yes — `3306` matches R32 XAMPP-associated listener; `3313` has `0` listeners. |
| 6 | Are R11/R8/XAMPP boundaries intact? | Yes — R11 inactive/protected-at-rest; R8 protected; XAMPP listener untouched. |
| 7 | Are there new blockers? | No. |
| 8 | Is a future R29 execution technically eligible for separate authorization? | Yes — technically eligible, subject only to a separate explicit owner decision. |

### Explicit owner authorization section

**No execution authorization is granted by R33.**

Owner decision required before any future live provisioning attempt:

- [ ] **AUTHORIZE** a separate R29 execution attempt, subject to fresh Stage 0 rechecking immediately before execution and the exact approved command below.
- [ ] **DO NOT AUTHORIZE** execution at this time / defer decision.

Future command requiring explicit authorization (not executed in R33):

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated' --execute
```

Owner name: ______________________________________

Decision date: ____________________________________

Signature / explicit approval marker: ______________________________________

Authorization conditions or notes: __________________________________________

_____________________________________________________________________________

_____________________________________________________________________________

A separate authorization document or explicit owner instruction must make this decision. R31 Option A and R32 baseline adoption are not execution authorization.

---

## 11. Final authorization boundary

R33 established `READY_FOR_EXPLICIT_EXECUTION_AUTHORIZATION` only.

R33 did **not**:

- Run `first-run --execute`.
- Run R29 again.
- Initialize or start MariaDB.
- Connect to any database.
- Create credentials, tokens, runtime state, helper logs, identity records, or secrets.
- Start Laravel or Worker.
- Start, stop, signal, attach to, restart, or terminate any process.
- Launch R11 or R8.
- Create, acquire, modify, or remove pipes or mutexes.
- Modify XAMPP, R11, R8, R16, R27, backups, protected jobs, or unrelated project files.
- Change ports, services, or Git state.
- Perform cleanup, rollback, repair, migration, or destructive action.

Only the approved default read-only preflight was executed. Historical reports were preserved unchanged. Evidence files were written only under `C:\Users\Admin\AppData\Local\Temp\opencode\r33-evidence\`, and this report is the only project file created by R33.

R29 remains `BLOCKED` until a separate explicit owner authorization is issued.
