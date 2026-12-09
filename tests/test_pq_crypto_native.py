"""Differential tests: the Rust encryption envelopes against the Python one.

The Python implementation in ``plugins/encrypt_plugin.py`` is the spec.  It is
forced back to pure Python (``_native = None``) and compared with the Rust
kernel, both for decryption of Python-produced envelopes and for encryption
with the same salt/nonce.
"""

from __future__ import annotations

import base64
import hashlib
import random
from unittest import mock

import pytest

from core import pq_crypto_native as rust
from plugins import encrypt_plugin

TEXTS = ["", "hello", "Città – 日本語 😀", "line1\nline2\n" * 50]
PASSWORDS = ["pw", "pässwörd", "x" * 40]


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(encrypt_plugin, "_native", None)


@pytest.mark.parametrize("text", TEXTS, ids=range(len(TEXTS)))
@pytest.mark.parametrize("password", PASSWORDS, ids=range(len(PASSWORDS)))
def test_python_encrypt_rust_decrypt(text, password):
    assert rust.aes_gcm_decrypt(encrypt_plugin._aes_gcm_encrypt(text, password), password) == text
    assert rust.chacha20_decrypt(encrypt_plugin._chacha20_encrypt(text, password), password) == text


@pytest.mark.parametrize("text", TEXTS, ids=range(len(TEXTS)))
def test_rust_encrypt_python_decrypt(text):
    password = "pw"
    assert encrypt_plugin._aes_gcm_decrypt(rust.aes_gcm_encrypt(text, password), password) == text
    assert encrypt_plugin._chacha20_decrypt(rust.chacha20_encrypt(text, password), password) == text


def test_encryption_is_byte_identical_with_fixed_salt_and_nonce():
    salt = bytes(range(16))
    nonce = bytes(range(12))
    for text in TEXTS:
        with mock.patch.object(
            encrypt_plugin.os, "urandom", side_effect=[salt, nonce]
        ):
            expected = encrypt_plugin._aes_gcm_encrypt(text, "pw")
        assert rust.aes_gcm_encrypt_with(text, "pw", salt, nonce) == expected
        with mock.patch.object(
            encrypt_plugin.os, "urandom", side_effect=[salt, nonce]
        ):
            expected = encrypt_plugin._chacha20_encrypt(text, "pw")
        assert rust.chacha20_encrypt_with(text, "pw", salt, nonce) == expected


def test_wrong_password_and_malformed_errors_match():
    from cryptography.exceptions import InvalidTag

    envelope = encrypt_plugin._aes_gcm_encrypt("secret", "right")
    # The Rust binding raises the same InvalidTag as the Python path when
    # cryptography is installed (drop-in compatibility).
    with pytest.raises(InvalidTag):
        encrypt_plugin._aes_gcm_decrypt(envelope, "wrong")
    with pytest.raises(InvalidTag):
        rust.aes_gcm_decrypt(envelope, "wrong")
    for bad in ["not an envelope", "NPQ1:AGCM:!!!", "NPQ1:AGCM:AAAA"]:
        with pytest.raises(ValueError):
            encrypt_plugin._aes_gcm_decrypt(bad, "pw")
        with pytest.raises(ValueError):
            rust.aes_gcm_decrypt(bad, "pw")


def _legacy_blob(cipher, text: bytes, password: str, salt: bytes, nonce: bytes) -> str:
    key = hashlib.pbkdf2_hmac("sha256", password.encode(), salt, 100_000, 32)
    if cipher == "aes":
        from cryptography.hazmat.primitives.ciphers.aead import AESGCM

        ct = AESGCM(key).encrypt(nonce, text, None)
    else:
        from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305

        ct = ChaCha20Poly1305(key).encrypt(nonce, text, None)
    return base64.b64encode(salt + nonce + ct).decode()


@pytest.mark.parametrize("cipher", ["aes", "chacha"])
def test_legacy_envelopes(cipher):
    salt, nonce = bytes(range(16)), bytes(range(12))
    blob = _legacy_blob(cipher, "legacy text – ünïcode".encode(), "pw", salt, nonce)
    if cipher == "aes":
        expected = encrypt_plugin._legacy_aes_gcm_decrypt(blob, "pw")
        actual = rust.legacy_aes_gcm_decrypt(blob, "pw")
    else:
        expected = encrypt_plugin._legacy_chacha20_decrypt(blob, "pw")
        actual = rust.legacy_chacha20_decrypt(blob, "pw")
    assert actual == expected == "legacy text – ünïcode"


def test_xor_and_caesar_parity():
    rng = random.Random(20261209)
    for _ in range(100):
        raw = bytes(rng.randrange(0, 256) for _ in range(rng.randint(0, 60)))
        key = "chiave" + str(rng.randint(1, 9))
        encrypted = bytes(b ^ key.encode()[i % len(key.encode())] for i, b in enumerate(raw))
        encoded = base64.b64encode(encrypted).decode()
        assert rust.xor_decrypt(encoded, key) == encrypt_plugin._xor_decrypt(encoded, key)

    alphabet = "abcXYZ àèìòù ÀÈÌÒÙ 日本語 😀 0123"
    for _ in range(100):
        text = "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 30)))
        shift = rng.randint(0, 25)
        assert rust.caesar_decrypt(text, shift) == encrypt_plugin._caesar_decrypt(text, shift)
