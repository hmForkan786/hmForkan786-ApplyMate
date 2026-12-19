"""Runtime artifact compatibility and license evidence tests (isolated fixtures)."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from artifact_evidence import (  # noqa: E402
    EXPECTED_HASHES,
    EXPECTED_VERSIONS,
    artifact_blockers,
    build_evidence,
    php_extension_readiness,
    python_runtime_readiness,
    webview2_detection,
)
from qualification import gate_report  # noqa: E402

REPO = SRC.parents[1]
NOTICE_MANIFEST = REPO / "installer" / "manifests" / "license-notice-manifest.json"
REQUIRED_EXTENSIONS = ["ctype", "dom", "fileinfo", "filter", "hash", "iconv", "json", "libxml",
                       "mbstring", "openssl", "pcre", "pdo_mysql", "session", "tokenizer", "xml", "zlib"]


class RuntimeArtifactTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-runtime-artifacts-")
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def _fixture(self, key: str, filename: str, size: int = 16):
        rel = {
            "php": "packages/php-8.4.28-Win32-vs17-x64.zip",
            "mariadb": "packages/mariadb-10.11.20-winx64.zip",
            "python": "packages/python-3.12.10-embeddable-amd64.zip",
            "chromium": "browser-cache/chromium-win64-r1134.zip",
        }[key]
        path = self.root / rel.rsplit("/", 1)[0] / filename
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"a" * size)
        evidence = build_evidence(self.root, REPO)
        evidence["components"][key]["sha256"] = EXPECTED_HASHES[key]
        evidence["components"][key]["hash_status"] = "HASH_VERIFIED"
        return evidence, path

    # 1-4. Version, architecture, extensions and database compatibility
    def test_correct_php_version_and_architecture(self):
        evidence, _ = self._fixture("php", "php-8.4.28-Win32-vs17-x64.zip")
        component = evidence["components"]["php"]
        self.assertEqual(component["version_status"], "VERSION_VERIFIED")
        self.assertEqual(component["architecture"], "x64")

    def test_php_architecture_mismatch_is_reported(self):
        evidence, _ = self._fixture("php", "php-8.4.28-Win32-vs17-x86.zip")
        self.assertNotEqual(evidence["components"]["php"]["architecture"], "x64")
        self.assertIn("php: version not verified", artifact_blockers(evidence))

    def test_missing_php_extension_is_reported(self):
        ext = self.root / "ext"
        ext.mkdir()
        for name in ("fileinfo", "mbstring", "openssl", "pdo_mysql"):
            (ext / f"php_{name}.dll").write_bytes(b"dll")
        report = php_extension_readiness(ext, REQUIRED_EXTENSIONS)
        self.assertIn("dom", report["missing_shared_dlls"])
        self.assertIn("pdo_mysql", report["shared_dll_present"])

    def test_mariadb_version_mismatch_is_reported(self):
        evidence, _ = self._fixture("mariadb", "mariadb-10.4.32-winx64.zip")
        self.assertNotEqual(evidence["components"]["mariadb"]["version"], EXPECTED_VERSIONS["mariadb"])
        self.assertIn("mariadb: version not verified", artifact_blockers(evidence))

    # 5-11. Python, browser and WebView2
    def test_python_runtime_files_and_version(self):
        evidence, _ = self._fixture("python", "python-3.12.10-embeddable-amd64.zip")
        self.assertEqual(evidence["components"]["python"]["version_status"], "VERSION_VERIFIED")
        runtime = self.root / "runtime" / "python"
        runtime.mkdir(parents=True)
        for name in ("python.exe", "python312.dll", "LICENSE.txt"):
            (runtime / name).write_bytes(b"x")
        self.assertEqual(python_runtime_readiness(runtime, ["python.exe", "python312.dll", "LICENSE.txt"])["missing"], [])

    def test_worker_dependency_incompatibility_is_visible(self):
        requirements = (REPO / "worker" / "requirements.txt").read_text(encoding="utf-8")
        pins = dict(line.split("==") for line in requirements.strip().splitlines() if "==" in line)
        self.assertEqual(pins["playwright"], "1.47.0")
        self.assertEqual(pins["fastapi"], "0.115.0")

    def test_chromium_revision_mismatch(self):
        evidence, _ = self._fixture("chromium", "chromium-win64-r1135.zip")
        self.assertNotEqual(evidence["components"]["chromium"]["version"], EXPECTED_VERSIONS["chromium"])
        self.assertIn("chromium: version not verified", artifact_blockers(evidence))

    def test_missing_chromium_resources_are_reported(self):
        report = python_runtime_readiness(self.root / "empty", ["chrome.exe", "resources.pak", "locales"])
        self.assertEqual(set(report["missing"]), {"chrome.exe", "resources.pak", "locales"})

    def test_webview2_detection_and_missing(self):
        self.assertEqual(webview2_detection({"HKLM": "158.0.4370.61"})["model"], "EVERGREEN_PREREQUISITE")
        self.assertEqual(webview2_detection({})["model"], "MISSING")

    # 12-20. Authenticity, notices, gate and channel separation
    def test_invalid_hash_and_missing_publisher_signature(self):
        evidence, _ = self._fixture("php", "php-8.4.28-Win32-vs17-x64.zip")
        evidence["components"]["php"]["hash_status"] = "HASH_MISMATCH"
        blockers = artifact_blockers(evidence)
        self.assertIn("php: artifact hash not verified", blockers)
        self.assertIn("php: publisher signature not verified", blockers)
        self.assertIn("php: publisher identity not verified", blockers)
        self.assertIn("php: redistribution not approved", blockers)

    def test_missing_license_notice_and_approval(self):
        evidence, _ = self._fixture("php", "php-8.4.28-Win32-vs17-x64.zip")
        evidence["components"]["php"]["license_status"] = "LICENSE_REVIEW_PENDING"
        evidence["components"]["php"]["redistribution_status"] = "REDISTRIBUTION_APPROVED"
        blockers = artifact_blockers(evidence)
        self.assertIn("php: license notice evidence missing", blockers)
        self.assertNotIn("php: redistribution not approved", blockers)

    def test_license_notice_manifest_is_complete_and_unapproved(self):
        manifest = json.loads(NOTICE_MANIFEST.read_text(encoding="utf-8"))
        self.assertEqual(len(manifest["components"]), 5)
        self.assertEqual(manifest["review_status"], "BLOCKED_D09")
        for component in manifest["components"]:
            self.assertTrue(component["license_id"])
            self.assertTrue(component["official_source"].startswith("https://"))
            self.assertIn("BLOCKED", component["redistribution"])
        for key in ("php", "mariadb", "python", "chromium"):
            notice = REPO / next(c["notice_file"] for c in manifest["components"] if c["key"] == key)
            self.assertTrue(notice.is_file(), str(notice))

    def test_production_gate_refusal_with_artifact_evidence(self):
        evidence, _ = self._fixture("php", "php-8.4.28-Win32-vs17-x64.zip")
        report = gate_report(
            json.loads((REPO / "installer" / "manifests" / "production-payload-qualification.json").read_text()),
            release_trust=artifact_blockers(evidence),
        )
        self.assertFalse(report["eligible"])
        self.assertTrue(any("redistribution not approved" in error for error in report["errors"]))

    def test_development_test_production_separation(self):
        manifest = json.loads(NOTICE_MANIFEST.read_text(encoding="utf-8"))
        self.assertEqual(manifest["schema_version"], 1)
        self.assertIn("BLOCKED", manifest["review_status"])
        self.assertNotIn("PRODUCTION_APPROVED", json.dumps(manifest))


if __name__ == "__main__":
    unittest.main()
