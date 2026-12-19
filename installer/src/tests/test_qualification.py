"""Production payload qualification and release-gate tests."""
from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SRC / "packaging"))

from qualification import (  # noqa: E402
    BLOCKED,
    DESCRIPTORS,
    QUALIFIED,
    assess_candidate,
    build_manifest,
    gate_report,
    local_runtime_report,
    notice_readiness,
    production_gate,
    version_compatible,
)


class QualificationTests(unittest.TestCase):
    def test_required_components_present(self):
        manifest = build_manifest()
        keys = {entry["key"] for entry in manifest["components"]}
        self.assertTrue({"php", "mariadb", "python", "chromium", "webview2"} <= keys)

    def test_no_component_is_qualified_without_artifact(self):
        manifest = build_manifest()
        for entry in manifest["components"]:
            self.assertNotEqual(entry["state"], QUALIFIED, entry["key"])
            self.assertIsNone(entry["sha256"])
            self.assertEqual(entry["signature_status"], "NOT VERIFIED")

    def test_blocked_decisions_are_reflected(self):
        self.assertEqual(DESCRIPTORS["chromium"]["state"], BLOCKED)
        self.assertIn("D-06", DESCRIPTORS["chromium"]["owner_decision"])
        self.assertIn("D-07", DESCRIPTORS["webview2"]["owner_decision"])
        self.assertIn("D-09", DESCRIPTORS["php"]["redistribution"])

    def test_official_sources_use_official_domains(self):
        for entry in DESCRIPTORS.values():
            self.assertTrue(entry["official_source"].startswith("https://"), entry["component"])

    def test_production_gate_is_fail_closed(self):
        errors = production_gate(build_manifest())
        self.assertTrue(errors)
        self.assertTrue(any("redistribution" in e for e in errors))
        self.assertTrue(any("qualification state" in e for e in errors))

    def test_gate_accepts_only_fully_qualified_set(self):
        manifest = build_manifest()
        for entry in manifest["components"]:
            entry["state"] = QUALIFIED
            entry["redistribution"] = "APPROVED"
            entry["sha256"] = "a" * 64
            entry["signature_status"] = "VALID"
        self.assertEqual(production_gate(manifest), [])

    def test_exact_version_pinning(self):
        self.assertTrue(version_compatible("php", "8.4.28"))
        self.assertFalse(version_compatible("php", "8.4.27"))
        self.assertTrue(version_compatible("mariadb", "10.11.20"))
        self.assertFalse(version_compatible("python", "3.14.7"))


class RuntimeCandidateTests(unittest.TestCase):
    def _candidate(self, key="php", **overrides):
        descriptor = DESCRIPTORS[key]
        candidate = {
            "state": QUALIFIED,
            "version": descriptor["version"],
            "architecture": descriptor["architecture"],
            "sha256": "a" * 64,
            "signature_status": "VALID",
            "redistribution_approved": True,
            "notices_complete": True,
        }
        candidate.update(overrides)
        return candidate

    def test_missing_php_and_mariadb_are_reported(self):
        with tempfile.TemporaryDirectory(prefix="applymate-runtime-missing-") as tmp:
            roots = {"php": Path(tmp) / "php.zip", "mariadb": Path(tmp) / "mariadb.zip"}
            report = local_runtime_report(roots)
            for key in ("php", "mariadb"):
                self.assertFalse(report["components"][key]["present"])
                self.assertIn("local candidate absent", report["components"][key]["blockers"])

    def test_php_wrong_version_architecture_and_signature(self):
        wrong_version = self._candidate(version="8.4.27")
        self.assertIn("version incompatible", "; ".join(assess_candidate("php", wrong_version)["blockers"]))
        wrong_arch = self._candidate(architecture="x86")
        self.assertIn("architecture mismatch", "; ".join(assess_candidate("php", wrong_arch)["blockers"]))
        unsigned = self._candidate(signature_status="NOT VERIFIED")
        self.assertIn("signature not verified", "; ".join(assess_candidate("php", unsigned)["blockers"]))

    def test_modified_sha256_and_missing_notices(self):
        bad_hash = self._candidate(sha256="not-a-hash")
        self.assertIn("SHA-256", "; ".join(assess_candidate("php", bad_hash)["blockers"]))
        no_notices = self._candidate(notices_complete=False)
        self.assertIn("notices missing", "; ".join(assess_candidate("php", no_notices)["blockers"]))

    def test_missing_redistribution_and_signing_approval(self):
        no_d09 = self._candidate(redistribution_approved=False)
        self.assertIn("D-09", "; ".join(assess_candidate("php", no_d09)["blockers"]))
        actual = build_manifest()
        self.assertTrue(any("redistribution" in error for error in gate_report(actual)["errors"]))

    def test_chromium_revision_and_webview2_compatibility(self):
        chromium = self._candidate("chromium")
        self.assertTrue(assess_candidate("chromium", chromium)["ok"])
        self.assertFalse(version_compatible("chromium", "r1135"))
        webview = self._candidate("webview2")
        self.assertTrue(assess_candidate("webview2", webview)["ok"])
        # WebView2 has no selected offline/fixed pin; Evergreen detection is
        # observation only and must not be treated as a qualified payload.
        self.assertEqual(DESCRIPTORS["webview2"]["version"], "not selected")

    def test_local_chromium_revision_parsing(self):
        with tempfile.TemporaryDirectory(prefix="applymate-runtime-chromium-") as tmp:
            archive = Path(tmp) / "chromium-win64-r1134.zip"
            archive.write_bytes(b"archive")
            report = local_runtime_report({"chromium": archive})
            component = report["components"]["chromium"]
            self.assertEqual(component["detected_version"], "r1134")
            self.assertNotIn("version mismatch", "; ".join(component["blockers"]))

    def test_complete_hypothetical_qualified_fixture(self):
        for key in DESCRIPTORS:
            self.assertTrue(assess_candidate(key, self._candidate(key))["ok"], key)
        manifest = build_manifest()
        for entry in manifest["components"]:
            entry["state"] = QUALIFIED
            entry["redistribution"] = "APPROVED (hypothetical)"
            entry["sha256"] = "a" * 64
            entry["signature_status"] = "VALID"
        self.assertTrue(gate_report(manifest)["eligible"])
        # Hypothetical fixture never writes a production manifest or installer.
        self.assertEqual(BLOCKED, DESCRIPTORS["php"]["state"])

    def test_partial_qualification_refusal_and_production_gate(self):
        manifest = build_manifest()
        for index, entry in enumerate(manifest["components"]):
            if index == 0:
                continue
            entry["state"] = QUALIFIED
            entry["redistribution"] = "APPROVED"
            entry["sha256"] = "a" * 64
            entry["signature_status"] = "VALID"
        report = gate_report(manifest)
        self.assertFalse(report["eligible"])
        self.assertTrue(report["components"]["php"]["blockers"])
        self.assertEqual(len(production_gate(manifest)), len(report["errors"]))

    def test_notice_readiness_reports_missing_files(self):
        with tempfile.TemporaryDirectory(prefix="applymate-notices-") as tmp:
            notices = notice_readiness({"php": Path(tmp)})
            self.assertFalse(notices["php"]["complete"])
            (Path(tmp) / "license.txt").write_text("license", encoding="utf-8")
            (Path(tmp) / "LICENSE").write_text("license", encoding="utf-8")
            self.assertTrue(notice_readiness({"php": Path(tmp)})["php"]["complete"])

    def test_local_report_never_claims_eligibility(self):
        report = local_runtime_report({})
        self.assertFalse(report["eligible"])
        for component in report["components"].values():
            self.assertEqual(component["signature_status"], "NOT VERIFIED")


if __name__ == "__main__":
    unittest.main()
