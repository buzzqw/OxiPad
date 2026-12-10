"""Differential tests: `oxi-syntax` styles against `editor/pygments_lexer.py`."""

from __future__ import annotations

import itertools
import random

import pytest

from core import pq_syntax_native as rust
from editor import pygments_lexer as editor

ALIASES = ["go", "rust", "php", "swift", "kotlin", "scala", "dart",
           "r", "haskell", "elixir", "julia", "toml"]


def _all_token_types():
    from pygments.lexers import get_lexer_by_name
    from pygments.token import Token

    # Importing the lexers registers the custom subtypes they emit.
    for alias in ALIASES:
        get_lexer_by_name(alias)

    seen = set()
    def walk(token_type):
        tracked = seen.add
        tracked(token_type)
        for child in token_type.subtypes:
            walk(child)
    walk(Token)
    names = {str(token_type) for token_type in seen}
    # Synthetic paths cover structures not present in the standard tree.
    roots = ["Token", "Keyword", "Keyword.Type", "Comment", "Comment.Single",
             "Comment.Preproc", "Comment.PreprocFile", "String", "String.Doc",
             "String.Escape", "Number", "Name", "Name.Class", "Name.Function",
             "Name.Decorator", "Name.Namespace", "Name.Builtin", "Operator",
             "Punctuation", "Error"]
    for root, suffix in itertools.product(roots, ["", ".X", ".X.Y"]):
        names.add(root + suffix)
    return sorted(names)


def test_every_token_type_matches_the_editor_classifier():
    for name in _all_token_types():
        assert rust.classify(name) == editor._classify_token(_token(name)), name


def _token(name):
    from pygments.token import string_to_tokentype
    return string_to_tokentype(name)


def test_style_metadata_matches_the_editor_maps():
    for style in range(17):
        assert rust.style_name(style) == editor._STYLE_NAMES[style]
        assert rust.theme_key(style) == editor._STYLE_TO_TOKEN_KEY[style]
        assert rust.is_safe_restart(style) == (
            style in (editor.S_DEFAULT, editor.S_COMMENT_LINE))


def test_random_token_paths_match():
    rng = random.Random(5)
    parts = ["Keyword", "Type", "Comment", "Single", "Preproc", "String",
             "Doc", "Escape", "Number", "Name", "Class", "Function",
             "Decorator", "Namespace", "Builtin", "Operator", "Error", "X"]
    for _ in range(1000):
        name = ".".join(rng.choice(parts) for _ in range(rng.randrange(1, 4)))
        assert rust.classify(name) == editor._classify_token(_token(name)), name


def test_language_metadata_matches_the_editor():
    from editor import lexers

    expected = {}
    for extension, (alias, display) in lexers._PYGMENTS_EXT_MAP.items():
        entry = expected.setdefault(alias, {"display": display, "extensions": []})
        entry["extensions"].append(extension)

    actual = {language[0]: language for language in rust.languages()}
    assert set(actual) == set(expected)
    for alias, entry in expected.items():
        language = actual[alias]
        assert language[1] == entry["display"]
        assert set(language[2]) == set(entry["extensions"])
        line, (block_open, block_close) = lexers.get_comment_chars(entry["display"])
        assert language[3] == line
        assert (language[4], language[5]) == (block_open, block_close)
        assert rust.language_by_alias(alias.upper()) == language
        for extension in entry["extensions"]:
            assert rust.language_by_extension(extension.upper()) == language

    assert rust.language_by_alias("cobol") is None
    assert rust.language_by_extension(".txt") is None
