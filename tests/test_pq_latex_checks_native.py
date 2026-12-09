"""Differential tests: Rust tabular/TikZ checks against `core/latex_checks.py`.

The existing `tests/test_latex_checks.py` pins the oracle's own cases; this
file adds a deterministic random corpus so the port cannot drift.
"""

from __future__ import annotations

import random

import pytest

from core import latex_checks as py

SPECS = [
    "ll", "|l|c|r|", "*{2}{c}", r"l>{\centering}lp{2cm}",
    "|l|X[c]|X[2,m]|", "p{3cm}l", "S[table-format=1.2]c",
    r"*{2}{p{2cm}}", "l@{}c", "J", "",
]
CELLS = ["a", r"a \& b", "{x & y}", r"\multicolumn{2}{c}{m}", "1.5",
         r"\textbf{x}", "", " "]
RULES = ["", r"\hline ", r"\toprule ", r"\midrule ", r"\addlinespace[2pt] "]


def _random_table(rng: random.Random) -> str:
    spec = rng.choice(SPECS)
    env = rng.choice(["tabular", "tabular*", "tabularx", "array", "longtable"])
    if env == "tabular*":
        opening = f"\\begin{{{env}}}{{\\textwidth}}{{{spec}}}"
    elif env == "tabularx":
        opening = f"\\begin{{{env}}}{{\\textwidth}}{{{spec}}}"
    else:
        opening = f"\\begin{{{env}}}{{{spec}}}"
    lines = [opening]
    for _ in range(rng.randrange(1, 6)):
        cells = [rng.choice(CELLS) for _ in range(rng.randrange(0, 6))]
        row = " & ".join(cells)
        if rng.random() < 0.25:
            row = rng.choice(RULES) + row
        if rng.random() < 0.8:
            row += r" \\"
        if rng.random() < 0.15:
            row += " % commento \\begin{tabular}{ll}"
        lines.append(row)
    lines.append(f"\\end{{{env}}}")
    return "\n".join(lines)


def _random_tblr(rng: random.Random) -> str:
    spec = rng.choice(["ll", "lcr", "|l|X[c]|", "*{2}{c}"])
    lines = [f"\\begin{{tblr}}{{colspec={{{spec}}}}}"]
    for _ in range(rng.randrange(1, 5)):
        cells = [rng.choice(CELLS) for _ in range(rng.randrange(0, 5))]
        lines.append(" & ".join(cells) + r" \\")
    lines.append("\\end{tblr}")
    return "\n".join(lines)


@pytest.mark.parametrize("seed", range(25))
def test_tabular_issues_match_the_fallback(seed, monkeypatch):
    rng = random.Random(seed)
    for _ in range(15):
        text = _random_table(rng) if rng.random() < 0.8 else _random_tblr(rng)
        native = py.tabular_column_issues(text)
        monkeypatch.setattr(py, "_native", None)
        fallback = py.tabular_column_issues(text)
        monkeypatch.undo()
        assert native == fallback, text


@pytest.mark.parametrize("seed", range(10))
def test_tikz_issues_match_the_fallback(seed, monkeypatch):
    rng = random.Random(seed)
    commands = [r"\draw (0,0) -- (1,1)", r"\path (0,0);", r"\node {x}",
                r"\fill (0,0) circle (1);", r"\foreach \x in {1,...,3} {\draw (\x,0);}",
                r"\clip (0,0) rectangle (1,1)"]
    for _ in range(20):
        lines = ["\\begin{tikzpicture}"]
        for _ in range(rng.randrange(0, 6)):
            command = rng.choice(commands)
            if rng.random() < 0.3:
                command += ";"
            if rng.random() < 0.2:
                command += " % " + rng.choice(commands)
            lines.append(command)
        lines.append("\\end{tikzpicture}")
        text = "\n".join(lines)
        native = py.tikz_semicolon_issues(text)
        monkeypatch.setattr(py, "_native", None)
        fallback = py.tikz_semicolon_issues(text)
        monkeypatch.undo()
        assert native == fallback, text


def test_primitives_match_the_fallback(monkeypatch):
    rng = random.Random(3)
    alphabet = "abc&{}\\*[]pmblcrX!@<>0123. "
    for _ in range(400):
        text = "".join(rng.choice(alphabet) for _ in range(rng.randrange(0, 30)))
        position = rng.randrange(0, 5)
        native = (
            py.separator_positions(text),
            py.multicolumn_counts(text),
            py.count_tabular_cols(text),
            py.count_row_cols(text),
            py.nth_ampersand_pos(text, position),
            py.looks_like_length(text),
        )
        monkeypatch.setattr(py, "_native", None)
        fallback = (
            py.separator_positions(text),
            py.multicolumn_counts(text),
            py.count_tabular_cols(text),
            py.count_row_cols(text),
            py.nth_ampersand_pos(text, position),
            py.looks_like_length(text),
        )
        monkeypatch.undo()
        assert native == fallback, text
