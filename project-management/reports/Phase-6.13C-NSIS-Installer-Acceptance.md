# Phase 6.13C — NSIS Installer Acceptance

## Objective

Create and validate the approved NSIS Windows Installer.

## Scope

- NSIS 3.13.
- Installer project: `installer/ApplyMate.nsi`.
- Payload source: `Payload-Build\Run-20261126-Payload-03\staging`.
- Disposable installation and first-run provisioning.

## Installer details

- Compiler: NSIS 3.13.
- Installer file: `installer\ApplyMate-0.1.0-Setup.exe`.
- Generated path: `C:\xampp\htdocs\Laravel\ApplyMate\installer\ApplyMate-0.1.0-Setup.exe`.
- Installer size: 206,111,016 bytes.
- Build result: PASS.

## Installation test

- User-level test installer compiled and installed successfully into a disposable directory.
- Installed file count: 9,286.
- First-run preflight: PASS.
- First-run execution: completed, MariaDB initialized, datadir verified.
- Uninstall: completed and removed the installation directory.

## Limitations

- The production installer uses `RequestExecutionLevel admin`; elevation was not available for a direct admin install in this environment.
- A user-level test variant was used for install/uninstall acceptance.
- No upgrade or rollback test was performed.
- WebView2 exact minimum remains owner-gated.

## Final verdict

PASS WITH ACCEPTED LIMITATIONS
