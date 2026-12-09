"""Schema and stability checks for the Pygments tables exported by U0."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "fixtures" / "syntax" / "lexers.json"
GENERATOR = ROOT / "tools" / "oracle" / "gen_pygments_tables.py"

EXPECTED = {
    "go", "rust", "php", "swift", "kotlin", "scala",
    "dart", "r", "haskell", "elixir", "julia", "toml",
}


def test_fixture_covers_every_alias():
    data = json.loads(FIXTURE.read_text(encoding="utf-8"))
    assert data["pygments_version"]
    assert set(data["aliases"]) == EXPECTED
    aliases = {lexer["alias"] for lexer in data["lexers"]}
    assert aliases == EXPECTED
    for lexer in data["lexers"]:
        assert lexer["counts"]["states"] > 0
        assert lexer["counts"]["rules"] > 0
        assert lexer["state_order"]
        assert set(lexer["states"]) == set(lexer["state_order"])
        for rules in lexer["states"].values():
            for entry in rules:
                if entry["kind"] == "match":
                    assert "pattern" in entry
                    assert "action" in entry
                elif entry["kind"] == "include":
                    assert entry["state"] in lexer["states"]


@pytest.mark.skipif(
    os.environ.get("PQ_DISABLE_NATIVE") == "1",
    reason="the generator classifies regexes with the native kernel")
def test_generator_reports_a_stable_fixture():
    result = subprocess.run(
        [sys.executable, str(GENERATOR), "--check"],
        cwd=ROOT, capture_output=True, text=True, timeout=120)
    assert result.returncode == 0, result.stdout + result.stderr
