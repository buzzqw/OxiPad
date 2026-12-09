"""Differential: Rust compiler-log parser against `latex_external_tools`."""

from __future__ import annotations

import random

import pytest

from core import latex_external_tools as py

LINES = [
    "Warning 1 in doc.tex line 4 -- Missing space after command.",
    'Warning 12 in "chapters/a.tex" line 3 column 7 -- something',
    "Error 2 in doc.tex line 10 column 2 -- Undefined control sequence.",
    '"chapters/a.tex", line 12: Bad spelling.',
    '"chapters/a.tex", line 12, column 5: Bad spelling.',
    "doc.tex:8:3: error: Undefined control sequence.",
    "doc.tex:8: warning: check this",
    "doc.tex:9 - info: note",
    "C:\\work\\doc.tex:8:3: fatal: broken",
    "just noise without a diagnostic",
    "Warning 1 in doc.tex line 4 -- Missing space after command.",
    "",
]


def _normalise(rows):
    return [row for row in rows]


@pytest.mark.parametrize("seed", range(20))
def test_random_logs_match_the_fallback(seed, monkeypatch):
    rng = random.Random(seed)
    for _ in range(20):
        output = "\n".join(rng.choice(LINES) for _ in range(rng.randrange(0, 15)))
        source = rng.choice(["chktex", "lacheck", "latex"])
        default_file = rng.choice([None, "main.tex", "/tmp/with space.tex"])
        native = py.parse_latex_diagnostics(output, source=source, default_file=default_file)
        monkeypatch.setattr(py, "_native", None)
        fallback = py.parse_latex_diagnostics(output, source=source, default_file=default_file)
        monkeypatch.undo()
        assert native == fallback, (output, source, default_file)


def test_auxiliary_tools_match_the_fallback(monkeypatch):
    rng = random.Random(7)
    pieces = [r"\makeindex", r"\makeglossaries", r"\makenomenclature",
              r"% \makeindex", "text", r"\\% comment", "\\printindex",
              "% comment\n\\makeglossaries"]
    for _ in range(300):
        text = " ".join(rng.choice(pieces) for _ in range(rng.randrange(0, 12)))
        native = py.detect_latex_auxiliary_tools(text)
        monkeypatch.setattr(py, "_native", None)
        fallback = py.detect_latex_auxiliary_tools(text)
        monkeypatch.undo()
        assert native == fallback, text
