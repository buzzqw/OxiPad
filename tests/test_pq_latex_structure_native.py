"""Differential tests: the Rust LaTeX structure helpers against Python.

Covers `wrap_with_environment`, `toggle_math_delimiters` and
`section_shift_edits` from ``core/latex_structure.py``.
"""

from __future__ import annotations

import random

import pytest

from core import latex_structure, pq_latex_native as rust


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(latex_structure, "_native", None)


CORPUS = [
    "",
    "plain text",
    "\\section{A}\ntext\n\\subsection{B}\nmore\n\\section{C}\n",
    "\\section*{S}\n\\subsection{X}\n",
    "before $x + y$ after",
    "$$a$$ and $b$",
    "\\[z\\]\n",
    "\\begin{equation*}a = b\\end{equation*}\n",
    "\\begin{align*}x &= 1\\end{align*}\n",
    "\\(p\\) testo",
    "cost \\$5 and $x$",
    "% $commented$\n$real$",
    "à è $màth$ 日本語 $x$",
    "\\section{A}\n$\\frac{a}{b}$\n\\section{B}\n",
    "\\section\n{A}",
]


def _compare(text: str) -> None:
    assert rust.wrap_with_environment("a\nb\n", "env", "") == (
        latex_structure.wrap_with_environment("a\nb\n", "env")
    )
    lines = text.count("\n") + 1
    for line in range(lines + 1):
        for column in (0, 1, 5, 12):
            expected = latex_structure.toggle_math_delimiters(text, line, column)
            actual = rust.toggle_math_delimiters(text, line, column)
            expected_tuple = None if expected is None else (
                expected.start_line, expected.start_column,
                expected.end_line, expected.end_column, expected.replacement,
            )
            assert actual == expected_tuple, (text, line, column)
        for delta in (-2, -1, 1, 2):
            expected = latex_structure.section_shift_edits(text, line, delta)
            actual = rust.section_shift_edits(text, line, delta)
            assert actual == [
                (e.line, e.start_column, e.end_column, e.replacement) for e in expected
            ], (text, line, delta)


@pytest.mark.parametrize("text", CORPUS, ids=range(len(CORPUS)))
def test_corpus_matches_python(text):
    _compare(text)


def _random_latex(rng: random.Random) -> str:
    atoms = [
        "\\section{", "\\subsection{", "\\subsubsection*{", "}", "{", "$", "$$",
        "\\[", "\\]", "\\(", "\\)", "\\begin{equation*}", "\\end{equation*}",
        "\\begin{align*}", "\\end{align*}", "&", "\n", " ", "a", "é", "\\%",
        "%", "\\\\",
    ]
    return "".join(rng.choice(atoms) for _ in range(rng.randint(0, 30)))


def test_fuzz_matches_python():
    rng = random.Random(20261209)
    for _ in range(150):
        _compare(_random_latex(rng))
