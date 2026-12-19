# ApplyMate Disk Cleanup — Approval Checklist

**Status:** `RESEARCH COMPLETE — NO CLEANUP PERFORMED`

This checklist does **not** indicate approval. Every checkbox is initially unchecked. The owner must explicitly approve exact paths and actions before any operation. No deletion, movement, cache clearing, uninstall, build or Git operation has been performed.

## A. Safe candidates — reproducible build artifacts

- [ ] **Approve:** remove `C:\xampp\htdocs\Laravel\ApplyMate\src-tauri\target`
  - Current size: **8.7271 GB**
  - Category: C (reproducible Cargo debug/release artifacts)
  - Function preserved by: explicit external `CARGO_TARGET_DIR` / `--target-dir` per build; verified binary already in installer/current runtime
  - Rebuild: high CPU/time; source and `Cargo.lock` retained
  - Verification after action: frontend build + Tauri release build to external target

- [ ] **Approve:** remove `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target`
  - Current size: **5.8530 GB**
  - Category: C
  - Function preserved by: reusable external target dir; helper source and `Cargo.lock` retained
  - Rebuild: medium
  - Verification after action: `cargo check` to external target

## B. Conditional candidates — historical evidence/payload

- [ ] **Approve:** archive or remove `C:\xampp\htdocs\Laravel\ApplyMate\project-management\poc\runtime`
  - Current size: **3.3185 GB**
  - Category: D
  - Preserve: POC documentation and any report-referenced evidence
  - Verification: cross-check report references first

- [ ] **Approve:** bulk-reduce historical opencode roots (excluding protected runtimes):
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt5-Acceptance` — 5.3965 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt7-Acceptance` — 4.9862 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt2-Acceptance-20261203` — 3.5898 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt4-Acceptance` — 3.0519 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt9-Acceptance` — 2.7996 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt8-Acceptance` — 2.5086 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt3-Acceptance` — 2.2669 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt1-Verify-20261203` — 2.1999 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Priority1` — 2.1889 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt1-Acceptance-20261203-01` — 1.6151 GB
  - `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Priority1-Completion` — 1.4200 GB
  - Tiny helper roots: `ApplyMate-Rbac`, `ApplyMate-ScrollFix`, `ApplyMate-NavAudit`, `ApplyMate-Phase2`, `ApplyMate-AdminDash`, `ApplyMate-RBAC-Acceptance` — ~0.012 GB total
  - Combined size: **25.6472 GB**
  - Category: C/D
  - Condition: retain any unique screenshots/logs referenced by `project-management\reports\*`
  - Verification: report-reference cross-check + active runtime health

- [ ] **Approve:** retain only the latest verified installer and treat older distinct installer EXEs as conditional
  - Historical installer EXEs are inside the roots above (~1.2 GB; do not add to savings twice)
  - Hashes are distinct; none are byte-identical duplicates
  - Keep `C:\xampp\htdocs\Laravel\ApplyMate\installer\ApplyMate-0.1.0-Setup.exe` (196.6 MB) and `...-UserTest.exe` (196.6 MB) unless owner decides otherwise

## C. Unknown — requires owner decision

- [ ] **Approve verification only:** compare root `C:\xampp\htdocs\Laravel\ApplyMate\node_modules` (0.0929 GB, 4,620 files) with `frontend\node_modules` (0.0925 GB, 2,449 files) before any removal
- [ ] **Approve verification only:** compare root `C:\xampp\htdocs\Laravel\ApplyMate\vendor` (0.0440 GB) with `backend\vendor` (0.056 GB) before any removal
- [ ] **Approve:** decide on tool caches outside project: `C:\Users\Admin\.cargo` (1.0667 GB) and `C:\Users\Admin\AppData\Local\Composer` (0.1191 GB). Not project-owned; no action taken.

## D. Must preserve — no cleanup checkbox

- `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Owner-Seeded-Run3` — active owner runtime `37c32b63fcab9f08` (0.7522 GB)
- `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Owner-RBAC-Run1` — protected runtime `7a7879e878ad1934` (0.1870 GB)
- `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt10-Acceptance\run1` — protected runtime `f1a264d1ab7a2293` (within 3.3367 GB root)
- `C:\xampp\htdocs\Laravel\ApplyMate\project-management\reports` and all migrations
- Current source tree, all 86 modified tracked files and 146 untracked files (0 staged)
- `backend\vendor`, `frontend\node_modules`, `worker\.venv`, lockfiles
- Runtime keys, control tokens, identity files, provisioning markers, databases and recovery metadata
- Installer staging payload Chromium (240.7 MB) and latest verified installer
- Protected R11/R8 resources and forbidden R16 directory (not accessed)

## E. Approval record

| Group | Exact paths | Approved action | Owner approval | Date |
|---|---|---|---|---|
| A1 | `src-tauri\target` | Remove after external target policy | NOT APPROVED | — |
| A2 | `runtime-manager\target` | Remove after external target policy | NOT APPROVED | — |
| B1 | `project-management\poc\runtime` | Archive/remove | NOT APPROVED | — |
| B2 | 12 historical opencode roots | Evidence-subset retention then bulk removal | NOT APPROVED | — |
| C1 | root `node_modules` / root `vendor` | Verification only | NOT APPROVED | — |
| C2 | `.cargo` / Composer caches | Owner decision | NOT APPROVED | — |

**No cleanup may begin until the relevant row is changed from `NOT APPROVED` to an explicit owner approval with an exact date.** After any approved operation, re-measure disk and verify the active runtime and Git status.

**Final status:** `RESEARCH COMPLETE — NO CLEANUP PERFORMED`.
