"""U2/U4 differential: Rust interpreter against Pygments on Rust sources."""

from __future__ import annotations

from pathlib import Path

import pytest
from pygments.lexers import get_lexer_by_name

from core import pq_syntax_native as rust

TABLES = (Path(__file__).resolve().parents[1] / "fixtures" / "syntax" / "lexers.json").read_text(encoding="utf-8")
LEXER = get_lexer_by_name("rust", stripnl=False, stripall=False, ensurenl=False)

SOURCES = [
    "fn main() { println!(\"hello\"); }\n",
    "use std::fmt;\n/// Doc.\n#[derive(Debug)]\nstruct P<'a> { x: &'a str }\n",
    "let s = r#\"raw \"q\"\n\"#;\nlet c = 'x';\n",
    "/* a /* nested */ b */\nlet n = 1_000u32 + 0xFF;\n",
    "impl<T> Trait for X<T> where T: Clone { fn f(&self) -> Option<T> { None } }\n",
    "macro_rules! m { ($x:expr) => { $x + 1 }; }\n",
    "pub async unsafe extern \"C\" fn f() -> ! { loop {} }\n",
    "match x { Some(v) if v > 0 => v, _ => 0 }\n",
    "let v: Vec<u8> = vec![1, 2, 3];\nlet s = \"città\";\n",
]


def _expected(source: str):
    return [(start, start + len(value), str(ttype))
            for start, ttype, value in LEXER.get_tokens_unprocessed(source)]


@pytest.mark.parametrize("source", SOURCES)
def test_rust_sources_match_pygments(source):
    assert rust.tokenize("rust", source, TABLES) == _expected(source)
