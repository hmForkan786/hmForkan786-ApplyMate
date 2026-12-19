# Prompt 04/20 — Runtime Data Separation & Clean Uninstall Compatibility

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Move runtime-generated Laravel data out of the immutable install tree into the
single application-data root, add safe opt-in legacy migration, and prove compatibility with
the Prompt 03 uninstall inventory using real tests. No installer was built, no real uninstall
was run, no user data was deleted or moved, and no Git staging/commit was performed.

---

## A. Baseline verification

All Prompt 02/03 source hashes were verified **before editing** and matched:

| File | Expected SHA-256 | Result |
|---|---|---|
| `installer/src/packaging/verify_payload.ps1` | `2e80fdeb9a9a034e9d630c228f51233134fa8b09235f8b6b266e87d9c4b336b0` | PASS |
| `installer/src/lifecycle/uninstall_cleanup.ps1` | `98e89e2da08e3975e16c2f97d2ac24476fcc9b57845f4566e7b53c5bce99c91c` | PASS |
| `installer/src/lifecycle/uninstall.ps1` | `cdebccdfcd6686b2df7791b20e883747ec72cdd7a39fc6595e5894f9229944d7` | PASS |
| `installer/src/hooks.nsh` | `721d8bdc3383ceeb2713248006393c7ed62787967b35e437b93dd7294c3f917b` | PASS |
| `installer/src/ApplyMate-Installer.nsi` | `b4854c7357941b5447f2adbc1f97d1123e3e97f131da3429783128fe383fa8b8` | PASS |
| `installer/src/tests/test_packaging.py` | `e817c6ce47dcf0086216f09a85dda8ab6da1a05b79f5bf74da4b3e360217ca67` | PASS |

Prompt 02 and Prompt 03 evidence was preserved unchanged:
- `PROMPT-02-VERIFIER-FIX.md` SHA-256 `31665c69b8e36c1d1bfd66606df85ea6e63e57a733200ce82b6eb9846a5bebb6`
- `PROMPT-03-UNINSTALLER-SECURITY.md` SHA-256 `861afd1613f2ee7f6a92b15165bf863980fd1228006d4a9cc2ee7c14bebc582b`

New evidence directory `project-management/security-reports/final-completion/prompt-04/` was created empty first; no prior evidence was overwritten. Git at baseline: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 313 porcelain entries, 0 staged, 0 stashes.

---

## B. Actual writable-path inventory (traced in source)

### Laravel (primary defect)
- `worker/runtime_orchestrator.py:457-462` (old) created `app/backend/bootstrap/cache`,
  `app/backend/storage/framework/cache/data`, `.../sessions`, `.../views`,
  `.../logs` and `.../storage/app` **inside the install tree**.
- `backend/config/session.php:63` → `storage_path('framework/sessions')` (file sessions).
- `backend/config/cache.php:51-52` → `storage_path('framework/cache/data')` (file cache + locks).
- `backend/config/logging.php:63,70,127` → `storage_path('logs/laravel.log')`.
- `backend/config/filesystems.php:35,43,77` → `storage_path('app/private')`,
  `storage_path('app/public')` (resumes, generated documents) and the `public/storage` link.
- `backend/config/backup.php:7,50` → `storage_path('app/backups')`, `storage_path('logs/backup-audit.log')`.
- `backend/config/updates.php:17-18,38-39,65-76` → `storage_path('app/updates/{update-manifest,managed,staging,recovery}')`.
- `backend/app/Support/RuntimeActivity.php:22` → `storage_path('app/runtime-activity.json')`.
- `backend/app/Services/RestoreService.php:33,73-74,157,219,495` → restore work dirs, `settings.json`, reports and pre-restore area.
- `backend/app/Services/BackupService.php:43,51,531`; `BackupController.php:141,175`; `UpdateController.php:56` → backup/import/export/download directories.
- `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php:37` and `RuntimeAppKeyServiceProvider.php:39` read `bootstrap/cache/config.php` (no write), but generated config/compiled caches must never appear in the install tree.
- `backend/vendor/.../Application.php:621-647` honours `LARAVEL_STORAGE_PATH`; `:1283-1344` and `:1379-1387` honour `APP_*_CACHE` and accept absolute values beginning with `/` or `\`. These are supported framework APIs, not internals.
- Framework default compiled views follow `config('view.compiled')` (`ViewServiceProvider.php:94-107`); this project had no `config/view.php`, so a supported config file was added.

### Python worker
- `worker/runtime_orchestrator.py:264-266` → state under `<user_data_root>/runtime-state` (`pids.json`, `startup-status.json`, `install.id`): already correct.
- `:325-353` → MariaDB `my.ini` under `<user_data_root>/mariadb`: already correct.
- `:246-251` → atomic status writes via `.tmp` + `os.replace` in the same state dir: already correct.
- `worker/protected_token.py:201-219` → DPAPI envelopes under `<state-dir>/secrets`, default `%APPDATA%\ApplyMate\runtime-state`: unchanged; no plaintext token file.
- `worker/main.py` launches Chromium read-only; Playwright state is controlled by the launcher's `PLAYWRIGHT_BROWSERS_PATH` under the install tree but is a packaged payload, not a mutable cache.

### Rust runtime manager
- `runtime-manager/src/install_layout.rs:474-479` → authoritative `runtime_state_dir` under `user_data_root`; protected secrets and MariaDB config also under user data. Already correct.
- `service_spec.rs:367-377,426-432,447-453` (old) passed only `APPLYMATE_STATE_DIR` and `PHPRC` to Laravel/queue/scheduler — no storage/cache path overrides.
- `logging.rs`, `protected_secret.rs:494-570`, `pipe_control.rs:197-206` → logs under user data and temp dirs for atomic secret files; secrets are DPAPI-encrypted and never printed. Unchanged.

### Tauri shell
- `src-tauri/src/lib.rs:17-26` → `%APPDATA%\ApplyMate\runtime-state`; `:460-464` uses `std::env::temp_dir()` for IPC test fixtures only. No change needed.

### Installer
- `build_release.ps1:24-30` → build staging/logs under an explicit release directory.
- `build_payload.py:44-50,172-190` → staging must be new/empty; manifest generated there.
- `installer/src/packaging/verify_payload.ps1` and `uninstall_cleanup.ps1` reject unmanifested files, which is why in-install runtime files caused the Prompt 03 refusal.

---

## C. Old and new storage architecture

Old: generated Laravel storage/bootstrap cache inside
`%LOCALAPPDATA%\Programs\ApplyMate\app\backend\...` → pollutes the immutable payload and
breaks the Prompt 03 inventory check.

New (single contract):
- Program files: `%LOCALAPPDATA%\Programs\ApplyMate` — immutable, manifest-listed only.
- Application data: `%APPDATA%\ApplyMate` — persistent user data, database, backups, DPAPI secrets.
- Generated Laravel data: `%APPDATA%\ApplyMate\storage\{app,framework\cache,framework\sessions,framework\views,logs}`
  and compiled framework bootstrap caches under `%APPDATA%\ApplyMate\bootstrap\cache`.
- Runtime state: `%APPDATA%\ApplyMate\runtime-state` (unchanged).
- Classification: (A) persistent user data = `%APPDATA%\ApplyMate` content; (B) re-creatable cache = framework cache/views/bootstrap cache; (C) temporary = controlled `%TEMP%` or atomic `.tmp` files; (D) immutable = manifest-listed program files.

No second data directory was introduced. No plaintext secrets were added.

---

## D. Files modified

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `backend/app/Support/RuntimeDataPaths.php` (new) | 6,309 | 178 | `27d272dc4765056c2c24492c8cfe7055cca178af51315e7044b221ae134d9ae9` |
| `backend/bootstrap/app.php` | 6,951 | 158 | `3f67f8898e4d38c6ec3af399c8f4cadeb1cb7b0dd5179537b209d645e90656a6` |
| `backend/config/view.php` (new) | 531 | 19 | `5a2ae18ef9f26c53c2aadff452cbd4784eec662fd95d7f99b3a9246132c432d9` |
| `backend/tests/Unit/RuntimeDataPathsTest.php` (new) | 6,984 | 139 | `fd71ed14d67f3732959cda7d9b9c4cf669cbbfb2351d444aaf73c98d1dd02706` |
| `worker/runtime_orchestrator.py` | 30,226 | 702 | `5332caf179ec7d09e1ac2493ed30b8b90deb3cc78d958449d9bb5b8855c8251f` |
| `worker/tests/test_runtime_orchestrator.py` | 18,100 | 380 | `08ff572ae0cc613544db8e5a115ecd6ff1665f62c5860fb41e8acaa6af77f1b0` |
| `runtime-manager/src/service_spec.rs` | 29,221 | 763 | `7ab20988b6eef8fa278b43b158c6520e3d965adef3859c3f35833cfb2f5f69d9` |
| `installer/src/lifecycle/migrate-runtime-data.ps1` (new) | 10,640 | 261 | `b050dc262efb2ec92b87793ec0bd5f0f28763a10941fd12e0b270611e2ae32f7` |
| `installer/src/tests/test_packaging.py` | 44,308 | 926 | `c92150ccebd3b4ee1dfcdce9fc64cbbe9a895adccf69ac03e5bfd512d6fc8af1` |

No Laravel migrations, DPAPI secret providers, process-ownership logic, NSIS source, verifier,
or Prompt 03 cleanup source were modified. Their hashes are unchanged (section A).

---

## E. Exact source locations and line numbers

- `RuntimeDataPaths.php:23-40` — packaged-mode detection from `APPLYMATE_USER_DATA_ROOT` or a
  `runtime-state` parent; `APPDATA` alone deliberately does **not** enable packaged mode, so
  XAMPP development is unaffected.
- `RuntimeDataPaths.php:47-68` — storage/bootstrap-cache path builders.
- `RuntimeDataPaths.php:76-90` — framework-supported overrides: `LARAVEL_STORAGE_PATH`,
  `VIEW_COMPILED_PATH`, `APP_CONFIG_CACHE`, `APP_SERVICES_CACHE`, `APP_PACKAGES_CACHE`,
  `APP_ROUTES_CACHE`, `APP_EVENTS_CACHE`.
- `RuntimeDataPaths.php:100-127` — `ensureDirectories()`: creates only user-data directories,
  refuses symlinks, never deletes.
- `RuntimeDataPaths.php:129-141` — applies overrides to `$_ENV`, `$_SERVER`, `putenv()`.
- `RuntimeDataPaths.php:151-159` — Windows absolute cache path form `\\?\C:\...` so Laravel's
  `normalizeCachePath()` accepts it as absolute.
- `bootstrap/app.php:14,19-21` — overrides applied and directories ensured before the
  application is created.
- `config/view.php:18` — `VIEW_COMPILED_PATH` with `storage_path('framework/views')` fallback.
- `runtime_orchestrator.py:270-284` — `runtime_data_paths()`.
- `runtime_orchestrator.py:286-307` — `laravel_path_environment()`.
- `runtime_orchestrator.py:492-497` — `prepare_directories()` now creates only user-data dirs.
- `runtime_orchestrator.py:516,572` — path overrides injected into migrate and serve child environments.
- `service_spec.rs:285-311` — `laravel_data_environment()` for Rust-managed Laravel children.
- `service_spec.rs:399,454,473` — applied to laravel, queue-worker and scheduler specs.
- `service_spec.rs:615-631` — new regression assertions (and the updated env-count assertion at `:655`).
- `migrate-runtime-data.ps1:44-62` — approved-root identity and reparse refusal.
- `:64-84` — recursive reparse-point inspection (no traversal through junctions/symlinks).
- `:86-96` — size + SHA-256 helper.
- `:98-109` — atomic journal writer (PowerShell 5.1 compatible).
- `:146-155` — legacy source dirs (`app/backend/storage`, `app/backend/bootstrap/cache`) mapped to new dirs.
- `:172-203` — preflight conflict detection before any copy.
- `:226-252` — copy, verify size/hash, journal `complete` only after full verification; originals preserved.

---

## F. Legacy-data handling strategy

`migrate-runtime-data.ps1` is **opt-in** (`-Execute` required; plan by default). It:
1. Accepts only the exact `%LOCALAPPDATA%\Programs\ApplyMate` install root.
2. Rejects drive-relative, UNC, `..` traversal, drive roots and reparse points anywhere in the source tree.
3. Requires the destination to be under `%APPDATA%` and outside the install root.
4. Builds a complete plan, verifies every existing destination by size + SHA-256, and refuses on any conflict before copying.
5. Copies (never moves) each file with `[System.IO.File]::Copy`, verifies size + SHA-256 after copy, and writes a journal after every file.
6. Marks `complete=true` only when all files are verified; an incomplete journal is safely re-run and already-verified files are idempotent.
7. Always preserves originals. **No automatic cleanup stage is implemented** — removal of legacy files requires a separately verified pass. This is deliberate: a safe incomplete migration is preferred to data loss.
8. Produces `migration_no_legacy_data` and exits 0 when there is nothing to migrate.

---

## G. Persistent-data protection results

- `%APPDATA%\ApplyMate\documents\cv.pdf` survived a successful cleanup of the install root in the existing Prompt 03 test: **PASS**.
- Passing the `%APPDATA%\ApplyMate` root as `-InstallRoot` to cleanup is refused (exit 3) and the file survives: **PASS**.
- Migration refuses a destination inside the install root (exit 2) without creating it: **PASS**.
- Migration destination conflicts are refused (exit 4); conflicting user data is left untouched and legacy originals remain: **PASS**.
- DPAPI sources (`worker/protected_token.py`, Rust `protected_secret.rs`) were not modified; no plaintext secret path or env var was added. Verified by hash comparison of untouched files and by the new Python test asserting no secret-like key/value in path environment.

---

## H. Automated test results

All tests below were executed in this prompt.

### Backend (PHPUnit)
`php vendor/bin/phpunit --colors=never` from `backend/`
- **481 tests, 2,692 assertions, 9 skipped, exit 0 — PASS.**
- New `RuntimeDataPathsTest`: **8 tests, 43 assertions, exit 0 — PASS**, covering explicit root, state-dir derivation, non-packaged dev isolation, all override keys, `storage_path()` resolution, non-packaged no-op, `ensureDirectories()` containment and config source contracts.

### Worker (venv Python)
`worker/.venv/Scripts/python.exe -m unittest discover -s tests -p test_*.py -v`
- **74 tests, exit 0 — PASS.**
- New `RuntimeDataSeparationTests`: 4 tests — runtime paths under user data (PASS), no install-tree writes (PASS), framework override names/values (PASS), no secret-like env values (PASS).

### Installer (Python + real PowerShell 5.1)
`python -m unittest discover -s installer/src/tests -p test_*.py -v`
- **64 tests, 1 skipped, exit 0 — PASS.**
- New `MigrationRuntimeTests`: plan-only (PASS), execute with hashes and preserved originals (PASS), idempotency (PASS), interrupted journal recovery (PASS), destination conflict refusal (PASS), junction refusal (PASS), user-data-inside-install refusal (PASS).
- New `RuntimeSeparationUninstallTests`: fresh payload-only install cleans completely (PASS); legacy runtime data preserved and cleanup refused with `unknown_file:...laravel.log` (PASS); source contracts (PASS).
- All Prompt 02 verifier tests and Prompt 03 uninstaller tests still PASS.

### Rust
- `cargo check --lib` — **exit 0 (PASS)**: the modified runtime manager compiles.
- `cargo test --lib service_spec` — **BLOCKED**: compilation succeeds but linking fails with
  `error: linker 'link.exe' not found` (MSVC Build Tools absent). No Rust test is reported PASS.

### Worker additional script
- `worker/test_control.py` — **BLOCKED**: the checked-out venv's FastAPI import fails
  (`ImportError: cannot import name 'Request' from 'fastapi' (unknown location)`), unrelated to
  these changes. The 74-test suite under `worker/tests/` remains the authoritative worker result.

### Not performed
- NSIS compile — not run (`makensis` unavailable).
- Real uninstall / real installation — not run (prohibited by prompt).

---

## I. Regression test results

| Area | Result |
|---|---|
| Existing user data preserved | PASS (explicit fixtures) |
| No plaintext runtime secrets introduced | PASS (source + env test) |
| Application API behavior | PASS (full backend suite) |
| Laravel migrations unchanged | PASS (no migration file edited; full suite green) |
| DPAPI protection unchanged | PASS (files untouched; hashes verified) |
| Runtime Manager process ownership unchanged | PASS (only env construction changed) |
| Installer manifest verification intact | PASS (Prompt 02 tests green) |
| Prompt 02 verifier behavior intact | PASS (hash + tests) |
| Prompt 03 uninstall security intact | PASS (hash + tests) |

---

## J. SHA-256 values of modified files

See section D for all nine modified/new files. Key values:
- `RuntimeDataPaths.php` `27d272dc…134d9ae9`
- `runtime_orchestrator.py` `5332caf1…b8855c8251f`
- `service_spec.rs` `7ab20988…2f5f69d9`
- `migrate-runtime-data.ps1` `b050dc26…ae32f7`
- `test_packaging.py` `c92150cc…cf69ac03e5bfd512d6fc8af1`

---

## K. Remaining limitations

1. Legacy migration copies but never deletes legacy in-install files. A future, separately verified cleanup stage is required; until then, a legacy install with runtime files inside the program root will still refuse uninstall (by design).
2. Rust runtime-manager unit tests cannot link because MSVC `link.exe` is absent. `cargo check --lib` passes; the new `service_spec.rs` assertions are unexecuted.
3. NSIS compile and real install/uninstall E2E remain untested (`makensis` unavailable).
4. `worker/test_control.py` is blocked by a broken FastAPI installation in the checked-out venv; the main worker suite passes.
5. Symbolic-link migration/uninstall tests are skipped because this host requires elevation to create symlinks; junction tests cover the same reparse-point refusal.
6. `APP_*_CACHE` uses extended-length `\\?\` paths on Windows; this is valid Win32 and Laravel treats the leading `\` as absolute, but a fresh packaged boot with a compiled config cache has not been executed (no runtime payloads).

---

## L. Updated execution ledger

| Prompt | Status | Key evidence |
|---|---|---|
| 01 Source audit | Complete | Installer Source Audit |
| 02 Verifier fix | Complete | `PROMPT-02-VERIFIER-FIX.md`, 30 tests PASS |
| 03 Uninstaller safety | Complete | `PROMPT-03-UNINSTALLER-SECURITY.md`, 53 PASS / 1 skip |
| 04 Runtime data separation | Complete | This report; 481 backend + 74 worker + 64 installer tests PASS; `cargo check` PASS; 1 installer skip |
| 05-20 | Not started | Reserved |

**Final Git status:** branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 315 porcelain entries (96 modified, 219 untracked), 0 staged, 0 stashes. No commit, staging, reset or cleanup was performed.
