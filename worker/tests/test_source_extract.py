"""Isolated tests for the HMAC-verified Laravel ↔ Python extraction bridge.

No socket, browser or external network is used. A synthetic token is injected
into module globals and restored after every test.
"""

import hashlib
import hmac
import json
import time
import unittest

import main  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402
from source_extract import derive_key, extract_items, safe_url  # noqa: E402

TEST_TOKEN = "isolated-source-test-token-4b8e2d17"
TEST_HMAC_SECRET = "isolated-hmac-secret-9c2f7a41be"
HTML = (
    '<div class="jobs"><div class="job-card"><h2 class="job-title">Engineer</h2>'
    '<span class="company">Example Co</span><p class="description">Build things</p>'
    '<a class="job-link" href="/jobs/1">Open</a></div></div>'
)
SELECTORS = {
    "listing_container": "div.job-card",
    "job_link": "a.job-link",
    "title": "h2.job-title",
    "company": "span.company",
    "description": "p.description",
}


class SourceExtractTest(unittest.TestCase):
    def setUp(self):
        self.original_token = main.WORKER_TOKEN
        self.original_hmac = main.WORKER_HMAC_SECRET
        main.WORKER_TOKEN = TEST_TOKEN
        main.WORKER_HMAC_SECRET = TEST_HMAC_SECRET
        self.client = TestClient(main.app)
        self.key = derive_key(TEST_HMAC_SECRET)
        with main._SOURCE_NONCE_LOCK:
            main._SOURCE_NONCES.clear()
            main._SOURCE_NONCE_ORDER.clear()

    def tearDown(self):
        self.client.close()
        main.WORKER_TOKEN = self.original_token
        main.WORKER_HMAC_SECRET = self.original_hmac
        with main._SOURCE_NONCE_LOCK:
            main._SOURCE_NONCES.clear()
            main._SOURCE_NONCE_ORDER.clear()

    def _signed(self, payload, *, nonce="nonce-abcdef12", timestamp=None, signature=None):
        body = json.dumps(payload, separators=(",", ":"), sort_keys=True).encode("utf-8")
        ts = str(int(timestamp if timestamp is not None else time.time()))
        canonical = f"{ts}\n{nonce}\n".encode("utf-8") + body
        sig = signature or hmac.new(self.key, canonical, hashlib.sha256).hexdigest()
        return body, {
            "X-ApplyMate-Timestamp": ts,
            "X-ApplyMate-Nonce": nonce,
            "X-ApplyMate-Signature": sig,
            "Content-Type": "application/json",
        }

    def _payload(self, **overrides):
        payload = {"html": HTML, "selectors": SELECTORS, "base_url": "https://example.com"}
        payload.update(overrides)
        return payload

    def test_valid_signed_payload_extracts_items(self):
        body, headers = self._signed(self._payload())
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 200, response.text)
        self.assertEqual(response.json()["count"], 1)
        self.assertEqual(response.json()["items"][0]["title"], "Engineer")
        self.assertEqual(response.json()["items"][0]["source_url"], "https://example.com/jobs/1")

    def test_missing_hmac_secret_fails_closed(self):
        main.WORKER_HMAC_SECRET = None
        body, headers = self._signed(self._payload())
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "signing_key_unavailable")
        main.WORKER_HMAC_SECRET = TEST_HMAC_SECRET

    def test_missing_or_invalid_signature_is_rejected(self):
        body, headers = self._signed(self._payload(), signature="0" * 64)
        self.assertEqual(self.client.post("/source-extract", content=body, headers=headers).status_code, 401)
        body, headers = self._signed(self._payload())
        headers.pop("X-ApplyMate-Signature")
        self.assertEqual(self.client.post("/source-extract", content=body, headers=headers).status_code, 401)

    def test_stale_timestamp_is_rejected(self):
        body, headers = self._signed(self._payload(), timestamp=time.time() - 1000)
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "timestamp_out_of_window")

    def test_nonce_replay_is_rejected(self):
        body, headers = self._signed(self._payload())
        self.assertEqual(self.client.post("/source-extract", content=body, headers=headers).status_code, 200)
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 401)
        self.assertEqual(response.json()["detail"], "nonce_replayed")

    def test_oversized_payload_is_rejected(self):
        body, headers = self._signed({"html": "x" * (2 * 1024 * 1024 + 1), "selectors": {}, "base_url": ""})
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 413)

    def test_unsafe_base_url_is_rejected(self):
        body, headers = self._signed(self._payload(base_url="http://127.0.0.1:8000"))
        response = self.client.post("/source-extract", content=body, headers=headers)
        self.assertEqual(response.status_code, 400)
        self.assertEqual(response.json()["detail"], "unsafe_base_url")

    def test_code_in_selectors_is_rejected(self):
        with self.assertRaises(ValueError):
            extract_items(HTML, {"job_link": "a:eval(alert(1))", "title": "h2"})
        self.assertIsNone(safe_url("file:///etc/passwd"))
        self.assertIsNone(safe_url("http://169.254.169.254/latest/meta-data"))


if __name__ == "__main__":
    unittest.main()
