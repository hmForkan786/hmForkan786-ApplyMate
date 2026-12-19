# Phase 6.12 — Production Runtime Payload Gates Acceptance

## Objective

Resolve or explicitly document the two outstanding Production Runtime Payload gates: Chromium integrity and WebView2 version/policy.

## Scope

- Existing payload: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03`
- Existing payload report: `project-management/reports/ApplyMate-Production-Runtime-Payload-Build-Acceptance.md`
- No payload overwrite.

## Chromium Integrity Gate

- Component: `chromium`, version `r1134 (129.0.6668.29)`.
- Source: official Playwright 1.47.0 CDN URL.
- Official Playwright `browsers.json` pins revision `1134` and browser version `129.0.6668.29`.
- Staged local SHA-256: `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519`.
- Vendor-published SHA-256: not available. Official `.sha256` endpoints returned HTTP 400; Playwright issue 39559 documents the lack of checksums in browser manifests.
- A locally generated SHA-256 proves file identity only, not trusted provenance.

**Chromium Integrity Gate verdict:** `BLOCKED`

## WebView2 Version and Policy Gate

- Approved model: Evergreen Runtime.
- Policy: detect WebView2 registration/version before use; if absent or incompatible, block with a non-secret diagnostic; do not silently assume availability.
- Online deployment may use the official Evergreen Bootstrapper; offline deployment may use the official Standalone Installer.
- Exact minimum build remains an owner decision; Tauri configuration does not currently pin `minimumWebview2Version`.
- No system-wide WebView2 installation or modification was performed.

**WebView2 Version and Policy Gate verdict:** `PASS WITH ACCEPTED LIMITATIONS`

## Payload acceptance

The overall payload remains not fully release-ready because the Chromium integrity gate is blocked.

## Final verdict

`PASS WITH ACCEPTED LIMITATIONS`
