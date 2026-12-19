"""Read the Runtime Manager's DPAPI-protected Worker token.

This module mirrors the exact Rust envelope in ``protected_secret.rs``. It
contains no provisioning, generation, rotation or fallback logic. All failures
are reported as fixed codes; secret bytes and ciphertext are never included.
"""

from __future__ import annotations

import ctypes
import os
import sys
from ctypes import wintypes
from pathlib import Path

MAGIC = b"APPLYRM-SECRET\n"
SEPARATOR = b"\n--PAYLOAD--\n"
SCHEMA = "1"
KIND = "worker_token"
HMAC_KIND = "worker_hmac_secret"
HMAC_FILE = "worker_hmac_secret.v1.bin"
ALGORITHM = "dpapi-currentuser"
MAX_FILE_BYTES = 128 * 1024
MAX_PAYLOAD_BYTES = 64 * 1024
TOKEN_BYTES = 32
URLSAFE_ALPHABET = (
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
)

DPAPI_DESCRIPTION = "ApplyMate.RuntimeManager.ProtectedSecret.v1"
CRYPTPROTECT_UI_FORBIDDEN = 0x00000001


class ProtectedTokenError(Exception):
    """Fixed, sanitized failure code. Never carries secret material."""

    def __init__(self, code: str):
        super().__init__(code)
        self.code = code


class DATA_BLOB(ctypes.Structure):
    _fields_ = [
        ("cbData", wintypes.DWORD),
        ("pbData", ctypes.POINTER(ctypes.c_ubyte)),
    ]


def _windows_unprotect(payload: bytes) -> bytes:
    """Unprotect with DPAPI CurrentUser. Output buffer freed on every path."""
    if os.name != "nt" or not payload:
        raise ProtectedTokenError("dpapi_unavailable")

    crypt32 = ctypes.WinDLL("crypt32", use_last_error=True)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

    crypt32.CryptUnprotectData.argtypes = [
        ctypes.POINTER(DATA_BLOB),
        ctypes.POINTER(wintypes.LPWSTR),
        ctypes.POINTER(DATA_BLOB),
        wintypes.LPVOID,
        wintypes.LPVOID,
        wintypes.DWORD,
        ctypes.POINTER(DATA_BLOB),
    ]
    crypt32.CryptUnprotectData.restype = wintypes.BOOL
    kernel32.LocalFree.argtypes = [wintypes.HLOCAL]
    kernel32.LocalFree.restype = wintypes.HLOCAL

    source = (ctypes.c_ubyte * len(payload)).from_buffer_copy(payload)
    input_blob = DATA_BLOB(len(payload), source)
    output_blob = DATA_BLOB(0, None)

    ok = crypt32.CryptUnprotectData(
        ctypes.byref(input_blob),
        None,
        None,
        None,
        None,
        CRYPTPROTECT_UI_FORBIDDEN,
        ctypes.byref(output_blob),
    )
    if not ok:
        if output_blob.pbData:
            kernel32.LocalFree(output_blob.pbData)
        raise ProtectedTokenError("dpapi_failed")
    if not output_blob.pbData or output_blob.cbData == 0:
        if output_blob.pbData:
            kernel32.LocalFree(output_blob.pbData)
        raise ProtectedTokenError("dpapi_invalid_output")

    try:
        plaintext = ctypes.string_at(output_blob.pbData, output_blob.cbData)
    finally:
        kernel32.LocalFree(output_blob.pbData)
    return plaintext


def decode_urlsafe(text: str) -> bytes | None:
    """Canonical URL-safe base64 decode used by Rust provisioning."""
    if not text or len(text) % 4 == 1:
        return None
    accumulator = 0
    bits = 0
    out = bytearray()
    for character in text:
        value = URLSAFE_ALPHABET.find(character)
        if value < 0:
            return None
        accumulator = (accumulator << 6) | value
        bits += 6
        if bits >= 8:
            bits -= 8
            out.append((accumulator >> bits) & 0xFF)
            accumulator &= (1 << bits) - 1
    if accumulator != 0:
        return None
    return bytes(out)


def encode_urlsafe(data: bytes) -> str:
    out = []
    for index in range(0, len(data), 3):
        chunk = data[index : index + 3]
        combined = (chunk[0] << 16) | ((chunk[1] if len(chunk) > 1 else 0) << 8) | (chunk[2] if len(chunk) > 2 else 0)
        out.append(URLSAFE_ALPHABET[(combined >> 18) & 63])
        out.append(URLSAFE_ALPHABET[(combined >> 12) & 63])
        if len(chunk) > 1:
            out.append(URLSAFE_ALPHABET[(combined >> 6) & 63])
        if len(chunk) > 2:
            out.append(URLSAFE_ALPHABET[combined & 63])
    return "".join(out)


def valid_token_format(token: str) -> bool:
    decoded = decode_urlsafe(token)
    return bool(
        decoded is not None
        and len(decoded) == TOKEN_BYTES
        and encode_urlsafe(decoded) == token
    )


def parse_envelope(data: bytes, kind: str = KIND) -> tuple[str, int, bytes]:
    """Validate exact Rust envelope; return (install_id, revision, payload)."""
    if len(data) > MAX_FILE_BYTES:
        raise ProtectedTokenError("secret_oversized")
    if not data.startswith(MAGIC):
        raise ProtectedTokenError("secret_envelope_malformed")
    rest = data[len(MAGIC) :]
    index = rest.find(SEPARATOR)
    if index < 0:
        raise ProtectedTokenError("secret_envelope_malformed")
    header = rest[:index]
    payload = rest[index + len(SEPARATOR) :]
    if not payload or len(payload) > MAX_PAYLOAD_BYTES:
        raise ProtectedTokenError("secret_payload_invalid")
    try:
        text = header.decode("ascii")
    except UnicodeDecodeError as exc:
        raise ProtectedTokenError("secret_envelope_malformed") from exc
    lines = text.split("\n")
    if len(lines) != 5:
        raise ProtectedTokenError("secret_envelope_malformed")

    if not lines[0].startswith("v="):
        raise ProtectedTokenError("secret_envelope_malformed")
    if lines[0][2:] != SCHEMA:
        raise ProtectedTokenError("secret_schema_unknown")

    if not lines[1].startswith("kind="):
        raise ProtectedTokenError("secret_envelope_malformed")
    if lines[1][5:] != kind:
        raise ProtectedTokenError("secret_kind_mismatch")

    if not lines[2].startswith("alg="):
        raise ProtectedTokenError("secret_envelope_malformed")
    if lines[2][4:] != ALGORITHM:
        raise ProtectedTokenError("secret_envelope_malformed")

    if not lines[3].startswith("install_id="):
        raise ProtectedTokenError("secret_envelope_malformed")
    install_id = lines[3][11:]
    if (
        len(install_id) != 16
        or any(character not in "0123456789abcdef" for character in install_id)
    ):
        raise ProtectedTokenError("secret_envelope_malformed")

    if not lines[4].startswith("revision="):
        raise ProtectedTokenError("secret_envelope_malformed")
    revision_text = lines[4][9:]
    if not revision_text.isdigit():
        raise ProtectedTokenError("secret_revision_invalid")
    revision = int(revision_text)
    if revision <= 0 or revision > 2**64 - 1:
        raise ProtectedTokenError("secret_revision_invalid")
    return install_id, revision, payload


def default_state_dir() -> Path:
    appdata = os.environ.get("APPDATA") or r"C:\Users\Admin\AppData\Roaming"
    return Path(appdata) / "ApplyMate" / "runtime-state"


def state_dir_from_argv(argv: list[str] | None = None) -> Path:
    """Parse only the non-secret --state-dir argument; ignore other CLI args."""
    args = list(sys.argv[1:] if argv is None else argv)
    for index, argument in enumerate(args):
        if argument == "--state-dir":
            if index + 1 >= len(args) or args[index + 1].startswith("--"):
                raise ProtectedTokenError("state_dir_invalid")
            return Path(args[index + 1])
        if argument.startswith("--state-dir="):
            value = argument.split("=", 1)[1]
            if not value:
                raise ProtectedTokenError("state_dir_invalid")
            return Path(value)
    return default_state_dir()


def read_install_id(state_dir: Path) -> str:
    path = state_dir / "install.id"
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise ProtectedTokenError("install_id_unavailable") from exc
    for line in text.splitlines():
        if line.startswith("install_id="):
            value = line[len("install_id=") :]
            if len(value) == 16 and all(c in "0123456789abcdef" for c in value):
                return value
            raise ProtectedTokenError("install_id_invalid")
    raise ProtectedTokenError("install_id_invalid")


def _load_protected_secret(
    filename: str,
    kind: str,
    state_dir: Path | None,
    unprotect,
) -> str | None:
    """Load a DPAPI-protected secret bound to the current install identity."""
    try:
        root = state_dir if state_dir is not None else state_dir_from_argv()
        expected_install = read_install_id(root)
        protected_path = root / "secrets" / filename
        data = protected_path.read_bytes()
        install_id, _revision, payload = parse_envelope(data, kind)
        if install_id != expected_install:
            raise ProtectedTokenError("secret_install_mismatch")
        plaintext = (unprotect or _windows_unprotect)(payload)
        token = plaintext.decode("ascii")
        if not valid_token_format(token):
            raise ProtectedTokenError("token_format_invalid")
        return token
    except (ProtectedTokenError, OSError, UnicodeDecodeError):
        return None


def load_worker_token(
    state_dir: Path | None = None,
    unprotect=None,
) -> str | None:
    """Load and validate the protected Worker token, or return None."""
    return _load_protected_secret("worker_token.v1.bin", KIND, state_dir, unprotect)


def load_worker_hmac_secret(
    state_dir: Path | None = None,
    unprotect=None,
) -> str | None:
    """Load the distinct protected HMAC secret for the Laravel ↔ Python bridge."""
    return _load_protected_secret(HMAC_FILE, HMAC_KIND, state_dir, unprotect)
