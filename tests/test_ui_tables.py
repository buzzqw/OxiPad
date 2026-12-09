"""Schema, copertura e stabilità dei fixture UI esportati da U2."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "fixtures" / "ui"
GENERATOR = ROOT / "tools" / "oracle" / "gen_ui_tables.py"


def _load(name: str) -> dict:
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))


def _generator():
    spec = importlib.util.spec_from_file_location("gen_ui_tables", GENERATOR)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ── Azioni ────────────────────────────────────────────────────────────────────


def test_actions_schema_and_labels():
    data = _load("actions.json")
    assert data["language"] == "en"
    rows = data["actions"]
    assert data["count"] == len(rows) > 100
    keys = [row["key"] for row in rows]
    assert len(keys) == len(set(keys))
    for row in rows:
        assert set(row) == {"key", "text", "palette_label", "shortcut",
                            "shortcuts", "checkable"}
        clean = row["text"].replace("&", "").strip()
        assert clean and clean != f"action.{row['key']}"
        # Primaria = prima sequenza; etichetta = formato della palette.
        assert row["shortcut"] == (row["shortcuts"][0] if row["shortcuts"] else "")
        expected = f"{clean}    [{row['shortcut']}]" if row["shortcut"] else clean
        assert row["palette_label"] == expected


def test_default_shortcuts_are_unique_and_overrides_applied():
    data = _load("actions.json")
    seen: dict[str, str] = {}
    for row in data["actions"]:
        for seq in row["shortcuts"]:
            assert seq not in seen, f"{seq}: {seen[seq]}, {row['key']}"
            seen[seq] = row["key"]
    by_key = {row["key"]: row for row in data["actions"]}
    for key, shortcut in data["shipped_overrides"].items():
        assert by_key[key]["shortcuts"] == [shortcut]
    assert by_key["lsp_format"]["shortcut"] == "Ctrl+Alt+Shift+F"
    assert by_key["toggle_checklist"]["shortcut"] == "Ctrl+Alt+L"
    assert by_key["save"]["shortcut"] == "Ctrl+S"
    assert by_key["distraction_free"]["shortcuts"][0] == "F11"
    assert len(by_key["distraction_free"]["shortcuts"]) > 1
    # Ordine di registrazione: il menu File viene per primo.
    assert data["actions"][0]["key"] == "new"
    assert "command_palette" in by_key


def test_duplicate_detection_raises():
    gen = _generator()
    gen._check_duplicates({"a": ["Ctrl+S"], "b": ["Ctrl+O"]}, "ok")
    with pytest.raises(gen.TableError, match="Ctrl\\+S: a, b"):
        gen._check_duplicates({"a": ["Ctrl+S"], "b": ["F2", "Ctrl+S"]}, "test")


# ── Temi e stili ──────────────────────────────────────────────────────────────


def test_builtin_themes_are_complete():
    data = _load("themes.json")
    assert len(data["ui_keys"]) == 17
    assert data["order"] == list(data["themes"])
    assert {"Dark", "Light", "Monokai", "Plain Dark", "Plain Light"} <= set(data["order"])
    for name, theme in data["themes"].items():
        assert {"meta", "ui", "tokens", "font"} <= set(theme), name
        assert set(data["ui_keys"]) <= set(theme["ui"]), name
        assert theme["tokens"]["default"], name
        assert "size" in theme["font"] and "family" in theme["font"], name


def test_style_maps_resolve_in_every_theme():
    styles = _load("style_map.json")
    themes = _load("themes.json")["themes"]
    for lexer in ("latex", "pygments"):
        table = styles[lexer]
        numbers = [row["style"] for row in table]
        assert numbers == list(range(len(table))), lexer
        for row in table:
            assert row["name"] and row["theme_key"]
            for name, theme in themes.items():
                assert row["theme_key"] in theme["tokens"], (lexer, row, name)
    latex = {row["name"]: row["theme_key"] for row in styles["latex"]}
    assert latex["Command"] == "command"
    assert latex["Math"] == "math"
    assert latex["Verbatim"] == "string"


# ── Stabilità del generatore ─────────────────────────────────────────────────


def test_generator_reports_a_stable_fixture():
    result = subprocess.run(
        [sys.executable, str(GENERATOR), "--check"],
        cwd=ROOT, capture_output=True, text=True, timeout=300)
    assert result.returncode == 0, result.stdout + result.stderr
