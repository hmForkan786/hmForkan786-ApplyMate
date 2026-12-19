# Startup Recovery Report — P16 Verbatim-Path Failure (Isolated Qualification)

**Date:** 2026-12-11
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate` · **HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb554c2fdb552d81` (short `c4231ed`, unchanged)
**Recovery workspace:** `%TEMP%\opencode\ApplyMate-StartupRecovery\run-20261211-212912\` (preserved, not deleted)
**Scope:** Test/verification only. No installed-application update, no production installer, no git add/commit/push/stash/checkout in this task. Running processes PID 14120 (ApplyMate MariaDB, 3313), PID 14656 (Runtime Manager helper) and PID 924 (XAMPP MySQL, 3306) were observed read-only and remain untouched with their original creation times.

## Verdict

**PARTIAL — Source and isolated runtime fixed; installed update pending**

The verbatim-path startup defect is fixed in current source and the isolated runtime (Runtime Manager + MariaDB + Laravel + Worker) was proven end-to-end, including restart persistence and graceful shutdown. The installed builds are outdated, an installed update was not performed (and is not currently safe: running processes lock the installed files and the production payload gate is still BLOCKED), and the RM fresh first-run workflow itself could not be exercised because its approved port 3313 is occupied by the user's running instance, which must stay untouched.

---

## 1. Baseline (Step 1)

- Git: HEAD `c4231ed`, staged 0, porcelain total 256 (71 unstaged tracked + 185 untracked) — matches the pre-task report exactly.
- Source SHA-256 (current repo):
  - `backend/app/Support/RuntimeDataPaths.php` — 7388 B — `6099A2D8BB2FD07899C504C0779763E42CA5158AF8E44261CEBE59E346CB364C`
  - `backend/tests/Unit/RuntimeDataPathsTest.php` — 10306 B — `920E4F4B1044285EC117893C02CDA7C904ED43FC0948AA4F4ADC36B8B2ED0EEC`
  - `worker/runtime_orchestrator.py` — 42400 B — `C2DBEA97DE810DCB4A691D67B077FA0B1951A562DCB0ED7A40ADD67B8779FA13`
  - `worker/tests/test_runtime_orchestrator.py` — 28953 B — `EF808D35EC5A9BD2C16937571C6FA733DBCC736899E4B96EED39061AEC8FEA37`
  - `installer/src/applymate-launch.ps1` — 8120 B — `FF1DCAD761A99FBC4C7F259DA82FC60C76DDAA81F967DF33AB748B68C2E1F55D`
  - `runtime-manager/src/identity.rs` — 10553 B — `CE65B9B132756B0061A111B343507FC8C56B6B072A4BD749457C3911A9998505`
  - `runtime-manager/src/install_layout.rs` — 26627 B — `3D44526794D8EC3AE876710D416BB182CAF5AD885AE812BC6CBA20DD3BA9595F`
  - `runtime-manager/src/service_spec.rs` — 29296 B — `7CB34F84255D42FD1032175B46B538EAA99B7D135956195C2AB83F29C59043ED`
- Installed locations found (two): `%LOCALAPPDATA%\Programs\ApplyMate` (Dec 7 build) and `C:\p16\localappdata9\Programs\ApplyMate` (Dec 9/10 build, junction target of Prompt 16 Temp workspace). Neither was written to.
- Real evidence files (read-only): `startup-status.json` at task start 563 B, mtime 2026-12-11T21:20:53+06:00, SHA-256 `04B07865…47C3911A`; `laravel.log` 8964 B, SHA-256 `FB16EE08…D08CB7A` (byte-identical at task end); `helper.log` live-appended by its own idle loop throughout (size grew) — see Preservation.
- Processes at baseline: 14120 mysqld (`C:\p16\...\runtime\mariadb\bin\mysqld.exe --defaults-file=%APPDATA%\ApplyMate\mariadb\my.ini`, created 19:20:18), 14656 ApplyMate.RuntimeManager.exe `serve` (created 19:20:17), 924 XAMPP mysqld 3306 (created 21:11:53). All three still alive with identical creation times at task end.

## 2. Source fix status (Step 2) — fix present, no new patch needed

Path normalization happens only through the `RuntimeDataPaths` abstraction (PHP) and its Python/Rust counterparts; reparse-point refusal (`ensureDirectories` throws on links) and the production/acceptance boundary in `applymate-launch.ps1` (AcceptanceMode requires explicit roots and fail-closed enclosure checks) are intact.

| Input form | Handling (current source) | Evidence |
|---|---|---|
| `\\?\C:\...` | Stripped to `C:\...` in PHP (`RuntimeDataPaths::stripVerbatimPrefix`, L185) and Python (`_normal_drive_path`, orchestrator L49); Rust `canonicalize_path_string` strips too (`identity.rs:80-88`) | Unit tests (below) + live artisan/orchestrator runs with verbatim roots |
| `\\?\UNC\server\share\...` | Converted to `\\server\share\...` in all three layers | PHP unit test `test_verbatim_unc_root_becomes_network_path` |
| `\\.\...` | Prefix stripped (device namespace form) | Same helper branch; no dedicated test (minor) |
| Normal drive path | Returned unchanged (`str_starts_with` guards) | Existing tests green |
| Junction/subst-resolved | Launchers resolve via GetFinalPathNameByHandle and **strip** the verbatim result (`applymate-launch.ps1:51-55`); RM `canonicalize_install_root` strips after `fs::canonicalize` (`install_layout.rs:607-616`) | Code reading; subst drive used in Step 7 |
| Relative path | Contract unchanged: accepted as-is (derived env paths stay relative; unit tests use absolute roots) | No behavior change introduced |

Known minor edge (documented, not fixed here): lowercase `\\?\unc\...` does not match the uppercase UNC branch and falls into the drive-strip branch, yielding a relative path. All canonicalizers emit uppercase `UNC`, so practical risk is low.

**Conclusion: the fix already exists in current source; no new patch was added (per Step 2.2).**

## 3. Installed status per component (Step 3)

| Component | %LOCALAPPDATA% install (Dec 7) | C:\p16 install (Dec 9/10) | Basis |
|---|---|---|---|
| PHP cache-path implementation | **OUTDATED** (no `RuntimeDataPaths.php` in its backend) | **OUTDATED** (file present, 6309 B, pre-fix — 0 `stripVerbatimPrefix` hits; current source is 7388 B with strip) | Hash + grep |
| Runtime Manager path normalization | **OUTDATED** (binary Dec 7, hash differs) | **OUTDATED** (behavioral: verbatim reached PHP on Dec 11 — its `larvel.log` dest is verbatim; exact internal entry point **UNKNOWN**) | Hashes: LOCALAPPDATA RM `F3ECBD70…` (4,417,536 B), P16 RM `0603391A…` (4,418,560 B) |
| Orchestrator normalization | **OUTDATED** (no `cache_prefix` logic, no strip helper) | **OUTDATED** (partial: `cache_prefix = ""` exists, but no verbatim strip for roots) | Grep of installed files |
| Launcher AcceptanceMode + explicit roots | **OUTDATED** (0 AcceptanceMode hits; 1373-byte simple launcher) | **OUTDATED** (identical simple launcher) | Grep |
| Corrected runtime env contract (normal cache paths) | **NOT USED** | **NOT USED** (Dec 11 failure proves verbatim reached Laravel) | startup-status + laravel.log |

Shell binary is identical in both installs (`8AE76E79…`, 9,049,088 B, Dec 7) and older than the current repo build (`7227C53C…`, 10,984,448 B).

## 4. Isolated workspace (Step 4) + env isolation (Step 5)

Run root `%TEMP%\opencode\ApplyMate-StartupRecovery\run-20261211-212912\` with `program`, `user-data`, `runtime-state`, `database`, `db-logs`, `laravel-storage`, `laravel-bootstrap-cache`, `worker`, `helper-logs` (+ `appdata`, `localappdata`, `logs`). Fail-closed check passed: no resolved path equals or lies inside real `%APPDATA%\ApplyMate`, `%LOCALAPPDATA%\Programs\ApplyMate`, `C:\p16`, any Prompt 16/17/19/20 evidence root, or the repo. Child processes ran with process-scoped `APPDATA`/`LOCALAPPDATA`/`APPLYMATE_*` overrides only; the Start Menu shortcut was never used. The workspace is preserved as evidence.

Program assembly: full copy of the isolated P20 program, overlaid with current repo backend code (app/bootstrap/config/database/routes/resources/public-build), current worker Python sources, a freshly built current-source Runtime Manager (`D0EDE1EE…`, 4,418,560 B) and the current shell build (`7227C53C…`, 10,984,448 B). User-data is a clone of the initialized P20 isolated user-data (identity, DPAPI secrets, initialized datadir lineage), with generated cache files removed to force regeneration proof.

## 5. PHP cache-path verification (Step 6) — ✅

With qualified PHP 8.4.28 against isolated roots (normal and `\\?\`-prefixed `APPLYMATE_USER_DATA_ROOT`):

- `is_dir()`/directory creation on normalized paths: OK in both cases.
- `artisan package:discover`: **DONE, exit 0 in both cases**.
- `packages.php` (960 B) and `services.php` (22,479 B) created in both cases.
- **Zero orphan `pac*.tmp`** in both cases; no error 123.
- Effective `APP_PACKAGES_CACHE` env printed by tinker shows the normalized (prefix-free) path even for verbatim input.

Underlying defect mechanism (reproduced last turn, still valid): Laravel `Filesystem::replace()` realpaths the destination (verbatim form) while `tempnam()` yields a short-form temp path; `rename(short → verbatim)` fails with Windows error 123 and orphans the temp file. Normal-form destinations always worked. The PHP strip removes verbatim input before any cache path is formed.

## 6. MariaDB init finding (new, separate from verbatim) — defaults-file long-datadir bug

During Step 7 assembly two MariaDB failures were isolated empirically:

1. The cloned P20 datadir fails to start from the mandated long run-root path: `Can't create test file '...\database\OFFICE-DESKTOP.lower-test' (Errcode: 22)`, `Can't change dir to '...\database\'`.
2. A fresh `mariadb-install-db` datadir at the same long path (108 chars) initializes fine, and mysqld starts fine with **explicit** `--datadir/--basedir/--port` args — but fails with the identical EINVAL when the datadir comes from `--defaults-file` (even via a short-path copy of the file, so the trigger is the datadir *value* obtained through option-file parsing, threshold between 104 and 108 chars as bracketed: 88/96/104 explicit-arg starts all succeeded).

Mitigation used for qualification: a session-scoped `subst R:` mapping to the run root, so the orchestrator-generated my.ini contains short `R:\user-data3\database` — startup then succeeds. This MariaDB defaults-file quirk is **not** fixed in product code by this task (verification only); production `%APPDATA%` datadir paths (~48 chars) are far below the threshold and unaffected. Follow-up proposal (not implemented): orchestrator/RM could also pass explicit `--datadir/--port` args alongside `--defaults-file` so long custom user-data paths remain safe.

## 7. Full isolated startup (Step 7) — ✅ core services

Orchestrator start with verbatim (`\\?\`) roots, fresh initialized datadir (see §6), cloned identity state, MariaDB port **3314** (free-port scan; 3306/3313 untouched), current-source Runtime Manager binary:

- **Runtime Manager:** RUNNING, `control pipe ready` (PID 6624, exe inside run program).
- **Installation identity:** `install.id` present (cloned isolated identity `528250cb…`); pipe `ApplyMate.RuntimeManager.528250cb6aa7f9dc` served.
- **DPAPI secrets:** `app_key.v1.bin` (383 B), `worker_hmac_secret.v1.bin` (378 B), `worker_token.v1.bin` (458 B) present in run state (names/sizes only inspected).
- **MariaDB init:** fresh datadir initialized via `mariadb-install-db` (system tables created); orchestrator created the `applymate` database (52 tables after migration) — root TCP account verified by query; the orchestrator-path database user is `root` (app-account grants belong to the RM first-run path, see Limitations).
- **Laravel migration:** 45 rows in `migrations` table.
- **Laravel health:** `GET /api/v1/health` → **200** `{"success":true,...,"status":"healthy",...}`.
- **Worker health:** `GET :8100/health` → **200** `{"status":"ok","worker":"applymate-browser","version":"1.1.0",...}`.
- **Queue worker / scheduler:** **not started by the orchestrator acceptance workflow** (no `queue:work`/`schedule:work` processes; RM pipe status shows no registered commands in this layout). They were previously proven under the RM-managed layout (Prompt 20) when port 3313 was free; not re-proven here (see Limitations).
- **Managed PIDs:** helper 6624, mysqld 9024, php 10496, worker 14672 — all exe paths inside the run program; `pids.json` recorded with start tokens.
- No mocked services: real MariaDB 10.11.20, real PHP 8.4.28, real Python worker, real RM binary. UI/Playwright not used in this step (separate step, per task).

## 8. Restart, persistence, graceful shutdown (Step 8) — ✅

- Disposable marker: `startup_recovery_marker` row id=1, `run_id=run-20261211-212912` inserted and read back.
- Authenticated pipe `stop` (both attempts): exit **3**, `STOP_BLOCKED / stop prerequisites unavailable` — correct fail-closed result because the RM lifecycle has no registered plan in the orchestrator-managed layout (pipe `status` beforehand: `lifecycle=stopped`, no commands). No false success.
- Orchestrator graceful stop (supported path for this layout): exit **0**, `{"stopped":["worker","php","mariadb","helper"],"failed":[]}`; all four PIDs exited; ports 3314/8080/8100 free.
- Restart: orchestrator start exit 0; Laravel/Worker health 200 again; marker row id=1 still present → **DB persistence proven**.
- Final graceful shutdown: pipe stop again STOP_BLOCKED (recorded), orchestrator stop exit 0; zero run-root processes remain; `pids.json` cleared. Subst drive mapping removed after shutdown.

## 9. Regression tests (Step 9)

| Suite | Result | Exit |
|---|---|---|
| PHP `RuntimeDataPathsTest` + `RuntimeDatabaseConfigTest` | **24 tests / 97 assertions OK** (12 + 12) | 0 |
| Python `tests.test_runtime_orchestrator` (full file) | **37 tests OK** | 0 |
| Rust `cargo test --lib identity` | **65 passed** | 0 |
| Rust `cargo test --lib layout` | **3 passed** | 0 |
| Rust `cargo test --lib service_spec` | **7 passed** | 0 |

No unrelated full suites were run in this step (per instruction); the full backend suite (522) and worker suite (92) were green in the immediately preceding turns with identical code.

## 10. User-data preservation & old processes (Step 1/8 evidence)

- PID **14120** (mysqld, 3313), **14656** (Runtime Manager), **924** (XAMPP mysqld, 3306): alive at task end with **original creation times** (19:20:18, 19:20:17, 21:11:53) — never stopped, restarted, or terminated.
- Real `laravel.log`: byte-identical (SHA-256 `FB16EE08…`, mtime 19:20:35) — not written.
- Real `helper.log`: grew by its own idle-loop appends (still-running helper); no writes by this task to that tree.
- Real `startup-status.json`: same 563-byte length; rewritten once at 21:30:31 by the live instance's own activity (not by this task — all task writes stayed inside the run root and repo test temp dirs).
- Real orphan `pac*.tmp` files were not touched. Diagnostic artifacts outside the run root: `%TEMP%\opencode\sr-db\` (short-path datadir test) and `%TEMP%\opencode\sr-my.ini` — left in place as evidence.

## 11. Installed update assessment (Step 10) — not safe / not performed

- Production payload qualification (`installer/manifests/production-payload-qualification.json`): **all five components BLOCKED** — PHP (D-03), MariaDB (D-04), Python (D-05), Chromium (D-06), WebView2 (D-07). No production installer may be built.
- Update/upgrade-transaction machinery exists (`installer/src/lifecycle/upgrade-transaction.ps1`) but overwriting the installed trees now would collide with running locked binaries (P16 mysqld/helper hold `C:\p16\...\ApplyMate` files and the real datadir). Any installed update must wait for: owner approval, a clean stop sequence for the half-dead instance, and payload qualification — none of which this task performs.

## 12. New build hashes & locations

| Artifact | Location | SHA-256 / size |
|---|---|---|
| Runtime Manager (current source build) | run `program\ApplyMate.RuntimeManager.exe` (built from `runtime-manager/target/release/applymate-runtime-manager.exe`) | `D0EDE1EE6174C9F2BA6E83E3269512DE99865F839534610A966BC8BB0AAA835E`, 4,418,560 B |
| Shell (current repo release build) | run `program\ApplyMate.exe` (copied from `src-tauri/target/release/applymate-shell.exe`) | `7227C53C98A74AF6618B957D2A1E17DBA5E32CBCC54E457F038868FE39C69CEF`, 10,984,448 B |
| PHP | qualified 8.4.28 (`%TEMP%\opencode\ApplyMate-Prompt13-PHP\run-745519bb`) for tests; run program `runtime\php` for services | — |
| MariaDB / Python | run program copies (10.11.20 / 3.12.10 payloads from isolated P20 program) | — |

## 13. Limitations (why PARTIAL, not PASS)

1. **RM fresh first-run not exercised:** `first-run-complete` pins approved MariaDB port 3313 (`first_run_complete.rs` `APPROVED_PORT`); 3313 is occupied by the user's must-not-touch instance. Qualification therefore used the supported orchestrator acceptance workflow with a pre-provisioned cloned identity + freshly initialized datadir. RM account provisioning/grants and queue/scheduler lifecycle under RM management remain as previously proven (Prompt 20), not re-proven here.
2. **Queue worker / scheduler absent** in the orchestrator acceptance layout (by design of that workflow; verified absent, not silently assumed).
3. **MariaDB `--defaults-file` long-datadir EINVAL** discovered (§6): mitigated in this qualification via subst-short paths; not fixed in product code. Production `%APPDATA%` paths are short and unaffected, but long custom user-data roots remain at risk — follow-up proposed in §6.
4. **Installed builds remain outdated** (§3); installing the fix requires the owner actions below.

## 14. Remaining owner actions

1. Gracefully stop the half-dead instance (mysqld 14120 + helper 14656) via its supported channels, then remove/ignore orphan `pac*.tmp` leftovers in the real cache.
2. Rebuild/reinstall from current source into the real install locations (or a fresh install), then launch once and confirm `laravel_api RUNNING` with no new `pac*.tmp` in `%APPDATA%\ApplyMate\bootstrap\cache`.
3. Decide the MariaDB long-path follow-up (explicit CLI args alongside `--defaults-file`, or a documented max user-data path length).
4. Production payload gate (D-03…D-07 + D-09/D-11) remains blocked — no production installer until owner decisions complete. This task makes no production claim.

## Final verdict

**PARTIAL — Source and isolated runtime fixed; installed update pending**
