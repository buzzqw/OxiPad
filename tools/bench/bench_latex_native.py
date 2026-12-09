#!/usr/bin/env python3
"""Benchmark: LaTeX scanner throughput, Python vs C++ vs Rust.

Measures how long it takes to style a whole document in 256 KB chunks, for
each available implementation:

- ``python``: the reference implementation in ``editor/lexer_latex_custom.py``
- ``cpp``:    ``core._latex_native`` (legacy C++ accelerator)
- ``rust``:   ``core.pq_latex_native`` (Fase 0 port)

The comparison is throughput-oriented: every chunk starts from the neutral
state, exactly like the differential tests.  Run from the repository root:

    QT_QPA_PLATFORM=offscreen python tools/bench/bench_latex_native.py
"""

from __future__ import annotations

import statistics
import sys
import time
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from editor import lexer_latex_custom as mod  # noqa: E402

CHUNK = 256 * 1024
CORPUS = [
    ROOT / "MANUAL_LATEX_IT.md",
    ROOT / "MANUAL_LATEX_EN.md",
    ROOT / "MANUAL_IT.md",
]
TARGET_BYTES = 3 * 1024 * 1024
RUNS = 5


def load_corpus() -> bytes:
    data = b"".join(path.read_bytes() for path in CORPUS if path.exists())
    if not data:
        data = b"\\documentclass{article}\n\\begin{document}\n$x$\n\\end{document}\n"
    repeats = TARGET_BYTES // len(data) + 1
    return (data * repeats)[:TARGET_BYTES]


def bench_python(text: bytes) -> float:
    lexer = mod.LaTeXLexer()
    lexer._native_enabled = False
    lexer.startStyling = mock.Mock()
    lexer.setStyling = mock.Mock()
    old = mod._MAX_STYLE_BYTES
    mod._MAX_STYLE_BYTES = CHUNK
    try:
        start = time.perf_counter()
        for pos in range(0, len(text), CHUNK):
            lexer._style_with_state(pos, min(pos + CHUNK, len(text)), text)
        return time.perf_counter() - start
    finally:
        mod._MAX_STYLE_BYTES = old


def bench_native(module, text: bytes) -> float:
    start = time.perf_counter()
    for pos in range(0, len(text), CHUNK):
        module.style(text, pos, min(pos + CHUNK, len(text)), "default", ())
    return time.perf_counter() - start


def main() -> int:
    text = load_corpus()
    mb = len(text) / (1024 * 1024)
    implementations = [("python", bench_python)]
    try:
        from core import _latex_native as cpp

        implementations.append(("cpp", lambda t: bench_native(cpp, t)))
    except ImportError:
        pass
    try:
        from core import pq_latex_native as rust

        implementations.append(("rust", lambda t: bench_native(rust, t)))
    except ImportError:
        pass

    print(f"corpus: {mb:.1f} MB, chunk {CHUNK // 1024} KB, {RUNS} run\n")
    results = {}
    for name, fn in implementations:
        times = sorted(fn(text) for _ in range(RUNS))
        median = statistics.median(times)
        results[name] = median
        print(f"{name:8s} {median * 1000:9.1f} ms   {mb / median:8.1f} MB/s")
    if "python" in results:
        print()
        for name, median in results.items():
            if name != "python":
                print(f"{name} è {results['python'] / median:.1f}x più veloce del Python")
    return 0


if __name__ == "__main__":
    sys.exit(main())
