"""Focused PHP 8.4.28 Windows x64 TS runtime qualification tests.

Real checks execute only when a Prompt 13 candidate is available via
APPLYMATE_PHP_RUNTIME_DIR or the canonical Prompt 13 extraction path. The test
uses the candidate's isolated php.ini and never modifies global PHP settings,
the XAMPP installation, or any existing archive.
"""
from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from artifact_evidence import REQUIRED_PHP_EXTENSIONS, php_runtime_report  # noqa: E402

PROMPT13_ROOT = Path(r"C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt13-PHP")
EXPECTED_VERSION = "8.4.28"


def candidate() -> tuple[Path, Path] | None:
    env = os.environ.get("APPLYMATE_PHP_RUNTIME_DIR")
    if env and Path(env).is_dir():
        runtime = Path(env)
        ini = runtime.parent / "php.ini"
        return runtime / "php.exe", ini if ini.is_file() else None
    if PROMPT13_ROOT.is_dir():
        runs = sorted(PROMPT13_ROOT.glob("run-*"))
        for run in runs:
            php = run / "runtime" / "php.exe"
            if php.is_file():
                ini = run / "php.ini"
                return php, ini if ini.is_file() else None
    return None


class PhpRuntimeReportTests(unittest.TestCase):
    def test_report_fails_closed_for_missing_executable(self):
        with tempfile.TemporaryDirectory(prefix="applymate-php-empty-") as tmp:
            report = php_runtime_report(Path(tmp) / "php.exe")
            self.assertFalse(report["ok"])
            self.assertIn("php executable missing", report["blockers"])
            self.assertIn("PDO MySQL driver unavailable", report["blockers"])

    def test_real_candidate_report(self):
        found = candidate()
        if found is None:
            self.skipTest("Prompt 13 PHP candidate not present")
        php, ini = found
        report = php_runtime_report(php, ini)
        self.assertTrue(report["ok"], report["blockers"])
        self.assertTrue(report["version_ok"])
        self.assertTrue(report["x64"])
        self.assertEqual(report["thread_safety"], "zts")
        self.assertIn("mysql", report["pdo_drivers"])
        self.assertEqual(report["missing_required_extensions"], [])
        for name in REQUIRED_PHP_EXTENSIONS:
            self.assertIn(name, [module.lower() for module in report["modules"]], name)

    def test_isolated_ini_is_loaded(self):
        found = candidate()
        if found is None:
            self.skipTest("Prompt 13 PHP candidate not present")
        php, ini = found
        if ini is None:
            self.skipTest("isolated php.ini not present")
        report = php_runtime_report(php, ini)
        self.assertEqual(Path(report["loaded_ini"]), ini)
        self.assertTrue(Path(report["extension_dir"]).is_dir())


if __name__ == "__main__":
    unittest.main()
