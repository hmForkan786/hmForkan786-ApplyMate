# Stage 3C-5X-P4-R30 — Protected Baseline Investigation & Reauthorization Assessment

**Final verdict: BASELINE CHANGED**

Date: 2026-11-25  
Investigation timestamps (local `+06:00`):

- `2026-11-25T11:12:20.2533320+06:00` — primary read-only evidence snapshot.
- `2026-11-25T11:12:37.1115333+06:00` — parent/process-chain and event-record check.
- `2026-11-25T11:14:06.6143039+06:00` — final targeted recheck.

R30 was investigation-only. No R29 retry, no `first-run --execute`, no process lifecycle action, no database connection, no pipe/mutex mutation, and no file mutation under the approved R16 root occurred.

---

## 1. Final verdict

`BASELINE CHANGED`

The previously approved protected baseline is no longer present. Confirmed changes:

- Protected R11 helper PID `15988` is absent.
- No process named `ApplyMate.RuntimeManager.R11.exe` is present.
- No credible alternate R11 helper process was found.
- Known R11 named pipes are absent.
- Known R11 mutex `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` is absent/inaccessible with `open_status=0x00000002`.
- Port `3306` listener changed from historical PID `6948` to current PID `8044`.

The current state is sufficiently identifiable for an owner to consider a new baseline approval:

- Current listener PID `8044` is `mysqld.exe`, parent PID `6608` is `xampp-control.exe`, and the listener started at `2026-11-25T04:54:04.7304870Z`.
- Owner is `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001`.
- The approved R16 installation remains unchanged.

This verdict **does not** authorize provisioning. R29 remains `BLOCKED`. A separate owner decision and explicit reauthorization are required.

---

## 2. R29 blocker summary

R29 was stopped at the mandatory Stage 0 pre-execution gate. Its approved command was prepared but **not executed**.

R29 evidence at `2026-11-25T11:03:28.0271748+06:00` and `2026-11-25T11:03:54.4540339+06:00` established:

| Check | R28 baseline | R29 Stage 0 | Outcome |
|---|---|---|---|
| PID `15988` | Present as R11 helper | Absent | Blocker |
| R11 pipes | Both present | Both absent | Blocker |
| R11 mutex | Owned by PID `15988` | Absent (`0x00000002`) | Blocker |
| Port `3306` listener | PID `6948` | PID `8044` | Changed |
| Port `3313` | `0` listeners | `0` listeners | Passed |
| Port `3307` | `0` listeners | `0` listeners | Passed |
| R16 identity/config/datadir | Matched R28 | Matched R28 | Passed |

No MariaDB initializer was launched, no state files were created, and no protected resource was modified by R29.

### Read-only inspection methods used by R30

All R30 commands were read-only and narrowly targeted:

- `Get-CimInstance Win32_Process -Filter "ProcessId=15988"`
- `Get-CimInstance Win32_Process -Filter "Name='ApplyMate.RuntimeManager.R11.exe'"`
- `Get-CimInstance Win32_Process -Filter "CommandLine LIKE '%ApplyMate.RuntimeManager.R11.exe%' OR ExecutablePath LIKE '%ApplyMate.RuntimeManager.R11.exe%'"`
- `Get-Process -Id <targeted PID>` for process start time.
- `Invoke-CimMethod -InputObject <targeted process> -MethodName GetOwner` and `GetOwnerSid`.
- `[IO.Directory]::GetFiles('\\.\pipe\')` filtered only to the two known R11 pipe names.
- Read-only `OpenMutexW` metadata query with `NtQueryMutant`; no wait, acquire, modify, or removal.
- `Get-NetTCPConnection -LocalPort 3306 -State Listen`.
- Targeted `Get-FileHash`, file-version, config, and state-file reads.
- `Get-WinEvent -FilterHashtable @{LogName='Security'; Id=4688,4689; StartTime=(Get-Date).AddHours(-24)}` filtered only for PIDs `6948` and `8044`.

Command lines containing secret-like keywords were redacted in evidence. No secret value was printed or recorded.

---

## 3. R11 helper process findings

### Confirmed facts

| Check | Result |
|---|---|
| PID `15988` exists at R30 | **No** |
| PID `15988` exists at final recheck | **No** |
| Process named `ApplyMate.RuntimeManager.R11.exe` | **None** |
| Credible alternate R11 helper process | **None found** |
| Historical R11 parent PID `15608` currently exists | **No** |
| R11 executable file exists | Yes |
| R11 executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| R11 executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Expected SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Hash match | **Yes** |

A targeted WMI filter for an exact R11 command line or executable path returned only the evidence-collection PowerShell process itself (PID `2356`) because its own command text contained the search string. It is **not** an R11 helper candidate.

No process was launched, attached to, signalled, terminated, restarted, or communicated with.

### Historical evidence

- R28 recorded PID `15988` with image `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe`, hash `22F085…BB51EC`, parent PID `15608`, and no changes before or after the R28 preflight.
- R29 recorded PID `15988` absent at Stage 0 and again on recheck.

### Classification

- Current absence of the R11 helper process: **confirmed**.
- R11 file identity: **confirmed** from the existing file.
- Live R11 process start time, parent PID, and owner: **unavailable**, because no such process exists.
- Cause of R11 exit and whether it was intentional: **unknown**.

---

## 4. Named pipe and mutex findings

Known object names were taken only from existing R28/R29 evidence; no names were invented.

### Named pipes

| Known R11 pipe | R30 result | Interpretation |
|---|---|---|
| `ApplyMate.RuntimeManager.a304d6e20cea167d` | `present=false` | Absent |
| `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` | `present=false` | Absent |

Method: pipe-name enumeration only. No pipe was opened for communication, no client connection was made, and no pipe was created, modified, or removed.

### Mutex

| Known R11 mutex | R30 result | Interpretation |
|---|---|---|
| `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | `absent_or_inaccessible:open_status=0x00000002` | Consistent with absent; owner cannot be established |

R28 historical evidence recorded this mutex as owned by PID `15988`, TID `1520`. R30 cannot confirm ownership because the object is no longer present.

No mutex was waited on, acquired, modified, or removed. The metadata query was read-only and did not exercise ownership or synchronization.

---

## 5. Port `3306` current listener identity

At `2026-11-25T11:12:20.2533320+06:00` and again at `2026-11-25T11:14:06.6143039+06:00`, port `3306` had exactly one listener:

| Field | Value |
|---|---|
| PID | `8044` |
| Process name | `mysqld.exe` |
| Listening address | `::` |
| Port | `3306` |
| Parent PID | `6608` |
| Parent process name | `xampp-control.exe` |
| Grandparent PID | `4384` |
| Grandparent process | `explorer.exe` |
| Process creation time (local) | `2026-11-25T10:54:04.7304870+06:00` |
| Process start time (UTC) | `2026-11-25T04:54:04.7304877Z` |
| Parent creation time (local) | `2026-11-25T10:54:00.7230550+06:00` |
| Owner | `OFFICE-DESKTOP\Admin` |
| Owner SID | `S-1-5-21-2084447576-299464282-1451329343-1001` |
| Executable path | Not readable with current token (`null`) |
| Command line | Not readable with current token (`null`) |
| File version | Unavailable |
| SHA-256 | Unavailable |

### XAMPP association

Confirmed evidence:

- The listener process is named `mysqld.exe`.
- Its parent process is named `xampp-control.exe` and started four seconds before PID `8044`.

Inference:

- The listener is strongly associated with the XAMPP control process and is consistent with an XAMPP-managed MySQL/MariaDB process.

Not confirmed:

- Exact executable path of PID `8044`.
- File version or SHA-256 of PID `8044`.
- Whether this is the same configured database instance that previously used PID `6948`.
- Any ApplyMate ownership. No ApplyMate attribution is supported.

No connection to port `3306` was made. Its configuration and database were not inspected or changed.

---

## 6. Historical PID `6948` findings

### Historical evidence

- R12 reported XAMPP-related `mysqld.exe` PID `6948` among unrelated processes observed and left untouched.
- R28 recorded port `3306` with one listener, PID `6948`, address `::`, unchanged before and after R28.
- R29 recorded PID `6948` absent and port `3306` listener PID `8044`.

### R30 findings

| Check | Result |
|---|---|
| PID `6948` exists | No |
| Process metadata for PID `6948` | Unavailable |
| Security 4688/4689 records in prior 24 hours matching `6948` or `8044` | `0` records returned, or audit log unavailable |

### Conclusion

The listener PID on port `3306` changed between R28 and R29. The current PID `8044` started at `2026-11-25T04:54:04Z` under `xampp-control.exe`, which is consistent with an XAMPP-managed restart. However, the exact exit/replacement event for PID `6948` is **unresolved**. Direct replacement of PID `6948` by PID `8044` is not claimed as a confirmed fact.

---

## 7. R16 installation integrity comparison

Approved root: `C:\ApplyMate-Integration-Test\R16-Isolated\`  
Approved install ID: `45f25f78443b8524`

| Check | R28 | R29 Stage 0 | R30 | Result |
|---|---|---|---|---|
| Root exists | Yes | Yes | Yes | Unchanged |
| `state\install.id` content | `install_id=45f25f78443b8524` | Same | Same | Unchanged |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Same | Same | Unchanged |
| Install ID length | 28 bytes | 28 bytes | 28 bytes | Unchanged |
| Install ID last write UTC | `2026-11-24T09:59:59.5261624Z` | Same | Same | Unchanged |
| R27 artifact SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` | Same | Same | Unchanged |
| R27 artifact PE | `0x8664` | `0x8664` | `0x8664` | Unchanged |
| R16 binary SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` | Same | Same | Unchanged |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` | Same | Same | Unchanged |
| `bind-address` | `127.0.0.1` | Same | Same | Unchanged |
| `port` | `3313` | Same | Same | Unchanged |
| `datadir` | `...\appdata\database` | Same | Same | Unchanged |
| `basedir` | `...\install\runtime\mariadb` | Same | Same | Unchanged |
| Datadir entries | `0` | `0` | `0` | Unchanged |
| State file listing | `install.id` only | `install.id` only | `install.id` only | Unchanged |
| `control.token` | Absent | Absent | Absent | Not created |
| `runtime.json` | Absent | Absent | Absent | Not created |
| `helper.log` | Absent | Absent | Absent | Not created |
| `mariadb-identity.json` | Absent | Absent | Absent | Not created |
| `secrets` directory | Absent | Absent | Absent | Not created |

The approved R16 installation remains in its pre-provisioning state. No file under the approved root was modified by R30.

---

## 8. Protected-resource safety confirmation

Confirmed:

- R29 was not retried.
- `first-run --execute` was not run.
- No Runtime Manager process was launched.
- No R11 or R8 process was launched.
- No process was stopped, restarted, signalled, attached to, injected into, or communicated with.
- PID `8044` was not connected to, stopped, restarted, or reconfigured.
- PID `15988` was not touched; its absence was observed only.
- No pipe was created, connected to, modified, or removed.
- No mutex was acquired, modified, or removed.
- No database connection was made.
- No MariaDB server or initializer was started.
- No credential, token, runtime state, helper log, or secret was created.
- XAMPP, R11, R8, backups, protected jobs, and unrelated project files were not modified.
- Port assignments were not changed.
- No migration, seeder, cleanup, or repair operation was performed.
- Git state was not changed by R30; no commit, stage, reset, stash, push, or ref operation was performed.

The only file created by R30 is this required report.

---

## 9. Evidence limitations

Classified limitations:

1. **R11 live process identity unavailable** — no R11 process exists, so live start time, parent PID, and owner could not be captured. Only the on-disk executable hash was verified.
2. **R11 exit history unavailable** — no Security 4688/4689 records for PID `15988` were located in this investigation; the cause and timing of its exit are unknown.
3. **Port `3306` binary identity unavailable** — `ExecutablePath`, command line, file version, and SHA-256 for PID `8044` were `null` under the current token. XAMPP association is based on process name and parent relationship, not file identity.
4. **Historical PID `6948` replacement unresolved** — reports establish that PID `6948` was the earlier XAMPP-associated `mysqld.exe` listener and that PID `8044` is the current one, but no event evidence establishes direct replacement.
5. **Mutex owner unavailable** — the known R11 mutex is absent/inaccessible, so no current owner can be established. The observation is a read-only metadata query, not ownership proof.
6. **Full-tree digest not recomputed** — R30 used targeted file hashes, config values, state listing, and datadir entry counts. A fresh full-tree digest was not captured.
7. **No baseline restoration claim** — current processes being superficially “normal” is not sufficient to restore the prior approval. The R11 helper and its synchronization objects are definitively absent.

No secret material was observed, printed, or recorded.

---

## 10. Recommended next action

1. Treat the protected baseline as **changed**, not restored.
2. Do **not** retry R29 or run `first-run --execute` automatically.
3. Obtain an explicit owner decision on whether the current protected state is acceptable as a new baseline. That decision must address:
   - Whether the R11 helper is required to be running for future provisioning.
   - Why PID `15988` and its pipes/mutex disappeared.
   - Whether the current port `3306` listener under `xampp-control.exe` PID `6608` is the approved protected listener.
4. If stronger identity for PID `8044` is required, use a separately authorized read-only method that can read its executable path and hash; R30 could not do so.
5. Only after owner approval should a fresh Stage 0 gate be performed under a new explicit authorization, with updated baseline values recorded.
6. Until then, R29 remains `BLOCKED` and the R16 installation remains unprovisioned and unchanged.
