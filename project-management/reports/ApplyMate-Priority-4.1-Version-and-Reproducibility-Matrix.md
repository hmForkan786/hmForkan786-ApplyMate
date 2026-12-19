# ApplyMate Priority 4.1 — Version and Reproducibility Matrix

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** 249 dirty entries (88 modified tracked, 161 untracked), 0 staged, ~12.55 GB free.
**Mode:** Read-only. No builds, installs, package manager runs or writes.

---

## 1. Files inspected

`backend/composer.json|lock`, root `composer.json|lock`, `frontend/package.json|package-lock.json`, root `package.json|package-lock.json`, `src-tauri/Cargo.toml|Cargo.lock|tauri.conf.json`, `runtime-manager/Cargo.toml|Cargo.lock`, `worker/requirements.txt`, `worker/.venv/pyvenv.cfg` + dist-info, `runtime-manager/src/{php_config.rs,python_config.rs,mariadb_bootstrap.rs,mariadb_init.rs,port_alloc.rs}`, `installer/*.nsi|iss`, `backend/config/app.php`, and payload/acceptance reports.

---

## 2. Version and compatibility matrix

Legend: **Req** = project source requirement, **Dev** = local/dev detected, **Payload** = version documented in external payload acceptance, **Avail** = payload artifact present in repo.

| Component | Req (source) | Dev detected | Payload version | Avail | Status |
|---|---|---|---|---|---|
| Windows | Win 11 x64 baseline / WebView2 min deferred (`Stage-3D-2…:47,182,199`) | Windows 10 Pro 26H2 build 26300.9974 | N/A | N/A | OPEN — approved baseline not set; dev host below target |
| Tauri | `tauri 2.12`, `tauri-build 2.7`, product `0.1.0`, `bundle.active=false` (`Cargo.toml:6,14,17`; `tauri.conf.json:4,17`) | lock: 2.12.6 / 2.7.5 | shell 0.1.0, hash `D9070304…` | Yes (stale binary) | PARTIAL — lock untracked, bundling disabled |
| Rust | `rust-version = 1.90` both crates | rustc/cargo 1.100.0 | compiled into EXEs | Yes | OK with drift |
| PHP | `^8.2`; packaged target 8.4 (`php_config.rs:16-21`, 16 extensions) | XAMPP PHP 8.4.24 (excluded) | 8.4.28 TS VS17 x64, hash `59ccaa09…` | No in repo | PINNED externally; payload absent |
| Laravel | `^12.0` | v12.72.0 (both trees) | 12.72.0 | Yes in vendor | OK / PINNED |
| Composer deps | backend 86 prod + 35 dev; root 78 prod + 35 dev | sanctum 4.4.0, dompdf 3.1.6, phpword 1.1.0, pdfparser 2.13.1 | production-only from backend lock | partial vendor | OK but dual-root drift (NEW-3) |
| Node.js | no `engines` pin | v24.19.0, npm 11.17.0 | build-time only | N/A | UNPINNED at source |
| Vue | `^3.5.45` | 3.5.45; vite 6.4.6; vue-router 4.6.5 (frontend lock) vs 4.6.4 (root lock) | bundled SPA 0.1.0 | Yes build present | PINNED; frontend lock MODIFIED |
| MariaDB | exact `10.11.20-MariaDB`, initializer hash `736EF1E3…7AC4`, port 3313 | XAMPP 10.4.32 (refused) | 10.11.20, archive hash `aad30008…` | No in repo | PINNED externally; payload absent |
| Python | min/target 3.12 (`python_config.rs:16-19`), 6 exact pins | 3.14.7; pyvenv drift (all 6 pins mismatch) | 3.12.10 embeddable, hash `156c7eea…` | No in repo | DEV DRIFT / payload pinned |
| Playwright | `==1.47.0` | 1.65.2 | 1.47.0 | wheel in POC only | DEV DRIFT |
| Chromium | r1134 / 129.0.6668.29 (`Stage-3D-2…:38`) | local caches 1134/1234/1255 | r1134, local hash `df4985…`, no vendor digest | No in repo | BLOCKED — source_evidence FAIL |
| WebView2 | Evergreen; min build O-B3 / offline O-B2 open | 158.0.4370.45 installed | none; external prerequisite | No | BLOCKED — dependencies FAIL |
| NSIS | selected (`Stage-3D-2…:19`), `APPVERSION 0.1.0` | NSIS 3.13 folder present | setup EXE, hash `7287A2A5…` | Yes (stale) | OK with limitations (no upgrade/rollback test) |

---

## 3. Lockfile / Git status

| Lockfile | Git state | Note |
|---|---|---|
| `composer.lock` (root) | tracked, clean | 78 prod / 35 dev |
| `backend/composer.lock` | tracked, clean | 86 prod / 35 dev; authoritative |
| `package-lock.json` (root) | tracked, clean | vue-router 4.6.4 |
| `frontend/package-lock.json` | tracked, MODIFIED | adds `@tauri-apps/api` 2.12.5; clean HEAD lacks it |
| `src-tauri/Cargo.lock` | UNTRACKED | exact Tauri/tauri-build resolution; 109,765 B |
| `runtime-manager/Cargo.lock` | UNTRACKED | exact mysql 28.0.4, ureq 3.1.4, windows-sys 0.61.2; 26,705 B |
| `worker/requirements.txt` | tracked, clean | 6 direct `==` pins only |
| Python transitive lock / hash manifest | ABSENT | no `uv.lock`, `poetry.lock`, `Pipfile.lock`, constraints file |
| `.gitmodules` / LFS | absent | no external source mechanism |

---

## 4. Reproducibility assessment

1. **Source dependencies pinned?** Partially. Composer/npm have tracked locks (one npm lock dirty), but dual roots with divergent versions. Both Rust locks exist but are untracked. Python has direct pins only, no transitive lock/hashes. External binaries are not vendored.
2. **All required source in Git?** No — installer, shell, helper, worker helpers and many backend/frontend files untracked.
3. **External payloads identified?** Versions and some hashes exist in reports, but not in tracked code; Chromium lacks vendor digest; WebView2 unresolved.
4. **Hardcoded paths?** Yes in `ApplyMate-UserTest.nsi:13-19` (acceptance payload path); production `ApplyMate.nsi` is parameterized. `.iss:61` embeds an absolute report path. POC scripts hardcode `C:\xampp\mysql\...`.
5. **Can an allowlist be defined?** Yes — see packaging audit; not yet implemented.
6. **Can a hash manifest be generated reproducibly?** Not from a clean checkout. Generator/validator live outside the repo; `scripts/spa-checksum.mjs` is SPA-only; only MariaDB initializer hash is in tracked source (`mariadb_init.rs`).
7. **Can output be separated from user data?** Yes by design (`install_layout.rs`, `%APPDATA%` separation), but no in-repo pipeline enforces it.
8. **Can inputs be audited before packaging?** Partially — reports and POC hashes exist, but no tracked manifest gate.

---

## 5. Blockers ranked

1. CRITICAL — both Rust `Cargo.lock` files untracked; shell/helper/installer sources untracked.
2. CRITICAL — Chromium vendor SHA-256 absent (payload `source_evidence` FAIL).
3. CRITICAL — WebView2 min build/offline strategy open (`dependencies` FAIL).
4. HIGH — Python dev venv violates all direct pins; no transitive lock.
5. HIGH — payload generator/verifier external and machine-specific; no in-repo manifest.
6. HIGH — `frontend/package-lock.json` dirty; two Composer/npm roots with divergent pins.
7. MEDIUM — Node.js/npm unpinned; Tauri bundling disabled.
8. MEDIUM — earlier source-vs-packaged shell hash mismatch required later re-qualification; provenance is report-based.
9. MEDIUM — 88 modified tracked files undermine traceability.
10. OPEN — signing (O-J1), legal (O-L1), updater (NEW-1), data removal (NEW-2), NSIS upgrade/rollback untested.

---

## 6. Risk assessment

- CRITICAL: reproducibility failure from clean checkout; external payload gates failing.
- HIGH: version drift in Python/dev tools; dual-root divergence; untracked locks.
- MEDIUM: unpinned Node, disabled Tauri bundling, report-based provenance.

## 7. Unverified items

No builds executed, no package installs, no WebView2/Windows target testing, no external acquisition directory accessed, no protected paths touched.

## 8. Recommended action

Version all required sources and lockfiles; pin Node; decide dual-root canonicalization; acquire approved payloads with vendor digests; bring manifest generation into the repo; resolve WebView2 and Chromium evidence gates.

**Gate verdict:** `FAIL` — dependencies are partly pinned but the build is not reproducible from a clean checkout.
