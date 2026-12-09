"""Differential tests: the Rust LaTeX primitives against the Python reference.

Covers `is_latex_escaped`, `mask_latex_comments`, `strip_latex_comments` and
`read_latex_group` from ``core/latex_parser.py``.  The Python implementation is
forced back to pure Python (``_native = None``) and compared with the kernel.
"""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import latex_parser, pq_latex_native as rust

ROOT = Path(__file__).resolve().parents[1]

CORPUS = [
    "",
    "plain text",
    "a % comment\nb",
    "% solo commento",
    r"\% escaped % real",
    r"\\% comment after double slash",
    r"\url{http://x/%20y} % real",
    r"\href{http://a/%20}{t} % real",
    r"\verb|50%| % real",
    r"\verb*+a%b+ % real",
    "\\begin{verbatim}\n% literal\n\\end{verbatim}\n% real",
    "\\begin{Verbatim}[x]\n% literal\n\\end{Verbatim}",
    "\\begin{lstlisting}\n% literal\n\\end{lstlisting} % real",
    "{a{b}c}",
    "{a\\}b}",
    "{a % }\nb}",
    "[a[b]c]",
    "[unclosed",
    "{unclosed",
    "é{àb} 日本語 {x}",
    "{a\\\\{b}}",
    "\\verb|é|{x}",
    "{x} tail % y\n{z}",
]


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(latex_parser, "_native", None)


def _compare(text: str) -> None:
    for position in range(len(text) + 1):
        assert rust.is_latex_escaped(text, position) == latex_parser.is_latex_escaped(
            text, position
        ), (text, position)
    assert rust.mask_latex_comments(text) == latex_parser.mask_latex_comments(text)
    assert rust.strip_latex_comments(text) == latex_parser.strip_latex_comments(text)
    for start in range(len(text) + 1):
        for opening in ("{", "["):
            assert rust.read_latex_group(text, start, opening) == (
                latex_parser.read_latex_group(text, start, opening)
            ), (text, start, opening)


@pytest.mark.parametrize("text", CORPUS, ids=range(len(CORPUS)))
def test_corpus_matches_python(text):
    _compare(text)


@pytest.mark.parametrize(
    "path",
    [
        ROOT / "core" / "latex_parser.py",
        ROOT / "MANUAL_IT.md",
        ROOT / "native" / "latex_native.cpp",
    ],
    ids=lambda p: p.name,
)
def test_real_files(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    assert rust.mask_latex_comments(text) == latex_parser.mask_latex_comments(text)
    assert rust.strip_latex_comments(text) == latex_parser.strip_latex_comments(text)
    for start in (0, 100, 1000, len(text) // 2):
        assert rust.read_latex_group(text, start, "{") == latex_parser.read_latex_group(
            text, start, "{"
        )


def _random_latex(rng: random.Random) -> str:
    atoms = [
        "{", "}", "[", "]", "\\", "%", "\n", " ", "a", "é", "日", "$",
        r"\verb|", "|", r"\url{", r"\begin{verbatim}", r"\end{verbatim}",
        "%20", "\\\\", "\\%",
    ]
    return "".join(rng.choice(atoms) for _ in range(rng.randint(0, 40)))


def test_fuzz_matches_python():
    rng = random.Random(20261209)
    for _ in range(200):
        _compare(_random_latex(rng))
