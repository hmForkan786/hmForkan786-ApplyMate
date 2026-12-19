# Stage 3C-5X-P4-R35 — MariaDB Initialization Failure Diagnosis & Partial-State Assessment

**Final verdict: `ROOT_CAUSE_NOT_RECOVERABLE`**

Date: 2026-11-25  
Stage 0 gate: `2026-11-25T12:16:26.1931833+06:00` — `STAGE0_OVERALL = true`  
Diagnostic window: `2026-11-25T12:16:26` → `2026-11-25T12:19:47` (+06:00)  
Approved root: `C:\ApplyMate-Integration-Test\R16-Isolated`  
Current state: `PARTIALLY_PROVISIONED` (unchanged from R34)

R35 was strictly read-only. No retry, repair, cleanup, rollback, credential regeneration, datadir initialization, server startup, configuration edit, source edit, or protected-resource operation was performed.

---

## 1. R34 failure summary

| Item | R34 value |
|---|---|
| Verdict | `PARTIAL` |
| Resulting state | `PARTIALLY_PROVISIONED` |
| Execution | Single authorized `first-run --isolated-root ... --execute` |
| CLI exit code | `7` (`EXIT_EXECUTION_FAILED`) |
| stdout | `first-run mode=execute result=execution_failed stage=datadir_initialization code=mariadb_init_process_failed` |
| stderr | Empty |
| Datadir after | One file: `my.ini`, `738` bytes; class `partial` |
| State after | `install.id`, `control.token`, `runtime.json`, `helper.log` |

Historical reports read and preserved unchanged: R34 acceptance, R33 fresh verification, R32 protected baseline, R23 initializer implementation/report, R24 coordinator implementation/report, R27 CLI integration implementation/report.

---

## 2. Stage 0 — current partial-state identity gate

All gates passed against the **current R34 partial state**, not the old unprovisioned assumptions. R16 is no longer empty and the old R28/R33 empty-datadir gate was deliberately not applied.

| # | Gate | Result |
|---:|---|---|
| 1 | Approved R16 root | PASS — exists, canonical, no reparse point |
| 2 | Install ID | PASS — `install_id=45f25f78443b8524`; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| 3 | Four R34 state files | PASS — `install.id`, `control.token`, `runtime.json`, `helper.log` all present with R34 sizes/timestamps |
| 4 | R27 artifact | PASS — hash `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6`; PE `0x8664`; `4,088,832` bytes |
| 5 | Config identity | PASS — `appdata\mariadb\my.ini` SHA-256 `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` |
| 6 | Datadir as R34 | PASS — exactly one entry `my.ini`; class `partial` |
| 7 | Port `3306` | PASS — single listener, PID `8044`, `mysqld.exe`, parent `6608` (`xampp-control.exe`), owner `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001`, address `::` |
| 8 | Port `3313` | PASS — `0` listeners; no connection attempted |
| 9 | R11 | PASS — hash `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`; PID `15988` absent; both pipes absent; mutex absent/inaccessible `0x00000002` |
| 10 | R8 | PASS — hash `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9`; no process |
| 11 | Unexpected resources | PASS — no Runtime Manager process, no new MariaDB/MySQL process, no matching service |

No Install ID or protected-baseline change was detected; no stop condition was triggered.

---

## 3. Investigation A — initializer failure and exact historical invocation

### 3.1 Executable identity

| Field | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb\bin\mariadb-install-db.exe` |
| SHA-256 | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` (matches R23 pin) |
| PE machine | `0x8664` (x64) |
| Length | `4,271,104` bytes |
| File/product version | `10.11.20.0` |
| Package metadata | `mysql_config.pl`: `my $version = '10.11.20';` |
| Alias | `mysql_install_db.exe` — same hash and PE |

### 3.2 Exact arguments used by the coordinator

`build_args()` in `runtime-manager/src/mariadb_init.rs` produces exactly three arguments:

```text
--config=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini
--datadir=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database
--port=3313
```

These match the approved R23 contract and the R34 Stage 0 requirement.

### 3.3 Working directory and environment

- `CommandInitRunner::run()` calls `Command::new(executable).args(args).output()` with **no** `.current_dir()` and **no** `.env()`/`.envs()` call. The child inherited the launcher's working directory and environment; the application intentionally supplied no environment variables.
- No shell interpretation occurs: arguments are passed as an `OsString` slice.
- No credential, token, or secret value is passed in arguments, environment, logs, or diagnostics (R23 §3.3 and source verified).
- The initializer was **not executed** during R35 and no live command was reconstructed.

### 3.4 Output and exit-code handling (source-verified)

- `Command::output()` captures both child stdout and stderr.
- `InitOutput` retains only `success`, `status` (`output.status.code()`), and `stderr`. Child stdout is captured by the OS but is **not stored** in the structured result.
- `InitError::ProcessFailed { status, diagnostic }` is produced when `success == false`; `diagnostic` is the first 2,048 bytes of child stderr, trimmed, non-empty lines joined with ` | `.
- `InitError::SpawnFailed` maps to `mariadb_init_spawn_failed`; `ProcessFailed` maps to `mariadb_init_process_failed`. The classification is correct and distinct in the initializer.

### 3.5 Did the executable launch?

**Yes.** Two independent evidence sources agree:

1. R34 reported `code=mariadb_init_process_failed`, which is emitted only after `Command::output()` returned successfully with a non-success child status. A launch failure would have produced `mariadb_init_spawn_failed`.
2. The initializer wrote `appdata\database\my.ini` at `2026-11-25T06:06:29.6754360Z`, proving it executed past process load and into its config-copy work.

A load-time dependency/permission failure is therefore excluded by observation, not assumed away.

### 3.6 Did the child return exit code `7`?

**Unknown — not established.** Exit `7` is the **Runtime Manager CLI** constant `EXIT_EXECUTION_FAILED` in `first_run_cli.rs`, not the initializer's status. The child's `status` was captured into `InitError::ProcessFailed.status` but was never emitted, so its numeric value is unavailable. The CLI collapses spawn failure, nonzero child exit, and post-verification failure into the same category/exit code `7`; the distinguishing information exists only in the `code=` field.

---

## 4. Investigation B — diagnostic output and error classification

| Question | Finding |
|---|---|
| Are stdout/stderr captured? | Both are captured by `Command::output()`. Child stderr is retained in `InitOutput.stderr`; child stdout is discarded after capture. |
| Is the child exit code preserved? | Internally yes, as `InitOutput.status` / `InitError::ProcessFailed.status`; externally no — never formatted or persisted. |
| Is diagnostic info discarded, suppressed, or inaccessible? | **Discarded at the CLI boundary.** `diagnostic` becomes `FirstRunFailure.detail`, but `failure_outcome()` formats only `mode`, `result`, `stage`, and `code`. `main.rs` prints only `outcome.output`. No log file is written. |
| Does the code distinguish launch failure from nonzero exit? | Yes at the initializer level (`mariadb_init_spawn_failed` vs `mariadb_init_process_failed`). R34's code therefore confirms a nonzero child exit, not a failed launch. It does **not** distinguish the child's numeric status at the CLI level. |
| Could a future mechanism expose useful non-secret information safely? | Yes in principle: a bounded, allow-listed child-exit status and sanitized diagnostic class (not raw stderr) could be emitted as a new stable code/detail field. This would require a separate owner-authorized change and a separately authorized run; neither is permitted in R35. |

### Retained R34 evidence

| File | Length | Content |
|---|---:|---|
| `execute.stdout.txt` | `109` | `first-run mode=execute result=execution_failed stage=datadir_initialization code=mariadb_init_process_failed` |
| `execute.stderr.txt` | `0` | Empty |
| `before.manifest` / `after.manifest` | `3,423,822` / `3,424,115` | Metadata only |

Additional searches found **no** `mariadb-error.log`, **no** `mariadb.pid`, no other MariaDB diagnostic artifact under the approved root, no newly written file in the R16 tree in the execution window beyond the four known state files and the datadir `my.ini`, and **zero** matching Application event-log entries in `12:05:00`–`12:09:00` local time.

Because the original child stderr and numeric exit status were not retained anywhere, **the original root cause cannot be recovered from current evidence**. No secret or token value was read or published.

---

## 5. Investigation C — MariaDB runtime dependencies

Inspected without launching any executable or installer:

- Layout: `bin`, `config`, `data`, `docs`, `include`, `lib`, `share`.
- `bin` contains the expected 10.11.20 utilities and support files, including `mariadb-install-db.exe`, `mysql_install_db.exe` (identical hash), `mysqld.exe` (`13,312` bytes, PE `0x8664`), `server.dll` (`19,980,288` bytes, PE `0x8664`), `my_print_defaults.exe`, `mysql_config.pl`, and bundled VC++ runtime DLLs (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140*.dll`, `concrt140.dll`) — all PE `0x8664`.
- `lib` contains `libmariadb.dll`, import libraries, and a `plugin` directory with `29` entries.
- `libssl.dll` / `libcrypto.dll` are not staged as separate files; no conclusion is drawn from this because the package may link OpenSSL differently and no dependency defect was observed.
- Static PE import parsing was attempted but was **inconclusive**; it is not used as evidence.
- ACLs: `BUILTIN\Administrators` and `SYSTEM` have FullControl on the initializer and datadir; `Authenticated Users` has Modify. No permission barrier was observed.
- No install/copy/download/repair, package manager, PATH change, or environment change was performed.

**Finding:** no confirmed missing runtime dependency or architecture mismatch. The observed config-copy write positively excludes a load-time failure. A post-startup/dependency issue remains **suspected only**, not confirmed.

---

## 6. Investigation D — configuration compatibility

Authoritative `appdata\mariadb\my.ini` (SHA-256 `90A225CA…1449`, unchanged):

| Directive | Value | Result |
|---|---|---|
| `bind-address` | `127.0.0.1` | PASS |
| `port` | `3313` | PASS |
| `basedir` | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` | PASS — approved staged runtime |
| `datadir` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` | PASS — approved isolated datadir |
| `log-error` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\mariadb-error.log` | Path valid; file not created |
| `pid-file` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\mariadb.pid` | Path valid; file not created |

Exactly one each of `port`, `bind-address`, `basedir`, `datadir`; no credential directive. All R23 `validate_config` constraints are satisfied — this is why R34 Stage 0 and preflight passed.

The datadir copy written by the initializer (`738` bytes, SHA-256 `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD`) contains the same settings plus initializer-generated content:

- `datadir=//?/C:/ApplyMate-Integration-Test/R16-Isolated/appdata/database` (Windows extended-length path form)
- `[client]` section with `port=3313`
- `plugin-dir=C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb/lib/plugin`

These are produced by the packaged initializer, not by the coordinator, and are **not** a defect in the authoritative config. No confirmed configuration defect was found; compatibility with the initializer's generated form remains an unproven suspicion only. `my.ini` was not edited.

---

## 7. Investigation E — partial datadir assessment

Current `appdata\database` contents (identical to R34 evidence):

| Entry | Type | Length | Created UTC | Last write UTC | SHA-256 |
|---|---|---:|---|---|---|
| `my.ini` | file | `738` | `2026-11-25T06:06:29.6465536Z` | `2026-11-25T06:06:29.6754360Z` | `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD` |

Missing expected artifacts: `mysql\` system tables, `performance_schema\`, `aria_log_control`, `ibdata1`, `ib_logfile0`, `mariadb_upgrade_info`, `mysql_upgrade_info`.

Per `mariadb_init::classify_data_dir`, `config_copy = true` with `marker_count = 1` is `Partial`, never `Initialized`. The datadir is **not initialized**.

Safety assessment: no unexpected entries, no reparse point, no truncation, no deletion, and no further writes were observed. The state is stable and preserved exactly as R34 left it. Important recovery constraint from source: `ensure_uninitialized()` rejects `Partial` as `DataDirAlreadyInitialized`, so simply re-running the same initializer on this datadir would be refused; any future recovery requires a separate explicit decision, not a retry.

---

## 8. Investigation F — first-run state consistency

| File | Length | Metadata | Assessment |
|---|---:|---|---|
| `install.id` | `28` | Created/last write `2026-11-24T09:59:59.5261624Z`; SHA-256 `4EE369AE…F6BC0` | Byte-for-byte unchanged |
| `control.token` | `138` | Created/last write `2026-11-25T06:06:29.3354256Z` | Exists as reported; **contents and hash deliberately withheld** |
| `runtime.json` | `39` | Created/last write `2026-11-25T06:06:29.3354256Z`; SHA-256 `BAE98A59…3324F` | Content is exactly `{"schema":1,"runtime_state":"stopped"}` — does **not** falsely claim success |
| `helper.log` | `0` | Created/last write `2026-11-25T06:06:29.3354256Z`; SHA-256 `E3B0C442…B855` | Empty; no credential or reusable secret exposed |

State files match R34 sizes, hashes, and timestamps. No state file was read for content except the non-secret `runtime.json`, and none was modified or regenerated.

Note: `classify_state()` would call this bundle `AlreadyProvisioned` because all three guard files exist, but `preflight()` then sees `datadir_class = Partial` and reports `PartiallyProvisioned`. A future `first-run` invocation would therefore now return `state_conflict` (exit `5`) without provisioning — an additional guard against accidental retry. No invocation was attempted.

---

## 9. Protected-resource verification

| Resource | Result |
|---|---|
| R11 | `PROTECTED_AT_REST — NOT_ACTIVE`; hash unchanged; PID `15988` absent; pipes absent; mutex absent/inaccessible `0x00000002`; never launched or contacted |
| R8 | Protected and untouched; hash unchanged; no process |
| Port `3306` | `PROTECTED_EXTERNAL_XAMPP_RESOURCE`; PID `8044` / parent `6608` / owner / SID / address unchanged; never connected to, stopped, restarted, or reconfigured |
| Port `3313` | Availability only; `0` listeners; no server start or connection |
| R27 artifact | Hash and architecture unchanged |
| XAMPP / backups / jobs / other installs | Untouched |
| Git | No stage, commit, reset, stash, push, or ref operation; pre-existing uncommitted/unstaged files unchanged |
| Processes / services / pipes / mutexes | No new or removed process, service, pipe, or mutex |

---

## 10. Confirmed root cause

**UNKNOWN / `ROOT_CAUSE_NOT_RECOVERABLE`.**

Confirmed facts:

1. The packaged initializer launched and executed far enough to write its generated `my.ini` into the datadir.
2. It then exited with a non-success status; the CLI correctly classified this as `mariadb_init_process_failed`, not a spawn failure.
3. The authoritative configuration, artifact identity, architecture, layout, and datadir eligibility were all valid immediately before invocation.
4. No MariaDB error log, PID file, event-log entry, or retained child stdout/stderr exists.

Not confirmed and not claimed: any specific missing DLL, permission problem, config incompatibility, port conflict, system-table creation failure, or service-related cause. The child's numeric exit status and stderr diagnostic were discarded at the CLI boundary and cannot be recovered without a new execution, which R35 prohibits.

---

## 11. Recommended next bounded action

No action is authorized by R35. If the owner chooses to continue, the narrowest useful next step would be a **separately authorized, read-only-first diagnostic phase** that:

1. Starts with a fresh Stage 0 gate against the actual `PARTIALLY_PROVISIONED` state (not the empty-datadir gate).
2. Requires a separate explicit decision on how to handle the `Partial` datadir, since the existing initializer refuses it.
3. If and only if separately authorized, adds a bounded, secret-safe diagnostic channel (child exit status plus sanitized diagnostic class, never raw stderr or secrets) before any new execution.
4. Does not proceed to datadir repair, initialization, server startup, Laravel/Worker startup, migrations, or database connections without further explicit authorization.

Until such a decision, the R34 partial state must be preserved exactly as found.

---

## 12. Explicit confirmation of no state modification

R35 performed **only** reads, hashes, metadata inspection, process/service/port/pipe/mutex queries, event-log queries, and source/report reads. Confirmed:

- No `first-run --execute`, no `mariadb-install-db.exe`, no `mysqld.exe`, no database connection.
- No migrations, seeders, service start, Laravel start, or Worker start.
- No source code, configuration, CLI, logging behavior, `my.ini`, datadir, state file, credential, token, pipe, mutex, XAMPP, port, or Git change.
- No retry, repair, cleanup, deletion, restore, rollback, process termination, or restart.
- No reusable secret or token value was read, calculated for publication, or written to any report.

The R34 partial state and all protected resources remain exactly as found.
