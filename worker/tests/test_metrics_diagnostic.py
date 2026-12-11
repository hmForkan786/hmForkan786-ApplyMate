"""Step 5 regression tests: diagnostic-echo guard, metrics, JSON logging.

In-process ASGI client only; module globals are injected and restored.
No socket, browser launch, or external service is involved (the metrics
failure case uses an unsafe URL, which _execute_task rejects before any
browser work).
"""

import json
import logging
import os
import unittest
from unittest import mock

TEST_TOKEN = "isolated-test-token-9f3a7c21"

import main  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402


class MetricsDiagnosticTest(unittest.TestCase):
    def setUp(self):
        self._orig_token = main.WORKER_TOKEN
        self._orig_init = main._INITIALIZATION_OK
        self._orig_metrics = dict(main._METRICS)
        main.WORKER_TOKEN = TEST_TOKEN
        main._INITIALIZATION_OK = True
        main._METRICS.update({"processed": 0, "failed": 0, "retries": 0})
        self.client = TestClient(main.app)
        self.auth = {"X-Worker-Token": TEST_TOKEN}

    def tearDown(self):
        self.client.close()
        main.WORKER_TOKEN = self._orig_token
        main._INITIALIZATION_OK = self._orig_init
        main._METRICS.clear()
        main._METRICS.update(self._orig_metrics)

    # -- diagnostic echo guard -------------------------------------------

    def test_diagnostic_echo_requires_token(self):
        payload = {"marker": "probe", "nonce": "n-1"}
        self.assertEqual(self.client.post("/diagnostic/echo", json=payload).status_code, 401)
        self.assertEqual(
            self.client.post("/diagnostic/echo", json=payload, headers={"X-Worker-Token": "wrong"}).status_code,
            401,
        )
        ok = self.client.post("/diagnostic/echo", json=payload, headers=self.auth)
        self.assertEqual(ok.status_code, 200)
        self.assertEqual(ok.json()["marker"], "probe")

    def test_diagnostic_echo_disabled_by_env_returns_404(self):
        with mock.patch.dict(os.environ, {"APPLYMATE_WORKER_DISABLE_DIAGNOSTIC_ECHO": "1"}):
            resp = self.client.post(
                "/diagnostic/echo",
                json={"marker": "probe", "nonce": "n-1"},
                headers=self.auth,
            )
        self.assertEqual(resp.status_code, 404)

    # -- metrics ----------------------------------------------------------

    def test_control_status_exposes_metrics_and_is_auth_guarded(self):
        self.assertEqual(self.client.get("/control/status").status_code, 401)

        resp = self.client.get("/control/status", headers=self.auth)
        self.assertEqual(resp.status_code, 200)
        body = resp.json()
        self.assertIn("in_flight", body)
        self.assertEqual(body["in_flight"], 0)
        self.assertEqual(body["metrics"], {"processed": 0, "failed": 0, "retries": 0})

    def test_failed_task_increments_failed_metric(self):
        resp = self.client.post(
            "/tasks",
            json={"url": "file:///etc/passwd", "task_type": "extract_job"},
            headers=self.auth,
        )
        self.assertEqual(resp.status_code, 200)
        self.assertEqual(resp.json()["status"], "failed")
        self.assertEqual(main._METRICS["failed"], 1)
        self.assertEqual(main._METRICS["processed"], 0)

    def test_record_task_outcome_counts_completed_as_processed(self):
        main._record_task_outcome({"status": "completed"})
        main._record_task_outcome({"status": "failed"})
        self.assertEqual(main._METRICS, {"processed": 1, "failed": 1, "retries": 0})

    # -- structured logging ----------------------------------------------

    def test_json_log_formatter_whitelists_fields_and_never_emits_secrets(self):
        record = logging.LogRecord(
            name="applymate.worker",
            level=logging.INFO,
            pathname=__file__,
            lineno=1,
            msg="http_request",
            args=(),
            exc_info=None,
        )
        record.duration_ms = 12.5
        record.outcome = "success"
        record.status = 200
        record.method = "GET"
        record.path = "/health"
        record.token = "should-not-appear"  # not whitelisted

        out = main.JsonLogFormatter().format(record)
        parsed = json.loads(out)

        self.assertEqual(parsed["message"], "http_request")
        self.assertEqual(parsed["level"], "INFO")
        self.assertIn("request_id", parsed)
        self.assertIn("task_id", parsed)
        self.assertEqual(parsed["duration_ms"], 12.5)
        self.assertEqual(parsed["outcome"], "success")
        self.assertNotIn("should-not-appear", out)
        self.assertNotIn("token", parsed)


if __name__ == "__main__":
    unittest.main()
