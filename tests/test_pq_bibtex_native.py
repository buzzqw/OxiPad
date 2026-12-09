"""Differential tests: the Rust BibTeX scanner against the Python reference.

The Python implementation in ``core/bibtex_parser.py`` is the spec.  Here it is
forced back to pure Python (``_native = None``) and compared with the Rust
kernel on a corpus of tricky inputs and on random fuzz.
"""

from __future__ import annotations

import random

import pytest

from core import bibtex_parser, pq_bibtex_native as rust

CORPUS = [
    "",
    "plain text",
    "@article{a1, title={T}, year=2020}",
    "@book(k1, title={T})",
    "% comment\n@article{a2, title={T}}",
    "@article{a3, title={50% coverage}, year=2001}",
    '@article{a4, title="The 5\\" disk", author={Doe, John}}',
    "@article{a5, title={A {Nested {Brace}}}, author = {{Doe, John} and Smith, J.}}",
    "@string{foo = {bar}}\n@preamble{x}\n@comment{c}\n@misc{m1, title={x}}",
    "@article{dup, title={first}}\n@article{dup, title={second}}",
    "@article{broken, title={unclosed",
    "@article{esc, title={a\\}b}, year={2000}}",
    "@article{crlf, title={T},\r\n year=1999}\r\n",
    "@article{uni, author={Müller, Hans}, title={Città – “quotes”}, year=2018}",
    "@article{noKey, }",
    "@article{, title={x}}",
    "@unknown-type{k2, author=Smith}",
    "@article{x1, date={2021-03-04}}",
    "@article{x2, AUTHOR={Last, First}, Title={A  title\n with   spaces}}",
    "  @article{ spaced , title={T} }\n",
]


def _compare(text: str) -> None:
    assert rust.strip_bib_comments(text) == bibtex_parser._strip_bib_comments(text)
    assert rust.split_bibtex_items(text) == bibtex_parser.split_bibtex_items(text)
    for index, c in enumerate(text):
        if c in "{(":
            assert rust.find_bibtex_entry_end(text, index, c) == (
                bibtex_parser.find_bibtex_entry_end(text, index, c)
            ), (text, index)
    assert rust.find_bibtex_keys(text) == bibtex_parser.find_bibtex_keys(text)
    assert rust.parse_bibtex_entries(text) == bibtex_parser.parse_bibtex_entries(text)


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(bibtex_parser, "_native", None)


@pytest.mark.parametrize("text", CORPUS, ids=range(len(CORPUS)))
def test_corpus_matches_python(text):
    _compare(text)


def _random_bib(rng: random.Random) -> str:
    atoms = [
        "@", "article", "book", "{", "}", "(", ")", ",", "=", " ", "\n", "\t",
        "%", '"', "\\", "title", "author", "year", "1999", "Doe, John",
        " and ", "é", "日", "😀", "#", "-", "_", "x", "0",
    ]
    return "".join(rng.choice(atoms) for _ in range(rng.randint(0, 40)))


def test_fuzz_matches_python():
    rng = random.Random(20261209)
    for _ in range(500):
        text = _random_bib(rng)
        _compare(text)
