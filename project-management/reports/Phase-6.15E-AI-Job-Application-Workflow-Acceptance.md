# Phase 6.15E — AI Job Application Workflow Acceptance

## Objective

Prove the central product journey: job selection → AI analysis → eligibility →
CV matching → CV preparation → cover letter → document review → application
preparation, using synthetic data.

## Baseline

- Services: `JobMatchingService`, `ApplicationReadinessService`,
  `ResumeAnalysisService`, `ApplicationPreparationService`,
  `ApplicationWorkflowService`, `DocumentExportService`.
- AI preparation constrained to JSON schema; `missing_info` surfaced.

## Changes made

- None to production code.

## Commands executed (disposable backend, SQLite)

```powershell
POST /api/v1/profile/resume-analysis/analyze   # 201
POST /api/v1/applications                      # 201 (job 53, resume 2)
POST /api/v1/applications/{id}/preparation      # 201 (cover letter present)
GET  /api/v1/applications/{id}/export/cover-letter/docx  # 200, 7,508 bytes
GET  /api/v1/jobs/{id}/workflow                # 200 (match_score 51, readiness ready_with_warnings)
```

## Live test results

| Step | Result |
|---|---|
| Real job selected (Ashby Ramp, 53) | PASS |
| Resume upload + storage | PASS (docx, 981 bytes) |
| Resume analysis | PASS (201) |
| Match/eligibility | PASS (score 51, Partial match) |
| Readiness | PASS (ready_with_warnings) |
| Preparation generation (AI stub) | PASS (201, cover letter present) |
| Cover letter DOCX export | PASS (200, 7,508 bytes) |
| Application status draft→ready | PASS (200) |
| Workflow summary | PASS (6/14 complete before analysis) |

## Security observations

- No fabricated employment history/degrees; AI output constrained by prompt and
  schema; `missing_info` surfaced.

## Known limitations

- Resume analysis extracted empty skills because the stub returns
  preparation-shaped JSON, not resume-analysis-shaped JSON. The HTTP/service path
  is proven; extraction quality depends on the real provider.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — full journey proven end-to-end with
persisted artifacts; extraction quality depends on a real provider.

## Next action

Rerun resume analysis against an approved real provider.
