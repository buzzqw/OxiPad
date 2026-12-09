"""Differential tests: the Rust Find in Files matcher against Python `re`.

The kernel replaces `_search_text` in ``ui/find_replace.py``.  This file does
not import the Qt dialog (the reference loop is reproduced here) so it runs in
a headless environment; the existing ``tests/test_find_in_files_search.py``
covers the integration wherever PyQt6 is available.
"""

from __future__ import annotations

import random
import re

import pytest

from core import pq_search_native as rust
from core.text_search import literal_search_source

MAX_ENTRIES = 5_000


def _reference(text: str, pattern: re.Pattern):
    count = 0
    hits = []
    for i, line in enumerate(text.split("\n")):
        found = list(pattern.finditer(line))
        if found:
            count += len(found)
            if len(hits) < MAX_ENTRIES:
                hits.append((i, line, found[0].start(), found[0].end()))
    return count, hits


WORDS = ["alfa", "Beta", "città", "cafe\u0301", "l'uomo", "l’uomo", "a  b", "--", "…",
         "x", "", "\x1c", "foo bar", "\\section", "{", "}", "\t", "CITTÀ"]

REGEXES = [r"\w+", r"^a", r"a$", r"\s+", r"b\s*a", r"(?i)alfa", r"(?<!l)'", r"x(?!y)",
           r"\Aalfa", r"alfa\Z", r"^$", r"[^a]+", r"(?:Beta|città)", r"\bx\b", r"\\section\{",
           r"a|", r".", r"(?P<w>alfa)(?P=w)?", r"\d*", r"(?<=a)b", r"(a)\1", r"\w", r"\W", r"\b", r"\B", r"\S"]


def _random_text(rng: random.Random) -> str:
    lines = []
    for _ in range(rng.randrange(0, 40)):
        lines.append(" ".join(rng.choice(WORDS) for _ in range(rng.randrange(0, 6))))
    newline = rng.choice(["\n", "\r\n"])
    return newline.join(lines) + rng.choice(["", newline])


@pytest.mark.parametrize("seed", range(20))
def test_literal_and_regex_searches_match_the_line_loop(seed):
    rng = random.Random(seed)
    for _ in range(20):
        text = _random_text(rng)
        if rng.random() < 0.5:
            query = rng.choice([w for w in WORDS if w]) if rng.random() < 0.8 else "alfa\nBeta"
            source = literal_search_source(query)
        else:
            source = rng.choice(REGEXES)
        case_insensitive = rng.random() < 0.5
        pattern = re.compile(source, re.IGNORECASE if case_insensitive else 0)
        expected = _reference(text, pattern)
        actual = rust.search_text(text, source, case_insensitive, MAX_ENTRIES)
        assert actual == expected, (source, case_insensitive, text)


def test_native_reports_character_offsets_on_non_ascii_lines():
    text = "città: perché\n"
    count, hits = rust.search_text(text, "perché", False, MAX_ENTRIES)
    assert count == 1
    assert hits == [(0, "città: perché", 7, 13)]


def test_native_counts_beyond_the_reported_cap():
    text = "alfa\n" * 6_000
    count, hits = rust.search_text(text, "alfa", False, MAX_ENTRIES)
    assert count == 6_000
    assert len(hits) == MAX_ENTRIES


def test_unsupported_pattern_raises_value_error_for_the_python_fallback():
    with pytest.raises(ValueError):
        rust.search_text("x", "(?a)x", False, MAX_ENTRIES)
