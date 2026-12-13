#!/usr/bin/env python3
"""Genera vettori cifratura compatibili NotePadPQ (AES-GCM/ChaCha20).

Usa la stessa `cryptography` di upstream e salt/nonce fissi, così il test Rust
può verificare byte per byte buste moderne e legacy senza rete né casualità.
"""

from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path

from cryptography.hazmat.primitives.ciphers.aead import AESGCM, ChaCha20Poly1305

OUT = Path(__file__).resolve().parent.parent / "fixtures/ui/npq_crypto_vectors.json"
PASSWORD = "segreta"
PLAINTEXT = "Ciao, OxiPad! àèìòù € \\textbf{test} 123"
SALT = bytes(range(16))
NONCE = bytes(range(12))


def key(password: str, salt: bytes, iterations: int) -> bytes:
    return hashlib.pbkdf2_hmac("sha256", password.encode(), salt, iterations, 32)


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
    }
    OUT.write_text(json.dumps(fixture, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"scritti i vettori in {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
