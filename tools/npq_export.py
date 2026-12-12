#!/usr/bin/env python3
"""Esporta il riferimento vivo di NotePadPQ in fixtures/ui/npq_menu.tsv.

Avvia NotePadPQ (con i plugin) in una HOME temporanea, apre un documento LaTeX
e uno Markdown e scrive per ogni voce di menu: percorso italiano, chiave
dell'azione, icona lucide, scorciatoia.

Uso:  xvfb-run -a python3 tools/npq_export.py /percorso/NotePadPQ
"""
import json
import os
import sys
import tempfile
from pathlib import Path

npq = Path(sys.argv[1]).resolve()
out = Path(__file__).resolve().parent.parent / "fixtures" / "ui" / "npq_menu.tsv"
home = Path(tempfile.mkdtemp(prefix="npq-export-"))
(home / "doc.tex").write_text("\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n")
os.environ.update(
    HOME=str(home),
    XDG_CONFIG_HOME=str(home / "config"),
    XDG_DATA_HOME=str(home / "data"),
    XDG_CACHE_HOME=str(home / "cache"),
    LANG="it_IT.UTF-8",
    LC_ALL="it_IT.UTF-8",
)
(home / "config" / "NotePadPQ").mkdir(parents=True)
(home / "config" / "NotePadPQ" / "settings.json").write_text(json.dumps({"i18n/language": "it"}))
sys.path.insert(0, str(npq))
sys.dont_write_bytecode = True
sys.argv = ["notepadpq"]

from core import single_instance as si  # noqa: E402

si.SingleInstance.send_args_if_secondary = lambda self, paths: False
si.SingleInstance.start_server = lambda self, callback: True

from PyQt6.QtCore import QEventLoop, QTimer  # noqa: E402
from PyQt6.QtWidgets import QApplication  # noqa: E402

original_exec = QApplication.exec


def pump(ms):
    loop = QEventLoop()
    QTimer.singleShot(ms, loop.quit)
    loop.exec()


# Icone che NotePadPQ assegna fuori da _ICON_MAP (sottomenu e plugin) o
# disegna da sé (quadratino colorato delle marcature: "swatch").
BY_LABEL = {
    "Vista divisa": "columns-2.svg",
    "Tipo di indentazione": "sliders.svg",
    "Cifra/Decifra": "lock.svg",
    "Database": "database.svg",
    "Visualizzatore PDF": "file-text.svg",
    "Editor Rich Text": "pen.svg",
    "Foglio di calcolo": "table.svg",
    "Evidenzia in ": "swatch",
    "Rimuovi tutti i mark": "eraser.svg",
}


def export_rows():
    app = QApplication.instance()
    win = next(w for w in app.topLevelWidgets() if type(w).__name__ == "MainWindow")
    pump(2500)
    win.open_files([home / "doc.tex"])
    pump(1500)
    from ui.main_window import _ICON_MAP

    keys = {action: key for key, action in win._actions.items()}
    plugin_icons = dict(getattr(win, "_plugin_icon_actions", []))
    rows = []

    def walk(menu, prefix):
        menu.aboutToShow.emit()
        for action in menu.actions():
            if action.isSeparator():
                continue
            label = action.text().replace("&&", "\0").replace("&", "").replace("\0", "&")
            path = f"{prefix} › {label}"
            key = keys.get(action, "")
            icon = _ICON_MAP.get(key or plugin_icons.get(action, ""), "") if not action.icon().isNull() else ""
            if not action.icon().isNull() and not icon:
                icon = next((v for k, v in BY_LABEL.items() if label.startswith(k)), "?")
            sub = action.menu()
            rows.append((path, key, icon, action.shortcut().toString()))
            if sub is not None:
                walk(sub, path)

    for top in win.menuBar().actions():
        if top.menu():
            walk(top.menu(), top.text().replace("&", ""))
    with out.open("w", encoding="utf-8") as stream:
        stream.write("# generato da tools/npq_export.py — non modificare a mano\n")
        stream.write("# percorso\tchiave\ticona\tscorciatoia\n")
        for row in rows:
            stream.write("\t".join(cell.replace("\t", " ").replace("\n", " ") for cell in row) + "\n")
    print(f"{len(rows)} voci, {sum(1 for r in rows if r[2])} con icona -> {out}")


def patched(*args):
    def go():
        code = 0
        try:
            export_rows()
        except Exception:
            import traceback

            traceback.print_exc()
            code = 1
        os._exit(code)

    QTimer.singleShot(3000, go)
    return original_exec()


QApplication.exec = patched
os.chdir(npq)
import main  # noqa: E402

main.main()
