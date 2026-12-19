# Stage 3C-5X-P4-R8-R25 — Live First-Run Acceptance Readiness & Authorization Gate

**Verdict: PASS** — the read-only readiness assessment and controlled authorization plan are complete. The isolated R20 installation is conditionally ready for a separately authorized live first-run. This stage did **not** authorize or perform live provisioning, binary execution, process attachment, helper replacement, MariaDB initialization, credential generation, or database creation.

Date: 2026-11-24

---

## 1. R24 artifact verification and SHA-256

| Check | Result |
|---|---|
| Artifact path | `runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Exists | **Yes** |
| SHA-256 | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| Recorded R24 hash | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| Hash match | **PASS** |
| PE machine | `0x8664` (x64) |
| Executed | **No** |
| Copied or installed into R20 | **No** |

The artifact was read only for hash and PE header inspection. No command-line execution was attempted.

### Distinction from protected artifacts

| Artifact | SHA-256 | Distinct from R24? |
|---|---|---|
| R24 release artifact | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` | — |
| R16 isolated helper | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` | **Yes** |
| R11 helper | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | **Yes** |
| R8 helper | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` | **Yes** |

No accidental replacement of the R16, R11, or R8 binaries was observed. The R20 isolated install contains its expected R16 executable, not the R24 artifact.

---

## 2. Current PID 15988 identity findings

PID 15988 **exists**. It is not assumed to be the same process merely because the PID matches a previous observation.

| Property | Observed value |
|---|---|
| PID | `15988` |
| Image path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Image SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Owner SID | `S-1-5-21-2084447576-299464282-1451329343-1001` |
| Owner account | `OFFICE-DESKTOP\Admin` |
| Creation time | `2026-11-24T14:35:23.7112570+06:00` local; `2026-11-24T08:35:23.7112570Z` UTC |
| Parent PID | `15608` |
| Parent process | Not currently present / identity unavailable |
| Session | `1` |
| Responding | `True` |
| Threads | `17` |
| Handles | `217` |
| Child processes | None observed |
| Owned TCP listeners | None observed |
| Command line | `"...\ApplyMate.RuntimeManager.R11.exe" serve --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state --install-root C:\ApplyMate-Integration-Test\install --user-data-root C:\ApplyMate-Integration-Test\appdata\ApplyMate --mariadb-runtime C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2 --mariadb-config C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini --mariadb-data C:\ApplyMate-Integration-Test\data\mariadb-v2 --request-timeout-ms 10000 --response-timeout-ms 180000 --instances 8` |

The command line contains installation paths and options only; no secret-like text was found.

### PID reuse assessment

- Current evidence identifies PID 15988 as the **R11** helper: image path, hash, command line, state directory, and R11 Install ID all agree.
- Its state directory contains `install_id=a304d6e20cea167d`, not the approved R20 Install ID.
- No baseline creation time was recorded in the supplied prerequisites, so absolute continuity with the earlier PID observation cannot be proven.
- There is no positive evidence of PID reuse. It must nevertheless be treated as an active independent R11 helper and never as the target R20 helper.

PID 15988 was not terminated, suspended, attached to, signalled, or communicated with.

---

## 3. Singleton mutex and named-pipe ownership findings

### Singleton mutexes

| Mutex | Result |
|---|---|
| `Local\ApplyMate.RuntimeManager.45f25f78443b8524` (R20 approved Install ID) | **Not present** — open query returned `ERROR_FILE_NOT_FOUND` (`0x00000002`). |
| `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` (R11 process state) | **Present and owned by PID 15988**. `NtQueryMutant` reported owner PID `15988`, thread `1520`. Handle enumeration also observed `\Sessions\1\BaseNamedObjects\ApplyMate.RuntimeManager.a304d6e20cea167d` in PID 15988. |
| `Global\ApplyMate.RuntimeManager.45f25f78443b8524` | Not present. |

Therefore, the R20 singleton is free. No other process owns the R20 singleton because that object does not currently exist.

### Named pipes

Read-only pipe enumeration found exactly two relevant pipe names:

```text
ApplyMate.RuntimeManager.a304d6e20cea167d
ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d
```

No R20-named pipes were present:

```text
ApplyMate.RuntimeManager.45f25f78443b8524
ApplyMate.RuntimeManager.AppKey.45f25f78443b8524
```

Read-only handle inspection of PID 15988 showed it owns:

- 8 server handles for `\\Device\NamedPipe\ApplyMate.RuntimeManager.a304d6e20cea167d`
- 8 server handles for `\\Device\NamedPipe\ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d`
- the R11 singleton mutex handle

No pipe was opened by R25 for reading or writing. No named pipe client connection was made.

**Exact blocker:** none for R20 singleton ownership. The R11 helper is an independent co-tenant and must not be retired, replaced, or attached to. If a future authorization policy forbids any concurrent helper process regardless of Install ID, that is an authorization decision, not a current singleton conflict.

---

## 4. R20 installation identity

| Item | Result |
|---|---|
| Isolated root | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| R16 executable | `install\ApplyMate.RuntimeManager.R16.exe` |
| R16 SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| R16 hash baseline | Matches previously recorded value |
| Reparse points | None found on isolated root, state, install, MariaDB basedir, config, datadir, or key parent paths |
| Path escape | None found; derived R24 paths match the staged layout |

### Derived-path agreement

| R24/R23 assumption | Actual staged path | Match |
|---|---|---|
| Isolated root | `C:\ApplyMate-Integration-Test\R16-Isolated` | Yes |
| State directory | `...\state` | Yes |
| Install root | `...\install` | Yes |
| MariaDB basedir | `...\install\runtime\mariadb` | Yes |
| Authoritative config | `...\appdata\mariadb\my.ini` | Yes |
| Datadir | `...\appdata\database` | Yes |

The R24 coordinator and R23 initializer assumptions match the actual staged layout.

---

## 5. Install ID and hash verification

| Check | Result |
|---|---|
| File | `C:\ApplyMate-Integration-Test\R16-Isolated\state\install.id` |
| Raw value | `install_id=45f25f78443b8524` |
| SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Expected value | `install_id=45f25f78443b8524` |
| Expected SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Match | **PASS** |

The Install ID was read only. Its content was not modified and no secret value was exposed.

---

## 6. State-file status without secret contents

| Path | Status |
|---|---|
| `state\install.id` | Present; valid; hash verified |
| `state\control.token` | Absent |
| `state\runtime.json` | Absent |
| `state\helper.log` | Absent |
| `state\runtime-state.v2` | Absent |
| `state\mariadb-identity.json` | Absent |
| `state\secrets\` | Absent |

This is the expected R20 first-run state: only the Install ID exists. There is no evidence of a partial R22 bundle and no secret material was inspected.

---

## 7. MariaDB package and configuration verification

### Package identity

| File | SHA-256 | Version | Notes |
|---|---|---|---|
| `bin\mariadb-install-db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` | Matches R23 baseline; x64 |
| `bin\mysql_install_db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` | Byte-identical alias; matches R23 baseline; x64 |
| `bin\mysqld.exe` | `A5AFB817D7EBE276CD8896CC446D37BC26F7AB6C5D2F4D16FD123C8550276764` | `10.11.20.0` | Server binary; x64 |
| `bin\mysql_config.pl` | `D3E93E7800AB72B7603D651CE89DB39475C4C2ECF707A82ED45590391A52D3CF` | — | Contains `my $version = '10.11.20';` |

No MariaDB utility was executed.

### Authoritative configuration

| Property | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini` |
| SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` |
| Length | `623` bytes |
| `bind-address` | `127.0.0.1` |
| `port` | `3313` |
| `basedir` | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` |
| `datadir` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| `character-set-server` | `utf8mb4` |
| `collation-server` | `utf8mb4_unicode_ci` |
| `default-storage-engine` | `InnoDB` |
| Secret-like keys | None observed |

The config matches R23/R24 non-secret validation expectations. The config hash is recorded for future comparison.

---

## 8. Datadir status

| Check | Result |
|---|---|
| Datadir | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| Entry count | `0` |
| Classification | **Empty** |
| Initialization evidence | None |
| Partial evidence | None |
| Reparse points | None |

The datadir is eligible for R23 initialization. It is not initialized and contains no partial state to preserve or clean.

---

## 9. Port and service inspection

| Resource | Result |
|---|---|
| Port `3313` listeners | `0` |
| Port `3307` listeners | `0` |
| Port `3306` listeners | `1` |
| Port `3306` owner PID | `6948` |
| Port `3306` process name | `mysqld.exe` |
| Port `3306` owner SID | `S-1-5-21-2084447576-299464282-1451329343-1001` |
| Port `3306` owner account | `OFFICE-DESKTOP\Admin` |
| Port `3306` image / command line | Not readable with current inspection token; do not assume ApplyMate ownership |
| Relevant MariaDB/MySQL/ApplyMate services | None observed |
| Relevant scheduled tasks | None observed |
| Relevant named pipes | Only R11 pipes listed in section 3 |

The port-3306 listener was not connected to, stopped, or attributed to ApplyMate. It is outside the R20 target binding and must be left untouched.

---

## 10. First-run dependency readiness matrix

“Live tested” means live evidence in this R20 isolated installation. Offline tests do not count.

| # | Stage | Implemented? | Offline tested? | Live tested? | Current prerequisite satisfied? | Remaining blocker | Requires explicit authorization? |
|---|---|---|---|---|---|---|---|
| 1 | Install ID and state provisioning | Yes — R22/R24 | Yes | No | Partial: Install ID valid; R22 bundle incomplete as expected | Need authorized state provisioning; preserve ID | **Yes** |
| 2 | Control token provisioning | Yes — R22 `state::provision` | Yes | No | No — `control.token` absent | Must be created by authorized stage 1; token values must not be printed | **Yes** |
| 3 | Runtime configuration | Yes — R23 validation | Yes | No | **Yes** — authoritative `my.ini` present and valid | None for readiness | No further action; already satisfied |
| 4 | MariaDB identity | Yes — `mariadb_identity` / identity command | Yes | No | No — identity record absent | Must be provisioned after approved datadir/server prerequisites | **Yes** |
| 5 | MariaDB datadir initialization | Yes — R23/R24 | Yes | No | **Yes** — empty eligible datadir, valid config/artifact, port 3313 free | Need explicit execution approval; no CLI route exists | **Yes** |
| 6 | MariaDB root bootstrap | Yes — bootstrap module/command | Yes | No | No | Requires initialized datadir, running verified server, hidden root input | **Yes** |
| 7 | Application database creation | Yes — provisioning command | Yes | No | No | Requires running server and protected admin credential | **Yes** |
| 8 | Application account and grants | Yes — `db_accounts` / account command | Yes | No | No | Requires database and protected admin credential | **Yes** |
| 9 | Probe account | Yes — probe provisioning command | Yes | No | No | Requires protected secret provisioning and DB availability | **Yes** |
| 10 | Shutdown-only account | Yes — shutdown provisioning commands | Yes | No | No | Requires protected secret provisioning and valid identity | **Yes** |
| 11 | Grant verification | Yes — `verify-db-grants` | Yes | No | No | Requires live DB and redacted grant evidence | **Yes** |
| 12 | Laravel connectivity | Yes — `laravel_probe` | Yes | No | No | Requires Laravel runtime/manifest and probe authorization | **Yes** |
| 13 | Worker connectivity | Yes — `worker_probe` / `db_probe` | Yes | No | No | Requires R20 helper/pipes, secrets, and worker runtime | **Yes** |

No stage is marked live-tested in R25.

---

## 11. Proposed live acceptance sequence

The following is a plan only. Nothing below was executed.

### 11.1 Fixed target and identity

| Item | Proposed value |
|---|---|
| Target installation | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Approved Install ID | `45f25f78443b8524` |
| Approved R24 artifact hash | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| Expected target helper image | R24 artifact installed at an explicitly authorized path under `...\R16-Isolated\install\`; hash must be re-verified after any copy or rename |
| Expected target helper owner | SID `S-1-5-21-2084447576-299464282-1451329343-1001` / `OFFICE-DESKTOP\Admin`, session `1` |
| Expected target singleton | `Local\ApplyMate.RuntimeManager.45f25f78443b8524` |
| Expected target pipes | `\\.\pipe\ApplyMate.RuntimeManager.45f25f78443b8524` and `\\.\pipe\ApplyMate.RuntimeManager.AppKey.45f25f78443b8524` |
| Explicitly excluded process | PID `15988` — R11 helper; do not terminate, attach, signal, or replace |

A newly launched target helper will receive a new PID. Authorization must require verification of image path, hash, owner SID, command line, mutex owner, pipe names, and Install ID before any control interaction.

### 11.2 MariaDB target

| Item | Proposed value |
|---|---|
| Basedir | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` |
| Datadir | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| Config | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini` |
| Bind | `127.0.0.1` only |
| Port | `3313` |
| Rejected ports | `3306`, `3307` |
| Initialization utility | `mariadb-install-db.exe` only, hash `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` |

### 11.3 Sequence

1. **Re-run the read-only gate immediately before execution.** Verify R24 hash, Install ID hash, state-file absence, empty datadir, config hash/values, no R20 singleton/pipes, port 3313 free, and PID 15988 still R11-only.
2. **Authorize and call R24 preflight only.** Read-only; must return `InitializationEligible` with no mutation.
3. **Authorize and call R24 `execute` or an equivalent narrow internal caller.** Expected state changes: create `runtime.json`, `helper.log`, then `control.token`; preserve `install.id` byte-for-byte. No token value may be displayed.
4. **Authorize R23 datadir initialization.** Expected datadir changes: config copy `my.ini`, `mysql` system tables, `performance_schema`, Aria/InnoDB markers, and upgrade marker as produced by MariaDB 10.11.20. No SQL connection or account creation occurs in this step.
5. **Verify post-initialization evidence.** State bundle complete; datadir classified initialized by multiple markers; no partial file treated as success.
6. **Provision protected secrets/AppKey** only under separate approval. No secret value may be printed.
7. **Create the non-secret MariaDB identity record** with strict binding to the R20 install root, appdata root, config, datadir, server identity `10.11.20`, and port `3313`.
8. **Start R20 MariaDB** only under separate approval, with verified process identity and exclusive loopback `127.0.0.1:3313` binding.
9. **Bootstrap root credential** using hidden local input only, then provision admin credential. No plaintext credential may appear in command output, logs, or report.
10. **Create application database, application/probe/shutdown accounts, and least-privilege grants** through the existing provisioning commands only after the server and protected credentials are verified.
11. **Verify grants** with redacted grant evidence only.
12. **Start the R20 helper** only if required for acceptance, using the R24 artifact and exact target identity; never attach to or replace PID 15988.
13. **Run Laravel and worker connectivity probes** and record secret-free health evidence only.
14. **Record final acceptance evidence**, including all hashes, state presence, datadir classification, listener owner identity, and redacted grant/probe results.

### 11.4 Expected success evidence

- Install ID hash unchanged.
- `control.token`, `runtime.json`, and `helper.log` present with expected structure and private permissions; token not printed.
- Datadir initialized with multiple independent markers.
- R20 singleton and only R20-named pipes owned by the verified R24 helper process.
- MariaDB process verified and listening only on `127.0.0.1:3313`.
- Identity record non-secret fields match the approved binding.
- Grants verified with password hashes redacted.
- Laravel and worker probes report success without disclosing keys or credentials.

### 11.5 Failure detection and safe stop conditions

Stop immediately, preserve evidence, and do not retry automatically if any of the following occurs:

- Artifact hash or PE architecture differs.
- Install ID or its hash differs.
- State bundle is partial, malformed, or would require overwrite.
- Datadir is non-empty before initialization or not fully initialized after execution.
- R20 singleton or R20 pipes appear before the authorized helper launch.
- PID 15988 changes identity, is signalled by another actor, or any attempt is made to retire it.
- Config bind/port/basedir/datadir differs from the approved values.
- Artifact version is not `10.11.20` or utility hash differs.
- Unexpected listener appears on 3313 or an ApplyMate process binds 3306/3307.
- Any secret-like text would be printed or logged.
- Root bootstrap, account creation, grant verification, Laravel probe, or worker probe fails.
- Any separate approval is missing.

### 11.6 Recovery boundaries

- No overwrite, delete, cleanup, silent retry, or resume is authorized by default.
- Partial state and partial datadir evidence must be preserved for review.
- Any recovery command, including root-bootstrap resume, requires separate explicit approval.
- PID 15988 and all R11/R8/XAMPP artifacts remain outside the recovery boundary.
- No backup, protected queue, service, scheduled task, or Git state may be used as a recovery mechanism without separate approval.

---

## 12. Exact authorization requirements

Each item below requires its own explicit approval before execution:

1. Execute the R24 artifact or any Runtime Manager binary.
2. Copy, rename, or install the R24 artifact into the R20 isolated install.
3. Call R24 `preflight` with an authorized caller.
4. Call R24 `execute` / run `provision`.
5. Write `control.token`, `runtime.json`, or `helper.log`.
6. Generate DPAPI secrets, worker tokens, runtime-control secrets, AppKey material, or database credentials.
7. Execute `mariadb-install-db.exe` or initialize the datadir.
8. Start, stop, or connect to MariaDB.
9. Bootstrap the root credential or provision admin credentials.
10. Create the application database, application/probe/shutdown accounts, or grants.
11. Verify grants against a live database.
12. Start an R20 helper or interact with R20 named pipes.
13. Terminate, suspend, attach to, signal, replace, or retire PID 15988 or any other helper.
14. Start or stop any service, scheduled task, listener, or pipe owner.
15. Modify XAMPP, R11, R8, backups, protected files, repositories, or Git state.

No such approval is granted by R25.

---

## 13. Blockers and unresolved risks

| Item | Status |
|---|---|
| R24 artifact readiness | No blocker; hash and PE verified |
| R20 Install ID/state | No blocker for first-run; valid ID present, no partial bundle |
| R20 singleton | No blocker; R20 mutex absent |
| R11 helper PID 15988 | Not a direct singleton blocker; independent co-tenant requiring explicit non-interference |
| R20 named pipes | No blocker; absent |
| MariaDB config/artifact/datadir | No blocker; all eligibility checks pass |
| Port 3313 | No blocker; free |
| Port 3306 listener | Unresolved identity detail: image/command line not readable; owner SID/account recorded; leave untouched |
| PID continuity | Absolute continuity with earlier PID observation not provable; current identity is R11 |
| Live database/grant/probe evidence | Not available; all downstream stages remain unexecuted |
| Config hash baseline | Current hash recorded; no earlier R23 report hash was available for comparison |

---

## 14. Confirmation of no changes

Confirmed by read-only checks and inspection method:

- No R24 binary, R16 binary, R11 binary, R8 binary, or MariaDB utility was executed.
- No process was started, terminated, suspended, signalled, attached to, or communicated with.
- No named pipe was opened as a client or used for communication; pipes were only enumerated and their owner handles inspected read-only.
- No service or scheduled task was started, stopped, created, deleted, or modified.
- No database connection, query, account, grant, credential, or DPAPI secret was created or modified.
- No R20 state file was created or modified; `install.id` hash remains unchanged.
- No MariaDB datadir entry was created, modified, or deleted.
- No XAMPP, R11, R8, backup, or protected file was modified.
- No file cleanup or deletion was performed.
- Git index state was not changed: staged entries remained `0`; no commit, push, stash, reset, ref change, or staging operation was performed.
- The only file created by R25 is this required report, outside the R20 installation.

---

## 15. Final verdict

**PASS.** The readiness assessment and authorization plan are complete. The R20 isolated installation satisfies the offline prerequisites for a separately authorized live first-run: R24 artifact hash matches, R20 Install ID is preserved and correct, state bundle is clean, R20 singleton/pipes are absent, MariaDB package/config/datadir eligibility matches R23/R24 assumptions, and port `3313` is free.

This **does not authorize execution** of the proposed sequence. PID 15988 remains an independent R11 helper and must not be retired, replaced, attached to, or signalled under R25.
