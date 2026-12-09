"""Differential: Rust line-ending detection against editor.editor_widget."""

from __future__ import annotations

import random

import pytest

from core import pq_encoding_native as rust
from editor.editor_widget import LineEnding


@pytest.mark.parametrize("seed", range(20))
def test_line_ending_matches_python(seed):
    rng = random.Random(seed)
    pieces = ["a", "\n", "\r", "\r\n", "b", " ", "città"]
    for _ in range(200):
        text = "".join(rng.choice(pieces) for _ in range(rng.randrange(0, 40)))
        assert rust.detect_line_ending(text) == LineEnding.detect(text).name, repr(text)
