"""U3 differential: native style bytes against `PygmentsLexer._style_runs`."""

from __future__ import annotations

from pathlib import Path

import pytest

from core import pq_syntax_native as rust
from editor.pygments_lexer import PygmentsLexer

TABLES = (Path(__file__).resolve().parents[1] / "fixtures" / "syntax" / "lexers.json").read_text(encoding="utf-8")

SAMPLES = {
    "go": [
        b"package main\nfunc main() {}\n",
        b"// comment\nvar x = 42\n",
        b"let s = \"citt\xc3\xa0\"\n",
        b"a := 1\r\nb := 2\r\n",
    ],
    "rust": [
        b"fn main() { println!(\"hi\"); }\n",
        b"/* block */ let n = 1u32;\n",
        b"let s = \"citt\xc3\xa0\";\n",
        b"use std::fmt;\r\n",
    ],
}


def _reference(alias: str, data: bytes, span: int):
    lexer = PygmentsLexer(alias, alias)
    out = bytearray()
    for width, style in lexer._style_runs(lexer._pygments_lexer, data, span):
        out.extend([style] * width)
    return bytes(out)


@pytest.mark.parametrize("alias", sorted(SAMPLES))
def test_style_bytes_match_the_python_reference(alias):
    for source in SAMPLES[alias]:
        for span in (1, 5, len(source) - 1, len(source), len(source) + 10):
            assert rust.style(alias, source, span, TABLES) == _reference(alias, source, span), (alias, source, span)


def test_unknown_alias_raises_value_error():
    with pytest.raises(ValueError):
        rust.style("cobol", b"x", 1, TABLES)
