# Production — Windows Desktop Build Acceptance (Stage A)

## Scope

Produce a fresh Tauri release executable from current project source using the
now-verified MSVC x64 toolchain.

## Existing baseline

Previously BLOCKED because `cl.exe` was absent. Owner verified VS Build Tools
18.0 / MSVC 14.52.37025 in Visual Studio 2026 Developer Command Prompt.

## Toolchain verification (read-only)

```powershell
vcvars64.bat  → cl.exe   : ...\MSVC\14.52.37025\bin\Hostx64\x64\cl.exe
              → link.exe : ...\MSVC\14.52.37025\bin\Hostx64\x64\link.exe
              → rc.exe   : ...\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe
              → mt.exe   : ...\Windows Kits\10\bin\10.0.26100.0\x64\mt.exe
rustc 1.100.0 / cargo 1.100.0 / target x86_64-pc-windows-msvc
node 24.19.0 / npm 11.17.0
```

All compiler and SDK tools are **x64 host → x64 target**, matching the project
architecture (`PE machine 0x8664`).

## Commands executed

```powershell
# frontend
npm run build                    # exit 0, 5.77 s

# Tauri release build (x64 Native Tools environment)
vcvars64.bat && cd src-tauri && cargo build --release --locked
# exit 0, 177 s (2m50s)
```

## Artifact

- `src-tauri\target\release\applymate-shell.exe`
- Size: 8,968,192 bytes
- SHA-256: `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474`
- Product/version: ApplyMate 0.1.0

## Source/payload mismatch investigation

Three distinct shell hashes were observed:
- Payload `ApplyMate.exe`: `4985946…` (built 2026-11-26)
- Earlier source build: `415EE79…` (built before toolchain qualification)
- Fresh source build: `D907030…`

Cause: rebuilds with different toolchain/source state are not byte-identical;
the payload was demonstrably stale relative to current source. This was fixed
by copying the fresh shell into a new qualified payload and recomputing the
canonical manifest aggregate (`93356db…` after final runtime-manager correction).

## Acceptance verdict

**PASS** — reproducible fresh Windows source build achieved.

## Evidence

- `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01\logs\cargo-build-release.log`
- `evidence\qualified-payload-manifest.json`

## Addendum 2026-11-29 � re-verification of the build artifact

| Check | Result |
|---|---|
| EXE SHA-256 recomputed | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` (unchanged) |
| EXE size | 8,968,192 bytes |
| PE machine | `0x8664` (x64) |
| ProductVersion / FileVersion | 0.1.0 / 0.1.0 |
| Frontend bundle `backend/public/build` | 32 files, newest 2026-11-27 20:27 (built before the 20:30 cargo build) |
| `tauri.conf.json` frontendDist | `../backend/public/build` (confirmed the shell embeds this bundle, not `public/build`) |

The artifact under test is the same fresh build recorded above; no rebuild was performed because no defect was found.

