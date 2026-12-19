# Production — Desktop Launch & Shutdown (Stage B)

## Scope

Verify the freshly built executable launches and shuts down cleanly twice.

## Artifact under test

`src-tauri\target\release\applymate-shell.exe`
SHA-256 `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474`.

## Commands executed

Two sequential launches with disposable `APPLYMATE_STATE_DIR`:

```powershell
$env:APPLYMATE_STATE_DIR='<root>\stage-b\state'
Start-Process <fresh exe>
# wait 5 s, record process identity/window, Stop-Process, wait 3 s, verify exit
```

## Results

| Run | PID | Running | Window title | Process path | Clean shutdown |
|---|---|---|---|---|---|
| 1 | 1188 | true | `ApplyMate - Desktop Shell (R3C-1)` | fresh source exe | true |
| 2 | 3068 | true | `ApplyMate - Desktop Shell (R3C-1)` | fresh source exe | true |

After both shutdowns: `applymate-shell` processes remaining = **0**.

No unrelated process was stopped.

## Limitations

Backend health/runtime startup inside the window was not exercised in this
stage; full interactive Desktop E2E remains outside this workstream.

## Acceptance verdict

**PASS** — fresh executable launches, exposes correct identity and title, and
shuts down cleanly with no orphaned owned process.

## Evidence

`%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01\evidence\fresh-shell-launch-shutdown.json`
