"""Production payload qualification and fail-closed release gate.

A payload is QUALIFIED only when version, architecture, official source,
integrity, signature evidence, license and redistribution status are all
verified. A checksum alone is not qualification.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

QUALIFIED = "QUALIFIED"
UNVERIFIED = "UNVERIFIED"
BLOCKED = "BLOCKED"
REJECTED = "REJECTED"

MANDATORY = ("php", "mariadb", "python")

DESCRIPTORS = {
    "php": {
        "component": "PHP",
        "version": "8.4.28",
        "architecture": "x64",
        "variant": "Thread Safe, VS17",
        "vendor": "The PHP Group",
        "official_source": "https://windows.php.net/download/",
        "license_id": "PHP License 3.01",
        "redistribution": "BLOCKED (D-09)",
        "owner_decision": "D-03 CONDITIONAL — acquisition not authorized",
        "dependencies": ["VC++ 2017+ redistributable", "16 required extensions incl. pdo_mysql"],
        "artifact": None,
        "state": BLOCKED,
        "reason": "No qualified 8.4.28 x64 TS VS17 artifact in project scope; acquisition not authorized.",
    },
    "mariadb": {
        "component": "MariaDB",
        "version": "10.11.20",
        "architecture": "x64",
        "variant": "Windows ZIP distribution",
        "vendor": "MariaDB Corporation Ab",
        "official_source": "https://mariadb.com/downloads/",
        "license_id": "GPLv2 + THIRDPARTY notices",
        "redistribution": "BLOCKED (D-09)",
        "owner_decision": "D-04 CONDITIONAL — acquisition not authorized",
        "dependencies": ["isolated data directory", "application-owned my.ini"],
        "artifact": None,
        "state": BLOCKED,
        "reason": "No qualified 10.11.20 Windows x64 distribution in project scope; POC shim is not production.",
    },
    "python": {
        "component": "Python",
        "version": "3.12.10",
        "architecture": "x64",
        "variant": "Embeddable package",
        "vendor": "Python Software Foundation",
        "official_source": "https://www.python.org/downloads/windows/",
        "license_id": "PSF License",
        "redistribution": "BLOCKED (D-09)",
        "owner_decision": "D-05 CONDITIONAL — acquisition not authorized",
        "dependencies": ["six exact pinned packages", "Playwright 1.47.0"],
        "artifact": None,
        "state": BLOCKED,
        "reason": "No qualified 3.12.10 embeddable artifact in project scope; dev venv is 3.14.7 with drifted pins.",
    },
    "chromium": {
        "component": "Chromium (Playwright r1134)",
        "version": "r1134 / 129.0.6668.29",
        "architecture": "x64",
        "variant": "Playwright browser bundle",
        "vendor": "Playwright project",
        "official_source": "https://playwright.dev/docs/browsers",
        "license_id": "BSD-style notices required",
        "redistribution": "BLOCKED (D-09)",
        "owner_decision": "D-06 BLOCKED — acquisition and bundling prohibited",
        "dependencies": ["Playwright 1.47.0"],
        "artifact": None,
        "state": BLOCKED,
        "reason": "D-06 blocks Chromium acquisition/bundling; vendor digest unavailable in prior audit.",
    },
    "webview2": {
        "component": "WebView2 offline installer",
        "version": "not selected",
        "architecture": "x64",
        "variant": "Offline installer or fixed runtime",
        "vendor": "Microsoft",
        "official_source": "https://developer.microsoft.com/microsoft-edge/webview2/",
        "license_id": "Microsoft WebView2 Runtime license",
        "redistribution": "BLOCKED (D-09)",
        "owner_decision": "D-07 BLOCKED — offline installer and bundling prohibited",
        "dependencies": ["Evergreen detection on target PC"],
        "artifact": None,
        "state": BLOCKED,
        "reason": "D-07 blocks WebView2 download/bundling; fresh-machine support cannot be claimed.",
    },
}


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_manifest(artifacts: dict[str, Path] | None = None) -> dict:
    """Build a production qualification manifest. No artifact is fabricated."""
    artifacts = artifacts or {}
    entries = []
    for key, descriptor in DESCRIPTORS.items():
        item = dict(descriptor)
        item["key"] = key
        path = artifacts.get(key)
        if path and Path(path).is_file():
            item["filename"] = Path(path).name
            item["relative_path"] = str(path).replace("\\", "/")
            item["size"] = Path(path).stat().st_size
            item["sha256"] = _sha256(Path(path))
            item["signature_status"] = "NOT VERIFIED"
        else:
            item["filename"] = None
            item["relative_path"] = None
            item["size"] = None
            item["sha256"] = None
            item["signature_status"] = "NOT VERIFIED"
        entries.append(item)

    return {
        "schema_version": 1,
        "generator": "applymate-production-qualification/1.0",
        "mandatory_components": list(MANDATORY),
        "states": [QUALIFIED, UNVERIFIED, BLOCKED, REJECTED],
        "components": entries,
    }


def write_manifest(path: Path, manifest: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def load_manifest(path: Path) -> dict:
    return json.loads(Path(path).read_text(encoding="utf-8"))


def version_compatible(key: str, detected_version: str) -> bool:
    """Exact pin check: production never silently substitutes a version."""
    descriptor = DESCRIPTORS.get(key)
    return bool(descriptor) and detected_version == descriptor["version"]


def production_gate(manifest: dict, require_optional: bool = True) -> list[str]:
    """Return blocking errors. Empty list means eligible for production packaging."""
    errors: list[str] = []
    by_key = {entry.get("key", entry.get("component")): entry for entry in manifest.get("components", [])}
    required = set(MANDATORY) | ({"chromium", "webview2"} if require_optional else set())

    for key in required:
        entry = by_key.get(key)
        if entry is None:
            errors.append(f"missing component descriptor: {key}")
            continue
        if entry.get("state") != QUALIFIED:
            errors.append(f"{key}: qualification state {entry.get('state')}")
        if entry.get("redistribution", "").startswith("BLOCKED"):
            errors.append(f"{key}: redistribution not approved")
        if not entry.get("sha256"):
            errors.append(f"{key}: no verified artifact hash")
        if entry.get("signature_status") != "VALID":
            errors.append(f"{key}: signature evidence not valid")
    return errors
