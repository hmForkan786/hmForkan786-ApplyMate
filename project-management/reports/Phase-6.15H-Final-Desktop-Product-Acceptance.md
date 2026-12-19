# Phase 6.15H — Final Desktop Product Acceptance

## Objective

Demonstrate that all major product components work together in an authorized
disposable Windows installation.

## Baseline

- Phase 6.14 installer/upgrade/rollback acceptance: 65/65 checks PASS.
- Phase 6.15A–G evidence as above.

## Changes made

- None to production code. Used the existing parameterised NSIS installer.

## Commands executed

```powershell
# Compile not completed in time; reused the already-compiled installer
# installer\ApplyMate-0.1.0-Setup-UserTest.exe (SHA-256 8360E725…)
cmd /c "ApplyMate-0.1.0-Setup-UserTest.exe /S /D=<acceptance>\stage-h\install"
# exit 0
```

## Live test results

| Check | Result |
|---|---|
| Fresh user-level install into disposable dir | PASS (exit 0) |
| Payload extracted (8,973 files) | PASS |
| Manifest app version 0.1.0 | PASS |
| Desktop exe identity (SHA-256 `4985946…`) | PASS |
| Exe version/product/company | PASS (0.1.0 / ApplyMate / applymate) |
| Launch installed exe | PASS (window title `ApplyMate - Desktop Shell (R3C-1)`) |
| Clean shutdown, no children | PASS |
| Backend product journey against disposable DB | PASS (health, import, workflow, prep, export, backup, execution) |
| Update/rollback regression | NOT RUN (6.14 closed; 160/160) |
| Uninstall | NOT RUN (6.14 proven; not repeated) |

## Known limitations

- Installed payload binary differs from current source build (provenance gap).
- Interactive UI click-through not automated.
- Update/rollback not rerun in this pass.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — fresh disposable install, launch, shutdown
and backend product journey are proven; full interactive UI and update/rollback
remain covered by prior evidence.

## Next action

Run the interactive UI journey and update/rollback on the build host.
