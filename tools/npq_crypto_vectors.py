#!/usr/bin/env python3
"""Genera vettori cifratura compatibili NotePadPQ (AES-GCM/ChaCha20, CBC/DES).

Usa la stessa `cryptography` di upstream e salt/nonce fissi, così il test Rust
può verificare byte per byte buste moderne e legacy senza rete né casualità.
"""

from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path

from cryptography.hazmat.primitives import padding
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.primitives.ciphers.aead import AESGCM, ChaCha20Poly1305

try:
    from cryptography.hazmat.decrepit.ciphers.algorithms import TripleDES
except ImportError:  # cryptography < 43
    from cryptography.hazmat.primitives.ciphers.algorithms import TripleDES

OUT = Path(__file__).resolve().parent.parent / "fixtures/ui/npq_crypto_vectors.json"
PASSWORD = "segreta"
PLAINTEXT = "Ciao, OxiPad! àèìòù € \\textbf{test} 123"
SALT = bytes(range(16))
NONCE = bytes(range(12))


def key(password: str, salt: bytes, iterations: int, length: int = 32) -> bytes:
    return hashlib.pbkdf2_hmac("sha256", password.encode(), salt, iterations, length)


def cbc(algorithm, iv: bytes, block_bits: int) -> bytes:
    padder = padding.PKCS7(block_bits).padder()
    padded = padder.update(PLAINTEXT.encode()) + padder.finalize()
    encryptor = Cipher(algorithm, modes.CBC(iv)).encryptor()
    return encryptor.update(padded) + encryptor.finalize()


def legacy_aes_cbc(key_len: int) -> str:
    # `_aes_decrypt` di upstream: salt[16] || iv[16] || testo cifrato.
    iv = bytes(range(16, 32))
    derived = key(PASSWORD, SALT, 100_000, key_len)
    return base64.b64encode(SALT + iv + cbc(algorithms.AES(derived), iv, 128)).decode()


def legacy_des_cbc(triple: bool) -> str:
    # `_des_decrypt` di upstream: salt[8] || iv[8] || testo cifrato; il DES
    # singolo è TripleDES con la stessa chiave ripetuta tre volte.
    salt, iv = SALT[:8], bytes(range(8, 16))
    derived = key(PASSWORD, salt, 100_000, 24 if triple else 8)
    algorithm = TripleDES(derived if triple else derived * 3)
    return base64.b64encode(salt + iv + cbc(algorithm, iv, 64)).decode()


def envelope(prefix: str, algorithm: str, ciphertext: bytes) -> str:
    return f"{prefix}:{algorithm}:" + base64.b64encode(SALT + NONCE + ciphertext).decode()


def legacy(ciphertext: bytes) -> str:
    return base64.b64encode(SALT + NONCE + ciphertext).decode()


def main() -> int:
    aad_aes = b"NPQ1:AGCM"
    aad_cha = b"NPQ1:C20P"
    modern_aes = AESGCM(key(PASSWORD, SALT, 600_000)).encrypt(
        NONCE, PLAINTEXT.encode(), aad_aes
    )
    modern_cha = ChaCha20Poly1305(key(PASSWORD, SALT, 600_000)).encrypt(
        NONCE, PLAINTEXT.encode(), aad_cha
    )
    legacy_aes = AESGCM(key(PASSWORD, SALT, 100_000)).encrypt(
        NONCE, PLAINTEXT.encode(), None
    )
    legacy_cha = ChaCha20Poly1305(key(PASSWORD, SALT, 100_000)).encrypt(
        NONCE, PLAINTEXT.encode(), None
    )
    fixture = {
        "password": PASSWORD,
        "plaintext": PLAINTEXT,
        "salt_hex": SALT.hex(),
        "nonce_hex": NONCE.hex(),
        "aes_gcm": envelope("NPQ1", "AGCM", modern_aes),
        "chacha20": envelope("NPQ1", "C20P", modern_cha),
        "legacy_aes_gcm": legacy(legacy_aes),
        "legacy_chacha20": legacy(legacy_cha),
        "legacy_aes256_cbc": legacy_aes_cbc(32),
        "legacy_aes128_cbc": legacy_aes_cbc(16),
        "legacy_3des_cbc": legacy_des_cbc(True),
        "legacy_des_cbc": legacy_des_cbc(False),
    }
    OUT.write_text(json.dumps(fixture, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"scritti i vettori in {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
