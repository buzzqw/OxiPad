#!/usr/bin/env python3
"""Esporta il riferimento vivo di NotePadPQ in fixtures/ui/.

Un solo avvio dell'applicazione (con i plugin) produce:
  npq_menu.tsv      menu, sottomenu, icone e scorciatoie
  npq_toolbars.tsv  barra principale e barre LaTeX/Markdown, in ordine
  npq_context.tsv   menu contestuali di editor e scheda

Uso:  xvfb-run -a python3 tools/npq_export.py /percorso/NotePadPQ
"""
import json
import os
import sys
import tempfile
from pathlib import Path

npq = Path(sys.argv[1]).resolve()
root = Path(__file__).resolve().parent.parent
out = root / "fixtures" / "ui" / "npq_menu.tsv"
out_toolbars = root / "fixtures" / "ui" / "npq_toolbars.tsv"
out_context = root / "fixtures" / "ui" / "npq_context.tsv"
home = Path(tempfile.mkdtemp(prefix="npq-export-"))
(home / "doc.tex").write_text("\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n")
(home / "tbl.tsv").write_text("nome\tvalore\nalpha\t1\nbeta\t2\n")
(home / "doc.md").write_text("# Titolo\n\nTesto con [[destinazione]] e `codice`.\n")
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

from PyQt6.QtCore import QEventLoop, QPoint, QTimer  # noqa: E402
from PyQt6.QtGui import QContextMenuEvent  # noqa: E402
from PyQt6.Qsci import QsciScintilla  # noqa: E402
from PyQt6.QtWidgets import QApplication, QFrame, QMenu, QToolButton  # noqa: E402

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


def strip_amp(label: str) -> str:
    return label.replace("&&", "\0").replace("&", "").replace("\0", "&")


def export_menu(win):
    from ui.main_window import _ICON_MAP

    keys = {action: key for key, action in win._actions.items()}
    plugin_icons = dict(getattr(win, "_plugin_icon_actions", []))
    rows = []

    def walk(menu, prefix):
        menu.aboutToShow.emit()
        for action in menu.actions():
            if action.isSeparator():
                continue
            label = strip_amp(action.text())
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
            walk(top.menu(), strip_amp(top.text()))
    with out.open("w", encoding="utf-8") as stream:
        stream.write("# generato da tools/npq_export.py — non modificare a mano\n")
        stream.write("# percorso\tchiave\ticona\tscorciatoia\n")
        for row in rows:
            stream.write("\t".join(cell.replace("\t", " ").replace("\n", " ") for cell in row) + "\n")
    print(f"menu: {len(rows)} voci, {sum(1 for r in rows if r[2])} con icona -> {out}")


# ── Barre ─────────────────────────────────────────────────────────────────────

def export_toolbars(win):
    from ui.main_window import _ICON_MAP

    keys = {action: key for key, action in win._actions.items()}
    rows = []

    def menu_rows(prefix, menu):
        for action in menu.actions():
            if action.isSeparator():
                rows.append((prefix, "sep", "", "", "", "", "", ""))
                continue
            label = strip_amp(action.text())
            icon = "" if action.icon().isNull() else "icon"
            rows.append((prefix, "menu-item", icon, label, "", action.shortcut().toString(), "", action.isEnabled()))
            if action.menu() is not None:
                menu_rows(f"{prefix} › {label}", action.menu())

    def dump_action(bar, index, action, button=None):
        key = keys.get(action, "")
        icon = _ICON_MAP.get(key, "") if not action.icon().isNull() else ""
        text = strip_amp(action.text())
        if isinstance(button, QToolButton):
            text = strip_amp(button.text()) or text
        kind = "split" if isinstance(button, QToolButton) and button.menu() is not None else "button"
        rows.append((bar, str(index), kind, icon, text, action.toolTip(),
                     action.shortcut().toString(), action.isCheckable()))
        if isinstance(button, QToolButton) and button.menu() is not None:
            menu_rows(f"{bar} › {text}", button.menu())

    # Barra principale
    for index, action in enumerate(win._toolbar.actions()):
        if action.isSeparator():
            rows.append(("principale", str(index), "sep", "", "", "", "", ""))
        elif action.isVisible():
            dump_action("principale", index, action, win._toolbar.widgetForAction(action))

    # Barre del linguaggio: si legge il layout dopo che la barra si è
    # ricostruita per ciascuna lingua.
    bar = getattr(win, "_lang_toolbar", None)
    if bar is not None:
        for name, is_md in (("markdown", True), ("latex", False)):
            bar._rebuild(is_md=is_md, is_tex=not is_md)
            index = 0
            layout = bar._layout
            for i in range(layout.count()):
                widget = layout.itemAt(i).widget()
                if widget is None:
                    continue
                if isinstance(widget, QFrame) and widget.width() <= 12:
                    rows.append((name, str(index), "sep", "", "", "", "", ""))
                    index += 1
                    continue
                if isinstance(widget, QToolButton):
                    action = widget.defaultAction()
                    if action is not None:
                        dump_action(name, index, action, widget)
                    else:
                        icon = widget.property("npq_icon") or ""
                        text = strip_amp(widget.text())
                        rows.append((name, str(index), "button", icon, text, widget.toolTip(), "",
                                     widget.isCheckable()))
                        if widget.menu() is not None:
                            menu_rows(f"{name} › {text or widget.toolTip()}", widget.menu())
                    index += 1
                    continue
                if widget.objectName() == "LatexSplitBtn":
                    main = widget.findChild(QToolButton, "SplitMain")
                    arrow = next((c for c in widget.findChildren(QToolButton) if c is not main), None)
                    icon = widget.property("npq_icon") or ""
                    text = strip_amp(main.text()) if main is not None else ""
                    tip = main.toolTip() if main is not None else (widget.property("npq_tip") or "")
                    rows.append((name, str(index), "split", icon, text, tip, "", False))
                    if arrow is not None and arrow.menu() is not None:
                        menu_rows(f"{name} › {text or tip}", arrow.menu())
                    index += 1

    with out_toolbars.open("w", encoding="utf-8") as stream:
        stream.write("# generato da tools/npq_export.py — non modificare a mano\n")
        stream.write("# barra\tindice\ttipo\ticona\ttesto\tsuggerimento\tscorciatoia\tselezionabile\n")
        for row in rows:
            stream.write("\t".join(str(cell).replace("\t", " ").replace("\n", " ") for cell in row) + "\n")
    print(f"barre: {len(rows)} voci -> {out_toolbars}")


# ── Menu contestuali ─────────────────────────────────────────────────────────

def export_context(win):
    rows = []
    captured = []

    class CaptureMenu(QMenu):
        def exec(self, *args, **kwargs):
            captured.append(self)
            return None

    def walk_menu(context, prefix, menu):
        for action in menu.actions():
            if action.isSeparator():
                rows.append((context, f"{prefix}|sep", "", "", "", ""))
                continue
            label = strip_amp(action.text())
            path = f"{prefix} › {label}" if prefix else label
            icon = "" if action.icon().isNull() else "icon"
            rows.append((context, path, icon, action.shortcut().toString(),
                         action.isCheckable(), action.isEnabled()))
            if action.menu() is not None:
                walk_menu(context, path, action.menu())

    import editor.editor_widget as editor_module
    import ui.tab_manager as tabs_module

    originals = (editor_module.QMenu, tabs_module.QMenu)
    editor_module.QMenu = CaptureMenu
    tabs_module.QMenu = CaptureMenu
    try:
        def point_at(editor, position):
            x = editor.SendScintilla(QsciScintilla.SCI_POINTXFROMPOSITION, 0, position)
            y = editor.SendScintilla(QsciScintilla.SCI_POINTYFROMPOSITION, 0, position)
            return QPoint(int(x), int(y) + 4)

        def capture(context, editor, select=None, position=8):
            print(f"contesto {context}: cattura", flush=True)
            captured.clear()
            if select is not None:
                editor.selectAll()
            else:
                editor.setSelection(0, 0, 0, 0)
            point = point_at(editor, position)
            event = QContextMenuEvent(
                QContextMenuEvent.Reason.Mouse,
                point,
                editor.mapToGlobal(point),
            )
            editor.contextMenuEvent(event)
            print(f"contesto {context}: event finito", flush=True)
            if captured:
                walk_menu(context, "", captured[-1])
            else:
                print(f"contesto {context}: nessun menu catturato")

        win.open_files([home / "doc.tex"])
        pump(1200)
        editor = win._tab_manager.current_editor()
        capture("editor-tex", editor)
        # Stesso editor, testo tabulare: niente nuove schede (aprire un .tsv
        # attiva il plugin foglio di calcolo e blocca l'export).
        editor.setText("nome\tvalore\nalpha\t1\nbeta\t2\n")
        capture("editor-tabella", editor, select=True)
        from editor.lexers import set_lexer_by_extension
        set_lexer_by_extension(editor, ".md")
        md = "# Titolo\n\nTesto con [[destinazione]] e `codice`.\n"
        editor.setText(md)
        capture("editor-markdown", editor, select=True, position=md.index("[[") + 3)

        tile = win._tab_manager._active
        tabs = tile.tab_manager
        captured.clear()
        bar = tabs._tab_bar
        rect = bar.tabRect(bar.currentIndex())
        tabs._show_tab_context_menu(rect.center() if rect.isValid() else QPoint(5, 5))
        if captured:
            walk_menu("scheda", "", captured[-1])
        else:
            print("contesto scheda: nessun menu catturato")
    finally:
        editor_module.QMenu, tabs_module.QMenu = originals

    with out_context.open("w", encoding="utf-8") as stream:
        stream.write("# generato da tools/npq_export.py — non modificare a mano\n")
        stream.write("# contesto\tpercorso\ticona\tscorciatoia\tselezionabile\tabilitata\n")
        for row in rows:
            stream.write("\t".join(str(cell).replace("\t", " ").replace("\n", " ") for cell in row) + "\n")
    print(f"contestuali: {len(rows)} voci -> {out_context}")


def export_all():
    app = QApplication.instance()
    win = next(w for w in app.topLevelWidgets() if type(w).__name__ == "MainWindow")
    pump(2500)
    win.open_files([home / "doc.tex"])
    pump(1500)
    export_menu(win)
    export_toolbars(win)
    export_context(win)


def patched(*args):
    def go():
        code = 0
        try:
            export_all()
        except Exception:
            import traceback

            traceback.print_exc()
            code = 1
        os._exit(code)

    QTimer.singleShot(3000, go)
    return original_exec()


QApplication.exec = patched
os.chdir(npq)

# Strumentazione della barra del linguaggio: i pulsanti non espongono la
# chiave dell'icona, quindi la si annota al momento della creazione.
from ui import language_toolbar as lt  # noqa: E402

_load_icon = lt._load_icon
_last_icon = [""]


def load_icon(key, mw):
    _last_icon[0] = key
    return _load_icon(key, mw)


lt._load_icon = load_icon

_add_icon_btn = lt._LanguageToolbarWidget._add_icon_btn


def add_icon_btn(self, icon_key, fallback_text, tooltip, checkable=False):
    btn = _add_icon_btn(self, icon_key, fallback_text, tooltip, checkable)
    btn.setProperty("npq_icon", lt._MD_ICON_FILES.get(icon_key, ""))
    return btn


lt._LanguageToolbarWidget._add_icon_btn = add_icon_btn

_make_split = lt._LanguageToolbarWidget._make_split_button


def make_split(self, text, tooltip, icon=None, icon_key=""):
    # Solo chi passa davvero un'icona la riceve: gli split di solo testo
    # (sezione, dimensione, ambiente, cite) non ereditano l'ultima caricata.
    explicit = icon is not None or bool(icon_key)
    icon_key = icon_key or (_last_icon[0] if explicit else "")
    container, main_btn, arrow_btn = _make_split(self, text, tooltip, icon, icon_key)
    container.setProperty("npq_icon", lt._MD_ICON_FILES.get(icon_key, ""))
    container.setProperty("npq_tip", tooltip)
    _last_icon[0] = ""
    return container, main_btn, arrow_btn


lt._LanguageToolbarWidget._make_split_button = make_split

import main  # noqa: E402

main.main()
