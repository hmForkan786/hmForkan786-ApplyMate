# Stage 3C-5X-P4-R28 — Isolated First-Run CLI Read-Only Preflight Acceptance

**Final verdict: PASS** — the verified R27 Release Runtime Manager binary successfully ran the default `first-run` preflight against the approved R16 isolated installation, reported `preflight_passed` / `initialization_eligible`, and produced no unauthorized state changes or runtime side effects.

Date: 2026-11-24  
Before snapshot: `2026-11-24T20:22:19.9530829+06:00`  
CLI run: `2026-11-24T20:36:37.8964879+06:00` → `2026-11-24T20:36:38.7515893+06:00`  
After snapshot: `2026-11-24T20:37:01.8859019+06:00`  
Post-run artifact recheck: `2026-11-24T20:47:12.3949992+06:00`

---

## 1. R27 artifact identity and SHA-256 verification

| Check | Result |
|---|---|
| Path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Exists | Yes |
| SHA-256 before CLI run | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Expected SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Match | **Yes** |
| Length | `4,088,832` bytes |
| PE architecture | `0x8664` (Windows x64) |
| R27 report inspected | `project-management/reports/Stage-3C-5X-P4-R8-R27-Explicit-First-Run-CLI-Entrypoint-Integration.md` |
| Artifact rebuilt or modified | **No** |
| Artifact SHA-256 after CLI run | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` — unchanged |

No staging copy was necessary. The verified artifact was run in place from its existing temporary Release target path. No existing Runtime Manager executable or installation file was replaced, overwritten, copied into R20, or modified.

---

## 2. CLI implementation and read-only behavior assessment

Inspection of `runtime-manager/src/main.rs`, `runtime-manager/src/first_run_cli.rs`, and `runtime-manager/src/first_run.rs` confirmed:

- `main.rs` maps only the literal token `first-run` to `CommandKind::FirstRun`.
- `CommandKind::FirstRun` calls `first_run_cli::run_packaged(&args[1..])`, prints one secret-free line, and exits with the returned code.
- `parse_args()` sets `execute = false` by default. It becomes true only when the literal `--execute` token is present.
- `run()` calls `coordinator.preflight(&request)` unless `command.execute` is true. The `coordinator.execute(&request)` call is guarded by that flag.
- No environment variable, prior state, state file, or other command can enable mutation.
- `FilesystemRequestValidator` canonicalizes the root, requires the exact approved root `C:\ApplyMate-Integration-Test\R16-Isolated`, reuses `first_run::validate_request()`, and requires the approved Install ID `45f25f78443b8524` before any coordinator call.
- `FirstRunCoordinator::preflight()` calls `validate_request()`, identity-record validation, state classification, datadir classification, and `mariadb_init::preflight_initialization()`. It calls no state provisioner and no datadir initializer.
- `mariadb_init::preflight_initialization()` reads and validates the authoritative config and verifies the packaged initializer artifact, but starts no process.
- Preflight output reports `state_provision=false` and `initializer=false`.

Conclusion: the compiled route matches the R27 implementation and the default command has no mutation path.

---

## 3. Exact command and execution result

Exact command executed:

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated'
```

Equivalent required syntax:

```text
applymate-runtime-manager.exe first-run --isolated-root "C:\ApplyMate-Integration-Test\R16-Isolated"
```

Complete relevant CLI output:

```text
first-run mode=preflight result=preflight_passed state=initialization_eligible state_class=preservable_install_id identity=record_deferred datadir=empty blocker=none state_provision=false initializer=false
```

| Observation | Result |
|---|---|
| Actual process exit code | `0` |
| Result category | `preflight_passed` |
| Mode | `preflight` |
| Reported state | `initialization_eligible` |
| State class | `preservable_install_id` |
| Identity class | `record_deferred` |
| Datadir class | `empty` |
| Blocker | `none` |
| State provision invoked | `false` |
| Initializer invoked | `false` |
| Runtime duration | `0.855 s` |
| Unexpected stderr | None |

The command correctly identified the approved isolated installation. The Install ID was accepted without modification. The expected authoritative MariaDB config and empty datadir were recognized: a successful `initialization_eligible` result means the shared config, artifact, layout, and datadir preflight checks passed. Missing or invalid prerequisites were not encountered, so no failure category was produced.

---

## 4. Before/after state comparison

The same read-only snapshot procedure was used before and after the CLI run.

| Evidence | Before (`20:22:19`), | After (`20:37:01`) | Result |
|---|---|---|---|
| Install ID content | `install_id=45f25f78443b8524` | `install_id=45f25f78443b8524` | Byte-for-byte unchanged |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Same | Unchanged |
| `control.token` | Absent | Absent | No token created |
| `runtime.json` | Absent | Absent | No runtime state created |
| `helper.log` | Absent | Absent | No helper log created |
| `runtime-state.v2` | Absent | Absent | No new runtime state |
| `mariadb-identity.json` | Absent | Absent | No identity record created |
| `secrets` directory | Absent | Absent | No credentials created |
| MariaDB datadir entries | `0` | `0` | Unchanged and empty |
| Authoritative config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` | Same | Unchanged |
| Full R16 tree digest | `5CE454D7F655233A50C3B3BDBBCB0FAC5178B73428BB9EEE64D33011C50D21AD` | Same | No file or directory content/metadata change |
| Tree file count | `24,251` | `24,251` | Unchanged |
| Tree directory count | `3,676` | `3,676` | Unchanged |

No unexpected write, credential operation, token creation, runtime state creation, service action, database connection, or MariaDB initialization occurred.

---

## 5. Protected process, port, and installation safety evidence

### Protected process

| Check | Before | After | Result |
|---|---|---|---|
| PID `15988` exists | Yes | Yes | Unchanged |
| Image | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` | Same | Unchanged |
| Image SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | Same | Unchanged |
| Parent PID | `15608` | `15608` | Unchanged |
| ApplyMate RuntimeManager processes | Only PID `15988` | Only PID `15988` | No new helper process |
| R20 command-line process matches | `0` | `0` | No R20 process launched |
| R20 singleton `Local\ApplyMate.RuntimeManager.45f25f78443b8524` | Absent (`open_status=0x00000002`) | Absent | No R20 singleton created |
| R20 singleton `Global\ApplyMate.RuntimeManager.45f25f78443b8524` | Absent (`open_status=0x00000002`) | Absent | No R20 singleton created |
| Existing R11 singleton `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Owned by PID `15988`, TID `1520` | Same | Untouched |

PID `15988` was not terminated, signalled, attached to, communicated with, replaced, or modified.

### Ports and pipes

| Port | Before | After | Result |
|---|---|---|---|
| `3313` | `0` listeners | `0` listeners | Unaffected |
| `3306` | `1` listener, PID `6948`, address `::` | Same | Untouched |
| `3307` | `0` listeners | `0` listeners | Unchanged |

Named pipes before and after were identical:

```text
ApplyMate.RuntimeManager.a304d6e20cea167d
ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d
```

No R20 pipe was created. No pipe client connection was opened by R28. The existing port `3306` `mysqld.exe` listener was not connected to, modified, stopped, or attributed to ApplyMate.

### Installation boundaries

- XAMPP, R11, R8, backups, and protected queue jobs were not touched.
- No existing installation executable was replaced.
- No service, scheduled task, listener, Laravel process, Worker process, or MariaDB process was started or stopped.
- No Git state was changed by the CLI run; no commit, stage, reset, stash, push, or ref operation was performed.

---

## 6. Blockers or deviations

No blockers. No scope deviations.

Evidence-collection note: the post-run snapshot command was reported by the harness as backgrounded, but it completed normally at `2026-11-24T20:37:01.8859019+06:00` and its complete result is recorded above. The CLI command itself completed successfully in `0.855 s` in the foreground.

Artifact recheck note: the post-run artifact hash was independently recalculated at `2026-11-24T20:47:12.3949992+06:00` and remained identical to the expected R27 hash.

---

## 7. Explicit non-execution statement

`--execute` was **not** run.

No first-run provisioning was performed. No MariaDB datadir initialization was performed. No database connection was made. No credentials, tokens, runtime state, helper logs, identity records, secrets, pipes, or singleton objects were created. The only Runtime Manager command executed in R28 was the exact default read-only preflight command recorded in section 3.

**R28 PASS does not authorize `--execute` or live provisioning.** A separate explicit authorization remains required before any mutation command is run.
