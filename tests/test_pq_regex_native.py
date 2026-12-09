"""Differential tests: the Rust ReDoS guard against the Python heuristic.

The behavioral tests for `has_catastrophic_backtracking` already live in
``tests/test_non_latex_replace_unicode.py`` and now exercise the Rust kernel
automatically (``core.safe_regex`` prefers it when installed).  Here we only
compare the two implementations on edge cases and random patterns.
"""

from __future__ import annotations

import random

import pytest

from core import pq_regex_native as rust
from core import text_search
from core.safe_regex import _NESTED_QUANTIFIER

CORPUS = [
    "",
    "hello",
    r"(a+)+$",
    r"(.*)*",
    r"(\d+){2,}",
    r"(ab*)+",
    r"(foo|bar)+",
    r"a+?",
    r"(\d{1,3}\.){3}\d{1,3}",
    r"\(a+\)",
    r"\\(a+)+",
    r"((a+)+)+",
    r"(a{2,})+",
    r"(a{2,5})+",  # {2,5} is not the QUANTIFIER form (needs "{2,}")
    r"(a{ 2 , })+",
    r"(a\{2,\})+",
    r"(a+)+\\",
    "(é+)+",
    r"(a+)\s*+",
    r"(a+)" + "\n" + "+",
]


@pytest.mark.parametrize("pattern", CORPUS, ids=range(len(CORPUS)))
def test_corpus_matches_python(pattern):
    assert rust.has_catastrophic_backtracking(pattern) == bool(
        _NESTED_QUANTIFIER.search(pattern)
    )


def _random_pattern(rng: random.Random) -> str:
    alphabet = list("()\\*+{}[]0123456789 ,a.\n\t|?") + ["é", "٣", "½", "\u00a0", "\x1c"]
    return "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 30)))


def test_fuzz_against_python():
    rng = random.Random(20261209)
    mismatches = []
    for _ in range(2000):
        pattern = _random_pattern(rng)
        if rust.has_catastrophic_backtracking(pattern) != bool(
            _NESTED_QUANTIFIER.search(pattern)
        ):
            mismatches.append(pattern)
    assert not mismatches, mismatches[:10]


# ── text_search: varianti tipografiche e normalizzazione ─────────────────────

QUERIES = [
    "",
    "hello",
    "a.b+c",
    "{x} [y]",
    "back\\slash",
    "line\nbreak\ttab",
    "'", "’", "‘", "‛", "′",
    '"', "“", "”", "„", "‟", "″",
    "-", "–", "—", "−",
    " ", "\u00a0", "\u2009", "\u202f",
    "...", "…", "....", "a...b",
    "--", "a--b", "---",
    "d’Artagnan",
    "“città” – à la carte",
    "café", "cafe\u0301", "caf\u00e9\u0301",
    "à", "a\u0300", "á", "a\u0301",
    "emoji 😀 日本語",
    "\u0416",
]


def _python_fold(text):
    return text.translate(text_search._FOLD)


def test_text_search_matches_python(monkeypatch):
    monkeypatch.setattr(text_search, "_native", None)
    text_search.literal_search_source.cache_clear()
    reference = {q: text_search.literal_search_source(q) for q in QUERIES}
    text_search.literal_search_source.cache_clear()
    for query, expected in reference.items():
        assert rust.literal_search_source(query) == expected, query
        assert rust.fold_typography(query) == _python_fold(query), query


def test_text_search_fuzz(monkeypatch):
    monkeypatch.setattr(text_search, "_native", None)
    rng = random.Random(424242)
    alphabet = list(
        "'’‘\"“”„-–—− \u00a0\u2009éàü\u0300\u0301.()[]{}\\*+|$^?\n\t"
    ) + ["😀", "日", "…", "\u0416"]
    for _ in range(400):
        query = "".join(rng.choice(alphabet) for _ in range(rng.randint(0, 12)))
        text_search.literal_search_source.cache_clear()
        expected = text_search.literal_search_source(query)
        text_search.literal_search_source.cache_clear()
        assert rust.literal_search_source(query) == expected, query
        assert rust.fold_typography(query) == _python_fold(query), query

