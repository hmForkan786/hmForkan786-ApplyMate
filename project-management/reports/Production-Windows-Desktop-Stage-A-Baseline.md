# Production — Windows Desktop Stage A: Baseline & Environment Verification

Date: 2026-11-29
Project root: `C:\xampp\htdocs\Laravel\ApplyMate` (unchanged, verified present)
Acceptance root: `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01`

## 1. Repository state (read-only inspection)

| Item | Value |
|---|---|
| Branch | `main` |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Working tree changes | 158 entries (pre-existing modified/untracked; preserved, not staged/committed) |
| Destructive git operations | none executed |

## 2. Toolchain verification (executed)

```
vcvars64.bat → cl.exe   : MSVC 14.52.37025\bin\Hostx64\x64\cl.exe
                          Microsoft (R) C/C++ Optimizing Compiler 19.52.37029 for x64
             → link.exe : MSVC 14.52.37025\bin\Hostx64\x64\link.exe
             → rc.exe   : Windows Kits\10\bin\10.0.26100.0\x64\rc.exe
             → mt.exe   : Windows Kits\10\bin\10.0.26100.0\x64\mt.exe

node  v24.19.0
npm   11.17.0
rustc 1.100.0 (0ef1bc386 2026-11-09)
cargo 1.100.0 (3acc79c0c 2026-11-05)
host  x86_64-pc-windows-msvc
makensis v3.13
```

Host is x64, target is x64 — matches the payload architecture.

## 3. Existing build artifacts

| Artifact | Size | Last write |
|---|---|---|
| `src-tauri\target\release\applymate-shell.exe` | 8,968,192 B | 2026-11-27 20:30 |
| `runtime-manager\target\release\applymate-runtime-manager.exe` | 4,228,096 B | 2026-11-27 11:19 |

## 4. Qualified payload state

| Item | Value |
|---|---|
| Path | `<acceptance>\payload\qualified` |
| Files on disk | 8,974 (8,973 manifest-declared + `payload-manifest.json`) |
| Total bytes | 913,357,812 |
| Manifest file count | 8,973 |
| Manifest aggregate SHA-256 | `93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50` |
| Packaged shell SHA-256 | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` |
| Packaged Runtime Manager SHA-256 | `C97B4437DB6FFCFB1728D32060A69A2264EA16B5B75309C5939EB8456241645E` |

Packaged shell hash equals the fresh source build hash — no stale-shell mismatch.

## 5. Installer compilation state (actual, not assumed)

`ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` compilation **is still running**:

```
makensis PID 16068 (launcher) / 16224 (Bin\makensis.exe), started 2026-11-29 15:15:19
CPU time 235 s; output file present at 0 bytes (lzma whole-stream: written on completion)
log: logs\makensis-msvc-02.log — script processed, 8,248 strings, 10,276 instructions,
     install data 852,948,424 B, no error marker yet
```

MSVCFresh-01 (137,335,841 B, 2026-11-27 21:09) is the artifact interrupted by the
server restart and is preserved untouched. Per instruction, compilation was **not**
restarted and no competing installer was launched.

## 6. Installer script inspection

`installer\ApplyMate-UserTest.nsi`:
- Parameterised `APPVERSION` / `OUTFILE` / `INSTALLDIR` / `PAYLOADDIR`.
- `RequestExecutionLevel user` (no elevation).
- `SetCompressor /SOLID lzma`.
- Installs `${PAYLOADDIR}\*.*` recursively, writes `version.txt`, writes `Uninstall.exe`.
- Uninstall section deletes `Uninstall.exe` and `RMDir /r "$INSTDIR"` only —
  user data outside `$INSTDIR` is retained by contract.

## 7. Port / process safety

| Check | Result |
|---|---|
| Port 3306 listener | 1 (protected XAMPP MySQL — not touched, not connected) |
| Port 3313 listener | 0 (free) |
| Unrelated processes terminated | none |

## 8. Latest Workstream 1 report identified

`project-management\reports\Production-Windows-Desktop-Release-Qualification.md`
(last updated 2026-11-27 21:04) — Stage C marked IN PROGRESS; will be replaced by
the Stage I consolidated report.

## 9. Stage A verdict

**PASS** — environment, toolchain, payload and installer-script baselines are
verified and consistent; the only open item is the in-progress MSVCFresh-02
compilation, which is being monitored rather than restarted.
