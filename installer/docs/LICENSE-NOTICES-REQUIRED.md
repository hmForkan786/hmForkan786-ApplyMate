# License and Redistribution Notices Required (D-09 BLOCKED)

Redistribution approval is **not granted**. The following notices and obligations must be reviewed and explicitly approved by the owner before any third-party runtime is packaged. No artifact is considered legally cleared by this document.

| Component | Version | License / notices | Redistribution obligations to review | Evidence |
|---|---|---|---|---|
| PHP | 8.4.28 x64 TS VS17 | PHP License 3.01 | Include license text and attribution | POC `php\license.txt` present; notice assembly pending (prior P4.1 audit) |
| MariaDB | 10.11.20 Windows x64 | GPLv2 + THIRDPARTY (includes BSD/CMake notices) | Include `COPYING` and `THIRDPARTY`; assess corresponding-source obligations | POC `mariadb\COPYING`, `THIRDPARTY` present; legal review O-L1 open |
| Python | 3.12.10 embeddable | PSF License | Include PSF license text | POC4 `python\LICENSE.txt` present; embeddable notices must be assembled |
| Playwright / Python packages | 1.47.0 + six pins | Apache-2.0 and per-package licenses | Include dist-info licenses and attribution | POC7 dist-info licenses present; notice assembly pending |
| Chromium | r1134 | BSD-style and third-party notices | D-06 blocks bundle entirely | Vendor digest unavailable in prior audit |
| WebView2 | offline/fixed runtime | Microsoft WebView2 Runtime license | D-07 blocks offline bundle entirely | No payload acquired |

## Required owner decisions
1. Approve or reject redistribution of each third-party runtime above.
2. Approve the exact assembled notice bundle content and destination (`legal/` in production staging).
3. Resolve GPLv2 corresponding-source obligations for MariaDB.
4. Confirm whether Chromium/WebView2 bundling remains prohibited (D-06/D-07).

No notice bundle was approved for a production payload; no artifact was packaged under D-09.

Prompt 10 prepared a **centralized evidence package only**: actual vendor license/notice text is
stored under `legal/runtime/`, with hashes and review status in
`installer/manifests/license-notice-manifest.json`. Presence of notice text is evidence, not
redistribution approval. MariaDB GPLv2 corresponding-source obligations and vendor signature
verification remain unresolved.
