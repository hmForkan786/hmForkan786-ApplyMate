"""Production payload qualification and fail-closed release gate.

A payload is QUALIFIED only when version, architecture, official source,
integrity, signature evidence, license and redistribution status are all
verified. A checksum alone is not qualification.
"""
from __future__ import annotations

import hashlib
import json
import re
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
        "reason": "Official 10.11.20 Windows x64 ZIP verified technically (Prompt 11 smoke test); production qualification still blocked by D-04 acquisition authorization, D-09 redistribution approval and missing vendor signature verification.",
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
    if not descriptor:
        return False
    expected = descriptor["version"]
    if key == "chromium" and "/" in expected:
        # The pinned descriptor includes browser version; archives carry the
        # Playwright revision token (rNNNN), which is the authoritative pin.
        revision = expected.split("/")[0].strip()
        return detected_version in (revision, expected)
    return detected_version == expected


def release_trust_blockers(signature_report: dict | None = None,
                           authenticode: dict | None = None,
                           metadata: dict | None = None,
                           notices_complete: bool = False,
                           d11_approved: bool = False,
                           timestamp_required: bool = False) -> list[str]:
    """Fail-closed production release-trust checks.

    A matching SHA-256 is integrity only; publisher authenticity requires an
    authenticated manifest signature and a verified final installer signature.
    """
    signature_report = signature_report or {}
    authenticode = authenticode or {}
    metadata = metadata or {}
    blockers: list[str] = []
    if not d11_approved:
        blockers.append("D-11 signing/production release not approved")
    if signature_report.get("verified") is not True:
        blockers.append("manifest signature not verified")
    if authenticode.get("verified") is not True:
        blockers.append("installer Authenticode signature not verified")
    if authenticode.get("expected_publisher") and authenticode.get("publisher") != authenticode["expected_publisher"]:
        blockers.append("installer publisher identity mismatch")
    if (timestamp_required or authenticode.get("timestamp_required")) and not authenticode.get("timestamp"):
        blockers.append("required trusted timestamp missing")
    if not notices_complete:
        blockers.append("license notices incomplete")
    for field in ("manifest_sha256", "installer_sha256", "manifest_signature_identity",
                  "authenticode_publisher", "authenticode_certificate_fingerprint"):
        if not metadata.get(field) or metadata[field] == "NOT_PROVIDED":
            blockers.append(f"release metadata missing {field}")
    return blockers


def gate_report(manifest: dict, require_optional: bool = True, release_trust: list[str] | None = None) -> dict:
    """Machine-readable production qualification result.

    Every blocker lists the component and the exact unmet condition. No value
    is fabricated and no owner decision is inferred from a checksum alone.
    """
    by_key = {entry.get("key", entry.get("component")): entry for entry in manifest.get("components", [])}
    required = sorted(set(MANDATORY) | ({"chromium", "webview2"} if require_optional else set()))
    components: dict[str, dict] = {}
    errors: list[str] = []
    for key in required:
        blockers: list[str] = []
        entry = by_key.get(key)
        if entry is None:
            blockers.append("missing component descriptor")
        else:
            if entry.get("state") != QUALIFIED:
                blockers.append(f"qualification state {entry.get('state')}")
            if entry.get("redistribution", "").startswith("BLOCKED"):
                blockers.append("redistribution not approved")
            if not entry.get("sha256"):
                blockers.append("no verified artifact hash")
            if entry.get("signature_status") != "VALID":
                blockers.append("signature evidence not valid")
            if entry.get("version") and not version_compatible(key, str(entry["version"])):
                blockers.append("version not compatible with descriptor")
        components[key] = {
            "state": (entry or {}).get("state"),
            "version": (entry or {}).get("version"),
            "redistribution": (entry or {}).get("redistribution"),
            "signature_status": (entry or {}).get("signature_status"),
            "blockers": blockers,
        }
        errors.extend(f"{key}: {blocker}" for blocker in blockers)
    if release_trust:
        errors.extend(f"release_trust: {blocker}" for blocker in release_trust)
    return {
        "schema_version": 1,
        "eligible": not errors,
        "required_components": required,
        "components": components,
        "errors": errors,
    }


def production_gate(manifest: dict, require_optional: bool = True,
                    release_trust: list[str] | None = None) -> list[str]:
    """Return blocking errors. Empty list means eligible for production packaging."""
    return gate_report(manifest, require_optional, release_trust)["errors"]


# Required notice evidence per component. This is a diagnosis aid: presence of
# a notice file never by itself grants redistribution permission (D-09).
REQUIRED_NOTICES = {
    "php": ("license.txt", "LICENSE"),
    "mariadb": ("COPYING", "THIRDPARTY"),
    "python": ("LICENSE.txt", "LICENSE"),
    "chromium": ("NOTICE", "LICENSE"),
    "webview2": ("LICENSE.txt", "THIRD_PARTY_NOTICES.txt"),
}

# Read-only candidates observed in the local integration-test environment.
# These paths are evidence only; no file is downloaded, copied or modified.
LOCAL_CANDIDATES = {
    "php": r"C:\ApplyMate-Integration-Test\packages\php-8.4.28-Win32-vs17-x64.zip",
    "mariadb": r"C:\ApplyMate-Integration-Test\packages\mariadb-10.11.20-winx64.zip",
    "python": r"C:\ApplyMate-Integration-Test\packages\python-3.12.10-embeddable-amd64.zip",
    "chromium": r"C:\ApplyMate-Integration-Test\browser-cache\chromium-win64-r1134.zip",
}


def notice_readiness(component_notice_dirs: dict[str, Path] | None = None) -> dict:
    """Report which required notice files exist. No approval is inferred."""
    component_notice_dirs = component_notice_dirs or {}
    result = {}
    for key, names in REQUIRED_NOTICES.items():
        directory = component_notice_dirs.get(key)
        present = []
        if directory is not None and Path(directory).is_dir():
            for name in names:
                if (Path(directory) / name).is_file():
                    present.append(name)
        result[key] = {
            "required": list(names),
            "present": present,
            "missing": [name for name in names if name not in present],
            "complete": len(present) == len(names),
        }
    return result


def _version_from_name(name: str, key: str) -> str | None:
    """Extract a version token from an official archive name; never fabricate one."""
    if key == "php":
        marker = "php-"
    elif key == "mariadb":
        marker = "mariadb-"
    elif key == "python":
        marker = "python-"
    elif key == "chromium":
        match = re.search(r"r(\d+)", name)
        return ("r" + match.group(1)) if match else None
    else:
        return None
    index = name.find(marker)
    if index < 0:
        return None
    remainder = name[index + len(marker):]
    token = remainder.split("-")[0].split(".zip")[0]
    return token or None


def local_runtime_report(roots: dict[str, Path] | None = None,
                         component_notice_dirs: dict[str, Path] | None = None) -> dict:
    """Read-only discovery of local runtime candidates.

    Reported hashes/versions are observations. Signature verification is never
    claimed: no signature verifier was run, so signature_status stays NOT VERIFIED.
    """
    roots = roots or {key: Path(path) for key, path in LOCAL_CANDIDATES.items()}
    notices = notice_readiness(component_notice_dirs)
    components = {}
    for key in DESCRIPTORS:
        descriptor = DESCRIPTORS[key]
        path = roots.get(key)
        candidate = Path(path) if path is not None else None
        exists = candidate is not None and candidate.is_file()
        observed_hash = _sha256(candidate) if exists else None
        detected_version = _version_from_name(candidate.name, key) if exists else None
        detected_arch = "x64" if exists and ("x64" in candidate.name or "amd64" in candidate.name.lower()) else None
        blockers = []
        if not exists:
            blockers.append("local candidate absent")
        if detected_version and not version_compatible(key, detected_version):
            blockers.append(f"version mismatch: {detected_version} != {descriptor['version']}")
        if detected_arch and detected_arch != descriptor["architecture"]:
            blockers.append(f"architecture mismatch: {detected_arch} != {descriptor['architecture']}")
        blockers.append("signature not verified")
        if descriptor["redistribution"].startswith("BLOCKED"):
            blockers.append("redistribution not approved (D-09)")
        if not notices[key]["complete"]:
            blockers.append("required license notices incomplete")
        components[key] = {
            "state": descriptor["state"],
            "owner_decision": descriptor["owner_decision"],
            "path": str(candidate) if candidate is not None else None,
            "present": exists,
            "size": candidate.stat().st_size if exists else None,
            "sha256": observed_hash,
            "detected_version": detected_version,
            "detected_architecture": detected_arch,
            "signature_status": "NOT VERIFIED",
            "notices": notices[key],
            "blockers": blockers,
        }
    return {
        "schema_version": 1,
        "purpose": "read-only local discovery; not a qualification decision",
        "components": components,
        "eligible": False,
    }


def assess_candidate(key: str, candidate: dict) -> dict:
    """Check a hypothetical candidate against the pinned requirement.

    A fully passing result is still only a *hypothetical* assessment: it does not
    write a manifest, produce an artifact, or change an owner decision.
    """
    descriptor = DESCRIPTORS.get(key)
    if descriptor is None:
        return {"ok": False, "blockers": ["unknown component"]}
    blockers = []
    version = candidate.get("version")
    if not version or not version_compatible(key, str(version)):
        blockers.append("version incompatible with pinned requirement")
    architecture = candidate.get("architecture")
    if architecture != descriptor["architecture"]:
        blockers.append("architecture mismatch")
    sha = str(candidate.get("sha256") or "")
    if len(sha) != 64 or any(character not in "0123456789abcdefABCDEF" for character in sha):
        blockers.append("artifact SHA-256 absent or malformed")
    if candidate.get("signature_status") != "VALID":
        blockers.append("artifact signature not verified")
    if not candidate.get("redistribution_approved", False):
        blockers.append("redistribution not approved (D-09)")
    if not candidate.get("notices_complete", False):
        blockers.append("required license notices missing")
    if candidate.get("state") != QUALIFIED:
        blockers.append("component state is not QUALIFIED")
    return {"ok": not blockers, "blockers": blockers}
