# Stage 3C-5X-P4-R8-R14 — Attach-Mode Feasibility Review

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R14  
**Type:** Read-only technical review of attach mode for Runtime Manager PID `15988`  
**Verdict:** **PARTIAL** — attach mode is technically feasible and does not create a second helper, but required programmatic identity/hash/owner and explicit caller-authorization checks are missing from the attach path.

No `--attach` was executed. No helper, service, database, HTTP request, process, credential, source file, configuration, or Git state was changed.

---

## 1. Exact files and code locations inspected

| File | Locations inspected | Purpose |
|---|---|---|
| `C:\Users\Admin\AppData\Local\Temp\opencode\rm-client\src\bin\r13_acceptance.rs` | `51–65` (`open_our_pipe`), `249–269` (`request`), `510–511` (`exe` constant), `527–569` (`--attach` parse and spawn/attach branch), `601–841` (live flow) | Harness attach implementation and full R13 flow |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\main.rs` | `1–7` (command contract), `20–47` (`command_kind`), `57–93` (`print_usage`) | Runtime Manager CLI surface |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\server.rs` | `147–155` (singleton), `171–182` (DACL/secrets), `582–658` (request authentication), `661–687` (dispatch), `765–825` (status/health), `827` (preflight), `1043–1092` (stop), `1160–1204` (logs) | IPC authentication, authorization and command surface |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\protocol.rs` | `30–47` (`ALLOWED_COMMANDS`), `49–62` (`Request`), `289–314` (parse validation/allowlist) | Framing, fields and command allowlist |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\auth.rs` | `45–53` (`constant_time_eq`), `63–80` (`verify`) | Token verification |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\state.rs` | `75–116` (`load_token`), `119–138` (`install_id`, `pipe_name`) | Pipe endpoint and token loading |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\win.rs` | `281–344` (`CurrentUserDacl`), `383–435` (`current_user_sid`), `438–450` (`named_pipe_client_pid`), `452–502` (`process_user_sid`), `504–517` (`acquire_singleton`), `519–540` (`create_server_pipe`) | OS-level DACL, caller SID helpers and singleton enforcement |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\app_key_auth.rs` | `45–69` (`SystemCallerAuthorizer::authorize`) | Caller SID/process-identity check used on the app-key pipe |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\src\inspect.rs` | `125–175` (`inspect_process`, `query_executable_path`) | Process identity utilities available in the crate |
| `project-management/reports/Stage-3C-5X-P4-R8-R13-DB-Proof-Harness-Correction.md` | PID identity section | Prior read-only evidence for PID `15988`; not reused as a programmatic gate |

---

## 2. How `--attach` works

`--attach` is **not a Runtime Manager CLI option**. `runtime-manager/src/main.rs` explicitly documents at lines `1–7` that there are no `start`, `stop`, `retry` or `adopt` commands, and `print_usage()` at lines `57–93` lists only provisioning commands and `serve`. The installed R11 binary therefore has no supported `--attach` mode.

`--attach` exists only in the R13 acceptance harness at `r13_acceptance.rs:527–531`:

```rust
let attach_pid: Option<u32> = std::env::args()
    .nth(1)
    .filter(|arg| arg == "--attach")
    .and_then(|_| std::env::args().nth(2))
    .and_then(|value| value.parse().ok());
```

Behavior at `r13_acceptance.rs:533–569`:

- With `--attach <pid>`, the harness prints `ATTACHED_HELPER_PID=<pid>` and sets `child = None`.
- It does **not** execute `Command::new(exe).spawn()`.
- Without `--attach`, it launches the R11 helper with `serve --state-dir …` and stderr redirected to `r13-acceptance-stderr.txt`.

The pipe name is derived from the state directory via `state::pipe_name()` (`state.rs:133–138`), not supplied by the caller. Every IPC call goes through `request()` (`r13_acceptance.rs:249–269`), which calls `open_our_pipe()` (`r13_acceptance.rs:51–65`). That function opens the named pipe and calls `GetNamedPipeServerProcessId`; it accepts the connection only when the pipe server PID equals the `--attach` PID.

After attaching, the harness runs the same flow as R12: `hello`, `preflight`, `start`, status readiness polling, smoke probes, DB round-trip, `stop`, and post-Stop verification (`r13_acceptance.rs:601–841`).

**Conclusion:** `--attach 15988` connects to the existing named-pipe server rather than launching another helper. It does not touch the singleton mutex; the mutex remains owned by the already-running helper (`server.rs:152–155`, `win.rs:504–517`).

---

## 3. PID and executable identity verification behavior

### What is verified

- The supplied PID is compared with the named-pipe server PID on the initial `hello` connection and on every subsequent `request()` (`r13_acceptance.rs:51–65`, `249–269`). This prevents connecting to a different pipe instance whose server PID differs from the supplied value.
- The state directory determines the pipe endpoint (`state.rs:133–138`), so the caller cannot choose an arbitrary pipe name.
- Control-pipe access is restricted by a current-user-only DACL (`server.rs:171`, `win.rs:281–344`, `win.rs:519–540`).

### What is **not** verified by attach mode

| Required check | Result |
|---|---|
| Target PID belongs to expected executable path | **Not verified.** `r13_acceptance.rs` never calls `inspect_process()` or `QueryFullProcessImageNameW` for the attach PID. |
| Expected R11 executable hash | **Not verified.** The only `exe` constant (`r13_acceptance.rs:511`) is used in the spawn branch. The attach branch performs no SHA-256 check. |
| Target owner | **Not verified programmatically.** PID `15988` was externally verified as `OFFICE-DESKTOP\Admin` in R13, but attach code does not query or compare ownership. |
| Target creation time / command line | **Not verified.** `inspect.rs:125–175` provides these capabilities, but the harness does not use them for attach. |
| Singleton ownership | **Not verified by the harness.** It is indirectly respected because no second process is launched. The mutex is created/acquired only by `server.rs:147–155`. |

The Runtime Manager crate contains process-inspection utilities (`inspect.rs:125–175`) and caller SID helpers (`win.rs:438–502`), but they are used for managed service identity and the app-key pipe, not for the harness attach path.

**Conclusion:** attach mode verifies pipe-server PID equality only. It does not verify executable identity, expected R11 hash, or process ownership.

---

## 4. IPC authorization and supported operations

### Authorization chain on the control pipe

`server.rs:582–658` processes every request:

1. `protocol::parse_request()` enforces framing, required fields, token format, nonce format and the command allowlist (`protocol.rs:289–314`).
2. `auth::verify()` checks token expiry and constant-time token equality (`auth.rs:63–80`).
3. The current helper session is required on all requests except `hello` (`server.rs:606–622`); `hello` returns the per-process session generated at `server.rs:157–162`.
4. A replay cache rejects stale or reused nonces (`server.rs:624–656`).
5. Only then is the command dispatched (`server.rs:658`).

The named pipe itself is created with a current-user-only DACL (`server.rs:171`, `win.rs:281–344`, `win.rs:519–540`).

### Caller authorization gap

`win.rs` provides `named_pipe_client_pid()` (`438–450`) and `process_user_sid()` (`452–502`), and `app_key_auth.rs:45–69` uses them to verify caller SID against the current process SID for the app-key pipe. The control pipe does **not** perform that explicit caller PID/SID check. Its caller authorization is therefore:

- OS-level current-user DACL, plus
- possession of the state-dir token, plus
- possession of the current per-process session, plus
- a fresh nonce.

That is meaningful authorization, but it is not an explicit caller identity check in the control dispatch path.

### Supported operations

`protocol.rs:36–47` allowlists:

```text
hello, ping, status, health, logs, preflight, start, stop, app_key, runtime_config
```

`server.rs:661–687` dispatches:

| Command | Capability | Notes |
|---|---|---|
| `hello` | Token-authenticated bootstrap | Returns only current helper session; no action data |
| `ping` | Authenticated liveness | Read-only |
| `status` | Canonical lifecycle/orchestration status | Read-only (`server.rs:765–805`) |
| `health` | Helper/state-store health | Read-only (`server.rs:807–825`) |
| `logs` | Bounded tail of helper log | Last 64 lines, redacted and length-capped (`server.rs:1160–1204`) |
| `preflight` | Install/runtime preflight snapshot | Read-only; paginated |
| `start` | Start MariaDB → Laravel → Worker | Privileged lifecycle action |
| `stop` | Graceful authenticated stop | Privileged lifecycle action; fail-closed gates retained (`server.rs:1043+`) |
| `app_key` / `runtime_config` | Separate protected-delivery pipes | Not used by the attach flow; app-key pipe has explicit caller SID checks |

There is no `shutdown` command for terminating the helper itself, and no attach-specific command restriction. Any caller that satisfies control-pipe authorization can issue `start` or `stop`.

---

## 5. Whether `r13_acceptance.rs` supports an existing helper

**Yes, technically.** The harness supports an already-running helper through `--attach <pid>` and skips its own spawn branch (`r13_acceptance.rs:527–569`). It would not launch a second Runtime Manager if invoked with `--attach 15988`.

**It also still launches its own helper by default.** If invoked without `--attach`, it executes the R11 `serve` command at `r13_acceptance.rs:537–567`. Therefore any future run must explicitly include `--attach 15988`; otherwise a second helper would be attempted and blocked by the singleton mutex.

Required integration changes before treating attach as authorized-safe:

1. Add a pre-attach identity gate that resolves the supplied PID to executable path, creation time, command line and owner, then compares against the expected R11 path/hash before opening the pipe.
2. Add (or formally accept) an explicit caller-authorization check for the control pipe, or document that the current-user DACL plus token/session is the approved authorization mechanism.
3. Optionally add a read-only singleton/mutex check before issuing IPC Start, so attach refuses if another Runtime Manager process appears.
4. Do **not** add a Runtime Manager `--attach` CLI: the installed helper has no such command and the attach mechanism belongs in the harness.

No such integration changes were made in R14.

---

## 6. Safe and technically feasible for R13?

**Technically feasible:** yes.

- PID `15988` is a live R11 helper with the expected executable hash, owned by the expected user, with zero managed children and zero managed listeners (verified read-only in R13 and re-confirmed in this review).
- The named-pipe endpoint is derived from the state directory and the harness can verify the pipe server PID.
- IPC supports all operations the R13 flow needs: `hello`, `preflight`, `start`, `status`, `health`, `stop`.
- Attach mode does not spawn a second helper and does not violate the singleton mutex.

**Not yet verified safe:** because the attach path itself does not check target executable hash, owner, or explicit caller identity. External read-only evidence is not the same as a programmatic gate.

**Service-state note:** PID `15988` currently has no MariaDB, Laravel or Worker children. A real R13 DB proof cannot be completed without issuing IPC `start` (and later `stop`). It would not “restart” an already-running service stack, but it necessarily changes service state. This review did not issue those commands.

---

## 7. Exact blockers or missing capabilities

| # | Blocker / missing capability | Impact |
|---:|---|---|
| 1 | Runtime Manager has no `--attach` CLI; attach is harness-only (`main.rs:1–7`, `57–93`). | Attach is an unapproved harness convention unless owner-authorized. |
| 2 | Attach path verifies only pipe-server PID equality (`r13_acceptance.rs:51–65`). | A PID-reuse or wrong-binary scenario is not programmatically excluded. |
| 3 | No expected R11 executable SHA-256 check in attach branch (`r13_acceptance.rs:510–569`). | Cannot prove attached target is the approved binary without external evidence. |
| 4 | No programmatic owner check in attach branch. | Cannot prove attached target is owned by the expected account. |
| 5 | Control pipe has no explicit caller PID/SID check (`server.rs:582–658`); SID helpers are used only for app-key pipe (`app_key_auth.rs:45–69`). | Caller authorization relies on DACL + token/session rather than explicit identity. |
| 6 | Harness still spawns a helper when `--attach` is omitted (`r13_acceptance.rs:537–567`). | A future invocation must be exact; otherwise a second helper is attempted. |
| 7 | No supported helper shutdown command. | After a live run, PID `15988` would remain alive; owner review is still required. |

None of these blockers was changed or implemented in R14.

---

## 8. Verdict

**PARTIAL.**

Verified:

- attach mode connects to the existing named-pipe server instead of launching another helper;
- the existing singleton mutex is not violated by attach;
- IPC supports status, health, logs, preflight, Start and Stop;
- the R13 harness can attach to an already-running helper via explicit `--attach <pid>`;
- PID `15988` remains a valid R11 helper with no children or listeners.

Not verified:

- programmatic expected-executable hash verification;
- programmatic target owner verification;
- explicit control-pipe caller PID/SID authorization.

Therefore attach mode is **technically feasible but not yet verified safe** for an authorized R13 DB-proof acceptance. It must not be executed until the owner explicitly authorizes attach usage or approves the missing identity/authorization gates.

---

## 9. Confirmation of no state change

| Item | Confirmation |
|---|---|
| Process | PID `15988` not terminated, signalled, suspended, restarted or queried via IPC |
| `--attach` | Not executed |
| Helper launch | None; no Runtime Manager process was started |
| Services | No Start or Stop command issued; MariaDB/Laravel/Worker not started or stopped |
| HTTP / DB | No HTTP request and no database operation performed by this review |
| Source files | No source file changed |
| Configuration | No configuration changed |
| Credentials / DPAPI | No credential accessed, printed, rotated or changed |
| Databases / queues | No DML, migration, schema change, record change or queue processing |
| Git | No staging, commit, reset, stash, push or other Git state change |
| Backups / protected files | Preserved; no replacement or deletion |
| Build / reinstall | None |
| XAMPP / bystanders | Not touched |
| Secret values | None accessed or exposed |

**Final note:** This report contains findings only. No fix was implemented. Wait for explicit owner approval before any attach execution or harness integration change.
