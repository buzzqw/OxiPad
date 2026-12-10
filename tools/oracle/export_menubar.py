#!/usr/bin/env python3
"""Esporta la menubar reale della 2.3.0 in fixtures/ui/menubar.json.

Il frontend iced non deve reinventare ordine, etichette, scorciatoie o
separatori: li legge da questo fixture, generato dalla stessa MainWindow che
usa QMenuBar.  Solo lettura del codice applicativo, nessuna modifica.

    QT_QPA_PLATFORM=offscreen python tools/oracle/export_menubar.py
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures" / "ui" / "menubar.json"
LANGUAGE = "en"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true",
                        help="non scrivere; exit 1 se il fixture e' stale")
    args = parser.parse_args()
    root = tempfile.mkdtemp(prefix="oxi-menubar-")
    for var, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                     ("XDG_CACHE_HOME", "cache"), ("XDG_STATE_HOME", "state")):
        path = os.path.join(root, sub)
        os.makedirs(path, exist_ok=True)
        os.environ[var] = path
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    sys.path.insert(0, str(ROOT))

    from PyQt6.QtGui import QKeySequence
    from PyQt6.QtWidgets import QApplication
    from i18n.i18n import I18n
    from ui.main_window import MainWindow

    app = QApplication([])
    I18n.instance().set_language(LANGUAGE)
    window = MainWindow()

    def text(action) -> str:
        return action.text().replace("&", "")

    def dump(action) -> dict:
        if action.isSeparator():
            return {"separator": True}
        menu = action.menu()
        item = {
            "text": text(action),
            "shortcut": action.shortcut().toString(
                QKeySequence.SequenceFormat.PortableText),
            "checkable": action.isCheckable(),
            "checked": action.isChecked(),
            "enabled": action.isEnabled(),
            "visible": action.isVisible(),
        }
        if menu is not None:
            item["items"] = [dump(child) for child in menu.actions()]
        return item

    menubar = window._menubar
    data = {
        "source": "ui.main_window._build_menus",
        "language": LANGUAGE,
        "menus": [dump(action) for action in menubar.actions()],
    }
    rendered = json.dumps(data, ensure_ascii=False, indent=1) + "\n"
    if args.check:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != rendered:
            print(f"stale: {OUT}", file=sys.stderr)
            return 1
        print(f"ok: {OUT}")
    else:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        OUT.write_text(rendered, encoding="utf-8")
        print(f"scritto {OUT} ({len(data['menus'])} menu)")
    window.deleteLater()
    app.processEvents()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
