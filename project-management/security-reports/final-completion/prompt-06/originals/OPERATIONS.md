# ApplyMate NSIS Installer — Operations

## Installation model

- Default: per-user install at `%LOCALAPPDATA%\Programs\ApplyMate`, no elevation (`RequestExecutionLevel user`).
- No Windows service, scheduled task, autorun entry or silent auto-start is created.
- Runtime data lives in `%APPDATA%\ApplyMate` and is never placed in the install tree.
- User data is preserved on uninstall.

## Fresh install

1. Installer validates the generated payload file list and the payload manifest.
2. Explicit file directives install application binaries, backend, SPA assets, worker and qualified runtime payloads.
3. Shortcuts are created in the Start Menu.
4. **D-12:** runtime start is explicit. First launch of `ApplyMate.exe` invokes the existing Tauri → Runtime Manager `first-run-complete --execute` flow (preflight by default in the helper).
5. The Runtime Manager provisions directories, DPAPI secrets, MariaDB data and migrations, then starts managed services on explicit Start.

If a payload is missing or blocked, staging fails closed and no installer is built.

## Upgrade

- Detect existing installation identity (`install.id`) and application version.
- Back up the application-owned database and user configuration before schema-changing operations.
- Replace only application binaries from a verified manifest.
- Preserve `%APPDATA%\ApplyMate` byte-for-byte (install ID, secrets, DB, documents, backups, logs).
- Apply migrations only through the existing supported Runtime Manager / `artisan migrate --force` workflow; no implicit migration from the installer.
- Roll back application files from the pre-upgrade snapshot if verification fails.

## Repair

- Reinstall only the damaged application component from verified payloads.
- Never reset the database or replace user data as a shortcut.
- Restore missing shortcuts.
- Produce a clear repair report; ambiguous process ownership stops the operation.

## Uninstall

Default removes:

- installed application binaries and install tree,
- Start Menu shortcuts,
- uninstaller itself.

Preserved by default: user database, configuration, generated CVs/cover letters, application history, documents, backups and diagnostic logs under `%APPDATA%\ApplyMate`. No silent recursive deletion of user directories is implemented. Any future data-removal option must require explicit confirmation with an exact path scope.

## Runtime Manager integration

Reused, not replaced:

- `ApplyMate.RuntimeManager.exe serve` — protected named-pipe listener.
- `first-run-complete --install-root … --user-data-root … --state-dir … --execute` — provisioning and migrations.
- `provision`, `rotate-app-key`, `recover-app-key-rotation`, `shutdown-mariadb`, `verify-db-grants` — existing maintenance commands.
- Managed roles: MariaDB, Laravel, Python worker, queue worker, scheduler.

The installer never terminates processes by name or port. Process ownership is validated by the existing helper (PID, executable path, start time, command-line hash, install identity, generation); ambiguous ownership stops the operation.

## Blocked capabilities

- Chromium (D-06): not downloaded or bundled. Browser automation must fail closed with a clear requirement message while other features remain available.
- WebView2 (D-07): no offline installer bundled. Only safe detection/messaging is permitted; fresh-machine readiness is not claimed.
- Redistribution notices (D-09): not approved; no `legal/` payload shipped.
- Signing (D-11): unsigned development artifacts only; production signing readiness is not claimed.

## Logging and errors

Installer writes install/uninstall progress to the NSIS details window (`ShowInstDetails show`). A separate installer log file is not implemented in this phase. Hash verification failures are explicit and abort installation. No secrets are logged.
