#!/usr/bin/env python3
"""Genera i fixture UI (unità U2) dalla 2.3.0: azioni, temi, mappe stili.

Scrive in ``fixtures/ui/`` tre JSON deterministici:

* ``actions.json``  -- le azioni di ``MainWindow._actions`` in ordine di
  registrazione, con testo, etichetta di palette e scorciatoie di default
  dopo ``ui.keybinding._capture_default_shortcuts`` (override inclusi);
* ``themes.json``   -- ``UI_KEYS`` e ``BUILTIN_THEMES`` di ``config/themes.py``;
* ``style_map.json`` -- stile lexer -> chiave tema per il lexer LaTeX custom
  (``editor/lexer_latex_custom.STYLE_TOKEN``) e per ``PygmentsLexer``.

La ``MainWindow`` è costruita offscreen con directory XDG temporanee (nessuna
``shortcuts.json`` o impostazione utente) e lingua inglese.

Il generatore fallisce (exit 2) se trova scorciatoie di default duplicate --
anche quelle che ``_capture_default_shortcuts`` azzererebbe in silenzio -- o
azioni senza etichetta.

Uso::

    QT_QPA_PLATFORM=offscreen python tools/oracle/gen_ui_tables.py [--check]

``--check`` non scrive nulla ed esce con 1 se un fixture è stale.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = _ROOT / "fixtures" / "ui"
LANGUAGE = "en"


class TableError(Exception):
    """Dati UI non validi (scorciatoie duplicate, azioni senza etichetta)."""


def _isolate() -> str:
    """Directory XDG private, prima di creare qualunque oggetto Qt."""
    tmp = tempfile.mkdtemp(prefix="oxi-ui-tables-")
    for var in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME"):
        path = os.path.join(tmp, var.lower())
        os.makedirs(path, exist_ok=True)
        os.environ[var] = path
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    if str(_ROOT) not in sys.path:
        sys.path.insert(0, str(_ROOT))
    return tmp


def _dump(data: object) -> str:
    return json.dumps(data, ensure_ascii=False, indent=1) + "\n"


# ── Azioni ────────────────────────────────────────────────────────────────────


def _shipped_shortcuts(actions) -> dict[str, list[str]]:
    """Scorciatoie dichiarate dal codice, prima della deduplicazione silenziosa."""
    from ui import keybinding

    shipped = {}
    for key, action in actions.items():
        override = keybinding._SHIPPED_DEFAULT_OVERRIDES.get(key)
        shipped[key] = [override] if override else [
            s.toString() for s in action.shortcuts() if not s.isEmpty()
        ]
    return shipped


def _check_duplicates(table: dict[str, list[str]], stage: str) -> None:
    owners: dict[str, str] = {}
    dups = []
    for key, sequences in table.items():
        for seq in sequences:
            if seq in owners and owners[seq] != key:
                dups.append(f"{seq}: {owners[seq]}, {key}")
            owners.setdefault(seq, key)
    if dups:
        raise TableError(f"scorciatoie duplicate ({stage}): " + "; ".join(dups))


def collect_actions() -> dict:
    from PyQt6.QtWidgets import QApplication

    app = QApplication.instance() or QApplication([])

    from i18n.i18n import I18n
    I18n.instance().set_language(LANGUAGE)

    from ui import keybinding

    shipped: dict[str, list[str]] = {}
    original = keybinding.load_and_apply_shortcuts

    def recording(actions):
        # Chiamata a ogni _build_menus: conta l'ultima (stato finale).
        shipped.clear()
        shipped.update(_shipped_shortcuts(actions))
        return original(actions)

    keybinding.load_and_apply_shortcuts = recording
    try:
        from ui.main_window import MainWindow
        mw = MainWindow()
    finally:
        keybinding.load_and_apply_shortcuts = original

    if I18n.instance().current_language() != LANGUAGE:
        raise TableError(f"lingua attiva {I18n.instance().current_language()!r}, attesa {LANGUAGE!r}")

    actions = mw._actions
    if list(shipped) != list(actions):
        raise TableError("le azioni registrate non coincidono con quelle di load_and_apply_shortcuts")
    _check_duplicates(shipped, "dichiarate")

    defaults = keybinding._capture_default_shortcuts(actions)
    all_defaults = {k: keybinding._default_shortcuts(k, a) for k, a in actions.items()}
    _check_duplicates(all_defaults, "dopo _capture_default_shortcuts")

    rows = []
    missing = []
    for key, action in actions.items():
        text = action.text()
        clean = text.replace("&", "").strip()
        if not clean or clean == f"action.{key}":
            missing.append(key)
        current = action.shortcut().toString()
        if current != defaults[key]:
            raise TableError(f"{key}: scorciatoia attiva {current!r} != default {defaults[key]!r}")
        rows.append({
            "key": key,
            "text": text,
            "palette_label": f"{clean}    [{current}]" if current else clean,
            "shortcut": defaults[key],
            "shortcuts": all_defaults[key],
            "checkable": action.isCheckable(),
        })
    if missing:
        raise TableError("azioni senza etichetta: " + ", ".join(missing))

    mw.deleteLater()
    app.processEvents()
    return {
        "source": "ui/main_window.py MainWindow._actions + ui/keybinding.py",
        "language": LANGUAGE,
        "shipped_overrides": dict(keybinding._SHIPPED_DEFAULT_OVERRIDES),
        "count": len(rows),
        "actions": rows,
    }


# ── Temi e mappe stili ───────────────────────────────────────────────────────


def collect_themes() -> dict:
    from config.themes import BUILTIN_THEMES, UI_KEYS

    return {
        "source": "config/themes.py",
        "ui_keys": list(UI_KEYS),
        "order": list(BUILTIN_THEMES),
        "themes": BUILTIN_THEMES,
    }


def _style_table(names: dict[int, str], tokens: dict[int, str]) -> list[dict]:
    return [
        {"style": num, "name": names[num], "theme_key": tokens[num]}
        for num in sorted(tokens)
    ]


def collect_style_maps() -> dict:
    from editor import lexer_latex_custom as latex
    from editor import pygments_lexer as pyg

    return {
        "source": "editor/lexer_latex_custom.py STYLE_TOKEN, "
                  "editor/pygments_lexer.py _STYLE_TO_TOKEN_KEY",
        "latex": _style_table(latex._STYLE_NAMES, latex.STYLE_TOKEN),
        "pygments": _style_table(pyg._STYLE_NAMES, pyg._STYLE_TO_TOKEN_KEY),
    }


def render() -> dict[str, str]:
    return {
        "actions.json": _dump(collect_actions()),
        "themes.json": _dump(collect_themes()),
        "style_map.json": _dump(collect_style_maps()),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true",
                        help="non scrive; exit 1 se un fixture è stale")
    args = parser.parse_args(argv)

    tmp = _isolate()
    try:
        files = render()
    except TableError as exc:
        print(f"errore: {exc}", file=sys.stderr)
        return 2
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    stale = []
    for name, content in files.items():
        path = OUT_DIR / name
        current = path.read_text(encoding="utf-8") if path.exists() else None
        if current == content:
            continue
        stale.append(name)
        if not args.check:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
            print(f"scritto {path.relative_to(_ROOT)}")

    if args.check:
        if stale:
            print("fixture stale: " + ", ".join(stale), file=sys.stderr)
            return 1
        print("fixture aggiornati")
    return 0


if __name__ == "__main__":
    # os._exit: evita crash in chiusura di Qt/QScintilla con widget ancora vivi.
    code = main()
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(code)
