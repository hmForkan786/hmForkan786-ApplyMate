# Runtime Manager — Phase 2A Diagnosis Report

**Date:** 2026-12-02  
**Scope:** Read-only diagnosis of unexpected post-Start-08 shutdown. No Phase 2 acceptance, no Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E.  
**Project root:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**Source revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (working tree dirty from prior accepted/uncommitted work; no new product source changes made in this diagnosis)  
**Runtime binary SHA-256:** `B175E303618BB432657839054DA38B5ECC13C73FA081181AC2EA40A3DA61C398` (`runtime-manager\target\release\applymate-runtime-manager.exe`)  
**Verdict:** **PHASE 2A DIAGNOSIS COMPLETE — ROOT CAUSE CONFIRMED**

## Evidence Reviewed (read-only)

- `project-management/reports/Runtime-Manager-Phase-2-Acceptance-Report.md`
- `project-management/reports/Runtime-Manager-Remediation-Report.md`
- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2-Run-20261202-03\evidence\*` (start/preflight/stop/status, serve logs, IPC session files, queue/scheduler evidence)
- `...\payload\userdata\helper.log`
- `...\payload\userdata\mariadb\mariadb-error.log`
- `...\payload\userdata\mariadb\stdout.log`, `stderr.log`
- `...\start-helper-02.cmd`, `phase2-ipc.ps1`
- Runtime Manager source: `main.rs`, `start_lifecycle.rs`, `command_supervision.rs` (console/control-handler inspection)

No historical evidence artifacts were modified or deleted.

## Shutdown Timeline

All times local unless marked UTC. Key correlation uses file timestamps and embedded log timestamps.

| Time | Source | Observation |
|---|---|---|
| 12:22:36 | `phase2-session-07.txt` / start-08 flow | Helper session established for final run. |
| 12:23:05 | `start-08.txt` LastWriteTime | `START_OK`, all 5 services running/ready on 3313/8080/8100. |
| 12:22:43 | `serve-03.err.log` | PHP dev server started on 127.0.0.1:8080. |
| 12:22:xx | `serve-03.err.log` | Uvicorn started on 127.0.0.1:8100 (PID 16836 in log). |
| 06:39:00–06:45:01 UTC (12:39:00–12:45:01 local) | `serve-03.out.log` | Managed scheduler executed `job-sources:scheduled`, `acceptance-probe`, and `saved-searches:alerts` every minute; final `acceptance-probe` DONE at 06:45:01 UTC. |
| 12:45:00.501–12:45:00.581 | `helper.log` ts_ms 1796193900501–1796193900581 | Normal app-key challenge/response activity (scheduler child/config access), including `APP_KEY_PREVIOUS_MISSING` response. |
| 12:45:05.966–12:45:07.766 | `helper.log` ts_ms 1796193905966–1796193907766 | Normal pipe connect timeouts; **last helper log line**. No `stop_requested`, no shutdown lifecycle event, no crash/error log. |
| 12:45:17 | `mariadb\mariadb-error.log` | `Aborted connection 5 ... applymate_app ... (Got an error reading communication packets)` — consistent with abrupt client/runtime loss. |
| 12:45:18 | `mariadb\mariadb-error.log` | `console_event_handler: received CTRL_CLOSE_EVENT event, terminating` |
| 12:45:18 | `serve-03.err.log` LastWriteTime | File ends with literal `^C` (bytes `5e 43 0d 0a` / `0a` tail). |
| 12:45:01 | `serve-03.out.log` LastWriteTime | Scheduler stdout ends at successful acceptance-probe run; no graceful shutdown lines. |
| Post-12:45:18 | Process/listener inspection | No helper, no phase listeners on 3313/8080/8100, no Phase2 payload processes observed. |

## Confirmed Root Cause

**The isolated runtime was attached to a console and received a console close event, causing abrupt termination.**

Definitive evidence:

1. **MariaDB logged the console event directly:**  
   `2026-12-02 12:45:18 0 [Note] console_event_handler: received CTRL_CLOSE_EVENT event, terminating` (`payload\userdata\mariadb\mariadb-error.log`).
2. **Helper stopped abruptly with no lifecycle shutdown:** `helper.log` ends at 12:45:07.766 with normal pipe timeouts; no `stop_requested`, no stop lifecycle, no graceful service-stop events.
3. **serve stderr captured console interruption marker:** `serve-03.err.log` ends with literal `^C` and LastWriteTime 12:45:18 PM.
4. **All runtime processes/listeners disappeared** without a managed stop record.

## Why the Console Event Reached the Runtime

The acceptance harness launched the helper through:

- `start-helper-02.cmd`:
  ```bat
  "...\applymate-runtime-manager.exe" serve ... 1>"...\serve-03.out.log" 2>"...\serve-03.err.log"
  ```
- Invoked via `Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{CommandLine=('cmd.exe /c "' + ... + '"')}` (WMI `Win32_Process.Create`) with no `ProcessStartupInformation`/creation flags.

This launch pattern inherits/attaches console behavior by default in an interactive user session. With no detached/no-window/new-console isolation, a console close/Ctrl event delivered to that console can terminate `cmd.exe`, the helper, and console-attached children.

### Process-group nuance

- Runtime Manager sets `CREATE_NEW_PROCESS_GROUP` only for Laravel/queue/scheduler PHP commands (`start_lifecycle.rs::process_creation_flags`).
- MariaDB and Python worker are launched with flags `0` (same process group/console attachment characteristics).
- Runtime Manager has no `SetConsoleCtrlHandler`; command supervision only sends `GenerateConsoleCtrlEvent(1, pid)` for child graceful stop.
- MariaDB explicitly logs `CTRL_CLOSE_EVENT`, confirming console-event delivery.

The disappearance of queue/scheduler (their own process group) is consistent with abrupt helper/DB loss and orphan termination over time, but the direct console event is proven for MariaDB and the overall runtime died abruptly. No evidence indicates a managed Runtime Manager stop.

## Attribution

| Question | Conclusion | Evidence |
|---|---|---|
| Which process received/recorded the console event? | MariaDB recorded `CTRL_CLOSE_EVENT`; serve err recorded `^C`; helper terminated abruptly. | MariaDB error log, serve-03.err.log, helper.log |
| Did Runtime Manager intentionally request shutdown? | **No evidence of intentional shutdown.** | No stop_requested/shutdown lifecycle entries in helper.log; no STOP response after start-08. |
| Did supervisor/watchdog initiate shutdown? | **No evidence.** | No stop lifecycle logs; command supervision sends CTRL_BREAK to children only during explicit stop. |
| Harness sent explicit kill/stop command? | **No evidence.** | phase2-ipc.ps1 has no process kill/stop logic; no stop command after start-08. |
| Harness launch defect enabled exposure? | **Yes.** | WMI Create + cmd.exe /c without detached/no-window/create-new-console flags. |
| Exact external sender of console close event? | **Not fully attributable from available artifacts.** | Console event is confirmed; sender could be console host/session behavior around the agent/tooling environment. No direct sender log available. |

## Affected Acceptance Artifact

- `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2-Run-20261202-03\start-helper-02.cmd` — historical acceptance launcher showing console-attached WMI/cmd launch. **Not modified** (historical evidence preserved).
- `...\phase2-ipc.ps1` — read-only IPC harness; no stop/kill behavior.

## Recommended Harness Fix (not applied to historical artifacts)

For future isolated runs, launch helper detached from the caller console, e.g. WMI `Win32_ProcessStartupInfo` with `ShowWindow=0` and `CreateFlags` including `CREATE_NO_WINDOW`/`DETACHED_PROCESS` (or an equivalent detached service-like launcher), and record the returned PID/parent/creation flags. Do not reuse the historical cmd launcher.

## Product Code / Tests

- **No product source changes made.** The confirmed cause is console-event exposure from acceptance harness launch, not a Runtime Manager lifecycle regression.
- **No regression test added** in product code because no confirmed product defect was identified; adding an unrelated test would be noise. A harness launch regression check should be added in the acceptance harness/scripts used for future Phase 2 runs.

## Tests Run / Not Run

### Run
- Read-only inspection of logs/reports/artifacts listed above.
- `git rev-parse HEAD` and `git status --short`.
- Binary SHA-256 hash.

### Deliberately Not Run
- No Rust tests, no Laravel tests, no rebuild (no source change).
- No new live runtime start/stop.
- No five-cycle matrix.
- No induced failure/recovery.
- No Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E.

## Remaining Uncertainty / Blockers

1. **Exact sender of CTRL_CLOSE_EVENT not attributable** from preserved artifacts; console-event delivery itself is confirmed.
2. **Phase 2 remains FAILED**. Before rerunning acceptance, rerun with a detached/non-console-inheriting harness launcher and capture process tree/creation metadata.
3. After harness fix, complete remaining Phase 2 gates: five start/stop cycles and induced failure/recovery, then reissue Phase 2 verdict.

## Files/Functions Changed

None. (Diagnosis-only; historical evidence preserved.)
