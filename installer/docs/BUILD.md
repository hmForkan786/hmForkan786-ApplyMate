# ApplyMate Installer — Authoritative Build Pipeline

There is exactly one release pipeline:

```
installer/build_release.ps1
  -> qualifier.check (installer/src/packaging/qualify_payloads.py --check)
  -> installer/src/packaging/build_payload.py  (canonical staging builder)
  -> installer/src/packaging/verify_payload.ps1 (Windows PowerShell 5.1)
  -> installer/src/ApplyMate-Installer.nsi     (real NSIS entry point)
  -> artifact path / size / SHA-256 verification
```

No allowlist, manifest or qualification decision is duplicated in PowerShell.
`build_release.ps1` orchestrates the Python modules and records their machine-readable output.

## Layout

```
installer/
  build_release.ps1                 # the only build entry point
  src/
    ApplyMate-Installer.nsi         # explicit payload include, upgrade transaction
    hooks.nsh
    lifecycle/                      # uninstall, upgrade, migration, transaction helpers
    packaging/
      allowlist.py                  # explicit ACCEPT / EXCLUDED / UNEXPECTED audit
      build_payload.py              # canonical staging builder + report
      payload_manifest.py           # generator, verifier, aggregate hash, NSIS include
      qualification.py              # fail-closed production gate + machine-readable report
      qualify_payloads.py           # --check (gate) / --output (generate)
      verify_payload.ps1            # install-time PS 5.1 verifier
    tests/test_packaging.py, test_qualification.py, test_pipeline.py
  manifests/production-payload-qualification.json
  docs/BUILD.md, OPERATIONS.md
```

Legacy NSI/ISS files and the two historical setup EXEs are preserved and not used.

## Build modes

| Mode | Command | Artifact label | Qualification |
|---|---|---|---|
| production | `powershell -File installer\build_release.ps1 -Mode production -Version 0.1.0` | `ApplyMate-Setup-<version>-Windows-x64.exe` | must pass; blocks otherwise (exit 3) |
| test | `powershell -File installer\build_release.ps1 -Mode test -Version 0.1.0-test` | `ApplyMate-Setup-<version>-Windows-x64-test.exe` | blockers reported, never labelled production |

A test-only bypass (`--allow-blocked-runtime`) is rejected in production mode.

## Staging safety

- Every run gets a unique `project-management/builds/prompt-06-<timestamp>-<guid>/staging/payload`.
- A non-empty staging directory is refused; no previous staging tree is deleted.
- An existing output EXE is refused (exit 7); no previous installer is overwritten.
- Unexpected source files, duplicates, case collisions and reparse points produce explicit blockers.
- The generated `installer/payload_files.nsh` is itself hashed and inventoried, so the NSIS
  include count equals the manifest file count. No `File /r` or `*.*` is emitted.

## Qualification

Production packaging always evaluates `installer/manifests/production-payload-qualification.json`.
All five components (PHP, MariaDB, Python, Chromium, WebView2) are currently `BLOCKED` with no
artifact hash, no signature evidence and D-09 redistribution blocked. Production builds therefore
stop before creating a staging tree.

The manifest is an unsigned integrity inventory. It is **not** cryptographically authenticated;
do not describe it as signed.

## Verification / tests

```powershell
python -m unittest discover -s installer/src/tests -p "test_*.py" -v
```

Covers allowlist auditing, deterministic manifest + aggregate hash, SHA-256/size verification,
PS 5.1 runtime verification, upgrade transaction rollback, uninstaller safety and production
qualification. Backend and worker suites remain separate.

## Current blockers

- `makensis.exe` is discovered at `C:\Program Files (x86)\NSIS\makensis.exe` on this host but is
  not on PATH; on hosts without it the pipeline records `BLOCKED` at exit 6.
- Production runtime payloads remain blocked pending owner acquisition/licensing decisions.
- Code signing (D-11) is not configured; only unsigned artifacts are possible.
