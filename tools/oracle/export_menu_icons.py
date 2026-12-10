#!/usr/bin/env python3
"""Esporta le icone reali delle azioni della menubar della 2.3.0 in PNG.

Costruisce la stessa MainWindow di ``export_menubar.py`` (offscreen, profilo
XDG temporaneo, lingua fissata a ``en``), percorre ricorsivamente la menubar e,
per ogni QAction con icona non nulla, rende l'icona alla sua dimensione nativa
e la salva in ``fixtures/ui/icons/``.

- Nome stabile: ``<sha256(percorso)[:16]>.png``, dove il percorso e' la catena
  di etichette inglesi (``["File", "Save"]``) piu' l'indice posizionale, cosi' non
  dipende dalla lingua attiva dell'utente.
- Deduplica: icone con PNG identico (sha256 dei byte) condividono un solo file,
  quello del primo percorso in ordine di menubar.
- Indice ``fixtures/ui/icons/index.json``: percorso/etichetta -> file, con
  dimensioni e hash del PNG.

Solo lettura del codice applicativo, nessuna modifica.

    QT_QPA_PLATFORM=offscreen python tools/oracle/export_menu_icons.py
    QT_QPA_PLATFORM=offscreen python tools/oracle/export_menu_icons.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "fixtures" / "ui" / "icons"
INDEX_NAME = "index.json"
LANGUAGE = "en"
SCHEMA = 1


def _isolate_profile() -> None:
    root = tempfile.mkdtemp(prefix="oxi-menu-icons-")
    for var, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                     ("XDG_CACHE_HOME", "cache"), ("XDG_STATE_HOME", "state")):
        path = os.path.join(root, sub)
        os.makedirs(path, exist_ok=True)
        os.environ[var] = path
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")


def path_id(path: list[str], indices: list[int]) -> str:
    """Identificatore stabile del percorso: etichette + posizioni."""
    key = json.dumps([path, indices], ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(key.encode("utf-8")).hexdigest()[:16]


def collect() -> tuple[dict, dict[str, bytes]]:
    """Restituisce (indice, {nome_file: byte_png})."""
    _isolate_profile()
    sys.path.insert(0, str(ROOT))

    from PyQt6.QtCore import QBuffer, QByteArray, QIODevice
    from PyQt6.QtGui import QImage
    from PyQt6.QtWidgets import QApplication

    from i18n.i18n import I18n
    from ui.main_window import MainWindow

    app = QApplication.instance() or QApplication([])
    I18n.instance().set_language(LANGUAGE)
    window = MainWindow()
    keys_by_action = {id(a): k for k, a in getattr(window, "_actions", {}).items()}

    def render(icon) -> tuple[bytes, int, int]:
        sizes = icon.availableSizes()
        if sizes:
            size = max(sizes, key=lambda s: (s.width() * s.height(), s.width()))
        else:
            from PyQt6.QtCore import QSize
            size = icon.actualSize(QSize(24, 24))
        pixmap = icon.pixmap(size)
        image = pixmap.toImage().convertToFormat(QImage.Format.Format_ARGB32)
        image.setDevicePixelRatio(1.0)
        data = QByteArray()
        buf = QBuffer(data)
        buf.open(QIODevice.OpenModeFlag.WriteOnly)
        image.save(buf, "PNG")
        buf.close()
        return bytes(data), image.width(), image.height()

    entries: list[dict] = []
    files: dict[str, bytes] = {}
    file_by_digest: dict[str, str] = {}

    def walk(actions, path: list[str], indices: list[int]) -> None:
        for pos, action in enumerate(actions):
            if action.isSeparator():
                continue
            label = action.text().replace("&", "")
            cur_path = path + [label]
            cur_idx = indices + [pos]
            icon = action.icon()
            if not icon.isNull():
                png, width, height = render(icon)
                if width > 0 and height > 0:
                    digest = hashlib.sha256(png).hexdigest()
                    name = file_by_digest.get(digest)
                    if name is None:
                        name = path_id(cur_path, cur_idx) + ".png"
                        file_by_digest[digest] = name
                        files[name] = png
                    entries.append({
                        "path": cur_path,
                        "indices": cur_idx,
                        "label": label,
                        "action": keys_by_action.get(id(action)),
                        "file": name,
                        "width": width,
                        "height": height,
                        "sha256": digest,
                    })
            menu = action.menu()
            if menu is not None:
                walk(menu.actions(), cur_path, cur_idx)

    walk(window._menubar.actions(), [], [])

    index = {
        "schema": SCHEMA,
        "source": "ui.main_window._build_menus + _rebuild_toolbar",
        "language": LANGUAGE,
        "count": len(entries),
        "unique": len(files),
        "icons": entries,
    }
    window.deleteLater()
    app.processEvents()
    return index, files


def render_index(index: dict) -> str:
    return json.dumps(index, ensure_ascii=False, indent=1) + "\n"


def stale_reasons(out_dir: Path, index: dict, files: dict[str, bytes]) -> list[str]:
    reasons: list[str] = []
    idx_path = out_dir / INDEX_NAME
    if not idx_path.exists() or idx_path.read_text(encoding="utf-8") != render_index(index):
        reasons.append(f"indice: {idx_path}")
    present = {p.name for p in out_dir.glob("*.png")} if out_dir.exists() else set()
    for name in sorted(set(files) - present):
        reasons.append(f"mancante: {name}")
    for name in sorted(present - set(files)):
        reasons.append(f"orfano: {name}")
    for name in sorted(set(files) & present):
        if (out_dir / name).read_bytes() != files[name]:
            reasons.append(f"diverso: {name}")
    return reasons


def write(out_dir: Path, index: dict, files: dict[str, bytes]) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    for old in out_dir.glob("*.png"):
        if old.name not in files:
            old.unlink()
    for name, data in files.items():
        target = out_dir / name
        if not target.exists() or target.read_bytes() != data:
            target.write_bytes(data)
    (out_dir / INDEX_NAME).write_text(render_index(index), encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true",
                        help="non scrivere; exit 1 se asset o indice sono stale")
    parser.add_argument("--out", type=Path, default=OUT_DIR,
                        help="cartella di destinazione (default: fixtures/ui/icons)")
    args = parser.parse_args(argv)
    index, files = collect()
    if args.check:
        reasons = stale_reasons(args.out, index, files)
        if reasons:
            for r in reasons:
                print(f"stale: {r}", file=sys.stderr)
            return 1
        print(f"ok: {args.out} ({index['count']} icone, {index['unique']} file)")
        return 0
    write(args.out, index, files)
    print(f"scritto {args.out} ({index['count']} icone, {index['unique']} file)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
