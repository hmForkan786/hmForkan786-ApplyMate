# Stage 3C-5X-P4-R40 — Offline Recovery Engineering Evidence

**Final verdict: `RECOVERY_DESIGN_STILL_REQUIRES_OWNER_DECISION`**

Prepared: `2026-11-25T15:34:26.1606036+06:00`  
Phase: offline source engineering and test evidence only  
Live recovery authorization: **not granted by this report**  
R39 owner decision status: **blank; no B1/B2/B3 option selected**

Companion documents:

- `project-management/reports/Stage-3C-5X-P4-R39-Controlled-Datadir-Recovery-Authorization-Execution-Plan.md`
- `project-management/reports/Stage-3C-5X-P4-R39-Recovery-Owner-Decision.md`
- `project-management/baselines/ApplyMate-Protected-Baseline-R32.md`

---

## 1. Verdict rationale

R40 closed the identified **source-level implementation gaps** using offline fixtures and mocked seams:

- recovery state classification is metadata-only and no longer calls `state::load_token()`;
- datadir state is separated from recovery eligibility;
- B1 and B2 are represented only as explicit, caller-supplied strategies — no default and no live CLI route;
- the alternative datadir is a bounded, typed name derived beneath the approved isolated `appdata` root;
- path containment, traversal, foreign-path, `my.ini` binding, and reparse-chain rejection are validated read-only;
- R36 diagnostic guarantees are preserved and missing diagnostics are now explicit.

However, R39/R40 still contain a blank owner decision. B1 `my.ini` disposition, B2 target selection, exact file-level permissions, execution authorization, and fresh Stage 0 remain separate owner gates. Therefore this report does **not** declare the installation recovered or the recovery execution-ready.

Offline engineering acceptance itself is `PASS`: all focused and full Rust tests and formatting checks passed.

---

## 2. Strict offline boundary confirmation

No live or protected operation was performed during R40:

| Boundary | R40 status |
|---|---|
| R16 installation access | **Not performed** |
| `control.token` contents read/hash/printed/copied | **Not performed; prohibited by design** |
| R34 datadir mutation | **Not performed** |
| Initializer execution | **Not performed** |
| MariaDB/Laravel/Worker/server startup | **Not performed** |
| Database connection on `3306`/`3313` | **Not performed** |
| R11/R8/XAMPP/protected-resource interaction | **Not performed** |
| Git stage/commit/push/reset/stash | **Not performed** |
| Live CLI execution | **Not performed** |

All tests used unique temporary directories under the process temp root and injected mocks. The R27 and R36 artifacts were not rebuilt, patched, replaced, or executed.

---

## 3. Source changes

### 3.1 Changed files

| File | Change |
|---|---|
| `runtime-manager/src/state.rs` | Added metadata-only `RecoveryStateClass`, `RecoveryStateEvidence`, `StateMetadataProbe`, `FilesystemStateMetadataProbe`, `classify_recovery_state()`, and default wrapper. Token is represented only by presence and filesystem length. |
| `runtime-manager/src/first_run.rs` | Replaced token-content classification with the metadata-only seam; added explicit `diag_present=false` / missing-reason reporting for statuses. |
| `runtime-manager/src/first_run_cli.rs` | Added explicit `diag_present` and stable `diag_missing_reason` to failure output; added two unit tests for missing-diagnostic reporting. |
| `runtime-manager/src/mariadb_init.rs` | Exposed `validate_config()` as a read-only validation seam reused by recovery target validation. |
| `runtime-manager/src/lib.rs` | Registered the new `recovery` module. |
| `runtime-manager/src/recovery.rs` | **New.** Typed strategies/targets, read-only validation, eligibility separation, preservation evidence, and deterministic path probe seam. |
| `runtime-manager/tests/recovery.rs` | **New.** Twelve focused offline tests. |
| `project-management/reports/Stage-3C-5X-P4-R40-Offline-Recovery-Engineering.md` | **New.** This report. |

No unrelated existing source, test, report, or Git state was modified.

### 3.2 Current source hashes (SHA-256)

| File | SHA-256 |
|---|---|
| `runtime-manager/src/state.rs` | `8C46CC49148D0ED04ECDA1FD0451E310F9A9D4F821E8153B0EDE4F6536AFB37B` |
| `runtime-manager/src/first_run.rs` | `D955724795E4AD46D74D141A73864A7E084580573B8794DD1FC76A1C7F0C69CA` |
| `runtime-manager/src/first_run_cli.rs` | `E8473E51133DFD6BB894231B10D04245D0B58684E8F4F74655D0044EBDA0A08E` |
| `runtime-manager/src/mariadb_init.rs` | `3E712C5E9ECF2769041D4647DC31CA2184C68CB2B83962E32DF1326555BED77D` |
| `runtime-manager/src/lib.rs` | `940B8A7B8C4E9CA4852EFAC27D138996A38E53821704878C7BE605AC5449D8FD` |
| `runtime-manager/src/recovery.rs` | `6495C4DFD01CE542E4848722AFFCCB52801F486C7600F1898F8BEF0ECB082523` |
| `runtime-manager/tests/recovery.rs` | `3EBD7E2C72D5BFC090B2F754784D6EB93864DA16ED58A7D74B9E50B62428AE79` |

---

## 4. Implemented engineering contracts

### 4.1 Metadata-only state classification

`state::classify_recovery_state()` inspects all four guard files through `StateMetadataProbe`. Only `install.id` and `runtime.json` are ever read. `control.token` is represented only by `present` and `len`; a spy test panics if any probe attempts to open it.

First-run classification now maps metadata evidence to the existing `StateClass` values. Missing, preservable, partial, conflicting, and unsupported states remain distinguishable. `classify_state()` no longer calls `state::load_token()`.

### 4.2 Datadir / eligibility separation

`recovery.rs` separates:

- `classify_recovery_datadir()` — `Empty`, `Partial`, `Initialized`, `Populated`, `Unavailable` evidence;
- `validate_target()` — read-only approved-root, traversal, reparse, foreign-path, config, and datadir checks;
- `evaluate_eligibility()` — returns `Conditional` only, never executable authority;
- `verify_preservation()` — non-secret Install ID/token-metadata/runtime/log evidence.

The normal initializer still refuses `Partial` datadir state; a focused test confirms no runner call occurs.

### 4.3 Typed B1/B2 strategies without owner selection

`RecoveryStrategy` has exactly two explicit variants and no `Default`:

- `ReinitializeExistingPartial` (B1) with the default `appdata\database` target;
- `SeparateRecoveryDataDir` (B2) with an `appdata\recovery-<name>` target.

There is no CLI parser, flag, environment route, or defaulting path for these strategies. A test proves `--recovery-strategy` is rejected as `unknown_argument`.

### 4.4 R36 diagnostic preservation

Status and failure output now emit `diag_present=true|false`. When false, a stable missing reason is emitted instead of silently omitting the field. `cli_exit` and `child_exit` remain separate, and the existing R36 tests still prove bounded 4096-byte streams, redaction, truncation flags, OS error class/code, spawn/observation handling, abnormal termination, and final validation separation.

---

## 5. Exact test evidence

Commands were run from `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager` with the local MSVC `link.exe` directory on `PATH` and the Visual C++/Windows SDK library directories on `LIB`. Those environment values only select local linker libraries; no live application resource was accessed.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | exit `0` |
| `cargo test --test recovery` | `12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| `cargo test --test first_run` | `15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| `cargo test --test mariadb_init` | `22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| `cargo test --test state_provisioning` | `9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| `cargo test` | `781 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |

Full-suite breakdown: library `557`, main `1`, `first_run` `15`, `identity` `15`, `install_layout` `22`, `ipc` `31`, `mariadb_config` `15`, `mariadb_init` `22`, `php_config` `13`, `protected_secret_e2e` `1`, `python_config` `17`, `recovery` `12`, `runtime_preflight` `51`, `state_provisioning` `9`, doc-tests `0`.

R37 baseline was `767 passed`; R40 added `14` tests (`12` integration + `2` unit), yielding `781 passed`.

### 5.1 New focused test coverage

`runtime-manager/tests/recovery.rs` proves:

1. metadata classification never opens `control.token`;
2. missing, valid, partial, conflicting, and unsupported state classes;
3. Install ID preservation and conflict rejection;
4. empty, partial, initialized, populated, and unavailable datadir states;
5. normal initializer still refuses a partial datadir without runner invocation;
6. B1 conditional eligibility with source evidence preserved;
7. B2 conditional eligibility for an explicit named target with no target creation;
8. default/alternative target binding and unsafe target-name rejection;
9. approved-root containment, parent traversal, config-path pinning, foreign R11 path, target reparse, and parent reparse rejection;
10. classification/validation read-only snapshots;
11. R36 bounded, redacted, separately reported diagnostics;
12. no live recovery route through the CLI.

Reparse rejection is deterministic: the offline probe marks either the target or its `appdata` parent as a reparse point. No privileged symlink creation is required.

---

## 6. Preservation confirmation

- The R34 installation at `C:\ApplyMate-Integration-Test\R16-Isolated` was not accessed by R40.
- No R40 command opened, printed, copied, hashed, regenerated, or modified `control.token`.
- Fixture tests write a synthetic token sentinel, but every recovery classification path uses metadata only. The `TokenReadSpy` panics if the token path is passed to `read_non_secret()`.
- Read-only snapshots compare non-token file bytes and token metadata before/after classification, validation, and eligibility evaluation.
- `install.id`, `runtime.json`, and `helper.log` fixture bytes were unchanged by all recovery APIs.
- No persistent `runtime.json` “initialized” marker is written by classification, validation, or eligibility evaluation.
- No cleanup, deletion, rename, quarantine, rollback, credential mutation, or state mutation path was added to the live CLI.

Evidence-only R34 facts remain those recorded in R34/R38: datadir `PARTIAL`, only `my.ini` `738` bytes, SHA-256 `EE0AC61444BEC09B40B22CE0F36C4AAE972EBDD8E3A7BF80B343CA4E04F437CD`; four guard files present; `runtime.json` SHA-256 `BAE98A593F4E2C263DF3F8F06ABD9192C72EA90C23543893CD89CBF986F3324F`; `helper.log` empty. R40 did not re-read or re-derive those values.

---

## 7. Remaining owner decisions

No option below has been selected.

1. **Strategy:** choose B1, B2, or B3. R40 does not default or infer one.
2. **B1 only:** explicitly disposition the existing `my.ini` (preserve, quarantine, replace, or other bounded handling) and define the evidence that inconsistent state is not reused.
3. **B2 only:** approve the exact recovery datadir name/target under the approved R16 root.
4. **File-level permissions:** enumerate every file allowed to be created, moved, copied, or modified.
5. **Preservation authorization:** confirm the four guard files remain byte-for-byte unchanged and that token contents are never accessed.
6. **Initializer authorization:** approve the exact artifact path/hash, command, fixed arguments, and no-automatic-retry rule.
7. **Execution authorization:** separate signed authorization after a fresh Stage 0 gate.
8. **Runtime boundaries:**MariaDB startup, Laravel startup, Worker startup, and database connection remain unapproved by default.
9. **Cleanup/rollback:** deletion, rename, repair, cleanup, rollback, and restore remain unapproved.
10. **Protected resources:** R11, R8, XAMPP, port `3306`, backups, and protected jobs remain out of scope under R32.

---

## 8. Conclusion

R40 delivered the offline, read-only engineering seam required by R39 §7 and verified it with additional temporary-fixture/mock tests plus the complete existing Rust regression suite. No live recovery step was performed or authorized.

The remaining blocker is not a failing test or an unsafe path guarantee; it is the owner’s explicit strategy and authorization choice. Until those decisions and a fresh Stage 0 gate are complete, the R34 partial state must remain preserved exactly as found.
