# ApplyMate Priority 4 — Windows Installer Technology Comparison

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research; no builds, installs, package changes or protected resource access.
**Official documentation accessed:** 2026-12-05 — Tauri v2 Windows Installer guide (`https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/distribute/windows-installer.mdx`), Microsoft "Installation Context" and "Windows Installer Best Practices" (`learn.microsoft.com`).

---

## 1. Files inspected and source facts

- `src-tauri/tauri.conf.json` — `bundle.active:false`, `targets:["nsis"]`, no `resources`, `externalBin`, `updater`, `wix`, `perMachine`, no icon list; CSP `default-src 'self'`.
- `src-tauri/Cargo.toml` — Tauri 2.12 `features=[]`, no plugins, no updater.
- `installer/ApplyMate.nsi` — NSIS 3.13, `RequestExecutionLevel admin`, `InstallDir "$PROGRAMFILES64\ApplyMate"`, `File /r "${PAYLOADDIR}\*.*"`, `WriteUninstaller`, uninstall `RMDir /r "$INSTDIR"` preserving `%APPDATA%\ApplyMate`. `PAYLOADDIR` has no overridable guard.
- `installer/ApplyMate-UserTest.nsi` — user-level variant, overridable `PAYLOADDIR`/`INSTALLDIR`, developer-specific defaults.
- `installer/ApplyMate.iss` — Inno Setup draft, superseded; contains foreign text after `[Code]` and references absent `runtime\*` directories.
- Built artifacts: `ApplyMate-0.1.0-Setup.exe` 206,111,016 B; `ApplyMate-0.1.0-Setup-UserTest.exe` 206,148,058 B.
- `runtime-manager/src/install_layout.rs`, `first_run_complete.rs` — first-run provisioning is done by the helper, not the installer.

**Finding:** the project has an external NSIS pipeline, not a Tauri-produced installer. MSI/WiX is entirely absent.

---

## 2. Official capability facts (not source claims)

| Fact | Source |
|---|---|
| Tauri Windows targets are NSIS `-setup.exe` and MSI `.msi` via WiX Toolset v3 | Tauri v2 Windows Installer guide |
| MSI can only be built on Windows; NSIS cross-compilation is possible with caveats | same |
| MSI builds require the optional Windows VBSCRIPT feature | same |
| NSIS default installs **per user** into `%LOCALAPPDATA%` without admin; `installMode: perMachine` requires admin | same |
| NSIS supports PREINSTALL/POSTINSTALL/PREUNINSTALL/POSTUNINSTALL hooks and custom templates | same |
| WebView2 modes: `downloadBootstrapper` 0 MB (needs internet), `embedBootstrapper` ~1.8 MB, `offlineInstaller` ~127 MB, `fixedVersion` ~180 MB, `skip` 0 MB (app will not work if runtime absent) | same |
| MSI supports custom `.wxs`, fragments, localization and built-in downgrade message | same |
| Windows Installer per-user programs folder is `%LocalAppData%\Programs` (`FOLDERID_UserProgramFiles`); per-machine uses `Program Files`; ALLUSERS/MSIINSTALLPERUSER control context | Microsoft Learn "Installation Context" |
| Test both per-user and per-machine contexts; plan a servicing strategy before shipping | Microsoft Learn "Windows Installer Best Practices" |

**Limitations:** code-signing/SmartScreen behavior, Windows version support and WebView2 presence on target PCs were not tested.

---

## 3. Option comparison

| Criterion | Tauri NSIS bundle | External NSIS + custom bootstrapper (current pattern) | Tauri MSI/WiX | Hybrid (NSIS shell + managed helper, Tauri bundle later) |
|---|---|---|---|---|
| Current source support | Config declares NSIS but `bundle.active=false` → no output | **Implemented scripts + artifacts** | Missing; no `.wxs`/wix config | Requires new integration work |
| Offline install | Needs WebView2 mode choice | Same; runtime payload must be staged | Same; WebView2 mode choice | Same |
| Runtime bundling (PHP/MariaDB/Python/Chromium) | Needs `bundle.resources`/custom NSIS template | Already expects staged payload tree | Needs custom fragments/resources | Best: explicit payload manifest + hash gate |
| Upgrade support | Tauri defaults focus on app files only | Must be authored; current script overwrites install tree | Windows Installer native versioning/upgrade tables | Can be authored with manifest |
| Repair support | Not provided | Must be authored; current script has none | MSI repair via cached package | Must be authored |
| Uninstall safety | Default removes app files | Current script preserves `%APPDATA%` (good) | MSI can preserve user data if authored | Preserve user data explicitly |
| User permissions | Default per-user; `perMachine` optional | Current script admin per-machine; user variant exists | Per-user/per-machine via ALLUSERS | Choose per-user default recommended |
| Enterprise deployment | Limited | Limited unless admin variant hardened | Strong (GPO/Intune) | Depends on final packaging |
| Code signing | Supported by Tauri docs | Must sign final EXE separately | Strong (MSI signing) | Must sign |
| Maintainability | Low customization unless template/hooks | Familiar NSIS; currently brittle/hardcoded | Higher (XML/WiX learning) | Medium-high |
| Rollback | Limited | Must be authored | Windows Installer transaction support | Must be authored |
| Data preservation | Risk if defaults used | Explicit in current script; keep | Requires careful component authoring | Explicit design |
| Complexity | Low | Medium | High | High |

---

## 4. Recommendation based on actual constraints

**Recommended: keep NSIS, but as a properly engineered external installer with a deterministic staged payload and installer hooks — do not switch to MSI/WiX for MVP.**

Rationale:
1. The current source already depends on external staging (`installer/ApplyMate.nsi:16-18` requires `PAYLOADDIR`), and Tauri bundling is disabled. Moving to Tauri-NSIS or MSI would require re-plumbing the entire payload/runtime layout.
2. The Runtime Manager already defines the exact payload contract (`runtime-manager/src/install_layout.rs`) and first-run provisioning (`first_run_complete.rs`); the installer's job is narrowly file copy + handoff.
3. NSIS hooks (official Tauri/NSIS capability) can provide pre-install checks, post-install launch of first-run, pre-uninstall drain and post-uninstall cleanup without touching user data.
4. MSI/WiX is worth considering **later** only if enterprise/GPO deployment becomes a requirement; MSI cannot be cross-compiled, requires VBSCRIPT for Tauri builds, and has no current source in this repo.

A hybrid architecture is the eventual target: NSIS setup installs a signed shell and helper, helper owns runtime supervision; Tauri bundling can be enabled later once `bundle.resources`, icons, updater signing and per-machine policy are decided.

---

## 5. Installation directory evaluation (PROPOSED)

| Data class | Recommended location | Reason / source |
|---|---|---|
| Application binaries (`ApplyMate.exe`, helper, `app\backend`, `app\worker`) | `%LOCALAPPDATA%\Programs\ApplyMate` for per-user default; `C:\Program Files\ApplyMate` for per-machine | Tauri NSIS default per-user `%LOCALAPPDATA%`; `install_layout.rs::DEFAULT_INSTALL_ROOT` is `C:\Program Files\ApplyMate`; Microsoft `FOLDERID_UserProgramFiles` |
| Runtime binaries (`runtime\php`, `runtime\mariadb`, `runtime\python`, `runtime\chromium`) | Inside install root under `runtime\` | `install_layout.rs::validate_payload()` requires these relative paths |
| User configuration / identity | `%APPDATA%\ApplyMate\runtime-state` | `install_layout.rs`, `state.rs` |
| Database data | `%APPDATA%\ApplyMate\database` and `mariadb\my.ini` | `mariadb_config.rs`, `install_layout.rs` |
| Secrets / DPAPI envelopes | `%APPDATA%\ApplyMate\runtime-state\secrets\*.v1.bin` | `runtime_secrets.rs`, `protected_secret.rs` |
| Logs | `%APPDATA%\ApplyMate\runtime-state\helper.log` and `app\backend\storage\logs` | `state.rs`, `logging.php` |
| Backups | `backend/storage/app/backups` (application-managed) or owner-named location | `config/updates.php`, `BackupService.php` |
| Temporary files | System `%TEMP%` with cleanup; never protected paths | general safe practice |

Per-user installation avoids admin elevation and `%LOCALAPPDATA%` user writability; per-machine requires admin and is appropriate only with a signed package and owner approval. Never place mutable data in Program Files.

---

## 6. Limitations / unverified assumptions

- No installer was built or executed; `makensis`/`iscc` availability not validated.
- Existing setup EXEs are stale (2026-11-27) and predate current Rust source.
- WebView2 behavior, SmartScreen reputation and code-signing requirements need Windows testing and an owner-provided certificate.
- Per-user vs per-machine is an owner decision; this report recommends per-user for MVP.
- External runtime binaries (PHP/MariaDB/Python/Chromium) were not byte-verified.

## 7. Recommended next steps

1. Parameterize `ApplyMate.nsi` with an overridable `PAYLOADDIR` and a hash manifest gate.
2. Add NSIS hooks for pre-install compatibility checks and post-install first-run handoff.
3. Decide per-user vs per-machine and WebView2 mode before packaging.
4. Re-evaluate MSI/WiX only if enterprise deployment is required.
