"""Differential tests: the Rust encoding helpers against the Python reference.

Deterministic helpers only (BOM, BOM-less UTF-16/32, encoding sample, binary
check).  The probabilistic detector (chardet) is intentionally not ported yet
(docs/decisioni.md, D-15).
"""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import file_manager, pq_encoding_native as rust

ROOT = Path(__file__).resolve().parents[1]


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(file_manager, "_encoding_native", None)


FILES = [
    ROOT / "core" / "file_manager.py",
    ROOT / "MANUAL_IT.md",
    ROOT / "i18n" / "it.json",
    ROOT / "docs" / "stato.md",
    ROOT / "native" / "latex_native.cpp",
]


def _py_bom(raw: bytes):
    enc, length = file_manager.FileManager._detect_bom(raw)
    return None if enc is None else (enc, length)


def _compare(raw: bytes, limits: tuple[int, ...] = (0, 1, 100, 8192, 100_000)) -> None:
    assert rust.detect_bom(raw) == _py_bom(raw)
    assert rust.detect_bomless_unicode(raw) == file_manager.FileManager._detect_bomless_unicode(raw)
    assert rust.looks_binary(raw) == file_manager.FileManager.looks_binary(raw)
    for limit in limits:
        assert rust.encoding_sample(raw, limit) == file_manager.FileManager._encoding_sample(
            raw, limit
        ), (raw[:40], limit)


@pytest.mark.parametrize("path", FILES, ids=[p.name for p in FILES])
def test_real_files(path):
    _compare(path.read_bytes())


def test_generated_encodings():
    text = "Città più bella – “quote” 日本語 Привет"
    for encoding in ("utf-8", "utf-16-le", "utf-16-be", "utf-32-le", "utf-32-be", "latin-1", "cp1252"):
        _compare(text.encode(encoding, errors="replace") * 30)
    for bom in (b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff", b"\xff\xfe\x00\x00", b"\x00\x00\xfe\xff"):
        _compare(bom + text.encode("utf-8", errors="replace"))
    _compare(b"")
    _compare(b"\x00")
    _compare(b"\x00\x00\x00\x00")


def _random_bytes(rng: random.Random) -> bytes:
    kind = rng.random()
    if kind < 0.4:
        # NUL-heavy input, to exercise the UTF-16/32 heuristic.
        return bytes(rng.choice([0, 0, 0, rng.randrange(1, 256)]) for _ in range(rng.randint(0, 200)))
    if kind < 0.7:
        alphabet = "abc \n\t{}[]%$\\é日😀"
        return "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 120))).encode()
    return bytes(rng.randrange(0, 256) for _ in range(rng.randint(0, 200)))


def test_fuzz_against_python():
    rng = random.Random(20261209)
    for _ in range(300):
        raw = _random_bytes(rng)
        assert rust.detect_bom(raw) == _py_bom(raw)
        assert rust.detect_bomless_unicode(raw) == file_manager.FileManager._detect_bomless_unicode(raw), raw
        assert rust.looks_binary(raw) == file_manager.FileManager.looks_binary(raw), raw
        limit = rng.choice([0, 1, 10, 8192])
        assert rust.encoding_sample(raw, limit) == file_manager.FileManager._encoding_sample(raw, limit), (raw, limit)
