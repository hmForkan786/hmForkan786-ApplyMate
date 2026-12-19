# Phase 6.16C — International Job Discovery & Browser Automation

## Implemented functionality

No duplicate filter layer was created: country, location, remote type,
employment type, salary, sponsorship and publication-date filters already exist
in `JobSearchCriteriaService` and `JobController`. They were inspected and
preserved. Lever live integration was validated against a genuine public board.

## Files changed

Acceptance only; no production code change in this stage.
Evidence scripts under `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase616-20261127-01\evidence\`.

## Tests executed

- Existing backend job-import/discovery regression suites (full suite, below).
- Live Lever import via `JobImportService` against
  `https://api.lever.co/v0/postings/leverdemo`.
- Synthetic Playwright lifecycle + extraction with vendored Chromium.

## Live evidence

| Check | Result |
|---|---|
| Lever first import | 9 jobs imported, 0 errors, 3,220 ms |
| Lever re-import | 0 new, 9 updated/deduplicated, 7,011 ms |
| Total listings in disposable DB | 9 |
| Source health | healthy |
| Chromium launch | PASS |
| Fixture title extraction | PASS (`Synthetic Job Board`) |
| Fixture job extraction | 2 jobs with title/company/location/apply URL |
| Browser clean close | PASS (7,645 ms total) |

Evidence: `evidence/lever-live-import.json`,
`evidence/playwright-fixture-extraction.json`.

## Known limitations

- No live job-site Playwright extraction (only a permitted local fixture).
- Chromium vendor SHA-256 provenance remains BLOCKED.
- No CAPTCHA/auth/Cloudflare bypass attempted.

## Acceptance verdict

**PASS WITH ACCEPTED LIMITATIONS** — real Lever import and dedup proven; browser
lifecycle/extraction proven on a synthetic fixture; live site extraction remains
not tested.

## Next stage

6.16B — AI provider automated acceptance.
