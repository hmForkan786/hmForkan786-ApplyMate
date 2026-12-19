# Prompt 11/20 — MariaDB Runtime Recovery & Qualification

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Acquire and technically qualify the genuine MariaDB Community Server 10.11.20 Windows x64
ZIP from an official MariaDB-controlled source, prove initialization/start/connect/persist/shutdown/
restart in an isolated directory, and add focused qualification tests. No production payload was
changed and no redistribution was authorized.

---

## 1. Baseline and preservation

- Git: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; 315 porcelain entries,
  0 staged, 0 stashes. Nothing was reset, staged, committed or overwritten.
- Existing integration archive unchanged:
  `C:\ApplyMate-Integration-Test\packages\mariadb-10.11.20-winx64.zip` 94,138,206 bytes,
  SHA-256 `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3`.
- Pin: MariaDB **10.11.20**, Windows **x64** ZIP (per
  `installer/manifests/production-payload-qualification.json` and `qualification.py` DESCRIPTORS).
- Decisions: D-04 acquisition not authorized; D-09 redistribution BLOCKED; D-11 signing BLOCKED.
- Files changed in this prompt (see §7); all other source hashes retained.

## 2. Acquisition (official source only)

- Official download page: `https://mariadb.com/downloads/` (redirects to official archive).
- Archive URL: `https://archive.mariadb.org/mariadb-10.11.20/winx64-packages/mariadb-10.11.20-winx64.zip`
- Download start UTC: 2026-12-09T11:40:59Z; end 11:41:49Z (curl.exe, HTTPS, HTTP fail-on-error).
- Isolated working dir: `%TEMP%\opencode\ApplyMate-Prompt11-MariaDB\download-20261209-174059`
  (non-existing child; nothing overwritten).
- Archive: `mariadb-10.11.20-winx64.zip`, **94,138,206 bytes**,
  SHA-256 **`aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3`**.
- Official checksum: `https://archive.mariadb.org/mariadb-10.11.20/winx64-packages/sha256sums.txt`
  lists the identical hash → **checksum match**.
- Detached signatures published: `mariadb-10.11.20-winx64.zip.asc` and `sha256sums.txt.asc`
  (PGP signatures, downloaded as evidence; SHA-256 `431be158…af8ac` and `5a776a53…365c`).
  **GPG tool is not installed, so the signatures were not cryptographically verified.**
- Authenticode: `mariadbd.exe`, `mysqld.exe`, `server.dll` are `NotSigned` (the Windows ZIP
  distribution is not Authenticode-signed; the MSI variant exists but was not downloaded).
- Authenticity limitations are recorded accurately: local SHA-256 matching an official checksum
  file, plus published (unverified) GPG signatures, do not constitute publisher authenticity.

## 3. Runtime validation

- Extracted `mariadb-10.11.20-winx64\bin`:
  - `mariadbd.exe` 13,312 bytes and `mysqld.exe` 13,312 bytes are **official launcher stubs** —
    **correction of the Prompt 08/10 “shim” conclusion**: the server core in official 10.11.20
    Windows ZIPs is `server.dll` (19,980,288 bytes). The prior blocker was based on an
    inaccurate assumption about the official layout.
  - `server.dll` 19,980,288 bytes; `mariadb.exe` 4,793,856; `mariadb-install-db.exe` 4,271,104;
    `mariadb-admin.exe` 1,013,248; `mariadb-dump.exe` 4,792,320 — full utilities present.
  - `COPYING` and `THIRDPARTY` present at package root (license work preserved).
- Version check executed: `mariadbd.exe --version` →
  `Ver 10.11.20-MariaDB for Win64 on AMD64 (MariaDB Server)`, exit 0.

## 4. Isolated database smoke test (all inside the Prompt 11 directory)

| Step | Result | Evidence |
|---|---|---|
| Fresh init | exit **0** | `mariadb-install-db.exe --datadir=<data-df788552>` |
| Dynamic port | **62728** (loopback, free via TcpListener port 0) | run log |
| Server start (no service, non-elevated) | started, PID 12064 | `mariadbd.exe --no-defaults --datadir=… --port=62728 --bind-address=127.0.0.1` |
| Readiness query | `VERSION() = 10.11.20-MariaDB` | `version.out` |
| Create DB/table/row | exit **0** | `CREATE DATABASE p11test; … INSERT … 'applymate-p11'` |
| Read back | `v = applymate-p11` | `read1.out` |
| Graceful shutdown | `mariadb-admin … shutdown` exit **0**; server process exit code **0** | `shutdown1.out` |
| Restart same datadir | started, PID 14568 | second server run |
| Persistence check | row still `applymate-p11` | `read2.out` |
| Final graceful shutdown | shutdown exit **0**; server exit code **0** | `shutdown2.out` |

No service was installed, no elevated process was used, port 3306 and all existing XAMPP/ApplyMate
instances were untouched (`Get-Service` shows no MariaDB/MySQL Windows services).

## 5. Qualification implementation

- `artifact_evidence.py` gained `mariadb_runtime_report()` — exact version, x64 identity,
  required executables and a ≥10 MB `server.dll` check, without treating the official small
  launcher EXE as a defect.
- New `installer/src/tests/test_mariadb_runtime.py`:
  - fail-closed report on an empty directory,
  - real candidate version/x64/server.dll verification,
  - full smoke cycle (init → start → connect → write/read → graceful shutdown → restart →
    persisted read → graceful shutdown) against the actual candidate,
  - package completeness (executables, `server.dll`, `COPYING`, `THIRDPARTY`).
- `qualification.py` and `production-payload-qualification.json` MariaDB `reason` corrected to
  reflect the verified technical state; state remains **BLOCKED**, D-04/D-09/D-11 unchanged.

## 6. Tests and regression

- Full installer suite: `python -m unittest discover -s installer/src/tests -p test_*.py -v` →
  **147 tests, 1 skipped, exit 0 — PASS** (143 prior + 4 new MariaDB tests).
- Production gate: `qualify_payloads.py --check …` → **exit 3**, `eligible=false`, 20 errors
  (mariadb still: state BLOCKED, redistribution not approved, no verified artifact hash,
  signature evidence not valid).
- Unchanged: `qualification.py` pre-edit hash `bba5092f…` (changed only the reason text),
  `test_runtime_artifacts.py` `b6c3d57f…`, existing MariaDB archive hash, Git status.

## 7. Changed files

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/qualification.py` | 16,979 | `7045fa5e107969e970140071da6d27229aca154e3a11f5e365b5ee9c67d44d76` |
| `installer/manifests/production-payload-qualification.json` | 4,725 | `ca2f82c1c5c6111b393c15dad39d9f1daabd3b82651b47ecad8f6d48d30bdcca` |
| `installer/src/packaging/artifact_evidence.py` | 9,038 | `ddb3367c7121a1fcd9185f14e8b61cb35f3ac3f17a54290df7c567a2eb439bf6` |
| `installer/src/tests/test_mariadb_runtime.py` (new) | 6,921 | `ab10050f49c72dbfc9b60a5cd06d6fec3a5f9cc0aff8a253c2e19e40ac0b455d` |

No production payload, runtime artifact, installer output, license conclusion, or existing
database was modified. Prompt 11 evidence (archive, `.asc` signatures, checksum files, extracted
runtime, both data directories, logs) is preserved under
`%TEMP%\opencode\ApplyMate-Prompt11-MariaDB`.

## 8. Final verdict

1. Official package source verified: **PASS** (archive.mariadb.org, HTTPS, official directory)
2. Archive integrity verified: **PASS** (SHA-256 matches official `sha256sums.txt`)
3. Publisher authenticity verified: **LIMITED** (official checksum + published GPG `.asc`, but
   no GPG verifier installed and ZIP binaries are `NotSigned`)
4. MariaDB 10.11.20 binary verified: **PASS** (`mariadbd --version`, `server.dll` core)
5. Windows x64 package completeness: **PASS**
6. Fresh database initialization: **PASS**
7. Local connection and query: **PASS**
8. Data persistence after restart: **PASS**
9. Graceful shutdown: **PASS**
10. Qualification tests: **PASS** (147 tests, 1 skipped, exit 0)

**Overall: `PARTIAL — Functional, but authenticity or licensing evidence remains open.`**

Technical qualification is proven; production inclusion remains blocked by D-04 (acquisition
authorization), D-09 (redistribution/notice approval), D-11 (signing), and missing vendor
signature verification. A successful local smoke test does not authorize production inclusion.
