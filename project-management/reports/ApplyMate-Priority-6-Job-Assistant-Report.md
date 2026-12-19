# ApplyMate Priority 6 — Job Assistant / Job Source Discovery Report

**Date:** 2026-12-06
**Status:** Implemented and verified in the authoritative trees. Live external integrations remain owner-gated.
**Git state:** no staging, no commit, no push. All changes remain uncommitted in the working tree.

## 1. Scope and preservation

Work was confined to the authoritative trees: `backend/`, `frontend/`, `worker/`. The root
legacy trees, protected runtime identities, `.env` files, global configuration, port 3306
and port 8000 were not touched. Existing admin page `frontend/src/pages/JobSources.vue`
and its admin routes were left intact; the new user-scoped library uses a distinct
`/api/v1/job-source-library` prefix and `/job-source-library/*` views.

## 2. Delivered milestones

### Milestone 1 — Schema and isolated migration verification
- `backend/database/migrations/2026_12_06_000003_create_job_source_library.php`:
  user-scoped source-library columns on `job_sources`, plus `source_import_rows`,
  `source_discovery_results`, `source_integrations`, `source_adapter_versions`,
  `source_sync_runs`, `source_health_checks` and immutable `job_source_provenances`.
  All additions are guarded by `hasColumn`/`hasTable` checks and the migration is reversible.
- Earlier Priority 6 migrations `000001` (career profile extensions) and `000002`
  (job analysis/dedup) were corrected so foreign keys are dropped before their
  indexes/columns on MariaDB rollback.
- Verified on a **fresh isolated MariaDB 10.11.20 on port 3318** in a new temp root
  (`%LOCALAPPDATA%\Temp\opencode\ApplyMate-P6-Isolated`, not the protected P5.1 root):
  `migrate` → `migrate:rollback --step=3` → `migrate` all exited 0 (verified twice,
  including after the final adapter-version column). Spawned PIDs 1192 and 12040 were
  identity-verified, stopped, and port 3318 was confirmed free afterwards.
  Ports 3306/8000 were never connected to or modified.

### Milestone 2 — SSRF-safe validation and worker bridge
- `app/Services/SourceValidationService.php`: scheme allowlist, host/IP blocklist
  (loopback, private, link-local, cloud metadata, internal names), DNS resolution
  with pinning for the real socket, redirect revalidation (max 3 hops), TLS verify,
  connect/read timeouts, 2 MB body cap, robots.txt fetch/parse with `Disallow`/`Allow`
  and `Crawl-delay` evaluation for the `ApplyMate`/`*` agent, and metadata/relevance
  extraction. Disallowed paths fail validation. Feed/page extraction is capped at 5 MB.
- `worker/source_extract.py` + `worker/main.py` `POST /source-extract`: HMAC-SHA256
  signing over `timestamp\nnonce\nbody`, ±120 s timestamp window, bounded nonce
  replay cache, 2 MB body cap, safe selector subset, no browser/network/code execution.
- `app/Services/SourceWorkerBridgeService.php`: canonical JSON payload, HMAC headers,
  HTTPS-or-loopback endpoint gate, strict timeouts, fail-closed defaults
  (`SOURCE_WORKER_URL` and `SOURCE_WORKER_SECRET` must be owner-configured).
  `SourceHealthService` uses the bridge only when explicitly requested via `use_worker`.

### Milestone 3 — Excel/CSV import, templates, manual entry
- `app/Services/SourceImportService.php`: strict MIME/extension and 10 MB checks,
  zip-bomb bound for XLSX, sheet selection, dynamic header aliases plus manual mapping,
  URL canonicalization (HTTPS preference, `utm_*` stripping, hostname normalization),
  formula-injection neutralization, in-file and existing-source duplicate detection,
  three-way preview with exact row numbers, explicit `IMPORT` confirmation, CSV/XLSX
  report generation, and downloadable CSV/XLSX sample templates.
- Imported sources always start `PENDING_REVIEW`; nothing is enabled or crawled.
- Manual entry validates before saving and stores only user-owned metadata.

### Milestone 4 — Web discovery and AI structure analysis
- `SourceDiscoveryService` with `SearchProvider` interface, `HttpSearchProvider`
  (HTTPS-only, owner-configured endpoint) and an explicitly labeled local fixture
  provider. Records require evidence URLs; no URL is invented from model memory.
- `SourceStructureAnalyzerService`: deterministic DOM/JSON-LD/RSS analysis first;
  AI suggestion is opt-in (`ALLOW_AI_ANALYSIS`), receives only a redacted/bounded
  DOM skeleton, is capped, and produces strictly typed JSON adapter specs.
- `SourceAdapterSpecValidator`: fixed JSON Schema subset, executable-code/scheme/selector
  rejection, CSS-subset-to-XPath fixture extraction, URL safety, normalization and
  dedup checks, plus explicit approval with fixture re-validation.

### Milestone 5 — Adapter registry, lifecycle, scheduling, provenance
- `SourceAdapterRegistry` allows only the four declared methods and rejects dynamic code.
- `SourceIntegrationManager` enforces the exact state machine and all seven
  connection gates before `CONNECTED`.
- `SourceSyncService` uses a distributed cache lock, applies only approved **and enabled**
  adapter versions for HTML extraction, creates immutable provenance with evidence
  hashes, and keeps collected jobs when a source is disabled/deleted.
- A fixed `source_categories` lookup table was intentionally not added: categories are
  normalized user tags on `job_sources`, keeping the library open-ended rather than
  limited to a predefined list of boards.
- `SourceScheduleService` enforces a >= 6 hour floor, pause/resume/disable.

### Milestone 6 — UI and test suite
- `frontend/src/services/jobSources.ts` plus 11 views under `frontend/src/pages/sources/`:
  dashboard, library, import, discover, add, details, integration, test, sync history,
  health, adapters. Routes and one sidebar entry were added; all metrics come from the API.
- PHPUnit coverage: `backend/tests/Feature/P6/JobAssistantTest.php`,
  `JobSourceLibraryTest.php`, `SourceAnalyzerTest.php`, `SourceWorkerBridgeTest.php`.
- Python `unittest` coverage: `worker/tests/test_source_extract.py`.

## 3. Verification results

| Check | Result |
|---|---|
| P6 focused PHPUnit suite | 17 tests, 90 assertions, OK |
| Full backend PHPUnit suite | 473 tests, 2649 assertions, 9 skipped, no failures |
| Worker `python -m unittest discover -s tests` (worker venv) | 48 tests, OK |
| Frontend `npm run build` (`vue-tsc -b && vite build`) | passed; all 11 new views emitted |
| Isolated MariaDB 3318 migrate / rollback / re-migrate | all exit 0 |
| Isolated PIDs 1192 and 12040 stopped; port 3318 free | confirmed |

All PHP files were syntax-checked with opcache disabled (`php -d opcache.enable_cli=0 -l`).
Tests use mocked AI responses, synthetic tokens and isolated fixtures only.

## 4. Fail-closed boundaries and remaining owner inputs

- No live Gmail/OpenRouter/OpenAI/Chromium/browser actions were performed.
- No OpenRouter key was read, printed, rotated or sent anywhere.
- AI tests used mocked responses; no private profile/job data was sent to AI.
- The search provider defaults to a labeled fixture; a real provider requires an
  owner-configured HTTPS endpoint and is reported as non-live until configured.
- The Python bridge and AI structure analyzer require explicit owner configuration/consent.
- Production installer signing, WebView2, Chromium D-06/D-07, redistribution notices
  D-09 and production signing D-11 remain blocked by external release inputs.

## 5. Conclusion

Priority 6 is implemented across backend, worker and frontend with deterministic-first
parsing, strict SSRF/security gates, explicit consent and confirmation flows, and real
automated coverage. No architecture was rebuilt, no accepted Priority 1–5 work was
reopened, and no external live integration was activated.
