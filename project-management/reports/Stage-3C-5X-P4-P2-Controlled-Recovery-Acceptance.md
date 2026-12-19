# Stage 3C / 5X / P4 / Prompt 2 — Controlled Recovery Acceptance

**Status:** `OWNER_DECISION_PENDING`

**Report verdict:** `OWNER_DECISION_PENDING`

**Owner strategy decision:** **blank — no B1, B2, or B3 option has been selected by this report or by the owner.**

**Recommendation:** B1 is the evidence-supported recovery candidate, but this recommendation is **not** a selection and **not** execution authorization. If the owner does not explicitly approve the B1 file operation and one initializer execution, the safe decision is B3.

---

## 1. Scope of Prompt 2

This Prompt 2 performed a fresh, read-only assessment and prepared an owner decision package only. It did **not** perform live recovery.

Reviewed before assessment:

- `project-management/baselines/ApplyMate-Protected-Baseline-R32.md`
- `Stage-3C-5X-P4-R34-Reauthorized-Live-First-Run-Provisioning-Acceptance.md`
- `Stage-3C-5X-P4-R35-MariaDB-Initialization-Failure-Diagnosis-Partial-State-Assessment.md`
- `Stage-3C-5X-P4-R36-MariaDB-Initializer-Diagnostic-Preservation-Exit-Code-Reporting.md`
- `Stage-3C-5X-P4-R37-Offline-Initializer-Failure-Path-Acceptance.md`
- `Stage-3C-5X-P4-R38-R34-Partial-State-Recovery-Assessment-Recovery-Strategy.md`
- `Stage-3C-5X-P4-R39-Controlled-Datadir-Recovery-Authorization-Execution-Plan.md`
- `Stage-3C-5X-P4-R39-Recovery-Owner-Decision.md`
- `Stage-3C-5X-P4-R40-Offline-Recovery-Engineering.md`

Current implementation and tests reviewed:

- `runtime-manager/src/state.rs`
- `runtime-manager/src/recovery.rs`
- `runtime-manager/src/mariadb_init.rs`
- `runtime-manager/src/first_run.rs`
- `runtime-manager/src/first_run_cli.rs`
- `runtime-manager/src/main.rs`
- `runtime-manager/tests/recovery.rs`

The source hashes matched the R40 report for the R40-touched files. R40 test evidence was reused; tests were not repeated because no regression or blocker was identified.

---

## 2. Operations explicitly not performed

Prompt 2 did not:

- write to, copy into, rename, delete, clean, repair, or roll back any R16 file;
- run `first-run --execute`, the initializer, `mysqld.exe`, or any recovery executable;
- execute the R27 or R36 artifact;
- start MariaDB, Laravel, the Python Worker, any service, or any ApplyMate helper;
- connect to port `3306`, port `3313`, or any database;
- stop, restart, reconfigure, or otherwise control the protected XAMPP port `3306` listener;
- launch, attach to, or communicate with R11;
- modify R8, XAMPP, backups, protected jobs, R27, R36, or any protected resource;
- read, print, copy, hash, or expose `control.token` contents;
- perform Git stage, commit, reset, stash, push, or history changes;
- modify unrelated source, tests, or existing reports;
- create another planning phase.

The only new artifact is this report.

---

## 3. Fresh Stage 0 read-only assessment — PASS against expected R34 partial state

All checks below were read-only. Metadata was used for `control.token`; its contents were never opened.

### 3.1 Identity and path

| Check | Result |
|---|---|
| Snapshot | `2026-11-25T09:41:20Z` identity/files; `2026-11-25T09:41:29Z` process/network |
| Approved root | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Root exists / reparse | Exists; not a reparse point |
| Reparse points under root | `0` |
| Install ID text | `install_id=45f25f78443b8524` |
| `install.id` size / SHA-256 | `28` bytes; `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Result | **PASS** — matches approved R16 identity |

R32 described R16 as unprovisioned; the current expected baseline for this recovery decision is the later R34 partial state, not the stale R32 unprovisioned state. No unexpected divergence from R34/R38/R40 was found.

### 3.2 First-run state guard files

| File | Metadata / evidence |
|---|---|
| `state\control.token` | Present; `138` bytes; contents, copy, and hash deliberately withheld |
| `state\install.id` | `28` bytes; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| `state\runtime.json` | `39` bytes; SHA-256 `BAE98A593F4E2C263DF3F8F06ABD9192C72EA90C23543893CD89CBF986F3324F` |
| `state\helper.log` | `0` bytes; SHA-256 `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| Extra state files | None observed |

Classification is consistent with the preservable four-file bundle expected after R34.

### 3.3 Configurations

| File | Result |
|---|---|
| Authoritative `appdata\mariadb\my.ini` | `623` bytes; SHA-256 `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449`; no sensitive directives |
| Authoritative bindings | `bind-address=127.0.0.1`; `port=3313`; `basedir=C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb`; `datadir=C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| Datadir copy `appdata\database\my.ini` | `738` bytes; SHA-256 `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD`; no sensitive directives |
| Datadir copy bindings | Loopback, port `3313`, approved basedir/default datadir, and normalized `datadir=//?/C:/ApplyMate-Integration-Test/R16-Isolated/appdata/database` |
| Result | **PASS** — both configs remain as recorded by R34/R38; authoritative protected config unchanged |

### 3.4 Datadir classification

`C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\` contains exactly one item:

| Item | Evidence |
|---|---|
| `my.ini` | File; `738` bytes; SHA-256 `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD` |
| `mysql\` system tables | Absent |
| `performance_schema\` | Absent |
| `aria_log_control`, `ibdata1`, `ib_logfile0` | Absent |
| `mariadb_upgrade_info`, `mysql_upgrade_info` | Absent |
| Other entries | None |

Classification: **`PARTIAL`**. This exactly matches R34/R35/R38 and is not a successful initialization.

### 3.5 Artifact identity and architecture

| Artifact | Size | SHA-256 | PE | Result |
|---|---:|---|---|---|
| R27 `applymate-runtime-manager.exe` | `4,088,832` | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` | `0x8664` | PASS |
| R36 `applymate-runtime-manager.exe` | `4,135,424` | `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1` | `0x8664` | PASS |
| Packaged `mariadb-install-db.exe` | `4,271,104` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `0x8664` | PASS |
| `mysql_config.pl` version line | — | `my $version = '10.11.20';` | — | PASS |

No artifact was rebuilt, patched, replaced, or executed.

### 3.6 Protected-resource and runtime environment

| Check | Result |
|---|---|
| Port `3306` | One `Listen` on `::`; PID `8044`, `mysqld.exe`; parent PID `6608`, `xampp-control.exe`; owner `OFFICE-DESKTOP\Admin`; process path/hash unavailable under current token; unchanged protected XAMPP-associated identity; not contacted or controlled |
| Port `3313` | `0` listeners/connections |
| R11 | Hash `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`; historical PID `15988` absent; no ApplyMate pipes; mutex absent |
| R8 | Hash `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9`; no R8/ApplyMate helper process |
| Matching services | None named or displayed as ApplyMate, MariaDB, or MySQL |
| Observed processes | XAMPP `xampp-control.exe`, `mysqld.exe`, and two `php.exe`; observed only, not modified or controlled |
| Git state | Read only; broad pre-existing uncommitted/untracked work remains; no Git mutation performed |

### 3.7 Stage 0 conclusion

**Stage 0 PASS:** the live state still matches the expected R34 partial state. This pass is read-only evidence only; it does not approve or initiate recovery.

---

## 4. Current source support after R40

- `state::classify_recovery_state()` classifies the four guard files through metadata. `control.token` is represented only by presence and byte length; it is not opened by recovery classification.
- `recovery::RecoveryStrategy` contains exactly two explicit variants: B1 `ReinitializeExistingPartial` and B2 `SeparateRecoveryDataDir`. There is no `Default`.
- `recovery::validate_target()` is read-only and enforces approved-root containment, traversal rejection, foreign-path rejection, reparse-chain rejection, config-path pinning, and config/datadir binding checks.
- `recovery::evaluate_eligibility()` returns only `Conditional` for eligible B1/B2 evidence. It never authorizes writes or process execution.
- `mariadb_init::classify_data_dir()` requires a config copy, system tables, and a storage/performance/upgrade marker before `Initialized`; a lone `my.ini` is `Partial`.
- `mariadb_init::ensure_uninitialized()` still refuses `Partial` with `mariadb_init_datadir_already_initialized` before spawning the initializer.
- `first_run_cli` and `main.rs` expose `first-run` preflight/`--execute`, but no recovery strategy flag or live recovery command. `--recovery-strategy` is rejected as `unknown_argument`.
- `runtime-manager/tests/recovery.rs` proves metadata-only token handling, path/target safety, conditional-only eligibility, R36 diagnostic redaction/bounds/exit separation, and absence of a live CLI recovery route.

Consequence: B1 can use the existing first-run CLI **only after** an explicitly authorized file operation makes the default datadir empty. B2 has offline library evidence only and cannot be executed through the pinned R36 CLI without further implementation and a protected configuration change.

---

## 5. B1 / B2 / B3 comparison

| Criterion | B1 — existing partial datadir | B2 — separate recovery datadir | B3 — require further engineering |
|---|---|---|---|
| Meaning / exact target | Reinitialize the approved default datadir `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\` | Initialize a new bounded target such as `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\recovery-20261125\`; current live target name not approved | No recovery target; R34 state remains untouched |
| Technical feasibility after R40 | Conditional. Normal initializer refuses `Partial`; after an authorized quarantine of the single `my.ini`, the datadir becomes `Empty` and the existing R36 CLI can run once | Not executable with the pinned R36 CLI. R40 provides read-only library eligibility only; no live route. Config must also bind the new target | Available immediately as a no-recovery decision |
| File operations required | Create an evidence directory if absent; move the one `738`-byte datadir config copy out of the active datadir; initializer then writes only inside `appdata\database` | Create the recovery datadir; modify protected authoritative config `datadir=` to the recovery path; leave default partial datadir untouched; needs new live execution seam | None |
| `my.ini` disposition | Preserve/quarantine `appdata\database\my.ini` at an exact evidence path; do not delete it; leave authoritative `appdata\mariadb\my.ini` byte-for-byte unchanged | Authoritative `appdata\mariadb\my.ini` must be changed, conflicting with R32 “Do not modify”; existing default datadir copy can remain | No disposition; all files unchanged |
| Install ID / first-run state preservation | Four guard files remain unchanged; token metadata only; Install ID pinned by CLI | Same design requirement, but R40 has no live path to prove it on the selected target | Preserved by doing nothing |
| Protected-boundary risk | Lowest: protected authoritative config unchanged; evidence operation remains inside approved root | High: modifies protected R16 config and leaves nonstandard datadir binding while the original partial datadir remains | None |
| Principal risk | R34 evidence is altered by moving `my.ini`; original failure cause remains unknown; no retry or rollback is available | Protected config violation, extra engineering/artifact, no live route, stale default partial datadir, more validation surface | Partial installation remains unresolved |
| Validation | Stage 0 repeat; evidence hash before/after move; empty default datadir; one R36 execution; R36 diagnostic; post-init markers and guard-file hashes | Would require target path/config binding validation before implementation; no pinned live executable can do this now | Stage 0 only; no post-initialization validation |
| Failure behavior | Stop; preserve evidence; no retry, cleanup, or rollback; separate CLI/child exits; redacted bounded diagnostics | Same required behavior, but unreachable under current CLI | No operation, no failure path |
| Current authorization | Not approved | Not approved | Not approved |

---

## 6. Evidence-based recommendation — B1, conditional and not selected

**Recommended candidate:** **B1 — existing partial datadir**, conditional on the owner explicitly approving every item in §8.

Rationale:

1. Stage 0 confirms the partial datadir contains only the `738`-byte config copy; there are no system tables, storage-engine files, upgrade markers, or unexpected entries.
2. R34/R35/R38 support the conclusion that the failure occurred after config copy but before system-table creation.
3. B1 keeps the protected authoritative `appdata\mariadb\my.ini` unchanged at hash `90A225CA…1449`.
4. B1 can use the already pinned R36 artifact and existing `first-run --execute` route after the datadir is made empty.
5. B2 would require modifying a config that R32 marks protected and would require implementation/artifact work beyond R40; it is therefore not executable under the current approvals.
6. B3 remains the safe outcome if the owner does not approve the B1 file operation and one initializer execution.

This is a recommendation only. It does **not** select B1, does **not** authorize any file write, and does **not** authorize initializer execution.

### 6.1 Proposed exact B1 approval values

If the owner chooses B1, the exact values requiring explicit approval are:

| Item | Proposed exact value |
|---|---|
| Recovery target | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\` |
| Evidence directory | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\evidence\` |
| Exact evidence file | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\evidence\R34-partial-database-my.ini` |
| Permitted file operations | If the evidence file does not exist, create the evidence directory; move `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\my.ini` to the exact evidence file path; allow initializer-generated writes only under `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\` |
| `my.ini` disposition | Preserve/quarantine the datadir config copy at the exact evidence path; do not delete it; leave `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini` unchanged |
| Initializer artifact | `C:\Users\Admin\AppData\Local\Temp\opencode\r36-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe`; SHA-256 `1CCD12D4499D736D3982A0B109F62EC4CFC8085733D3FF946F808599ECF945D1` |
| Exact command | `applymate-runtime-manager.exe first-run --isolated-root C:\ApplyMate-Integration-Test\R16-Isolated --execute` from the R36 artifact directory, with no other arguments |
| Attempt limit | One execution; no automatic retry |
| Post-initialization validation | Only if explicitly approved; read-only verification of state files, config, datadir markers, diagnostics, and protected resources |

### 6.2 Proposed B1 validation sequence after approval

1. Repeat the full Stage 0 gate; stop on any mismatch.
2. Verify the evidence file path does not already exist and has no reparse component.
3. Record the datadir `my.ini` metadata and hash `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD`.
4. Perform only the approved move; verify the source datadir is empty and the evidence file hash is unchanged.
5. Verify authoritative config hash `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` is unchanged.
6. Execute the approved R36 command exactly once.
7. Capture CLI stdout/stderr and the full redacted `diag={...}` field; keep `cli_exit` and `child_exit` separate.
8. Expect CLI exit `0`, `execution_completed`, `state_provision=false`, `initializer=true`, `datadir=initialized`, `final_validation=datadir_verified`, and `child_exit=0`.
9. Verify the datadir contains a config copy, `mysql\`, and at least one storage/performance/upgrade marker.
10. Verify `install.id` hash, `control.token` metadata only, `runtime.json` hash, `helper.log` empty hash, config hash, protected hashes, port identities, processes, pipes, and mutexes.
11. Report `PASS` only if every acceptance condition in §7 is satisfied.

### 6.3 Failure behavior for any approved attempt

- Stop immediately on Stage 0 mismatch, path/config conflict, unexpected file, protected-resource change, port/process/pipe/mutex change, token-access requirement, artifact mismatch, spawn failure, abnormal termination, nonzero child exit, missing diagnostic, diagnostic observation failure, or post-verification failure.
- Do not retry automatically.
- Do not delete, rename, clean, repair, roll back, or restore anything automatically.
- Preserve all pre/post evidence and report the actual partial/failed result.
- Do not start MariaDB, connect to a database, start Laravel, or start a Worker.

---

## 7. Acceptance conditions for a future PASS

A future report may declare `PASS` only if **all** of the following are true:

- [ ] Owner explicitly approved B1, B2, or B3 and every independent boundary.
- [ ] A fresh Stage 0 gate was repeated immediately before execution and passed.
- [ ] The approved strategy was implemented exactly as authorized.
- [ ] Install ID remains `45f25f78443b8524` with SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0`.
- [ ] `control.token` contents were never read, printed, copied, or hashed for publication.
- [ ] `runtime.json` and `helper.log` remain byte-for-byte unchanged.
- [ ] The approved datadir is validated as `Initialized` using the existing marker rules.
- [ ] R36 structured redacted diagnostics are preserved, bounded, and distinguish CLI exit from child exit.
- [ ] Protected resources remain untouched.
- [ ] Post-recovery integrity verification passes.
- [ ] No unauthorized application, server, database, Laravel, Worker, or protected helper process was started.

Current result: none of the execution-dependent acceptance conditions has been attempted; verdict remains `OWNER_DECISION_PENDING`.

---

## 8. Mandatory owner approval gate

Present the recommendation and ask the owner to explicitly approve: 1. B1, B2, or B3. 2. Exact recovery target. 3. Exact permitted file modifications. 4. Exact `my.ini` disposition. 5. Whether initializer execution is authorized. 6. Whether post-initialization validation is authorized.

Do not continue to live recovery until the owner has explicitly approved these items. A strategy recommendation is not execution authorization.

Owner approval record:

- Strategy: ____________________________________________________________
- Exact recovery target: _______________________________________________
- Exact permitted file modifications: __________________________________
- Exact `my.ini` disposition: _________________________________________
- Initializer execution authorized: ____________________________________
- Post-initialization validation authorized: ___________________________
- Owner name / date-time / signature: __________________________________

---

## 9. Conclusion

The R34 partial state remains intact and Stage 0 passes against the expected partial-state baseline. R40 closed the offline engineering gaps required for evidence-based evaluation, but it did not create a live recovery route and did not select a strategy.

The owner must now explicitly decide B1, B2, or B3 and approve all six independent boundaries in §8. Until then, no live recovery, file disposition, initializer execution, post-initialization validation, MariaDB startup, Laravel startup, Worker startup, database connection, protected-resource change, retry, cleanup, or rollback is authorized.
