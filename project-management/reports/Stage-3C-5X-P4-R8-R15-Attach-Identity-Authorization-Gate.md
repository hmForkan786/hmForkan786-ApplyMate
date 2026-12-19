# Stage 3C-5X-P4-R8-R15 — Attach Identity & Authorization Gate

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R15  
**Type:** Harness-only identity/authorization hardening for R13 attach mode  
**Verdict:** **PARTIAL** — R15 implements and tests all harness-side target-identity, caller-self-check, and no-spawn gates, but the R11 control-pipe server still lacks explicit server-side caller PID/SID authorization. Closing that gap requires a Runtime Manager server change, which is outside this task.

No live attach was executed. No connection was made to PID `15988` or its named pipe. No IPC, service, database, HTTP, credential, R11 binary, or Git state change was performed.

---

## 1. Files changed and exact changes

### Changed/created files

| File | Status | Exact change |
|---|---|---|
| `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r15_acceptance.rs` | Created | R15 harness copied from R13 and hardened with attach identity/authorization gates. Final SHA-256: `712EDB2BB34B5FC35144C2B465AC9FF310A8B97AE5FA703EB27E149A1C637ABE`. |
| `project-management/reports/Stage-3C-5X-P4-R8-R15-Attach-Identity-Authorization-Gate.md` | Created | This report. |

The R13 harness `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r13_acceptance.rs` remains unchanged with SHA-256 `21C49251B872D32EC07C57D84D51801B264FA567B7C4326187B3570B22B6A131`.

No repository source, Runtime Manager source, configuration, credential, backup, protected file, or R11/R8 binary was modified.

### Exact R15 harness modifications

All line numbers below refer to `r15_acceptance.rs`.

| Lines | Change |
|---|---|
| `1`, `9`, `13–18`, `22–26` | Updated module header; imported `std::process::Command`, `applymate_runtime_manager::auth`, and `applymate_runtime_manager::inspect`; added `GetNamedPipeClientProcessId` alongside the existing `GetNamedPipeServerProcessId`. |
| `54–56` | Added constants `APPROVED_R11_SHA256` (`22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`) and `APPROVED_R11_PATH` (`C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe`). |
| `58–93` | Added `AttachIdentity`, `VerifiedIdentity`, `IdentityError`, and `CallerError` types for explicit fail-closed results. |
| `95–181` | Added path/hash/SID comparison helpers and pure decision functions: `path_eq`, `hash_eq`, `sid_eq`, `identity_gate_decision`, `pipe_pid_decision`, `reuse_gate_decision`, `caller_identity_decision`, and `inspect_error`. |
| `183–222` | Added `verify_target_identity()`: inspects the live PID with `inspect::inspect_process`, verifies the expected executable path, computes the executable SHA-256 with `win::sha256_hex`, verifies the process owner SID with `win::process_user_sid`, and returns a `VerifiedIdentity` containing creation time and command-line hash. Any inspection or metadata failure returns an explicit error. |
| `224–252` | Added `VerifiedIdentity::verify_still_same()`: re-inspects the PID before every pipe use and rejects PID reuse, path change, creation-time change, command-line-hash change, hash mismatch, or owner mismatch. |
| `254–269` | Added `verify_caller_identity()`: uses `GetNamedPipeClientProcessId` and `win::process_user_sid()` to verify that the connecting client is this harness process and that its SID matches the authorized SID. |
| `271–276` | Added `parse_attach_args()`: accepts only exactly `--attach <numeric-pid>`. Missing, extra, malformed, or non-numeric arguments return `None`. |
| `278–280` | Added `spawn_allowed_on_attach_failure()` returning `false`. |
| `282–311` | Replaced `open_our_pipe(pipe, helper_pid)` with `open_our_pipe(pipe, verified)`. It verifies pipe-server PID equality, caller PID/SID, and target identity freshness before returning a handle. Any failure closes the handle and returns `None`; there is no retry with a different target. |
| `517–600` | Renamed local parameters from `verified.identity.pid` to `helper_pid` in the read-only process-tree helpers so those helpers remain valid after the main flow stopped storing a raw `helper_pid` variable. No behavior change. |
| `701–792` | Added `mod attach_gate_tests` with 10 focused offline tests. |
| `845–903` | Replaced the R13 spawn-or-attach branch with an attach-required gate. Missing/invalid `--attach`, unavailable current-user SID, or failed target identity prints a blocked verdict and returns before any helper spawn or pipe use. Successful verification prints `ATTACH_IDENTITY_OK=true PID=… PATH_MATCH=true HASH_MATCH=true OWNER_MATCH=true`. |
| End of `main()` | Removed the final `child` cleanup block. The attached helper is intentionally left running; no shutdown or termination mechanism was added. |

The only remaining `Command::new(...)` call sites are read-only PowerShell descendant-inventory helpers (`Command::new("powershell.exe")`). The R13 helper-spawn call `Command::new(exe)` and its `Stdio` import were removed.

Test execution generated debug test artifacts under the temporary client workspace’s `target` directory. No standalone R15 release binary was built; `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\target\release\r15_acceptance.exe` does not exist.

---

## 2. Target PID / executable / hash / owner verification results

R15 now performs the following before opening the control pipe:

1. Requires exactly one numeric PID after `--attach`.
2. Obtains the authorized owner SID from `win::current_user_sid()`; if unavailable, it fails closed.
3. Calls `inspect::inspect_process(pid)` and maps `NotFound`, `AccessDenied`, and `InspectionFailed` to explicit identity errors.
4. Compares the live executable path with `APPROVED_R11_PATH` using canonicalized, case-insensitive comparison.
5. Reads the live executable file and computes SHA-256 with `win::sha256_hex`, comparing case-insensitively with `APPROVED_R11_SHA256`.
6. Calls `win::process_user_sid(pid)` and constant-time compares it with the authorized owner SID.
7. Stores creation time and command-line hash, then rechecks them with `verify_still_same()` on every pipe open to detect PID reuse.

No live harness attach verification was executed against PID `15988`. A read-only system inventory performed at `2026-11-24T09:28:24Z` confirmed the currently observed target attributes:

| Property | Observed value |
|---|---|
| PID | `15988` |
| Process name | `ApplyMate.RuntimeManager.R11.exe` |
| Executable path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| Creation time (UTC) | `2026-11-24T08:35:23.7112570Z` |
| Owner | `OFFICE-DESKTOP\Admin` |
| Executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Child processes | `0` |
| Runtime Manager processes | `1` (PID `15988` only) |
| Listeners on `3308` / `8080` / `8100` | `0 / 0 / 0` |
| Managed runtime processes | `0` |

The observed path, hash, and owner match the approved values. This is read-only corroboration only; the harness gate itself was not run live.

---

## 3. IPC caller PID / SID verification results

### Existing architecture inspected

- The control pipe is created with a current-user-only DACL (`runtime-manager/src/server.rs:171`, `runtime-manager/src/win.rs:281–344`, `runtime-manager/src/win.rs:519–540`).
- The server already has the primitives needed for caller identity checks: `win::named_pipe_client_pid()` (`win.rs:439–450`) and `win::process_user_sid()` (`win.rs:452–502`).
- Those primitives are used for the protected app-key pipe by `SystemCallerAuthorizer::authorize()` (`runtime-manager/src/app_key_auth.rs:45–69`), which verifies the named-pipe client PID and caller SID before allowing the operation.
- The control-pipe request path (`runtime-manager/src/server.rs:582–658`) validates framing, token, session, nonce, and command allowlist, but does **not** call the caller PID/SID helpers before dispatch.

### R15 harness-side check

R15 adds a client-side self-check in `verify_caller_identity()` and calls it on every pipe open:

- `GetNamedPipeClientProcessId` obtains the kernel-reported client PID for the handle.
- `win::process_user_sid()` obtains that client PID’s SID.
- The PID must equal `std::process::id()`.
- The SID must equal the authorized SID obtained from `win::current_user_sid()`.
- Any API failure, zero PID, PID mismatch, or SID mismatch returns `None` from `open_our_pipe()` and aborts the request.

This satisfies the harness-side “verify connecting client PID and SID” requirement and preserves the existing DACL, token, session, and nonce protections. No secret or SID value is printed.

### Remaining server-side blocker

The R11 server itself still cannot reject an unauthorized caller by explicit PID/SID on the control pipe. The exact requirement to close this in a later Runtime Manager release is:

- In the control-pipe accept or pre-dispatch path, call `win::named_pipe_client_pid()` and `win::process_user_sid()`.
- Compare the caller SID against the helper’s expected/current user SID and, if required, compare the caller process identity against an allowlisted executable path/hash.
- Reject and log (`WARN`, no secret material) before `process_request()` reaches token/session/nonce handling or command dispatch.
- Reuse the pattern already implemented for the app-key pipe in `app_key_auth.rs:45–69`.
- Rebuild, reinstall, and re-approve the resulting Runtime Manager hash.

That work requires modifying and rebuilding the Runtime Manager server, which is explicitly out of scope for R15. It was not performed.

---

## 4. Attach-mode no-spawn behavior

R15 removes the R13 fallback that launched the R11 helper when `--attach` was absent.

- `parse_attach_args()` accepts only the exact two-argument form `--attach <numeric-pid>`.
- Missing, malformed, non-numeric, or extra arguments return `None`, causing an immediate blocked verdict and `return` before pipe access or helper spawning.
- The helper spawn branch and `Command::new(exe)` were removed.
- `spawn_allowed_on_attach_failure()` is hard-coded `false` and covered by a test.
- There is no retry path that substitutes a newly spawned helper for a failed attach.
- No shutdown, kill, suspend, or termination mechanism was added.

Therefore normal R15 execution cannot accidentally start a second helper while PID `15988` owns the singleton mutex. Attach is mandatory.

---

## 5. Focused test results

Command executed in the temporary client workspace:

```text
cargo test --bin r15_acceptance
```

Result:

```text
running 15 tests
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
CARGO_TEST_EXIT=0
```

The 10 new `attach_gate_tests` all passed:

| Test | Result |
|---|---|
| `correct_pid_path_hash_owner_passes` | ok |
| `wrong_pid_rejected` | ok |
| `wrong_executable_path_rejected` | ok |
| `hash_mismatch_rejected` | ok |
| `wrong_process_owner_rejected` | ok |
| `missing_metadata_rejected` | ok |
| `pid_reuse_rejected` | ok |
| `unauthorized_caller_identity_rejected` | ok |
| `attach_failure_does_not_spawn` | ok |
| `missing_attach_target_fails_closed` | ok |

The 5 preserved R13 `cookie_replay_tests` also passed. Only pre-existing warnings from the Runtime Manager library (`laravel_probe.rs` unused variables) were emitted. No test connected to PID `15988`, its named pipe, the live database, or HTTP endpoints.

---

## 6. Any remaining server-side blocker

**Blocker:** explicit caller PID/SID enforcement is absent from the R11 control-pipe server.

R15 verifies the harness’s own client PID/SID before sending IPC, but an arbitrary process that satisfies the current-user DACL and obtains the token/session could still issue control requests to the unmodified R11 server. Closing that requires the Runtime Manager server change described in section 3, followed by a new build/install/hash approval. It was not attempted here.

Until that server change exists, attach mode is harness-gated but not server-enforced for caller identity. Do not execute live R13 acceptance unless the owner either approves this residual condition or authorizes the separate Runtime Manager server change.

---

## 7. Final verdict

**PARTIAL.**

Completed:

- target PID existence, path, SHA-256, and owner gates;
- PID-reuse detection with creation time and command-line hash;
- fail-closed behavior for missing/inaccessible metadata and wrong identity;
- client-side pipe caller PID/SID verification;
- mandatory attach arguments with no helper-spawn fallback;
- 15/15 offline tests passing.

Not completed in this scope:

- server-side caller PID/SID authorization in the R11 control pipe;
- live attach or R13 acceptance execution.

Live attach and DB proof remain deferred.

---

## 8. Confirmation of no live state change

| Item | Confirmation |
|---|---|
| Live attach | Not executed; no `--attach 15988` run |
| Named pipe | Not opened against the live helper; no IPC command sent |
| Process | PID `15988` alive, unchanged, not terminated/suspended/restarted/signalled |
| Helper launch | No Runtime Manager helper launched; exactly one Runtime Manager process remains |
| Release binary | No R15 release binary built; installed R11 binary untouched |
| Services | No Start or Stop issued; no MariaDB/Laravel/Worker process started or stopped |
| HTTP | No HTTP request sent |
| Database | No connection, query, migration, DML, schema change, or queue processing |
| Credentials / DPAPI | No credential value accessed, printed, rotated, or changed; protected credential hashes remained matched in the read-only check |
| Backups / protected files | Not modified, replaced, or deleted |
| XAMPP / bystanders | Not touched |
| R11 / R8 binaries | Hashes remained `22F085…B51EC` and `73CC00…771E9` respectively |
| Git | No staging, commit, reset, stash, push, or other Git operation; worktree had `93` entries and `0` staged entries immediately before this report was created |
| Secrets | No secret value exposed in this report or test output |

**End of R15. No live attach or R13 acceptance was performed.**
