# Prompt 06/20 — Unified Release Build Pipeline & Strict Payload Qualification

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** One authoritative, deterministic, fail-closed installer build pipeline. No duplicate
release-decision logic; strict allowlist auditing; aggregate-hash verification; machine-readable
production qualification; isolated build attempts. No runtime payload was downloaded, no existing
installer/staging artifact was touched, no Git staging or commit occurred.

---

## A. Baseline source hashes (verified before editing)

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/build_release.ps1` | 5,916 | `f9b521bb5820018ce386062fb05598934f8ab8374ba40525fb69d3a0071ba2d8` |
| `installer/src/packaging/build_payload.py` | 8,413 | `292d98896f84b3cee1f0b5d5618dc33c0de3abfcc9f409d3308cacfd1121f4c4` |
| `installer/src/packaging/allowlist.py` | 6,686 | `71cca7b1b0beba184f5d8b8fe18da5c73954e829e22de6e8117af414dd873171` |
| `installer/src/packaging/payload_manifest.py` | 3,545 | `dea9e7548c0a3564b4e073bc2a839d137bdcfd813c492439f1354aeb94a635c0` |
| `installer/src/packaging/qualification.py` | 6,949 | `dea1c6e18bb7f2482ac36e69a32ab3a92bd264c81da52088db67f4d4fe1468c1` |
| `installer/src/packaging/qualify_payloads.py` | 1,627 | `6c0d7249fd75c983de93b27c463eeb0abc98fa77dc78a0fcae8ebabd031b2d84` |
| `installer/src/packaging/verify_payload.ps1` | 6,883 | `2e80fdeb9a9a034e9d630c228f51233134fa8b09235f8b6b266e87d9c4b336b0` |
| `installer/src/ApplyMate-Installer.nsi` | 7,937 | `887a9ad93d07db0db0e2aaa745c7fa09dcc23297ac0405da141f7743db82740e` |
| `installer/src/tests/test_packaging.py` | 62,330 | `79665a857cae645d72b711aba74b84d3a7c3e0f3c37879a7884a4337330e7648` |
| `installer/manifests/production-payload-qualification.json` | 4,593 | `9168733441c92704ee91464ef167b9e41b8769402e81b41c9c2a80ac82dba77e` |

Originals preserved under `project-management/security-reports/final-completion/prompt-06/originals/`
(no overwrite). Prompt 02–05 evidence unchanged:
`31665c69…8a5bebb6`, `861afd16…c14bebc582b`, `45b2e8b1…abdbf`, `02dbf617…2cb`.

Git at baseline: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`,
315 porcelain entries, 0 staged, 0 stashes.

---

## B. Files modified

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `installer/build_release.ps1` | 5,663 | 125 | `86dd396f97ed65b70f198a9cbfc60028094b61a31f3309a6e3ee4becb61693da` |
| `installer/src/packaging/build_payload.py` | 12,231 | 286 | `28448b5e9f3db31c351eccfc715d9a95b4f8fac157a0e5b9c37414317e25a525` |
| `installer/src/packaging/allowlist.py` | 8,510 | 235 | `21d8e00605539a6a839cfdc5ba217b27d8ae5931bd5a28e2be171f238985f997` |
| `installer/src/packaging/payload_manifest.py` | 4,097 | 110 | `d7b7925922b46a176d3be8d52b1bc93f60dce781854d134be12a3a2827863301` |
| `installer/src/packaging/qualification.py` | 8,084 | 198 | `12008359c8e539cfdb1c8a009e7cd2aabefcc77b11fc8c9a60e1b455d5b69ff7` |
| `installer/src/packaging/qualify_payloads.py` | 1,627 | 43 | `8a9cb52b69e1ae34f4f79525428da418d8022296fd97f77e0adb8df213162a84` |
| `installer/src/tests/test_pipeline.py` (new) | 11,907 | 246 | `e4049017de729ade877bf0fd9eda4686789f5bf4ceb778519e92def03ee85efb` |
| `installer/docs/BUILD.md` | 3,940 | 83 | `fee86d17390fbe3ce11229b1ee2d3faaef76fadee866e81179eaa50152853e51` |
| `installer/docs/OPERATIONS.md` | 4,505 | 78 | `a06060d606e1c0925d67bb09f1e45e3a7eec2f9a9b045b4cacfa62832f888809` |
| `installer/docs/PRODUCTION-PAYLOAD-ACQUISITION.md` | 2,554 | 22 | `d0a877c012bb4ff45d8e69e3bd11a33055cedbd97e800d4dabe0c65bda896f6e` |

Unchanged security anchors: `verify_payload.ps1`, `ApplyMate-Installer.nsi`,
`upgrade-transaction.ps1`, `uninstall_cleanup.ps1`, `uninstall.ps1`, production qualification JSON.

---

## C. Final authoritative build flow

`installer/build_release.ps1` (lines 6–9 documentation, 62–125 implementation):

1. **Unique isolated release dir** (`prompt-06-<timestamp>-<guid>`), separate staging/artifacts/logs.
2. **Qualification gate** (`:64`): `qualify_payloads.py --check <manifest>`; production exits 3 on
   any blocker before staging is created.
3. **Canonical staging** (`:74`): `build_payload.py --mode <mode> --production-manifest <manifest>`.
4. **PowerShell 5.1 verification** (`:82`): `verify_payload.ps1 -InstallDir <staging>`.
5. **NSIS tool discovery** (`:89-103`): PATH, project-local, Program Files, Program Files (x86);
   exit 6 if absent.
6. **Output collision refusal** (`:105`) and compile of the real `ApplyMate-Installer.nsi` (`:110`).
7. **Artifact verification** (`:117-124`): path, size, SHA-256, mode label.

There is no inline allowlist/manifest/qualification logic in PowerShell. The test source-contract
asserts the forbidden imports/calls are absent.

Key Python implementation points:
- `qualification.py:153` `gate_report()` — machine-readable per-component blockers;
  `production_gate()` at `:196` now delegates to it (one decision implementation).
- `qualify_payloads.py:15` `--check` and `:20` gate evaluation.
- `build_payload.py:46-64` reparse detection and source walk; `:67` `build(...)`; `:112-119`
  duplicate/case-collision rejection; `:188` explicit source audit; `:210-213` NSIS include is
  itself packaged; `:236-251` manifest+include agreement and no wildcard; `:257` CLI with
  `--mode` and production-only gate enforcement.
- `allowlist.py:144` `audit_paths()` and `:181` `validate_staging()` now expose
  accepted/excluded/unexpected explicitly.
- `payload_manifest.py:53-95` verifies SHA-256, size, extra/missing files and aggregate hash.

---

## D. Allowlist enforcement results

- `APPROVED_PATTERNS` / `EXCLUDE_PATTERNS` are unchanged in policy; enforcement is now strict.
- Source files are enumerated and classified before any copy: `ACCEPT` copied, `EXCLUDED`
  recorded in the report, `UNEXPECTED` becomes an explicit blocker (no silent skip).
- Reparse points in source trees raise `RuntimeError`; path traversal is rejected by `classify()`.
- Duplicate destinations and case-collisions are rejected.
- Missing build outputs, worker files, installer sources, backend tree and built SPA are blockers.
- Real-repository test build correctly refused 39 unexpected backend source files (temporary
  `_tmp_phase*` scripts, `.editorconfig`, `README.md`, `debug2.txt`, `favicon.ico`, etc.) rather
  than adding them to the allowlist. This is the intended fail-closed behavior.

---

## E. Manifest consistency results

- One canonical generator (`payload_manifest.generate`) used by `build_payload.py`.
- Deterministic ordering verified by byte-identical manifests from two independent staging trees.
- SHA-256, byte size, extra staged file and missing staged file checks all executed and passed.
- Aggregate hash verification added without a schema change (schema 1 field already existed);
  tampered aggregate is detected (`aggregate hash mismatch`).
- `installer/payload_files.nsh` is hashed, inventoried and given its own `File "/oname=..."` line;
  include directive count equals manifest file count (29 in isolated fixture).
- No `File /r` or `*.*` emitted.
- The manifest remains **unsigned**; it is not cryptographically authenticated.

---

## F. Production qualification results (all five payloads)

`qualify_payloads.py --check installer/manifests/production-payload-qualification.json` exit **3**.
Machine-readable `gate_report`: `eligible=false`, `required_components = [chromium, mariadb, php, python, webview2]`.

| Component | Version | State | Redistribution | Hash | Signature | Blockers |
|---|---|---|---|---|---|---|
| PHP | 8.4.28 | BLOCKED | BLOCKED (D-09) | none | NOT VERIFIED | 4 |
| MariaDB | 10.11.20 | BLOCKED | BLOCKED (D-09) | none | NOT VERIFIED | 4 |
| Python | 3.12.10 | BLOCKED | BLOCKED (D-09) | none | NOT VERIFIED | 4 |
| Chromium | r1134 / 129.0.6668.29 | BLOCKED | BLOCKED (D-09) | none | NOT VERIFIED | 4; D-06 acquisition prohibited |
| WebView2 | not selected | BLOCKED | BLOCKED (D-09) | none | NOT VERIFIED | 4; D-07 bundling prohibited |

No hash, URL or signature was fabricated. Owner decisions were not changed. Production packaging
stopped before creating staging.

---

## G. Existing artifact preservation

| Artifact | Bytes | SHA-256 | Result |
|---|---:|---|---|
| `installer/ApplyMate-0.1.0-Setup.exe` | 206,111,016 | `7287a2a5ff36e3a68796a1363a280bf6acfaa798cda6f413752e28ca6c4fab17` | unchanged |
| `installer/ApplyMate-0.1.0-Setup-UserTest.exe` | 206,148,058 | `8360e725fe16a32d410d0a4ac45f30a17534cc7008d854a5db6f622e88747ba9` | unchanged |

Four pre-existing `project-management/builds/*` staging directories were listed before and after
the tests; no directory was deleted or modified by this pipeline. Test builds used `%TEMP%` only.

---

## H. Actual tool discovery

| Tool | Result |
|---|---|
| `makensis` on PATH | MISSING |
| `C:\Program Files\NSIS\makensis.exe` | absent |
| `C:\Program Files (x86)\NSIS\makensis.exe` | **present** (this host) |
| Python | `C:\Python314\python.exe` 3.14.7 |
| PHP / Composer / Node / Cargo / Rust / .NET | unchanged from Prompt 01 |

NSIS compilation is therefore **available on this host** via the discovered absolute path, while
the production payload gate remains the blocking condition. No software was installed.

---

## I. Executed test results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**97 tests, 1 skipped, exit 0 — PASS.** 19 new `PipelineTests` all executed:

| Test | Result |
|---|---|
| `test_single_pipeline_builds_complete_inventory` | PASS |
| `test_build_release_has_no_duplicate_validation_logic` | PASS |
| `test_unexpected_source_file_is_rejected` | PASS |
| `test_explicit_exclusion_is_recorded_not_silent` | PASS |
| `test_missing_required_source_fails` | PASS |
| `test_unsafe_path_rejected` | PASS |
| `test_duplicate_destination_rejected` | PASS |
| `test_reparse_point_in_source_is_rejected` | PASS |
| `test_manifest_is_deterministic` | PASS |
| `test_hash_size_and_aggregate_verification` | PASS |
| `test_extra_and_missing_staged_files_rejected` | PASS |
| `test_nsis_include_inventory_agreement_and_no_wildcard` | PASS |
| `test_production_gate_blocks_all_five_payloads` | PASS |
| `test_production_mode_never_runs_with_blocked_payloads` | PASS |
| `test_test_only_bypass_cannot_produce_production_release` | PASS |
| `test_existing_installer_artifacts_are_preserved` | PASS |
| `test_staging_directories_are_preserved` | PASS |
| `test_powershell_5_verifier_still_runs` | PASS |
| `test_build_output_collision_refused` | PASS |

Regression suites: backend PHPUnit **481 tests / 2,692 assertions / 9 skipped — PASS**;
worker venv suite **74 tests — PASS**. Prompt 02 verifier tests, Prompt 03 uninstaller tests,
Prompt 04 migration/separation tests and Prompt 05 transaction tests are all included in the
97-test installer suite and remain green.

Symbolic-link creation remains skipped due to OS privilege; junction reparse tests passed.

---

## J. Build attempt and actual exit codes

**Production attempt** (isolated `%TEMP%\applymate-p06-production-attempt`):
- qualification exit **3**, `[build] ABORT: production qualification gate blocked; no staging created`
- `PRODUCTION_EXIT=3`, `STAGING_CREATED=False`
- No production installer produced.

**Real-source test attempt** (`-Mode test` against the repository):
- build exit **4** because strict auditing reported 39 unexpected backend source files; no staging
  was produced. This demonstrates the new fail-closed behavior; those files were **not** added to
  the allowlist.

**Clean isolated test attempt** (`-Mode test`, synthetic clean source fixture from `SourceFixture`,
same canonical pipeline and discovered `makensis`):
- qualification exit 3 (blockers reported, allowed only with `-test` label),
- build exit 0, `staging_verification_exit=0` (`payload verification OK: 29 files`),
- `nsis_exit=0`, artifact
  `ApplyMate-Setup-0.1.0-p06-clean-test-test.exe`, 235,783 bytes,
  SHA-256 `a9e7ab6acf682ac66250d569eac03605b4072495c5ab24cf104f206c3619e051`,
  `MODE=test`, overall exit **0**.

This artifact is explicitly a **test** package in `%TEMP%`; it is not a production installer and
was not copied into the repository.

---

## K. Remaining external blockers

1. All five production runtime payloads remain BLOCKED (D-03/D-04/D-05/D-06/D-07), with D-09
   redistribution unapproved. No production release can be built.
2. Code signing (D-11) remains unavailable; only unsigned artifacts are possible.
3. `makensis` is not on PATH on this host; the pipeline found it at
   `C:\Program Files (x86)\NSIS\makensis.exe`. Other hosts may hit exit 6.
4. The real repository source tree currently contains 39 unapproved backend files; strict
   packaging reports them rather than silently omitting them. Owner review is required before
   any allowlist change.
5. The manifest is unsigned integrity data, not an authenticated artifact.
6. Symbolic-link source tests remain skipped (OS privilege); junction reparse tests passed.

---

## L. New file SHA-256 values

See section B for all modified/new files. Key new values:
- `test_pipeline.py` `e4049017…e85efb`
- `build_payload.py` `28448b5e…17e25a525`
- `build_release.ps1` `86dd396f…61693da`
- `allowlist.py` `21d8e006…758985f997`
- `payload_manifest.py` `d7b79259…863301`
- `qualification.py` `12008359…b5b69ff7`
- `qualify_payloads.py` `8a9cb52b…df213162a84`

---

## M. Final Git status

Branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
315 porcelain entries: 96 modified, 219 untracked; 0 staged; 0 stashes. No reset, clean,
restore, staging or commit was performed.

---

## N. Updated 20-prompt execution ledger

| Prompt | Status | Evidence |
|---|---|---|
| 01 Source audit | Complete | Installer Source Audit |
| 02 Verifier fix | Complete — 30 tests PASS | `PROMPT-02-VERIFIER-FIX.md` |
| 03 Uninstaller safety | Complete — 53 PASS / 1 skip | `PROMPT-03-UNINSTALLER-SECURITY.md` |
| 04 Runtime data separation | Complete — 481 + 74 + 64 PASS | `PROMPT-04-RUNTIME-DATA-SEPARATION.md` |
| 05 Upgrade transaction | Complete — 78 PASS / 1 skip; NSIS compile then available | `PROMPT-05-UPGRADE-TRANSACTION.md` |
| 06 Unified build pipeline | Complete — 97 PASS / 1 skip; production gate exit 3; isolated test build exit 0 | this report |
| 07–20 | Not started | reserved |
