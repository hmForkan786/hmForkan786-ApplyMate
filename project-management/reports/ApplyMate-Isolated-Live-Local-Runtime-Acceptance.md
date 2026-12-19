# ApplyMate — Isolated Live Local Runtime Acceptance

**Date:** 2026-11-26  
**Type:** First real isolated local runtime integration attempt 
**Project root:** `C:\xampp\htdocs\Laravel\ApplyMate` 
**Final verdict:** **BLOCKED**

Safe isolated acceptance could not proceed because no approved packaged runtime payload is available. The source-built Generic First-Run preflight failed closed with `runtime_payload_missing`. No MariaDB was started, no database was connected, no named pipe was opened, and no Laravel/Worker/Scheduler lifecycle was launched.

This is not production release acceptance, HTTP acceptance, installer acceptance, or final release acceptance. No source code was changed and no installer work was started.

---

## 1. Mandatory preflight

### Reports read

The following required reports were read before any runtime action:

1. `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md`
2. `project-management/reports/ApplyMate-Generic-First-Run-Isolated-Acceptance.md`
3. `project-management/reports/ApplyMate-Apache-VirtualHost-Implementation-Acceptance.md`

Relevant prior findings:

- Generic First-Run implementation: **PASS** for source implementation and offline tests only; live provisioning was explicitly not performed.
- Isolated Generic First-Run acceptance: **PASS** with disposable fixtures and mocks; live MariaDB and live named-pipe acceptance were explicitly blocked.
- Apache VirtualHost implementation: **PARTIAL**; `applymate.local` was active, but `/`, `/up`, and `/api/v1/health` returned HTTP 500 with `runtime_database_config_unavailable`.

### Source-derived CLI contract

Commands were derived from current source, not guessed.

Top-level dispatch (`runtime-manager/src/main.rs:34-41`) accepts only:

```text
first-run
serve
provision
provision-<known command>
```

There is no CLI `start` or `stop` command. `runtime-manager/src/main.rs:557` explicitly asserts that `start` is `CommandKind::Unknown`. Lifecycle `start` and `stop` are authenticated named-pipe commands, not executable subcommands (`runtime-manager/src/protocol.rs:36-47`, `runtime-manager/src/server.rs:741-766`).

Exact first-run syntax (`runtime-manager/src/main.rs:72`, `runtime-manager/src/first_run_cli.rs:145-216`):

```text
ApplyMate.RuntimeManager.exe first-run --install-root <absolute-path> [--user-data-root <path>] [--state-dir <path>] [--mariadb-config <file>] [--mariadb-data <dir>] [--execute]
```

The strict parser accepts only those options. It rejects relative paths, traversal, UNC/prefixed paths, duplicate options, unknown options, positional tokens, and `--mariadb-runtime` on first-run. Preflight is the default; `--execute` is the only mutation opt-in.

Exact serve syntax from usage (`runtime-manager/src/main.rs:96-106`):

```text
ApplyMate.RuntimeManager.exe serve --state-dir <dir> [options]
```

Serve options are `--pipe-name`, `--request-timeout-ms`, `--response-timeout-ms`, `--instances`, `--install-root`, `--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, and `--mariadb-data`.

Named-pipe commands allowed by the bounded protocol (`runtime-manager/src/protocol.rs:36-47`):

```text
hello, ping, status, health, logs, preflight, start, stop, app_key, runtime_config
```

`app_key` and `runtime_config` are handled on the protected AppKey/config pipe (`runtime-manager/src/server.rs:441`, `:475`, `:558`); control commands are handled by the authenticated helper pipe dispatch.

Relevant provisioning syntax from source (`runtime-manager/src/main.rs:74-96`, `runtime-manager/src/provisioning.rs:548-571`):

```text
provision --state-dir <dir>
provision-worker-token --state-dir <dir>
provision-runtime-control --state-dir <dir>
provision-app-key --state-dir <dir>
provision-mariadb-identity --state-dir <dir> --host 127.0.0.1 --port <port> --install-root <path> --user-data-root <path> --isolated-root <path> --config-path <path> --data-dir <path> --server-identity <id>
```

Several identity/secret commands require hidden local prompts. No such secret was supplied or read in this task.

### Required packaged payload from source

`runtime-manager/src/install_layout.rs:58-72` requires these directories and executables under the install root:

```text
runtime
runtime\mariadb
runtime\mariadb\bin
runtime\php
runtime\python
app
app\backend
app\worker

runtime\mariadb\bin\mysqld.exe
runtime\php\php.exe
runtime\python\python.exe
```

`runtime-manager/src/first_run_cli.rs:275-284` maps missing payload directories or executables to:

```text
stage=runtime_config code=runtime_payload_missing
```

---

## 2. Disposable installation and state roots

Before creating anything, the base path was checked:

```text
C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime
```

Observed result: `LIVE_BASE_EXISTS=False`.

A unique run directory was created only after confirming the exact target did not exist. Nothing was overwritten.

| Purpose | Exact path |
|---|---|
| Acceptance root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40` |
| Disposable install root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\install-root` |
| Disposable user-state root | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\user-state` |
| Redirected `APPDATA` | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\env-appdata` |
| Redirected `TEMP` / `TMP` | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\tmp` |
| Logs | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\logs` |
| Path manifest | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\acceptance-paths.txt` |

The install root and user-state root are outside the repository, outside `C:\Program Files\ApplyMate`, outside `%APPDATA%\ApplyMate`, and separate from each other. No existing user installation state was used.

---

## 3. Payload availability check

A search of the fixed project root found none of the three required packaged executables:

```text
runtime-manager\...\runtime\mariadb\bin\mysqld.exe — not found
runtime-manager\...\runtime\php\php.exe            — not found
runtime-manager\...\runtime\python\python.exe      — not found
```

A search under `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance` found files with those names only inside synthetic test fixtures from the earlier offline acceptance run. A representative fixture was checked:

```text
runtime\mariadb\bin\mysqld.exe SIZE=0
runtime\php\php.exe            SIZE=0
runtime\python\python.exe      SIZE=0
```

These are zero-byte test stubs created by offline tests. They are not an approved packaged runtime payload, have no verified artifact identity, and were not used. No XAMPP component was substituted, and no explicit compatibility decision was granted.

Available helper executable used only for the read-only preflight:

```text
C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target\debug\applymate-runtime-manager.exe
SIZE=8844288
MODIFIED=2026-11-26T12:11:28.7195659Z
```

The preflight was executed with `cargo run --quiet` from current source, so the binary was built from the checked-out source state.

---

## 4. Provisioning result

Command run from `runtime-manager` with `TEMP`, `TMP`, and `APPDATA` redirected into the disposable acceptance root:

```powershell
$env:TEMP = 'C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\tmp'
$env:TMP  = $env:TEMP
$env:APPDATA = 'C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\env-appdata'

cargo run --quiet -- first-run `
  --install-root 'C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\install-root' `
  --user-data-root 'C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\user-state'
```

The VS Build Tools environment was loaded first because `link.exe` is not on the default `PATH`:

```text
C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat
```

Exact result line:

```text
first-run mode=preflight result=preflight_blocked stage=runtime_config code=runtime_payload_missing cli_exit=6 diag_present=false diag_missing_reason=pre_launch_or_non_process_failure
```

Exit code: `6` (`preflight_blocked`).

Log:

```text
C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Live-Runtime\Run-20261126-184917-e6993a40\logs\first-run-preflight.log
```

Post-run state check:

```text
install-root ITEM_COUNT=0
user-state ITEM_COUNT=0
env-appdata ITEM_COUNT=0
```

No `--execute` was used. No identity, state, config, datadir, token, or secret was created. Provisioning is **BLOCKED**.

---

## 5. Scenario disposition

| # | Required scenario | Result | Evidence |
|---:|---|---|---|
| 1 | Run preflight | **PASS (safe preflight only)** | Source-built first-run preflight returned exit `6`, `preflight_blocked`, `runtime_payload_missing`. |
| 2 | Provision isolated installation | **BLOCKED** | No approved packaged payload; `--execute` was deliberately not used. |
| 3 | Verify installation identity and protected state creation | **BLOCKED** | `user-state ITEM_COUNT=0`; no identity or protected record exists. |
| 4 | Initialize disposable MariaDB datadir | **BLOCKED** | No real `mariadb-install-db.exe` payload and no provisioned identity/config. No initialization attempted. |
| 5 | Start isolated MariaDB on verified unused port | **BLOCKED** | No MariaDB process or port probe was performed. Port 3306 was untouched. |
| 6 | Verify process identity and database readiness | **BLOCKED** | No process and no database connection. |
| 7 | Start Runtime Manager helper | **BLOCKED** | No provisioned isolated state/pipe identity; helper not started. |
| 8 | Verify named-pipe configuration delivery | **BLOCKED** | Source contract confirmed; no live pipe opened. |
| 9 | Start Laravel through Runtime Manager lifecycle | **BLOCKED** | Lifecycle `start` is an authenticated pipe command; helper was not started. |
| 10 | Verify Laravel database configuration and health | **BLOCKED** | Earlier Apache report remains `PARTIAL` with `runtime_database_config_unavailable`; no retest performed. |
| 11 | Start Python Worker | **BLOCKED** | No real packaged Python payload; no lifecycle start. |
| 12 | Start Queue Worker and Scheduler | **BLOCKED** | No Laravel runtime, no helper, no lifecycle start. |
| 13 | Verify health, activity and lifecycle state | **BLOCKED** | No isolated services were running. |
| 14 | Safe shutdown through Runtime Manager | **NOT APPLICABLE** | No isolated process was started, so nothing needed stopping. No unrelated process was touched. |
| 15 | Confirm user state preserved | **PASS (empty disposable state preserved)** | `user-state ITEM_COUNT=0` after preflight; no file was deleted or modified. |

Only the read-only preflight and source/payload checks were executable. All live runtime scenarios remain blocked by the missing approved payload.

---

## 6. MariaDB identity, port and readiness

- MariaDB identity record: **absent**. The disposable user-state root is empty.
- MariaDB config/datadir: **absent**.
- Port: **not allocated, not probed, not connected**.
- MariaDB process: **not started**.
- Database readiness: **not verified**.
- Port 3306 / XAMPP MySQL: **not connected, stopped, restarted, or modified**.
- No XAMPP database was used as a substitute.

Exact missing prerequisites:

1. Approved install root containing the real, verified `runtime\mariadb`, `runtime\php`, `runtime\python`, `app\backend`, and `app\worker` payload.
2. Successful Generic First-Run `--execute` creating the disposable identity/state/config paths.
3. Valid MariaDB identity provisioned for the disposable install/user-data paths and an explicitly verified unused approved port.
4. Approved packaged MariaDB initializer artifact with verified hash/architecture.
5. Required protected identity/secret records provisioned through existing approved commands before Laravel can consume runtime configuration.

None of these prerequisites existed in the disposable environment.

---

## 7. Named-pipe and Laravel integration

Source contract verified:

- Helper control pipe naming is derived from the install ID in `state::pipe_name`.
- AppKey/config pipe is protected and serves `app_key` and `runtime_config`.
- Lifecycle `start` and `stop` are authenticated pipe commands, not CLI subcommands.

Live verification: **not performed**.

Reason: no provisioned disposable state directory, no install identity, no helper process, and no Laravel runtime were available. Mock-based evidence from the prior isolated acceptance report is not re-claimed as live evidence here.

Laravel database integration: **not performed**. The existing Apache report remains the current status (`PARTIAL`, HTTP 500 with `runtime_database_config_unavailable`). No HTTP route was retested in this task because separation between `applymate.local` and the isolated runtime could not be proven.

---

## 8. Python Worker, Queue Worker and Scheduler

All three remain **BLOCKED / NOT STARTED**:

- No packaged `runtime\python\python.exe` exists in the disposable install root.
- No Laravel runtime configuration was available.
- No Runtime Manager helper was running to accept authenticated `start`.
- No worker token/runtime-control secret was provisioned in the disposable state.
- No health, activity, queue-depth, or scheduler-state check was run.

No worker, queue, or scheduler process was launched or terminated.

---

## 9. Safe shutdown acceptance

Safe shutdown verification is **NOT APPLICABLE** because no isolated service was started.

Confirmed:

- No Runtime Manager helper was started.
- No MariaDB server was started.
- No Laravel/PHP process was started through the lifecycle.
- No Python Worker, Queue Worker, or Scheduler was started.
- No unrelated process was terminated.
- The disposable user state remained present and empty.

The source-supported shutdown route is the authenticated pipe `stop` command; it was not exercised.

---

## 10. Exact evidence log

| Evidence | Value |
|---|---|
| Base pre-check | `LIVE_BASE_EXISTS=False` |
| New run directory | `Run-20261126-184917-e6993a40` |
| Preflight command | `cargo run --quiet -- first-run --install-root <isolated-install-root> --user-data-root <isolated-user-state>` |
| Preflight exit | `6` |
| Preflight result line | `first-run mode=preflight result=preflight_blocked stage=runtime_config code=runtime_payload_missing cli_exit=6 diag_present=false diag_missing_reason=pre_launch_or_non_process_failure` |
| Install root after preflight | `ITEM_COUNT=0` |
| User-state root after preflight | `ITEM_COUNT=0` |
| Redirected APPDATA after preflight | `ITEM_COUNT=0` |
| Synthetic payload stubs | three files, all `SIZE=0`; not used |
| Log | `...\logs\first-run-preflight.log` |

No test suite was run in this task. No source change was made, and execution stopped at the mandatory payload preflight. Prior test counts remain in their respective acceptance reports and are not re-claimed as results of this task.

---

## 11. Strict safety confirmation

During this task, no action:

- accessed `C:\ApplyMate-Integration-Test\R16-Isolated\`;
- accessed R11 or R8 protected resources or processes;
- used `C:\Program Files\ApplyMate` or `%APPDATA%\ApplyMate`;
- connected to, stopped, restarted, or modified XAMPP MySQL on port 3306;
- connected to any existing database;
- started or initialized MariaDB;
- created real production user state;
- read `.env`, protected tokens, credentials, passwords, or certificates;
- generated or provisioned any real secret;
- ran migrations or seeders;
- modified Apache or PHP configuration;
- modified production project configuration;
- changed the fixed project root;
- deleted, moved, or cleaned up any existing file;
- staged, committed, or pushed any change;
- began Installer implementation;
- changed any unrelated working-tree change.

All file creation was limited to the newly selected disposable `Live-Runtime` run directory. The only executable action was a read-only first-run preflight against an empty install root.

---

## 12. Remaining blockers

1. **Approved packaged runtime payload missing.** This is the primary blocker and stops all live scenarios.
2. **No disposable identity/state.** First-run `--execute` was not run because preflight could not approve execution.
3. **No MariaDB identity/config/datadir.** No real MariaDB initialization or port verification is possible.
4. **No helper process.** Named-pipe delivery, lifecycle `start`/`stop`, and Laravel runtime config cannot be tested.
5. **No Laravel runtime.** Database configuration, HTTP health, Queue Worker, Scheduler, and Python Worker activity cannot be verified.
6. **Apache integration still pending.** The existing `applymate.local` acceptance is `PARTIAL`; no safe separation to the isolated runtime was proven, so no Apache route was tested.
7. **Protected secret prerequisites.** Existing approved provisioning commands require hidden local secret input; no such protected credentials were available or read.

No XAMPP substitution was performed for any blocked item.

---

## 13. Final verdict

**BLOCKED**

Safe isolated live local runtime acceptance cannot proceed because the required approved packaged runtime payload is absent and the read-only first-run preflight failed closed with `runtime_payload_missing`. The disposable roots were created and preserved, but no provisioning, MariaDB initialization, named-pipe delivery, Laravel lifecycle, worker lifecycle, or shutdown acceptance was performed.

This verdict explicitly does **not** claim production provisioning, live database acceptance, live named-pipe acceptance, HTTP acceptance, installer acceptance, or final release acceptance. ApplyMate's original seven product goals remain unchanged.
