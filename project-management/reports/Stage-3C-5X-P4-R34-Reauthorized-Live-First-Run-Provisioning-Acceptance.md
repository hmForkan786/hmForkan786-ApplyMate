# Stage 3C-5X-P4-R34 — Reauthorized Live First-Run Provisioning Acceptance

**Final verdict: `PARTIAL`**

**Resulting installation state: `PARTIALLY_PROVISIONED`**

Date: 2026-11-25  
Stage 0 snapshot: `2026-11-25T12:06:11.7393580+06:00`  
Authorized execution: `2026-11-25T12:06:29.2550113+06:00` → `2026-11-25T12:06:31.2998298+06:00` (`2.045 s`)  
Post-execution snapshot: `2026-11-25T12:06:58.9499909+06:00`

The owner-authorized command was executed exactly once. First-run state creation succeeded. MariaDB datadir initialization **failed** at the packaged initializer process boundary, leaving only a copied `my.ini` in the datadir. No retry, cleanup, rollback, server start, or database connection was performed.

---

## 1. Explicit owner authorization reference

| Field | Value |
|---|---|
| Authorization | Explicit owner instruction in the R34 phase request |
| Target | `C:\ApplyMate-Integration-Test\R16-Isolated` |
| Approved binary | Verified R27 Release Runtime Manager |
| Authorized operation | First-run execution, approved MariaDB datadir initialization, first-run state creation |
| Protected baseline | R32 |
| Readiness evidence | R33 `READY_FOR_EXPLICIT_EXECUTION_AUTHORIZATION` |

Explicitly **not** authorized and **not** performed: MariaDB server startup, Laravel startup, Worker startup, database connections, migrations/seeders, or any other installation/runtime lifecycle operation.

---

## 2. R32 baseline reference

Authoritative baseline: `project-management/baselines/ApplyMate-Protected-Baseline-R32.md` (owner decision R31 Option A, accepted `2026-11-25T11:26:59.3265470+06:00`).

Applied classification throughout R34:

- R11 — `PROTECTED_AT_REST — NOT_ACTIVE`; historical PID `15988` not required and not recreated.
- Port `3306` — `PROTECTED_EXTERNAL_XAMPP_RESOURCE`; never connected to, stopped, restarted, reconfigured, or modified.
- R16 — approved isolated target only; all changes confined to this root.

Historical reports reviewed and preserved unchanged:

- `project-management/reports/Stage-3C-5X-P4-R29-Authorized-Live-First-Run-Provisioning-Acceptance.md`
- `project-management/reports/Stage-3C-5X-P4-R32-Protected-Baseline-Adoption-Reauthorization-Readiness.md`
- `project-management/reports/Stage-3C-5X-P4-R33-Fresh-Protected-Baseline-Verification-R29-Authorization-Gate.md`

---

## 3. R33 readiness evidence

| R33 item | Value |
|---|---|
| Verdict | `READY_FOR_EXPLICIT_EXECUTION_AUTHORIZATION` |
| R27 hash / PE | `DD04B946…40CC6` / `0x8664` |
| R16 | `UNCHANGED — UNPROVISIONED` |
| R11 | `PROTECTED_AT_REST — NOT_ACTIVE` |
| Port `3306` | PID `8044`, parent `6608`, matched R32 |
| Port `3313` | `0` listeners |
| Default preflight | `preflight_passed`, exit `0` |
| Before/after digest | Identical |

R33 did not authorize execution; the separate R34 owner instruction did.

---

## 4. Fresh Stage 0 results

Snapshot `2026-11-25T12:06:11.7393580+06:00`. Every gate passed with `STAGE0_OVERALL = true`.

| # | Gate | Result |
|---:|---|---|
| 1 | R27 path/hash/PE/readability | PASS — `DD04B946…40CC6`, `0x8664`, `4,088,832` bytes |
| 2 | R16 root and Install ID | PASS — file text `install_id=45f25f78443b8524`, SHA-256 `4EE369AE…F6BC0` |
| 3 | R16 unprovisioned | PASS — state contained `install.id` only |
| 4 | MariaDB config | PASS — SHA-256 `90A225CA…1449`, `bind-address=127.0.0.1`, `port=3313`, approved basedir/datadir |
| 5 | Datadir initial state | PASS — `0` entries |
| 6 | Port `3313` / `3307` | PASS — `0` listeners each |
| 7 | Port `3306` identity | PASS — PID `8044`, `mysqld.exe`, parent `6608` (`xampp-control.exe`), owner `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001`, address `::`, start `2026-11-25T04:54:04.7304877Z` |
| 8 | R11 | PASS — hash `22F08578…BB51EC`; no PID `15988` process; both pipes absent; mutex absent/inaccessible `0x00000002` |
| 9 | R8 | PASS — hash `73CC0095…771E9`; no process |
| 10 | Unexpected resources | PASS — no Runtime Manager process, no extra MariaDB/MySQL process, no matching service |

Packaged initializer preflight evidence: `mariadb-install-db.exe` SHA-256 `736EF1E3…7AC4`, PE `0x8664`, package version `10.11.20`.

No gate failed; no bypass or repair was attempted.

---

## 5. Coordinator implementation verification

Reviewed before execution:

- `runtime-manager/src/main.rs` — `first-run` dispatches only to `first_run_cli::run_packaged`; no startup side effects.
- `runtime-manager/src/first_run_cli.rs` — `--execute` is the only mutation opt-in; strict parser rejects all other arguments.
- `runtime-manager/src/first_run.rs` — `execute()` calls `preflight()`, then `state::provision()`, then `mariadb_init::initialize_datadir()`, then post-verification. No server start or DB connection exists in this path.
- `runtime-manager/src/state.rs` — `provision()` uses `PreserveExisting`, refuses to overwrite an existing token, and preserves `install.id` byte-for-byte. Writes only into the supplied state directory.
- `runtime-manager/src/mariadb_init.rs` — runs only the hash-verified `mariadb-install-db.exe` via `Command::output()` with fixed args `--config=<approved my.ini>`, `--datadir=<approved datadir>`, `--port=3313`. Explicitly never creates credentials, registers a service, starts a server, or touches a foreign installation.

No unauthorized behavior was observed.

---

## 6. Exact execution command

Executed exactly once:

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated' --execute
```

Arguments were not altered. No shell interpretation of paths occurred (the binary uses `Command` with an argument slice internally).

---

## 7. Exit code and coordinator output

| Field | Result |
|---|---|
| Exit code | `7` (`EXIT_EXECUTION_FAILED`) |
| Duration | `2.045 s` |
| stdout | `first-run mode=execute result=execution_failed stage=datadir_initialization code=mariadb_init_process_failed` |
| stderr | Empty |

Coordinator stage progression:

| Stage | Outcome |
|---|---|
| `install_identity` | Passed |
| `runtime_config` | Passed |
| `artifact_identity` | Passed |
| `datadir_eligibility` | Passed (`empty`) |
| `state_provisioning` | Passed — state files created |
| `datadir_initialization` | **FAILED** — packaged initializer reported a failed process status |
| `post_initialization_verification` | Not reached |

The specific initializer diagnostic was not surfaced: the coordinator emits only fixed, secret-safe stage/code values, so the underlying cause is **UNDETERMINED** from the available evidence. No retry was attempted to obtain it.

---

## 8. MariaDB datadir initialization evidence

Approved configuration remained intact: basedir `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb`, datadir `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database`, bind `127.0.0.1`, port `3313`.

| Check | Before | After |
|---|---|---|
| Datadir entries | `0` | `1` |
| Datadir classification | `empty` | `partial` |
| `my.ini` config copy | Absent | Present (`738` bytes) |
| `mysql` system tables directory | Absent | Absent |
| `performance_schema` | Absent | Absent |
| Storage markers (`aria_log_control`, `ibdata1`, `ib_logfile0`) | Absent | Absent |
| Upgrade markers | Absent | Absent |

Conclusion: the initializer began work (config copy written) but did **not** produce an initialized datadir. The datadir is explicitly **not** accepted as initialized.

---

## 9. First-run state creation evidence

State files after execution (safe metadata only):

| File | Length | Last write UTC | SHA-256 / content |
|---|---:|---|---|
| `install.id` | `28` | `2026-11-24T09:59:59.5261624Z` | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` — unchanged |
| `control.token` | `138` | `2026-11-25T06:06:29.3354256Z` | Content deliberately withheld; existence and size only |
| `runtime.json` | `39` | `2026-11-25T06:06:29.3354256Z` | `BAE98A593F4E2C263DF3F8F06ABD9192C72EA90C23543893CD89CBF986F3324F` |
| `helper.log` | `0` | `2026-11-25T06:06:29.3354256Z` | Empty (`E3B0C442…B855`) |

No secret value, token, credential, or connection string was read, printed, or copied into evidence or this report.

---

## 10. Install ID preservation

| Check | Result |
|---|---|
| Before file text | `install_id=45f25f78443b8524` |
| After file text | `install_id=45f25f78443b8524` |
| Before SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| After SHA-256 | Same |
| Last write UTC | Unchanged at `2026-11-24T09:59:59.5261624Z` |
| Manifest diff | `install.id` not modified |

The approved Install ID was preserved byte-for-byte, as required by the `PreserveExisting` contract.

---

## 11. Before/after integrity comparison

Metadata tree digest method: path, length, creation UTC, last-write UTC, attributes; no file contents hashed.

| Evidence | Before | After | Result |
|---|---|---|---|
| Files / directories | `24,251` / `3,676` | `24,255` / `3,676` | 4 files added |
| Metadata tree digest | `37710C22CB50DF6E80EB782B044FD9DDBDF3B804C4A14B52463D6A6AAB0738B2` | `55AD3FB34A0381E0EA531D17E5C3A9DACA73EF5F01FF61ABD24D34A4E3AB0B7A` | Changed as expected |
| R27 artifact hash | `DD04B946…40CC6` | Same | Unchanged |
| R16 config hash | `90A225CA…1449` | Same | Unchanged |
| Packaged initializer hash | `736EF1E3…7AC4` | Same | Unchanged |
| Port `3306` | PID `8044`, parent `6608` | Same | Unchanged |
| Port `3313` / `3307` | `0` / `0` listeners | `0` / `0` | Unchanged |

Exact manifest diff — created paths (all inside the approved R16 root):

```text
F|\appdata\database\my.ini|738|...    (initializer config copy)
F|\state\control.token|138|...        (coordinator-generated; content withheld)
F|\state\helper.log|0|...              (coordinator-generated)
F|\state\runtime.json|39|...           (coordinator-generated)
```

Modified paths: **none** (`install.id` preserved). Removed paths: **none**.

No coordinator write outside the approved installation root was found. Observation/evidence files were written separately under `C:\Users\Admin\AppData\Local\Temp\opencode\r34-evidence\`, and this report under `project-management/reports\`; neither is a coordinator write to an installation.

---

## 12. Protected-resource verification after execution

| Resource | Result |
|---|---|
| R11 executable | Hash `22F08578…BB51EC` unchanged |
| R11 process / PID `15988` | Absent; not launched or recreated |
| R11 pipes | Both absent; not created or connected |
| R11 mutex | Absent/inaccessible `0x00000002`; not acquired or created |
| R8 executable | Hash `73CC0095…771E9` unchanged; no process |
| Port `3306` listener | PID `8044`, parent `6608`, owner/SID/address unchanged; never connected or modified |
| XAMPP | Untouched |
| New MariaDB/MySQL process | None — only pre-existing external PID `8044` |
| Matching services | None |
| Runtime Manager process | None — process exited |
| Git state | Unchanged — no stage, commit, reset, stash, push, or ref operation |

No protected-resource violation was detected.

---

## 13. Deviations, warnings, and failures

| Item | Detail |
|---|---|
| Failure | Packaged `mariadb-install-db.exe` returned a failed process status; coordinator reported `datadir_initialization` / `mariadb_init_process_failed`, exit `7` |
| Underlying cause | Undetermined — the coordinator intentionally emits only fixed secret-safe codes and did not surface the initializer diagnostic |
| Datadir state | `partial`: only `my.ini` copied; no system tables or storage/upgrade markers |
| Warnings | None emitted on stderr by the coordinator |
| Deviation from authorization | None — no excluded operation was attempted |
| Retry | None performed, automatic or manual |
| Cleanup / rollback | None performed; partial state preserved |
| Protected resources | No change detected |

---

## 14. Failure handling confirmation

Confirmed in order:

1. Further provisioning stopped immediately after the failure.
2. No retry was attempted.
3. No partial state was deleted.
4. No automatic rollback was performed.
5. Evidence was preserved under `C:\Users\Admin\AppData\Local\Temp\opencode\r34-evidence\`.
6. Exact failing stage recorded: `datadir_initialization` / `mariadb_init_process_failed`.
7. Protected resources verified unchanged.
8. Result classified as `PARTIALLY_PROVISIONED`.

---

## 15. Final verdict

`PARTIAL`

Rationale:

- First-run state creation succeeded with the Install ID preserved byte-for-byte.
- Protected boundaries remained intact and all unauthorized operations were avoided.
- Authorized MariaDB datadir initialization did **not** succeed; the datadir is `partial`, not `initialized`.
- `PASS` is therefore not permitted. `BLOCKED` is not applicable because the Stage 0 gate passed. `FAIL` is not used because no unauthorized deviation or protected-resource violation occurred and the operation ended in a supported partial state.

R34 does **not** authorize a retry, datadir repair, MariaDB startup, database connection, or any further provisioning. Any follow-up requires a separate explicit owner decision and a new fresh Stage 0 gate against the now-`PARTIALLY_PROVISIONED` state.
