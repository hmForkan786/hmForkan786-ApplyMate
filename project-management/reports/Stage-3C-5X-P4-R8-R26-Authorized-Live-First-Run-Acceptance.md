# Stage 3C-5X-P4-R8-R26 — Authorized Live First-Run Acceptance

**Final verdict: BLOCKED — Stage 0 critical entrypoint gate.** The target installation passed all read-only preflight checks, but the approved R24 artifact has no supported CLI command, startup hook, or other authorized invocation path for the first-run coordinator. Per the task instructions, execution stopped before any state file, credential, MariaDB file, process, service, pipe, or database was created or modified.

Stage 0 completed: `2026-11-24T19:48:56.4850031+06:00`  
Target: `C:\ApplyMate-Integration-Test\R16-Isolated\`

---

## 1. Stage 0 preflight findings

All Stage 0 checks were completed read-only and rechecked against live conditions; R25 findings were not assumed.

| Check | Result |
|---|---|
| R24 artifact exists | **PASS** |
| R24 SHA-256 matches expected | **PASS** |
| R24 PE architecture x64 | **PASS** |
| Target installation identity | **PASS** |
| Install ID and hash | **PASS** |
| Conflicting state files since R25 | **None**; state unchanged |
| MariaDB package version/executable identity | **PASS** — `10.11.20.0`, expected hashes |
| Authoritative config and paths | **PASS** |
| Target datadir empty | **PASS** — `0` entries |
| Port `3313` available | **PASS** — `0` listeners |
| Port `3306` owner rechecked | Existing `mysqld.exe`, PID `6948`, owner `OFFICE-DESKTOP\Admin`; not ApplyMate-verified and untouched |
| PID `15988` rechecked | **PASS** — still R11 helper, expected image/hash |
| R20 singleton / unexpected R20 helper | **PASS** — no R20 mutex, no R20 pipes, no R20 helper process |
| Path escapes / reparse points | **None found** |
| Supported coordinator invocation path | **FAIL — critical blocker** |

Stages 1–5 were not started.

---

## 2. R24 artifact hash and architecture

| Property | Value |
|---|---|
| Path | `runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| Expected SHA-256 | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| Match | **PASS** |
| PE machine | `0x8664` (x64) |
| Length | `4,026,368` bytes |
| Executed | **No** |

No artifact was executed, copied, installed, or modified.

---

## 3. Supported coordinator invocation evidence

### Source inspection

| Source location | Finding |
|---|---|
| `runtime-manager/src/main.rs` | No occurrence of `first_run`, `FirstRun`, or `first-run`. `command_kind` recognizes only `serve`, `provision`, existing provision commands, and unknown. `print_usage()` lists no first-run command. |
| `runtime-manager/src/provisioning.rs` | `PROVISION_COMMANDS` contains exactly 20 commands; no first-run command is present. No first-run parser or dispatch exists. |
| `runtime-manager/src/lib.rs` | Only `pub mod first_run;` — a library export, not a process entrypoint. |
| `runtime-manager/src/first_run.rs` | `FirstRunCoordinator::packaged()`, `preflight()`, and `execute()` are public Rust library APIs. No CLI, startup hook, environment trigger, service hook, or IPC command binds them. |
| R24 report | Explicitly states: “No CLI command, startup hook, or automatic startup path was added.” |

### Actual artifact inspection

The R24 binary was inspected without execution. ASCII and UTF-16 byte scans found:

| Token | ASCII hits | UTF-16 hits |
|---|---:|---:|
| `first-run` | 0 | 0 |
| `first_run` | 0 | 0 |
| `FirstRunCoordinator` | 0 | 0 |
| `initialization_eligible` | 0 | 0 |
| `mariadb-install-db.exe` | 0 | 0 |
| `provision --state-dir` | 1 | 0 |
| `serve --state-dir` | 1 | 0 |

This confirms the compiled artifact exposes no first-run command string. The existing `provision` command uses R22 state provisioning only; it does **not** invoke R23 datadir initialization or the R24 coordinator.

### Critical gate conclusion

There is **no supported, authorized invocation path** to `FirstRunCoordinator::preflight()` or `FirstRunCoordinator::execute()`.

Per R26 instructions, no CLI argument was invented, no reflection or undocumented entrypoint was used, no ad hoc executable/test harness was created, and no unsafe/internal workaround was attempted.

### Smallest required source change

Add one explicit, strict CLI command to the Runtime Manager interface, for example:

```text
ApplyMate.RuntimeManager.exe first-run --isolated-root <dir> [--execute]
```

Required properties:

- Default action is read-only `preflight()`.
- Mutation occurs only with explicit `--execute`.
- The command must be added to `provisioning::PROVISION_COMMANDS` / strict parser and `main.rs` dispatch and usage.
- The implementation must call:
  - `first_run::FirstRunRequest::for_isolated_root(root)`
  - `first_run::FirstRunCoordinator::packaged().preflight(...)`
  - `first_run::FirstRunCoordinator::packaged().execute(...)` only under `--execute`
  - `first_run::format_status(...)` for secret-free output
- No port, executable path, password, token, service, or DB identity argument should be accepted.
- Add focused offline tests, rebuild x64 Release, record the new artifact hash, and re-run Stage 0 under a new authorization before live execution.

This is the smallest source change that preserves R22/R23/R24 security boundaries and avoids bypassing the Runtime Manager interface.

---

## 4. Install ID preservation verification

| Check | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\R16-Isolated\state\install.id` |
| Raw value | `install_id=45f25f78443b8524` |
| SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Expected SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Match | **PASS** |
| Modified during R26 | **No** |

Because Stage 1 was not reached, no provisioning code ran and the Install ID was necessarily preserved byte-for-byte.

---

## 5. State provisioning result

**Not executed.** No mutation was authorized after the critical gate failed.

| State path | Status at end of R26 |
|---|---|
| `state\install.id` | Present; unchanged; hash verified |
| `state\control.token` | Absent |
| `state\runtime.json` | Absent |
| `state\helper.log` | Absent |
| `state\runtime-state.v2` | Absent |
| `state\mariadb-identity.json` | Absent |
| `state\secrets\` | Absent |

No token, DPAPI material, AppKey, credential, or secret was generated. No state file conflict was found and no file was deleted or overwritten.

---

## 6. MariaDB initialization result

**Not executed.** No `mariadb-install-db.exe` invocation occurred.

Read-only package evidence collected during Stage 0:

| File | SHA-256 | Version |
|---|---|---|
| `bin\mariadb-install-db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` |
| `bin\mysql_install_db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` |
| `bin\mysqld.exe` | `A5AFB817D7EBE276CD8896CC446D37BC26F7AB6C5D2F4D16FD123C8550276764` | `10.11.20.0` |
| `bin\mysql_config.pl` | `D3E93E7800AB72B7603D651CE89DB39475C4C2ECF707A82ED45590391A52D3CF` | Contains `my $version = '10.11.20';` |

Datadir at end of R26:

```text
C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database
entry count = 0
classification = empty
```

No system tables, config copy, Aria/InnoDB marker, or partial output was created.

---

## 7. MariaDB startup and version verification

**Not executed.** No MariaDB server was started. No loopback listener was created.

Authoritative configuration read-only verification:

| Directive | Value |
|---|---|
| `bind-address` | `127.0.0.1` |
| `port` | `3313` |
| `basedir` | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` |
| `datadir` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| `character-set-server` | `utf8mb4` |
| `collation-server` | `utf8mb4_unicode_ci` |
| `default-storage-engine` | `InnoDB` |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` |
| Secret-like keys | None observed |

Package version was verified from file metadata and `mysql_config.pl` text only; no server version query was performed.

---

## 8. Root bootstrap result

**Not executed.** No root credential was generated, prompted for, stored, or changed. No bootstrap command was run. No connection to any database was made.

---

## 9. Database and account provisioning results

**Not executed.** No application database, application account, probe account, shutdown account, grant, host entry, or privilege assignment was created or modified.

No XAMPP or existing database account was reused or changed.

---

## 10. Grant-verification results

**Not executed.** No grant verification was run. No grant output, password hash, credential, or SQL statement was exposed.

---

## 11. Laravel connectivity result

**Not executed.** No Laravel health check, HTTP request, database fallback, migration, seeder, or queue job was run. Port `3306` was not used as a fallback.

---

## 12. Exact process and listener identities involved

### Runtime Manager processes

| PID | Image | SHA-256 | Owner | Notes |
|---|---|---|---|---|
| `15988` | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001` | R11 helper; created `2026-11-24T08:35:23.7112570Z`; parent PID `15608`; responding; untouched |

No R20 Runtime Manager process existed. The only non-inspection process command-line match for `R16-Isolated`/Install ID was absent after excluding the temporary inspection shell.

### Singleton and pipes

| Object | Result |
|---|---|
| `Local\ApplyMate.RuntimeManager.45f25f78443b8524` | Not present (`ERROR_FILE_NOT_FOUND`) |
| `Global\ApplyMate.RuntimeManager.45f25f78443b8524` | Not present |
| `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Owned by PID `15988`, thread `1520` |
| Relevant pipe names present | `ApplyMate.RuntimeManager.a304d6e20cea167d`, `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` |
| R20 pipe names present | None |

No pipe was opened as a client or used for communication.

### Listeners

| Port | Listeners | Owner |
|---|---:|---|
| `3313` | `0` | — |
| `3306` | `1` | PID `6948`, `mysqld.exe`, owner `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001`; image path not readable with current token; not attributed to ApplyMate and untouched |
| `3307` | `0` | — |

No R26 process owned any TCP listener.

---

## 13. Graceful shutdown result

**Not applicable.** No isolated MariaDB server, R20 helper, service, or task was started during R26. No shutdown path was invoked. No process was stopped, signalled, suspended, or force-killed.

---

## 14. Partial state or unresolved issue

### Integration blocker

The R24 first-run coordinator is a library-only API. The approved R24 artifact has no supported command-line or startup invocation path. Stage 2 specifically requires using the R23 initializer through the supported R24 coordinator, and the critical entrypoint gate requires stopping before mutation when no such path exists. Therefore R26 could not proceed to Stage 1.

### Filesystem state

No partial provisioning state was created:

- No state files beyond the pre-existing `install.id`.
- No MariaDB datadir entries.
- No credentials, tokens, AppKey, identity record, or database objects.
- No repair, cleanup, overwrite, or deletion was attempted.

### Smallest safe next action

1. Implement the explicit `first-run --isolated-root <dir> [--execute]` command described in section 3.
2. Add focused offline tests and run the required validation.
3. Build a new x64 Release artifact and record its SHA-256.
4. Re-run a read-only Stage 0 against that artifact under a new authorization.
5. Only then schedule a new live acceptance stage with explicit Stage 1–5 approvals.

---

## 15. Confirmation of exclusions and no changes

Confirmed:

- PID `15988` was not terminated, suspended, attached to, signalled, replaced, or communicated with.
- Port `3306` and its `mysqld.exe` process were not connected to, modified, stopped, or attributed to ApplyMate.
- No named pipe was opened as a client or used for communication.
- XAMPP, R11, and R8 installations were not modified.
- No backup, protected queue job, service, scheduled task, or listener was changed.
- No Git staging, commit, reset, stash, push, or ref change was performed; staged entries remained `0`.
- No broad cleanup, deletion, installer change, Tauri work, Worker startup, or unrelated refactoring occurred.
- No external network access or remote database connection was made.
- The only file created by R26 is this report, outside the R20 installation.

---

## 16. Final verdict

**BLOCKED.**

Stage 0 technical preflight passed, but the supported-invocation gate failed. The R24 coordinator cannot be executed through the approved Runtime Manager artifact without inventing a command or bypassing the Runtime Manager interface, both of which are prohibited. No live first-run provisioning was performed. Stopping here as required.
