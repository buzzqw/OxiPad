//! Corpus per il benchmark: i campioni di `tests/test_pq_syntax_languages_native.py`.
pub const SAMPLES: &[(&str, &str)] = &[
    ("go", "package main\n\nfunc main() {}\n"),
    (
        "rust",
        "use std::fmt;\nfn main() { let s = r#\"raw\n\"#; }\n",
    ),
    (
        "kotlin",
        "package org.example.app\nimport kotlin.math.max\n@Ann class P(val x: Int) : Base() {\n    private val s = \"v $x ${max(x, 1) + 1}\"\n    fun Base.`quoted name`(a: Int): String = \"\"\"multi\n$a line\"\"\"\n    /* commento\n multiriga */ val n = 10L\n}\n",
    ),
    (
        "swift",
        "import Foundation\n@MainActor class P: NSObject {\n  func get(_ a: Int) -> String { let s = \"v \\(a + 1)\"; return s }\n  let m = \"\"\"\n  multi \\(a)\n  \"\"\"\n}\n",
    ),
    (
        "scala",
        "package a\nimport scala.collection.{immutable, mutable}\n@ann case class P(x: Int) extends B {\n  def get(a: Int): String = s\"v $a ${a + 1}\"\n  val n = 10L; val c = 'c'; val l = xs :+ 1\n  val t = \"\"\"x\ny\"\"\"\n}\n",
    ),
    (
        "dart",
        "import 'package:a/b.dart';\n/// Doc.\n@override\nclass P extends B {\n  int get(int a) { var s = \"v $a ${a + 1}\"; return 0x1F; }\n  final r = r'raw $x';\n  final m = '''\nmulti $s\n''';\n}\n",
    ),
    (
        "php",
        "<?php\nstrlen($x);\n$y = array_map('trim', $arr);\nfunction f($x) { return $x + 1; }\n?>\n",
    ),
    ("r", "f <- function(x) { x + 1 }\n# comment\n"),
    ("julia", "function f(x)\n    x + 1\nend\n"),
    (
        "haskell",
        "module Main where\nimport Data.List (sort)\n-- comment\n{- block\n   comment -}\nf :: Int -> Int\nf x = x + 1\ndata Maybe a = Nothing | Just a\ns = \"a\\n\"\nc = 'x'\n",
    ),
    (
        "elixir",
        "defmodule Foo do\n  @moduledoc \"\"\"\n  docs\n  \"\"\"\n  def bar(x) when is_integer(x) do\n    # comment\n    :atom\n    \"str #{x}\"\n    ~r/abc/i\n    x |> IO.inspect()\n  end\nend\n",
    ),
    (
        "toml",
        "title = \"TOML Example\"\n[owner]\nname = \"Tom\"\ndob = 1979-05-27T07:32:00Z\n[database]\nports = [ 8000, 8001, 8002 ]\nenabled = true\n# comment\n",
    ),
];
