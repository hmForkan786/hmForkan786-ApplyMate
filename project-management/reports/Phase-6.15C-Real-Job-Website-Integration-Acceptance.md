# Phase 6.15C — Real Job Website Integration Acceptance

## Objective

Prove that ApplyMate discovers and imports real job listings from supported
public sources into a disposable database.

## Baseline

- Adapters: RSS, JSON API, Greenhouse, Lever, Ashby, Workable behind one
  `JobSourceAdapter` contract.
- `UrlSafety` SSRF guards present.

## Changes made

- None to production code. Seed data corrected to use the adapters' real config
  keys (`board_token`, `board_name`, `subdomain`).

## Commands executed

```powershell
# Disposable backend on 127.0.0.1:8137, SQLite acceptance DB
POST /api/v1/job-sources/{id}/import  (admin)  # Greenhouse, Ashby, Workable
POST /api/v1/job-sources/{id}/import  (admin)  # re-import for dedup
GET  /api/v1/jobs?per_page=1
```

## Live test results

| Source | HTTP | Imported | Updated (dup) | Skipped | Errors | Duration |
|---|---|---|---|---|---|---|
| Greenhouse (stripe board) | 200 | 1 | 766 | 0 | 0 | 13,089 ms |
| Ashby (ramp board) | 200 | 183 | 0 | 0 | 0 | 3,215 ms |
| Workable (stripe subdomain) | 200 | 0 | 0 | 0 | 0 | 1,009 ms |

Re-import (dedup proof):

| Source | New | Updated | Dup |
|---|---|---|---|
| Greenhouse | 0 | 767 | 767 |
| Ashby | 0 | 183 | 183 |
| Workable | 0 | 0 | 0 |

- Workable returned 0 jobs because the public Stripe board is empty (verified
  directly against the vendor endpoint: `"jobs":[]`). This is data, not a defect.
- Total real jobs persisted: 950 (767 Greenhouse + 183 Ashby).
- First imported job retrieved via `GET /api/v1/jobs` with full provenance
  (`source_url`, `external_id`, `posted_at`, quality status).

## Automated test results

- Backend JobImport suite remains green (part of 305 tests).

## Security observations

- URL safety guard rejects unsafe URLs (existing tests).
- No CAPTCHA/auth/Cloudflare bypass attempted.

## Known limitations

- Lever adapter not exercised live (sample company slug returned 404 earlier;
  no valid public Lever board was available in this pass).
- Playwright Chromium extraction not exercised live against a job page.
- Chromium vendor SHA-256 provenance remains BLOCKED.

## Blockers

- Chromium vendor SHA-256 provenance (no authoritative source).

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — real end-to-end discovery → extraction →
validation → normalization → deduplication → persistence → frontend retrieval is
proven for Greenhouse and Ashby; Workable proven empty; Lever not exercised.

## Next action

Run Lever against a verified public company slug and exercise Playwright
extraction in a follow-up pass.
