# ApplyMate Organization Report

## Final structure

```
C:\xampp\htdocs\Laravel\ApplyMate\project-management\
├── documentation\          (12 moved stage/audit/spec documents)
├── poc\
│   └── runtime\            (7 POC dirs, all verified)
├── reports\                (reserved)
├── research\               (reserved)
├── builds\                 (reserved)
├── backups\                (reserved)
├── logs\                   (reserved)
├── archive\                (reserved)
└── inventory\
    ├── manifests\          (reserved)
    ├── audit\              (reserved)
    ├── ApplyMate-File-Inventory.md
    ├── ApplyMate-Relocation-Manifest.csv
    ├── POC1-Recovery-Investigation.md
    └── ApplyMate-Organization-Report.md
```

## What was relocated

- 12 untracked documentation artifacts from `runtime-manager/docs/` and `docs/` into `project-management/documentation/`. All 12 verified by SHA-256 before and after (12/12).
- All 7 POC directories (`ApplyMate-Runtime-POC` and `POC2`–`POC7`) into `project-management/poc/runtime/`, original names and internal structure preserved. Verified by matching file count and total size, plus spot SHA-256 checks on the first three files of each directory; no full-tree hashing is claimed for these trees.

## What was left in place

- All application source, configuration, dependencies, and tracked files.
- `.env`, `.qodo`, secrets, database files, XAMPP, runtime-state, active executables.
- `ApplyMate-Setup` (contains protected `.env` and `database.sqlite`).
- `worker/docs/health-ready-token.md` (application documentation).
- Empty `docs/` and `runtime-manager/docs/` directories.
- No POC directory was left behind; all seven were relocated and verified.

## Verification results

- 12 documentation files: all exist at destinations, SHA-256 hashes match (12/12) — W-01 result preserved.
- 7 POC directories: all exist at destination with matching file counts and total sizes, plus spot SHA-256 checks (not full-tree hashing).
  - POC1: 34,246 files / 1,799,569,102 bytes by long-path-aware enumeration — identical to the original.
  - POC2 81, POC3 819, POC4 6,335, POC5 86, POC6 3,040, POC7 3,039 files; byte totals 96,809,602 / 421,538,293 / 236,226,034 / 96,814,451 / 513,520,353 / 513,519,462.
- POC1 integrity: all 34,246 files readable, 0 unreadable, 3 SHA-256 samples recorded, 0 reparse points.
- No required application path broken.
- No existing source code moved.
- Manifest accounting: 23 data records (12 documentation + 7 POC directories + 4 kept-in-place) plus one header line; earlier "24 rows" counted the header.
- Git status understood (0 staged / 13 modified / 38,861 untracked — see the long-path issue below).

## POC1 verification — W-02 "data loss" withdrawn

W-02 reported that 5,909 files (~109.4 MB) from POC1 were not transferred, based on a standard PowerShell enumeration returning 28,337 files / 1,684,827,534 bytes against the original 34,246 files / 1,799,569,102 bytes. The W-02-R1 investigation showed this was a measurement artifact, not a failed move:

- Long-path-aware enumeration of the destination returns **34,246 files / 1,799,569,102 bytes**, exactly matching the original in count and bytes.
- **Actual missing files: 0. Actual data loss: none.** All 34,246 files are readable.
- The 5,909-file discrepancy is a Windows `MAX_PATH` enumeration artifact caused by the destination root being 63 characters longer (23 → 86 characters).
- The 5,909 files are `.bin` PHP OPcache bytecode cache entries under `php\opcache\…`; they are present in the destination.
- `config/`, `logs/`, and `playwright/` were empty scaffolding directories created with the POC on 2026-11-17 (`LastWriteTime` equals `CreationTime`); they were never populated and are not lost-data locations.
- No junctions or symbolic links exist; the recursive reparse-point scan found 0.

Evidence: `project-management/inventory/POC1-Recovery-Investigation.md`.

## Long-path and Git-management issue (not data loss)

The relocated POC trees add 63 characters to the POC1 root path (23 → 86). Consequences, all measured:

- 1,320 directories reach or exceed 260 characters (all were below 260 at the original location; maximum directory path is now 301, was 238).
- 18,819 entries exceed 260 characters; 10,737 more fall between 240 and 259; the longest entry path is 353 characters.
- Windows PowerShell 5.1 `Get-ChildItem -Recurse` can silently miss deep entries; verification must use long-path-aware enumeration.
- `git status` reports `Filename too long` and cannot open the affected OPcache directories.
- Git currently reports approximately 38,861 untracked entries; `project-management/poc/` is **not** ignored.

These are path-length and Git-management concerns, not data loss. Remediation was explicitly out of scope for W-02-R2: no `.gitignore`, Git configuration, source code, or folder location was changed.

## Remaining risks

- Long-path / Git-management issue above (POC tree inside the working tree, 38,861 untracked entries, `Filename too long` warnings) — owner decision required.
- `ApplyMate-Setup` remains outside the canonical project (left by safety policy).
- Empty `docs/` and `runtime-manager/docs/` directories remain.
- The `project-management/` directory itself is untracked; the owner must decide whether to commit it.
- `project-management/inventory/w02_results.txt` is a transient W-02 move-log artifact retained for audit; it is not part of the documentation set and may be discarded later by owner decision.
- No POC1 data loss exists; no recovery action is required.
- No process, service, database, secret, or existing user data was modified by this consolidation.