# ApplyMate — Installer & Final Release Readiness Audit

## 0. Scope and verdict

**Executive verdict: BLOCKED.**

The repository does **not** contain a complete, buildable Windows Installer implementation. It contains one untracked Inno Setup draft script, a Tauri bundle declaration that is inactive, approved NSIS design documentation, and no production runtime payload assembly. No installer artifact was compiled, installed, upgraded, or uninstalled in this audit.

This is a **read-only audit only**. No source, configuration, installer, database, runtime, process, or Git state was changed. The only file created is this report.

Fixed project root verified with `git rev-parse --show-toplevel`:

`C:/xampp/htdocs/Laravel/ApplyMate`

### Acceptance-level separation

| Acceptance level | Status in this audit | Basis |
|---|---|---|
| **Offline implementation acceptance** | **PASS for Runtime Manager Queue Worker / Scheduler lifecycle only; PARTIAL for release implementation** | `project-management/reports/ApplyMate-Queue-Scheduler-Final-Lifecycle-Acceptance.md` records PASS with 805 Runtime Manager tests, 0 failed. Current source contains the five-role lifecycle, command supervision, activity gating, and Tauri opaque status pass-through. This audit did not rerun tests. |
| **Installer compilation acceptance** | **BLOCKED / NOT PERFORMED** | `iscc` and `makensis` are unavailable; Tauri bundling is inactive; no release shell binary exists at the path referenced by the Inno script; no build was attempted because the audit is read-only. |
| **Offline installation acceptance** | **BLOCKED** | No installer artifact, no approved NSIS implementation, no payload manifest, no `*iscc*` or NSIS compile evidence, and no clean-VM install/upgrade/uninstall evidence exists. |
| **Live runtime acceptance** | **BLOCKED** | R34 remains unresolved and unauthorized. No live service start/stop was performed. |
| **Final release acceptance** | **BLOCKED** | Installer implementation, compilation, offline installation, runtime provisioning orchestration, signing, licensing, and live runtime acceptance are incomplete or unperformed. |

## 1. Evidence inspected

Reports read or cross-checked:

- `project-management/reports/ApplyMate-Queue-Scheduler-Final-Lifecycle-Acceptance.md`
- `project-management/reports/ApplyMate-Command-Process-Supervision-Implementation-Acceptance.md`
- `project-management/reports/ApplyMate-Prompt-5-Final-Release-Acceptance.md`
- `project-management/reports/Stage-3D-1-Desktop-Packaging-Architecture-Audit.md`
- `project-management/reports/Stage-3D-2-Desktop-Packaging-Architecture-Decisions.md`
- `project-management/reports/Stage-3C-5X-P4-R8-R17-Release-Artifact-Isolation-Readiness.md`
- `project-management/reports/Stage-3C-5X-P4-R8-R22-Install-ID-Preserving-Provisioning-Correction.md`
- `project-management/documentation/phase-6.12C-R3C-specification.md` — packaging, runtime layout, first-run, data-protection and installer sections

Current source and files inspected:

- `installer/ApplyMate.iss` — 61 lines; lines 1–55 are Inno source and lines 56–61 are invalid leaked transcript/report text
- `src-tauri/tauri.conf.json`
- `src-tauri/Cargo.toml`
- `src-tauri/capabilities/default.json`
- `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`
- `runtime-manager/src/install_layout.rs`, `runtime-manager/src/first_run_cli.rs`, `runtime-manager/src/first_run.rs`, `runtime-manager/src/state.rs`, `runtime-manager/src/activity.rs`, `runtime-manager/src/command_supervision.rs`, related lifecycle files
- `backend/` presence checks for Composer files, migrations, built SPA, runtime providers, routes, middleware and support classes
- `worker/` source and dependency file presence checks
- `project-management/poc/runtime/` POC directory structure checks
- Safe tool presence checks only; no installer execution, build, test, service, database, or protected-path access

Older report claims were not accepted as current. Where they touched packaging and runtime payload availability, they were checked against the current source and filesystem.

## 2. Audit answers

### 2.1 Does the repository contain a complete Windows Installer implementation?

**No.**

`installer/ApplyMate.iss` is a source-level draft:

- Line 1 explicitly says: `source-level draft`.
- Lines 56–61 contain leaked, non-Inno transcript/report text after the closing `[Code]` block. The file is 61 lines, not a valid Inno script, and would fail compilation even if `iscc` were installed.
- It packages only:
  - `..\src-tauri\target\release\applymate-shell.exe` renamed to `ApplyMate.exe`
  - `..\backend\*`
  - `..\runtime\php\*`
  - `..\runtime\mariadb\*`
  - `..\runtime\python\*`
- It does **not** package:
  - the Runtime Manager helper executable,
  - `app\worker`,
  - legal notices,
  - payload manifests or checksums,
  - WebView2 handling,
  - first-run provisioning orchestration,
  - upgrade transaction/rollback logic,
  - helper `stop` coordination during uninstall.
- The script is untracked: `git status --short -- installer` reports `?? installer/`.
- It conflicts with the current approved installer decision, which selects NSIS and says Inno Setup is superseded.

No NSIS script, `.nsi` file, `build/windows` installer project, or packaging pipeline exists in tracked source.

### 2.2 Which installer technology is configured?

There are three incompatible signals:

| Source | Configured technology | Current status |
|---|---|---|
| `installer/ApplyMate.iss` | Inno Setup (`iscc`) | Draft only; untracked; malformed tail; no compiler available. |
| `src-tauri/tauri.conf.json` lines 27–31 | Tauri bundle target `nsis` | `bundle.active: false`; `icon: []`; no produced NSIS installer. |
| `Stage-3D-2-Desktop-Packaging-Architecture-Decisions.md` lines 19, 58–72, 110–118 | NSIS selected; Inno Setup explicitly superseded | Design decision only; no implementation found. |

Therefore, **NSIS is the approved target**, but the only concrete script in the repository is an **Inno Setup draft**, and neither path is active or complete.

### 2.3 Is the installer compiler available on this PC?

**No installer compiler was found.**

Read-only checks returned:

| Tool | Result |
|---|---|
| `iscc` | NOT FOUND in `PATH` |
| Inno Setup 5/6 install directories | NOT FOUND |
| `makensis` | NOT FOUND in `PATH` |
| NSIS install directories | NOT FOUND |
| `cargo tauri` | Available: `tauri-cli 2.12.5` |
| Tauri bundling | Disabled by `bundle.active: false` |
| Code-signing certificate | None found in CurrentUser or LocalMachine personal stores |

Because this is a read-only audit, no compiler was installed and no compile attempt was made.

### 2.4 Can the installer package the Tauri application and required local runtime components?

**Not as currently configured.**

Facts verified:

- `src-tauri/target/release/applymate-shell.exe` is **missing**; the Inno script references this exact path.
- `src-tauri/target/debug/applymate-shell.exe` exists, but a debug binary is not the required release artifact.
- `runtime-manager/target/release/applymate-runtime-manager.exe` and `runtime-manager/target/x86_64-pc-windows-msvc/release/applymate-runtime-manager.exe` exist, but the installer never references either.
- `tauri.conf.json` sets `frontendDist` to `../backend/public/build`, and that directory exists with a `manifest.json`; however, bundling is inactive.
- `src-tauri/icons/icon.ico` exists, but Tauri config declares `icon: []`.
- `capabilities/default.json` still says permissions are empty and describes the shell as an R3C-1 test-page skeleton, although current `src-tauri/src/lib.rs` implements six runtime invoke commands. That stale capability description is a packaging/readiness inconsistency requiring verification before release.
- No frontend source calls `invoke(...)` for those Tauri commands; desktop UI integration is therefore not evidenced by current frontend source.
- The shell reads `install.id` and `control.token` before opening the helper pipe (`src-tauri/src/lib.rs` lines 13–47, 88–117). Because the installer packages neither helper nor state, post-install `[Run]` of the shell would report `install id unavailable`, `control token unavailable`, or `helper unavailable`.
- WebView2 Runtime registration was found read-only (`pv=158.0.4370.33`), but the approved minimum build (O-B3) and offline strategy (O-B2) remain open; installer handling is absent.

The installer cannot yet produce an installable package containing both the shell and the sole Runtime Manager helper.

### 2.5 Are PHP, MariaDB and Python Worker runtime files included or provisioned correctly?

**No.**

The Inno script references these repository-root directories:

- `runtime\php\*`
- `runtime\mariadb\*`
- `runtime\python\*`

All three repository-root directories are **missing**.

`runtime-manager/src/install_layout.rs` requires this exact layout:

- `runtime\mariadb\bin\mysqld.exe`
- `runtime\php\php.exe`
- `runtime\python\python.exe`
- `app\backend`
- `app\worker`

The draft installer instead creates `{app}\backend`, has no worker directory, and omits the helper. That layout does not match the Runtime Manager's validated install layout.

There are seven POC runtime trees under `project-management/poc/runtime/`, but they are not a validated production payload:

- POC7 contains `php\php.exe`, `php\php.ini`, `mariadb\bin\mysqld.exe`, `mariadb\my.ini`, and a Python virtualenv under `python\venv`.
- POC7 does **not** contain the required `python\python.exe`, a top-level `chromium` directory, a payload manifest, or approved version/hash evidence.
- No known POC tree contains all required PHP + MariaDB + Python + Chromium components in the approved layout.
- `runtime-manager/src/mariadb_init.rs` expects MariaDB version evidence at `runtime/mariadb/bin/mysql_config.pl`; no release manifest was found.
- Worker source exists (`worker/main.py`, `launcher.py`, `protected_token.py`, `requirements.txt`) but is not packaged by the installer.

Conclusion: runtime components are neither included nor provisioned correctly at installer level.

### 2.6 Are required application files, migrations, configuration and dependencies accounted for?

**Partially at source level; not accounted for in installer packaging.**

Present and verified:

- `backend/composer.json`
- `backend/composer.lock`
- `backend/vendor/autoload.php` with 9,309 files under `backend/vendor`
- `backend/database/migrations` with 29 PHP migrations
- `backend/config` with 14 files
- `backend/public/build/manifest.json` and 28 built files
- Runtime integration files in canonical `backend/`:
  - `app/Providers/RuntimeAppKeyServiceProvider.php`
  - `app/Providers/RuntimeDatabaseConfigServiceProvider.php`
  - `app/Services/PipeRuntimeAppKeyClient.php`
  - `app/Services/RuntimeConfigClient.php`
  - `app/Services/AppKeyFormat.php`
  - `app/Support/RuntimeActivity.php`
  - `app/Support/PhpSelfExit.php`
  - `app/Http/Middleware/TrackRuntimeActivity.php`
  - runtime routes in `routes/api.php`
  - runtime providers registered in `bootstrap/providers.php`

Problems:

- `backend/.env` exists. The installer uses `..\backend\*` with `recursesubdirs` and has no exclusion for `.env`, DPAPI records, tokens, logs, caches, databases, or other secrets. Packaging from this tree could include local secrets. Presence-only checks also found `backend/database/database.sqlite`, `backend/storage/logs/laravel.log`, `backend/bootstrap/cache/services.php`, and `backend/storage/framework`; their contents were not read.
- `worker/.env` also exists in the worker source tree; any future wildcard packaging of `worker` must exclude it.
- There is no payload manifest with versions and SHA-256 values.
- There is no legal notices directory.
- The installer does not create the `{app}\app\backend` and `{app}\app\worker` layout expected by the Runtime Manager.
- No build script enforces production-only Composer dependencies or clean-tree packaging.
- Forward-only migrations are specified in the R3C first-run contract but are not wired into the installer.

### 2.7 Does installation preserve user data?

**Not implemented/proven.**

The intended design is clear:

- Program files: `C:\Program Files\ApplyMate\`, installer-owned.
- User data: `%APPDATA%\ApplyMate\`, never installer-owned.
- Database, Laravel storage, `.env`, backups, and queue jobs must be preserved.

Current installer evidence:

- The Inno script does not create, modify, or delete `%APPDATA%\ApplyMate\`. That avoids accidental deletion by omission, but it is not explicit preservation logic and has never been tested.
- It deletes `{app}\backend\storage\logs` and `{app}\backend\bootstrap\cache` on uninstall; those are program-file paths, but no APPDATA redirection is established by the installer.
- It contains no upgrade section, transaction marker, data-preservation proof, or migration step.
- No install, upgrade, or uninstall drill was performed.

Therefore, data preservation is **documented but not implemented or accepted**.

### 2.8 Is uninstall behavior safe and documented?

**Documented, but not safely implemented.**

Documented requirements include:

- remove program files and shortcuts only,
- preserve `%APPDATA%\ApplyMate\` by default,
- call Runtime Manager `stop` with activity gates before removal,
- verify exact helper identity before any lifecycle action,
- optional data removal only with explicit typed confirmation,
- failed upgrade restores program files and never deletes the datadir.

Current implementation:

- Inno-generated uninstaller removes installed files and icons.
- `[UninstallDelete]` removes only `{app}\backend\storage\logs` and `{app}\backend\bootstrap\cache`.
- No helper stop call exists.
- No activity-gate handling exists.
- No identity verification exists.
- No transaction/rollback logic exists.
- No `%APPDATA%` preservation test exists.
- No optional data-removal workflow exists.

Verdict: uninstall is **not release-safe**.

### 2.9 Are runtime paths and permissions handled correctly?

**Runtime Manager source: yes, defensively. Installer: no complete implementation.**

Current Runtime Manager source provides meaningful protections:

- `install_layout.rs` defines approved roots and validates absolute paths, traversal, reparse points, user-data overlap, required directories, and required executables.
- Helper location is derived from the executable path; current working directory is not used.
- `%APPDATA%\ApplyMate\` is a distinct user-data root.
- `state.rs` and `win.rs` create state with current-user DACL and private file creation.
- `first_run.rs` performs metadata-only, path-constrained identity checks and fails closed.

Installer gaps:

- The draft installer layout does not match `install_layout.rs`.
- `PrivilegesRequired=admin`, x64 mode, and `{autopf}\ApplyMate` are broadly aligned with per-machine installation, but there is no `DisableDirPage=yes`; the approved exact path is not enforced.
- `InitializeSetup()` only returns `True`; it performs no path, WebView2, payload, or prerequisite checks.
- It does not create or protect `%APPDATA%\ApplyMate\runtime-state`, database, storage, backups, or generated PHP/MariaDB config locations.
- It does not enforce `CREATE_NEW`/current-user ACL behaviour for user data; that exists only in helper code.
- It does not prove runtime processes run without administrator privileges.
- It contains no explicit no-XAMPP/no-system-PATH guarantee beyond not referencing them.
- No reparse-point validation happens at install time.

### 2.10 Can installation and first-run provisioning be tested offline without touching protected resources?

**Partially for helper-level provisioning; no for installer-level acceptance.**

Supported offline evidence:

- Runtime Manager lifecycle evidence used mocks, temporary fixtures and disposable loopback-only child processes and passed 805 tests with 0 failures, per the latest lifecycle report.
- State provisioning has focused tests using unique temporary directories and current-user DACL checks, per the R22 report.
- `first_run_cli.rs` defaults to read-only preflight and requires explicit `--execute` for mutation.
- Backend offline PHPUnit and root Laravel tests are recorded as passing in the latest lifecycle report, but were not rerun in this audit.

Blockers to an offline installation drill:

- No installer artifact exists.
- No approved NSIS implementation exists.
- No production runtime payload exists.
- Current `first_run_cli.rs` is hard-coded to an approved isolated identity/root (`EXPECTED_ISOLATED_ROOT` and `EXPECTED_ISOLATED_ID` at lines 18–19), so it is not a generic first-run installer orchestrator for arbitrary installations.
- The approved isolated path is protected by the current task boundary and was not accessed.
- WebView2 offline strategy and minimum build remain open.
- No clean VM install/upgrade/uninstall evidence exists.

Conclusion: helper/first-run components can be tested offline in temp fixtures, but **offline installation acceptance cannot currently be performed**.

### 2.11 What exact requirements remain before a release candidate can be produced?

See section 4 below. At minimum: resolve installer technology, implement and compile an installer, assemble and hash the full payload, align layout with the Runtime Manager, exclude secrets, implement generic first-run and safe uninstall/upgrade, pass offline install drill, then obtain authorization for live runtime acceptance.

## 3. Current installer architecture

### Intended architecture from current design documents

```text
C:\Program Files\ApplyMate\                 program files / installer-owned
├── ApplyMate.exe                           Tauri shell
├── ApplyMate.RuntimeManager.exe            sole lifecycle helper
├── app\
│   ├── backend\                            Laravel + vendor + built SPA
│   └── worker\                             Python worker source
├── runtime\
│   ├── php\
│   ├── mariadb\
│   ├── python\
│   └── chromium\
├── config\                                 non-secret templates only
└── legal\                                  licence notices

%APPDATA%\ApplyMate\                        user data / never installer-owned
├── .env
├── database\
├── storage\
├── backups\
├── mariadb\
├── php\
└── runtime-state\
```

### Actual draft-installer architecture

```text
{app}\ApplyMate.exe
{app}\backend\                               copied from ..\backend\*
{app}\runtime\php\
{app}\runtime\mariadb\
{app}\runtime\python\
```

Missing from the actual script:

- helper,
- worker,
- `app\` layout,
- chromium,
- legal,
- config templates,
- user-data setup,
- payload verification,
- WebView2 prerequisite,
- first-run orchestration,
- upgrade/rollback,
- safe uninstall coordination,
- signing.

## 4. Exact remaining release blockers

Ordered by dependency:

1. **Installer technology decision must be implemented, not merely documented.**  
   `Stage-3D-2` selects NSIS; the only script is Inno Setup. Either author the approved NSIS implementation or obtain a new written decision to use Inno Setup.

2. **The existing `installer/ApplyMate.iss` must be repaired or replaced.**  
   Lines 56–61 contain leaked transcript/report text and are invalid Inno syntax. This alone prevents compilation even if a compiler is installed.

3. **Producer and compiler must be available.**  
   Install/enable the approved toolchain (`makensis` or `iscc`, or activate and validate Tauri's NSIS bundler). Currently none is available. No code-signing certificate exists.

4. **Release inputs must exist.**  
   Build and verify:
   - release `applymate-shell.exe`,
   - release `applymate-runtime-manager.exe`,
   - production built SPA,
   - production-only Laravel vendor tree,
   - Python worker source and pinned dependencies.

5. **Runtime payload must be assembled and pinned.**  
   Provide exact versions and SHA-256 for PHP, MariaDB, Python, worker wheels, Playwright Chromium, Laravel dependencies, SPA, shell, and helper. Verify at build and install time.

6. **Installer layout must match Runtime Manager's validated layout.**  
   Add `{app}\app\backend`, `{app}\app\worker`, helper at install root, and all `runtime\` directories expected by `install_layout.rs`.

7. **Secrets and mutable data must be excluded.**  
   Exclude `backend/.env`, `worker/.env`, DPAPI records, tokens, passwords, databases, logs, caches, backups, and XAMPP configuration. Current wildcard rules do not.

8. **User-data and permission handling must be implemented and tested.**  
   Create/protect `%APPDATA%\ApplyMate\` with restrictive ACLs, never overwrite existing identity/secrets, and prove upgrade/uninstall preservation.

9. **Generic first-run provisioning must be wired to installation.**  
   Move beyond hard-coded isolated-root CLI behavior to a safe product flow that validates prerequisites, allocates loopback ports, generates secrets, initialises a dedicated database account/datadir, and runs forward-only migrations without touching protected resources.

10. **WebView2 prerequisite must be closed.**  
    Resolve O-B2/O-B3, implement detection/bootstrap-or-block, and define offline behaviour.

11. **Uninstall and upgrade must be made safe.**  
    Coordinate helper `stop` with activity gates and identity verification; add transaction marker/rollback; remove only installer-owned files and shortcuts; preserve user data by default.

12. **Desktop control plane must be wired and verified.**  
    Update stale capability metadata, verify command permissions, and add frontend invocation or another approved UI path for the six Tauri runtime commands.

13. **Offline installation acceptance must pass.**  
    On a clean Windows x64 VM: install, verify payload hashes and layout, run first-run preflight/provisioning offline, verify data preservation, upgrade, uninstall, and leave `%APPDATA%` intact where required.

14. **Licensing and signing must be completed.**  
    Resolve O-L1 and O-J1, produce notices, sign installer and shell/helper, and publish SHA-256.

15. **Live runtime acceptance requires separate authorization.**  
    R34 remains unresolved. A live Start → readiness → activity gate → Stop sequence must not be claimed until authorized and performed.

## 5. Minimal ordered next-step plan

1. Record or confirm the binding installer-technology decision (NSIS unless explicitly changed).
2. Provision the chosen compiler/signing environment and verify tool versions read-only.
3. Produce release shell and helper binaries from an approved clean source state.
4. Build a versioned payload manifest and staged payload tree with SHA-256 verification.
5. Author the installer implementation against the `install_layout.rs` layout, with secret exclusions and `%APPDATA%` preservation.
6. Implement generic first-run orchestration, WebView2 prerequisite handling, safe upgrade/rollback, and uninstall helper-stop coordination.
7. Run offline installer compilation and static payload verification.
8. Run offline install / first-run / upgrade / uninstall drills on a clean VM with no protected resources.
9. Resolve legal notice and code-signing blockers.
10. Request explicit authorization for live runtime acceptance on an isolated installation.
11. Only after steps 1–10 pass, issue a final release acceptance report.

## 6. Safety and no-change confirmation

Confirmed for this audit:

- Did not access `C:\ApplyMate-Integration-Test\R16-Isolated\`.
- Did not read `control.token`, `.env` contents, DPAPI records, protected tokens, passwords, or runtime secrets.
- Did not connect to XAMPP MySQL or port 3306.
- Did not launch or communicate with R11/R8 processes.
- Did not start, stop, signal, attach to, terminate, install, uninstall, or modify any service or runtime.
- Did not build, compile, delete, move, rename, clean up, stage, commit, push, reset, stash, or alter Git history.
- Did not modify source, configuration, installer, database, or runtime files.
- The only created file is this report.

Final verdict: **BLOCKED** for installer and final release readiness. No acceptance level beyond those explicitly stated above is claimed.
