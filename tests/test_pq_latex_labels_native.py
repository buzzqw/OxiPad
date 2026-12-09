"""Differential tests: Rust label contexts against `core/latex_labels.py`."""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import latex_labels as py
from core import pq_latex_native as rust
from core.latex_labels import SourceText

SECTIONS = ["part", "chapter", "section", "subsection", "subsubsection",
            "paragraph", "subparagraph"]
ENVIRONMENTS = ["figure", "figure*", "table", "equation", "align",
                "algorithm", "lstlisting", "theorem", "lemma", "proof",
                "frame", "unknown-env"]
PREFIXES = ["fig", "figure", "tab", "tbl", "eq", "eqn", "sec", "sub",
            "ch", "alg", "lst", "code", "thm", "lem", "prop", "cor",
            "def", "app", "misc", "x"]


def _arguments(definitions, sources):
    return (
        [(str(item["key"]),
          None if item.get("file") is None else str(item["file"]),
          int(item.get("command_start", 0)))
         for item in definitions],
        [(None if item.path is None else str(item.path), item.text)
         for item in sources],
    )


def test_native_matches_the_fallback(monkeypatch):
    rng = random.Random(11)
    sources = [SourceText(Path("one.tex"), ""), SourceText(None, "")]
    for _ in range(300):
        prefix = rng.choice(PREFIXES)
        key = f"{prefix}:{rng.randrange(100)}" if rng.random() < 0.7 else f"key{rng.randrange(100)}"
        pieces = []
        for _ in range(rng.randrange(0, 5)):
            choice = rng.random()
            if choice < 0.4:
                pieces.append(f"\\{rng.choice(SECTIONS)}{{Titolo}}")
            elif choice < 0.8:
                pieces.append(f"\\begin{{{rng.choice(ENVIRONMENTS)}}}")
            else:
                pieces.append("% \\begin{figure} testo")
        text = "\n".join(pieces) + "\n\\label{" + key + "}"
        command_start = rng.randrange(0, len(text) + 1)
        source = rng.choice(sources)
        source = SourceText(source.path, text)
        definition = {"key": key, "file": source.path, "command_start": command_start}
        expected = py.label_contexts([definition], [source])
        monkeypatch.setattr(py, "_native", None)
        fallback = py.label_contexts([definition], [source])
        monkeypatch.undo()
        arguments = _arguments([definition], [source])
        assert rust.label_contexts(*arguments) == fallback == expected


def test_source_selection_by_file():
    sources = [
        SourceText(Path("a.tex"), "\\begin{figure}"),
        SourceText(Path("b.tex"), "\\section{B}"),
        SourceText(None, "\\begin{table}"),
    ]
    definitions = [
        {"key": "one", "file": Path("b.tex"), "command_start": 8},
        {"key": "two", "file": None, "command_start": 12},
        {"key": "three", "file": Path("missing.tex"), "command_start": 0},
    ]
    arguments = _arguments(definitions, sources)
    assert rust.label_contexts(*arguments) == py.label_contexts(definitions, sources)
