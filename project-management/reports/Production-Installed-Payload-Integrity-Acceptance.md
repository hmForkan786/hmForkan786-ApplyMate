# Production — Installed Payload Integrity (Stage E)

Date: 2026-11-29
Install root: `<root>\install-msvc`
Manifest: `<root>\install-msvc\payload-manifest.json`

## Method

`evidence\verify_installed_payload.py` (new, read-only) walks the manifest
component inventory, re-hashes every declared file with SHA-256, compares size
and digest, recomputes the canonical aggregate

```
sha256( "".join(sorted(f"{path}:{size}:{sha256}\n")) )
```

and lists files present on disk but not declared. Installer-generated files
(`version.txt`, `Uninstall.exe`, `payload-manifest.json`) are reported separately
because the installer legitimately adds them.

The verifier was first self-checked against the qualified payload itself
(`evidence\selfcheck-payload-verifier.json`) — 8,973/8,973 verified, aggregate
matched — before being used as acceptance evidence.

## Result

```
declared_file_count: 8973
verified_file_count: 8973
missing: []
mismatched: []
extra_files_excluding_installer_generated: []
installer_generated_present: ["Uninstall.exe", "payload-manifest.json", "version.txt"]
manifest_aggregate_sha256: 93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50
recomputed_aggregate_sha256: 93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50
aggregate_matches: true
result: PASS
```

Evidence: `evidence\installed-payload-verification.json`.

## Component coverage

All 11 manifest components were verified by hash, including:

| Component | Files |
|---|---|
| shell (`ApplyMate.exe`) | 1 |
| runtime-manager (`ApplyMate.RuntimeManager.exe`) | 1 |
| MariaDB 10.11.20 | 611 |
| PHP 8.4.28 | 26 |
| Python 3.12 | 1,012 |
| Chromium r1134 assets | 88 |
| Laravel backend | 7,189 |
| SPA build | 28 |
| Python worker | 5 |
| legal notices | 9 |
| config templates | 3 |

## Key artifact hashes

| Artifact | SHA-256 |
|---|---|
| `ApplyMate.exe` | `d907030410c6fa7a90cec469baf46b257307b908ff0fb03f8ead915fcac1c474` |
| `ApplyMate.RuntimeManager.exe` | `c97b4437db6ffcfb1728d32060a69a2264ea16b5b75309c5939eb8456241645e` |
| MariaDB `mysqld.exe` (installed) | matches manifest entry (verified in loop) |
| PHP `php.exe` (installed) | matches manifest entry (verified in loop) |
| Python `python.exe` (installed) | matches manifest entry (verified in loop) |

## Missing / unexpected files

None. The only files outside the manifest are the three installer-generated ones,
which are expected by the NSIS script.

## Note on component availability vs function

File presence and hash equality prove packaging integrity only. Functional
behaviour of MariaDB, PHP, the worker and the queue is covered by Stage F and
Stage G; nothing in this stage is claimed to be operational merely because the
files exist.

## Verdict

**PASS** — installed payload is complete, unmodified and hash-identical to the
qualified manifest.
