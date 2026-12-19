# Stage 3C-5X-P4-R8-R24 — Isolated First-Run Provisioning Integration

**Verdict: PASS** — the R22 state-provisioning correction and R23 MariaDB datadir initializer were integrated into one narrow, internal-only first-run workflow and validated offline. No workflow was executed, no CLI execution path was added, no MariaDB utility or Runtime Manager binary was run, and no live installation state was changed.

Date: 2026-11-24

---

## 1. Dependency map of R22 and R23

Mandatory source inspection was completed before editing.

| Area | Module | Existing role | R24 treatment |
|---|---|---|---|
| State provisioning | `runtime-manager/src/state.rs` | `provision()` wraps `provision_with_install_id_policy(..., PreserveExisting)`. Writes `install.id` only when absent, then `runtime.json`, `helper.log`, and `control.token` last. Rejects token overwrite and conflicting partial state. | Reused through a narrow `StateProvisioner` seam. Preflight reads/validates only and never calls it. |
| Install ID detection | `state::install_id`, `state::load_token` | Validates 16-hex Install ID and token record structure. | Reused for state classification. Token values are never printed, logged, or stored in status. |
| MariaDB initializer | `runtime-manager/src/mariadb_init.rs` | Validates layout, config, packaged artifact, and empty datadir, then calls a mockable process boundary with fixed arguments. | Reused through its new `preflight_initialization` and existing `initialize_datadir` APIs. No security logic was duplicated. |
| Artifact verification | `mariadb_init::PackagedArtifactVerifier` | SHA-256, x64 PE, `mysql_config.pl` package version. | Used by the packaged coordinator; tests inject a mock verifier. |
| Config validation | `runtime-manager/src/mariadb_config.rs` | Non-secret `my.ini` validation: loopback bind, charset/collation/engine, no secret-like directives. | Reused by R23 preflight; not reimplemented. |
| Layout containment | `runtime-manager/src/install_layout.rs` | `is_path_within` and isolated-root rules. | Reused for final containment. R24 adds exact derived-path checks for the approved first-run layout. |
| MariaDB identity | `runtime-manager/src/mariadb_identity.rs` | Non-secret identity record bound to install/user-data/config paths and port. | Existing record is validated if present. A first-run installation has no record yet, so absence is explicitly deferred, not fabricated. No identity record is written. |
| Bootstrap / accounts / grants | `mariadb_bootstrap.rs`, `db_accounts.rs`, `db_shutdown.rs` | Root bootstrap and least-privilege SQL require an already-running, verified server plus protected credentials. | Inspected and deliberately left downstream. Not called, not implemented in this stage. |
| Provisioning command routing | `src/main.rs`, `src/provisioning.rs` | Strict 20-command whitelist; `serve` is not a provisioning command. | Unchanged. No new command was added and no startup path invokes the workflow. |
| Runtime lifecycle/status | `lifecycle.rs`, `runtime_state.rs`, `orchestration.rs` | Runtime service states and readiness are separate from first-run provisioning. | Not coupled. R24 defines its own explicit first-run states to avoid falsely reusing runtime readiness. |

Registering `mariadb_init` in `lib.rs` in R23 did **not** expose a supported command. R24 likewise adds an internal library API only.

---

## 2. Exact source files changed

| File | Change |
|---|---|
| `runtime-manager/src/first_run.rs` | **New.** Internal coordinator, request model, state/status/failure types, preflight, explicit execution seam, R22/R23 production adapters, isolation checks. |
| `runtime-manager/src/mariadb_init.rs` | **Modified narrowly.** Added public `DataDirClass`, `classify_data_dir`, `InitPreflight`, and `preflight_initialization`; `initialize_datadir` now consumes that preflight. Existing R23 behavior and tests are preserved. |
| `runtime-manager/src/lib.rs` | Added `pub mod first_run;` only. |
| `runtime-manager/tests/first_run.rs` | **New.** 14 offline tests with temporary fixtures and mocked state/process boundaries. |
| `project-management/reports/Stage-3C-5X-P4-R8-R24-Isolated-First-Run-Provisioning-Integration.md` | **New.** This report. |

No changes were made to `main.rs`, `provisioning.rs`, `state.rs`, `mariadb_identity.rs`, `mariadb_bootstrap.rs`, `db_accounts.rs`, `db_shutdown.rs`, `mariadb_config.rs`, `install_layout.rs`, or `win.rs`.

---

## 3. First-run orchestration flow

The coordinator is `FirstRunCoordinator<V, S, I>` with three injected boundaries:

- `V: ArtifactVerifier` — R23 packaged verifier in production, mock in tests.
- `S: StateProvisioner` — production adapter calls R22 `state::provision`; mock in tests.
- `I: DatadirInitializer` — production adapter calls R23 `initialize_datadir`; mock in tests.

`FirstRunRequest::for_isolated_root(root)` derives the only supported layout:

```text
isolated_root\state
isolated_root\install
isolated_root\appdata\mariadb\my.ini
isolated_root\appdata\database
```

The request contains no port, password, executable path, service name, account name, or caller-selected server identity.

### Read-only preflight order

1. Validate absolute paths, traversal, XAMPP/R11/R8 references, reparse points, and exact derived-path bindings.
2. Validate any existing non-secret MariaDB identity record; absence is `RecordDeferred`.
3. Classify R22 state as `NotProvisioned`, `PreservableInstallId`, `AlreadyProvisioned`, `Partial`, or `Invalid`.
4. Classify the datadir using the shared R23 marker classifier.
5. Run R23 `preflight_initialization`: authoritative `my.ini` validation, artifact hash/version/architecture verification, and datadir-empty enforcement.
6. Return `InitializationEligible` only after all checks pass. Preflight never starts a process and never marks initialization complete.

### Explicit execution seam

`execute()` first calls the same preflight. Only if preflight returns `InitializationEligible`:

1. R22 state provisioning is invoked only when the state bundle is not already complete.
2. The R23 initializer is invoked once through the injected boundary.
3. Post-execution verification reclassifies both the state bundle and datadir.
4. `InitializationCompleted` is returned only when the state bundle is complete and the datadir has multiple independent initialized markers.

`execute()` is not routed from the CLI and was not invoked during R24.

---

## 4. Provisioning states and transitions

```text
NotProvisioned
  -> PreflightPassed
  -> InitializationEligible
  -> InitializationCompleted

PreflightPassed
  -> PartiallyProvisioned | AlreadyProvisioned | Failed

InitializationEligible
  -> PartiallyProvisioned | Failed

PartiallyProvisioned       terminal for this workflow
InitializationCompleted    terminal; no reinitialization
AlreadyProvisioned         terminal; no reinitialization
Failed                     terminal; no silent retry
```

Implementation types:

- `FirstRunState`: seven required states above, with `as_str()` and validated `allowed_transitions()`.
- `StateClass`: R22 bundle classification.
- `IdentityClass`: `BindingValidated`, `RecordDeferred`, `RecordValidated`, `RecordConflict`.
- `DataDirClass`: shared R23 classification — `Empty`, `Initialized`, `Partial`, `Populated`, `Unavailable`.
- `FirstRunStatus`: secret-free snapshot including blocker stage and whether the state/initializer seams were invoked.
- `FirstRunFailure`: exact `FirstRunStage`, fixed code, and bounded non-secret detail.

Initialization success is never inferred from preflight or from one database file. A `Partial` datadir is terminal and preserved. A full datadir classification requires a config copy, system tables, and at least one storage-engine/performance/upgrade marker.

---

## 5. Isolation checks

Retained from R22/R23 and enforced before any mutation:

- MariaDB package version `10.11.20` only.
- Port `3313` only; `3306` and `3307` receive a dedicated rejection.
- Bind address `127.0.0.1` only.
- Config `basedir` must equal `<isolated_root>\install\runtime\mariadb`.
- Config `datadir` must equal `<isolated_root>\appdata\database`.
- Config must be `my.ini` under `<isolated_root>\appdata\mariadb`.
- Install root must be `<isolated_root>\install`; state root `<isolated_root>\state`.
- XAMPP, R11, and R8 path references are rejected.
- Parent-directory traversal is rejected in every request path and in config path directives.
- Reparse points in request path chains and state files are rejected.
- No caller-supplied executable path, port, service, password, account, or DB target.
- No database connection, SQL, service operation, helper launch, or external access.
- Existing identity records must match the isolated binding, expected version, and approved port.

---

## 6. Failure and retry behavior

- Preflight failures occur before any filesystem mutation.
- R22 provisioning is skipped when the state bundle is already complete.
- Invalid or conflicting state blocks the workflow before any later stage.
- Partial state or a partial/populated datadir is reported with the exact blocker stage and no cleanup.
- The initializer is never reached after an earlier-stage failure.
- There is no retry loop, resume switch, overwrite, delete, or reinitialization path.
- A process failure is reported through the R23 structured error; partial output is left untouched.
- Post-execution verification requires complete state evidence and multi-signal datadir evidence.
- Failures and status carry no token, password, DPAPI value, or secret-like data.

---

## 7. Offline test results

Command:

```text
cargo test --test first_run
```

Result: **PASS — 14 passed, 0 failed.**

Coverage delivered:

1. Valid R22 state accepted.
2. Existing Install ID preserved byte-for-byte.
3. Malformed state blocks the workflow.
4. Invalid runtime configuration blocks the workflow.
5. Wrong MariaDB version blocks the workflow.
6. XAMPP, R11, and R8 paths block the workflow.
7. Ports `3306` and `3307` block the workflow.
8. Existing initialized datadir rejected.
9. Partial datadir reported without cleanup.
10. R23 initializer reached only after preflight passes.
11. Earlier-stage failure prevents later-stage invocation.
12. Preflight does not mark initialization complete.
13. Repeated preflight does not mutate state.
14. No credentials generated by preflight workflow.

All tests used temporary directories. State provisioning and process execution were mocked. `mariadb-install-db.exe`, `mysql_install_db.exe`, `mysqld.exe`, the helper, and any Runtime Manager binary were not executed.

---

## 8. Full relevant test results

Validation was run from `runtime-manager/` with the MSVC x64 environment initialized via `vcvars64.bat`.

| Command | Result |
|---|---|
| `cargo fmt --check` | **PASS** — no diffs. |
| `cargo test --test first_run` | **PASS** — 14 passed, 0 failed. |
| `cargo test --test mariadb_init` | **PASS** — 15 passed, 0 failed. |
| `cargo test --lib` | **PASS** — 521 passed, 0 failed. |
| `cargo test --test state_provisioning` | **PASS** — 9 passed, 0 failed. |
| `cargo test --test install_layout` | **PASS** — 22 passed, 0 failed. |
| `cargo test --test mariadb_config` | **PASS** — 15 passed, 0 failed. |
| `cargo test --test php_config` | **PASS** — 13 passed, 0 failed. |
| `cargo test --test python_config` | **PASS** — 17 passed, 0 failed. |
| `cargo test --test runtime_preflight` | **PASS** — 51 passed, 0 failed. |

Total: **677 passed, 0 failed** (521 library + 156 integration).

`cargo test --test ipc` was deliberately excluded because it spawns `CARGO_BIN_EXE_applymate-runtime-manager`, which R24 prohibits. Existing compiler warnings in unrelated modules were left unchanged.

---

## 9. x64 Release artifact path and SHA-256

Built with:

```text
cargo build --release --target x86_64-pc-windows-msvc
```

Artifact:

```text
C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe
```

| Property | Value |
|---|---|
| SHA-256 | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` |
| PE machine | `0x8664` (x64) |
| Installed | No |
| Executed | No |
| Copied to R20 | No |

---

## 10. Remaining live provisioning requirements

R24 does not authorize any of the following. A later stage must explicitly authorize and separately validate each step:

1. Construct `FirstRunRequest::for_isolated_root` for the real isolated root and call `execute` through an explicitly authorized caller.
2. Provision ID-bound DPAPI secrets (worker token, runtime control, app/probe/shutdown/admin credentials) only after state provisioning succeeds.
3. Start the isolated MariaDB server on `127.0.0.1:3313` with the validated defaults file.
4. Bootstrap the root credential through the hidden-input path against the already-running verified server.
5. Create the non-secret MariaDB identity record with the strict explicit binding.
6. Create application/probe/shutdown accounts and grants, then verify grants.
7. Start the helper and use authenticated lifecycle start in the canonical MariaDB → Laravel → Python Worker order.
8. Perform live acceptance with real identity/health evidence.

The coordinator deliberately stops at datadir initialization and does not continue into credentials, accounts, server control, or lifecycle.

---

## 11. Confirmation that R20 state and datadir were untouched

Read-only post-change verification:

| Item | Result |
|---|---|
| `state\install.id` | Present; `install_id=45f25f78443b8524`; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0`. |
| `state\control.token` | Absent. |
| `state\runtime.json` | Absent. |
| `state\helper.log` | Absent. |
| `state\runtime-state.v2` | Absent. |
| `state\mariadb-identity.json` | Absent. |
| `state\secrets\` | Absent. |
| `appdata\database` entry count | `0` — still empty and uninitialized. |
| R16 executable hash | Unchanged: `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378`. |
| Port `3313` listeners | `0`. |
| XAMPP port `3306` listeners | `1`; existing listener untouched. |
| Runtime Manager processes | Only pre-existing PID `15988`, `ApplyMate.RuntimeManager.R11.exe`. Not attached, signalled, or stopped. |

No R16/R24 binary was executed. No R20 state file or Install ID was created, modified, or removed.

---

## 12. Confirmation of no external changes

Confirmed during R24:

- No process was started, attached, signalled, or stopped.
- No service was started or stopped.
- No named pipe was opened or connected.
- No MariaDB utility, server, helper, or Runtime Manager binary was executed.
- No database connection, query, migration, account, grant, or credential was created.
- No DPAPI secret, control token, or AppKey was generated in the real installation.
- No backup, protected queue job, XAMPP, R11, or R8 installation was touched.
- No file was deleted or broadly cleaned up.
- Git state was not mutated: no commit, push, stash, reset, ref change, or staging change; staged entries remained `0`. Pre-existing working-tree state was left as-is.

---

## 13. Final verdict

**PASS.** R24 now has a coherent, internal-only first-run integration that reuses R22 and R23, fails closed with exact stage reporting, separates preflight from execution, preserves partial evidence, and does not expose a live execution path. No architectural change was required, and no live provisioning was performed. Stopping here as required.
