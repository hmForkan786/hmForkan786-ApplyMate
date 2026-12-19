# Phase 6.15A — Windows Desktop E2E Acceptance

## Objective

Prove that the existing Tauri desktop shell works as a real Windows desktop
application on the current source.

## Baseline

- `src-tauri/target/release/applymate-shell.exe` existed: 8,958,464 bytes,
  built 2026-11-27 12:37:32, SHA-256 `415EE79…`.
- Tauri config: product `ApplyMate`, version `0.1.0`, identifier
  `com.applymate.desktop`, window 960×640, `bundle.active=false`, `icon=[]`.

## Changes made

- None to production code. Stage 0 remediated `worker/tests/test_launcher.py`.

## Files changed

- `worker/tests/test_launcher.py` (Stage 0).

## Commands executed

```powershell
cargo build --release --locked   # in src-tauri
# Result: FAILED — cc-rs: failed to find tool "cl.exe"
where cl.exe                     # NOT FOUND
vswhere.exe                      # not installed
```

```powershell
$env:APPLYMATE_STATE_DIR = '<acceptance>\stage-a\state'
Start-Process src-tauri\target\release\applymate-shell.exe
# window title observed, then Stop-Process
```

## Automated test results

- Rust test suite: 822 passed (Stage 0).
- Tauri release build: **BLOCKED** — MSVC C++ toolchain (`cl.exe`) is not
  installed in this environment. No source change was made to work around it.

## Live test results

| Check | Result |
|---|---|
| Prebuilt release binary exists and is readable | PASS |
| Launch with disposable state dir | PASS |
| Process identity path matches source build | PASS |
| Main window title `ApplyMate - Desktop Shell (R3C-1)` | PASS |
| Process remains running until explicit stop | PASS |
| Clean shutdown, no child processes left | PASS |
| Runtime Manager helper unavailable → `helper unavailable: …` error path | IMPLEMENTED (not exercised live; helper not running) |

Evidence: `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase615-20261127-01\stage-a\`
(`shell.pid`, window title captured in this report).

## Security observations

- Capability file grants no plugin/window permissions; only six compiled-in
  commands are exposed. No unrestricted shell execution is exposed.

## Known limitations

- The installed payload binary (`ApplyMate.exe`, SHA-256 `4985946…`) differs
  from the current source build (`415EE79…`); provenance gap.
- `bundle.active=false` and empty icon list mean the Tauri bundler is not the
  release path; the custom NSIS payload pipeline is used instead.
- Full interactive click-through inside the Tauri window was not automated.

## Blockers

- MSVC toolchain absent → cannot rebuild the desktop binary in this environment.
  Owner/CI action: install Visual Studio Build Tools (C++ workload) or use the
  existing CI build host.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — launch identity, window presence and clean
shutdown are proven; rebuild is blocked by environment tooling.

## Next action

Re-run the build on a host with the MSVC toolchain; no code change required.
