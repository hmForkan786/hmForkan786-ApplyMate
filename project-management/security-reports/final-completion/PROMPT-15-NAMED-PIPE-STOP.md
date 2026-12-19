# Prompt 15/20 — Named Pipe Stop Client & Graceful Shutdown Recovery

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Fix the PowerShell named-pipe client defect from Prompt 14 and prove the real Runtime
Manager can stop its complete managed runtime through the authenticated APPLYRM2 pipe.
The IPC protocol, server implementation and security model were not changed.

---

## 1. Root cause (evidence-backed)

Prompt 14's ad-hoc PowerShell client set `ReadTimeout`/`WriteTimeout` on a
`NamedPipeClientStream` before writing the hello request. On .NET Framework
(Windows PowerShell 5.1) those setters throw:

```text
Exception setting "ReadTimeout": "Timeouts are not supported on this stream."
```

Reproduced directly in Prompt 15 (`DEFECT_REPRODUCED=SetValueInvocationException…`).
No request bytes were ever sent in that attempt, so the helper correctly never
received a stop. A second, client-only defect was found by the new fake-server
tests: `Parse-Response` counted the trailing newline as a sixth line
(`-split` keeps the trailing empty element), rejecting valid responses.

## 2. Fix (narrow, client-only)

New persisted client: `installer/src/packaging/runtime_pipe_client.ps1`
- No `ReadTimeout`/`WriteTimeout` assignment anywhere; connect timeout uses
  `Connect(ms)` only, reads loop until the full frame arrives or the pipe closes.
- Exact APPLYRM2 framing preserved (`RmStartSession` equivalent hello on one
  connection, action on a second with session + fresh nonce), UTF-8, 12–4096 bound.
- Response parsing trims the trailing newline; complete framed reads only.
- Exit codes: `0` server OK, `1` transport/protocol, `2` invalid state,
  `3` server error response (code preserved, e.g. `STOP_BLOCKED`).
- Token/session material is read from the state dir and never printed; output is
  JSON `{ok, code, message, command, data_length[, data]}`.
- No `RmShutdown`/`RmRestart`, no process termination, no shell alternatives.

## 3. Regression tests

New `installer/src/tests/test_runtime_pipe_client.py` (6 tests, disposable fake
PowerShell pipe servers in temp dirs):
valid framed exchange (PASS), server `AUTH_FAILED` propagates code+exit 3 (PASS),
incomplete response (2-byte partial frame then close) fails closed exit 1 (PASS),
unavailable pipe times out exit 1 (PASS), invalid state exit 2 without connecting
(PASS), source contract: no unsupported timeout assignment (PASS).

## 4. Real managed-runtime shutdown (fresh isolated layout)

Fresh userdata4 in the Prompt 14 assembled layout; `first-run-complete --execute` →
`completed … runtime_started,healthy,completion_marked port=3313`, processes:
helper 20232, mysqld 20104, php server 13536, python worker 9492, queue 8924, scheduler 13352.

| Check | Result |
|---|---|
| Laravel `GET /api/v1/health` | `{"status":"healthy",…}` 200 |
| Worker `GET /health` | `{"status":"ok","worker":"applymate-browser","version":"1.1.0"}` |
| Pipe `status` | `OK`, `runtime_state=ready`, all roles `registered/verified/healthy` |
| Pipe `health` | `OK`, `lifecycle_state=ready` |
| Pipe `stop` | **`STOP_OK`, client exit 0** |
| MariaDB/Laravel/Worker/queue/scheduler after stop | **all PIDs exited** |
| Ports 3313/8080/8100 after stop | **released (no listeners)** |
| Status after stop | `lifecycle_state=stopped`, queue/scheduler `shutdown_result=graceful` |
| Repeated stop | `STOP_BLOCKED`, client exit 3 (fail-closed, no false success) |

The helper process itself was then stopped by its exact test-owned PID; no unrelated
process was touched and no broad termination was used.

Also verified against the stopped userdata3 runtime: `status`/`health` OK,
`stop` → `STOP_BLOCKED` exit 3 (twice, idempotent fail-closed).

## 5. Failure and security behavior

- Unavailable pipe → exit 1 within the connect timeout.
- Invalid/missing state → exit 2, no connection attempted.
- Server error (`AUTH_FAILED` fake server; `STOP_BLOCKED` real server) → exit 3 with code preserved.
- Incomplete framed response → exit 1, `ok=false`; no partial success is reported.
- Authentication, session binding, replay nonce and identity verification are the
  server's existing mechanisms and were not modified or weakened.

## 6. Test suites

| Suite | Result |
|---|---|
| New pipe-client tests | 6 passed |
| Rust `cargo test --locked` (Prompt 14, before client-only changes) | 872 passed |
| Installer suite | **164 tests, 1 skipped, exit 0** |
| PHP `RuntimeDataPathsTest` | 8 passed |
| Worker orchestrator tests | 25 passed |

Prompt 11/12/13 archives and evidence hashes unchanged (MariaDB `aad30008…`, PHP `59ccaa09…`,
Python `156c7eea…`). Git: 315 entries, 0 staged, 0 stashes.

## 7. Changed files

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/runtime_pipe_client.ps1` (new) | 5,868 | `80c93ee3dcc6bc6deab9512430cce842be9f23120f9724d353423fe08fa5edfc` |
| `installer/src/tests/test_runtime_pipe_client.py` (new) | 6,888 | `a7dac2a6afc1fffc4279b4fba4f78fba1636af418ae0c3d125ceb4c4ba71ac2f` |
| `backend/app/Support/RuntimeDataPaths.php` | 6,221 | `945efca5c7a6d9e2ab0a894663299961afc40357d40f105c5ccd8116c21910b7` |
| `backend/bootstrap/app.php` | 7,555 | `c84ccc5e2e87d278e7ee98d0f9f72190d61c792a7fdf9bcceebed8205a0607e3` |
| `worker/runtime_orchestrator.py` | 30,188 | `b3531c3a27c497cc2a7fcfac6ab5818e79fe783600da3f380c38e410bd7c8d5c` |
| `runtime-manager/src/service_spec.rs` | 29,296 | `7cb34f84255d42fd1032175b46b538eaa99b7d135956195c2ab83f29c59043ed` |
| `runtime-manager/src/first_run_complete.rs` | 51,954 | `e45a99b10dcdac4646bfe19e7a6da96c03e43a2628566d3f54b837ec05597bde` |
| `runtime-manager/tests/install_layout.rs` | 25,457 | `1e15940175cdb74885549730449b2494089197f0f698876f30dfe85b196af1bb` |

(The last six files carry the Prompt 14 cache-path/resume fixes proven by this prompt's live run.)
No file inside the Prompt 15 target temp workspace was cleaned up; logs remain in
`%TEMP%\opencode\ApplyMate-Prompt15-Pipe` and the Prompt 14 layout/userdata trees.

## 8. Final verdict

1. Root cause identified: **PASS**
2. PowerShell client defect fixed: **PASS**
3. IPC protocol preserved: **PASS**
4. Request framing and encoding: **PASS**
5. Response parsing and exit propagation: **PASS**
6. Regression tests: **PASS**
7. Real PHP shutdown: **PASS**
8. Real Python Worker shutdown: **PASS**
9. MariaDB graceful shutdown: **PASS**
10. Queue worker and scheduler shutdown: **PASS**
11. Complete managed-runtime stop: **PASS** (`STOP_OK`, all PIDs exited, ports released)
12. Process ownership and isolation: **PASS**
13. Failure handling: **PASS** (`STOP_BLOCKED` exit 3 on repeated stop; transport/invalid-state exits 1/2)
14. Port release: **PASS**
15. Preservation checks: **PASS**

**Overall: `PASS — Named-pipe shutdown and managed lifecycle fully qualified`**
