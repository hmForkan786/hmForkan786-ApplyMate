"""HMAC-verified, deterministic extraction bridge for Laravel job sources.

This module never launches a browser, never executes generated code and never
submits forms. It only extracts structured fields from a bounded HTML payload
that Laravel has already fetched through its SSRF-safe validation service.
"""

import hashlib
import hmac
import ipaddress
import re
import time
from html.parser import HTMLParser
from urllib.parse import urljoin, urlparse

MAX_BODY_BYTES = 2 * 1024 * 1024
MAX_ITEMS = 10
TIMESTAMP_TOLERANCE_SECONDS = 120
SIGNATURE_HEADER = "X-ApplyMate-Signature"
TIMESTAMP_HEADER = "X-ApplyMate-Timestamp"
NONCE_HEADER = "X-ApplyMate-Nonce"
KEY_CONTEXT = b"applymate-source-extract-v1"

_TIMESTAMP_RE = re.compile(r"^\d{10}$")
_NONCE_RE = re.compile(r"^[A-Za-z0-9_-]{8,128}$")
_SIGNATURE_RE = re.compile(r"^[0-9a-f]{64}$")
_BLOCKED_HOSTS = frozenset({"localhost", "metadata", "metadata.google.internal", "instance-data"})
_FORBIDDEN_SELECTOR = re.compile(r"(eval|exec|system|passthru|shell_exec|javascript:|data:|expression\s*\()", re.I)


def derive_key(token: str) -> bytes:
    """Derive a domain-separated signing key from the protected worker token."""
    if not isinstance(token, str) or not token.strip():
        raise ValueError("missing_worker_token")
    return hmac.new(token.strip().encode("utf-8"), KEY_CONTEXT, hashlib.sha256).digest()


def verify_signature(headers, body: bytes, key: bytes, now: int | None = None) -> tuple[bool, str]:
    """Verify timestamp, nonce and HMAC over `timestamp\\nnonce\\nbody`."""
    if not isinstance(body, (bytes, bytearray)) or len(body) > MAX_BODY_BYTES:
        return False, "invalid_body"
    timestamp = str(headers.get(TIMESTAMP_HEADER, "") or "")
    nonce = str(headers.get(NONCE_HEADER, "") or "")
    signature = str(headers.get(SIGNATURE_HEADER, "") or "").lower()
    if _TIMESTAMP_RE.fullmatch(timestamp) is None:
        return False, "invalid_timestamp"
    if _NONCE_RE.fullmatch(nonce) is None:
        return False, "invalid_nonce"
    if _SIGNATURE_RE.fullmatch(signature) is None:
        return False, "invalid_signature"
    current = int(now if now is not None else time.time())
    if abs(current - int(timestamp)) > TIMESTAMP_TOLERANCE_SECONDS:
        return False, "timestamp_out_of_window"
    canonical = f"{timestamp}\n{nonce}\n".encode("utf-8") + bytes(body)
    expected = hmac.new(key, canonical, hashlib.sha256).hexdigest()
    if not hmac.compare_digest(expected, signature):
        return False, "signature_mismatch"
    return True, "ok"


def safe_url(value: str, base: str = "") -> str | None:
    """Reject non-http(s), credentialed and SSRF-target URLs (string level)."""
    try:
        full = urljoin(base, value)
        parts = urlparse(full)
    except ValueError:
        return None
    if parts.scheme.lower() not in {"http", "https"}:
        return None
    if parts.username or parts.password:
        return None
    host = (parts.hostname or "").lower().rstrip(".")
    if not host or host in _BLOCKED_HOSTS or host.endswith(".localhost") or host.endswith(".internal"):
        return None
    try:
        address = ipaddress.ip_address(host)
        if not address.is_global:
            return None
    except ValueError:
        if re.fullmatch(r"[a-z0-9.-]+", host) is None:
            return None
    return full.split("#", 1)[0]


class _Element:
    __slots__ = ("tag", "attrs", "children", "text")

    def __init__(self, tag: str, attrs: dict[str, str]):
        self.tag = tag
        self.attrs = attrs
        self.children: list["_Element"] = []
        self.text: list[str] = []

    def all_text(self) -> str:
        parts = list(self.text)
        for child in self.children:
            parts.append(child.all_text())
        return re.sub(r"\s+", " ", " ".join(parts)).strip()


_VOID_TAGS = frozenset({"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"})


class _TreeBuilder(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = _Element("document", {})
        self.stack = [self.root]

    def handle_starttag(self, tag, attrs):
        element = _Element(tag, {str(k): (v or "") for k, v in attrs})
        self.stack[-1].children.append(element)
        if tag not in _VOID_TAGS:
            self.stack.append(element)

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in _VOID_TAGS:
            self.stack.pop()

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, 0, -1):
            if self.stack[index].tag == tag:
                del self.stack[index:]
                return

    def handle_data(self, data):
        if data.strip():
            self.stack[-1].text.append(data)


def _parse_selector(part: str) -> tuple[str, list[tuple[str, str, str]]]:
    match = re.fullmatch(r"([a-zA-Z][\w-]*|\*)?((?:[#.][\w-]+|\[[^\]]+\])*)", part)
    if match is None:
        raise ValueError("invalid_selector")
    tag = (match.group(1) or "*").lower()
    conditions: list[tuple[str, str, str]] = []
    for token in re.findall(r"#[\w-]+|\.[\w-]+|\[[^\]]+\]", match.group(2)):
        if token.startswith("#"):
            conditions.append(("id", "=", token[1:]))
        elif token.startswith("."):
            conditions.append(("class", "~", token[1:]))
        else:
            inner = token[1:-1]
            found = re.fullmatch(r"([\w-]+)(?:([*^$]?)=[\"']([^\"']*)[\"'])?", inner)
            if found is None:
                raise ValueError("invalid_selector")
            conditions.append((found.group(1), found.group(2) or "exists", found.group(3) or ""))
    return tag, conditions


def _matches(element: _Element, tag: str, conditions: list[tuple[str, str, str]]) -> bool:
    if tag != "*" and element.tag != tag:
        return False
    for name, operator, value in conditions:
        actual = element.attrs.get(name)
        if actual is None:
            return False
        if operator == "~":
            if value not in actual.split():
                return False
        elif operator == "=" and actual != value:
            return False
        elif operator == "*" and value not in actual:
            return False
        elif operator == "^" and not actual.startswith(value):
            return False
        elif operator == "$" and not actual.endswith(value):
            return False
    return True


def _descendants(element: _Element):
    for child in element.children:
        yield child
        yield from _descendants(child)


def find_all(root: _Element, selector: str) -> list[_Element]:
    """Find elements for a small, safe CSS subset (tag/#id/.class/[attr])."""
    if not selector or _FORBIDDEN_SELECTOR.search(selector):
        raise ValueError("invalid_selector")
    if len(selector) > 240:
        raise ValueError("selector_too_long")
    parts = [_parse_selector(part) for part in selector.split()]
    current = [root]
    for tag, conditions in parts:
        found = []
        for parent in current:
            for node in _descendants(parent):
                if _matches(node, tag, conditions) and node not in found:
                    found.append(node)
        current = found
        if not current:
            break
    return current


def extract_items(html: str, selectors: dict, base_url: str = "") -> list[dict]:
    """Extract a bounded sample of normalized items from sanitized HTML."""
    if not isinstance(html, str) or len(html.encode("utf-8")) > MAX_BODY_BYTES:
        raise ValueError("html_too_large")
    if not isinstance(selectors, dict):
        raise ValueError("invalid_selectors")
    for value in selectors.values():
        if not isinstance(value, str) or _FORBIDDEN_SELECTOR.search(value):
            raise ValueError("invalid_selector")
    builder = _TreeBuilder()
    builder.feed(html)
    builder.close()

    links = find_all(builder.root, str(selectors.get("job_link", "")))
    items: list[dict] = []
    for link in links[:MAX_ITEMS]:
        href = safe_url(link.attrs.get("href", ""), base_url)
        if href is None:
            continue
        item = {
            "title": _first_text(builder.root, selectors.get("title", "")),
            "company_name": _first_text(builder.root, selectors.get("company", "")),
            "location": _first_text(builder.root, selectors.get("location", "")),
            "description": _first_text(builder.root, selectors.get("description", "")),
            "employment_type": _first_text(builder.root, selectors.get("employment_type", "")),
            "salary": _first_text(builder.root, selectors.get("salary", "")),
            "source_url": href,
        }
        if item["title"] or item["company_name"]:
            items.append(item)
    return items[:MAX_ITEMS]


def _first_text(root: _Element, selector: str) -> str:
    if not isinstance(selector, str) or selector == "":
        return ""
    for element in find_all(root, selector):
        value = element.all_text()
        if value:
            return value[:2000]
    return ""
