# ApplyMate NSIS Installer — Build Instructions

## Layout

```
installer/
  src/
    ApplyMate-Installer.nsi       # clean NSIS source (explicit file list)
    hooks.nsh                     # pre/post install/uninstall hooks
    packaging/
      allowlist.py                # D-10 explicit allowlist + fail-closed validator
      payload_manifest.py         # SHA-256 manifest generator/verifier + NSIS include renderer
      build_payload.py            # staging builder (never modifies source)
      verify_payload.ps1          # install-time PowerShell verifier
    tests/test_packaging.py       # stdlib unittest suite
  docs/BUILD.md, OPERATIONS.md
```

Legacy files at `installer/ApplyMate.nsi`, `ApplyMate-UserTest.nsi`, `ApplyMate.iss` and the two historical setup EXEs are **preserved and not used** by this implementation.

## Staging build (read-only with respect to source)

```powershell
python installer\src\packaging\build_payload.py --source-root . --staging <NEW_ISOLATED_STAGING_DIR> --version 0.1.0
```

- `--staging` must be a new or empty directory. Existing files are never overwritten.
- The builder copies only allowlisted files from authoritative trees (`backend/`, `worker/`, build outputs, installer source) and any **already-qualified** payload directories.
- Missing payloads are reported as blocked; no fake payload is created.
- Outputs: staged tree, `payload-manifest.json`, `installer/payload_files.nsh` (explicit `File` directives), and a JSON build report. Exit code 2 means blockers remain.

## Installer compile (blocked in this environment)

```powershell
makensis /DPAYLOAD_DIR=<STAGING> /DOUTPUT=ApplyMate-0.1.0-Setup.exe installer\src\ApplyMate-Installer.nsi
```

`makensis` is **not installed** in the current environment. Do not install it without owner approval. No installer EXE was produced in this phase.

## Prerequisites / blockers

| Item | Status |
|---|---|
| Python 3 (stdlib) | available (dev host 3.14) |
| `python -m unittest discover -s installer/src/tests` | 10 tests PASS |
| `makensis` | MISSING — compile BLOCKED |
| `runtime/php`, `runtime/mariadb`, `runtime/python` | absent — D-03/D-04/D-05 artifacts not qualified |
| `runtime/chromium` | D-06 BLOCKED — never download/bundle |
| WebView2 offline installer | D-07 BLOCKED — detection only |
| License notices | D-09 BLOCKED — absent |
| Code signing | D-11 conditional — no certificate, no signing performed |

## Build order once payloads are authorized

1. `frontend`: `npm ci && npm run build` → `backend/public/build`.
2. `src-tauri`: release build → `applymate-shell.exe` → staged as `ApplyMate.exe`.
3. `runtime-manager`: release build → staged as `ApplyMate.RuntimeManager.exe`.
4. Acquire qualified PHP/MariaDB/Python payloads from official sources (separate approval).
5. Run `build_payload.py` into a fresh staging directory.
6. Verify manifest with `verify_payload.ps1 -InstallDir <STAGING>`.
7. Compile NSIS with `makensis` (requires tool availability).
8. Sign only with owner-provided certificate under D-11 conditions.

No step above was executed beyond tests and a synthetic blocked-staging check.
