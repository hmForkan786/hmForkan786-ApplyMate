import os
import time
import ipaddress
import socket
from urllib.parse import urlparse

from dotenv import load_dotenv
from fastapi import FastAPI, Header, HTTPException
from pydantic import BaseModel
from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import TimeoutError as PlaywrightTimeoutError
from playwright.sync_api import sync_playwright

load_dotenv()

WORKER_TOKEN = os.getenv("WORKER_TOKEN", "change-me")
HEADLESS = os.getenv("HEADLESS", "true").lower() == "true"

# Bounded navigation timeout (ms) keeps requests responsive and prevents worker hangs.
# Callers (Laravel job) also enforce their own HTTP timeout; this is a defense-in-depth limit.
NAVIGATION_TIMEOUT_MS = int(os.getenv("NAVIGATION_TIMEOUT_MS", "15000"))
DEFAULT_ACTION_TIMEOUT_MS = int(os.getenv("DEFAULT_ACTION_TIMEOUT_MS", "10000"))

app = FastAPI(title="ApplyMate Browser Worker")

WORKER_VERSION = "1.1.0"
START_TIME = time.time()


class TaskRequest(BaseModel):
    url: str
    task_type: str = "extract_job"


def _safe_url(url: str) -> bool:
    """Allow only public http(s) URLs; block localhost/private/reserved ranges (SSRF protection)."""
    try:
        parsed = urlparse(url)
    except Exception:
        return False
    if parsed.scheme not in ("http", "https"):
        return False
    host = parsed.hostname
    if not host:
        return False
    if host.lower() in ("localhost", "127.0.0.1", "::1"):
        return False
    try:
        ip = socket.gethostbyname(host)
    except Exception:
        # DNS resolution failure: treat as unsafe/unusable target for this worker.
        return False
    try:
        addr = ipaddress.ip_address(ip)
    except ValueError:
        return False
    if addr.is_private or addr.is_loopback or addr.is_reserved or addr.is_link_local:
        return False
    return True


def _classify_exception(exc: Exception) -> tuple[str, str]:
    """Return (error_category, user_safe_message) without leaking sensitive details."""
    if isinstance(exc, PlaywrightTimeoutError):
        return "timeout", "Page load timed out."
    if isinstance(exc, PlaywrightError):
        msg = str(exc).lower()
        if "net::err_name_not_resolved" in msg or "dns" in msg:
            return "dns", "DNS resolution failed."
        if "net::err_connection_refused" in msg or "net::err_connection_reset" in msg or "connection" in msg:
            return "network", "Network connection error."
        if "net::err_" in msg:
            return "network", "Network/page load error."
        return "browser_error", "Browser/page processing error."
    return "unexpected", "Unexpected worker error."


@app.get("/health")
def health():
    return {
        "status": "ok",
        "worker": "applymate-browser",
        "version": WORKER_VERSION,
        "uptime_seconds": int(time.time() - START_TIME),
    }


@app.post("/tasks")
def run_task(req: TaskRequest, x_worker_token: str = Header(default="")):
    """
    Run a browser task. Supported task types:
      - extract_job: best-effort public job detail extraction (read-only).
      - analyze_apply_form: read-only detection of application form fields and
        blockers (login/CAPTCHA/Cloudflare/anti-bot). NEVER submits forms or
        bypasses protections. Returns field metadata for assisted mapping only.
    """
    if x_worker_token != WORKER_TOKEN:
        raise HTTPException(status_code=401, detail="Unauthorized")

    if not _safe_url(req.url):
        return {"status": "failed", "error": "Unsafe or invalid URL.", "error_category": "unsafe_url"}

    result = {
        "status": "completed",
        "url": req.url,
        "title": None,
        "company": None,
        "location": None,
        "description": None,
        "needs_user_action": False,
        "error": None,
        "error_category": None,
        "task_type": req.task_type,
    }

    # Bounded retry for transient navigation/load issues only (no URL safety bypass).
    max_attempts = 2
    last_exc: Exception | None = None

    for attempt in range(1, max_attempts + 1):
        browser = None
        try:
            with sync_playwright() as p:
                browser = p.chromium.launch(headless=HEADLESS)
                context = browser.new_context()
                page = context.new_page()
                page.set_default_navigation_timeout(NAVIGATION_TIMEOUT_MS)
                page.set_default_timeout(DEFAULT_ACTION_TIMEOUT_MS)

                page.goto(req.url, timeout=NAVIGATION_TIMEOUT_MS, wait_until="domcontentloaded")

                title = page.title()
                result["title"] = title or None

                # Shared meta helper
                def meta(name):
                    try:
                        return page.locator(
                            f'meta[property="{name}"], meta[name="{name}"]'
                        ).first.get_attribute("content")
                    except Exception:
                        return None

                if req.task_type == "analyze_apply_form":
                    # Read-only form analysis for execution assistance.
                    # Detect blockers that require manual user action.
                    blockers = []
                    page_text = ""
                    try:
                        page_text = (page.content() or "").lower()
                    except Exception:
                        page_text = ""

                    if page.locator('input[type="password"]').count() > 0:
                        blockers.append("login_required")
                    # Common CAPTCHA / anti-bot indicators (detection only, no bypass).
                    captcha_markers = [
                        "captcha", "g-recaptcha", "hcaptcha", "cf-turnstile",
                        "challenge-platform", "arkose", "funcaptcha",
                    ]
                    for marker in captcha_markers:
                        try:
                            if marker in page_text or page.locator(
                                f"[class*='{marker}'], [id*='{marker}'], iframe[src*='{marker}']"
                            ).count() > 0:
                                blockers.append("captcha_or_challenge")
                                break
                        except Exception:
                            pass
                    cloudflare_markers = ["cloudflare", "just a moment", "cf-browser-verification"]
                    for marker in cloudflare_markers:
                        if marker in page_text:
                            blockers.append("cloudflare_or_bot_protection")
                            break

                    # Collect visible form fields (best-effort, read-only).
                    fields = []
                    try:
                        inputs = page.locator("input, textarea, select")
                        count = min(inputs.count(), 60)
                        for i in range(count):
                            el = inputs.nth(i)
                            try:
                                tag = el.evaluate("e => e.tagName.toLowerCase()")
                                ftype = (el.get_attribute("type") or tag or "").lower()
                                if ftype in ("hidden", "submit", "button", "image", "reset"):
                                    continue
                                name = el.get_attribute("name") or ""
                                fid = el.get_attribute("id") or ""
                                placeholder = el.get_attribute("placeholder") or ""
                                required = el.get_attribute("required") is not None
                                label = ""
                                if fid:
                                    try:
                                        lbl = page.locator(f"label[for='{fid}']")
                                        if lbl.count() > 0:
                                            label = lbl.first.inner_text().strip()[:120]
                                    except Exception:
                                        label = ""
                                fields.append({
                                    "tag": tag,
                                    "type": ftype,
                                    "name": name[:120],
                                    "id": fid[:120],
                                    "label": label,
                                    "placeholder": placeholder[:120],
                                    "required": required,
                                })
                            except Exception:
                                continue
                    except Exception:
                        fields = []

                    blockers = list(dict.fromkeys(blockers))
                    supported = len(fields) > 0 and len(blockers) == 0
                    if blockers:
                        result["needs_user_action"] = True
                        result["status"] = "needs_user_action"
                        result["error"] = "Manual action required: " + ", ".join(blockers)
                        result["error_category"] = "manual_action"
                    result["analysis"] = {
                        "supported": supported,
                        "blockers": blockers,
                        "fields": fields,
                        "manual_steps": [] if supported else [
                            "Open the application page manually.",
                            "Complete login, CAPTCHA, or anti-bot checks yourself.",
                            "Fill fields using the reviewed mapping values.",
                            "Submit only after your explicit review and confirmation.",
                        ],
                    }
                    browser.close()
                    return result

                # Default: extract_job (existing behavior)
                # Detect login requirement
                if page.locator('input[type="password"]').count() > 0:
                    result["needs_user_action"] = True
                    result["status"] = "needs_user_action"
                    result["error"] = "Login required; manual action needed."
                    result["error_category"] = "manual_action"
                    browser.close()
                    return result

                if not result["title"]:
                    result["title"] = meta("og:title")

                # Description
                desc = meta("og:description") or meta("description")
                if desc:
                    result["description"] = desc[:4000]

                # Heuristic: look for company/location in common selectors
                for sel in [".company", ".company-name", "[class*='company']"]:
                    try:
                        if page.locator(sel).count() > 0:
                            result["company"] = page.locator(sel).first.inner_text().strip()
                            break
                    except Exception:
                        pass
                for sel in [".location", "[class*='location']"]:
                    try:
                        if page.locator(sel).count() > 0:
                            result["location"] = page.locator(sel).first.inner_text().strip()
                            break
                    except Exception:
                        pass

                browser.close()
                result["status"] = "completed"
                result["error"] = None
                result["error_category"] = None
                result["attempts"] = attempt
                return result

        except Exception as e:
            last_exc = e
            # Ensure browser resources are released on failure.
            try:
                if browser is not None:
                    browser.close()
            except Exception:
                pass
            # Retry only for transient timeout/network-class errors within bound.
            cat, _msg = _classify_exception(e)
            if attempt < max_attempts and cat in ("timeout", "network", "dns"):
                continue
            break

    if last_exc is not None:
        cat, msg = _classify_exception(last_exc)
        result["status"] = "failed"
        result["error"] = msg
        result["error_category"] = cat
        result["attempts"] = max_attempts
    return result
