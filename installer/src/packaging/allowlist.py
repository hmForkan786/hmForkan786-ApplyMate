"""D-10 explicit packaging allowlist for the ApplyMate NSIS installer.

Fail-closed policy: a staging file is accepted only when it matches an approved
positive rule AND does not match any exclusion rule. No wildcard `File /r` is
used by the installer; the NSIS include file is generated from the approved
relative paths produced here.
"""
from __future__ import annotations

import fnmatch
import re
from pathlib import Path

BLOCKED_PAYLOADS = ("runtime/php", "runtime/mariadb", "runtime/python", "runtime/chromium")

APPROVED_PATTERNS = [
    # Root application artifacts (built into the staging root by build_payload.py)
    "ApplyMate.exe",
    "ApplyMate.RuntimeManager.exe",
    "ApplyMate.cmd",
    "ApplyMate-launch.ps1",
    "ApplyMate.ico",
    "version.txt",
    "payload-manifest.json",
    "installer/ApplyMate-Installer.nsi",
    "installer/verify_payload.ps1",
    "installer/hooks.nsh",
    "installer/payload_files.nsh",
    "installer/provision_worker_hmac_secret.ps1",
    "installer/uninstall_cleanup.ps1",
    "installer/upgrade-transaction.ps1",
    "installer/migrate-runtime-data.ps1",
    "installer/lifecycle/*.ps1",
    # Laravel backend (authoritative tree, staged at app/backend)
    "app/backend/artisan",
    "app/backend/composer.json",
    "app/backend/composer.lock",
    "app/backend/server.php",
    "app/backend/app/*",
    "app/backend/app/**/*",
    "app/backend/bootstrap/app.php",
    "app/backend/bootstrap/providers.php",
    "app/backend/bootstrap/packages.php",
    "app/backend/bootstrap/services.php",
    "app/backend/config/*.php",
    "app/backend/database/factories/*",
    "app/backend/database/migrations/*",
    "app/backend/database/seeders/*",
    "app/backend/public/index.php",
    "app/backend/public/.htaccess",
    "app/backend/public/branding/*",
    "app/backend/public/branding/**/*",
    "app/backend/public/build/*",
    "app/backend/public/build/**/*",
    "app/backend/resources/*",
    "app/backend/resources/**/*",
    "app/backend/routes/*.php",
    "app/backend/vendor/*",
    "app/backend/vendor/**/*",
    # Worker source (four required files only)
    "app/worker/main.py",
    "app/worker/launcher.py",
    "app/worker/protected_token.py",
    "app/worker/source_extract.py",
    "app/worker/runtime_orchestrator.py",
    "app/worker/requirements.txt",
    # Qualified runtime payloads (D-03/D-04/D-05; absent files are not invented)
    "runtime/php/*",
    "runtime/php/**/*",
    "runtime/mariadb/*",
    "runtime/mariadb/**/*",
    "runtime/python/*",
    "runtime/python/**/*",
    # D-06/D-07 approved for the unsigned RC only; public distribution still gated.
    "runtime/chromium/*",
    "runtime/chromium/**/*",
    "runtime/webview2/*",
    "runtime/webview2/**/*",
    # License / notice material (D-09 remains blocked until approved)
    "legal/*",
    "legal/**/*",
]

EXCLUDE_PATTERNS = [
    r"(^|/)\.env(\..*)?$",
    r"\.(key|pem|crt|cer|pfx|p12)$",
    r"\.(sqlite|db|mdb|ibd|frm|bak|tmp|log|cache|map|pdb|d|rlib|gguf|onnx|safetensors)$",
    r"(^|/)(node_modules|\.venv|__pycache__|\.git|tests?|coverage|poc|project-management|installer/.+\.exe)(/|$)",
    r"(^|/)storage/(logs|app|framework)(/|$)",
    r"(^|/)bootstrap/cache/config\.php$",
    r"(^|/)runtime/php/(opcache|session|temp|logs)(/|$)",
    r"(^|/)runtime/mariadb/(data|data_backup[^/]*)(/|$)",
    r"(^|/)workspace(/|$)",
    r"phpunit\.xml",
    r"\.phpunit\.result\.cache",
    # Reconciled real-source entries (Prompt 07). Each rule is explicit and
    # documented below; no broad backend/** exclusion is used.
    r"^app/backend/\.editorconfig$",
    r"^app/backend/\.gitattributes$",
    r"^app/backend/\.gitignore$",
    r"^app/backend/README\.md$",
    r"^app/backend/debug2\.txt$",
    r"^app/backend/_tmp_[^/]*\.php$",
    r"^app/backend/database/\.gitignore$",
    r"^app/backend/bootstrap/cache/\.gitignore$",
    r"^app/backend/bootstrap/cache/\.gitkeep$",
    r"^app/backend/bootstrap/cache/(packages|services)\.php$",
    r"^app/backend/public/(favicon\.ico|robots\.txt)$",
]

# Human-readable reasons for the explicit exclusions above. A path is never
# silently omitted: the canonical build report records path + reason.
EXCLUSION_REASONS = {
    r"^app/backend/\.editorconfig$": "DEVELOPMENT_TEST_ONLY: editor configuration, not runtime",
    r"^app/backend/\.gitattributes$": "EXPLICITLY_EXCLUDED: Git metadata, not runtime",
    r"^app/backend/\.gitignore$": "EXPLICITLY_EXCLUDED: Git metadata, not runtime",
    r"^app/backend/README\.md$": "DEVELOPMENT_TEST_ONLY: documentation, not runtime",
    r"^app/backend/debug2\.txt$": "DEVELOPMENT_TEST_ONLY: temporary debug note, not runtime",
    r"^app/backend/_tmp_[^/]*\.php$": "DEVELOPMENT_TEST_ONLY: temporary phase verification scripts",
    r"^app/backend/database/\.gitignore$": "EXPLICITLY_EXCLUDED: Git metadata, not runtime",
    r"^app/backend/bootstrap/cache/\.gitignore$": "EXPLICITLY_EXCLUDED: Git metadata, not runtime",
    r"^app/backend/bootstrap/cache/\.gitkeep$": "EXPLICITLY_EXCLUDED: Git placeholder, not runtime",
    r"^app/backend/bootstrap/cache/(packages|services)\.php$": (
        "BUILD_TIME_ONLY: Composer/Laravel caches regenerated under %APPDATA% via APP_*_CACHE"
    ),
    r"^app/backend/public/(favicon\.ico|robots\.txt)$": (
        "EXPLICITLY_EXCLUDED: Blade references /branding/* assets instead; no runtime dependency"
    ),
}


def exclusion_reason(rel: str) -> str:
    """Return the documented reason for an explicit exclusion, if any."""
    normalized = str(rel).replace("\\", "/").lstrip("/")
    for pattern, reason in EXCLUSION_REASONS.items():
        if re.search(pattern, normalized, re.IGNORECASE):
            return reason
    return "EXPLICITLY_EXCLUDED: documented EXCLUDE_PATTERNS rule"

# Composer's generated autoload_files.php can reference packages that are
# nominally dev-only (termwind, mockery). Excluding any vendor package breaks
# Artisan, so the entire locked vendor tree is packaged instead.
DEV_VENDOR_PREFIXES = ()

# Inside the locked vendor tree, Composer may reference test-support classes
# and .map data even in production. Only genuinely sensitive patterns apply.
VENDOR_EXCLUDE_PATTERNS = [
    r"(^|/)\.env(\..*)?$",
    r"\.(key|pem|crt|cer|pfx|p12)$",
    r"(^|/)\.git(/|$)",
]


def _approved(rel: str) -> bool:
    return any(fnmatch.fnmatch(rel, pattern) for pattern in APPROVED_PATTERNS)


# Public CA trust bundle required for TLS verification at runtime; it is not
# private key material even though it uses the .pem extension.
PUBLIC_CA_BUNDLES = (
    "runtime/python/Lib/site-packages/certifi/cacert.pem",
    "runtime/python/Lib/site-packages/pip/_vendor/certifi/cacert.pem",
)


def _excluded(rel: str) -> bool:
    if rel in PUBLIC_CA_BUNDLES:
        return False
    patterns = VENDOR_EXCLUDE_PATTERNS if rel.startswith("app/backend/vendor/") else EXCLUDE_PATTERNS
    return any(re.search(pattern, rel, re.IGNORECASE) for pattern in patterns)


def classify(rel: str) -> str:
    """Return ACCEPT, EXCLUDED or UNEXPECTED for a staging-relative path."""
    rel = rel.replace("\\", "/").lstrip("/")
    if not rel or rel.startswith("../") or "/.." in rel or re.match(r"^[A-Za-z]:", rel):
        return "UNEXPECTED"
    if any(rel.startswith(prefix) for prefix in DEV_VENDOR_PREFIXES):
        return "EXCLUDED"
    if _excluded(rel):
        return "EXCLUDED"
    if _approved(rel):
        return "ACCEPT"
    return "UNEXPECTED"


def audit_paths(relative_paths) -> dict:
    """Classify an explicit set of relative paths without touching the filesystem.

    Returns accepted/excluded/unexpected lists plus duplicate and
    case-collision blockers. Used by the canonical builder so that unexpected
    source files are reported instead of silently skipped.
    """
    accepted: list[str] = []
    excluded: list[str] = []
    unexpected: list[str] = []
    blockers: list[dict] = []
    seen: set[str] = set()
    by_lower: dict[str, str] = {}
    for raw in sorted(relative_paths):
        rel = str(raw).replace("\\", "/").lstrip("/")
        decision = classify(rel)
        if decision == "ACCEPT":
            if rel in seen:
                blockers.append({"path": rel, "reason": "duplicate"})
            if rel.lower() in by_lower and by_lower[rel.lower()] != rel:
                blockers.append({"path": rel, "reason": "case_collision", "other": by_lower[rel.lower()]})
            by_lower[rel.lower()] = rel
            seen.add(rel)
            accepted.append(rel)
        elif decision == "EXCLUDED":
            excluded.append(rel)
        else:
            unexpected.append(rel)
            blockers.append({"path": rel, "reason": "unexpected"})
    return {
        "accepted": sorted(accepted),
        "excluded": sorted(excluded),
        "unexpected": sorted(unexpected),
        "blockers": blockers,
    }


def validate_staging(staging: Path, manifest_paths: set[str] | None = None) -> dict:
    """Validate every file in staging. Returns a structured, fail-closed result."""
    staging = Path(staging)
    accepted: list[str] = []
    excluded: list[str] = []
    unexpected: list[str] = []
    violations: list[dict] = []
    seen: set[str] = set()

    if not staging.is_dir():
        return {
            "ok": False, "accepted": [], "excluded": [], "unexpected": [],
            "violations": [{"path": str(staging), "reason": "staging directory missing"}],
        }

    for path in sorted(staging.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(staging).as_posix()
        decision = classify(rel)
        if decision == "EXCLUDED":
            excluded.append(rel)
            violations.append({"path": rel, "reason": decision})
            continue
        if decision == "UNEXPECTED":
            unexpected.append(rel)
            violations.append({"path": rel, "reason": decision})
            continue
        if rel in seen:
            violations.append({"path": rel, "reason": "duplicate"})
            continue
        seen.add(rel)
        accepted.append(rel)

    if manifest_paths is not None:
        for rel in sorted(manifest_paths):
            if rel not in seen:
                violations.append({"path": rel, "reason": "manifest entry missing from staging"})
        for rel in accepted:
            if rel not in manifest_paths:
                violations.append({"path": rel, "reason": "staging file missing from manifest"})

    return {
        "ok": not violations,
        "accepted": accepted,
        "excluded": excluded,
        "unexpected": unexpected,
        "violations": violations,
    }


def blocked_payload_report(staging: Path) -> list[str]:
    """Report required payloads that are absent; never fabricate them."""
    staging = Path(staging)
    return [name for name in BLOCKED_PAYLOADS if not (staging / name).is_dir()]
