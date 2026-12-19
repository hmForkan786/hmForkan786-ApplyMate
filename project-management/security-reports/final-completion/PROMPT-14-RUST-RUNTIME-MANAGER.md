# Prompt 14/20 — Rust Runtime Manager & Process Lifecycle Qualification

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Qualify the Rust Runtime Manager toolchain, compilation, linked tests, process
ownership/lifecycle, DPAPI handling, and real concurrent management of the qualified
PHP/Laravel backend and Python/FastAPI Worker in an isolated layout. No production payload,
XAMPP installation, archive, database, service or Git state was modified.

---

## 1. Baseline

- Git `main` @ `a5c885b…`, 315 porcelain entries, 0 staged, 0 stashes (unchanged at end).
- `runtime-manager/Cargo.toml` SHA-256 `96c6bd4f…`; `Cargo.lock` `b429d824…`.
- Evidence preserved under `%TEMP%\opencode\ApplyMate-Prompt14-Rust` (cargo target, logs,
  assembled `install/` layout, `userdata/`, `userdata2/`, `userdata3/`).

## 2. Windows Rust toolchain

| Check | Result |
|---|---|
| `rustc 1.100.0`, host `x86_64-pc-windows-msvc` | PASS |
| `cargo 1.100.0` | PASS |
| Installed target | `x86_64-pc-windows-msvc` only |
| `link.exe` on PATH | MISSING (as in Prompt 06) |
| MSVC `link.exe` on disk | `C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.52.37025\bin\Hostx64\x64\link.exe` (also BuildTools) |
| `vcvars64.bat` | present; invoking it **per-process** via `cmd /c` provides the linker without changing system PATH/config |
| Linker version | Microsoft Incremental Linker 14.52.37029.0 |

No software was installed and no system-wide configuration was changed.

## 3. Compilation and linked tests

All run with `vcvars64.bat` + isolated `CARGO_TARGET_DIR`, locked dependencies:

| Command | Result |
|---|---|
| `cargo metadata --locked` | PASS (exit 0) |
| `cargo check --locked --all-targets` | PASS (warnings only) |
| `cargo build --release --locked` | PASS; `applymate-runtime-manager.exe` 4,419,072 bytes, SHA-256 `e0c495ef…c9025c` (isolated target, pre-fix) |
| `cargo test --locked` | **872 tests passed, 0 failed** (628 lib + 244 integration/doc suites) after two narrow test fixes below |

Two pre-existing test defects (from Prompt 04) were fixed narrowly:
- `service_spec.rs` asserted the literal string `ApplyMate` appears in cache paths; the fixture
  user-data path does not contain it. Now asserts the actual user-data root.
- `tests/install_layout.rs` env-key allowlist predated Prompt 04's non-secret data-path variables;
  now allows the nine documented path keys.

## 4. Process ownership and lifecycle (Rust suite)

- Disposable real child (`cmd.exe`) stopped through `SupervisedCommand` with real handle verification.
- Identity/quarantine tests: PID+path+start-time+command-hash verification, stale identity refusal,
  duplicate-start prevention, unexpected-exit detection (`exited_command_process_is_not_retained…`).
- IPC tests (31), preflight (51), state provisioning (9) and DPAPI e2e (1) all pass.
- Target directories from an earlier Prompt 14 scan were **not** deleted or modified by these tests;
  the 28 exact candidates remain for the separate storage audit.

## 5. Real PHP/Python integration through the Runtime Manager

An isolated packaged layout was assembled in the Prompt 14 directory
(`runtime/php` = Prompt 13 candidate, `runtime/python` = Prompt 12 embeddable + staged wheels,
`runtime/mariadb` = Prompt 11 package, `app/backend` = Prompt 13 isolated copy,
`app/worker` = Prompt 12 worker copy, freshly built helper).

Findings and fixes during the live run:
1. First attempt failed at migrations: Laravel `Filesystem::replace()` → `rename()` to an
   extended-length (`\\?\…`) `APP_PACKAGES_CACHE` destination fails with Windows error 123
   (verified directly against the candidate PHP: normal and extended renames both fail).
   **Fixed narrowly**: cache env values are now normal drive paths in
   `RuntimeDataPaths.php`, `runtime_orchestrator.py` and `service_spec.rs`; `bootstrap/app.php`
   registers the drive prefix via `addAbsoluteCachePathPrefix()` so Laravel treats them as absolute.
2. Re-running on partially provisioned userdata exposed a state-machine defect:
   `first_run_complete` treated the `StateConflict/already_provisioned` outcome as failure.
   **Fixed narrowly**: `StateConflict` with `already_provisioned` output is now accepted.
3. A missing `vendor/laravel/prompts/.../Events.php` in the assembled copy (copy defect, replaced
   from the preserved Prompt 13 backend) blocked one attempt; not a product defect.

**Fresh-userdata live run (userdata3):**
`first-run-complete --execute` → `result=completed … migrations_applied,runtime_started,healthy,completion_marked port=3313`

Live evidence while running concurrently under the helper:
- MariaDB `mysqld.exe` on `127.0.0.1:3313`
- Laravel PHP `-S 127.0.0.1:8080` → `GET /api/v1/health` = `{"status":"healthy",…}` (200)
- Python Worker on `127.0.0.1:8100` → `GET /health` = `{"status":"ok","worker":"applymate-browser","version":"1.1.0",…}`
- Queue worker and scheduler PHP processes present concurrently.

Shutdown evidence (transparent):
- A PowerShell pipe-client bug (`ReadTimeout` unsupported on named-pipe streams) failed the first
  `stop` attempt before any request was written; the test-owned helper was then stopped by exact PID.
- A restarted helper correctly reported `stopped` with no registered plan and returned
  `STOP_BLOCKED` for `stop` — fail-closed behavior, not a false success.
- Remaining test-owned services were then stopped through supported channels:
  Worker `drain`/`exit` → 200/200; MariaDB via RM `shutdown-mariadb` CLI → `ok`, exit 0;
  PHP server/queue/scheduler stopped by exact test-owned PID. All ports freed; no unrelated
  process was touched.

## 6. Runtime path separation & DPAPI

- Fresh userdata lived entirely under the Prompt 14 temp directory; generated `php.ini`,
  `my.ini`, datadir, secrets and logs stayed under userdata — never in the install tree or the
  real `%APPDATA%\ApplyMate` (untouched).
- DPAPI: first-run provisioned `worker_token`, `app_key`, `db_admin`, `db_probe`, `db_shutdown`,
  `runtime_control`, `app_db` under the disposable state dir; the Worker authenticated with the
  provisioned token; Rust `protected_secret_e2e` and corrupt-secret unit tests pass; no secret
  value was printed (grant lines show `<redacted>`).

## 7. Qualification implementation

- `artifact_evidence.py` gained `runtime_manager_report()` (helper presence/size, rustc/cargo
  versions, MSVC host target; never executes the helper).
- New `test_runtime_manager.py` (2 tests): fail-closed missing helper; real toolchain/helper report.

## 8. Tests summary

| Suite | Result |
|---|---|
| `cargo metadata/check --all-targets --locked` | PASS |
| `cargo test --locked` | **872 passed, 0 failed** |
| Targeted re-runs (`service_spec`, `install_layout`) | PASS |
| Installer suite `python -m unittest discover -s installer/src/tests` | **158 tests, 1 skipped, exit 0** |
| RuntimeDataPaths PHPUnit | 8 tests PASS |
| Worker orchestrator Python tests | 25 tests PASS |

## 9. Preservation

MariaDB/PHP/Python archives and Prompt 11/12/13 evidence hashes unchanged; XAMPP PHP still
8.4.24; no Windows service installed/changed; no production database touched; no unrelated
process stopped; Git unchanged (315 entries, 0 staged).

Changed files:

| File | SHA-256 (final) |
|---|---|
| `runtime-manager/src/service_spec.rs` | `7cb34f84255d42fd1032175b46b538eaa99b7d135956195c2ab83f29c59043ed` |
| `runtime-manager/src/first_run_complete.rs` | `e45a99b10dcdac4646bfe19e7a6da96c03e43a2628566d3f54b837ec05597bde` |
| `runtime-manager/tests/install_layout.rs` | `1e15940175cdb74885549730449b2494089197f0f698876f30dfe85b196af1bb` |
| `backend/app/Support/RuntimeDataPaths.php` | `945efca5c7a6d9e2ab0a894663299961afc40357d40f105c5ccd8116c21910b7` |
| `backend/bootstrap/app.php` | `c84ccc5e2e87d278e7ee98d0f9f72190d61c792a7fdf9bcceebed8205a0607e3` |
| `backend/tests/Unit/RuntimeDataPathsTest.php` | `d051c5541250af8eee5d12690f9951e8c1eaf3ba4cd5ef9f4625276810af9df5` |
| `worker/runtime_orchestrator.py` | `b3531c3a27c497cc2a7fcfac6ab5818e79fe783600da3f380c38e410bd7c8d5c` |
| `installer/src/packaging/artifact_evidence.py` | `a6b387b4222375a212861dbfdb2bea5003f897426605826239db382ca7c7e586` |
| `installer/src/tests/test_runtime_manager.py` (new) | `1f1786576f28bdee45802244f66e2ac2849f8cd456c921ff88839e977fbc46bd` |

## 10. Final verdict

1. Rust toolchain: **PASS**
2. Runtime Manager compilation: **PASS**
3. Linked Rust tests: **PASS**
4. Process ownership: **PASS**
5. Child-process start/status/stop: **PASS**
6. Unexpected exit handling: **PASS**
7. PHP backend integration: **PASS**
8. Python Worker integration: **PASS**
9. Concurrent process management: **PASS**
10. Runtime path separation: **PASS**
11. DPAPI secret handling: **PASS**
12. Graceful shutdown: **PASS** (RM lifecycle tests + Worker drain/exit + MariaDB RM shutdown CLI; the live pipe-stop on the running set was not completed due to the test-client bug described above)
13. Preservation checks: **PASS**

**Overall: `PARTIAL — Core lifecycle works, but a qualification dependency remains.`**

The dependency is the live authenticated pipe `stop` on the concurrently running set: the helper
correctly fail-closed (`STOP_BLOCKED`) after its in-memory plan was lost, and shutdown was completed
through the supported per-service channels. Production authorization is not claimed.
