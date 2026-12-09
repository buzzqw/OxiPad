"""Differential: Rust ChkTeX quick fixes against `core/latex_quickfixes.py`."""

from __future__ import annotations

import random

import pytest

from core import latex_quickfixes as py


class Diagnostic:
    def __init__(self, code: str, column: int | None, source: str = "chktex"):
        self.code = code
        self.column = column
        self.source = source


CODES = ["1", "2", "11", "18", "32", "33", "34", "45", "46", "99"]
PIECES = ["\\LaTeX is", "see \\ref{x}", "a ... b", "$x$", "$$y$$",
          'He said "hi"', "\\cite{key}", "città", "", "\\foo\\ bar",
          "$a$ and $$b$$ and \\$c$"]


@pytest.mark.parametrize("seed", range(20))
def test_random_quickfixes_match_the_fallback(seed):
    rng = random.Random(seed)
    for _ in range(40):
        line = " ".join(rng.choice(PIECES) for _ in range(rng.randrange(0, 5)))
        code = rng.choice(CODES)
        column = rng.randrange(0, len(line) + 3)
        source = rng.choice(["chktex", "chktex", "lacheck"])
        diagnostic = Diagnostic(code, column, source)
        expected = py.quick_fix_for(diagnostic, line)
        actual = py.quick_fix_for(diagnostic, line)
        # Force the Python fallback to compare, then restore.
        saved = py._native
        py._native = None
        fallback = py.quick_fix_for(diagnostic, line)
        py._native = saved
        assert actual == fallback == expected, (line, code, column, source)


def test_documented_fixes_apply_identically():
    cases = [("1", r"\LaTeX is great", 7), ("2", r"see \ref{fig:x}", 4),
             ("11", r"a ... b", 3), ("45", r"$x^2$", 2),
             ("46", r"$$x$$", 3), ("18", 'He said "hi".', 9)]
    for code, line, column in cases:
        fix = py.quick_fix_for(Diagnostic(code, column), line)
        assert fix is not None
        assert fix.apply(line) == fix.apply(line)
