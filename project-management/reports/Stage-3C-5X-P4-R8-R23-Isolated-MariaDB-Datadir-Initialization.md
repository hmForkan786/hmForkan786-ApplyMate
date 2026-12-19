# Stage 3C-5X-P4-R8-R23 — Isolated MariaDB Datadir Initialization

**Verdict: PASS** — the smallest safe, explicit, internal first-run MariaDB datadir-initialization mechanism was identified, implemented, and offline-validated. The real initialization utility, any Runtime Manager binary, the helper, and any database server were **not executed**. Live first-run initialization remains a separate, explicitly authorized operation.

Date: 2026-11-24

---

## 1. Scope and authority

R23 was limited to the approved isolated layout:

| Property | Approved value |
|---|---|
| Isolated root | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Install root | `C:\ApplyMate-Integration-Test\R16-Isolated\install\` |
| MariaDB basedir | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb\` |
| Runtime datadir | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database\` |
| Authoritative config | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\mariadb\my.ini` |
| Version | `10.11.20` |
| Bind address | `127.0.0.1` |
| Port | `3313` |

Explicitly rejected:

- ports `3306` and `3307`;
- XAMPP, R11, R8, and any path outside the approved isolated root;
- reparse points / junctions / symlinks in the validated path chains;
- parent-directory traversal in request paths or config paths;
- populated or previously initialized datadirs;
- credentials, DPAPI material, tokens, DB accounts, SQL, migrations, lifecycle actions, services, helpers, backups, deletes, and Git mutations;
- any CLI addition such as `--force`, `--install-id`, or an undocumented resume switch.

No CLI routing was changed. The new mechanism is an internal library API only.

---

## 2. Pre-change determination

### 2.1 Modules inspected

| Module | Finding |
|---|---|
| `runtime-manager/src/provisioning.rs` | Typed command whitelist and strict parser. No command initializes a MariaDB datadir. |
| `runtime-manager/src/state.rs` | R22 provisioning policy. Writes `install.id`, `runtime.json`, `helper.log`, and `control.token`; does not initialize MariaDB. |
| `runtime-manager/src/mariadb_bootstrap.rs` | Root-credential bootstrap for an **already-running** isolated server. Not applicable to first-run datadir creation. |
| `runtime-manager/src/mariadb_identity.rs` | Non-secret server identity record; consumed by helper/shutdown validation. No datadir creation. |
| `runtime-manager/src/mariadb_config.rs` | Generates and validates non-secret `my.ini`; contains no credentials and starts no process. |
| `runtime-manager/src/install_layout.rs` | Provides isolated containment checks and install/user-data resolution. |
| `runtime-manager/src/win.rs` | Provides SHA-256, reparse-point detection, and atomic file primitives. |
| `runtime-manager/src/lib.rs` | Module registry; extended only with the new internal module. |

### 2.2 Exact staged package

Inspected under:

```text
C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb\
```

Relevant executables and metadata:

| File | SHA-256 | Version | PE machine |
|---|---|---|---|
| `bin\mariadb-install-db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` | `0x8664` (x64) |
| `bin\mysql_install_db.exe` | `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` | `10.11.20.0` | `0x8664` (x64) |
| `bin\mysqld.exe` | `A5AFB817D7EBE276CD8896CC446D37BC26F7AB6C5D2F4D16FD123C8550276764` | `10.11.20.0` | `0x8664` (x64) |
| `bin\server.dll` | `42BE835CB097FED14B863D56099C766228B711064121A6D8C7FBDC6C21A0580F` | `10.11.20.0` | `0x8664` (x64) |

`mariadb-install-db.exe` and `mysql_install_db.exe` are byte-identical legacy-name aliases in this package. The canonical name `mariadb-install-db.exe` was selected. Package metadata `bin\mysql_config.pl` contains `my $version = '10.11.20';` and is read as text only.

### 2.3 Documented Windows utility and arguments

Official MariaDB documentation consulted:

```text
https://mariadb.com/docs/server/server-management/install-and-upgrade-mariadb/installing-mariadb/installing-system-tables-mariadb-install-db/mariadb-install-db-exe.md
```

The Linux shell script `mariadb-install-db` documentation was explicitly checked and rejected: the Windows executable does **not** share the Unix script's command-line parameters.

Documented Windows options relevant here:

| Option | Use in R23 |
|---|---|
| `--datadir=name` | Required; target isolated datadir. |
| `--port=#` | Required; pinned to `3313`. |
| `--config` | Required; template option file. |
| `--service=name` | **Omitted** — prevents Windows service registration. |
| `--password=name` | **Omitted** — no credential is created or supplied. |
| `--socket`, `--allow-remote-root-access`, `--default-user`, `--skip-networking` | **Omitted**. |
| `--defaults-file` | **Not used** — this is a `mysqld` option, not a documented argument of the Windows installer tool. |

The documentation states that `mariadb-install-db.exe` creates system tables and copies the `--config` template into the datadir as `my.ini`, appending generated settings such as `datadir` and `port`. It also shows service start as a separate later action (`sc start`), so the installer call itself does not require a running server. No normal server start, DB connection, or migration was performed or implemented.

---

## 3. Implementation

### 3.1 Files changed

| File | Change |
|---|---|
| `runtime-manager/src/mariadb_init.rs` | **New.** Narrow internal initializer, preflight, artifact verification, process seam, and structured errors. |
| `runtime-manager/src/lib.rs` | Added `pub mod mariadb_init;` only. |
| `runtime-manager/tests/mariadb_init.rs` | **New.** 15 offline tests using temp fixtures and a mocked process runner. |

No changes were made to CLI parsing, `state.rs`, `provisioning.rs`, `mariadb_bootstrap.rs`, `mariadb_identity.rs`, `mariadb_config.rs`, `install_layout.rs`, or `win.rs`.

### 3.2 Public internal surface

The module exposes:

- `InitRequest` — explicit `isolated_root`, `install_root`, `config_path`, and `data_dir`. There is no caller-supplied port, executable path, password, service name, or server identity.
- `initialize_datadir(request, verifier, runner)` — performs all validation before invoking the process boundary.
- `ArtifactVerifier` / `PackagedArtifactVerifier` — hash, PE architecture, and package-version verification without execution.
- `InitRunner` / `CommandInitRunner` — mockable process boundary; production uses `Command::new(...).args(...)` with no shell.
- `build_args`, `package_version`, `expected_package_version`, `APPROVED_PORT`, and `InitError`.

### 3.3 Fixed argument list

Only these arguments are produced:

```text
--config=<isolated_root>\appdata\mariadb\my.ini
--datadir=<isolated_root>\appdata\database
--port=3313
```

Executable:

```text
<install_root>\runtime\mariadb\bin\mariadb-install-db.exe
```

No user string is interpreted as a shell command, and no credential, token, or secret-like value enters arguments, environment, logs, or diagnostics.

### 3.4 Preflight performed before process invocation

1. Lexical traversal rejection for every request path.
2. XAMPP path rejection.
3. Containment:
   - install root inside `<isolated_root>\install`;
   - config and datadir inside `<isolated_root>\appdata`.
4. Config filename must be `my.ini` (case-insensitive).
5. Reparse-point rejection across each path and its existing ancestors.
6. `my.ini` content validation via `mariadb_config::validate_content`.
7. Exactly one `port`, `bind-address`, `basedir`, and `datadir` directive.
8. `port` must be `3313`; `3306` and `3307` receive a dedicated rejection.
9. `bind-address` must be `127.0.0.1`.
10. Config `basedir` must equal `<install_root>\runtime\mariadb`.
11. Config `datadir` must equal the request datadir.
12. Initialization executable must exist, match the pinned SHA-256, be x64 (`0x8664`), and belong to package version `10.11.20`.
13. Datadir must exist and be completely empty. Any file or directory is rejected; known system-table/log markers report an already-initialized datadir.
14. Only after all preflight checks pass is the runner called.

There is no overwrite, cleanup, delete, retry, resume, or reinitialization path. A failed process is reported with bounded stderr diagnostics and any partial output is left untouched for a separately approved decision.

### 3.5 Files/directories expected from a future real run

Not created in R23. Based on documented behavior and verified package layout, a future authorized run would create under `appdata\database`:

- `my.ini` — copied template plus generated `datadir` / `port` settings;
- `mysql\` system tables;
- `performance_schema\` system tables;
- InnoDB/Aria markers such as `ibdata1`, `ib_logfile0`, and `aria_log_control`;
- possible upgrade marker `mariadb_upgrade_info` / `mysql_upgrade_info`.

The preflight treats any of these as evidence of prior initialization.

---

## 4. Offline validation

Validation was run from `runtime-manager/` with the MSVC x64 build environment initialized via `vcvars64.bat`. A plain-shell run initially lacked `link.exe`; this was an environment issue only and no source change was needed.

| Command | Result |
|---|---|
| `cargo fmt --check` | **PASS** — no diffs. |
| `cargo test --test mariadb_init` | **PASS** — 15 passed, 0 failed. |
| `cargo test --lib` | **PASS** — 521 passed, 0 failed. |
| `cargo test --test state_provisioning` | **PASS** — 9 passed, 0 failed. |
| `cargo test --test install_layout` | **PASS** — 22 passed, 0 failed. |
| `cargo test --test mariadb_config` | **PASS** — 15 passed, 0 failed. |
| `cargo test --test php_config` | **PASS** — 13 passed, 0 failed. |
| `cargo test --test python_config` | **PASS** — 17 passed, 0 failed. |
| `cargo test --test runtime_preflight` | **PASS** — 51 passed, 0 failed. |

Totals: **663 passed, 0 failed** (521 library + 142 integration).

`cargo test --test ipc` was deliberately not run. It spawns `CARGO_BIN_EXE_applymate-runtime-manager`, which the R23 restrictions prohibit.

Existing compiler warnings in unrelated modules were unchanged and were not “fixed” as part of this narrow stage.

### Focused coverage

The 15 R23 tests cover:

- approved isolated layout accepted with exactly the fixed argument list;
- real-style `my.ini` directives and comments accepted;
- non-packaged basedir rejected;
- XAMPP path rejected before runner invocation;
- ports `3306` and `3307` rejected;
- port `3313` accepted;
- wrong package version rejected before runner invocation;
- package metadata parsed without execution;
- missing init utility fails without mutation;
- populated datadir rejected;
- already-initialized datadir rejected;
- request-path traversal rejected;
- config-path traversal rejected;
- reparse-point datadir chain rejected where symlink creation is permitted;
- preflight failure creates no files;
- process failure reports status and preserves partial files.

All process execution was mocked. `mariadb-install-db.exe`, `mysql_install_db.exe`, `mysqld.exe`, any helper, and any Runtime Manager binary were never run.

---

## 5. x64 Release artifact

Built with:

```text
cargo build --release --target x86_64-pc-windows-msvc
```

Artifact:

```text
C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe
```

| Property | Value |
|---|---|
| SHA-256 | `DBDD97596BE722621117EE74EBDABE880ECA4BA6B81F77D096237138B91E8A69` |
| PE machine | `0x8664` (x64) |
| Installed | No |
| Executed | No |
| Copied to R20 | No |

---

## 6. Real installation safety verification

Read-only verification after implementation:

| Item | Result |
|---|---|
| `state\install.id` | Present; `install_id=45f25f78443b8524`; SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0`. |
| `control.token` | Absent. |
| `runtime.json` | Absent. |
| `helper.log` | Absent. |
| `runtime-state.v2` | Absent. |
| `mariadb-identity.json` | Absent. |
| `state\secrets\` | Absent. |
| R20 datadir entry count | `0` — unchanged and uninitialized. |
| R16 executable hash | Unchanged: `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378`. |
| Port `3313` listeners | `0`. |
| XAMPP port `3306` listeners | `1`; existing listener untouched. |
| Runtime Manager processes | Only pre-existing PID `15988`, `ApplyMate.RuntimeManager.R11.exe`, from `C:\ApplyMate-Integration-Test\install\`. Not attached, signalled, or stopped. |

No R16/R23 binary was executed. No pipe was opened. No MariaDB server was started. No DB connection, SQL statement, migration, credential, service, helper, backup, delete, or XAMPP/R11/R8 change occurred.

Git state was not mutated: no commit, reset, stash, push, ref change, or staging change. Git index/staged entries remained `0`. Pre-existing working-tree modifications and untracked files were left as-is.

---

## 7. Result and remaining boundary

R23 resolves the R21 `BLOCKED` finding at the implementation level: a supported internal first-run datadir-initialization operation now exists with pinned utility identity, fixed documented arguments, strict isolation preflight, and a mockable process seam.

It does **not** authorize or perform live initialization:

- no production caller was added to any CLI path;
- no real datadir was initialized;
- no Install ID, state, or identity record was changed;
- no server was started or probed;
- no acceptance against a live MariaDB instance was attempted.

A later stage must explicitly authorize constructing `InitRequest` from a validated isolated layout and calling `initialize_datadir` with `PackagedArtifactVerifier` and `CommandInitRunner`, plus separate follow-up identity/credential/bootstrap steps. Until then, this stage is complete as an offline-validated internal mechanism only.
