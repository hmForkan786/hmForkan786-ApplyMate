# Phase 6.15G — Security, Reliability & Performance Acceptance

## Objective

Verify security, reliability and performance of the integrated desktop product.

## Baseline

- Phase 6.14 remediation formally closed (160/160 live checks). No rebuild.
- Security middleware: Sanctum + `admin` middleware on admin routes.

## Changes made

- None to production code.

## Commands executed (disposable backend)

```powershell
GET  /api/v1/applications/{id} as attacker  # 403
GET  /api/v1/job-sources as non-admin       # 403
POST /api/v1/backups + verify               # 201 + verified
```

## Live test results

### Security

| Check | Result |
|---|---|
| Cross-user application access | PASS (403) |
| Non-admin admin route access | PASS (403) |
| Bad-extension resume upload | NOT TESTED live (covered by backend tests) |
| SSRF/URL safety | IMPLEMENTED (existing tests) |

### Reliability

| Check | Result |
|---|---|
| Backend health after disposable DB | PASS |
| Worker unconfigured failure reported honestly | PASS |
| Preparation failure path (invalid AI JSON) | IMPLEMENTED (existing tests) |

### Performance (measured)

| Operation | Duration / Size | Environment |
|---|---|---|
| Health endpoint | 200 (instant) | PHP 8.4, SQLite, local |
| Greenhouse import (767 jobs) | 13,089 ms | network + SQLite |
| Ashby import (183 jobs) | 3,215 ms | network + SQLite |
| Workable import (0 jobs) | 1,009 ms | network + SQLite |
| Resume analysis | 138 ms | AI stub |
| Cover letter DOCX export | 7,508 bytes | local |
| Backup archive | 306,977 bytes | SQLite + files |
| Desktop shell launch to window | ~6 s | prebuilt exe |

Hardware: Intel UHD 630, Windows 11 Pro. No NVIDIA GPU present (contrary to
earlier assumption). No VRAM measurement available.

### Backup/restore/update compatibility

- Phase 6.14 suites remain green (305 backend tests). No regression introduced.
- Disposable backup created and verified (SHA-256 manifest).

## Known limitations

- Upload validation not re-run live.
- No before/after performance baseline exists for comparison.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — isolation and admin gating proven live;
timings recorded; no regression.

## Next action

Add an automated cross-user isolation test if not already present; rerun on
target hardware for VRAM claims.
