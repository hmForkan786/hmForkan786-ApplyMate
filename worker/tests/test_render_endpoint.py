"""Isolated tests for the authenticated /render endpoint.

FastAPI's in-process ASGI client is used; no browser is launched and no
network is contacted. The Playwright context manager is replaced with a
minimal fake for the success path, and the SSRF guard is exercised with a
loopback URL before any browser would start.
"""

import unittest
from unittest import mock

TEST_TOKEN = "isolated-test-token-9f3a7c21"

import main  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402


class _FakePage:
    def __init__(self):
        self.routes = []

    def set_default_navigation_timeout(self, _ms):
        pass

    def set_default_timeout(self, _ms):
        pass

    def route(self, pattern, handler):
        self.routes.append((pattern, handler))

    def goto(self, url, timeout=None, wait_until=None):
        self.url = url

    def content(self):
        return "<html><body><h1>Rendered</h1></body></html>"


class _FakeContext:
    def __init__(self, page):
        self.page = page

    def new_page(self):
        return self.page


class _FakeBrowser:
    def __init__(self, page):
        self.page = page
        self.closed = False

    def new_context(self):
        return _FakeContext(self.page)

    def close(self):
        self.closed = True


class _FakeChromium:
    def __init__(self, browser):
        self.browser = browser

    def launch(self, headless=True):
        return self.browser


class _FakePlaywright:
    def __init__(self, browser):
        self.chromium = _FakeChromium(browser)


class _FakePlaywrightManager:
    def __init__(self, browser):
        self.browser = browser

    def __enter__(self):
        return _FakePlaywright(self.browser)

    def __exit__(self, *exc):
        return False


class RenderEndpointTest(unittest.TestCase):
    def setUp(self):
        self.original_token = main.WORKER_TOKEN
        main.WORKER_TOKEN = TEST_TOKEN
        self.client = TestClient(main.app)

    def tearDown(self):
        self.client.close()
        main.WORKER_TOKEN = self.original_token

    def test_missing_or_wrong_token_is_rejected(self):
        payload = {"url": "https://example.com/jobs"}
        self.assertEqual(self.client.post("/render", json=payload).status_code, 401)
        self.assertEqual(
            self.client.post("/render", json=payload, headers={"X-WORKER-TOKEN": "wrong"}).status_code,
            401,
        )

    def test_unsafe_url_is_rejected_before_browser_launch(self):
        response = self.client.post(
            "/render",
            json={"url": "http://127.0.0.1/secret"},
            headers={"X-WORKER-TOKEN": TEST_TOKEN},
        )
        self.assertEqual(response.status_code, 400)
        self.assertEqual(response.json()["detail"], "unsafe_url")

    def test_render_returns_page_html(self):
        page = _FakePage()
        browser = _FakeBrowser(page)
        manager = _FakePlaywrightManager(browser)
        original_safe = main._safe_url
        main._safe_url = lambda _url: True
        try:
            with mock.patch.object(main, "sync_playwright", lambda: manager):
                response = self.client.post(
                    "/render",
                    json={"url": "https://example.com/jobs"},
                    headers={"X-WORKER-TOKEN": TEST_TOKEN},
                )
        finally:
            main._safe_url = original_safe

        self.assertEqual(response.status_code, 200)
        body = response.json()
        self.assertTrue(body["ok"])
        self.assertIn("Rendered", body["html"])
        self.assertTrue(browser.closed)
        # The request interceptor must be installed for every render.
        self.assertEqual(len(page.routes), 1)
        self.assertEqual(page.routes[0][0], "**/*")


if __name__ == "__main__":
    unittest.main()
