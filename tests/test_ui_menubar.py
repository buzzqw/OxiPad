"""La menubar del guscio iced e' quella reale della 2.3.0."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "fixtures" / "ui" / "menubar.json"
EXPORTER = ROOT / "tools" / "oracle" / "export_menubar.py"


def _load():
    return json.loads(FIXTURE.read_text(encoding="utf-8"))


def _nodes(items):
    for item in items:
        if item.get("separator"):
            continue
        yield item
        yield from _nodes(item.get("items", []))


def _separators(items):
    total = 0
    for item in items:
        if item.get("separator"):
            total += 1
        else:
            total += _separators(item.get("items", []))
    return total


def test_fixture_has_the_real_menubar_shape():
    data = _load()
    menus = data["menus"]
    assert [m["text"] for m in menus] == [
        "File", "Edit", "Text", "Lines", "Search", "View", "Document",
        "Tools", "Build/Run", "Plugins", "Windows", "LaTeX", "Help",
    ]
    assert len(menus) == 13
    nodes = [node for menu in menus for node in _nodes(menu.get("items", []))]
    assert len(nodes) == 494
    assert sum("items" in node for node in nodes) == 31
    assert sum(_separators(menu.get("items", [])) for menu in menus) == 85
    assert next(m for m in menus if m["text"] == "File")["items"][0]["text"] == "New"


def test_export_is_stable():
    result = subprocess.run(
        [sys.executable, str(EXPORTER), "--check"],
        cwd=ROOT, capture_output=True, text=True, timeout=120,
        env={"QT_QPA_PLATFORM": "offscreen", "PATH": "/usr/bin:/bin"},
    )
    assert result.returncode == 0, result.stdout + result.stderr
