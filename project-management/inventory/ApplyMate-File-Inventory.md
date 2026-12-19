# ApplyMate File Inventory

Canonical project root: `C:\xampp\htdocs\Laravel\ApplyMate`

## Discovered ApplyMate-related locations

| Location | Type | Relationship | Action |
|---|---|---|---|
| `C:\xampp\htdocs\Laravel\ApplyMate` | Canonical project | Source of truth | Kept in place |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\docs\` (now empty) | Stage docs | Moved 11 files to `project-management/documentation/` | Moved |
| `C:\xampp\htdocs\Laravel\ApplyMate\docs\` (now empty) | Architecture spec | Moved `phase-6.12C-R3C-specification.md` | Moved |
| `C:\ApplyMate-Runtime-POC` … `POC7` | Experimental runtime POCs | ~3.5 GB total; contain runtime binaries/test data; referenced by POC scripts via relative paths; no canonical references | 7 moved, all verified |
| `C:\xampp\htdocs\Laravel\ApplyMate-Setup` | Unused Laravel skeleton | Contains protected `.env` and `database.sqlite`; no canonical references | Left in place |
| `C:\Users\Admin\Desktop`, `Downloads` | Personal folders | No ApplyMate loose files found | None |

## Files safely relocated (12 documentation)

All 12 are untracked documentation artifacts moved from `runtime-manager/docs/` and `docs/` into `project-management/documentation/`. Internal relative references were updated (2 files). Every file verified by SHA-256 before and after.

Categories:
- 11 stage/audit/decision/system-requirements documents → `documentation/`
- 1 architecture specification → `documentation/`

## POC directories relocated (7 of 7)

All seven POC directories (`ApplyMate-Runtime-POC` and `POC2`–`POC7`) were moved to `project-management/poc/runtime/` with original names and internal structure preserved. Verification used matching file counts and total sizes plus spot SHA-256 checks on the first three files of each directory; no full-tree SHA-256 verification was performed on these trees.

| Directory | Files | Bytes | Verification |
|---|---|---|---|
| `ApplyMate-Runtime-POC` | 34,246 | 1,799,569,102 | Full-tree count and byte total match the original; all files readable; 0 unreadable; 3 SHA-256 samples recorded |
| `ApplyMate-Runtime-POC2` | 81 | 96,809,602 | Count and size match; spot SHA-256 |
| `ApplyMate-Runtime-POC3` | 819 | 421,538,293 | Count and size match; spot SHA-256 |
| `ApplyMate-Runtime-POC4` | 6,335 | 236,226,034 | Count and size match; spot SHA-256 |
| `ApplyMate-Runtime-POC5` | 86 | 96,814,451 | Count and size match; spot SHA-256 |
| `ApplyMate-Runtime-POC6` | 3,040 | 513,520,353 | Count and size match; spot SHA-256 |
| `ApplyMate-Runtime-POC7` | 3,039 | 513,519,462 | Count and size match; spot SHA-256 |

### POC1 correction (W-02-R1)

W-02 originally recorded POC1 as partial: a standard PowerShell enumeration of the destination returned 28,337 files / 1,684,827,534 bytes against an original 34,246 files / 1,799,569,102 bytes, which was read as 5,909 files (~109.4 MB) "not transferred". The W-02-R1 investigation disproved that conclusion. A long-path-aware enumeration of the destination returns **34,246 files / 1,799,569,102 bytes** — exactly matching the original in both count and bytes.

- **Actual missing files: 0. Actual data loss: none.**
- All 34,246 files are present and readable (0 unreadable, 0 open failures).
- The 5,909-file discrepancy was a Windows `MAX_PATH` enumeration artifact, caused by the destination root being 63 characters longer than the original (23 → 86 characters).
- The 5,909 files are `.bin` PHP OPcache bytecode cache entries under `php\opcache\…`, and they exist in the destination.
- `config/`, `logs/`, and `playwright/` were empty scaffolding directories created with the POC on 2026-11-17; their `LastWriteTime` equals their `CreationTime`, so they were never populated and are not lost-data locations.
- No junctions or symbolic links were found; the recursive reparse-point scan of the destination found **0** reparse points.

Supporting evidence: `project-management/inventory/POC1-Recovery-Investigation.md`.

## Files left in place (with reasons)

- All application source/config/dependency directories (`backend/`, `frontend/`, `worker/`, `runtime-manager/`, `src-tauri/`, `app/`, `resources/`, `routes/`, `config/`, `database/`, `tests/`, `storage/`, `public/`, `bootstrap/`): active source; never move.
- `.git/`, `.env`, `.env.example`, `.qodo`, `.editorconfig`, `composer.*`, `package*.json`, `vite.config.*`, `tsconfig.json`, `phpunit.xml`, `artisan`, `README.md`: tracked/required at current location.
- `vendor/`, `node_modules/`: dependency payloads required at current location.
- `worker/docs/health-ready-token.md`: application documentation, part of `worker/`.
- `ApplyMate-Setup`: contains protected `.env` and `database.sqlite`; left per safety policy.
- Empty `docs/` and `runtime-manager/docs/` directories retained.

## Git protection

- Branch: `main`, HEAD `a5c885ba…`.
- Before: 0 staged, 13 modified, 116 untracked.
- After the W-02 moves: 0 staged, 13 modified. The "119 untracked" figure recorded at that point was itself an undercount produced by the same `MAX_PATH` enumeration failure described below; a later count reports **38,861** untracked entries once Git walks the relocated POC tree.
- No tracked source file was moved. No stage/commit/push/reset/stash performed.

## Long-path and Git-management issue (not data loss)

Relocating the POC trees into the repository increased the POC1 root path from 23 characters (`C:\ApplyMate-Runtime-POC`) to 86 characters (`…\project-management\poc\runtime\ApplyMate-Runtime-POC`), an increase of 63 characters. Measured consequences:

- 1,320 directories now reach or exceed the 260-character threshold (all of them were below 260 at the original location; maximum directory path is now 301 characters, was 238).
- 18,819 entries (files and directories) exceed 260 characters; 10,737 more fall between 240 and 259 characters; the longest entry path is 353 characters.
- Standard Windows PowerShell 5.1 `Get-ChildItem -Recurse` silently stops descending into those directories, so it reports 28,337 files instead of 34,246. Any future verification must use long-path-aware enumeration (`\\?\` prefix or `robocopy /L`).
- `git status` reports `could not open directory … Filename too long` for the affected OPcache subtree.
- Git currently reports approximately **38,861** untracked entries, and `project-management/poc/` is **not** covered by `.gitignore`.

These are path-length and Git-management issues, not data loss: every file is present and readable. Remediation (relocating `project-management/poc/` to a short path outside the working tree, adjusting ignore rules, or enabling `core.longpaths`) is deliberately **out of scope** for this stage and was not performed.

## Remaining unresolved items

- **No POC1 data loss exists.** The W-02 "5,909 missing files" conclusion was an enumeration artifact and has been withdrawn (see `POC1-Recovery-Investigation.md`).
- All seven POC directories are now under `project-management/poc/runtime/` and verified.
- `ApplyMate-Setup` remains outside the canonical project (left by safety policy).
- Empty `docs/` and `runtime-manager/docs/` directories remain.
- The `project-management/` directory itself is untracked and should be committed separately if desired (owner decision).
- The long-path and Git-management issue above remains open and requires owner direction.

## Verification

- 12 documentation files: all exist at destinations, SHA-256 hashes match (12/12) — the W-01 result, unchanged.
- 7 POC directories: all exist at the destination with matching file counts and total sizes; verified with spot SHA-256 checks on the first three files of each (no full-tree hashing claimed).
- POC1: 34,246 files / 1,799,569,102 bytes by long-path-aware enumeration, identical to the original; all files readable; 0 unreadable; 3 SHA-256 samples recorded; 0 reparse points.
- No required application path broken.
- No existing source code moved.
- Manifest accounting: `ApplyMate-Relocation-Manifest.csv` contains 23 data records (12 documentation files + 7 POC directories + 4 kept-in-place records) plus one header line. The earlier "24 rows" figure counted the header; 12 + 7 + 4 = 23.
- Git status understood (0 staged / 13 modified; untracked count now 38,861 because the relocated POC tree is walked).