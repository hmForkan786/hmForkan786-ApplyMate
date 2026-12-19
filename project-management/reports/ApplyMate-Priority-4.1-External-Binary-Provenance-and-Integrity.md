# ApplyMate Priority 4.1 — External Binary Provenance and Integrity Audit

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** 249 dirty entries, 0 staged, ~12.55 GB free.
**Mode:** Read-only. Hashes via `Get-FileHash -Algorithm SHA256`; signatures via `Get-AuthenticodeSignature`. No binaries executed, downloaded, renamed or modified. No secrets printed.

---

## 1. Files inspected

- `project-management/poc/runtime/ApplyMate-Runtime-POC*/php/php.exe`, `.../mariadb/bin/{mysqld.exe,mariadbd.exe,mariadb-install-db.exe,mysqldump.exe}`, `.../python/python.exe`, `.../venv/Scripts/{python.exe,playwright.exe}`, license texts (`license.txt`, `COPYING`, `THIRDPARTY`, `LICENSE`).
- `worker/.venv/Scripts/{python.exe,pythonw.exe,playwright.exe}`, `worker/.venv/pyvenv.cfg`.
- `src-tauri/target/release/appmate-shell.exe`, `runtime-manager/target/release/{applymate-runtime-manager.exe,ApplyMate.RuntimeManager.exe}`.
- `installer/ApplyMate-0.1.0-Setup.exe`, `installer/ApplyMate-0.1.0-Setup-UserTest.exe`.
- Hash records in `project-management/reports/*.md`; manifest spec; acquisition reports.
- Expected `payload-manifest.json` — **absent**.

---

## 2. Integrity and provenance table

| Artifact (relative path) | Size | SHA-256 (prefix) | Version / publisher | Arch | Signature | Hash record match | Provenance | Redistribution |
|---|---:|---|---|---|---|---|---|---|
| `...POC/php/php.exe` (8.4.24) | 182,272 | `6B2E00F0…` | PHP 8.4.24 CLI, The PHP Group | x64 | Unsigned | No record in repo | POC README cites windows.php.net; target 8.4.28 absent | license text present; legal review open → NOT VERIFIED |
| `...POC2/5/6/7/php/php.exe` (8.4.27) | 183,296 | `C40F0E55…` | PHP 8.4.27 CLI | x64 | Unsigned | No record | POC only | NOT VERIFIED |
| `...POC/mariadb/bin/mysqld.exe` (10.4.32) | 16,664,488 | `EE6380DB…` | 10.4.32.0 | x64 | **Valid** — MariaDB Corporation Ab | No record | Wrong version; source explicitly refuses 10.4.x | GPLv2 texts present; legal review open |
| `...POC3/6/7/mariadb/bin/mysqld.exe` (10.11.20) | 13,312 | `A5AFB817…` | 10.11.20.0 | x64 | Unsigned | Matches reports (server binary x64) | POC shim; identical to `mariadbd.exe` | legal review open |
| `...POC3/6/7/mariadb/bin/mariadb-install-db.exe` | 4,271,104 | `736EF1E3…7AC4` | 10.11.20.0 | x64 | Unsigned | **Exact match** to `mariadb_init.rs:31-33` constant and ≥10 reports | Official 10.11.20 archive; acquisition hash matched vendor `sha256sums.txt` | GPLv2 notices; legal review open |
| `...POC3/6/7/mariadb/bin/mysqldump.exe` | 4,792,320 | `5591B03D…` | 10.11.20.0 | x64 | Unsigned | No record | POC; relevant to backup wiring | NOT VERIFIED |
| `worker/.venv/Scripts/python.exe` | 255,200 | `9B7BFFC2…` | Python 3.14.7, PSF | x64 | **Valid** — Python Software Foundation | No record | Dev venv, wrong version vs 3.12 target | PSF license present in POC4; obligations not verified |
| `...POC4/python/python.exe` | 105,832 | `805FD296…` | Python 3.12.9, PSF | x64 | **Valid**, PSF | No record | POC; target is 3.12.10 | NOT VERIFIED |
| `...POC4/6/7/venv/Scripts/python.exe` | 275,176 | `3638CD6A…` | Python 3.12.9, PSF | x64 | **Valid**, PSF | No record | POC venv | NOT VERIFIED |
| `worker/.venv/Scripts/playwright.exe` | 108,367 | `1A7A5431…` | no VersionInfo | x64 | Unsigned | No record | Playwright 1.65.2 wrapper (dev drift) | Apache-2.0 license in POC7 dist-info (1.47.0), not this binary |
| `...POC7/venv/Scripts/playwright.exe` | 108,403 | `85D6FC21…` | no VersionInfo | x64 | Unsigned | No record | Matches pinned 1.47.0 POC venv | notice assembly pending |
| `src-tauri/target/release/appmate-shell.exe` | 8,968,192 | `D9070304…` | ApplyMate 0.1.0 | x64 | Unsigned | **Exact match** to recorded build baselines | First-party source build; mtime 2026-11-27 | code signing NOT VERIFIED |
| `runtime-manager/target/release/appmate-runtime-manager.exe` | 4,300,800 | `40E86698…` | no VersionInfo | x64 | Unsigned | **Exact match** to accepted Phase 2 hash | First-party, but source changed 2026-12-03/04 → stale | code signing NOT VERIFIED |
| `runtime-manager/target/release/ApplyMate.RuntimeManager.exe` | 253,440 | `34171755…` | no VersionInfo | x64 | Unsigned | **No record** | Provenance **NOT VERIFIED**; old 2026-11-18 artifact | NOT VERIFIED |
| `installer/ApplyMate-0.1.0-Setup.exe` | 206,111,016 | `7287A2A5…` | no VersionInfo | x86 (NSIS stub) | Unsigned | **Exact match** to report hash | Stale payload (2026-11-27) | NOT VERIFIED |
| `installer/ApplyMate-0.1.0-Setup-UserTest.exe` | 206,148,058 | `8360E725…` | no VersionInfo | x86 | Unsigned | Matches report record | Stale test payload | NOT VERIFIED |

---

## 3. Signature posture

- **Valid signatures:** MariaDB 10.4.32 `mysqld.exe`/`mysqldump.exe` (MariaDB Corporation Ab), Python `python.exe`/`pythonw.exe` (PSF).
- **Unsigned:** all PHP POC binaries, MariaDB 10.11.20 binaries, Playwright wrappers, both Rust first-party binaries, both setup EXEs.
- Unsigned first-party binaries are not an integrity failure per se because hashes match recorded reports, but **code-signing readiness is NOT VERIFIED**.

---

## 4. Source and license verification

- Acquisition records outside the repo (target `C:\ApplyMate-Integration-Test`, not accessible in this audit) report vendor checksum matches for MariaDB archive `aad30008…`, PHP archive `59ccaa09…`, Python archive `156c7eea…`. Chromium r1134 archive `df4985…` has **no vendor-published digest** → payload manifest `source_evidence` FAIL.
- License texts present in POC trees: PHP License 3.01, MariaDB GPLv2 + THIRDPARTY (BSD notices), Python PSF, Playwright Apache-2.0.
- No assembled `legal/` notices; `ApplyMate-Runtime-Payload-Architecture.md:175,193,226-238` and `phase-6.12C-R3C-specification.md:576-579` leave notice assembly and legal review O-L1 open.
- No `ACQUISITION-MANIFEST.md` copy exists inside the repo.

---

## 5. Manifest status

`payload-manifest.json` absent. Only a specification exists; the in-repo `scripts/spa-checksum.mjs` covers SPA files only. Actual generator/verifier scripts live in an external acceptance directory and are not tracked. Therefore no in-repo reproducible integrity gate exists.

---

## 6. Risk assessment

- CRITICAL: production payload binaries absent; available POC versions differ from required versions.
- HIGH: Chromium vendor digest absent; WebView2 binary absent; code signing absent; stale installers.
- MEDIUM: license notices not assembled; several binaries unsigned; one helper EXE with unknown provenance.

## 7. Unverified items

No signature verification was bypassed; no external acquisition directory was accessed; no binary was executed; no personal or protected folders were searched.

## 8. Recommended action

Acquire approved exact-version binaries from official sources; record SHA-256 and vendor digests; verify signatures; assemble license notices; regenerate installer from current source with a manifest gate; obtain owner code-signing approval.

**Gate verdict:** `FAIL` — external binary provenance/integrity evidence is incomplete for production.
