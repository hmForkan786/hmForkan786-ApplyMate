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
]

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


def validate_staging(staging: Path, manifest_paths: set[str] | None = None) -> dict:
    """Validate every file in staging. Returns a structured, fail-closed result."""
    staging = Path(staging)
    accepted: list[str] = []
    violations: list[dict] = []
    seen: set[str] = set()

    if not staging.is_dir():
        return {"ok": False, "accepted": [], "violations": [{"path": str(staging), "reason": "staging directory missing"}]}

    for path in sorted(staging.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(staging).as_posix()
        decision = classify(rel)
        if decision != "ACCEPT":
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

    return {"ok": not violations, "accepted": accepted, "violations": violations}


def blocked_payload_report(staging: Path) -> list[str]:
    """Report required payloads that are absent; never fabricate them."""
    staging = Path(staging)
    return [name for name in BLOCKED_PAYLOADS if not (staging / name).is_dir()]
