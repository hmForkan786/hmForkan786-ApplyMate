"""Focused Python embeddable runtime and ApplyMate Worker qualification tests.

Real checks execute only when a qualified Prompt 12 environment is available via
APPLYMATE_PYTHON_QUALIFICATION_DIR or the canonical Prompt 12 directory. All
runtime processes bind to 127.0.0.1 on dynamically selected ports and use only
the isolated staged environment; no production port, database or service is used.
"""
from __future__ import annotations

import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from artifact_evidence import python_offline_dependency_report, python_runtime_report  # noqa: E402

REPO = SRC.parents[1]
PROMPT12_ROOT = Path(r"C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt12-Python")
WHEELHOUSE = Path(r"C:\ApplyMate-Integration-Test\packages\wheelhouse")
EXPECTED_VERSION = "3.12.10"


def qualification_dir() -> Path | None:
    env = os.environ.get("APPLYMATE_PYTHON_QUALIFICATION_DIR")
    if env and Path(env).is_dir():
        return Path(env)
    if PROMPT12_ROOT.is_dir():
        runs = sorted(PROMPT12_ROOT.glob("run-*"))
        if runs:
            return runs[-1]
    return None


def free_port() -> int:
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    return port


def run(args, env=None, timeout=180, cwd=None):
    merged = dict(os.environ)
    if env:
        merged.update(env)
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout, check=False, env=merged, cwd=cwd)


class PythonRuntimeReportTests(unittest.TestCase):
    def test_report_fails_closed_for_empty_directory(self):
        with tempfile.TemporaryDirectory(prefix="applymate-python-empty-") as tmp:
            report = python_runtime_report(Path(tmp))
            self.assertFalse(report["ok"])
            self.assertIn("missing required embedded distribution files", report["blockers"])

    def test_offline_dependency_report_maps_pins(self):
        report = python_offline_dependency_report(REPO / "worker" / "requirements.txt", WHEELHOUSE)
        self.assertTrue(report["ok"], report["missing_direct_wheels"])
        self.assertEqual(report["direct_pins"]["playwright"], "1.47.0")
        self.assertEqual(report["direct_pins"]["fastapi"], "0.115.0")
        self.assertEqual(report["direct_pins"]["uvicorn"], "0.30.6")
        self.assertEqual(report["direct_pins"]["pydantic"], "2.9.2")
        self.assertEqual(report["direct_pins"]["httpx"], "0.27.2")
        self.assertGreaterEqual(report["wheel_count"], 19)

    def test_real_runtime_report(self):
        qdir = qualification_dir()
        if qdir is None:
            self.skipTest("Prompt 12 qualification directory not present")
        runtime = qdir / "runtime"
        report = python_runtime_report(runtime)
        self.assertTrue(report["ok"], report["blockers"])
        self.assertTrue(report["version_ok"])
        self.assertTrue(report["x64"])
        self.assertIn(EXPECTED_VERSION, report["version_output"])


class WorkerQualificationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.qdir = qualification_dir()
        if cls.qdir is None:
            raise unittest.SkipTest("Prompt 12 qualification directory not present")
        cls.python = cls.qdir / "runtime" / "python.exe"
        cls.worker = cls.qdir / "worker"
        cls.state = cls.qdir / "appdata" / "ApplyMate" / "runtime-state"
        if not cls.python.is_file() or not cls.worker.is_dir():
            raise unittest.SkipTest("Prompt 12 runtime/worker layout incomplete")

    def _env(self):
        env = dict(os.environ)
        env.update({
            "APPDATA": str(self.qdir / "appdata"),
            "PLAYWRIGHT_BROWSERS_PATH": str(self.qdir / "browsers"),
            "PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD": "1",
            "HEADLESS": "true",
        })
        # Some harness shells invoke tests with a minimal environment. Windows
        # services (ws2_32 via SystemRoot) and shell lookup (PATH) fail closed
        # without these; supply safe defaults only when absent.
        defaults = {
            "SYSTEMROOT": r"C:\Windows",
            "SystemDrive": "C:",
            "WINDIR": r"C:\Windows",
            "ComSpec": r"C:\Windows\System32\cmd.exe",
            "TEMP": tempfile.gettempdir(),
            "TMP": tempfile.gettempdir(),
        }
        for key, value in defaults.items():
            env.setdefault(key, value)
        if not env.get("PATH"):
            env["PATH"] = r"C:\Windows\System32;C:\Windows"
        return env

    def test_worker_modules_import(self):
        code = (
            "import sys;sys.path.insert(0,r'" + str(self.worker) + "');"
            "import main;"
            "print(main.WORKER_NAME);"
            "print(type(main.app).__name__)"
        )
        result = run([str(self.python), "-c", code], env=self._env(), cwd=self.worker)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("applymate-browser", result.stdout)
        self.assertIn("FastAPI", result.stdout)

    def test_fastapi_startup_health_and_graceful_exit(self):
        port = free_port()
        with tempfile.TemporaryDirectory(prefix="applymate-worker-log-") as logs:
            logdir = Path(logs)
            out_path = logdir / "worker.out"
            err_path = logdir / "worker.err"
            with open(out_path, "w") as stdout_file, open(err_path, "w") as stderr_file:
                proc = subprocess.Popen(
                    [str(self.python), str(self.worker / "launcher.py"), "--state-dir", str(self.state),
                     "--host", "127.0.0.1", "--port", str(port)],
                    cwd=str(self.worker), env=self._env(),
                    stdin=subprocess.DEVNULL, stdout=stdout_file, stderr=stderr_file,
                )
                health = ""
                try:
                    for _ in range(60):
                        result = run(["curl.exe", "-s", "--max-time", "5", f"http://127.0.0.1:{port}/health"])
                        if result.returncode == 0 and '"status":"ok"' in result.stdout:
                            health = result.stdout
                            break
                        time.sleep(1)
                    logs_tail = (err_path.read_text(encoding="utf-8", errors="replace")[-1200:]
                                 if err_path.exists() else "")
                    self.assertIn('"status":"ok"', health, f"health='{health}' stderr={logs_tail}")
                    self.assertIn("applymate-browser", health)
                    client = (
                        "import sys;sys.path.insert(0,r'" + str(self.worker) + "');"
                        "import httpx;from protected_token import load_worker_token;"
                        f"h={{'X-Worker-Token':load_worker_token()}};b='http://127.0.0.1:{port}';"
                        "print('drain',httpx.post(b+'/control/drain',headers=h,timeout=10).status_code);"
                        "print('exit',httpx.post(b+'/control/exit',headers=h,timeout=10).status_code)"
                    )
                    result = run([str(self.python), "-c", client], env=self._env(), cwd=self.worker)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertIn("drain 200", result.stdout)
                    self.assertIn("exit 200", result.stdout)
                    proc.wait(timeout=60)
                    self.assertEqual(proc.returncode, 0)
                finally:
                    if proc.poll() is None:
                        proc.terminate()
                        try:
                            proc.wait(timeout=30)
                        except Exception:
                            proc.kill()


class PlaywrightQualificationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.qdir = qualification_dir()
        if cls.qdir is None:
            raise unittest.SkipTest("Prompt 12 qualification directory not present")
        cls.python = cls.qdir / "runtime" / "python.exe"
        chrome = cls.qdir / "browsers" / "chromium-1134" / "chrome-win" / "chrome.exe"
        if not cls.python.is_file() or not chrome.is_file():
            raise unittest.SkipTest("Prompt 12 Chromium layout incomplete")

    def test_chromium_offline_launch_and_inspection(self):
        with tempfile.TemporaryDirectory(prefix="applymate-pw-page-") as tmp:
            page = Path(tmp) / "page.html"
            page.write_text("<html><body><h1 id='t'>applymate-p12</h1></body></html>", encoding="ascii")
            code = (
                "from pathlib import Path\n"
                "from playwright.sync_api import sync_playwright\n"
                f"uri = Path(r'{page}').as_uri()\n"
                "with sync_playwright() as p:\n"
                "    b = p.chromium.launch(headless=True)\n"
                "    print('version', b.version)\n"
                "    pg = b.new_page()\n"
                "    pg.goto(uri)\n"
                "    print('text', pg.inner_text('#t'))\n"
                "    b.close()\n"
                "print('closed')\n"
            )
            env = dict(os.environ)
            env["PLAYWRIGHT_BROWSERS_PATH"] = str(self.qdir / "browsers")
            env["PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD"] = "1"
            for key, value in {
                "SYSTEMROOT": r"C:\Windows", "SystemDrive": "C:", "WINDIR": r"C:\Windows",
                "ComSpec": r"C:\Windows\System32\cmd.exe",
                "TEMP": tempfile.gettempdir(), "TMP": tempfile.gettempdir(),
            }.items():
                env.setdefault(key, value)
            if not env.get("PATH"):
                env["PATH"] = r"C:\Windows\System32;C:\Windows"
            result = subprocess.run([str(self.python), "-c", code], capture_output=True, text=True,
                                    timeout=180, check=False, env=env)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("version 129.0.6668.29", result.stdout)
            self.assertIn("text applymate-p12", result.stdout)
            self.assertIn("closed", result.stdout)


if __name__ == "__main__":
    unittest.main()
