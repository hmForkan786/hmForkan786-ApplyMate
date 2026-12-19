# Stage 3C-5X-P4-R31 — Protected Baseline Change Review & Owner Approval

**Final assessment verdict: `READY_FOR_OWNER_DECISION`**

Date: 2026-11-25  
Phase: assessment and approval-documentation only. No runtime operation or provisioning was authorized or performed.

R30 recorded `BASELINE CHANGED`. R29 remains `BLOCKED`. This report prepares the owner decision package but **does not** accept, reject, or approve a baseline on the owner's behalf, and **does not** authorize any future execution.

---

## 1. Final assessment verdict

`READY_FOR_OWNER_DECISION`

The available R28–R30 evidence is sufficient to document the changed protected environment, assess the implications, and present three explicit owner options. Missing historical details are identified as unknowns; they are not treated as proof of safety.

No owner approval is recorded in this report. A separate explicit owner decision is required before any new provisioning authorization can be issued.

---

## 2. R30 evidence summary

Reference evidence reviewed:

- `project-management/reports/Stage-3C-5X-P4-R30-Protected-Baseline-Investigation-Reauthorization-Assessment.md`
- `project-management/reports/Stage-3C-5X-P4-R29-Authorized-Live-First-Run-Provisioning-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R28-Isolated-First-Run-CLI-Read-Only-Preflight-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R8-R12-R11-Live-Lifecycle-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R8-R11-Targeted-Lifecycle-Correction.md`
- `project-management/reports/Stage-3C-5X-P4-Controlled-Live-Runtime-Acceptance.md`

### R30 findings carried forward

| Area | Finding |
|---|---|
| R11 helper PID `15988` | Absent at R30 and final recheck |
| Alternate R11 helper | None found; the only command-line match was the evidence-collection process itself |
| R11 executable file | Present; SHA-256 `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — unchanged |
| R11 pipes | `ApplyMate.RuntimeManager.a304d6e20cea167d` — absent; `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` — absent |
| R11 mutex | `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` — absent/inaccessible (`0x00000002`) |
| Port `3306` | One listener: PID `8044`, `mysqld.exe`, parent `xampp-control.exe` PID `6608`, address `::`, started `2026-11-25T04:54:04Z` |
| Historical port `3306` PID `6948` | Absent; exact exit/replacement event unknown |
| R16 installation | Unchanged and unprovisioned |

### R29/R28 context

R28 passed the read-only first-run preflight with PID `15988`, both R11 pipes, the R11 mutex, and port `3306` PID `6948` present. R29 stopped at Stage 0 before `--execute` because those protected conditions no longer matched. No provisioning or MariaDB initialization occurred.

### Directly relevant protection records

- R12 documented the R11 helper PID `15988`, created `2026-11-24 14:35:23` local, with the verified R11 executable and authenticated IPC session. The helper was intentionally left running because there was no supported shutdown CLI.
- R11 correction documentation preserved singleton protection, authenticated graceful shutdown, no force-kill, no process adoption, and R8 as the accepted baseline binary and backup set.
- Earlier controlled-live evidence identified port `3306` as an XAMPP MariaDB process protected and untouched by ApplyMate.

---

## 3. Old versus current baseline comparison

Classification labels used: **Unchanged**, **Changed**, **Absent**, **Unknown**, **Not verifiable**.

| Item | Previously approved baseline | Current R30 observation | Classification |
|---|---|---|---|
| R11 executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` | Same | Unchanged |
| R11 executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | Same | Unchanged |
| R11 helper PID `15988` | Present | Not present | Absent |
| R11 helper process identity | `ApplyMate.RuntimeManager.R11.exe`, parent `15608` | No live process available | Absent |
| R11 helper start time | `2026-11-24T08:35:23Z` (R12) | Not available | Absent |
| R11 pipe `ApplyMate.RuntimeManager.a304d6e20cea167d` | Present | Not present | Absent |
| R11 pipe `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` | Present | Not present | Absent |
| R11 mutex `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Present; PID `15988`, TID `1520` | Not present / `0x00000002` | Absent |
| R11 live owner SID / process metadata | Available when helper ran | Unavailable because no helper exists | Not verifiable |
| Cause/timing of R11 helper exit | Not applicable in approved baseline | No event evidence located | Unknown |
| R8 installation / executable hash | Protected; hash `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` unchanged at R29 | Not re-hashed at R30; no modification reported | Unchanged, with R30 re-verification gap |
| Port `3306` listener PID | `6948` (R28/R12-era evidence) | `8044` | Changed |
| Port `3306` process name | `mysqld.exe` | `mysqld.exe` | Unchanged |
| Port `3306` listening address | `::` | `::` | Unchanged |
| Port `3306` owner / SID | `OFFICE-DESKTOP\Admin`; SID `S-1-5-21-2084447576-299464282-1451329343-1001` | Same | Unchanged |
| Port `3306` XAMPP association | XAMPP-associated `mysqld.exe` | Parent `xampp-control.exe` PID `6608`; consistent with XAMPP association | Unchanged as inference; exact binary identity not verified |
| Port `3306` executable path / version / SHA-256 | Not established in available evidence | `null` under current token | Not verifiable |
| Port `3306` start time | Not recorded for PID `6948` in available reports | `2026-11-25T04:54:04Z` | Changed / partially unknown |
| PID `6948` exit event | Not applicable | No Security 4688/4689 evidence found | Unknown |
| Direct replacement of PID `6948` by `8044` | Not applicable | Not established | Unknown |
| Port `3313` | `0` listeners | `0` listeners | Unchanged |
| Port `3307` | `0` listeners | `0` listeners | Unchanged |
| R16 root | `C:\ApplyMate-Integration-Test\R16-Isolated\` | Same | Unchanged |
| R16 Install ID | `45f25f78443b8524` | Same | Unchanged |
| R16 Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Same | Unchanged |
| R27 artifact SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` | Same | Unchanged |
| R27 artifact PE | `0x8664` | `0x8664` | Unchanged |
| MariaDB config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` | Same | Unchanged |
| MariaDB config `bind-address` / `port` | `127.0.0.1` / `3313` | Same | Unchanged |
| Datadir entries | `0` | `0` | Unchanged |
| State files | `install.id` only | `install.id` only | Unchanged |
| `control.token`, `runtime.json`, `helper.log`, identity record, secrets directory | Absent | Absent | Unchanged |
| Fresh full-tree digest | R28 digest archived; R29 full snapshot timed out | Not recomputed at R30 | Not verifiable |

Missing evidence is not treated as proof of safety. In particular, the unchanged R16 file-level checks do not restore the changed protected-process baseline.

---

## 4. R11 protection assessment

### Findings

- The R11 **installed artifact** remains intact: executable present, path unchanged, and hash matches the expected value.
- The R11 **live helper** is absent. No process name, command-line, or image-path candidate is credible.
- The known R11 named pipes are absent.
- The known R11 mutex is absent/inaccessible.

### Assessment

R11 can be considered protected **at rest** as an installed artifact within the protected installation scope. Its executable hash is unchanged and no R11 file modification was observed.

R11 cannot be considered **runtime-protected by an active helper** in the previous baseline sense. The singleton mutex and named pipes existed only while the helper ran; with no helper process, there is no live singleton ownership or IPC endpoint to preserve. Future ApplyMate isolation logic must therefore not require those objects to be present.

This absence does not justify launching R11. Starting R11 merely to recreate PID `15988` or the former pipes/mutex would be a process lifecycle action outside R31 scope and would not establish the original baseline anyway, because process IDs and object ownership would be new.

### Conclusion for owner consideration

- Do **not** require a running R11 helper as a precondition merely because the old R28 evidence recorded one.
- Do **not** assume R11 IPC objects exist.
- Treat R11 as a protected file/installation whose live state is currently absent.
- Require any future Stage 0 gate to use the newly approved protected baseline values, not the old PID/object expectations.

---

## 5. Port `3306` ownership assessment

### Confirmed current evidence

| Field | Value |
|---|---|
| PID | `8044` |
| Process name | `mysqld.exe` |
| Parent PID | `6608` |
| Parent process name | `xampp-control.exe` |
| Grandparent | `explorer.exe` PID `4384` |
| Listening address/port | `::` / `3306` |
| Start time | `2026-11-25T04:54:04Z` |
| Owner | `OFFICE-DESKTOP\Admin` |
| Owner SID | `S-1-5-21-2084447576-299464282-1451329343-1001` |
| Executable path | Not readable |
| SHA-256 / file version | Not available |

### Assessment

PID `8044` is strongly associated with XAMPP through its parent process `xampp-control.exe` and process name `mysqld.exe`. It is consistent with an XAMPP-managed MySQL/MariaDB process and can be documented as part of the current protected environment **with the stated identity limitations**.

It must not be documented as ApplyMate-owned. No ApplyMate connection, control relationship, or attribution was established.

Historical PID `6948` was previously identified as XAMPP-associated `mysqld.exe`. No evidence located in R28–R30 establishes its exact exit or a direct replacement by PID `8044`; that cause remains `UNKNOWN`. The listener change must not be attributed to ApplyMate.

No connection to port `3306` was made. The listener was not stopped, restarted, reconfigured, or inspected at the database level.

---

## 6. Proposed future isolation rules

The following table distinguishes rules already approved/retained from rules newly proposed by R31.

| # | Rule | Status |
|---:|---|---|
| 1 | R16 remains the only authorized ApplyMate provisioning target. | Already approved / retained |
| 2 | Port `3306` is protected and must never be modified by ApplyMate. | Already approved / retained |
| 3 | Port `3313` remains the isolated MariaDB target. | Already approved / retained |
| 4 | XAMPP remains outside ApplyMate's control. | Already approved / retained |
| 5 | R11/R8 executable files and installations remain protected. | Already approved / retained |
| 6 | ApplyMate must not assume that R11 helper processes, pipes, or mutexes exist. | **Proposed new** |
| 7 | Any future protected-resource identity mismatch must stop execution. | Already approved Stage 0 behavior / proposed to retain explicitly |
| 8 | New process identities must be verified using executable path, hash, owner, and other available evidence rather than process names alone. | **Proposed new formalization** |

These proposals require owner acceptance. They do not become operative approvals solely by being listed here.

---

## 7. Remaining unknowns

1. Why R11 PID `15988` exited and whether the exit was intentional, external, or incidental.
2. When exactly R11 PID `15988` exited; no matching Security 4688/4689 records were found.
3. Why the two known R11 pipes and the known R11 mutex disappeared.
4. Whether any R11 runtime object was cleaned up deliberately or disappeared solely because the helper exited.
5. Exact exit event for port `3306` PID `6948`.
6. Whether PID `8044` is the same configured XAMPP database instance that previously used PID `6948`.
7. Executable path, file version, and SHA-256 for PID `8044`; these were not readable with the current token.
8. Fresh full R16 tree digest after R30; R30 used targeted hashes and listings only.
9. Owner decision on whether the current documented state is acceptable as a new protected baseline.
10. Whether future provisioning authorization should require a running R11 helper at all.

These unknowns do not authorize additional investigation outside a separate approved scope.

---

## 8. Owner decision options

### Option A — Accept Current Baseline

Accept the current documented Windows environment as the new protected baseline for future ApplyMate isolated testing.

If selected, the owner should explicitly accept:

- R11 executable/in installation unchanged.
- R11 helper PID `15988`, both known pipes, and the known mutex are **not** expected in the new baseline.
- Port `3306` listener identity: PID `8044`, `mysqld.exe`, parent `xampp-control.exe` PID `6608`, owner `OFFICE-DESKTOP\Admin`, address `::`, start `2026-11-25T04:54:04Z`, with exact binary path/hash unresolved.
- Historical PID `6948` replacement cause remains `UNKNOWN`.
- R16 root, Install ID, config, datadir, and pre-provisioning state remain as recorded by R30.

**This option does not authorize provisioning, R29 retry, or `first-run --execute`.** A separate explicit authorization is still required.

### Option B — Require Additional Investigation

Do not accept the baseline yet. Limit any follow-up to the specific missing evidence needed for the decision:

- Read-only establishment of PID `8044` executable path, file version, and SHA-256, if the owner requires stronger listener identity.
- Owner-provided or separately authorized historical confirmation explaining the R11 helper exit and pipe/mutex disappearance, if that history is material to acceptance.
- A refreshed protected-baseline snapshot with explicit expected values if the owner wants a new Stage 0 gate to use newly recorded R11-absent expectations.

No process launch, database connection, pipe/mutex creation, or provisioning is included in this option.

### Option C — Reject Current Baseline

Reject the current environment for future live provisioning until the owner separately establishes an acceptable baseline.

Under this option:

- No R29 retry is permitted.
- No new provisioning authorization should be issued against the current protected state.
- Any future baseline work requires a separate scope and explicit owner approval.

---

## 9. Explicit approval section

**No owner decision has been recorded.**

Owner decision (select exactly one):

- [ ] **Option A — Accept Current Baseline** as the newly documented protected baseline. This does not authorize provisioning.
- [ ] **Option B — Require Additional Investigation** limited to the specific evidence listed above.
- [ ] **Option C — Reject Current Baseline** for future live provisioning until a new acceptable baseline is established.

Owner name: ______________________________________

Decision date: ____________________________________

Signature / explicit approval marker: ______________________________________

Decision notes: ______________________________________________________________

_____________________________________________________________________________

_____________________________________________________________________________

Separate provisioning authorization, if any, must be recorded independently: ______________________________________

---

## 10. Confirmation that no system state was modified

Confirmed:

- R31 was read-only document review and assessment only.
- No R29 retry occurred.
- No `first-run` preflight or `--execute` was run.
- No MariaDB initialization or startup occurred.
- No Laravel or Worker process was started.
- No R11 or R8 process was launched.
- No process was started, stopped, signalled, attached to, terminated, or restarted.
- PID `8044` was not connected to, stopped, restarted, or reconfigured.
- No connection was made to port `3306` or `3313`.
- No pipe or mutex was created, acquired, modified, or removed.
- No credential, token, runtime state, helper log, or secret was created.
- XAMPP, R11, R8, R16, backups, protected jobs, and unrelated project files were not modified.
- No ports, services, or Git state were changed by R31; no commit, stage, reset, stash, push, or ref operation was performed.
- No cleanup, repair, migration, seeder, or destructive script was run.

The only file created by R31 is this required report. R29 remains `BLOCKED`, and the R16 installation remains unprovisioned and unchanged.
