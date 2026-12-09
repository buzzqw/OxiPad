#!/usr/bin/env python3
"""Guardiano di regressione per le metriche P con kernel nativi.

Le soglie assolute (P5, P7...) dipendono dalla macchina.  Il rapporto tra
kernel e fallback Python, misurato nello stesso processo e sugli stessi dati,
invece e' stabile: se il kernel rallenta del 5% rispetto al riferimento, il
rapporto sale.  La baseline e' ``tools/bench/baseline.json``.

Uso::

    python tools/bench/regression.py --write   # rigenera la baseline
    python tools/bench/regression.py --check   # exit 1 se un rapporto peggiora >5%
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
BASELINE = Path(__file__).resolve().parent / "baseline.json"
RUNS = 5
TOLERANCE = 0.05


def _best(fn) -> float:
    fn()  # warm-up / compilazione cache
    samples = []
    for _ in range(RUNS):
        start = time.perf_counter()
        fn()
        samples.append(time.perf_counter() - start)
    return min(samples)


def _corpus(size: int = 3 * 1024 * 1024) -> str:
    parts = []
    for name in ("MANUAL_LATEX_IT.md", "MANUAL_LATEX_EN.md", "MANUAL_IT.md"):
        path = ROOT / name
        if path.exists():
            parts.append(path.read_text(encoding="utf-8", errors="replace"))
    data = "\n".join(parts) or "\\documentclass{article}\n\\begin{document}\n$x$\n\\end{document}\n"
    return (data * (size // len(data) + 1))[:size]


def _latex_ratio(text: str) -> float:
    from editor import lexer_latex_custom as mod
    from core import pq_latex_native as rust

    chunk = 256 * 1024
    lexer = mod.LaTeXLexer()
    lexer._native_enabled = False
    lexer.startStyling = lambda *_a: None
    lexer.setStyling = lambda *_a: None
    old = mod._MAX_STYLE_BYTES
    mod._MAX_STYLE_BYTES = chunk
    source = text.encode()

    def python() -> None:
        for pos in range(0, len(source), chunk):
            lexer._style_with_state(pos, min(pos + chunk, len(source)), source)

    def native() -> None:
        for pos in range(0, len(source), chunk):
            rust.style(source, pos, min(pos + chunk, len(source)), "default", ())

    try:
        return _best(native) / _best(python)
    finally:
        mod._MAX_STYLE_BYTES = old


def _search_ratio(text: str) -> float:
    from core import pq_search_native as native

    pattern = r"\\[a-zA-Z]+"
    compiled = re.compile(pattern)

    def python() -> int:
        count = 0
        for line in text.split("\n"):
            count += len(list(compiled.finditer(line)))
        return count

    def kernel() -> int:
        return native.search_text(text, pattern, False, 100)[0]

    assert python() == kernel()
    return _best(kernel) / _best(python)


def _syntax_ratio() -> float:
    from core import pq_syntax_native as native
    from editor.pygments_lexer import PygmentsLexer

    source = ("func f(a int) int { return a * 2 } // comment\n" * 900)[:32768].encode()
    tables = (ROOT / "fixtures" / "syntax" / "lexers.json").read_text(encoding="utf-8")
    lexer = PygmentsLexer("go", "Go")

    def python() -> None:
        list(lexer._style_runs(lexer._pygments_lexer, source, len(source)))

    def kernel() -> None:
        native.style("go", source, len(source), tables)

    return _best(kernel) / _best(python)


def measure() -> dict[str, float]:
    text = _corpus()
    return {
        "latex_native_over_python": round(_latex_ratio(text), 6),
        "search_native_over_python": round(_search_ratio(text), 6),
        "syntax_native_over_python": round(_syntax_ratio(), 6),
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true")
    mode.add_argument("--check", action="store_true")
    parser.add_argument("--tolerance", type=float, default=TOLERANCE)
    args = parser.parse_args()

    current = measure()
    if args.write:
        BASELINE.write_text(json.dumps(current, indent=2) + "\n", encoding="utf-8")
        print(f"baseline scritta in {BASELINE}")
        for name, value in current.items():
            print(f"  {name}: {value:.4f}")
        return 0

    if not BASELINE.exists():
        print(f"baseline mancante: {BASELINE}", file=sys.stderr)
        return 1
    baseline = json.loads(BASELINE.read_text(encoding="utf-8"))
    failed = False
    for name, value in current.items():
        reference = baseline.get(name)
        if reference is None:
            print(f"MANCA {name} nella baseline", file=sys.stderr)
            failed = True
            continue
        delta = value / reference - 1.0
        status = "OK" if delta <= args.tolerance else "REGRESSIONE"
        print(f"{name}: {value:.4f} vs {reference:.4f} ({delta:+.1%}) {status}")
        failed |= delta > args.tolerance
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
