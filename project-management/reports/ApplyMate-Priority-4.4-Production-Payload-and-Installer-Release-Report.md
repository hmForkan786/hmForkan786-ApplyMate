# ApplyMate Priority 4.4 — Production Payload and Installer Release Report

**Date:** 2026-12-06
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (before and after)
**Mode:** Production payload qualification and release preparation. No downloads, installs, signing, publication or production build.
**Final verdict:** `BLOCKED — OWNER APPROVAL OR REQUIRED ARTIFACTS MISSING`

---

## 1. Accepted baseline reused

NSIS 3.13, explicit allowlist, SHA-256 manifest, fail-closed packaging, fresh install, installed verification, read-only repair, upgrade with `Start-Process -Wait -PassThru`, post-upgrade verification, backup preservation, uninstall and user-data preservation were reused without modification. The 12 accepted installer tests remain passing; 7 new qualification tests were added (19 total).

## 2. Runtime payload qualification inventory

| Component | Required | Local artifact evidence | State | Reason |
|---|---|---|---|---|
| PHP | 8.4.28 x64 TS VS17 | POC 8.4.24 / 8.4.27, unsigned, no recorded hash | `BLOCKED` | Version mismatch and no acquisition authorization |
| MariaDB | 10.11.20 Windows x64 | POC `mysqld.exe` reports 10.11.20 but is a 13,312-byte unsigned shim; initializer hash `736EF1E3…7AC4` matches source constant | `BLOCKED` | Not a production distribution; no acquisition authorization |
| Python | 3.12.10 embeddable x64 | POC 3.12.9; dev venv 3.14.7 with drifted pins | `BLOCKED` | Version mismatch; no acquisition authorization |
| Chromium | Playwright r1134 | no browser binary in repo; prior local archive hash only, no vendor digest | `BLOCKED` | D-06 prohibits acquisition/bundling |
| WebView2 | offline/fixed runtime | no payload in repo | `BLOCKED` | D-07 prohibits acquisition/bundling |

No artifact was marked `QUALIFIED`. A checksum alone was not treated as provenance or redistribution approval. POC binaries were not substituted for production payloads.

## 3. Compatibility results

- PHP: source requires `^8.2` with locked packages needing ≥8.4.1; approved candidate 8.4.28 TS VS17. POC 8.4.24/8.4.27 rejected by exact pin logic (`version_compatible()` test).
- MariaDB: `mariadb_bootstrap.rs` pins `10.11.20-MariaDB`, `mariadb_init.rs` pins initializer SHA-256 and x64 machine; POC shim is not the distribution.
- Python: `python_config.rs` pins 3.12 and six exact package versions; local `.venv` 3.14.7 with all direct pins mismatched.
- Playwright: source pins 1.47.0 → Chromium r1134; no vendor-published digest available in prior evidence.
- WebView2: Tauri requires a runtime on Windows; offline mode unresolved (D-07).

## 4. Integrity, signature and license evidence

- No production artifact hashes could be recorded because no qualified artifact exists in project scope.
- Prior acquisition evidence (outside repo, from earlier audit) records official vendor checksum matches for PHP/MariaDB/Python archives and Chromium local hash without vendor digest; those artifacts are not in this workspace and were not re-used.
- Signatures: POC PHP and MariaDB 10.11.20 shim unsigned; POC Python signed but wrong version; first-party EXEs unsigned. No production signature verification performed.
- License texts exist in POC trees (PHP License 3.01, MariaDB GPLv2+THIRDPARTY, PSF, Playwright Apache-2.0), but notice assembly and redistribution approval are blocked by D-09. Required notices are documented in `installer/docs/LICENSE-NOTICES-REQUIRED.md`.

## 5. Production payload manifest

Created `installer/manifests/production-payload-qualification.json` with schema v1, five components and fields: component, version, architecture, vendor, official source, license identifier, redistribution status, owner decision, dependencies, filename, relative path, size, SHA-256, signature status and qualification state. All five components are `BLOCKED` with `BLOCKED (D-09)` redistribution.

## 6. Packaging integration changes (minimal)

| File | Change |
|---|---|
| `installer/src/packaging/qualification.py` (new) | Component descriptors, `build_manifest()`, `load_manifest()`, `version_compatible()` exact pin check, `production_gate()` fail-closed gate |
| `installer/src/packaging/qualify_payloads.py` (new) | CLI to generate the qualification manifest; exits 3 when gate blocked |
| `installer/src/packaging/build_payload.py` | Added optional `--production-manifest`; production packaging exits 3 **before staging creation** if gate fails. Default development flow unchanged. |
| `installer/src/tests/test_qualification.py` (new) | 7 tests covering component presence, no false qualification, blocked decisions, official sources, fail-closed gate, fully-qualified synthetic gate pass, exact version pinning |
| `installer/docs/LICENSE-NOTICES-REQUIRED.md`, `PRODUCTION-PAYLOAD-ACQUISITION.md`, `PRODUCTION-RELEASE-METADATA.md`, `installer/payloads/README.md` (new) | Exact license decisions, official acquisition requests, release metadata and payload directory policy |

No accepted lifecycle wrapper or installer source was changed. The accepted `Start-Process -Wait -PassThru` behavior remains intact.

## 7. Production build and staging

- `build_payload.py --production-manifest installer/manifests/production-payload-qualification.json` → `production_gate: BLOCKED`, exit code 3; **no staging directory created**.
- Production installer EXE: **not built**. `installer/release/` contains no EXE.
- Development harness from Priority 4.3 remains preserved at `C:\Users\Admin\AppData\Local\Temp\applymate-p43-final3-50a003e3bd88495786a4b78c0f2b47c2\ApplyMate-0.1.0-DEV-HARNESS-Setup.exe` (11,935,025 bytes, SHA-256 `720ae174…c2df068`) and is explicitly **not** a production release.
- Build log: none for production (compilation not attempted).

## 8. Acceptance and tests

- `python -m unittest discover -s installer/src/tests -v`: **19 tests, 0 failures, PASS** (12 accepted + 7 new).
- `python -m py_compile`: PASS for new modules.
- Production staging gate: PASS (correctly refused).
- Unauthorized/missing payload rejection: covered by new tests and gate run.
- License status enforcement: gate rejects `BLOCKED (D-09)` redistribution.
- Runtime version compatibility: exact pin tests PASS.
- Fresh install / upgrade / repair / uninstall: **not repeated** — already accepted and unaffected by these changes.
- Production installation acceptance: **NOT TESTED** — no production installer exists.

## 9. Remaining owner decisions (single consolidated list)

1. **D-03** — authorize acquisition of PHP 8.4.28 x64 TS VS17 from `https://windows.php.net/download/`.
2. **D-04** — authorize acquisition of MariaDB 10.11.20 Windows x64 from `https://mariadb.com/downloads/`.
3. **D-05** — authorize acquisition of Python 3.12.10 embeddable x64 from `https://www.python.org/downloads/windows/`.
4. **D-06** — resolve Chromium r1134 block (currently prohibited; vendor digest also required).
5. **D-07** — resolve WebView2 offline/fixed runtime block.
6. **D-09** — approve redistribution licenses/notices for all third-party runtimes, including MariaDB GPLv2 obligations.
7. **D-11** — provide certificate custody and authorize signing; no certificate was accessed or created.
8. Approve production publication separately (no upload performed).

Each acquisition requires official source only, expected size as documented in `PRODUCTION-PAYLOAD-ACQUISITION.md`, SHA-256/signature verification and license review before entering `installer/payloads/`.

## 10. Safety and Git

No download, install, XAMPP change, port 3306/8000 access, protected runtime access, `.env` change, registry/environment change, signing, publication, cleanup, Git staging/commit/push or destructive operation occurred. No existing artifact or report was overwritten. Git HEAD unchanged; 249 dirty entries; **0 staged**. Disk ~33.63 GB free.

**Final verdict:** `BLOCKED — OWNER APPROVAL OR REQUIRED ARTIFACTS MISSING`. A production installer cannot be built or accepted until the decisions above are made and qualified artifacts are acquired under those approvals.
