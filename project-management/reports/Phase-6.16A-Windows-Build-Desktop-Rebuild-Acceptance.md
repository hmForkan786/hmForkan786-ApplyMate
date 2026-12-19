# Phase 6.16A — Windows Build Environment & Desktop Rebuild

## Implemented functionality

No source change. Build prerequisites were identified from the failed build.

## Files changed

None.

## Commands executed

```powershell
cargo build --release --locked   # src-tauri
# cc-rs: failed to find tool "cl.exe"
Get-Command cl.exe               # NOT FOUND
```

## Evidence

- Source release binary: `src-tauri/target/release/applymate-shell.exe`,
  SHA-256 `415EE79974B0ACA85F696EF7F853A5D49EA328FB4CC04C297B1ED72C21E04CD6`.
- Payload binary: `ApplyMate.exe`,
  SHA-256 `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1`.
- They differ: a fresh source rebuild is not proven.

## Required toolchain (owner approval required)

- Visual Studio Build Tools with **MSVC C++ build tools** (`cl.exe`).
- Windows 10/11 SDK.
- Rust target `x86_64-pc-windows-msvc` (already installed).

## Tests executed

- Rust tests: 822 passed (baseline, preserved).
- Frontend production build: PASS.
- Fresh Tauri release build: **BLOCKED**.

## Acceptance verdict

**BLOCKED — owner approval required for MSVC installation.** Prebuilt launch
(Phase 6.15A) is not treated as a source rebuild.

## Next stage

6.16F — full Desktop E2E (preparation only until build host is available).
