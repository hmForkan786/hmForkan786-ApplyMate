"""Isolated tests for the authenticated worker readiness endpoint.

These tests use FastAPI's in-process ASGI test client. No socket is opened, no
worker process is started, and no external service is contacted. A synthetic
token is injected through the imported module's configuration globals and is
restored after every test.
"""

import logging
import unittest
from unittest import mock

# Synthetic token injected only into module globals. The Worker no longer
# supports environment-token configuration.
TEST_TOKEN = "isolated-test-token-9f3a7c21"

import main  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402


class CapturingHandler(logging.Handler):
    def __init__(self):
        super().__init__()
        self.messages = []

    def emit(self, record):
        try:
            self.messages.append(record.getMessage())
        except Exception:
            pass


class HealthReadyTest(unittest.TestCase):
    def setUp(self):
        self.original_token = main.WORKER_TOKEN
        self.original_initialization = main._INITIALIZATION_OK
        main.WORKER_TOKEN = TEST_TOKEN
        main._INITIALIZATION_OK = True
        self.client = TestClient(main.app)

    def tearDown(self):
        self.client.close()
        main.WORKER_TOKEN = self.original_token
        main._INITIALIZATION_OK = self.original_initialization

    def _get_ready(self, token=None, headers=None):
        if headers is not None:
            return self.client.get("/health/ready", headers=headers)
        if token is None:
            return self.client.get("/health/ready")
        return self.client.get("/health/ready", headers={"X-WORKER-TOKEN": token})

    def test_correct_token_returns_200(self):
        response = self._get_ready(TEST_TOKEN)
        self.assertEqual(response.status_code, 200)
        self.assertEqual(response.json()["readiness"], "ready")
        self.assertEqual(response.json()["status"], "ok")

    def test_missing_token_returns_401(self):
        response = self._get_ready()
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "Unauthorized")

    def test_incorrect_token_returns_401(self):
        response = self._get_ready("definitely-wrong-token")
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "Unauthorized")

    def test_empty_configured_token_is_rejected(self):
        main.WORKER_TOKEN = ""
        self.assertEqual(self._get_ready("anything").status_code, 401)
        self.assertIsNone(main._resolve_worker_token(""))

    def test_empty_supplied_token_is_rejected(self):
        response = self._get_ready("")
        self.assertEqual(response.status_code, 401)

    def test_change_me_configured_token_is_rejected(self):
        main.WORKER_TOKEN = "change-me"
        self.assertEqual(self._get_ready("change-me").status_code, 401)
        self.assertIsNone(main._resolve_worker_token("change-me"))

    def test_change_me_supplied_token_is_rejected(self):
        main.WORKER_TOKEN = TEST_TOKEN
        self.assertEqual(self._get_ready("change-me").status_code, 401)

    def test_known_placeholder_tokens_are_rejected(self):
        for placeholder in sorted(main.INSECURE_WORKER_TOKENS):
            with self.subTest(placeholder=placeholder):
                self.assertEqual(self._get_ready(placeholder).status_code, 401)
                self.assertIsNone(main._resolve_worker_token(placeholder))
        self.assertIsNone(main._resolve_worker_token(None))
        self.assertIsNone(main._resolve_worker_token("   "))

    def test_token_not_disclosed_in_responses(self):
        success = self._get_ready(TEST_TOKEN)
        failure = self._get_ready("wrong-token")
        for response in (success, failure):
            self.assertNotIn(TEST_TOKEN, response.text)
            self.assertNotIn("X-WORKER-TOKEN", response.text)
            self.assertNotIn("compare", response.text.lower())

    def test_tasks_authentication_unchanged(self):
        # A wrong token is still rejected.
        wrong = self.client.post(
            "/tasks",
            json={"url": "http://127.0.0.1/blocked"},
            headers={"X-WORKER-TOKEN": "wrong-token"},
        )
        self.assertEqual(wrong.status_code, 401)

        # A valid token still passes authentication. The URL is rejected by the
        # existing SSRF guard before any browser is launched.
        valid = self.client.post(
            "/tasks",
            json={"url": "http://127.0.0.1/blocked"},
            headers={"X-WORKER-TOKEN": TEST_TOKEN},
        )
        self.assertEqual(valid.status_code, 200)
        self.assertEqual(valid.json()["status"], "failed")
        self.assertEqual(valid.json()["error_category"], "unsafe_url")

    def test_health_endpoint_behavior_unchanged(self):
        response = self.client.get("/health")
        self.assertEqual(response.status_code, 200)
        body = response.json()
        self.assertEqual(body["status"], "ok")
        self.assertEqual(body["worker"], main.WORKER_NAME)
        self.assertEqual(body["version"], main.WORKER_VERSION)
        self.assertIsInstance(body["uptime_seconds"], int)
        self.assertNotIn("readiness", body)

    def test_failed_initialization_does_not_claim_readiness(self):
        main._INITIALIZATION_OK = False
        response = self._get_ready(TEST_TOKEN)
        self.assertEqual(response.status_code, 200)
        body = response.json()
        self.assertEqual(body["readiness"], "not_ready")
        self.assertEqual(body["status"], "degraded")

    def test_readiness_response_uses_worker_name_and_version(self):
        body = self._get_ready(TEST_TOKEN).json()
        self.assertEqual(set(body), {
            "status",
            "worker",
            "version",
            "uptime_seconds",
            "readiness",
        })
        self.assertEqual(body["worker"], main.WORKER_NAME)
        self.assertEqual(body["version"], main.WORKER_VERSION)
        self.assertEqual(body["worker"], "applymate-browser")
        self.assertEqual(body["version"], "1.1.0")

    def test_no_token_in_captured_logs(self):
        handler = CapturingHandler()
        root = logging.getLogger()
        root.addHandler(handler)
        try:
            self._get_ready(TEST_TOKEN)
            self._get_ready("wrong-token")
            self.client.post(
                "/tasks",
                json={"url": "http://127.0.0.1/blocked"},
                headers={"X-WORKER-TOKEN": TEST_TOKEN},
            )
        finally:
            root.removeHandler(handler)

        joined = "\n".join(handler.messages)
        self.assertNotIn(TEST_TOKEN, joined)
        self.assertNotIn("change-me", joined)

    def test_tasks_reject_when_protected_token_unavailable(self):
        main.WORKER_TOKEN = None
        main._INITIALIZATION_OK = False
        response = self.client.post(
            "/tasks",
            json={"url": "http://127.0.0.1/blocked"},
            headers={"X-WORKER-TOKEN": TEST_TOKEN},
        )
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "Unauthorized")

    def test_health_ready_rejects_when_protected_token_unavailable(self):
        main.WORKER_TOKEN = None
        main._INITIALIZATION_OK = False
        self.assertEqual(self._get_ready(TEST_TOKEN).status_code, 401)

    def test_no_environment_token_fallback(self):
        import os
        with mock.patch.dict(os.environ, {"WORKER_TOKEN": TEST_TOKEN}):
            main.WORKER_TOKEN = None
            main._INITIALIZATION_OK = False
            self.assertEqual(self._get_ready(TEST_TOKEN).status_code, 401)


if __name__ == "__main__":
    unittest.main()
