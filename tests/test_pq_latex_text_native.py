"""Differential tests: `oxi-latex::text` against `core/latex_text.py`."""

from __future__ import annotations

import random

import pytest

from core import latex_text as py

PIECES = [
    "testo normale", "\\begin{itemize}", "\\end{itemize}",
    "\\begin{equation}", "\\end{equation}", "\\begin{align*}",
    "\\end{align*}", "\\begin{verbatim}", "\\end{verbatim}",
    "% commento con \\begin{fake}", "$x + y$", "$$a$$", "\\[z\\]",
    "\\(w\\)", "\\$ non math", "\\textbf{grassetto}", "{graffa}",
    "\\section{Titolo}", "", "città", "cafe\u0301", "a \\\\ b",
]


@pytest.mark.parametrize("seed", range(30))
def test_random_documents_match_the_fallback(seed, monkeypatch):
    rng = random.Random(seed)
    for _ in range(25):
        text = "\n".join(rng.choice(PIECES) for _ in range(rng.randrange(0, 15)))
        if rng.random() < 0.4:
            text = ("\\documentclass{article}\n\\begin{document}\n"
                    + text + "\n\\end{document}")
        line = rng.randrange(0, 20)
        col = rng.randrange(0, 40)
        native_envs = py.find_open_environments(text, line, col)
        native_words = py.count_words(text)
        positions = sorted({0, len(text), *(rng.randrange(0, len(text) + 1) for _ in range(15))})
        native_math = [py.is_in_math_mode(text, position) for position in positions]

        monkeypatch.setattr(py, "_native", None)
        fallback_envs = py.find_open_environments(text, line, col)
        fallback_words = py.count_words(text)
        fallback_math = [py.is_in_math_mode(text, position) for position in positions]
        monkeypatch.undo()

        assert native_envs == fallback_envs, text
        assert native_words == fallback_words, text
        assert native_math == fallback_math, (text, positions)


def test_word_count_excludes_preamble_and_commands():
    text = ("\\documentclass{article}\n\\begin{document}\n"
            "Hello \\textbf{world}!\n\nBye\n\\end{document}")
    assert py.count_words(text) == {
        "words": 3,
        "chars": len(text),
        "chars_nospace": len("".join(text.split())),
        "lines": text.count("\n") + 1,
        "paragraphs": 2,
    }


def test_math_state_covers_delimiters_environments_and_comments():
    assert py.is_in_math_mode("$x$", 1)
    assert not py.is_in_math_mode("$x$", 3)
    assert py.is_in_math_mode("\\begin{equation}x", 16)
    assert not py.is_in_math_mode("% $x$\ny", 6)
    assert py.is_in_math_mode("\\[x\\]", 2)
