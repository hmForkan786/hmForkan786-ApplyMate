# Production — Fresh Installation (Stage D)

Date: 2026-11-29
Installer under test: `stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe`
SHA-256 `746C58997350CB48296B16B2D48A089B700C2FC87C97E4D6C29096E9807F1039`

## Disposable target

| Check | Result |
|---|---|
| Acceptance root | `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01` |
| Install target | `<root>\install-msvc` |
| Target existed before install | **False** (verified, then created by the installer) |
| Program Files used | no |
| Existing real installation used | no |

## Installation

```
Start-Process ApplyMate-0.1.0-Setup-MSVCFresh-02.exe -ArgumentList "/S /D=<root>\install-msvc" -Wait
```

| Measurement | Value |
|---|---|
| Installer exit code | **0** |
| Installation duration | **138.3 s** |
| Installed file count | **8,976** |
| Installed directory size | **913,396,475 bytes** |
| `version.txt` | `0.1.0` |
| `Uninstall.exe` present | yes |
| `payload-manifest.json` present | yes |
| Installed `ApplyMate.exe` SHA-256 | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` |
| Installed `ApplyMate.RuntimeManager.exe` SHA-256 | `C97B4437DB6FFCFB1728D32060A69A2264EA16B5B75309C5939EB8456241645E` |

8,976 installed files = 8,973 manifest-declared files + `payload-manifest.json` +
`version.txt` + `Uninstall.exe`. No unexpected files.

The installed shell hash equals both the fresh Stage B source build and the
packaged payload hash, so the installer delivers the freshly built binary.

## Installed executable launch and shutdown

Executable: `<root>\install-msvc\ApplyMate.exe`, disposable
`APPLYMATE_STATE_DIR=<root>\stage-d-state`.

| Run | PID | Running | Window title | Process path | Clean shutdown |
|---|---|---|---|---|---|
| 1 | 16324 | true | `ApplyMate - Desktop Shell (R3C-1)` | installed `ApplyMate.exe` | true |
| 2 | 17940 | true | `ApplyMate - Desktop Shell (R3C-1)` | installed `ApplyMate.exe` | true |

Remaining `ApplyMate` processes after both shutdowns: **0**.

Evidence: `evidence\installed-shell-launch-shutdown.json`.

## Limitations

The launch test verifies process identity, window creation and clean termination.
It does not assert that the window's runtime panel reports a healthy backend; the
IPC layer is exercised separately in Stage G.

## Verdict

**PASS** — fresh installer produces a complete, byte-identical installation that
launches and shuts down cleanly.
