# Prompt 13/20 — PHP Runtime & Laravel Backend Qualification

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Technically qualify the existing PHP 8.4.28 Windows x64 TS candidate and run the actual
Laravel backend against an isolated MariaDB 10.11.20 instance. No production payload, XAMPP PHP,
existing archive, database, service or Git state was modified.

## 1. Baseline and preservation

- Git: `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 315 porcelain entries,
  0 staged, 0 stashes.
- Candidate archive unchanged:
  `C:\ApplyMate-Integration-Test\packages\php-8.4.28-Win32-vs17-x64.zip`, 35,555,433 bytes,
  SHA-256 `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999`.
- Pin: **PHP 8.4.28**, Windows **x64**, **Thread Safe (ZTS), VS17**; Laravel `^8.2` / Laravel 12
  in `backend/composer.json`; production extension set from
  `runtime-manager/src/php_config.rs:25-42` and `composer.lock` production requirements.
- Working evidence is preserved under
  `%TEMP%\opencode\ApplyMate-Prompt13-PHP\run-745519bb` (archive copy, checksum file, extracted
  runtime, isolated backend copy, MariaDB data, logs).

## 2. PHP distribution verification

- Official source: `https://windows.php.net/download`; archive URL path
  `https://windows.php.net/downloads/releases/php-8.4.28-Win32-vs17-x64.zip`.
- Official checksum fetched from `https://windows.php.net/downloads/releases/sha256sum.txt`:
  `59ccaa09…9999 *php-8.4.28-Win32-vs17-x64.zip` — **matches** the relocated archive copy.
- `php.exe -n -v` → `PHP 8.4.28 (cli) (built: Nov 18 2026) (ZTS Visual C++ 2022 x64)`, exit 0.
- Authenticode: `php.exe` and `php8ts.dll` are `NotSigned`. No signature verification tool was run.
- Publisher authenticity is therefore **LIMITED** (official HTTPS source + matching official
  SHA-256 publication, no Authenticode publisher proof).

## 3. Extensions and isolated configuration

Isolated `php.ini` in the run directory only (`extension_dir` = extracted `runtime/ext`);
no global ini, PATH, XAMPP settings or user environment were changed.

- `php -v` → 8.4.28; `php --ini` reports the isolated file.
- Required 16 extensions from `runtime-manager/src/php_config.rs` all load:
  `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session,
  tokenizer, xml, zlib, pdo_mysql`.
- Additionally verified: `curl, intl, zip, gd, sodium, phar, xmlwriter, bcmath` (all `yes`).
- PDO drivers: `mysql, sqlite` after enabling `pdo_sqlite` for the PHPUnit in-memory suite.
- Composer (system `composer.phar` executed with the *candidate* PHP):
  `composer check-platform-reqs` → **exit 0** (tail: ext-json/libxml/openssl/pcre/phar/session/
  tokenizer/xml/xmlwriter/zlib and php 8.4.28 all `success`).

An initial `extension=pdo` mistake produced one startup warning and was removed; the final
isolated configuration produced no startup warnings during the successful runs.

## 4. Isolated Laravel runtime test

- Backend copied to the Prompt 13 run directory excluding `.env`, storage runtime contents,
  backups/resumes, SQLite files and compiled bootstrap caches; storage scaffolding recreated.
  Original `backend/` was not used for serving.
- MariaDB (Prompt 11 extracted runtime, read-only): fresh disposable datadir in the run dir,
  dynamic ports (first attempt 55500/55501, successful attempt 56225/56226), bind `127.0.0.1`,
  no service, no elevation, port 3306 untouched.
- Isolated `.env` used `APPLYMATE_ALLOW_LOCAL_DATABASE_FALLBACK=true` (the documented XAMPP/local
  escape hatch in `backend/config/runtime.php:8–9`) and a locally generated isolated `APP_KEY`
  (because `artisan key:generate` bootstraps the app before a first key exists and the pipe
  provider correctly fails closed without one in non-local mode). The key was never printed.
- Migrations: `artisan migrate --force` → final migrations DONE (RBAC seed, career extensions,
  job analysis, job-source library), exit code **0**.
- App-level write/read via Eloquent/DB in the isolated copy:
  `DB=applymate_p13`, `VERSION=10.11.20-MariaDB`, `READ=prompt13@example.invalid`, exit **0**.
- Routes: `artisan route:list --path=api/v1/health` shows
  `GET|HEAD api/v1/health … Api\V1\HealthController`, exit 0.
- HTTP: candidate `php -S 127.0.0.1:<port>` with backend `server.php` →
  `GET /api/v1/health` **200**
  `{"success":true,"app":"ApplyMate","version":"1.0.0","status":"healthy",…}`.
  Server stopped cleanly; MariaDB shutdown exit **0**.

## 5. Backend test suite (candidate PHP, isolated copy)

`phpunit.xml` uses SQLite `:memory:`, array cache/session and sync queue (all DB tests isolated).
No test connected to production, XAMPP, development, MariaDB or any external database.

Final run: **481 tests, 2,692 assertions, 9 skipped, 0 failures, exit 0**.

Transparent intermediate failures (corrected in the isolated environment only, never by weakening
assertions or production code):
1. Missing `pdo_sqlite` in the first isolated ini → driver errors; added the extension.
2. Restrictive isolated `SANCTUM_STATEFUL_DOMAINS` → 401s; restored the documented test origins.
3. One backup test expects the repository-layout POC path; a read-only junction in the isolated
   run root satisfied it, then the full suite passed.

## 6. Qualification implementation

- `artifact_evidence.py` gained `php_runtime_report()` and `REQUIRED_PHP_EXTENSIONS`:
  executes the candidate with its isolated ini, verifies exact version, x64, ZTS, loaded
  extensions and PDO MySQL driver; fails closed when the executable is missing.
- New `installer/src/tests/test_php_runtime.py` (3 tests): fail-closed missing executable,
  real candidate identity/extensions/PDO, isolated ini loading.
- Installer suite: **156 tests, 1 skipped, exit 0 — PASS** (147 prior + 6 Prompt 12 + 3 new;
  Prompt 12 suite re-verified separately).

## 7. Changed files

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/artifact_evidence.py` | 16,160 | `ffe82a41f2f7db8a0ec43815aa5618bd9ba3e8ee2e470ee98e9337fd25260e33` |
| `installer/src/tests/test_php_runtime.py` (new) | 10,416 | `00fe1d132da58591daca296d54e077a3e560b6deee5d75721edfa7b94809c504` |

Unchanged: `qualification.py` (`7045fa5e…`), production qualification JSON (`ca2f82c1…`),
`composer.json`/`composer.lock`/`phpunit.xml`, Python/MariaDB/PHP archives and Prompt 11/12 evidence.
Git: 315 entries, 0 staged, 0 stashes — nothing committed.

## 8. Final verdict

1. Official PHP source: **PASS**
2. Archive integrity: **PASS**
3. Publisher authenticity: **LIMITED**
4. PHP version and architecture: **PASS**
5. PHP CLI startup: **PASS**
6. Required extensions: **PASS**
7. Composer platform compatibility: **PASS**
8. Laravel bootstrap: **PASS**
9. Health endpoint: **PASS**
10. MariaDB PDO integration: **PASS**
11. Isolated migrations and database operations: **PASS**
12. Backend tests: **PASS** (481 tests, 2,692 assertions, 9 skipped, exit 0)

**Overall: `PARTIAL — Functional, but authenticity or packaging evidence remains open.`**

Production inclusion remains blocked by D-03 acquisition authorization, D-09 redistribution
approval, D-11 signing, and missing publisher-signature verification. Technical qualification does
not authorize production distribution.
