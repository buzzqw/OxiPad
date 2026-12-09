"""Multi-language differential for the Rust Pygments interpreter (U4/U5)."""

from __future__ import annotations

from pathlib import Path

import pytest
from pygments.lexers import get_lexer_by_name

from core import pq_syntax_native as rust

TABLES = (Path(__file__).resolve().parents[1] / "fixtures" / "syntax" / "lexers.json").read_text(encoding="utf-8")

SAMPLES = {
    "go": "package main\n\nfunc main() {}\n",
    "rust": "use std::fmt;\nfn main() { let s = r#\"raw\n\"#; }\n",
    "kotlin": (
        "package org.example.app\nimport kotlin.math.max\n@Ann class P(val x: Int) : Base() {\n"
        "    private val s = \"v $x ${max(x, 1) + 1}\"\n"
        "    fun Base.`quoted name`(a: Int): String = \"\"\"multi\n$a line\"\"\"\n"
        "    /* commento\n multiriga */ val n = 10L\n}\n"
    ),
    "swift": (
        "import Foundation\n@MainActor class P: NSObject {\n"
        "  func get(_ a: Int) -> String { let s = \"v \\(a + 1)\"; return s }\n"
        "  let m = \"\"\"\n  multi \\(a)\n  \"\"\"\n}\n"
    ),
    "scala": (
        "package a\nimport scala.collection.{immutable, mutable}\n"
        "@ann case class P(x: Int) extends B {\n  def get(a: Int): String = s\"v $a ${a + 1}\"\n"
        "  val n = 10L; val c = 'c'; val l = xs :+ 1\n  val t = \"\"\"x\ny\"\"\"\n}\n"
    ),
    "dart": (
        "import 'package:a/b.dart';\n/// Doc.\n@override\nclass P extends B {\n"
        "  int get(int a) { var s = \"v $a ${a + 1}\"; return 0x1F; }\n"
        "  final r = r'raw $x';\n  final m = '''\nmulti $s\n''';\n}\n"
    ),
    "php": "<?php\nfunction f($x) { return $x + 1; }\n?>\n",
    "r": "f <- function(x) { x + 1 }\n# comment\n",
    "julia": "function f(x)\n    x + 1\nend\n",
}


@pytest.mark.parametrize("alias", sorted(SAMPLES))
def test_language_tokens_match_pygments(alias):
    source = SAMPLES[alias]
    lexer = get_lexer_by_name(alias, stripnl=False, stripall=False, ensurenl=False)
    expected = [(start, start + len(value), str(ttype))
                for start, ttype, value in lexer.get_tokens_unprocessed(source)]
    assert rust.tokenize(alias, source, TABLES) == expected
