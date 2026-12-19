# Stage 3C-5X-P4-R39 — Controlled Datadir Recovery Authorization & Execution Plan

**Final verdict: `RECOVERY_DESIGN_REQUIRES_IMPLEMENTATION`**

Report time: `2026-11-25T15:02:16+06:00`  
Phase: planning and authorization-documentation only  
Live recovery, datadir mutation, initializer execution, and server startup: **not authorized and not performed**

This verdict is a technical readiness conclusion. It does not select an owner decision option.

---

## 1. Final verdict and technical conclusion

`RECOVERY_DESIGN_REQUIRES_IMPLEMENTATION`

Current source code does not support either proposed datadir disposition as defined:

- `B1` (reinitialize the existing partial datadir) is explicitly refused by `mariadb_init::ensure_uninitialized()`.
- `B2` (use a separate recovery datadir under the approved root) is not expressible through the pinned first-run request/CLI contract, and the authoritative config must reference the fixed `appdata\database` path.
- R39 additionally requires that existing `control.token` contents never be read; the current coordinator reads them internally via `state::load_token()` during state classification.

Therefore no live recovery plan can be execution-ready under the current implementation. The required engineering work is specified in §7. No owner option is selected here.

---

## 2. Scope and authorization boundary

R39 prepared:

- A review of historical reports and artifact records.
- An evidence-based Stage 0 planning gate from R38 evidence.
- A source-contract assessment of datadir disposition, first-run state preservation, and R36 diagnostic integration.
- A contingent six-stage future execution sequence.
- Stop conditions, protected boundaries, and required engineering work.
- A separate owner decision package.

R39 did **not**:

- Run `first-run --execute`.
- Execute `mariadb-install-db.exe` or `mysqld.exe`.
- Connect to a database or start Laravel/Worker.
- Read, copy, hash-for-publication, or disclose `control.token` contents.
- Access or mutate the R16 installation; R38 evidence was preferred.
- Modify source, config, state, datadir, artifacts, backups, jobs, XAMPP, R11/R8, or Git state.

---

## 3. Historical record and artifact verification

Read-only verification was performed on the historical records and artifacts. Hashes were recomputed; binaries were not executed.

| Record | Length | SHA-256 |
|---|---:|---|
| R34 report | `13,343` | `90E59F9D69D636CA2171D3737341525E5EBE296C206F9AB202FD03DA646E8174` |
| R35 report | `17,899` | `656BB69D0716C6B408359D8DFE091DDA472F25371B9B038C566C7689351BC60D` |
| R36 report | `15,534` | `F5BB9041AD2ACA51375C0730E0C935BD8B49071F974B8B71D151AC93CC7BF844` |
| R37 report | `17,662` | `E9443E248486CD257622EFA44C30997CE7881E0CF94135F8CE5DD218A04DB3BF` |
| R38 report | `24,355` | `DB3F4747A0AEE50491681E893E4F358D70FCF19874F51C9B0541755F6ED9468A` |
| R32 baseline | `9,746` | `BDEE38C68ADD33AAF20077DCE9D39813A52227625678DE565060268741CBE530` |

Artifact records:

| Artifact | Length | SHA-256 | PE |
|---|---:|---|---|
| R27 historical artifact | `4,088,832` | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` | `0x8664` |
| R36 diagnostic artifact | `4,135,424` | `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1` | `0x8664` |

Reviewed source hashes were unchanged during R39:

| Source | SHA-256 |
|---|---|
| `src/diagnostics.rs` | `320F171ACB0500C5C280E024320FFCDC01BB53F35189463247EB639A5D4F1F09` |
| `src/mariadb_init.rs` | `F549EDA06300826E6956CC8688905DAD9491515C909AFE624EACF0A285B60A5B` |
| `src/first_run.rs` | `4E54BE0F1FC2BF90CB8654BE8EB8205BB85FECEFB00233771824BEC805B7B579` |
| `src/first_run_cli.rs` | `67B4D741A89D738792D8F30B5697769B72791CC88CE1768AF01CDF86BC86D1BA` |
| `src/state.rs` | `FCA8DB77E2FE78C14EFB2374F0451B8B20C2435CA3BB4B0117419EA7B8D972B2` |
| `src/lib.rs` | `D4034F73E8253BD088F1C1CF0F5FCFAB45D6AA9C43569D9BFFF5CEFB967495D8` |

Historical conclusions were not re-inferred beyond the reports: R34 remained `PARTIAL`/`PARTIALLY_PROVISIONED`; R35 could not recover the original cause; R36/R37 passed offline diagnostic implementation and integration; R38 found the installation preserved and presented Option B for owner decision.

---

## 4. Stage 0 — read-only planning gate

R39 used R38's fresh read-only evidence rather than re-inspecting R16. No live revalidation was performed.

| # | Gate | Evidence basis | Result |
|---:|---|---|---|
| 1 | Approved R16 identity | R38 §2/§3 | Root canonical; Install ID `45f25f78443b8524`; file SHA-256 `4EE369AE…F6BC0` |
| 2 | R34 partial classification | R38 §5 | Datadir `PARTIAL`; only `my.ini` `738` bytes; no verified system/storage/upgrade markers |
| 3 | Install ID preservation contract | `state.rs` / `first_run.rs` review | `PreserveExisting` policy; existing ID validated, not rewritten |
| 4 | First-run state validation | `first_run.rs` review | Complete state bundle is `AlreadyProvisioned`; partial datadir forces `PartiallyProvisioned`; execution short-circuits |
| 5 | R23 initializer behavior | `mariadb_init.rs` review | Fixed config/datadir/port args; partial datadir refused before process launch |
| 6 | R36 diagnostics/redaction | `diagnostics.rs`, R36 §5–9 | Bounded, redacted, structured diagnostics; child/CLI exit codes separated |
| 7 | R37 offline integration | R37 §13/§14 | `10` harness tests, `767` full-suite tests, all passed |
| 8 | R32 protected baseline | R32 §2/§4; R38 §2/§15 | R11/R8/XAMPP/port boundaries authoritative and unchanged at R38 |

`control.token` was not accessed during R39.

---

## 5. Source contract review relevant to recovery

### 5.1 First-run request is path-pinned

`FirstRunRequest::for_isolated_root()` derives exactly:

- state: `<root>\state`
- config: `<root>\appdata\mariadb\my.ini`
- datadir: `<root>\appdata\database`
- install: `<root>\install`

`first_run::validate_request()` then compares each derived path to the request path and rejects `isolated_layout_conflict` on mismatch. The CLI additionally pins the root to `C:\ApplyMate-Integration-Test\R16-Isolated` and the Install ID to `45f25f78443b8524`.

Consequence: a different datadir path cannot be selected through the production R27/R36 CLI.

### 5.2 State classification and token read

`classify_state()` calls `state::load_token()` when `control.token` exists. That function opens and parses the token record. It does not print the secret, but it does **read** the contents.

Consequence: the unmodified coordinator cannot satisfy R39's requirement that existing token contents never be read.

`runtime.json` is compared to the exact constant `{"schema":1,"runtime_state":"stopped"}\n`. First-run execution does not persist an “initialized” marker; success is represented by transient `FirstRunStatus::InitializationCompleted` and CLI output.

### 5.3 Initializer eligibility and bounds

`mariadb_init::preflight_initialization()` validates layout, config, artifact, and datadir eligibility before process launch. `ensure_uninitialized()` returns `DataDirAlreadyInitialized` for both `Partial` and `Initialized`. `build_args()` emits only:

```text
--config=<approved appdata/mariadb/my.ini>
--datadir=<approved appdata/database>
--port=3313
```

No shell, environment mutation, or `current_dir()` is used.

### 5.4 Diagnostics

R36 diagnostics carry timestamp, operation, redacted executable identity, pinned hash, category, child exit, normal-exit flag, bounded stdout/stderr, OS error class/code, and final validation. Redaction and truncation occur at diagnostic construction. Child `child_exit` is distinct from CLI `cli_exit`.

---

## 6. Recovery Design A — datadir disposition

### 6.1 Option B1 — reinitialize existing partial datadir

| Question | Evidence-based determination |
|---|---|
| Does the initializer explicitly support an existing partial datadir? | **No.** `ensure_uninitialized()` maps `DataDirClass::Partial` to `InitError::DataDirAlreadyInitialized` before any process launch. |
| Is existing `my.ini` preserved, rewritten, or replaced? | In the current code path, none: initialization does not start. R34 evidence shows the packaged initializer wrote the config copy when the datadir was empty; behavior on a partial datadir is not established. |
| Can initialization safely continue from observed state? | No evidence establishes this. The source intentionally refuses the state. |
| Could pre-existing files cause inconsistent initialization? | Possible; the refusal is the documented safety boundary. Do not guess past it. |
| Documented refusal/overwrite behavior? | Refusal: `mariadb_init_datadir_already_initialized`. No overwrite policy for `Partial` exists. |
| Can the operation be bounded to the approved datadir? | The normal command is bounded, but B1 cannot launch because eligibility fails. |

**B1 support status:** not supported by current source. It requires implementation and explicit evidence handling before any execution.

### 6.2 Option B2 — separate recovery datadir

| Question | Evidence-based determination |
|---|---|
| Required configuration changes | Authoritative `my.ini` `datadir=` would have to reference the recovery path, or a separate approved config/selection mechanism would be needed. Current `validate_config()` requires config `datadir` to equal the request datadir. |
| Required path validation | New code must enforce containment under `<root>\appdata`, reject traversal and reparse points, and reject any path outside the approved R16 root. |
| Runtime configuration reference | No current state file references a datadir; `runtime.json` only records `stopped`. Config is the only current reference and is pinned to `appdata\database`. |
| Can the existing partial datadir remain preserved? | Conceptually yes, but current first-run cannot target another datadir while leaving `appdata\database` untouched. |
| Do first-run state/coordinator contracts support it? | **No.** `validate_request()` pins `data_dir` to `appdata\database`, and the CLI pins the root/Install ID. |
| Additional implementation work? | Yes: recovery command/seam, target-path policy, config binding, state-preservation path, post-verification for the selected target, and offline tests. |

**B2 support status:** not supported by current source. It requires implementation.

### 6.3 Technical conclusion

No current-source-supported datadir disposition exists as defined. Required engineering work is specified in §7. This conclusion does not choose between B1, B2, or further engineering for the owner; it records the implementation gap.

---

## 7. Required engineering work before any execution

The following must be completed offline, tested, and separately approved before a live recovery phase:

1. **Datadir disposition policy**
   - For B1: define exactly how a `Partial` datadir may be admitted, how the existing `my.ini` is preserved/quarantined/replaced, and what evidence proves no inconsistent state is reused.
   - For B2: define an explicitly authorized recovery datadir parameter or command, enforce containment under `<root>\appdata`, reject traversal/reparse points, and bind the selected config/datadir pair without allowing arbitrary paths.

2. **Token non-read seam**
   - Replace or bypass `state::load_token()` for recovery state classification with a metadata-only validation path that does not open `control.token` contents.
   - Preserve the token file byte-for-byte and never print or hash its value for publication.

3. **State transition contract**
   - Document persistent versus transient states.
   - Keep `runtime.json` unchanged until validation succeeds.
   - Do not write any “initialized” marker from child exit alone.
   - Ensure failures leave existing state files intact.

4. **Diagnostic evidence contract**
   - Emit `diag_present=true|false` and a missing-reason field when no diagnostic exists; do not rely on silent omission.
   - Preserve `cli_exit` and `child_exit` as separate fields.
   - Keep redaction and 4096-byte-per-stream bounds.
   - Define a controlled evidence file format for stdout/stderr, truncation flags, OS class/code, final validation, and artifact hash.

5. **Post-verification target binding**
   - Validate the selected datadir using the existing marker rules: config copy, system tables, and storage/upgrade/performance marker.
   - Verify no writes occurred outside the approved root.

6. **Offline test coverage**
   - Mock initializer success/failure for B1 and B2 variants.
   - Prove Install ID/token/runtime/log byte preservation.
   - Prove token contents are never opened.
   - Prove spawn, nonzero exit, abnormal termination, observation failure, truncation, redaction, and missing-diagnostic reporting.
   - Prove path containment and reparse rejection.
   - Do not test against live R16.

Per R39 §13, planning stops here. No implementation was performed.

---

## 8. Recovery Design B — first-run state preservation

### 8.1 Preservation requirements

| File | Requirement | Current-source status |
|---|---|---|
| `install.id` | Byte-for-byte unchanged | Supported by `PreserveExisting`; CLI also pins expected ID |
| `control.token` | Not regenerated; contents never read or printed | Not fully supported: current `classify_state()` reads it internally via `load_token()` |
| `runtime.json` | Consistent identity/state; no false initialized marker | Current exact `stopped` value is preserved and not falsely changed; persistent “initialized” semantics are not defined by first-run |
| `helper.log` | Preserved | Current code does not rewrite it when state is already complete |

### 8.2 Expected state transitions

Current state before recovery:

- Persistent state class: `AlreadyProvisioned` (all four guard files).
- Coordinator preflight state: `PartiallyProvisioned` (datadir `Partial`).
- Persistent runtime value: `stopped`.
- MariaDB identity record: absent/deferred.

Unmodified coordinator behavior:

- `execute()` returns the `PartiallyProvisioned` status unchanged.
- CLI exit `5` (`state_conflict`).
- No state write, no initializer launch.

Required future recovery transition after implementation and authorization:

1. `PartiallyProvisioned` → recovery eligibility after the selected datadir disposition is validated.
2. Recovery eligibility → `InitializationCompleted` only after initializer success **and** datadir verification.
3. Persistent `runtime.json` remains `stopped` until separately authorized runtime startup; no false initialization marker.
4. On failure: no persistent invalidation, no credential regeneration, no deletion; transient status records the failure and diagnostics are preserved.

Failure must not silently invalidate prior state. The engineering change must make this explicit.

---

## 9. Recovery Design C — R36 diagnostic integration

The future evidence package must capture all of the following:

| Required evidence | R36 source field / rule |
|---|---|
| Initializer executable identity | `executable`, `exe_sha256` |
| Operation timestamp | `ts_ms`, `operation=mariadb_initialize_datadir` |
| Exact approved arguments | `build_args()`; record the three fixed flags in evidence |
| Process launch result | `category=process_spawn_failed` when spawn fails; otherwise launched |
| Actual child exit status | `child_exit=<integer>` or `child_exit=none`; never CLI-derived |
| Runtime Manager CLI exit status | `cli_exit=<integer>` from `FirstRunOutcome.exit_code` |
| Sanitized stdout | `stdout`, `stdout_bytes`, `stdout_truncated`, `invalid_stdout_utf8` |
| Sanitized stderr | `stderr`, `stderr_bytes`, `stderr_truncated`, `invalid_stderr_utf8` |
| Truncation indicators | explicit `*_truncated` and original byte counts |
| OS error classification | `os_error`, `os_code`; raw OS message not retained |
| Datadir validation result | `final_validation` plus post-run datadir class |

Requirements:

- `child_exit` and `cli_exit` remain distinct.
- Spawn and observation failures report `child_exit=none`.
- Redaction occurs before display/persistence.
- Output remains bounded at 4096 bytes per stream.
- Missing diagnostic must be explicit (`diag_present=false` plus reason) in the future implementation; current silent omission is a gap.
- Secret values must never appear in evidence or reports.

The initializer was not executed during R39.

---

## 10. Contingent future recovery execution sequence

Every stage below requires separate authorization. Stage 4 requires a further explicit execution authorization after the engineering gap is closed.

### Stage 1 — Fresh identity gate

Before any action:

1. Verify R16 root, canonical path, and no reparse point.
2. Verify Install ID text and SHA-256.
3. Verify R36 artifact hash/PE or separately approved successor hash/PE.
4. Verify R27 artifact unchanged.
5. Verify current R32 protected baseline.
6. Verify port `3306` listener identity by current metadata; do not connect.
7. Verify port `3313` availability without connecting.
8. Verify R11/R8 hashes and inactive/protected status.
9. Verify current partial datadir contents and state metadata from a fresh read-only snapshot.
10. Do not read `control.token` contents.

### Stage 2 — Recovery target validation

1. Resolve the selected strategy from the owner decision.
2. Resolve all paths under the approved R16 root.
3. Reject traversal, unexpected reparse points, and foreign paths.
4. Verify config references the selected recovery target after implementation.
5. Verify no unrelated datadir can be selected.
6. Confirm the existing partial datadir evidence is preserved according to the selected strategy.

### Stage 3 — Explicit recovery authorization

Require a written owner decision covering:

- selected datadir strategy;
- exact target path;
- allowed files to be created, moved, or modified;
- approved initializer artifact;
- approved command and arguments;
- expected resulting state;
- stop conditions;
- separate permissions for file modification, initializer execution, MariaDB startup, Laravel startup, and Worker startup.

### Stage 4 — Authorized initialization

Only after all prior stages pass and implementation is approved:

1. Run the approved initializer exactly once.
2. Preserve `install.id`, `control.token`, `runtime.json`, and `helper.log`.
3. Capture full R36 diagnostic evidence.
4. Stop on any unexpected failure.
5. Do not automatically retry, clean up, or roll back.

### Stage 5 — Post-initialization validation

Verify:

- required MariaDB system tables exist;
- expected storage/upgrade/performance structures exist;
- datadir classification succeeds under the selected target;
- runtime state accurately reflects what was validated;
- Install ID remains unchanged;
- token remains protected and unregenerated;
- no writes occurred outside the approved root.

A successful child exit code alone is insufficient.

### Stage 6 — Final recovery acceptance

Classify the resulting state accurately from evidence. Do not automatically start MariaDB, Laravel, or Worker. Do not connect to a database. Preserve evidence and await a separate owner decision for any live runtime phase.

---

## 11. Failure and stop conditions

Stop immediately if any of the following occurs:

| Condition | Required action |
|---|---|
| Install ID mismatch | Stop; preserve evidence |
| Artifact hash/PE mismatch | Stop; do not execute |
| Unexpected port or process identity | Stop; do not interact |
| Invalid configuration or path containment failure | Stop; do not modify config |
| Datadir content mismatch | Stop; do not repair |
| Spawn failure | Stop; record diagnostic, no child code |
| Nonzero child exit | Stop; record child/CLI codes separately |
| Abnormal termination | Stop; record `normal_exit=false`, `child_exit=none` |
| Observation failure | Stop; record category, no child code |
| Post-initialization validation failure | Stop; preserve partial state |
| Write outside approved root | Stop; preserve evidence and report boundary breach |
| Unexpected credential/state mutation | Stop; preserve evidence; do not regenerate |

On any failure:

1. Stop immediately.
2. Do not retry automatically.
3. Do not delete partial state.
4. Do not regenerate credentials.
5. Do not automatically roll back.
6. Preserve evidence.
7. Verify protected resources remain untouched.

---

## 12. Protected boundaries

R32 remains authoritative.

| Resource | Boundary |
|---|---|
| R11 | `PROTECTED_AT_REST — NOT_ACTIVE`; do not launch, terminate, or contact |
| R8 | Protected; do not launch, terminate, modify, or contact |
| Port `3306` | `PROTECTED_EXTERNAL_XAMPP_RESOURCE`; do not connect, stop, restart, or reconfigure |
| Port `3313` | Isolated MariaDB target; no connection and no server start under R39 |
| XAMPP | External and outside ApplyMate control |
| R27/R36 artifacts | Protected records; do not rebuild, replace, patch, or execute under R39 |
| Backups/jobs | Protected; do not modify |
| Git | No stage, commit, reset, stash, push, or source modification |

---

## 13. Owner decision dependency and prohibited operations

R39 does not authorize:

- datadir initialization;
- datadir cleanup or replacement;
- credential changes;
- runtime state changes;
- first-run retry;
- MariaDB server startup;
- database connections;
- Laravel startup;
- Worker startup;
- creation of a recovery datadir;
- modification of any installation file.

A separate owner decision must approve the strategy. A further explicit execution authorization and fresh Stage 0 gate are required before any live recovery operation.

The owner decision package is:

`project-management/reports/Stage-3C-5X-P4-R39-Recovery-Owner-Decision.md`

---

## 14. Explicit no-execution statement

R39 was planning and documentation only.

- No historical report, artifact, installation file, state file, credential, or datadir was modified.
- No binary was executed.
- No `control.token` content was read or disclosed.
- No database, service, server, Laravel, or Worker process was started or contacted.
- No cleanup, rollback, retry, or recovery was attempted.

The R34 partial installation remains exactly as found and is preserved for owner decision.
