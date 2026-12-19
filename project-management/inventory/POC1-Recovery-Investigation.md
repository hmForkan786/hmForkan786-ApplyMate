# POC1 Recovery Investigation — `ApplyMate-Runtime-POC`

**Stage:** W-02-R1 (read-only investigation)
**Date:** 2026-11-20
**Investigator mode:** read-only — no move, copy, restore, rename, delete, or write to any POC file
**Subject:** the 5,909 files / ~109.4 MB apparently not transferred during W-02
**Verdict (short):** **No files were lost.** The 5,909 files are present in the destination. The W-02 discrepancy was an *enumeration artifact* caused by the destination path being 63 characters longer than the original path, which pushed 1,320 directories past the Windows `MAX_PATH` (260) limit. Recovery is **not required**.

---

## 1. Missing file count and size

| Measurement | Files | Bytes |
|---|---|---|
| W-02 "before" scan of `C:\ApplyMate-Runtime-POC` | 34,246 | 1,799,569,102 |
| W-02 "after" scan of destination (standard `Get-ChildItem`) | 28,337 | 1,684,827,534 |
| **Apparent difference reported by W-02** | **5,909** | **114,741,568 (109.42 MiB)** |
| **Long-path-aware re-count of destination (`\\?\` prefix)** | **34,246** | **1,799,569,102** |
| **Actual difference** | **0** | **0** |

The long-path-aware count reproduces the original count **exactly, in both file count and byte total** (1,799,569,102 bytes — not merely "close"). The 5,909 "missing" items are therefore accounted for, one-to-one, by the difference between the two enumeration methods.

Where the delta lives — all 5,909 files are inside a single subtree:

```
ApplyMate-Runtime-POC\php\opcache\2a4409796b6f78797ed4def9bcc9a033\
    <32-hex>\C\xampp\htdocs\Laravel\startup\vendor\laravel\framework\...\*.bin
```

| Attribute | Value |
|---|---|
| Files in the delta | 5,909 (exactly) |
| Bytes in the delta | 114,741,568 (exactly = 109.42 MiB) |
| Extension | `.bin` (5,909 / 5,909) |
| Zero-byte files in the delta | 0 |
| Unreadable files in the delta | 0 |
| `php\` with long paths | 28,507 files / 728,920,592 bytes |
| `php\` standard enumeration | 22,598 files |
| `php\opcache\` total (long-path) | 28,425 files |

These are **PHP OPcache file-cache artifacts** (compiled bytecode cache) for a *different* project (`C:\xampp\htdocs\Laravel\startup`). They are disposable, regenerable, non-authoritative cache data — not source, not credentials, not database content.

---

## 2. Original directory type evidence

| Directory | Files now | CreationTime | LastWriteTime | Attributes |
|---|---|---|---|---|
| `ApplyMate-Runtime-POC` (root) | 1 file (top level) | 2026-11-17 18:50:43 | 2026-11-17 18:54:16 | Directory |
| `config` | 0 | 2026-11-17 18:50:43 | 2026-11-17 18:50:43 | Directory |
| `logs` | 0 | 2026-11-17 18:50:43 | 2026-11-17 18:50:43 | Directory |
| `playwright` | 0 | 2026-11-17 18:50:43 | 2026-11-17 18:50:43 | Directory |
| `mariadb` | 2,968 | 2026-11-17 18:50:43 | 2026-11-17 18:53:38 | Directory |
| `php` | 28,507 (long-path) | 2026-11-17 18:50:43 | 2026-11-17 18:50:48 | Directory |
| `python` | 2,669 | 2026-11-17 18:50:43 | 2026-11-17 18:53:21 | Directory |
| `test-data` | 101 | 2026-11-17 18:50:43 | 2026-11-17 18:53:31 | Directory |

Evidence points:

- **All entries are ordinary directories.** None is a junction, symbolic link, or mount point. A full recursive scan of the destination for `FileAttributes.ReparsePoint` returned **0** reparse-point directories.
- **The directory objects are the originals, not recreated copies.** All eight entries share CreationTime `2026-11-17 18:50:43`, i.e. the POC build date — three days *before* the W-02 move (`project-management\poc\runtime` was created `2026-11-20 00:28:55`). A same-volume move is a rename; timestamps are carried over. Freshly created directories would show the move timestamp.
- **`config`, `logs`, and `playwright` were empty from the moment they were created and were never populated.** For a directory, `LastWriteTime` changes whenever a child entry is added or removed. These three show `LastWriteTime == CreationTime == 2026-11-17 18:50:43`, while the populated siblings show later values (18:50:48 … 18:53:38) reflecting their contents. Nothing was deleted from them during the move; they never held the 5,909 files.
- **No file in the tree was written during the move.** Both source and destination are on volume `C:`; `Move-Item` therefore performed a metadata rename (`MoveFile`), not a copy. Content bytes were never rewritten.

### Why enumeration differs (mechanism, measured)

| Metric | Value |
|---|---|
| Original root length | `C:\ApplyMate-Runtime-POC` = 23 chars |
| Destination root length | `C:\xampp\htdocs\Laravel\ApplyMate\project-management\poc\runtime\ApplyMate-Runtime-POC` = 86 chars |
| Increase | **+63 chars** |
| Directories in tree | 8,667 |
| Directories whose absolute path is now ≥ 260 | **1,320** |
| …of which were **below 260 at the original location** | **1,320 (all of them)** |
| Max directory path length | 301 (was 238 before the move) |
| Files directly beneath directories ≥ 260 | 5,207 |
| Remaining delta (files in 240–259-char dirs with long filenames) | 702 |
| **Total** | **5,909** |
| Entries ≥ 260 chars (files + dirs) | 18,819 |
| Entries 240–259 chars | 10,737 |
| Max entry path length | 353 |

Windows PowerShell 5.1's `Get-ChildItem -Recurse` does not traverse directories whose path exceeds `MAX_PATH` (260); it aborts that branch and, because W-02 used `-ErrorAction SilentlyContinue`, the skip was invisible. At the original 23-character root every directory was < 260 (max 238), so the full 34,246-file count was collected. At the 86-character destination, 1,320 deep OPcache directories cross the limit and their files vanish from the count — a measurement blind spot, not a filesystem change.

Independent corroboration: `git status` on the repository now emits `could not open directory 'project-management/poc/runtime/ApplyMate-Runtime-POC/php/opcache/...': Filename too long` for exactly this subtree.

---

## 3. Junction or symbolic-link targets

**None exist and none are evidenced.**

| Check | Result |
|---|---|
| Reparse points in destination tree (recursive, long-path aware) | 0 |
| `config`, `logs`, `playwright` attributes | `Directory` (no `ReparsePoint` bit) |
| Historical link targets recorded anywhere (W-01/W-02 audits, manifests, saved command output) | none found |
| W-02 saved shell transcripts containing old POC paths | deleted by the harness; no longer available |

Because no historical link target can be established from evidence, **no target path is asserted or guessed**. The empty state of the three directories is fully explained by their creation-time/`LastWriteTime` equality (never populated), which makes a junction theory unnecessary.

---

## 4. Files found and their verified locations

| Classification | Count | Evidence |
|---|---|---|
| Found — present at expected relative path, aggregate count **and** byte total byte-identical to pre-move record | 34,246 | `\\?\` enumeration: 34,246 files / 1,799,569,102 bytes = W-02 before-scan |
| Found — readable (opened read-only, `FileShare.ReadWrite`) | 34,246 / 34,246 | 0 unreadable |
| Found — zero-byte (pre-existing, not a move artifact) | 99 | unchanged; all readable |
| Found — matching SHA-256 to a recorded hash | 3 sampled (see below) | hashes recorded as evidence only |
| Possible duplicate / cannot hash-compare | 5,909 OPcache `.bin` cache files | no pre-move per-file hash exists; contents are regenerable bytecode cache |
| Not found | **0** | — |

SHA-256 evidence samples (first three of the previously "missing" set, all under `php\opcache\2a4409796b6f78797ed4def9bcc9a033\660feb52b59848b37cda73d7adfc188f\C\xampp\htdocs\Laravel\startup\vendor\laravel\framework\src\Illuminate\`):

| SHA-256 | Bytes | Relative path |
|---|---|---|
| `D13EDC38B8E367A860B0C36695FC09A1F3B99C072FD2D47C5F23DAB21A8F7E14` | 1,736 | `Contracts\Auth\Middleware\AuthenticatesRequests.php.bin` |
| `6634E9031DD1DA7EE8B5FED331852C38B5FB311BE37F7E7B9E43A5E2365BDEA2` | 2,944 | `Contracts\Broadcasting\HasBroadcastChannel.php.bin` |
| `96C983EAAA4092C458D810B4B4D8D20F5F0839E3955E93746C6634476B58BC43` | 2,248 | `Contracts\Database\Eloquent\Builder.php.bin` |

Other POC folders were **not** re-hashed (their W-02 verification stands), only re-counted non-destructively: POC2 81, POC3 819, POC4 6,335, POC5 86, POC6 3,040, POC7 3,039 — identical to W-02. All seven original `C:\ApplyMate-Runtime-POC*` paths no longer exist.

---

## 5. Files not found

**None.** Every file counted before the move is present in the destination and readable. There is no outstanding missing-file set to search for in the canonical repository, in the other six POC folders, in backups, or on other volumes.

---

## 6. Available backup/recovery options

Recovery is unnecessary, but the options were inventoried read-only as requested:

| Option | State | Evidence |
|---|---|---|
| Recycle Bin | empty (0 items) | checked during W-02 |
| Volume Shadow Copies | **cannot be enumerated without elevation** | `Get-CimInstance Win32_ShadowCopy` → "Initialization failure"; session is non-admin (`ADMIN=False`) |
| System Restore points | **access denied without elevation** | `Get-ComputerRestorePoint` → "Access denied" |
| File History | **not configured** | `%LOCALAPPDATA%\Microsoft\Windows\FileHistory` absent |
| Disk-image / file backup directories on `C:` | **none** | no top-level `*backup*` / `*recovery*` directories |
| USN journal | exists (ID `0x01d91db93f464ed9`, 32 MB max) but **unreadable without elevation** | `fsutil usn readjournal C: csv` → "Error 5: Access is denied" |

No shadow-copy or restore-point enumeration was attempted beyond the two read-only queries above, and **nothing was restored or rolled back**.

---

## 7. Whether safe recovery is still possible

**No recovery is required.** The evidence is conclusive:

1. Long-path-aware enumeration of the destination returns a file count and a byte total **exactly equal** to the pre-move values (34,246 / 1,799,569,102).
2. The delta set is 5,909 files / 114,741,568 bytes — matching the apparent gap to the byte, all inside one OPcache subtree.
3. All 34,246 files open for reading; 0 unreadable; 99 pre-existing zero-byte files.
4. The move was a same-volume rename, so no byte was rewritten.
5. `config`, `logs`, `playwright` were empty scaffolding from creation (timestamps prove they were never populated) and are irrelevant to the delta.

Even in the hypothetical worst case, the delta consists solely of disposable PHP bytecode-cache files for an unrelated project, which PHP regenerates automatically.

**Recommended action: none.** Do not delete, move, or "repair" anything.

---

## 8. Remaining uncertainty

| Item | Status |
|---|---|
| Per-file SHA-256 equality against the original tree | **Not provable** — W-02 captured no per-file pre-move manifest, and the originals no longer exist. Aggregate count + byte-exact totals + rename semantics make loss effectively impossible, but this is arithmetic equivalence, not per-file hashing. |
| Whether deeper copies exist elsewhere for the 5,909 cache files | Not searched beyond the checks in §4/§6; irrelevant because the files are present. |
| Intent of `config/`, `logs/`, `playwright/` | Unknown. They were created empty and never used. `test_playwright.py` (the only top-level file) references no such paths. |
| Shadow-copy / USN verification | Not performed (elevation required). Would add no value now. |
| POC2–POC7 exact per-file integrity | Unchanged from W-02 (counts match); not re-hashed by design. |
| Path-length side effects | **Confirmed real risk, separate from the false alarm** — see §9 item 3. |

---

## 9. Recommended next steps

1. **Retire the recovery track.** W-02's "data loss" conclusion is wrong. On owner approval, correct:
   - `ApplyMate-Relocation-Manifest.csv` — POC1 row `status`: `PARTIAL … data loss under investigation` → `moved-verified (long-path enumeration)`;
   - `ApplyMate-File-Inventory.md` and `ApplyMate-Organization-Report.md` — replace the "data loss" sections with the verified result.

   *Per instruction, the manifest and other documents were **not** modified in this phase.*

2. **Adopt long-path-aware counting** for any future tree verification (e.g. `\\?\` prefixed .NET enumeration, or `robocopy /L /S /BYTES`). Windows PowerShell 5.1 `Get-ChildItem -Recurse` silently undercounts trees of this shape.

3. **Address the real MAX_PATH problem** (`project-management\poc\runtime\...` adds 63 chars): 1,320 directories and 5,909 files now sit beyond 260 characters, and `git status` already fails to open them. Options, in order of preference:
   - relocate `project-management\poc\` to a short path **outside** the Git working tree (e.g. `C:\ApplyMate-POC-archive\`), preserving names and siblings;
   - add an ignore rule so Git stops walking the tree (`project-management/poc/` is currently **not** ignored), which fixes Git but not Explorer/backup truncation;
   - `git config core.longpaths true` as a partial mitigation only.

   None of these were applied.

4. **Report the changed Git footprint.** Now that the POC trees live inside the repository, `git status` reports **38,861 untracked entries** and prints "Filename too long" warnings, versus the 119 reported in W-02 (that figure was itself an undercount produced by the same enumeration failure). The tree is ~3.5 GB / ~47,600 files and must not be committed.

5. Optional, only if the owner still wants independent confirmation: run `vssadmin list shadows` and `fsutil usn readjournal C:` from an elevated prompt. Not needed to close this investigation.

---

## Scope compliance

- Read-only: no file in any POC folder was created, modified, moved, renamed, copied, or deleted.
- No recovery software installed; nothing written to `C:` beyond this report.
- No `.env`, `.qodo`, secret, database, XAMPP, Windows setting, runtime-state, or APPLYRM2 surface touched.
- No process or service started or stopped; **0** `*applymate*` processes at start and end.
- No Git staging, commit, push, reset, or stash. `HEAD a5c885b`, branch `main`, **0 staged / 13 modified / 38,861 untracked** (the 13 modified files are the pre-existing, out-of-scope set).

**Stop point:** W-02-R1 complete — awaiting owner review before any manifest or documentation correction.
