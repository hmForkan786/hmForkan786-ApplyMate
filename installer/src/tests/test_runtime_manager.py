"""Focused Runtime Manager toolchain/helper qualification tests."""
from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from artifact_evidence import runtime_manager_report  # noqa: E402

REPO = SRC.parents[1]
PROMPT14_HELPER = Path(
    r"C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt14-Rust"
    r"\cargo-target\release\applymate-runtime-manager.exe"
)


def candidate_helper() -> Path | None:
    env = os.environ.get("APPLYMATE_RUNTIME_MANAGER_EXE")
    if env and Path(env).is_file():
        return Path(env)
    if PROMPT14_HELPER.is_file():
        return PROMPT14_HELPER
    repo_helper = REPO / "runtime-manager" / "target" / "release" / "applymate-runtime-manager.exe"
    return repo_helper if repo_helper.is_file() else None


class RuntimeManagerReportTests(unittest.TestCase):
    def test_report_fails_closed_for_missing_helper(self):
        with tempfile.TemporaryDirectory(prefix="applymate-rm-empty-") as tmp:
            report = runtime_manager_report(Path(tmp) / "missing.exe")
            self.assertFalse(report["ok"])
            self.assertIn("runtime manager executable missing", report["blockers"])

    def test_real_helper_and_toolchain_report(self):
        helper = candidate_helper()
        if helper is None:
            self.skipTest("Runtime Manager release helper not present")
        report = runtime_manager_report(helper)
        self.assertTrue(report["ok"], report["blockers"])
        self.assertTrue(report["helper_present"])
        self.assertGreater(report["helper_size"], 1_000_000)
        self.assertEqual(report["host"], "x86_64-pc-windows-msvc")
        self.assertEqual(report["rustc_exit_code"], 0)
        self.assertEqual(report["cargo_exit_code"], 0)


if __name__ == "__main__":
    unittest.main()
