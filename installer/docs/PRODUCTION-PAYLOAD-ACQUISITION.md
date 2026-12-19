# Production Runtime Payload Acquisition (not authorized in this phase)

No payload was downloaded, installed or integrated. The table below is the exact acquisition request for owner approval.

| Component | Version / variant | Official source | Prior-recorded checksum evidence | Destination | Est. size | Approval required |
|---|---|---|---|---|---|---|
| PHP | 8.4.28 x64 TS VS17 | `https://windows.php.net/download/` | prior acquisition report PHP archive `59ccaa09…` matched vendor `sha256sum.txt` (outside repo) | `installer/payloads/php/` | ~100–200 MB | D-03 acquisition authorization + D-09 redistribution |
| MariaDB | 10.11.20 Windows x64 ZIP | `https://mariadb.com/downloads/` | prior report archive `aad30008…` matched vendor `sha256sums.txt`; initializer hash `736EF1E3…7AC4` pinned in source | `installer/payloads/mariadb/` | ~250–400 MB | D-04 acquisition authorization + D-09 redistribution |
| Python | 3.12.10 embeddable x64 | `https://www.python.org/downloads/windows/` | prior report `156c7eea…` matched `windows-3.12.10.json` | `installer/payloads/python/` | ~60–120 MB | D-05 acquisition authorization + D-09 redistribution |
| Chromium | Playwright r1134 | `https://playwright.dev/docs/browsers` | local archive hash only; **no vendor digest** | `installer/payloads/chromium/` | ~350–450 MB | **D-06 BLOCKED** — do not acquire |
| WebView2 | offline installer | `https://developer.microsoft.com/microsoft-edge/webview2/` | none; Tauri docs cite ~127 MB offline / ~180 MB fixed | `installer/payloads/webview2/` | ~127–180 MB | **D-07 BLOCKED** — do not acquire |

## Qualification result
All five components remain `BLOCKED` in `installer/manifests/production-payload-qualification.json`. Production packaging fails closed before creating a staging directory. The authoritative gate is `python installer\src\packaging\qualify_payloads.py --check installer\manifests\production-payload-qualification.json`; it returns exit 3 and a machine-readable component/blockers report. `installer/build_release.ps1 -Mode production` runs that gate first and exits 3 without any staging.

## Local POC artifacts are not production payloads
- PHP POC binaries: 8.4.24 / 8.4.27 — not 8.4.28; unsigned; no recorded hash.
- MariaDB POC `mysqld.exe`: 10.11.20 but a 13,312-byte shim, unsigned; not a production distribution.
- Python POC: 3.12.9 / dev venv 3.14.7 — not 3.12.10; pins drifted.
- No Chromium or WebView2 binary exists in the repo.

No fake runtime binaries were created and no placeholder was substituted.
