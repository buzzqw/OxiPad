"""Differential tests: Rust kernel vs pure-Python fallback for ``bibtex_format``.

Every assertion runs the same input through both paths: the native module
(``core.pq_bibtex_native``) and the Python implementation with ``_native``
patched back to ``None``.  Divergences are bugs, not tuning knobs.
"""

from __future__ import annotations

import random

import pytest

import core.bibtex_format as bf


def _require_native() -> None:
    if bf._native is None:
        pytest.skip("core.pq_bibtex_native non compilato")


def _snapshot(text: str) -> dict[str, object]:
    return {
        "parse": bf.parse_bib_entries(text),
        "format": bf.format_bibtex(text),
        "format_raw": bf.format_bibtex(
            text, indent="\t", align=False, trailing_comma=False
        ),
        "sort_key": bf.sort_bibtex(text, by="key"),
        "sort_year": bf.sort_bibtex(text, by="year-desc"),
        "sort_author": bf.sort_bibtex(text, by="author"),
        "duplicates": bf.find_duplicate_keys(text),
    }


def _assert_same(monkeypatch: pytest.MonkeyPatch, text: str) -> None:
    _require_native()
    native = _snapshot(text)
    monkeypatch.setattr(bf, "_native", None)
    python = _snapshot(text)
    assert native == python, f"divergenza su {text!r}"


CASES = [
    # Metadata blocks and comments that hide fake entries.
    "@string{jan = {January}}\n"
    "@comment{ignored @article{fake, title={x}}}\n"
    "@preamble{preamble text}\n"
    "@article{a, author={A}, title={T}}\n",
    # Parenthesized entries and whitespace before the opening delimiter.
    "@book ( key )\n@book  (key, author={B}, year={2020})\n",
    # Nested braces, quoted values and commas inside values.
    '@misc{a, title={A {Nested}, title}, note="x, y", year={2020}}\n',
    # Nested ``@`` inside a value must not start a new entry.
    "@misc{a, note={contact @foo bar}, title={T}}\n",
    # Escaped quotes and backslashes.
    '@book{k, author="Roe", title="The 5\\" disk", note={a\\\\b}}\n',
    # Percent inside braces is not a comment.
    "@misc{p, title={50% coverage}, year={1999}}\n",
    # Malformed entries: unclosed, header without delimiter, empty key.
    "@misc{unclosed, title={x}\n"
    "@article no delimiter here\n"
    "@misc{, title={no key}}\n"
    "@misc{ok, title={fine}}\n",
    # Entry without fields and empty body.
    "@misc{empty}\n@misc{alsoempty, }\n",
    # Unicode, emoji and combining marks in keys and values.
    "@misc{café, author={José Ñandú}, title={日本語のタイトル}}\n"
    "@misc{😀k, note={emoji 😀🦀 and e\u0301}, year={2021}}\n"
    "@misc{ключ, author={Иван and Altro}, title={Ζωή}}\n",
    # Duplicate keys (including a metadata block with the same key).
    "@misc{dup, title={One}}\n"
    "@misc{b, title={Two}}\n"
    "@misc{dup, title={Three}}\n"
    "@string{dup = {ignored}}\n",
    # Sorting by year: explicit year, date fallback, unparseable year.
    "@misc{old, date={2018-05}}\n"
    "@misc{new, year={2021}}\n"
    "@misc{unknown, year={no year here}}\n"
    "@misc{empty_year, year={}}\n",
    # Sorting by author: "and", comma form, missing author.
    "@misc{z, author={Zeta, Zoe and Other}}\n"
    "@misc{a, author={Alpha Beta}}\n"
    "@misc{m, title={no author}}\n"
    "@misc{b, author={beta and gamma}, year={1999}}\n",
    # CRLF text and a preamble with many blank lines.
    "% header\r\n\r\n\r\n@article{b, year={2020}}\r\n@article{a, year={2019}}\r\n",
    # Same key different case: keys are compared case-insensitively for sort.
    "@misc{B, title={upper}}\n@misc{a, title={lower}}\n",
    # Values with braces that look like fields.
    "@misc{q, title={a = b}, note={c = {d = e}}}\n",
]


@pytest.mark.parametrize("text", CASES, ids=range(len(CASES)))
def test_differential_corpus(monkeypatch: pytest.MonkeyPatch, text: str) -> None:
    _assert_same(monkeypatch, text)


_FRAGMENTS = [
    "{A}",
    "{a, b}",
    '"q, u"',
    "plain",
    "2020",
    "2019-05",
    "Doe, John and Smith, Jane",
    "café",
    "😀",
    "{nested {deep}}",
    "50%",
    'a\\"b',
    "a\\\\b",
    "@foo bar",
    "  spaced  ",
    "",
    "{a = b}",
]

_KEYS = ["a", "b", "c", "dup", "é1", "😀k", "K2", "ключ", "same", "same"]
_KINDS = ["article", "book", "misc", "string", "comment", "preamble", "inproceedings"]
_FIELDS = ["title", "year", "author", "date", "note", "journal"]


def _random_entry(rng: random.Random) -> str:
    kind = rng.choice(_KINDS)
    key = rng.choice(_KEYS)
    fields = [
        f"{rng.choice(_FIELDS)} = {rng.choice(_FRAGMENTS)}"
        for _ in range(rng.randint(0, 4))
    ]
    body = ", ".join([key, *fields])
    opening, closing = rng.choice([("{", "}"), ("(", ")")])
    return f"@{kind}{opening}{body}{closing}\n"


def _random_text(rng: random.Random) -> str:
    parts: list[str] = []
    for _ in range(rng.randint(0, 6)):
        roll = rng.random()
        if roll < 0.12:
            parts.append(
                rng.choice(
                    [
                        "% comment\n",
                        "\n\n",
                        "@string{jan = {January}}\n",
                        "@comment{ignored @article{fake, title={x}}}\n",
                        "junk text\n",
                    ]
                )
            )
        elif roll < 0.20:
            parts.append("@malformed{unclosed, title={x}\n")
        else:
            parts.append(_random_entry(rng))
    return "".join(parts)


@pytest.mark.parametrize("seed", range(300))
def test_differential_random(monkeypatch: pytest.MonkeyPatch, seed: int) -> None:
    rng = random.Random(seed)
    _assert_same(monkeypatch, _random_text(rng))


def test_native_module_exposes_format_functions() -> None:
    _require_native()
    for name in (
        "parse_bib_entries",
        "format_bibtex",
        "sort_bibtex",
        "find_duplicate_keys",
    ):
        assert hasattr(bf._native, name)
