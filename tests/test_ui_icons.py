"""Fixture delle icone della menubar: schema, deduplica, --check stabile."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "fixtures" / "ui" / "icons"
TOOL = ROOT / "tools" / "oracle" / "export_menu_icons.py"
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"


def _load_tool():
    spec = importlib.util.spec_from_file_location("export_menu_icons", TOOL)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _index() -> dict:
    return json.loads((ICONS / "index.json").read_text(encoding="utf-8"))


def _png_size(data: bytes) -> tuple[int, int]:
    assert data[:8] == PNG_MAGIC
    return struct.unpack(">II", data[16:24])


def test_schema():
    idx = _index()
    assert idx["schema"] == 1
    assert idx["language"] == "en"
    assert idx["count"] == len(idx["icons"]) > 0
    keys = {"path", "indices", "label", "action", "file", "width", "height", "sha256"}
    seen_paths = set()
    for e in idx["icons"]:
        assert set(e) == keys
        assert isinstance(e["path"], list) and e["path"][-1] == e["label"]
        assert len(e["indices"]) == len(e["path"])
        key = (tuple(e["path"]), tuple(e["indices"]))
        assert key not in seen_paths
        seen_paths.add(key)
        data = (ICONS / e["file"]).read_bytes()
        assert _png_size(data) == (e["width"], e["height"])
        assert hashlib.sha256(data).hexdigest() == e["sha256"]


def test_stable_names():
    tool = _load_tool()
    idx = _index()
    owners: dict[str, dict] = {}
    for e in idx["icons"]:
        owners.setdefault(e["file"], e)  # primo in ordine di menubar
    for name, e in owners.items():
        assert name == tool.path_id(e["path"], e["indices"]) + ".png"


def test_dedup():
    idx = _index()
    by_hash: dict[str, set[str]] = {}
    for e in idx["icons"]:
        by_hash.setdefault(e["sha256"], set()).add(e["file"])
    # un solo file per contenuto, e viceversa
    assert all(len(files) == 1 for files in by_hash.values())
    files = {e["file"] for e in idx["icons"]}
    assert len(files) == len(by_hash) == idx["unique"]
    on_disk = {p.name for p in ICONS.glob("*.png")}
    assert on_disk == files
    digests = [hashlib.sha256(p.read_bytes()).hexdigest() for p in ICONS.glob("*.png")]
    assert len(digests) == len(set(digests))


def test_stale_reasons_detects_changes(tmp_path):
    tool = _load_tool()
    index = {"schema": 1, "icons": []}
    files = {"a.png": PNG_MAGIC + b"a"}
    assert tool.stale_reasons(tmp_path, index, files)  # vuoto: stale
    tool.write(tmp_path, index, files)
    assert tool.stale_reasons(tmp_path, index, files) == []
    (tmp_path / "orfano.png").write_bytes(b"x")
    assert any("orfano" in r for r in tool.stale_reasons(tmp_path, index, files))
    tool.write(tmp_path, index, files)
    assert not (tmp_path / "orfano.png").exists()
    (tmp_path / "a.png").write_bytes(b"y")
    assert any("diverso" in r for r in tool.stale_reasons(tmp_path, index, files))


def test_check_is_stable_and_language_independent():
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen",
               LANG="it_IT.UTF-8", LANGUAGE="it")
    proc = subprocess.run([sys.executable, str(TOOL), "--check"], cwd=ROOT,
                          env=env, capture_output=True, text=True, timeout=300)
    assert proc.returncode == 0, proc.stderr[-2000:]


def test_rust_embedding_is_stable():
    script = ROOT / "tools" / "oracle" / "gen_menu_icons_rs.py"
    result = subprocess.run(
        [sys.executable, str(script), "--check"],
        cwd=ROOT, capture_output=True, text=True, timeout=60,
    )
    assert result.returncode == 0, result.stdout + result.stderr
