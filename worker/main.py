import contextvars
import hmac
import json
import logging
import os
import sys
import time
import uuid
import ipaddress
import socket
import threading
from collections import deque
from datetime import datetime, timezone
from urllib.parse import urlparse

from dotenv import load_dotenv
from fastapi import BackgroundTasks, FastAPI, Header, HTTPException, Request
from pydantic import BaseModel
from protected_token import load_worker_hmac_secret, load_worker_token
from source_extract import MAX_BODY_BYTES, derive_key, extract_items, safe_url, verify_signature
from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import TimeoutError as PlaywrightTimeoutError
from playwright.sync_api import sync_playwright

load_dotenv()

WORKER_NAME = "applymate-browser"
WORKER_VERSION = "1.1.0"

# Placeholder values that must never authorize a request, whether supplied by a
# caller or configured for the worker. This is a denylist of known insecure
# defaults, not a substitute for provisioning a real secret.
INSECURE_WORKER_TOKENS = frozenset({
    "change-me",
    "changeme",
    "change_me",
    "change-me-now",
    "default",
    "secret",
    "password",
    "token",
    "admin",
    "test",
    "placeholder",
    "your-token-here",
    "replace-me",
})


def _is_insecure_token(value: object) -> bool:
    """Return True for missing, empty or known placeholder token values."""
    if not isinstance(value, str):
        return True
    normalized = value.strip().lower()
    return not normalized or normalized in INSECURE_WORKER_TOKENS


def _resolve_worker_token(raw: object) -> str | None:
    """Return a usable token, or None when configuration is insecure."""
    if _is_insecure_token(raw):
        return None
    return raw.strip()


# The token is read only from the Runtime Manager's DPAPI-protected record.
# There is no environment-variable or default-token fallback. Missing, corrupt
# or undecryptable records yield None and all authenticated endpoints fail closed.
WORKER_TOKEN = load_worker_token()
# Distinct HMAC secret for the Laravel ↔ Python extraction bridge. It is
# provisioned at first boot into the same CurrentUser DPAPI store. A missing
# record keeps the signed bridge fail-closed.
WORKER_HMAC_SECRET = load_worker_hmac_secret()
HEADLESS = os.getenv("HEADLESS", "true").lower() == "true"

# Bounded navigation timeout (ms) keeps requests responsive and prevents worker hangs.
# Callers (Laravel job) also enforce their own HTTP timeout; this is a defense-in-depth limit.
NAVIGATION_TIMEOUT_MS = int(os.getenv("NAVIGATION_TIMEOUT_MS", "15000"))
DEFAULT_ACTION_TIMEOUT_MS = int(os.getenv("DEFAULT_ACTION_TIMEOUT_MS", "10000"))

app = FastAPI(title="ApplyMate Browser Worker")

# Structured JSON logging (Step 5). One line per event on stdout; fields are
# whitelisted (ts/level/logger/message + correlation ids + outcome extras),
# so tokens and secrets can never reach the log through this formatter.
_request_id_ctx: contextvars.ContextVar[str] = contextvars.ContextVar("request_id", default="-")
_task_id_ctx: contextvars.ContextVar[str] = contextvars.ContextVar("task_id", default="-")


class JsonLogFormatter(logging.Formatter):
    _EXTRA_FIELDS = ("duration_ms", "outcome", "status", "method", "path")

    def format(self, record: logging.LogRecord) -> str:
        payload = {
            "ts": datetime.now(timezone.utc).isoformat(),
            "level": record.levelname,
            "logger": record.name,
            "message": record.getMessage(),
            "request_id": _request_id_ctx.get(),
            "task_id": _task_id_ctx.get(),
        }
        for field in self._EXTRA_FIELDS:
            if hasattr(record, field):
                payload[field] = getattr(record, field)
        return json.dumps(payload, default=str)


logger = logging.getLogger("applymate.worker")
logger.setLevel(logging.INFO)
logger.propagate = False
if not any(isinstance(h, logging.StreamHandler) for h in logger.handlers):
    _handler = logging.StreamHandler(sys.stdout)
    _handler.setFormatter(JsonLogFormatter())
    logger.addHandler(_handler)


@app.middleware("http")
async def request_context_middleware(request, call_next):
    """Attach a request id, time the request, and emit one structured line."""
    request_id = request.headers.get("X-Request-Id") or uuid.uuid4().hex
    token = _request_id_ctx.set(request_id)
    started = time.perf_counter()
    status = 500
    try:
        response = await call_next(request)
        status = response.status_code
        return response
    finally:
        duration_ms = round((time.perf_counter() - started) * 1000, 3)
        logger.info(
            "http_request",
            extra={
                "method": request.method,
                "path": request.url.path,
                "status": status,
                "duration_ms": duration_ms,
                "outcome": "success" if status < 400 else "error",
            },
        )
        _request_id_ctx.reset(token)

START_TIME = time.time()
# Required worker initialization is limited to loading valid configuration in
# this stage. A failed initialization never produces a `ready` response.
_INITIALIZATION_OK = WORKER_TOKEN is not None

# Runtime control state (D-06). All mutations are under one lock. No secret is
# stored here; control requests authenticate with the same protected token.
_CONTROL_LOCK = threading.Lock()
_WORKER_STATE = "accepting"  # accepting | draining | drained | exit_requested
_IN_FLIGHT = 0
# Cumulative task metrics, exposed (auth-guarded) via /control/status.
_METRICS = {"processed": 0, "failed": 0, "retries": 0}


def _record_metric(name: str) -> None:
    with _CONTROL_LOCK:
        if name in _METRICS:
            _METRICS[name] += 1


def _record_task_outcome(result: object) -> None:
    """Count a finished /tasks execution as processed or failed by status."""
    failed = isinstance(result, dict) and result.get("status") == "failed"
    _record_metric("failed" if failed else "processed")
_CONTROL_SERVER = None  # set by launcher.run_worker via set_control_server()

# Bounded replay guard for HMAC-signed source-extract payloads.
_SOURCE_NONCE_LOCK = threading.Lock()
_SOURCE_NONCES: set[str] = set()
_SOURCE_NONCE_ORDER: deque[str] = deque(maxlen=2048)


def set_control_server(server) -> None:
    """Attach the in-process Uvicorn server used for graceful exit requests."""
    global _CONTROL_SERVER
    with _CONTROL_LOCK:
        _CONTROL_SERVER = server


def _snapshot_locked() -> dict:
    """Build a snapshot; the caller must already hold _CONTROL_LOCK."""
    return {
        "state": _WORKER_STATE,
        "in_flight": _IN_FLIGHT,
        "admission_open": _WORKER_STATE == "accepting",
        "ready": _INITIALIZATION_OK and _WORKER_STATE == "accepting",
        "version": WORKER_VERSION,
        "metrics": dict(_METRICS),
    }


def control_snapshot() -> dict:
    with _CONTROL_LOCK:
        return _snapshot_locked()


def _request_graceful_exit() -> None:
    """Runs after the control response is sent; never kills a process."""
    with _CONTROL_LOCK:
        server = _CONTROL_SERVER
    if server is not None:
        server.should_exit = True


def _require_control_token(token: str) -> None:
    if not _token_matches(token):
        raise HTTPException(status_code=401, detail="Unauthorized")


def _token_matches(supplied: object) -> bool:
    """Constant-time check that never reveals which side failed."""
    if _is_insecure_token(supplied):
        return False
    if WORKER_TOKEN is None or _is_insecure_token(WORKER_TOKEN):
        return False
    return hmac.compare_digest(str(supplied).strip(), WORKER_TOKEN)


class TaskRequest(BaseModel):
    url: str
    task_type: str = "extract_job"


class RenderRequest(BaseModel):
    url: str
    max_bytes: int = 2 * 1024 * 1024


class DiagnosticEchoRequest(BaseModel):
    marker: str
    nonce: str


def _validate_diagnostic_value(name: str, value: object) -> str:
    """Validate a short caller-supplied diagnostic marker/nonce.

    This is intentionally narrow: no paths, URLs, commands or arbitrary payloads.
    """
    if not isinstance(value, str):
        raise HTTPException(status_code=400, detail=f"invalid_{name}")
    cleaned = value.strip()
    if not cleaned or len(cleaned) > 128:
        raise HTTPException(status_code=400, detail=f"invalid_{name}")
    for ch in cleaned:
        if not (ch.isalnum() or ch in "-_:."):
            raise HTTPException(status_code=400, detail=f"invalid_{name}")
    return cleaned


def _safe_url(url: str) -> bool:
    """Allow only public http(s) URLs; block localhost/private/reserved ranges (SSRF protection)."""
    try:
        parsed = urlparse(url)
    except Exception:
        return False
    if parsed.scheme not in ("http", "https"):
        return False
    if parsed.username or parsed.password:
        return False
    host = parsed.hostname
    if not host:
        return False
    if host.lower().rstrip(".") in ("localhost", "127.0.0.1", "::1", "0.0.0.0"):
        return False
    try:
        addresses = {
            info[4][0]
            for info in socket.getaddrinfo(host, None)
        }
    except Exception:
        # DNS resolution failure: treat as unsafe/unusable target for this worker.
        return False
    if not addresses:
        return False
    for ip in addresses:
        try:
            addr = ipaddress.ip_address(ip)
        except ValueError:
            return False
        if (
            not addr.is_global
            or addr.is_private
            or addr.is_loopback
            or addr.is_reserved
            or addr.is_link_local
            or addr.is_multicast
            or addr.is_unspecified
        ):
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


def _launch_browser(p):
    """Launch headless Chromium, using the bundled runtime when present.

    Slim installations omit the bundled browser payload and fall back to the
    system Microsoft Edge (preinstalled on Windows) or Google Chrome through
    Playwright's channel support. ``PLAYWRIGHT_CHANNEL`` can pin a channel.
    """
    channel = os.getenv("PLAYWRIGHT_CHANNEL", "").strip()
    if channel:
        return p.chromium.launch(headless=HEADLESS, channel=channel)
    executable = ""
    try:
        executable = p.chromium.executable_path
    except Exception:
        executable = ""
    if not executable or os.path.isfile(executable):
        try:
            return p.chromium.launch(headless=HEADLESS)
        except PlaywrightError as exc:
            if "executable doesn't exist" not in str(exc).lower():
                raise
    last_error = None
    for candidate in ("msedge", "chrome"):
        try:
            return p.chromium.launch(headless=HEADLESS, channel=candidate)
        except PlaywrightError as exc:
            last_error = exc
    if last_error is not None:
        raise last_error
    raise PlaywrightError("No bundled Chromium and no system Edge/Chrome browser is available.")


@app.get("/health")
def health():
    return {
        "status": "ok",
        "worker": WORKER_NAME,
        "version": WORKER_VERSION,
        "uptime_seconds": int(time.time() - START_TIME),
    }


@app.get("/health/ready")
def health_ready(x_worker_token: str = Header(default="")):
    """Authenticated readiness evidence for the Runtime Manager probe."""
    if not _token_matches(x_worker_token):
        raise HTTPException(status_code=401, detail="Unauthorized")

    ready = bool(_INITIALIZATION_OK)
    return {
        "status": "ok" if ready else "degraded",
        "worker": WORKER_NAME,
        "version": WORKER_VERSION,
        "uptime_seconds": int(time.time() - START_TIME),
        "readiness": "ready" if ready else "not_ready",
    }


@app.get("/control/status")
def control_status(x_worker_token: str = Header(default="")):
    """Authenticated lifecycle state for the Runtime Manager Stop flow."""
    _require_control_token(x_worker_token)
    return control_snapshot()


@app.post("/control/drain")
def control_drain(x_worker_token: str = Header(default="")):
    """Atomically close task admission. Idempotent and non-terminating."""
    _require_control_token(x_worker_token)
    global _WORKER_STATE
    with _CONTROL_LOCK:
        if _WORKER_STATE == "accepting":
            _WORKER_STATE = "draining"
        if _WORKER_STATE == "draining" and _IN_FLIGHT == 0:
            _WORKER_STATE = "drained"
        snapshot = _snapshot_locked()
    return {"status": snapshot["state"], "accepted": True, **snapshot}


@app.post("/control/exit")
def control_exit(background_tasks: BackgroundTasks, x_worker_token: str = Header(default="")):
    """Request graceful Uvicorn exit only after in-flight tasks reach zero."""
    _require_control_token(x_worker_token)
    global _WORKER_STATE
    with _CONTROL_LOCK:
        if _WORKER_STATE == "exit_requested":
            # Idempotent: a repeated authenticated request is success, not a
            # failure. Never re-schedule or kill anything.
            return {"status": "exiting", "idempotent": True, **_snapshot_locked()}
        if _WORKER_STATE != "drained" or _IN_FLIGHT != 0:
            raise HTTPException(status_code=409, detail="tasks_in_flight")
        _WORKER_STATE = "exit_requested"
        snapshot = _snapshot_locked()
    # BackgroundTasks run after the response has been sent.
    background_tasks.add_task(_request_graceful_exit)
    return {"status": "exiting", **snapshot}


@app.post("/diagnostic/echo")
def diagnostic_echo(req: DiagnosticEchoRequest, x_worker_token: str = Header(default="")):
    """Authenticated, local-only diagnostic echo for acceptance testing.

    This endpoint never launches a browser, never makes network requests, and
    never accesses files or executes commands. It echoes validated caller-supplied
    markers for synthetic workload verification.
    """
    # Production kill-switch: APPLYMATE_WORKER_DISABLE_DIAGNOSTIC_ECHO=1
    # removes the endpoint entirely (404). Default remains enabled but
    # token-authenticated, preserving isolated acceptance flows.
    if os.getenv("APPLYMATE_WORKER_DISABLE_DIAGNOSTIC_ECHO", "").strip().lower() in ("1", "true", "yes"):
        raise HTTPException(status_code=404, detail="Not Found")
    _require_control_token(x_worker_token)
    marker = _validate_diagnostic_value("marker", req.marker)
    nonce = _validate_diagnostic_value("nonce", req.nonce)
    return {
        "status": "ok",
        "marker": marker,
        "nonce": nonce,
        "pid": os.getpid(),
        "ts": int(time.time() * 1000),
        "worker": WORKER_NAME,
        "version": WORKER_VERSION,
    }


@app.post("/tasks")
def run_task(req: TaskRequest, x_worker_token: str = Header(default="")):
    """Authenticated task entry with drain admission control and in-flight tracking."""
    _require_control_token(x_worker_token)
    global _IN_FLIGHT, _WORKER_STATE
    with _CONTROL_LOCK:
        if _WORKER_STATE != "accepting":
            raise HTTPException(status_code=503, detail="draining")
        _IN_FLIGHT += 1
    task_token = _task_id_ctx.set(uuid.uuid4().hex[:12])
    try:
        result = _execute_task(req)
        _record_task_outcome(result)
        return result
    except Exception:
        _record_metric("failed")
        raise
    finally:
        _task_id_ctx.reset(task_token)
        with _CONTROL_LOCK:
            _IN_FLIGHT -= 1
            if _WORKER_STATE == "draining" and _IN_FLIGHT == 0:
                _WORKER_STATE = "drained"


@app.post("/render")
def render_page(req: RenderRequest, x_worker_token: str = Header(default="")):
    """Render one page in the browser and return the resulting HTML.

    Used by the job-source pipeline for JavaScript-rendered listings. It is
    read-only: the same SSRF guard and per-request interception as /tasks
    apply, no form is filled and nothing is submitted.
    """
    _require_control_token(x_worker_token)
    if not _safe_url(req.url):
        raise HTTPException(status_code=400, detail="unsafe_url")
    limit = max(1024, min(int(req.max_bytes), 4 * 1024 * 1024))
    try:
        with sync_playwright() as p:
            browser = _launch_browser(p)
            try:
                context = browser.new_context()
                page = context.new_page()
                page.set_default_navigation_timeout(NAVIGATION_TIMEOUT_MS)
                page.set_default_timeout(DEFAULT_ACTION_TIMEOUT_MS)

                def _route_handler(route):
                    if _safe_url(route.request.url):
                        route.continue_()
                    else:
                        route.abort()

                page.route("**/*", _route_handler)
                page.goto(req.url, timeout=NAVIGATION_TIMEOUT_MS, wait_until="domcontentloaded")
                html = page.content() or ""
            finally:
                browser.close()
    except (PlaywrightTimeoutError, PlaywrightError) as exc:
        error, category = _classify_exception(exc)
        raise HTTPException(status_code=502, detail={"error": error, "category": category})
    data = html.encode("utf-8")
    if len(data) > limit:
        return {"ok": False, "reason": "body_too_large", "bytes": len(data)}
    return {"ok": True, "url": req.url, "bytes": len(data), "html": html}


@app.post("/source-extract")
async def source_extract(request: Request):
    """HMAC-verified deterministic extraction from Laravel-validated HTML.

    No browser, no outbound network access, no code execution and no form
    submission. The payload is bounded and signatures are fail-closed.
    """
    body = await request.body()
    if len(body) > MAX_BODY_BYTES:
        raise HTTPException(status_code=413, detail="payload_too_large")
    try:
        key = derive_key(WORKER_HMAC_SECRET or "")
    except ValueError:
        raise HTTPException(status_code=401, detail="signing_key_unavailable")
    verified, reason = verify_signature(request.headers, body, key)
    if not verified:
        raise HTTPException(status_code=401, detail=reason)
    nonce = str(request.headers.get("X-ApplyMate-Nonce", "") or "")
    with _SOURCE_NONCE_LOCK:
        if nonce in _SOURCE_NONCES:
            raise HTTPException(status_code=401, detail="nonce_replayed")
        _SOURCE_NONCES.add(nonce)
        _SOURCE_NONCE_ORDER.append(nonce)
        if len(_SOURCE_NONCES) > 2048:
            _SOURCE_NONCES.discard(_SOURCE_NONCE_ORDER.popleft())
    try:
        payload = json.loads(body)
    except (ValueError, TypeError):
        raise HTTPException(status_code=400, detail="invalid_json")
    if not isinstance(payload, dict):
        raise HTTPException(status_code=400, detail="invalid_payload")
    html = payload.get("html")
    selectors = payload.get("selectors")
    base_url = payload.get("base_url", "")
    if not isinstance(html, str) or not isinstance(selectors, dict) or not isinstance(base_url, str):
        raise HTTPException(status_code=400, detail="invalid_payload")
    if base_url == "" or safe_url(base_url) is None:
        raise HTTPException(status_code=400, detail="unsafe_base_url")
    try:
        items = extract_items(html, selectors, base_url)
    except ValueError as exc:
        raise HTTPException(status_code=422, detail=str(exc))
    return {"ok": True, "count": len(items), "items": items}


def _execute_task(req: TaskRequest):
    """
    Run a browser task. Supported task types:
      - extract_job: best-effort public job detail extraction (read-only).
      - analyze_apply_form: read-only detection of application form fields and
        blockers (login/CAPTCHA/Cloudflare/anti-bot). NEVER submits forms or
        bypasses protections. Returns field metadata for assisted mapping only.
    """
    # Authentication is enforced by run_task before this helper is called.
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
                browser = _launch_browser(p)
                context = browser.new_context()
                page = context.new_page()
                page.set_default_navigation_timeout(NAVIGATION_TIMEOUT_MS)
                page.set_default_timeout(DEFAULT_ACTION_TIMEOUT_MS)

                def _route_handler(route):
                    if _safe_url(route.request.url):
                        route.continue_()
                    else:
                        route.abort()

                # Revalidate every navigation target, including redirects and
                # subresources, before Playwright follows it.
                page.route("**/*", _route_handler)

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
                _record_metric("retries")
                continue
            break

    if last_exc is not None:
        cat, msg = _classify_exception(last_exc)
        result["status"] = "failed"
        result["error"] = msg
        result["error_category"] = cat
        result["attempts"] = max_attempts
    return result
