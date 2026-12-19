# Stage 3C-5X-P4-R38 — R34 Partial-State Recovery Assessment & Recovery Strategy

**Final verdict: `RECOVERY_PLAN_READY_FOR_OWNER_DECISION`**

Report time: `2026-11-25T14:36:57+06:00`  
Assessment snapshot: `2026-11-25T14:33:05.0228639+06:00`  
Mode: read-only assessment and recovery-plan preparation only  
Live recovery, state mutation, and new installation creation: **not authorized and not performed**

---

## 1. Final verdict

`RECOVERY_PLAN_READY_FOR_OWNER_DECISION`

The approved R16 installation is still in the documented R34 partial state. Identity, state files, datadir contents, artifacts, ports, and protected resources match the accepted evidence. R36/R37 provide a verified diagnostic channel, but the existing first-run coordinator still refuses to continue from a `PARTIAL` datadir.

A recovery plan can therefore be placed before the owner for decision, but no recovery execution is authorized by R38. The installation is **not operational** and must remain preserved exactly as found.

---

## 2. R34 current-state verification

All Stage 0 read-only gates passed at the assessment snapshot. No unexpected identity or protected-resource change was found; no repair was attempted.

| # | Gate | Result |
|---:|---|---|
| 1 | Exact approved R16 root | PASS — `C:\ApplyMate-Integration-Test\R16-Isolated`; canonical string match; directory exists; no reparse point |
| 2 | Install ID and SHA-256 | PASS — `install_id=45f25f78443b8524`; file SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| 3 | Partial provisioning classification | PASS — four state files present; datadir contains only `my.ini`; consistent with `PARTIALLY_PROVISIONED` |
| 4 | R27 artifact identity | PASS — `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6`; `4,088,832` bytes; PE `0x8664` |
| 5 | R36 artifact identity | PASS — `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1`; `4,135,424` bytes; PE `0x8664` |
| 6 | R32 protected baseline | PASS — reviewed; boundaries remain authoritative; historical R16 “unprovisioned” classification is superseded by R34/R35 partial-state evidence |
| 7 | Port `3306` listener identity | PASS — one listener; PID `8044`; `mysqld.exe`; parent `xampp-control.exe` PID `6608`; owner `OFFICE-DESKTOP\Admin`; SID `S-1-5-21-2084447576-299464282-1451329343-1001`; address `::`; start `2026-11-25T04:54:04.7304870Z` |
| 8 | Port `3313` status | PASS — `0` listeners/connections; no connection attempt |
| 9 | R11/R8 protection | PASS — R11 hash `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`; R8 hash `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9`; R11 PID `15988` absent; R11 pipes/mutex absent |
| 10 | Unexpected processes/services/pipes/mutexes | PASS — no Runtime Manager process, no R11 helper, no extra MariaDB/MySQL process, no matching service, no ApplyMate/R11 pipe or mutex. Two pre-existing XAMPP `php.exe` processes were observed and classified as external XAMPP processes, not ApplyMate helpers |

The port `3306` process executable path/version/hash remained unavailable under the current token, consistent with R32's documented limitation. Identity was verified from PID, process name, parent, owner, SID, address, and start time.

---

## 3. Install ID preservation

| Check | Evidence |
|---|---|
| Target Install ID | `45f25f78443b8524` |
| `install.id` length | `28` bytes |
| `install.id` SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` — matches R32/R34/R35 |
| Created UTC | `2026-11-24T09:59:59.5261624Z` |
| Last write UTC | `2026-11-24T09:59:59.5261624Z` — unchanged |
| Reparse/link | None |

Source review confirms preservation:

- `state::provision_with_install_id_policy()` uses `InstallIdPolicy::PreserveExisting` for the supported first-run path.
- An existing `install.id` is read and validated as exactly 16 lowercase hex characters; it is never rewritten under that policy.
- `first_run_cli::FilesystemRequestValidator` pins both the approved root and the approved Install ID.
- `execute()` skips `state::provision()` when the state class is already complete, so a future eligible execution would not regenerate the ID/token/log.

The Install ID was not modified by R38.

---

## 4. First-run state consistency

The `state` directory contained exactly four files; no extra state or identity-record file was found.

| File | Length | Created / last write UTC | Evidence | Assessment |
|---|---:|---|---|---|
| `install.id` | `28` | `2026-11-24T09:59:59.5261624Z` / same | SHA-256 `4EE369AE…F6BC0` | Preserved byte-for-byte |
| `control.token` | `138` | `2026-11-25T06:06:29.3354256Z` / same | Metadata only; content not read, copied, hashed for publication, or disclosed | Exists as documented; secret value deliberately withheld |
| `runtime.json` | `39` | `2026-11-25T06:06:29.3354256Z` / same | SHA-256 `BAE98A593F4E2C263DF3F8F06ABD9192C72EA90C23543893CD89CBF986F3324F`; content `{"schema":1,"runtime_state":"stopped"}\n` | Does not falsely claim database initialization |
| `helper.log` | `0` | `2026-11-25T06:06:29.3354256Z` / same | SHA-256 `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` | Empty; no log secret exposure |

Consistency findings:

- `classify_state()` would classify the complete guard-file bundle as `AlreadyProvisioned`.
- `preflight()` then sees `datadir = partial` and classifies the installation as `PartiallyProvisioned`, with blocker `datadir_eligibility`.
- `execute()` short-circuits on that state: `state_provision=false`, `initializer=false`, CLI exit `5` (`EXIT_STATE_CONFLICT`). No write or process start occurs.
- The source calls `state::load_token()` internally when classifying a complete state bundle, but R38 did not invoke the coordinator and did not read the token record.

**Reuse determination:** the Install ID and first-run state bundle can be preserved and carried forward, but the current coordinator does **not** support continuation from this exact partial datadir. Reuse means preserving identity/state while performing a separate, explicitly authorized datadir recovery; it does not mean resuming the partial datadir.

---

## 5. Datadir contents and classification

Target: `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database`

| Entry | Type | Length | Created UTC | Last write UTC | SHA-256 |
|---|---|---:|---|---|---|
| `my.ini` | File | `738` | `2026-11-25T06:06:29.6465536Z` | `2026-11-25T06:06:29.6754360Z` | `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD` |

Checks:

- Datadir entry count: `1`.
- No `mysql\` system tables directory.
- No `performance_schema\`.
- No `aria_log_control`, `ibdata1`, or `ib_logfile0`.
- No `mariadb_upgrade_info` or `mysql_upgrade_info`.
- No unexpected datadir entries or reparse point.
- `appdata\mariadb` still contains only authoritative `my.ini` (`623` bytes, SHA-256 `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449`).
- Packaged initializer remains `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4`, PE `0x8664`, version metadata `10.11.20`.
- Approved directives remain: bind `127.0.0.1`, port `3313`, approved basedir/datadir, `utf8mb4`, `utf8mb4_unicode_ci`, `InnoDB`.

Classification: **`PARTIAL`**.

`classify_data_dir()` requires a config copy, system tables, and at least one storage/upgrade/performance marker before returning `Initialized`. With one config-copy marker only, this datadir is not initialized. `ensure_uninitialized()` rejects both `Partial` and `Initialized`, so a direct retry is refused by the existing code.

Evidence required before future reuse or replacement:

1. A fresh Stage 0 gate against this exact partial state.
2. An explicit owner decision on the disposition of the `738`-byte `my.ini` and the datadir directory.
3. Preservation of the current `my.ini` hash/timestamp and a controlled evidence copy before any replacement.
4. Confirmation that no system tables or storage/upgrade markers exist, as recorded above.
5. Confirmation that authoritative config and state files remain unchanged.
6. A diagnostic-enabled initialization attempt against an eligible empty datadir, using the verified R36 artifact, before claiming the failure cause is understood.
7. If the datadir is replaced, a post-operation classification of `Initialized` plus CLI `datadir_verified`; no server start or DB connection is valid evidence for first-run success.

---

## 6. R36 diagnostic capability assessment

1. **Child exit propagation:** R36 preserves actual child status as `child_exit=<integer>` and keeps it separate from `cli_exit=<CLI code>`. R37 verified child `7` and child `42` against CLI `7`.
2. **stdout/stderr retention:** child streams are drained concurrently and transformed into redacted, bounded text before the diagnostic model is built. Raw child output is not retained in the structured diagnostic.
3. **Redaction:** redaction occurs at diagnostic construction, before coordinator/CLI/report surfaces. R37 verified token, password, header, CLI-flag, user-path, invalid UTF-8, empty, and oversized cases; persisted CLI output also remained redacted.
4. **Bounding:** each stream retains at most `4096` bytes; original byte counts, truncation flags, and invalid-UTF-8 flags are explicit; excess bytes are drained and counted.
5. **Failure distinction:** `process_spawn_failed`, `process_observation_failed`, and `initializer_nonzero_exit` are distinct categories. Spawn/observation failures report `child_exit=none` and never invent a child code.
6. **Abnormal termination/observation:** abnormal termination reports `normal_exit=false` with unavailable child code; observation failures use `process_observation_failed`. Abnormal termination is not a separate named category, which remains a limitation.
7. **Coordinator compatibility:** R36 propagates diagnostics through `FirstRunFailure` and `FirstRunStatus` without changing stage order, state provisioning, read-only preflight, or the `--execute` authorization boundary. R37 confirmed this through mocked end-to-end seams.

Remaining limitations: the real R34 root cause is still unknown; R36 was not executed against R16; diagnostics are emitted as CLI/report strings rather than a durable store; synthetic mocks cannot reproduce every real filesystem/ACL condition; abnormal termination shares the nonzero-exit category; and the historical child stderr/numeric status remain unavailable.

---

## 7. R37 integration evidence

R37 supplied offline, end-to-end evidence for the diagnostic path:

- R37 harness: `10 passed; 0 failed` across Tests A–H plus companion cases.
- Diagnostics unit tests: `14 passed; 0 failed`.
- R22 state provisioning: `9 passed; 0 failed`.
- R23 initializer contract: `22 passed; 0 failed`.
- R24 coordinator: `15 passed; 0 failed`.
- R27 CLI/whitelist: `23 passed; 0 failed`.
- Full Rust suite: `767 passed; 0 failed`.
- Formatting: `cargo fmt --all -- --check` passed.
- R27 artifact unchanged; R36 artifact verified; no source changes.

R37 did not run the initializer against R16. Its evidence supports a future diagnostic-enabled execution but does not establish the R34 root cause.

---

## 8. Recovery Option A analysis — preserve existing partial state

Retaining the current Install ID, control token, runtime state, helper log, and partial datadir preserves evidence, but it is not a recovery action by itself.

Source contract:

- State bundle is complete, so `classify_state()` returns `AlreadyProvisioned`.
- Datadir is `Partial`, so `preflight()` returns `PartiallyProvisioned`.
- `execute()` returns the preflight state without provisioning or invoking the initializer.
- CLI maps this to exit `5` (`state_conflict`), not exit `7` and not initialization success.

Prerequisites for any continuation: an explicit owner decision on the partial datadir and a separate eligibility change. Risks: bypassing the guard could attempt reuse of a datadir with unknown failure history; the original child exit/stderr are unavailable; no server/DB evidence can validate the datadir.

Conclusion: Option A alone is evidence-preserving but cannot recover the installation.

---

## 9. Recovery Option B analysis — controlled datadir recovery

Preserving installation identity and first-run state while recovering only the datadir is technically viable if the partial datadir is explicitly taken out of the eligible path.

Findings:

- The current initializer cannot handle the existing partial datadir: `ensure_uninitialized()` rejects `Partial` with `mariadb_init_datadir_already_initialized`.
- A blind retry is therefore not a valid recovery operation.
- A fresh empty datadir at the approved path is safer than resuming the partial one because the failure occurred after config copy but before system-table creation.
- The authoritative config already points to the approved datadir; no state file references a different datadir, and no MariaDB identity record exists.
- With state class `AlreadyProvisioned` and datadir `Empty`, `execute()` skips state provisioning and invokes only the initializer. This supports preserving `install.id`, `control.token`, `runtime.json`, and `helper.log` byte-for-byte.
- The R36 artifact is compatible with this path and would surface child exit, redacted output, OS error class/code, and final validation.
- A failed future attempt must preserve all pre/post evidence and stop. No automatic cleanup, retry, or rollback may be assumed.

This option requires explicit authorization to quarantine/preserve the current `my.ini` and make the approved datadir empty. That is a state change and is outside R38.

---

## 10. Recovery Option C analysis — new isolated installation

A new isolated installation would avoid inheriting the R34 partial datadir, but it has significant identity and artifact consequences.

- **Identity:** a new root would generate a new Install ID and token unless an explicitly authorized preservation/copy procedure were designed. It would not preserve the R16 identity by default.
- **Artifact compatibility:** `first_run_cli.rs` pins `EXPECTED_ISOLATED_ROOT` and `EXPECTED_INSTALL_ID` to the R16 root and `45f25f78443b8524`. R27/R36 binaries would reject a different root as `isolated_root_outside_policy`. A new artifact/source change and new approval would be required.
- **Protected boundaries:** R32 remains authoritative; R11/R8/XAMPP/port `3306` remain protected, and port `3313` remains the isolated target. A new root must not create or connect to protected resources.
- **Evidence and rollback:** the R34 partial state must remain unchanged as evidence. A new root could be retained or discarded only by explicit owner decision; no automatic cleanup is permitted.
- **Risk tradeoff:** cleaner datadir provenance, but new identity, new baseline evidence, and a separately approved artifact.

Option C is a fallback only if the owner does not require preservation of the R16 identity or approves the corresponding artifact/identity change. It is not authorized by R38 and was not created.

---

## 11. Recommended recovery strategy and rationale

Recommended future strategy: **Option B — controlled datadir recovery with identity preservation**, preceded by a separately authorized diagnostic rehearsal on a disposable isolated root if the owner wants a reproduction before touching R16.

Rationale:

- It preserves the approved Install ID and first-run state.
- It does not resume an unsupported `Partial` datadir.
- It uses R36's verified diagnostic channel instead of discarding evidence again.
- It keeps R32 boundaries and the R16 root intact.
- It avoids server startup, DB connection, Laravel, Worker, and migrations.
- Option A cannot proceed under the current coordinator; Option C unnecessarily changes identity and requires a new artifact/baseline.

Recovery safety design for the future authorization:

| Item | Design |
|---|---|
| Exact target identity | `C:\ApplyMate-Integration-Test\R16-Isolated`; Install ID `45f25f78443b8524`; SHA-256 `4EE369AE…F6BC0` |
| Expected pre-state | Current R34 state: four state files; datadir only `my.ini` `738` bytes hash `EE0AC614…437CD`; config hash `90A225CA…1449`; port `3313` free |
| Permitted file writes | Only after fresh owner authorization: preserve/copy evidence; explicitly quarantine the partial datadir artifact; create an empty approved datadir; write only initializer-generated datadir content and controlled evidence outside the active datadir |
| Permitted process execution | Single explicitly authorized R36 `first-run --execute` against the approved root after eligibility is restored; no other installer/server/helper process |
| Expected success state | CLI exit `0`; `execution_completed`; `state_provision=false`; `initializer=true`; `datadir=initialized`; `final_validation=datadir_verified`; `child_exit=0`; state files byte-identical |
| Expected failure state | CLI exit `7` or preflight/state conflict; stage/code preserved; diagnostic contains `child_exit`, `normal_exit`, redacted stdout/stderr, OS class/code, final validation; no cleanup or retry |
| Diagnostic evidence | CLI stdout/stderr, full `diag={...}` field, artifact hash, pre/post manifests/hashes/timestamps, port/process state, protected-resource checks |
| Stop conditions | Any Stage 0 mismatch; datadir not exactly as recorded; missing owner decision; protected resource change; port `3313` occupied; unexpected process/pipe/mutex/service; artifact mismatch; child failure; observation failure; post-verification failure; any secret exposure |
| Protected resources | R11, R8, XAMPP, port `3306`, port `3313` target boundary, R27/R36 artifacts, backups/jobs, Laravel/Worker, database connections |
| Authorization boundary | Separate explicit owner decision and fresh Stage 0 mandatory; R38 authorizes none of the writes or execution above |

No automatic cleanup or rollback is assumed. A failed future attempt must preserve evidence and stop.

---

## 12. Exact future pre-execution checks

Before any future recovery execution:

1. Re-run the complete Stage 0 gate from §2 against current state; do not reuse this report as proof of a future state.
2. Verify root canonicalization, no reparse point, and exact approved path.
3. Verify `install.id` text and SHA-256; verify size/timestamp unchanged from R34.
4. Verify `control.token` existence and safe metadata only; do not read, copy, hash for publication, or disclose its value.
5. Verify `runtime.json` exact content/hash and `helper.log` empty; verify no extra state files.
6. Verify authoritative config hash and directives; verify packaged initializer hash, PE, and version metadata.
7. Verify datadir exactly as recorded in §5 before any disposition decision.
8. Verify R36 artifact hash/PE and R27 artifact unchanged; do not rebuild or replace either.
9. Verify one port `3306` listener with current XAMPP-associated identity; verify `3313` free without connecting.
10. Verify R11/R8 hashes and inactive/protected status; verify no ApplyMate/Runtime Manager process, service, pipe, or mutex.
11. Record an explicit owner decision on preserving/quarantining the partial `my.ini` and making the approved datadir empty.
12. Capture a pre-operation evidence manifest and confirm a controlled evidence destination exists.
13. Confirm the intended command is exactly the approved R36 first-run CLI form with `--execute` and the approved root; no extra arguments.
14. Confirm no secret appears in any planned diagnostic capture surface.

Any mismatch stops the operation. Do not repair the mismatch to make the gate pass.

---

## 13. Permitted and prohibited future actions

Permitted only under a separate explicit authorization:

- Read-only revalidation and evidence capture.
- A controlled, recorded disposition of the partial datadir artifact.
- Creation of an empty approved datadir at the existing path after that disposition.
- One R36 diagnostic-enabled first-run execution against the approved root.
- Read-only post-execution verification and evidence preservation.
- Capture of redacted CLI/diagnostic output.

Prohibited by R38 and not authorized here:

- Run `first-run --execute`; retry R34; execute `mariadb-install-db.exe`.
- Start `mysqld.exe`, any MariaDB server, Laravel, or Worker.
- Connect to port `3306`, port `3313`, or any database.
- Modify `install.id`, `control.token`, `runtime.json`, `helper.log`, or the partial datadir.
- Delete, rename, clean, repair, roll back, or restore any file automatically.
- Change source code, rebuild, or replace R27/R36 artifacts.
- Run migrations, seeders, or credential/secret provisioning.
- Modify XAMPP, R11, R8, backups, jobs, services, pipes, mutexes, or Git state.
- Create a new installation root.

A future authorization must explicitly name any exception. Silence is not authorization.

---

## 14. Remaining risks and unknowns

1. The original R34 child numeric exit status and stderr are permanently unavailable.
2. The real failure cause remains unknown; no live diagnostic execution has been performed.
3. The control token's structural validity was not verified by reading it; R38 inspected metadata only.
4. Port `3306` executable path/version/hash remains unavailable under the current token; identity rests on process/parent/owner/SID/address/start metadata.
5. No full-tree digest comparison was performed; evidence is targeted and consistent with R34/R35.
6. R36 diagnostics are CLI/report strings; durable capture requires an explicit evidence procedure.
7. Abnormal termination lacks its own named category; it is represented by `normal_exit=false` and `child_exit=none`.
8. R37 used mocks; real ACL, dependency, and filesystem behavior is not reproduced.
9. Option B requires a future state change to datadir eligibility, which cannot be treated as automatic cleanup.
10. Option C requires a new artifact/baseline and changes identity; it was not performed.

These uncertainties do not justify guessing or live action.

---

## 15. Protected-resource verification

| Resource | Classification / result |
|---|---|
| R11 | `PROTECTED_AT_REST — NOT_ACTIVE`; hash unchanged; PID `15988` absent; pipes and mutex absent; not launched, opened for communication, or modified |
| R8 | Protected; hash `73CC0095…771E9` unchanged; no process; not launched or modified |
| Port `3306` | `PROTECTED_EXTERNAL_XAMPP_RESOURCE`; PID `8044`/parent `6608` identity matches R32/R34/R35; never connected, stopped, restarted, or reconfigured |
| Port `3313` | Isolated target; `0` listeners/connections; no server start or connection attempt |
| XAMPP | Untouched; observed `mysqld.exe`, `xampp-control.exe`, and `php.exe` processes were not modified or controlled |
| R16 config | Protected; hash `90A225CA…1449` unchanged |
| Packaged initializer | Protected; hash `736EF1E3…7AC4`, PE `0x8664`, version `10.11.20`; not executed |
| R27 artifact | Hash and PE unchanged; not rebuilt, replaced, or executed |
| R36 artifact | Hash and PE unchanged; not rebuilt, replaced, or executed |
| Processes/services/pipes/mutexes | No unexpected Runtime Manager, R16/R11 pipe, mutex, or matching service created or acquired |
| Git/repository state | No stage, commit, reset, stash, push, or source modification; reviewed source hashes unchanged during R38 |

---

## 16. Explicit statement that no live recovery or state modification occurred

R38 performed only read-only inspection, source/report review, and report creation. Specifically:

- No `first-run --execute`, R34 retry, initializer execution, or `mysqld.exe` start.
- No database connection, query, migration, seeder, Laravel start, or Worker start.
- No modification, deletion, rename, cleanup, rollback, or repair of any file.
- No read, copy, hash-for-publication, or disclosure of `control.token` content.
- No modification to `install.id`, `runtime.json`, `helper.log`, config, datadir, state, credentials, backups, jobs, XAMPP, R11, R8, R27, or R36.
- No pipe or mutex creation/acquisition; no service or process control.
- No source change, rebuild, artifact replacement, or Git operation.

The R34 partial installation remains exactly as found: `PARTIALLY_PROVISIONED`, not initialized, not operational, and preserved for the owner's decision.

The only file created by R38 is this assessment report.
