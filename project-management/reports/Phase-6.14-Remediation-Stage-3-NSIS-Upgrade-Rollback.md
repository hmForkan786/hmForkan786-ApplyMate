# Phase 6.14 Remediation — Stage 3: NSIS Upgrade and Rollback

Date: 2026-11-27
Root install: `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-NSIS-20261127-01\install`
User data: `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-NSIS-20261127-01\userdata\ApplyMate`
Scope: disposable user-level installer only. `C:\Program Files\ApplyMate` and the live user profile were not touched.

## Implementation change

`installer/ApplyMate-UserTest.nsi` was parameterised at compile time:

- `APPVERSION` (default `0.1.0`)
- `OUTFILE` (default `ApplyMate-${APPVERSION}-Setup-UserTest.exe`)
- `INSTALLDIR` (default `$LOCALAPPDATA\ApplyMate-Acceptance\Phase613Install-UserTest`)
- `PAYLOADDIR` (default unchanged production payload staging directory)

Defaults preserve the original behaviour; the acceptance run only overrides them via
`/D` so the script remains reusable without editing. The installer writes a
`version.txt` marker so an upgrade or failed upgrade can be identified without
reading user data.

## Disposable artifacts

| Artifact | SHA-256 | Size |
| --- | --- | --- |
| `ApplyMate-0.1.0-Setup.exe` | `52fd423208ed4c741071314a6ed92a2a6db58b6f386e8e334e5c6dd054154d5c` | 196.6 MB |
| `ApplyMate-0.1.1-Setup.exe` | `4e5d267c5b065e1e016fa37813de8457392cdc33e557adc398b4264edd51833f` | 196.6 MB |
| `ApplyMate-AbortUpgrade.exe` | `5bd057b00627271f0cbf282c46dff165e47b1141a5486606c46ad8c1c605412c` | fixture |

The abort fixture is a compiled NSIS installer that sets exit level 7 and aborts,
representing a failed upgrade attempt.

## Executed scenario — 65/65 checks PASS

Evidence: `evidence\nsis-upgrade-rollback.json`

1. **Baseline install 0.1.0**: exit 0; `version.txt` = `0.1.0`; 9,289 files installed;
   `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `payload-manifest.json`,
   `app\backend\artisan`, `runtime\mariadb\bin\mariadbd.exe` present; payload hashes
   match staging; desktop process starts from the installation directory; 4 synthetic
   user-data files unchanged.
2. **Upgrade 0.1.1**: exit 0; `version.txt` = `0.1.1`; core files present; desktop
   process starts; 4 user-data files unchanged.
3. **Failed upgrade**: fixture exits non-zero (7); installed version stays `0.1.1`;
   user-data files unchanged.
4. **Installer rollback to 0.1.0**: exit 0; `version.txt` = `0.1.0`; core files
   present; desktop process starts; user-data files unchanged.
5. **Uninstall**: exit 0; `ApplyMate.exe` removed; install directory removed; 4
   user-data files still present; synthetic backup archive still accessible;
   acceptance installers preserved.

Synthetic user data covered: `settings.json`, `storage\app\private\resumes\synthetic-cv.pdf`,
`applymate.sqlite`, `backups\synthetic-backup.zip` — preserved across every step.

## Accepted limitations

- User-level (`RequestExecutionLevel user`) test variant only. The admin/elevated
  variant was not executed because elevation approval is unavailable; its behaviour
  remains unverified.
- The failed-upgrade fixture aborts before writing files. It proves that a
  non-zero installer exit leaves the installed version and user data intact, but it
  does not simulate a crash during mid-copy file replacement.
- Installers are unsigned test builds; no production code-signing identity is claimed.
- The test install directory is disposable and separate from the real production
  install paths.

## Verdict

**PASS** for Stage 3 within the stated user-level, disposable-install scope.
Admin/elevated install acceptance remains **NOT TESTED / BLOCKED** by access.
