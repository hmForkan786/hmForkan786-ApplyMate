# Stage 3C-5P — Isolated Runtime Manager Helper Build

**Status: BUILD COMPLETE — helper binary not launched**
**Date:** 2026-11-20
**Source:** canonical `runtime-manager/` project
**Output root:** `C:\ApplyMate-Integration-Test`

---

## 1. Toolchain and target details

| Item | Value |
|---|---|
| rustc | `rustc 1.100.0 (0ef1bc386 2026-11-09)` |
| cargo | `cargo 1.100.0 (3acc79c0c 2026-11-05)` |
| Active toolchain | `stable-x86_64-pc-windows-msvc` |
| Installed target | `x86_64-pc-windows-msvc` |
| Host | `x86_64-pc-windows-msvc` (Windows x64) |
| MSVC environment | VS 2026 Build Tools `vcvars64.bat` (x64), used only for linker/tool paths |
| Build profile | `release` (optimized) |
| Requested target | `x86_64-pc-windows-msvc` |

PE header static inspection of the produced binary: `PE_SIG = 0x00004550`, `PE_MACHINE = 0x8664` → **Windows x64 confirmed**.

---

## 2. Build command and result

Initial attempt with an unquoted `set CARGO_TARGET_DIR=... &&` failed because the environment value included a trailing space (`C:\ApplyMate-Integration-Test\build-target \release`). No source was modified. Corrected command:

```text
cmd /c "
  "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
  && set "CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target"
  && cd /d C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager
  && cargo build --offline --locked --release --target x86_64-pc-windows-msvc
"
```

Result: `Finished release profile [optimized] target(s) in 1m 39s`, exit code `0`.

Offline mode succeeded: all required crates (including `mysql 28.0.4`, `ureq 3.1.4`, `windows-sys 0.61.2` with `Win32_System_JobObjects`) were available in the local Cargo cache. No dependency was installed or modified.

---

## 3. Output path and verification

| Item | Value |
|---|---|
| Cargo output | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Installed helper path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| Expected layout | Helper at install-root parent per D-01 / `stage-3c-5b-install-layout-and-service-specs.md` |
| Size | 3,812,864 bytes |
| Last write time | 2026-11-20 20:27:09 |
| SHA-256 | `b3ba97e5321d6c189af29cb1b0abf2c109fb3917b681f3e3c8c2572e306bceff` |
| Architecture | Windows x64 (`0x8664`) |
| Authenticode | `NotSigned`; no signer certificate |
| Executed? | **No** — only static metadata/PE header inspection was performed |

The helper binary was copied into the isolated install root; all Cargo artifacts remain under `C:\ApplyMate-Integration-Test\build-target`. No output was written to the canonical `runtime-manager/target` directory by this build.

---

## 4. Source and Git state

| Check | Before | After |
|---|---|---|
| Branch / HEAD | `main` / `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | unchanged |
| Staged | 0 | 0 |
| Tracked modified | 16 | 16 |
| Untracked | 39,066 | 39,066 |
| Source aggregate (Cargo.toml, Cargo.lock, 44 src files) | `1f6959fe702d8c1555550aa8cfb7eb6ce5f4792b37a47e0f46aa2d1ba7297409` | identical |

No canonical source file, `.env`, `.qodo`, Cargo configuration, Git configuration or POC file was modified. No staging, commit, reset, stash, discard or push occurred.

---

## 5. Safety verification

| Requirement | Result |
|---|---|
| Helper target architecture Windows x64 | Confirmed via PE header `0x8664` |
| Build uses existing approved source | Confirmed via `--locked`, unchanged source aggregate and HEAD |
| No unexpected source modification | Confirmed |
| Binary exists inside isolated root | Confirmed |
| SHA-256 and metadata recorded | Confirmed |
| No helper process launched | Confirmed; no new applymate process observed |
| No service started/stopped/signalled/terminated | Confirmed |
| No credential/DB/queue/secret created or accessed | Confirmed |
| No Python wheel installed / Worker code executed | Confirmed |
| No destructive cleanup | Confirmed |
| No Administrator request | Confirmed |

---

## 6. Limitations

- The binary is **not code-signed** (`NotSigned`); no signing certificate or packaging was performed.
- No runtime behavior was verified; the helper was not executed, so IPC/auth/lifecycle behavior in this build is inferred from source and prior mock tests, not observed here.
- No installer or Tauri packaging was produced; only the standalone helper executable was built.
- A non-destructive static PE header read was used for architecture confirmation; no loader execution occurred.

---

## 7. Remaining prerequisites

Before the controlled integration test plan can begin, owner approval is still required for:

1. DPAPI credential provisioning in the isolated state directory.
2. MariaDB data-directory initialization and dedicated probe/shutdown accounts against the isolated instance only.
3. Python wheel installation into the embeddable runtime (requires running Python/pip).
4. Laravel environment generation (without committing secrets).
5. Controlled Start/Stop integration tests per `Stage-3C-5M-Controlled-Integration-Test-Plan.md`.

**Stop point:** build and verification complete. No helper launch, credential provisioning, database setup or integration test was performed.

---

## Note on the trailing question

I have no telemetry or usage data for “jCodeMunch,” so I cannot determine a token-savings figure. No such metric was recorded in this project or made available to me.
