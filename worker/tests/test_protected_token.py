"""Isolated tests for the Python reader of the Rust DPAPI secret envelope.

All tokens and payloads here are synthetic. Windows-only tests use DPAPI with
an isolated temporary state directory and never touch ApplyMate production state.
"""

import ctypes
import os
import sys
import tempfile
import unittest
from ctypes import wintypes
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import protected_token  # noqa: E402

INSTALL = "0123456789abcdef"
TOKEN = protected_token.encode_urlsafe(b"\x07" * 32)


def build_envelope(payload, *, version="1", kind="worker_token", algorithm="dpapi-currentuser",
                   install=INSTALL, revision="1", extra=None, omit=None):
    fields = [
        ("v=", version),
        ("kind=", kind),
        ("alg=", algorithm),
        ("install_id=", install),
        ("revision=", revision),
    ]
    if omit:
        fields = [field for field in fields if field[0] != omit]
    if extra:
        fields.append(extra)
    header = "\n".join(prefix + value for prefix, value in fields)
    return protected_token.MAGIC + header.encode("ascii") + protected_token.SEPARATOR + payload


def xor_unprotect(payload):
    return bytes(byte ^ 0xA5 for byte in payload)


def protect_payload(plaintext):
    return bytes(byte ^ 0xA5 for byte in plaintext)


def write_state(root, envelope, install=INSTALL):
    root = Path(root)
    secrets = root / "secrets"
    secrets.mkdir(parents=True, exist_ok=True)
    (root / "install.id").write_text(f"install_id={install}\n", encoding="ascii")
    (secrets / "worker_token.v1.bin").write_bytes(envelope)
    return root


def load(root, unprotect=xor_unprotect):
    return protected_token.load_worker_token(Path(root), unprotect=unprotect)


class ProtectedTokenTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-token-test-")
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_exact_rust_envelope_compatibility(self):
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode())))
        self.assertEqual(load(self.root), TOKEN)

    def test_wrong_secret_kind(self):
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode()), kind="db_probe"))
        self.assertIsNone(load(self.root))

    def test_wrong_envelope_install_id(self):
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode()), install="ffffffffffffffff"))
        self.assertIsNone(load(self.root))

    def test_wrong_install_id_file(self):
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode())), install="ffffffffffffffff")
        self.assertIsNone(load(self.root))

    def test_unknown_schema_and_algorithm(self):
        for kwargs in [{"version": "2"}, {"algorithm": "dpapi-localmachine"}]:
            write_state(self.root, build_envelope(protect_payload(TOKEN.encode()), **kwargs))
            self.assertIsNone(load(self.root))
            (self.root / "secrets" / "worker_token.v1.bin").unlink()

    def test_missing_or_duplicate_fields(self):
        for kwargs in [{"omit": "revision="}, {"extra": ("revision=", "1")}]:
            write_state(self.root, build_envelope(protect_payload(TOKEN.encode()), **kwargs))
            self.assertIsNone(load(self.root))
            (self.root / "secrets" / "worker_token.v1.bin").unlink()

    def test_invalid_revision(self):
        for revision in ["0", "-1", "abc"]:
            write_state(self.root, build_envelope(protect_payload(TOKEN.encode()), revision=revision))
            self.assertIsNone(load(self.root))
            (self.root / "secrets" / "worker_token.v1.bin").unlink()

    def test_oversized_and_truncated_payload(self):
        write_state(self.root, build_envelope(b"x" * (protected_token.MAX_PAYLOAD_BYTES + 1)))
        self.assertIsNone(load(self.root))
        (self.root / "secrets" / "worker_token.v1.bin").unlink()
        write_state(self.root, build_envelope(b""))
        self.assertIsNone(load(self.root))

    def test_corrupt_ciphertext_and_dpapi_failure(self):
        write_state(self.root, build_envelope(b"corrupt"))
        self.assertIsNone(load(self.root, unprotect=lambda _: (_ for _ in ()).throw(protected_token.ProtectedTokenError("dpapi_failed"))))

    def test_empty_or_malformed_decrypted_token(self):
        for bad in ["", "not-a-token", protected_token.encode_urlsafe(b"\x01" * 31)]:
            write_state(self.root, build_envelope(protect_payload(bad.encode())))
            self.assertIsNone(load(self.root))
            (self.root / "secrets" / "worker_token.v1.bin").unlink()

    def test_missing_state_dir_and_custom_state_dir(self):
        self.assertIsNone(protected_token.load_worker_token(self.root / "missing"))
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode())))
        self.assertEqual(load(self.root), TOKEN)

    def test_default_state_dir_resolution(self):
        write_state(self.root, build_envelope(protect_payload(TOKEN.encode())))
        with mock.patch.dict(os.environ, {"APPDATA": str(self.root.parent)}):
            target = self.root.parent / "ApplyMate" / "runtime-state"
            write_state(target, build_envelope(protect_payload(TOKEN.encode())))
            self.assertEqual(protected_token.default_state_dir(), target)

    def test_no_environment_token_fallback(self):
        with mock.patch.dict(os.environ, {"WORKER_TOKEN": TOKEN}):
            self.assertIsNone(protected_token.load_worker_token(self.root / "missing"))

    def test_fixed_errors_never_expose_secrets(self):
        error = protected_token.ProtectedTokenError("secret_install_mismatch")
        self.assertNotIn(TOKEN, str(error))
        self.assertNotIn(TOKEN, error.code)
        self.assertNotIn(TOKEN, repr(error))

    def test_state_dir_argument_parsing(self):
        self.assertEqual(
            protected_token.state_dir_from_argv(["--state-dir", str(self.root)]),
            self.root,
        )
        self.assertEqual(
            protected_token.state_dir_from_argv([f"--state-dir={self.root}"]),
            self.root,
        )
        with self.assertRaises(protected_token.ProtectedTokenError):
            protected_token.state_dir_from_argv(["--state-dir"])


@unittest.skipUnless(sys.platform == "win32", "DPAPI tests require Windows")
class WindowsProtectedTokenTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-dpapi-worker-")
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def _protect(self, plaintext: bytes) -> bytes:
        class Blob(ctypes.Structure):
            _fields_ = [("cbData", wintypes.DWORD), ("pbData", ctypes.POINTER(ctypes.c_ubyte))]

        crypt32 = ctypes.WinDLL("crypt32", use_last_error=True)
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        crypt32.CryptProtectData.argtypes = [
            ctypes.POINTER(Blob), wintypes.LPWSTR, ctypes.POINTER(Blob),
            wintypes.LPVOID, wintypes.LPVOID, wintypes.DWORD, ctypes.POINTER(Blob),
        ]
        crypt32.CryptProtectData.restype = wintypes.BOOL
        kernel32.LocalFree.argtypes = [wintypes.HLOCAL]
        kernel32.LocalFree.restype = wintypes.HLOCAL
        source = (ctypes.c_ubyte * len(plaintext)).from_buffer_copy(plaintext)
        input_blob = Blob(len(plaintext), source)
        output_blob = Blob(0, None)
        description = ctypes.create_unicode_buffer(protected_token.DPAPI_DESCRIPTION)
        ok = crypt32.CryptProtectData(
            ctypes.byref(input_blob), description, None, None, None,
            protected_token.CRYPTPROTECT_UI_FORBIDDEN, ctypes.byref(output_blob),
        )
        self.assertTrue(ok)
        try:
            return ctypes.string_at(output_blob.pbData, output_blob.cbData)
        finally:
            kernel32.LocalFree(output_blob.pbData)

    def test_windows_round_trip_and_authentication(self):
        protected = self._protect(TOKEN.encode("ascii"))
        write_state(self.root, build_envelope(protected))
        self.assertEqual(protected_token.load_worker_token(self.root), TOKEN)

    def test_windows_corrupt_payload_fails_closed(self):
        protected = bytearray(self._protect(TOKEN.encode("ascii")))
        protected[0] ^= 0xFF
        write_state(self.root, build_envelope(bytes(protected)))
        self.assertIsNone(protected_token.load_worker_token(self.root))


if __name__ == "__main__":
    unittest.main()
