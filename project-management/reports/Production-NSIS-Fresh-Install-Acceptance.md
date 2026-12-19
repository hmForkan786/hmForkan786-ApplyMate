# Production — Fresh NSIS Installer (Stage C)

## Scope

Verify the packaging payload and compile a fresh NSIS installer into a unique
acceptance directory without overwriting historical installers.

## Existing baseline

- `installer/ApplyMate-UserTest.nsi` is parameterised (`APPVERSION`, `OUTFILE`,
  `INSTALLDIR`, `PAYLOADDIR`) with original defaults preserved.
- Existing payload manifest: 8,973 files, aggregate SHA-256
  `373526ccbade10be008a1609ff9a2358b9a6816c77fdb3404b54a9472933d789`.

## Files inspected

- `installer/ApplyMate-UserTest.nsi`
- `src-tauri/tauri.conf.json` (`bundle.active=false` — Tauri bundler is not the
  release path; custom NSIS payload pipeline is used)
- `%LOCALAPPDATA%\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging\payload-manifest.json`

## Payload verification

| Required component | Present |
|---|---|
| `ApplyMate.exe` | yes |
| `ApplyMate.RuntimeManager.exe` | yes |
| `app/backend/artisan` | yes |
| `app/backend/vendor/autoload.php` | yes |
| `runtime/python/python.exe` | yes |
| `runtime/mariadb/bin/mariadbd.exe` | yes |
| `legal/NOTICE.md` | yes |

Manifest components: shell, runtime-manager, MariaDB 10.11.20 (official
checksum), PHP 8.4.28 (official checksum), Python 3.12.10 (Sigstore), Chromium
r1134 (pinned Playwright registry URL, no vendor-published digest), Laravel
12.72.0, SPA build, worker, legal notices, config templates.

## Source/payload hash mismatch investigation

- Current source shell SHA-256: `415EE79974B0ACA85F696EF7F853A5D49EA328FB4CC04C297B1ED72C21E04CD6`
- Packaged `ApplyMate.exe` SHA-256: `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1`
- Manifest declares the shell as "cargo release build from current source".
- No documented packaging transformation explains the difference.
- Conclusion: the payload is **stale relative to current source**. It cannot be
  treated as the qualified payload until a fresh source build is available.

## Installer compile

- Command: `makensis /DAPPVERSION=0.1.0 /DOUTFILE=<unique acceptance path>`
  `/DINSTALLDIR=<disposable install root>` `/DPAYLOADDIR=<qualified payload>`.
- Output: `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-20261127-01\stage-c\ApplyMate-0.1.0-Setup-ReleaseQual-01.exe`.
- Compile exit code: **0** (verified from build log).
- Installer size: 206,171,131 bytes; SHA-256
  `1030D35FA6ED02D3CE61CA2E396416414B84178170A3761E5EE6647D874ACBC8`.
- Historical installers were not overwritten.

## Fresh installation (newly compiled installer)

- Target: `<root>\install2` — verified absent before install.
- Command: `ApplyMate-0.1.0-Setup-ReleaseQual-01.exe /S /D=<root>\install2`
  → **exit 0**.
- `ApplyMate.exe` present; `version.txt` = `0.1.0`; manifest = 8,973 files,
  app version 0.1.0.
- Installed shell SHA-256 `4985946…` — identical to the staged payload, so the
  newly compiled installer installs the expected (but stale) payload.

## Acceptance verdict

**PASS WITH ACCEPTED LIMITATIONS** — fresh NSIS compilation and fresh
installation are proven. Payload currency remains blocked by the fresh source
build gate (source shell hash differs from packaged shell hash).

## Next stage

Stage D — fresh installation.

---

## Addendum 2026-11-29 — MSVCFresh-02 compilation against the fresh-build payload

### Artifacts preserved

| Artifact | State |
|---|---|
| `stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-01.exe` | 137,335,841 B — interrupted by a server restart on 2026-11-27; preserved untouched, never used |
| `stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` | completed 2026-11-29 15:31:40 |

### Compilation

`
makensis /DAPPVERSION=0.1.0 \
  /DOUTFILE=<root>\stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe \
  /DINSTALLDIR=<root>\install \
  /DPAYLOADDIR=<root>\payload\qualified \
  installer\ApplyMate-UserTest.nsi
exit 0
`

- Compiler: NSIS 3.13 (C:\Program Files (x86)\NSIS\makensis.exe).
- Log: `logs\makensis-msvc-02.log` — 8,248 strings, 10,276 instructions,
  install data 852,948,424 B, compressed 205,013,993 B, CRC (0x4335E3C7) 4/4 bytes,
  total 205,051,885 B (24.0 %).
- Installer size: **205,051,885 bytes**.
- Installer SHA-256: **`746C58997350CB48296B16B2D48A089B700C2FC87C97E4D6C29096E9807F1039`**.
- The 137 MB MSVCFresh-01 artifact failed installation with exit 2, confirming it is
  structurally incomplete; it was preserved and not reused.

### Packaged payload identity

| Item | Value |
|---|---|
| Payload directory | `payload\qualified` |
| Manifest file count | 8,973 |
| Manifest aggregate SHA-256 | `93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50` |
| Packaged shell SHA-256 | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` |
| Fresh source shell SHA-256 (Stage B) | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` |

The packaged shell is byte-identical to the fresh Stage B executable — the stale
payload defect recorded above is resolved in this payload.

### Independent payload verification

`evidence\verify_installed_payload.py` run against `payload\qualified`:

`
declared_file_count: 8973
verified_file_count: 8973
missing: []
mismatched: []
aggregate_matches: true
result: PASS
`

### Installation and installed-shell confirmation

`stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe /S /D=<root>\install-msvc`
→ exit 0 in 138.3 s; installed `ApplyMate.exe` SHA-256
`D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` (see
`Production-Windows-Desktop-Fresh-Installation-Acceptance.md`).

### Acceptance verdict (this addendum)

**PASS** — compilation exit 0, installer structurally complete (CRC written,
expected payload inventory), packaged shell matches the fresh source build, and
payload integrity is independently verified.
