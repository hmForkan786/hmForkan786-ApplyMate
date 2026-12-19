# Prompt 07/20 — Real-Source Backend Payload Reconciliation

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Classify every previously unexpected backend source entry, update the canonical
allowlist with explicit documented exclusions, validate the real source tree and compile an
isolated test installer. No production release was produced; the qualification gate still fails.
No file was deleted, no Git staging/commit occurred.

---

## A. Baseline hashes

| File | Bytes | SHA-256 before edits |
|---|---:|---|
| `installer/src/packaging/allowlist.py` | 8,510 | `21d8e00605539a6a839cfdc5ba217b27d8ae5931bd5a28e2be171f238985f997` |
| `installer/src/packaging/build_payload.py` | 12,231 | `28448b5e9f3db31c351eccfc715d9a95b4f8fac157a0e5b9c37414317e25a525` |
| `installer/src/packaging/payload_manifest.py` | 4,097 | `d7b7925922b46a176d3be8d52b1bc93f60dce781854d134be12a3a2827863301` |
| `installer/src/packaging/qualification.py` | 8,084 | `12008359c8e539cfdb1c8a009e7cd2aabefcc77b11fc8c9a60e1b455d5b69ff7` |
| `installer/build_release.ps1` | 5,663 | `86dd396f97ed65b70f198a9cbfc60028094b61a31f3309a6e3ee4becb61693da` |
| `backend/composer.json` | 2,523 | `0ca511434b1b3293fd676f2f5cd55acb64ddf9a88534850e93566af5c848f03a` |
| `backend/composer.lock` | 342,081 | `17d04bb97355009ab3b2d23992341077b8362c30c72779473062adad7e624c37` |
| `installer/src/tests/test_pipeline.py` | 11,907 | `e4049017de729ade877bf0fd9eda4686789f5bf4ceb778519e92def03ee85efb` |

Previous evidence unchanged: P02 `31665c69…8a5bebb6`, P03 `861afd16…c14bebc582b`,
P04 `45b2e8b1…abdbf`, P05 `02dbf617…2cb`, P06 `a2d866b3…897c97d`.

`prompt-07/originals/` contains copies made after the first edit; `README-originals.md` records
that they are **not** byte-identical to the baseline above. No earlier file was overwritten.

---

## B. All unexpected entries and classifications

**Important accuracy note:** Prompt 06 described “39 unexpected backend files”. A fresh real-source
audit at the start of Prompt 07 returned **41** entries. All 41 are classified below; none were
silently dropped.

Classification legend: **A** REQUIRED_RUNTIME, **B** BUILD_TIME_ONLY, **C** DEVELOPMENT_TEST_ONLY,
**D** EXPLICITLY_EXCLUDED, **E** UNRESOLVED.

| # | Exact relative path | Type | Class | Reason / source reference | Allowlist decision |
|---:|---|---|---|---|---|
| 1 | `app/backend/.editorconfig` | file | C | Editor settings; no runtime reference | explicit exclusion |
| 2 | `app/backend/.gitattributes` | file | D | Git metadata | explicit exclusion |
| 3 | `app/backend/.gitignore` | file | D | Git metadata | explicit exclusion |
| 4 | `app/backend/_tmp_phase610_inspect.php` | file | C | Temporary phase-6 verification script | explicit exclusion |
| 5 | `app/backend/_tmp_phase610_isolated_task.php` | file | C | Temporary phase-6 verification script | explicit exclusion |
| 6 | `app/backend/_tmp_phase610a_tls_verify.php` | file | C | Temporary TLS probe | explicit exclusion |
| 7 | `app/backend/_tmp_phase610b_adapter_validation.php` | file | C | Temporary adapter probe | explicit exclusion |
| 8 | `app/backend/_tmp_phase610d_admin_verify.php` | file | C | Temporary admin verification | explicit exclusion |
| 9 | `app/backend/_tmp_phase610d_route_access_verify.php` | file | C | Temporary route probe | explicit exclusion |
| 10 | `app/backend/_tmp_phase62_dispatch.php` | file | C | Temporary scheduler dispatch probe | explicit exclusion |
| 11 | `app/backend/_tmp_phase62_sched.php` | file | C | Temporary scheduler probe | explicit exclusion |
| 12 | `app/backend/_tmp_phase62_task.php` | file | C | Temporary queue probe | explicit exclusion |
| 13 | `app/backend/_tmp_phase63_audit.php` | file | C | Temporary audit probe | explicit exclusion |
| 14 | `app/backend/_tmp_phase63_check.php` | file | C | Temporary check probe | explicit exclusion |
| 15 | `app/backend/_tmp_phase63_dispatch.php` | file | C | Temporary dispatch probe | explicit exclusion |
| 16 | `app/backend/_tmp_phase63_unavail.php` | file | C | Temporary unavailability probe | explicit exclusion |
| 17 | `app/backend/_tmp_phase63_verify.php` | file | C | Temporary verification probe | explicit exclusion |
| 18 | `app/backend/_tmp_phase64_alert.php` | file | C | Temporary alert probe | explicit exclusion |
| 19 | `app/backend/_tmp_phase64_audit.php` | file | C | Temporary audit probe | explicit exclusion |
| 20 | `app/backend/_tmp_phase64_final.php` | file | C | Temporary final-check probe | explicit exclusion |
| 21 | `app/backend/_tmp_phase64_verify.php` | file | C | Temporary verification probe | explicit exclusion |
| 22 | `app/backend/_tmp_phase65_alerts.php` | file | C | Temporary alert probe | explicit exclusion |
| 23 | `app/backend/_tmp_phase65_alldue.php` | file | C | Temporary due-items probe | explicit exclusion |
| 24 | `app/backend/_tmp_phase65_jobs.php` | file | C | Temporary jobs probe | explicit exclusion |
| 25 | `app/backend/_tmp_phase65_qsuccess.php` | file | C | Temporary queue-success probe | explicit exclusion |
| 26 | `app/backend/_tmp_phase65_qtimeout.php` | file | C | Temporary queue-timeout probe | explicit exclusion |
| 27 | `app/backend/_tmp_phase65_qunavail.php` | file | C | Temporary queue-unavailable probe | explicit exclusion |
| 28 | `app/backend/_tmp_phase65_results.php` | file | C | Temporary results probe | explicit exclusion |
| 29 | `app/backend/_tmp_phase65_saved.php` | file | C | Temporary saved-search probe | explicit exclusion |
| 30 | `app/backend/_tmp_phase68_real_source_probe.php` | file | C | Temporary source probe | explicit exclusion |
| 31 | `app/backend/_tmp_phase69_live_source_probe.php` | file | C | Temporary live-source probe | explicit exclusion |
| 32 | `app/backend/_tmp_phase69_tls_probe.php` | file | C | Temporary TLS probe | explicit exclusion |
| 33 | `app/backend/_tmp_phase69_worker_health_probe.php` | file | C | Temporary worker probe | explicit exclusion |
| 34 | `app/backend/bootstrap/cache/.gitignore` | file | D | Git metadata | explicit exclusion |
| 35 | `app/backend/bootstrap/cache/packages.php` | file | B | Composer package cache; regenerated under `%APPDATA%` via `APP_PACKAGES_CACHE` (Prompt 04) | explicit exclusion |
| 36 | `app/backend/bootstrap/cache/services.php` | file | B | Laravel service cache; regenerated via `APP_SERVICES_CACHE` | explicit exclusion |
| 37 | `app/backend/database/.gitignore` | file | D | Git metadata | explicit exclusion |
| 38 | `app/backend/debug2.txt` | file | C | Ad-hoc debug note | explicit exclusion |
| 39 | `app/backend/public/favicon.ico` | file | D | Blade uses `/branding/applymate-favicon.ico` (`resources/views/app.blade.php:11`) | explicit exclusion |
| 40 | `app/backend/public/robots.txt` | file | D | No runtime reference; not served by the SPA shell | explicit exclusion |
| 41 | `app/backend/README.md` | file | C | Repository documentation | explicit exclusion |

No entry is class A REQUIRED_RUNTIME or E UNRESOLVED. No broad `backend/**` approval was added.

---

## C. Required runtime dependency analysis

- `backend/composer.json:8-16` requires PHP ^8.2, Dompdf, Laravel 12, Sanctum, PHPWord and
  smalot/pdfparser; `composer.lock` contains 86 production packages and a separate `packages-dev`
  list (PHPUnit, Pint, Pail, Sail, Faker, Mockery, etc.).
- Autoload (`composer.json:26-31`) is PSR-4 for `App\` → `app/`, `Database\Factories\` and
  `Database\Seeders\`. The whole locked `vendor/` tree remains approved because Composer's
  generated `autoload_files.php` can reference nominally dev-only packages; dev packages are not
  separately shipped as standalone source outside `vendor/`.
- Laravel bootstrap requirements verified present and accepted: `bootstrap/app.php`,
  `bootstrap/providers.php`, `bootstrap/services.php`, `bootstrap/packages.php`, `config/*.php`
  (20 files including Prompt 04's `view.php`), `routes/{api,web,console}.php`, `public/index.php`,
  `artisan`, `composer.json`, `composer.lock`, `resources/views/app.blade.php`.
- Built SPA assets verified present: `public/build/index.html`, `manifest.json` and `assets/*`;
  branding assets include `manifest.webmanifest`, `applymate-favicon.ico`, `applymate-favicon-32.png`.
- `resources/js/**` remain build-time inputs already accepted before this prompt; their approval
  was left unchanged to satisfy “all original accepted paths remain accepted”.
- Worker integration files (`app/worker/*`) and installer/runtime helpers remain accepted.
- Runtime-generated state (storage/logs, sessions, caches, uploads, SQLite DB, `.env`) is excluded
  by existing rules and Prompt 04 places generated data under `%APPDATA%\ApplyMate`.

---

## D. Final allowlist changes

`allowlist.py` gained explicit `EXCLUDE_PATTERNS` entries for each class C/D/B path above and a
documented `EXCLUSION_REASONS` map plus `exclusion_reason()` helper. No `APPROVED_PATTERNS` entry
was broadened; no runtime path was newly approved. `build_payload.py` now imports
`exclusion_reason`, records `excluded_details` and `source_totals` in the build report, and refuses
when accepted + excluded + unexpected does not equal the discovered inventory.

---

## E. Explicit exclusion list

The full list is section B. Grouped patterns now in `allowlist.py`:

- `^app/backend/\.editorconfig$`, `^app/backend/\.gitattributes$`, `^app/backend/\.gitignore$`
- `^app/backend/README\.md$`, `^app/backend/debug2\.txt$`
- `^app/backend/_tmp_[^/]*\.php$`
- `^app/backend/database/\.gitignore$`
- `^app/backend/bootstrap/cache/\.gitignore$`
- `^app/backend/bootstrap/cache/(packages|services)\.php$`
- `^app/backend/public/(favicon\.ico|robots\.txt)$`

Existing secret/data exclusions (`.env*`, `storage/*`, `*.sqlite`, `bootstrap/cache/config.php`,
tests, git metadata, etc.) remain in force.

---

## F. Actual source audit totals

Real repository audit through the canonical builder:

| Metric | Count |
|---|---:|
| Discovered source entries | 10,006 |
| Accepted (runtime payload) | 9,706 |
| Explicitly excluded (documented) | 300 |
| Unexpected / unresolved | 0 |
| Missing required | 0 |
| Duplicate / case-collision / reparse | 0 |
| Blockers | 0 |
| Accounted | 10,006 |

Every discovered entry is accounted for; no silent omission.

---

## G. Test results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**104 tests, 1 skipped, exit 0 — PASS.** New tests in `BackendPayloadReconciliationTests` (5):
original accepted paths remain accepted (PASS), required runtime paths accepted (PASS), all
reconciled exclusions documented with reasons (PASS), secrets/user data excluded (PASS),
unexpected paths still rejected (PASS). New `PipelineTests` methods: source inventory fully
accounted (PASS), backend dependency closure complete (PASS). All Prompt 02–06 tests remain green
in the same suite. Symbolic-link creation remains skipped (OS privilege); junction reparse tests pass.

---

## H. Real-source test build results

Authoritative pipeline, isolated `%TEMP%\applymate-p07-real-source-test`, unique version
`0.1.0-p07-real-test`, discovered `makensis` at `C:\Program Files (x86)\NSIS\makensis.exe`:

- qualification exit 3 (blockers reported; `-test` label only),
- build exit 0, `staging_verification_exit=0` — `payload verification OK: 9,706 files`,
- `nsis_exit=0`, artifact `ApplyMate-Setup-0.1.0-p07-real-test-test.exe`,
  **16,028,261 bytes**, SHA-256
  `14928d7c03d6179f669585c734959cd5e3d505cfce682245dff074ad73344a12`, `MODE=test`, overall exit 0.

This is a test artifact in `%TEMP%`; it is not a production installer and was not copied into the
repository. No existing EXE or staging directory was overwritten.

---

## I. Manifest and NSIS include consistency

- Manifest entries: **9,706**.
- NSIS `File "/oname=..."` directives: **9,706**; no `File /r`, no `*.*`.
- Aggregate SHA-256: `9a271915ab7b6cfcf77a56c07c47dff1a9607730d897ef7708c8c6c3271de49e`.
- Verification of manifest paths: 9,706 `ACCEPT`, 0 non-accepted, 0 missing required paths.
- Required-file probe (artisan, composer files, bootstrap, config/view.php, public index/build
  manifest, routes/api.php, vendor/composer/installed.php, worker files, upgrade helper, verifier,
  version.txt): all present.

---

## J. Production qualification status

`qualify_payloads.py --check installer/manifests/production-payload-qualification.json` exit **3**.
`eligible=false`, 5 required components, 20 blocker lines. PHP 8.4.28, MariaDB 10.11.20,
Python 3.12.10, Chromium r1134 and WebView2 remain `BLOCKED` with D-09 redistribution blocked, no
artifact hash and no valid signature evidence. D-06/D-07 prohibit acquisition/bundling. No hash,
URL, signature or owner approval was invented. Production packaging continues to fail closed.

---

## K. New source hashes

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `installer/src/packaging/allowlist.py` | 10,696 | 275 | `8008672ac80bc323c71282a37715dba676c0d6bd4edd07c7ed59fc9bdaab4e58` |
| `installer/src/packaging/build_payload.py` | 12,923 | 300 | `11e1990cb85629e55f5129c32dbd17f572b56e8d05894fc8bb3e662084b33a03` |
| `installer/src/tests/test_pipeline.py` | 17,612 | 352 | `e0c04d46aba7ebcf0e95cbc442cfce219eac11570285a41207c3a1dfd472c3be` |

Prompt 06 evidence and all Prompt 02–05 evidence hashes are unchanged (section A).

---

## L. Git status

Branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
315 porcelain entries: 96 modified, 219 untracked; 0 staged; 0 stashes. No reset, clean,
restore, staging or commit was performed.

---

## M. Updated 20-prompt completion ledger

| Prompt | Status | Evidence |
|---|---|---|
| 01 Source audit | Complete | Installer Source Audit |
| 02 Verifier fix | Complete — 30 tests PASS | `PROMPT-02-VERIFIER-FIX.md` |
| 03 Uninstaller safety | Complete — 53 PASS / 1 skip | `PROMPT-03-UNINSTALLER-SECURITY.md` |
| 04 Runtime data separation | Complete — 481 + 74 + 64 PASS | `PROMPT-04-RUNTIME-DATA-SEPARATION.md` |
| 05 Upgrade transaction | Complete — 78 PASS / 1 skip | `PROMPT-05-UPGRADE-TRANSACTION.md` |
| 06 Unified build pipeline | Complete — 97 PASS / 1 skip | `PROMPT-06-UNIFIED-BUILD-PIPELINE.md` |
| 07 Backend payload reconciliation | Complete — 104 PASS / 1 skip; real-source test build exit 0; production gate exit 3 | this report |
| 08–20 | Not started | reserved |
