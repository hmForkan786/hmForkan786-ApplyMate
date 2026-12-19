# Prompt 08/20 — Production Runtime Dependency Qualification & License Readiness

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Read-only local runtime discovery, official-source and license verification, strengthened
qualification diagnostics, and tests. **No runtime binary was downloaded, installed, copied,
redistributed, or qualified.** All five components remain BLOCKED; the production gate stays
fail-closed. No installer artifact was created or labelled production.

---

## A. Exact dependency requirements

| Component | Pin from qualification manifest | Architecture / variant | Dependencies | License |
|---|---|---|---|---|
| PHP | 8.4.28 | x64, Thread Safe, VS17 | VC++ 2017+ redistributable; 16 extensions incl. `pdo_mysql` | PHP License 3.01 |
| MariaDB | 10.11.20 | x64 Windows ZIP | isolated datadir; app-owned `my.ini` | GPLv2 + THIRDPARTY |
| Python | 3.12.10 | x64 embeddable | six exact pins (`worker/requirements.txt`), Playwright 1.47.0 | PSF License |
| Chromium | r1134 / 129.0.6668.29 | x64 Playwright browser bundle | Playwright 1.47.0 | BSD-style + third-party notices |
| WebView2 | *not selected* | x64 offline/fixed runtime | Evergreen detection on target PC | Microsoft WebView2 Runtime license |

Supporting evidence:
- `worker/requirements.txt` pins `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`,
  `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1`.
- `runtime-manager/Cargo.toml` requires Rust 1.90+ and `windows-sys 0.61.2`;
  `src-tauri/tauri.conf.json:6-8` uses the built SPA and WebView2 via Tauri 2.
- `installer/docs/LICENSE-NOTICES-REQUIRED.md:5-12` lists per-component obligations and states
  D-09 redistribution is **not granted**.

---

## B. Local runtime discovery results (read-only)

### PHP (development)
- `C:\xampp\php\php.exe` → **8.4.24** (CLI, built 2026-07-29, **ZTS VS17 x64**), API `20240924,TS,VS17`,
  Thread Safety enabled.
- Extensions present include `pdo_mysql, mbstring, dom, openssl, fileinfo, curl, zip, gd, xml,
  tokenizer, session, iconv, libxml, hash, json`.
- **Not** the pinned 8.4.28; XAMPP is a development dependency, not an approved production payload.

### MariaDB (development)
- `C:\xampp\mysql\bin\mysqld.exe` → `10.4.32-MariaDB for Win64 on AMD64`.
- **Not** the pinned 10.11.20; no production suitability.

### Python / worker
- System Python `C:\Python314\python.exe` → **3.14.7**; `py -0p` also lists a 3.12 POC interpreter.
- Worker venv `worker\.venv\Scripts\python.exe` → **3.14.7** with drifted packages
  (FastAPI 0.163.1, Uvicorn 0.54-era, Playwright 1.65.2, httpx 0.28.1, pydantic 2.14.3,
  python-dotenv 1.2.4). None satisfy the 3.12/pinned contract.

### Chromium / Playwright
- `%LOCALAPPDATA%\ms-playwright` contains `chromium-1134`, `chromium-1234`, `chromium-1255`,
  headless-shell variants and ffmpeg bundles.
- `chromium-1134` exists with `INSTALLATION_COMPLETE` marker and `chrome-win` tree — correct
  revision for Playwright 1.47.0, but it is a developer cache, not an approved bundle.

### WebView2
- Official detection path `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-…}`
  has `pv = 158.0.4370.61`, name `Microsoft Edge WebView2 Runtime`;
  `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.61\msedgewebview2.exe`
  reports the same version. No per-user HKCU key.
- This is an Evergreen system prerequisite observation; there is no selected offline/fixed pin and
  no bundled artifact.

### Official-archive candidates (local, not installed)
`C:\ApplyMate-Integration-Test\ACQUISITION-MANIFEST.md` records official URLs and locally computed
SHA-256 values. Recomputed in this prompt:

| Component | Archive | Bytes | SHA-256 (recomputed) |
|---|---|---:|---|
| PHP | `php-8.4.28-Win32-vs17-x64.zip` | 35,555,433 | `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999` |
| MariaDB | `mariadb-10.11.20-winx64.zip` | 94,138,206 | `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3` |
| Python | `python-3.12.10-embeddable-amd64.zip` | 11,128,720 | `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da` |
| Chromium | `chromium-win64-r1134.zip` | 146,942,616 | `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519` |

All four match the acquisition manifest. **Signature/GPG/Sigstore verification was not performed**;
the qualification report records `signature_status = NOT VERIFIED`. The acquisition manifest also
notes Python wheels were downloaded but not installed and no MariaDB datadir/account was provisioned.

---

## C. Official sources and version evidence

Verified official source pages (research, no downloads):
- PHP: `https://windows.php.net/download` — official Windows builds; VS17/VS16 require VC++
  2015-2022 redistributable; TS vs NTS distinction documented. The page currently lists newer
  releases, so the exact 8.4.28 digest could not be re-verified online in this prompt.
- PHP License 3.01 (`https://www.php.net/license/3_01.txt`) — permits binary redistribution with
  copyright notice, conditions and disclaimer in documentation, no endorsement, and mandatory
  acknowledgement. (Also notes version 4 supersedes it for new works; the pinned PHP 8.4 uses 3.01.)
- MariaDB: `https://mariadb.com/downloads/` — official Community Server distribution; the exact
  10.11.20 ZIP URL and checksum source are recorded in the local acquisition manifest.
- Python: `https://www.python.org/downloads/windows` — lists Python 3.12.10 and 64-bit embeddable
  package; acquisition manifest records the exact archive URL and `windows-3.12.10.json`.
- Playwright: `https://playwright.dev/docs/browsers` — documents open-source Chromium builds,
  pinned revisions and channels; Chromium revision comes from the pinned wheel's `browsers.json`.
- Playwright LICENSE (official repository, Apache-2.0) — redistribution requires license copy,
  modification notices, retained attribution, NOTICE where present.
- WebView2: `https://developer.microsoft.com/microsoft-edge/webview2` and
  `https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution` — Evergreen
  is included in Windows 11; detection via EdgeUpdate registry is documented; offline deployment
  uses the Evergreen Standalone Installer; Fixed Version requires packaging binaries and ACL
  changes. No offline installer was acquired.

Third-party mirrors were treated as untrusted; no URL, hash, signature or legal permission was
invented. Online verification confirmed official sources and license terms generically; exact
artifact authenticity remains unverified because no signature verifier was run.

---

## D. License and redistribution assessment

| Component | A Technical | B Version | C Authenticity | D Redistribution | E Notices | F Owner approval |
|---|---|---|---|---|---|---|
| PHP | Official archive present locally | 8.4.28 matches pin | SHA-256 matches manifest; no signature | License permits with conditions; **D-09 blocks** | `license.txt`/`LICENSE` not assembled | D-03 acquisition **not authorized** |
| MariaDB | Official archive present | 10.11.20 matches | Hash matches; no signature | GPLv2 + THIRDPARTY; corresponding-source question open; **D-09 blocks** | `COPYING`/`THIRDPARTY` not assembled | D-04 **not authorized** |
| Python | Official archive present | 3.12.10 matches | Hash matches; no signature | PSF license permits with notice; **D-09 blocks** | LICENSE not assembled | D-05 **not authorized** |
| Chromium | Revision 1134 cache/archive present | r1134 matches | Official CDN path + hash; **no vendor digest/signature** | BSD-style notices; **D-06 prohibits bundle** | NOTICE not assembled | D-06 **BLOCKED** |
| WebView2 | Evergreen 158.0.4370.61 installed | no selected pin | Registry observation only | Offline/fixed bundle **D-07 prohibited** | notices not assembled | D-07 **BLOCKED** |

An open-source license is not treated as owner approval for the exact package.

---

## E. D-03 through D-11 decision matrix

| Decision | Status | Source | Effect |
|---|---|---|---|
| D-03 PHP acquisition | CONDITIONAL / not authorized | `qualification.py:30` | no PHP payload qualified |
| D-04 MariaDB acquisition | CONDITIONAL / not authorized | `:45` | no MariaDB payload qualified |
| D-05 Python acquisition | CONDITIONAL / not authorized | `:60` | no Python payload qualified |
| D-06 Chromium acquisition/bundling | BLOCKED | `:75` | browser automation payload cannot ship |
| D-07 WebView2 offline bundle | BLOCKED | `:90` | no offline/fixed runtime may ship |
| D-08 (runtime-manager IPC lifecycle decision) | Local Start/Stop/Status approved; public model deferred | `stage-3c-5a-1-implementation-decisions.md:257` | unrelated to payload qualification; no change |
| D-09 redistribution / notices | BLOCKED in installer docs; note: decision numbers are overloaded in project docs | `LICENSE-NOTICES-REQUIRED.md:1-3`, `qualification.py:29,44,59,74,89` | all five components blocked |
| D-10 (runtime state schema decision) | schema v2, local | `stage-3c-5a-1-implementation-decisions.md:321` | unrelated to payload qualification |
| D-11 signing / public packaging | BLOCKED / conditional | `PRODUCTION-RELEASE-METADATA.md:13`, `stage-3c-5a-1…:352` | no signed production release possible |

The numbering is overloaded across documentation sets; this report records both meanings rather
than inventing a single new decision scheme.

---

## F. Implemented qualification improvements

In `installer/src/packaging/qualification.py`:
- `notice_readiness()` (with `REQUIRED_NOTICES`) reports which required license notice files exist
  without implying approval.
- `local_runtime_report()` performs read-only detection of the four local official archives and
  reports version, architecture, recomputed SHA-256, size, `NOT VERIFIED` signature and owner
  decisions; WebView2 is `absent` as a bundle candidate (Evergreen observation is documented separately).
- `assess_candidate()` checks version (including Chromium `rNNNN` revision), architecture,
  SHA-256 format, signature validity, D-09 approval, notices and QUALIFIED state for hypothetical
  fixtures; it never writes a manifest or artifact.
- `version_compatible()` now accepts the Chromium revision token while preserving the full pin.
- `gate_report()` remains the single machine-readable production decision; no state was changed.

`installer/docs/PRODUCTION-RELEASE-METADATA.md` was corrected to record local official archives,
recomputed hashes, the signature verification gap and the WebView2 Evergreen observation.

---

## G. Test execution results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**114 tests, 1 skipped, exit 0 — PASS.** New `RuntimeCandidateTests` (10 tests) cover missing PHP,
wrong PHP version/architecture/signature, modified SHA-256, missing notices, missing D-09/signing
approval, Chromium revision parsing, WebView2 pin semantics, a complete hypothetical qualified
fixture (gate eligible in-memory only), partial refusal, notice readiness and “local report never
eligible”. Prompt 02–07 tests remain green in the same suite. Symbolic-link test skipped (OS privilege).

---

## H. Production gate result

`python installer\src\packaging\qualify_payloads.py --check installer\manifests\production-payload-qualification.json`
→ **exit 3**, `eligible=false`, 5 required components, 20 blocker lines (state BLOCKED, D-09,
no hash, no valid signature for each). `local_runtime_report()` also reports `eligible=false`.
No production package was attempted; no incomplete installer was labelled production.

---

## I. Exact external owner decisions still required

1. **D-03** — authorize acquisition of the exact PHP 8.4.28 TS VS17 x64 archive and approve its
   assembled PHP License 3.01 notice bundle.
2. **D-04** — authorize MariaDB 10.11.20 x64 ZIP and resolve GPLv2 corresponding-source obligations;
   approve `COPYING`/`THIRDPARTY` notice bundle.
3. **D-05** — authorize Python 3.12.10 embeddable x64 and the six pinned wheels; approve PSF and
   per-package notices.
4. **D-06** — reverse or confirm the prohibition on acquiring/bundling Playwright Chromium r1134.
5. **D-07** — reverse or confirm the prohibition on bundling a WebView2 offline/fixed runtime, or
   approve an explicit Evergreen prerequisite policy with honest fresh-machine limitations.
6. **D-09** — approve redistribution for each third-party runtime and the exact notice bundle.
7. **D-11** — provide a signing certificate/authorization for production installers/updates.
8. Each accepted artifact requires vendor signature/GPG/Sigstore verification evidence before its
   `signature_status` may become `VALID`; checksums alone are insufficient.

---

## J. Files changed and SHA-256

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `installer/src/packaging/qualification.py` | 14,796 | 349 | `1f2e918b8f00d697cc1366917da1e3b7319abad841d17c9890b80910fb3b228e` |
| `installer/src/tests/test_qualification.py` | 8,101 | 176 | `a19cbcf5284ca2a73fc7ce0e869da3ed522b3263283af9392930b947a021d047` |
| `installer/docs/PRODUCTION-RELEASE-METADATA.md` | 1,818 | 24 | `b5c190ed16b79835b450bda736685793b9ac41c3c9ce93a2028ed87d8bed2d6e` |

Baseline hashes were recorded before edits; `prompt-08/README-originals.md` explains that copied
files were made after the first edit and are not byte-identical baselines. P02–P07 evidence hashes
are unchanged.

---

## K. Remaining blockers

- Five runtime payloads remain `BLOCKED`; no production installer can be built.
- No signature verification tool/evidence exists; all artifacts are `NOT VERIFIED`.
- D-09 notices and D-11 signing remain unapproved.
- WebView2 has no selected offline/fixed pin; Evergreen detection is not a bundle decision.
- Worker venv and system runtimes are development-only (wrong versions/pins).
- Exact PHP 8.4.28 online checksum page was not re-verified in this prompt; local archive hash
  matches the prior acquisition manifest only.

---

## L. Updated 20-prompt execution ledger

| Prompt | Status | Evidence |
|---|---|---|
| 01–07 | Complete | respective evidence reports |
| 08 Runtime qualification | Complete — 114 tests PASS / 1 skip; production gate exit 3; no binaries qualified | this report |
| 09–20 | Not started | reserved |

**Final Git status:** branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`,
315 porcelain entries (96 modified, 219 untracked), 0 staged, 0 stashes. No reset, clean, staging,
commit, download, install or redistribution was performed.
