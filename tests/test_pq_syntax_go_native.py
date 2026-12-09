"""U2 differential: the Rust Pygments interpreter against Pygments on Go."""

from __future__ import annotations

import random
from pathlib import Path

import pytest
from pygments.lexers import get_lexer_by_name

from core import pq_syntax_native as rust

TABLES = (Path(__file__).resolve().parents[1] / "fixtures" / "syntax" / "lexers.json").read_text(encoding="utf-8")
LEXER = get_lexer_by_name("go", stripnl=False, stripall=False, ensurenl=False)

SOURCES = [
    "package main\n\nfunc main() {}\n",
    "// commento\n/* blocco */\nvar x int = 42\n",
    "type Point struct { X, Y float64 }\n",
    "const (\n\ta = iota\n\tb = 1 << 3\n)\n",
    "s := `raw\nstring`\nt := \"quote\\n\"\nr := 'x'\n",
    "if x >= 1 && y != 2 { return nil }\n",
    "go func() { defer close(ch) }()\n",
    "import (\n\t\"fmt\"\n\t\"os\"\n)\n",
    "switch v := x.(type) {\ncase int:\n\tfmt.Println(v)\n}\n",
    "for i := 0; i < 10; i++ { ch <- i }\n",
    "complex := 1.5e-3 + 0x2A + 0o17 + 0b101\n",
    "var _ = append(make([]byte, 0), 1)\n",
]

WORDS = ["package", "func", "var", "type", "struct", "map", "chan", "const",
         "break", "continue", "default", "defer", "else", "fallthrough", "for",
         "go", "goto", "if", "range", "return", "select", "switch", "true",
         "false", "nil", "iota", "int", "string", "bool", "byte", "rune",
         "append", "cap", "close", "complex", "copy", "delete", "len", "make",
         "new", "panic", "print", "println", "recover", "x", "y", "main"]


def _expected(source: str):
    return [(start, start + len(value), str(ttype))
            for start, ttype, value in LEXER.get_tokens_unprocessed(source)]


def _actual(source: str):
    return rust.tokenize("go", source, TABLES)


@pytest.mark.parametrize("source", SOURCES)
def test_known_go_sources_match_pygments(source):
    assert _actual(source) == _expected(source)


@pytest.mark.parametrize("seed", range(20))
def test_random_go_sources_match_pygments(seed):
    rng = random.Random(seed)
    for _ in range(20):
        lines = []
        for _ in range(rng.randrange(1, 8)):
            parts = []
            for _ in range(rng.randrange(0, 6)):
                choice = rng.random()
                if choice < 0.55:
                    parts.append(rng.choice(WORDS))
                elif choice < 0.7:
                    parts.append(str(rng.randrange(0, 1000)))
                elif choice < 0.85:
                    parts.append(rng.choice(["(", ")", "{", "}", "[", "]", ",", ";", ":", ".", "=", "+", "-", "*", "/", "&&", "||", "==", "!=", "<=", ">="]))
                else:
                    parts.append(rng.choice(['"str"', "`raw`", "'x'"]))
            lines.append(" ".join(parts))
        source = "\n".join(lines) + "\n"
        assert _actual(source) == _expected(source), source
