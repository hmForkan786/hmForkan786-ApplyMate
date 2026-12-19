# Stage 3C-5X-P4-R8-R16 — Server-Side Control-Pipe Authorization

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R16  
**Type:** Runtime Manager server-side caller identity enforcement  
**Verdict:** **PASS** — implementation, focused tests, formatting, and a separate x64 Release build all completed. No live attach, IPC, install, or service action was performed.

---

## 1. Exact files inspected and changed

### Inspected

| File | Locations inspected | Purpose |
|---|---|---|
| `runtime-manager/src/server.rs` | `1–48`, `90–133`, `147–273`, `275–319`, `444–507`, `550–687`, `1209–1302`, `2139–2210` | Named-pipe creation, DACL use, connection loop, App Key authorizer pattern, control request auth/dispatch boundaries, test fixtures and new tests |
| `runtime-manager/src/win.rs` | `281–344`, `383–502`, `504–540` | `CurrentUserDacl`, `current_user_sid`, `named_pipe_client_pid`, `process_user_sid`, `acquire_singleton`, `create_server_pipe` |
| `runtime-manager/src/app_key_auth.rs` | `1–182` | Existing server-side caller PID/SID authorizer; noted its SID-only fallback is not strict enough for the control pipe |
| `runtime-manager/src/protocol.rs` | `30–47`, `49–62`, `289–314` | Command allowlist, request fields, parse-time validation |
| `runtime-manager/src/auth.rs` | `41–80` | `constant_time_eq` and `auth::verify` token checks |
| `runtime-manager/src/replay.rs` | `1–60` | Nonce replay cache and fail-closed policy |
| `runtime-manager/src/inspect.rs` | `1–40`, `125–175` | `inspect_process`, `LiveIdentity`, `InspectionError` categories |
| `runtime-manager/src/lib.rs` | `1–57` | Module registration |

### Changed

| File | Status | Exact change |
|---|---|---|
| `runtime-manager/src/control_pipe_auth.rs` | Created | New strict server-side control-pipe caller authorizer. Final SHA-256: `B3F4093E44FB42DAA6F70A25934AF76B3189C956546AEBDE856BD71E5673532D`. |
| `runtime-manager/src/server.rs` | Modified | Added the authorized SID and control authorizer to `WorkerConfig`, captured the SID at startup, enforced identity before request read/dispatch, and added regression tests. Final SHA-256: `1F0A5BD7C4E7C03D573F7CFAE196788BD3516B04D890482B162435EDA44011DB`. |
| `runtime-manager/src/lib.rs` | Modified | Registered `pub mod control_pipe_auth;` at line `12`. Final SHA-256: `4E7DBC5FC88C780E78A808924B3FEB49BC55A76418F7D5D337AA4862670815BC`. |

No other source, configuration, credential, backup, protected file, installed binary, or report from R11–R15 was changed.

---

## 2. Server-side PID verification implementation

New module `runtime-manager/src/control_pipe_auth.rs`:

- `ClientIdentitySource` (`58`) abstracts the kernel-reported client PID source.
- `NamedPipeClientIdentitySource` (`63–76`) wraps a connected named-pipe server handle and calls `win::named_pipe_client_pid`.
- `SystemControlCallerAuthorizer::authorize` (`91–124`) samples the client PID **twice** from the pipe connection.
- `capture` (`127–133`) and `capture_with` (`135–169`) require:
  - PID not zero;
  - successful `inspect_process(pid)`;
  - `LiveIdentity.pid == supplied PID`;
  - successful token-derived SID extraction.
- `evaluate` (`171–197`) rejects if the two PID samples differ, if either snapshot’s identity changed, or if the process exited between samples.

PID failure handling is explicit:

| Failure | Result |
|---|---|
| Missing/zero client PID or API failure | `ClientPidUnavailable` |
| `inspect_process` returns `NotFound` | `ProcessExited` |
| `inspect_process` returns `AccessDenied` or `InspectionFailed` | `ProcessInspectionFailed` |
| `LiveIdentity.pid` disagrees with pipe PID | `IdentityMismatch` |
| PID changes or identity fields differ between samples | `PidReuse` |

All variants are mapped to the generic client-visible code `CALLER_UNAUTHORIZED`; a stable reason is logged locally without PIDs, SIDs, tokens, or paths.

`runtime-manager/src/server.rs`:

- `authorized_client_sid` and `control_authorizer` fields added at `130` and `133`.
- Startup captures the explicit authorized account SID with `win::current_user_sid()?` at `184`.
- Production `WorkerConfig` sets `SystemControlCallerAuthorizer` at `248`.
- `serve_instance` creates `NamedPipeClientIdentitySource` and authorizes at `310–340`, immediately after connection and before `read_request`.

`win::named_pipe_client_pid` uses `GetNamedPipeClientProcessId`; `inspect_process` and `win::process_user_sid` use `PROCESS_QUERY_LIMITED_INFORMATION` and `TOKEN_QUERY`. No broad process privilege is requested.

---

## 3. Server-side SID verification implementation

- The authorized SID is captured once at helper startup from `win::current_user_sid()` (`server.rs:184`) and stored in `WorkerConfig.authorized_client_sid`.
- No client-supplied SID is accepted. The SID used for comparison comes only from `win::process_user_sid(client_pid)`, which reads the connected client process token.
- `control_pipe_auth::evaluate` uses `auth::constant_time_eq` for SID comparisons at `171–197`.
- Both SID samples must equal the startup-captured authorized SID, and the two samples must equal each other.
- SID/token failures fail closed:

| Failure | Result |
|---|---|
| `OpenProcessToken` / `GetTokenInformation` failure | `ClientSidUnavailable` |
| Empty SID | `ClientSidUnavailable` |
| SID differs from authorized SID | `SidMismatch` |

The app-key pipe’s existing SID-only fallback in `app_key_auth.rs` was deliberately **not** reused for the control pipe; every PID, inspection, or SID failure here rejects the connection.

---

## 4. Authorization boundary and protected IPC operations

The new check is in `serve_instance` (`server.rs:310–340`) before `read_request` (`550+`), `process_request` (`583+`), and `dispatch` (`661+`). On failure the server logs `control_caller_rejected`, writes a framed `CALLER_UNAUTHORIZED` response, disconnects, and `continue`s without reading a command.

There is no alternate control-pipe path to `process_request`; the only call site remains the post-authorization branch in `serve_instance`.

Protected by the same boundary:

- `hello`
- `ping`
- `status`
- `health`
- `logs`
- `preflight`
- `start`
- `stop`

`protocol::ALLOWED_COMMANDS` also contains `app_key` and `runtime_config`, which are served by the separate SID-validated App Key pipe with its own challenge, token marker, and replay controls. They are not reachable through the control-pipe dispatch path.

The server test `every_control_ipc_command_is_behind_the_identity_boundary` builds a valid request for every allowlisted control command and confirms the identity check rejects first.

---

## 5. Existing security controls preserved

All pre-existing controls remain active and unchanged:

- current-user-only named-pipe DACL (`server.rs:171`, `win.rs:281–344`, `win.rs:519–540`);
- singleton mutex acquisition (`server.rs:154–155`, `win.rs:504–517`);
- per-helper in-memory session identifier (`server.rs:157–162`);
- token verification via `auth::verify` (`server.rs:596–604`, `auth.rs:63–80`);
- session validation with `hello` bootstrap exception (`server.rs:606–622`);
- atomic nonce replay cache with fail-closed capacity handling (`server.rs:624–656`, `replay.rs`);
- command allowlist in `protocol::parse_request` (`protocol.rs:289–314`);
- App Key pipe SID/process authorization, challenge, zero-token marker, and replay cache (`server.rs:444–507`, `app_key_auth.rs`);
- graceful Stop operation guard and activity gates (`server.rs:1043+`).

The regression test `existing_token_session_and_replay_controls_remain_active` verifies invalid token, stale session, and nonce replay are still rejected after the new identity gate was added.

---

## 6. Focused offline test results

Validation commands were run from `runtime-manager` with the VS x64 developer environment:

```text
cargo test --lib
cargo fmt --check
```

Results:

```text
running 521 tests
test result: ok. 521 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
CARGO_TEST_EXIT=0
FMT_CHECK_EXIT=0
```

New `control_pipe_auth::tests` (9/9 passed):

| Test | Result |
|---|---|
| `authorized_pid_and_sid_are_verified` | ok |
| `unauthorized_sid_is_rejected` | ok |
| `invalid_or_unavailable_client_pid_is_rejected` | ok |
| `process_exit_during_verification_is_rejected` | ok |
| `pid_reuse_or_identity_mismatch_is_rejected` | ok |
| `token_access_failure_fails_closed` | ok |
| `sid_extraction_failure_fails_closed` | ok |
| `inspection_unavailability_fails_closed` | ok |
| `client_visible_code_is_generic_and_reason_is_stable` | ok |

New `server::tests` (3/3 passed):

| Test | Result |
|---|---|
| `unauthorized_control_caller_is_rejected_before_dispatch` | ok |
| `every_control_ipc_command_is_behind_the_identity_boundary` | ok |
| `existing_token_session_and_replay_controls_remain_active` | ok |

All tests used pure fixtures or test doubles. No test connected to a live Runtime Manager pipe, issued IPC, touched a service, or accessed the database.

---

## 7. x64 Release build result

Built with a separate target directory so no existing build output or installed binary was overwritten:

```text
CARGO_TARGET_DIR=C:\Users\Admin\AppData\Local\Temp\opencode\r16-release-target
cargo build --release --target x86_64-pc-windows-msvc
```

Result:

```text
CARGO_BUILD_EXIT=0
Finished `release` profile [optimized]
```

| Property | Value |
|---|---|
| Artifact path | `C:\Users\Admin\AppData\Local\Temp\opencode\r16-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Size | `4,023,296` bytes |
| Target | `x86_64-pc-windows-msvc` |
| Built after final source edits | Yes; source hashes recorded in section 1 |
| Installed or executed | No |

Only four pre-existing library warnings were emitted (`status`, `keys`, and unused `ProductionHealthProbe`); no new unused-import warning remains. The artifact process count was `0`; the new binary was never launched.

---

## 8. Remaining limitations or blockers

No implementation blocker remains for this stage.

Documented limitations:

1. **No live acceptance performed by design.** The new binary was not installed or executed, so live attach/R13 DB proof remains deferred to owner authorization.
2. **SID policy source.** The authorized SID is the helper process’s current user SID captured at startup, matching the pipe DACL. If a different externally configured account must be authorized, that is a separate policy/configuration change.
3. **PID-race boundary.** The server double-samples the kernel-reported client PID and its identity; detected exit/reuse/mismatch fails closed. The extremely narrow interval between the two samples is inherent to the available named-pipe API and is not closed by client-supplied data.
4. **Installed helper unchanged.** The live helper still runs the previously installed R11 binary; this report does not claim live enforcement by PID `15988`.

---

## 9. Final verdict

**PASS.**

- Server-side client PID is obtained from the named-pipe connection, never from the client payload.
- Client SID is obtained from the client process token and constant-time compared to an explicitly captured authorized SID.
- Inaccessible PID, token, SID, or process metadata fails closed.
- Process-exit and PID-reuse races are detected by double sampling and identity comparison.
- The check runs before any control command is read, parsed, authenticated, or dispatched.
- All 521 library tests pass, including 12 new focused tests.
- A separate x64 Release artifact was built and hashed, with no install or execution.

---

## 10. Confirmation of no live state change

| Item | Confirmation |
|---|---|
| Live process | No process attached, signalled, suspended, restarted, terminated, or otherwise interacted with via IPC |
| PID `15988` | Not queried by attach or IPC; no assumption about its current state was used |
| Named pipe | No connection made to any existing live Runtime Manager pipe |
| IPC | No IPC command sent |
| New artifact | Built only; never executed; process count `0` |
| Services | No Start or Stop issued; no service state changed |
| HTTP | No HTTP request sent |
| Database | No connection, query, migration, DML, schema change, or queue processing |
| Credentials / DPAPI | No credential value accessed, printed, rotated, or changed; all seven protected credential hashes still matched baseline in the read-only check |
| Backups / protected files | Not modified, replaced, or deleted |
| Installed R11 binary | Unchanged; SHA-256 still `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| Installed R8 binary | Unchanged; SHA-256 still `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` |
| Install / reinstall | Not performed |
| XAMPP / unrelated databases | Not touched |
| Git | No stage, commit, reset, stash, push, or other Git operation; index/ref state unchanged; `0` staged entries immediately before this report was created |
| Secrets | No password, token, APP_KEY, DPAPI value, session, or SID value exposed |

**End of R16. Do not install the new binary or perform live attach/R13 acceptance without separate owner authorization.**
