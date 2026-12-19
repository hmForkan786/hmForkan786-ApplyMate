"""Focused tests for the supported Worker launch mechanism.

No server is started: Uvicorn's programmatic ``Config``/``Server`` entry points
are stubbed while the launcher's argument handling, exact state-directory
resolution and loopback enforcement are exercised for real.

The launcher intentionally uses ``uvicorn.Config`` + ``uvicorn.Server`` (not
``uvicorn.run``) so it can keep a handle for the approved graceful-control
endpoint. These tests pin that real contract; an earlier version patched
``uvicorn.run`` and therefore started a live server during the test run.
"""

from __future__ import annotations

import inspect
import os
import sys
import unittest
from pathlib import Path
from unittest import mock

import uvicorn
import uvicorn.main

import launcher
import protected_token


class LauncherTest(unittest.TestCase):
    def setUp(self) -> None:
        self._argv = list(sys.argv)

    def tearDown(self) -> None:
        sys.argv[:] = self._argv

    def _patched_server(self):
        """Patch the real launch surface used by launcher.main.

        Returns the (config, server_class, control_server_registration) mocks
        so each test can assert the exact call contract without binding a port.
        """
        stack = mock.patch.object(launcher.uvicorn, "Config")
        config = stack.start()
        self.addCleanup(stack.stop)

        stack = mock.patch.object(launcher.uvicorn, "Server")
        server_class = stack.start()
        self.addCleanup(stack.stop)

        stack = mock.patch.object(launcher.worker_app, "set_control_server")
        control = stack.start()
        self.addCleanup(stack.stop)

        return config, server_class, control

    def test_installed_uvicorn_cli_has_no_state_dir_option(self) -> None:
        command = uvicorn.main.main
        if not hasattr(command, "params"):
            command = getattr(command, "__self__", None)
        if command is None or not hasattr(command, "params"):
            self.skipTest("uvicorn CLI command introspection unavailable")
        names = {parameter.name for parameter in command.params}
        self.assertNotIn("state-dir", names)
        self.assertNotIn("state_dir", names)

    def test_uvicorn_run_accepts_the_programmatic_kwargs(self) -> None:
        signature = inspect.signature(uvicorn.run)
        signature.bind("main:app", host="127.0.0.1", port=8100, access_log=True)

    def test_exact_state_dir_is_used_by_the_worker_app(self) -> None:
        expected = Path("C:\\tmp\\ApplyMate\\runtime-state")
        config, server_class, control = self._patched_server()
        result = launcher.main(
            [
                "--state-dir",
                str(expected),
                "--host",
                "127.0.0.1",
                "--port",
                "8100",
            ]
        )
        self.assertEqual(result, 0)
        config.assert_called_once_with(
            "main:app", host="127.0.0.1", port=8100, access_log=True
        )
        server_class.assert_called_once_with(config.return_value)
        server_class.return_value.run.assert_called_once_with()
        control.assert_called_once_with(server_class.return_value)
        self.assertEqual(protected_token.state_dir_from_argv(), expected)

    def test_server_config_kwargs_are_pinned_30_6_compatible(self) -> None:
        """Only stable uvicorn 0.30.6 programmatic kwargs are used.

        Verified against the offline uvicorn 0.30.6 source: ``Config(app, *,
        host, port, access_log, ...)`` accepts these, has no ``--state-dir``
        CLI option, and does not parse ``sys.argv``. CLI-only flags are never
        passed.
        """
        config, _server_class, _control = self._patched_server()
        launcher.main(["--state-dir", "C:\\tmp\\state", "--port", "8100"])
        args, kwargs = config.call_args
        self.assertEqual(args, ("main:app",))
        self.assertEqual(set(kwargs), {"host", "port", "access_log"})
        self.assertNotIn("state_dir", kwargs)
        for cli_only in ("reload", "workers", "app_dir", "factory", "env_file"):
            self.assertNotIn(cli_only, kwargs)

    def test_attached_state_dir_form_is_normalized(self) -> None:
        expected = Path("C:\\tmp\\other-runtime-state")
        self._patched_server()
        launcher.main([f"--state-dir={expected}", "--port=8100"])
        self.assertEqual(protected_token.state_dir_from_argv(), expected)

    def test_no_environment_changes_and_loopback_enforced(self) -> None:
        before = dict(os.environ)
        config, server_class, _control = self._patched_server()
        launcher.main(["--state-dir", "C:\\tmp\\state", "--port", "8100"])
        self.assertEqual(dict(os.environ), before)
        server_class.return_value.run.assert_called_once_with()

        with self.assertRaises(SystemExit):
            launcher.main(
                [
                    "--state-dir",
                    "C:\\tmp\\state",
                    "--host",
                    "0.0.0.0",
                    "--port",
                    "8100",
                ]
            )
        # The rejected launch never reaches Uvicorn.
        server_class.return_value.run.assert_called_once_with()
        self.assertEqual(config.call_count, 1)

    def test_missing_state_dir_fails_before_uvicorn(self) -> None:
        config, server_class, _control = self._patched_server()
        with self.assertRaises(SystemExit):
            launcher.main(["--port", "8100"])
        config.assert_not_called()
        server_class.assert_not_called()


if __name__ == "__main__":
    unittest.main()
