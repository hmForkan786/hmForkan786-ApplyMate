# Prompt 10/20 — Runtime Artifact Authenticity, Dependency Validation & License Package

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Read-only validation of the local production runtime candidates, centralized license notice
evidence, artifact-authenticity diagnostics and isolated compatibility tests. No candidate archive or
installed runtime was modified, copied, moved, initialized or redistributed. No owner decision was
granted and no component became production-qualified.

---

## A. Candidate artifact inventory

All paths are under `C:\ApplyMate-Integration-Test`.

| Component | Archive | Bytes | SHA-256 (recomputed) | Entries | Embedded notices |
|---|---|---:|---|---:|---|
| PHP | `packages/php-8.4.28-Win32-vs17-x64.zip` | 35,555,433 | `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999` | 86 | `license.txt`, `php.exe` |
| MariaDB | `packages/mariadb-10.11.20-winx64.zip` | 94,138,206 | `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3` | 714 | `COPYING`, `THIRDPARTY`, `bin/mysqld.exe` |
| Python | `packages/python-3.12.10-embeddable-amd64.zip` | 11,128,720 | `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da` | 36 | `LICENSE.txt`, `python.exe`, `python312.dll` |
| Chromium | `browser-cache/chromium-win64-r1134.zip` | 146,942,616 | `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519` | 88 | `chrome-win/CREDITS.html`, `chrome-win/chrome.exe` |

Extracted executables inspected read-only:

| Path | Bytes | File/Product version | Authenticode |
|---|---:|---|---|
| `install/runtime/php/php.exe` | 183,296 | 8.4.28 / 8.4.28 | `NotSigned` |
| `install/runtime/mariadb/bin/mysqld.exe` | **13,312** | 10.11.20.0 / 10.11.20.0 | `NotSigned` |
| `install/runtime/python/python.exe` | 104,952 | 3.12.10 / 3.12.10 | `Valid` — `CN=Python Software Foundation, O=Python Software Foundation, L=Beaverton, S=Oregon, C=US`, timestamp `2025-11-20T00:48:49+06:00` |
| `R16-Isolated/install/runtime/chromium/chrome.exe` | 2,583,040 | 129.0.6668.29 | `NotSigned` |

No detached signature files (`.asc`, `.sig`, `.pem`, `.cer`, SHA-256 sidecar) were found alongside
the archives. `ACQUISITION-MANIFEST.md` records official URLs and locally computed checksums.

---

## B. Actual hash comparison

All four artifact hashes recomputed in this prompt match `ACQUISITION-MANIFEST.md` and the values
recorded in `installer/docs/PRODUCTION-PAYLOAD-ACQUISITION.md`. The production qualification JSON
still has `sha256: null` for all five components because no owner-approved artifact has been
qualified. A matching hash is classified `HASH_VERIFIED` only; publisher authenticity remains
`PUBLISHER_NOT_VERIFIED` for PHP, MariaDB and Chromium, and the Python **archive** has no detached
vendor signature even though its extracted `python.exe` has a valid PSF Authenticode signature.

---

## C. PHP compatibility results

- `php.exe -n -v` → **PHP 8.4.28 (cli), ZTS Visual C++ 2022 x64**, built 2026-11-18.
- `deplister.exe php.exe` → all dependencies OK (`php8ts.dll`, `WS2_32.dll`, `VCRUNTIME140.dll`,
  UCRT API sets). Requires VC++ 2015-2022 x64 redistributable.
- Shared extension DLLs present: `fileinfo`, `mbstring`, `openssl`, `pdo_mysql`; built-in extensions
  (`ctype`, `dom`, `hash`, `iconv`, `json`, `libxml`, `pcre`, `session`, `tokenizer`, `xml`, `zlib`,
  filter) require no DLL. A disposable `php.ini` enabling the required list under
  `backend/config`-style settings produced a clean `php -m` with **no missing required extensions**
  (exit 0). The shell included in the archive (`license.txt`) is 3,272 bytes.
- Laravel 12 (`composer.json`: `laravel/framework ^12.0`, PHP `^8.2`) is compatible with 8.4.28.
- `php.exe` is `NotSigned`; no GPG/signature evidence was verified. D-03 acquisition and D-09
  redistribution remain blocked.

Conclusion: technically compatible CLI runtime; **not production-qualified**.

---

## D. MariaDB compatibility results

- Archive and extracted `mysqld.exe` report `Ver 10.11.20-MariaDB for Win64 on AMD64`, but the file
  is only **13,312 bytes**; other extracted utilities (`aria_chk.exe` 5.2 MB, `mariabackup.exe`
  18.4 MB, `mariadb-install-db.exe` 4.3 MB) are full-size. A 13 KB `mysqld.exe` is consistent with
  the earlier audit's "shim" finding, not a production server binary.
- `--version` succeeds; no server initialization, database start or graceful shutdown was attempted
  against the owner's instance. No disposable datadir was initialized in this prompt because the
  candidate itself is not a credible server payload.
- Required configuration from `runtime-manager/src/mariadb_config.rs` / `my.ini`: loopback bind,
  allocated non-3306 port, user-data datadir, UTF-8 charset/collation, InnoDB. Data separation is
  already implemented in the application architecture.
- `COPYING` (17,987 bytes) and `THIRDPARTY` (86,785 bytes) are present. GPLv2 corresponding-source
  obligations remain an **open legal review**.
- `NotSigned`; no vendor signature check performed. D-04/D-09 blocked.

Conclusion: **BLOCKED** — archive hash/version match, but the server executable is not a verified
production binary.

---

## E. Python compatibility results

- `python.exe -V` → **Python 3.12.10**, 64-bit (`struct.calcsize('P')*8 = 64`).
- Embedded runtime contents include `python312.dll` (6,945,272 bytes), `python312.zip`, native
  extension modules (`_ssl.pyd`, `_hashlib.pyd`, `_sqlite3.pyd`, `_ctypes.pyd`, etc.) and
  `LICENSE.txt`. Importing `_ssl`, `_hashlib` and `sqlite3` succeeded.
- `pip` is **absent** (expected for embeddable distribution). The wheelhouse in
  `C:\ApplyMate-Integration-Test\packages` contains the six pinned `worker/requirements.txt`
  packages plus cp312/win_amd64 native wheels; those were downloaded but not installed.
- Development venv (3.14.7 with drifted pins) was **not** used as a substitute.
- Extracted `python.exe` has a valid PSF Authenticode signature with timestamp; the ZIP archive has
  no detached signature. D-05/D-09 blocked.

Conclusion: runtime files and version are compatible; dependency installation and publisher
verification remain unresolved; **not production-qualified**.

---

## F. Chromium revision and execution results

- Archive revision `r1134`, browser `chrome.exe` file version **129.0.6668.29** — matches
  `playwright==1.47.0` pin in `worker/requirements.txt` and `browsers.json` evidence in the
  acquisition manifest.
- Required resources present in archive (88 entries); `CREDITS.html` is the embedded third-party
  notice file.
- Isolated headless launch: `chrome.exe --headless --no-sandbox --disable-gpu
  --disable-background-networking --user-data-dir=<TEMP profile> --dump-dom about:blank` returned
  `<html><head></head><body></body></html>` and exit 0. Non-fatal registry errors about Chrome
  extension policy were observed. No network dependency was required.
- `chrome.exe` is `NotSigned`; no official digest/signature is published for the browser archive per
  the acquisition manifest. D-06 prohibits bundling; D-09 notices unapproved.

Conclusion: technically launches offline, but **BLOCKED** by owner decisions and missing publisher
trust chain.

---

## G. WebView2 deployment assessment

Observed Evergreen runtime: registry
`HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`
`pv = 158.0.4370.61`; installed `msedgewebview2.exe` reports the same version. No HKCU key.

| Model | Offline | First-run | Version | Security updates | Licensing / permission | Upgrade / uninstall |
|---|---|---|---|---|---|---|
| A. Require existing Evergreen runtime | No installer bundled | Detect via registry; if missing, direct user to Microsoft or approved bootstrapper | Windows 11 usually preinstalled; some Windows 10 devices missing | Automatic by Microsoft | No offline redistribution; D-07 stays respected | OS-managed; app doesn't uninstall it |
| B. Distribute approved offline/fixed runtime | Yes (standalone/fixed) | Silent install possible but needs user permission model | Pinned version must be chosen | App must update fixed runtime manually | D-07 currently prohibits; notice bundle required | App-owned payload must be serviced/removed deliberately |

Model A is the only architecture consistent with current owner decisions; it must be documented as a
prerequisite, not silently switched. An offline model requires D-07 reversal plus an approved exact
version and notice bundle.

---

## H. Publisher authenticity matrix

| Artifact | HASH_VERIFIED | SIGNATURE_PRESENT | SIGNATURE_VERIFIED | PUBLISHER_VERIFIED | VERSION_VERIFIED | LICENSE_REVIEWED | REDISTRIBUTION_APPROVED |
|---|---|---|---|---|---|---|---|
| PHP 8.4.28 archive | Yes | No | No | No | Yes | Evidence present, approval pending | **No (D-09)** |
| MariaDB 10.11.20 archive | Yes | No | No | No | Yes | Evidence present, GPL source question open | **No (D-09)** |
| Python 3.12.10 embeddable archive | Yes | No (archive); exe is Authenticode-signed | No for archive; exe signature Valid | PSF for exe only | Yes | Evidence present | **No (D-09)** |
| Chromium r1134 archive | Yes | No | No | No | Yes | CREDITS present | **No (D-06/D-09)** |
| WebView2 Evergreen | No bundle | N/A (system install) | N/A | Microsoft (system) | 158.0.4370.61 observed, no selected pin | Guidance reviewed | **No (D-07/D-09)** |

No publisher identity was inferred from a checksum.

---

## I. License and redistribution matrix

| Component | License | Notice evidence | Attribution | Source obligations | Approval |
|---|---|---|---|---|---|
| PHP | PHP License 3.01 | `legal/runtime/php-LICENSE.txt` | Copyright, conditions, disclaimer, acknowledgement | Binary notice obligations documented | D-03/D-09 BLOCKED |
| MariaDB | GPLv2 + THIRDPARTY | `legal/runtime/mariadb-COPYING`, `...-THIRDPARTY` | Include both files | **OPEN**: corresponding-source review | D-04/D-09 BLOCKED |
| Python | PSF License | `legal/runtime/python-LICENSE.txt` | Include PSF license | Notice sufficient | D-05/D-09 BLOCKED |
| Chromium | BSD-style + third parties | `legal/runtime/chromium-CREDITS.html` | Retain CREDITS | Third-party notice review | D-06/D-09 BLOCKED |
| WebView2 | Microsoft WebView2 Runtime license | Official distribution guidance only | Evergreen prerequisite or approved offline installer | N/A | D-07/D-09 BLOCKED |

---

## J. Legal notice package inventory

Centralized evidence created without copying binaries:

| File | Source | Bytes | SHA-256 |
|---|---|---:|---|
| `legal/runtime/php-LICENSE.txt` | PHP archive `license.txt` | 3,272 | `098bdc5b9808fc16bef4b7154e876ac08ca249549727cde3b3f3f3b431e27cca` |
| `legal/runtime/mariadb-COPYING` | MariaDB archive `COPYING` | 17,987 | `240a15a1d0f34d3abca462cdb7e5fb89470967563f16b0e71169e51c1e74cf2b` |
| `legal/runtime/mariadb-THIRDPARTY` | MariaDB archive `THIRDPARTY` | 86,785 | `e1099b3b42df5cb2e43118a77be01efc3ad2f46ab7a5579b286c1883e6e0d9e1` |
| `legal/runtime/python-LICENSE.txt` | Python archive `LICENSE.txt` | 36,874 | `e502c6b880ff58d614901495a9009c136539cd0b1e2a2abb8fc00b934c203419` |
| `legal/runtime/chromium-CREDITS.html` | Chromium archive `chrome-win/CREDITS.html` | 9,738,330 | `fef3dbe98086703cd9e29af8ed48e5398d6f542571357e0a37cdc0f5cb43aa84` |
| `installer/manifests/license-notice-manifest.json` | new | 4,772 | `9aa26c329593425caaa67ffa17a7d1ed0076e66d869c4cb1e4655dd9ae21f222` |

`installer/docs/LICENSE-NOTICES-REQUIRED.md` now points to this evidence package and states that
presence of notice text is not approval.

---

## K. Actual test results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**143 tests, 1 skipped, exit 0 — PASS.** New `test_runtime_artifacts.py` (14 tests) covered:
correct PHP version/arch (PASS), x86 mismatch (PASS), missing PHP extension (PASS), MariaDB version
mismatch (PASS), Python runtime files/version (PASS), worker pin compatibility (PASS), Chromium
revision mismatch (PASS), missing browser resources (PASS), WebView2 detection/missing (PASS),
invalid hash and missing publisher signature (PASS), missing notice/approval (PASS), notice manifest
completeness (PASS), production gate refusal (PASS), development/test/production separation (PASS).
All Prompt 02–09 regression tests remain green. Symbolic-link test skipped (OS privilege).

Runtime probes executed: PHP CLI + extension config (exit 0), Python embeddable version/native
imports (exit 0), Chromium isolated headless DOM dump (exit 0), MariaDB `--version` (no server
start), WebView2 registry detection.

---

## L. Qualification gate result

Actual local evidence report classified four archive candidates as `HASH_VERIFIED`,
`VERSION_VERIFIED`, `SIGNATURE_NOT_VERIFIED`, `PUBLISHER_NOT_VERIFIED`, `LICENSE_EVIDENCE_PRESENT`,
`REDISTRIBUTION_NOT_APPROVED`, `qualification: BLOCKED`. WebView2 has no bundle candidate.

`qualify_payloads.py --check ... --evidence <report>` → **exit 3**, `eligible=false`, **36 errors**
(20 baseline + 16 artifact blockers). No component was qualified. No production installer was
created or labelled.

---

## M. Exact unresolved owner decisions

1. D-03/D-04/D-05 acquisition authorization for PHP/MariaDB/Python archives.
2. D-06 Chromium acquisition/bundling prohibition.
3. D-07 WebView2 offline/fixed bundle prohibition; explicit choice of Model A or B.
4. D-09 redistribution approval and approval of the exact notice bundle.
5. MariaDB GPLv2 corresponding-source legal review.
6. D-11 production signing approval.
7. Vendor signature/GPG/Sigstore verification for PHP, MariaDB, Python archives and Chromium.
8. Replace the 13 KB MariaDB `mysqld.exe` shim with a verified full server binary before any
   packaging.

---

## N. Changed files and SHA-256

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/artifact_evidence.py` (new) | 6,593 | `1563a34e6ebe3acc28d9c48d6a85abe3fcd37da5cb431dce995b5bfd05ebbfa4` |
| `installer/src/packaging/qualify_payloads.py` | 2,315 | `c87f2636fee03c2007e580c6f009723ed8892a62d7078de9ca91889e50ab2bf9` |
| `installer/src/tests/test_runtime_artifacts.py` (new) | 7,785 | `b6c3d57f2c1402b8a75862ebf867be64f52d1f890b82b0a6640454a7baa04148` |
| `installer/manifests/license-notice-manifest.json` (new) | 4,772 | `9aa26c329593425caaa67ffa17a7d1ed0076e66d869c4cb1e4655dd9ae21f222` |
| `installer/docs/LICENSE-NOTICES-REQUIRED.md` | 2,239 | `95571a468afca2de47ee5ab99681cf8bf93fc3464e8ccdd52dc7c4ae8166ec1d` |

Plus the five `legal/runtime/*` notice files in section J. No runtime candidate archive or
installed runtime was changed.

---

## O. Updated execution ledger

| Prompt | Status | Evidence |
|---|---|---|
| 01–09 | Complete | respective reports |
| 10 Runtime artifacts & licenses | Complete — 143 tests PASS / 1 skip; gate exit 3 with 36 errors | this report |
| 11–20 | Not started | reserved |

**Git status:** branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`,
315 porcelain entries, 0 staged, 0 stashes. No reset, clean, staging, commit, download, install,
binary copy, database initialization or uninstall was performed.
