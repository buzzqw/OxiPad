"""Test-oracolo U0 per la UI desktop (vedi docs/analisi/ui-desktop.md, §1.8).

Fissano sulla 2.3.0 il comportamento osservabile che `oxi-ui-model` dovrà
replicare: palette comandi, stringhe della statusbar con testo multibyte,
titolo "modificato" e ordine MRU/riattivazione dei tab.

Le etichette dipendono dalla lingua attiva: le attese sono costruite con
``tr()`` dove la stringa è tradotta, così il test pinna il *formato* e i
*numeri*, non l'inglese o l'italiano.

Nessun codice applicativo è modificato: dove la 2.3.0 ha un quirk, il test lo
documenta (commento "QUIRK") invece di correggerlo.
"""

from __future__ import annotations

import os
import shutil
import tempfile
import unittest
from pathlib import Path

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PyQt6.QtCore import Qt
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

from i18n.i18n import tr
from ui.command_palette import CommandPaletteDialog
from ui.main_window import MainWindow
from ui.statusbar import StatusBar

# "città è" = 7 caratteri, 9 byte UTF-8; "😀ab" = 3 code point, 6 byte UTF-8
# (e 4 unità UTF-16: l'emoji è fuori dal BMP).
MULTIBYTE_TEXT = "città è\n😀ab\n"


def _wait_for(predicate, timeout_ms: int = 3000) -> bool:
    elapsed = 0
    while elapsed < timeout_ms:
        if predicate():
            return True
        QTest.qWait(20)
        elapsed += 20
    return predicate()


class _MainWindowCase(unittest.TestCase):
    """MainWindow reale, mostrata offscreen.

    La finestra va mostrata: QScintilla emette ``cursorPositionChanged``
    (e quindi ``cursor_changed`` → statusbar) solo da SCN_UPDATEUI, che su un
    widget mai mostrato non arriva.
    """

    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="oxi-ui-oracle-"))
        self.mw = MainWindow()
        self.mw.show()
        QTest.qWait(20)

    def tearDown(self):
        tm = self.mw._tab_manager
        for editor in tm.all_editors():
            editor.setModified(False)
        self.mw.hide()
        self.mw.deleteLater()
        QTest.qWait(20)
        shutil.rmtree(self.tmp, ignore_errors=True)

    # helper -----------------------------------------------------------------

    def make_file(self, name: str, text: str = "x\n") -> Path:
        path = self.tmp / name
        path.write_text(text, encoding="utf-8")
        return path

    def open_and_wait(self, *paths: Path) -> None:
        self.mw.open_files(list(paths))
        tm = self.mw._tab_manager
        ok = _wait_for(lambda: all(
            ed.text() for ed in tm.all_editors()
            if ed.file_path is not None and ed.file_path in paths
        ))
        self.assertTrue(ok, "caricamento asincrono non completato")
        QTest.qWait(50)

    @property
    def tabs(self):
        return self.mw._tab_manager.active_tab_manager()

    def tab_titles(self) -> list[str]:
        tm = self.tabs
        return [tm.tabText(i) for i in range(tm.count())]

    def mru_titles(self) -> list[str]:
        tm = self.tabs
        return [tm.tabText(tm.indexOf(w)) for w in tm.mru_widgets()]


# ── 1. Palette comandi ──────────────────────────────────────────────────────


class CommandPaletteOracleTests(_MainWindowCase):
    def setUp(self):
        super().setUp()
        self.palette = CommandPaletteDialog(self.mw)
        self.proxy = self.palette._proxy

    def tearDown(self):
        self.palette.deleteLater()
        super().tearDown()

    def rows(self) -> list[str]:
        return [self.proxy.index(i, 0).data() for i in range(self.proxy.rowCount())]

    def row_actions(self) -> list:
        return [self.proxy.index(i, 0).data(Qt.ItemDataRole.UserRole)
                for i in range(self.proxy.rowCount())]

    @staticmethod
    def expected_label(action) -> str:
        text = action.text().replace("&", "").strip()
        sc = action.shortcut().toString()
        return f"{text}    [{sc}]" if sc else text

    def test_entries_follow_action_registration_order(self):
        actions = self.mw._actions
        expected = [
            (key, self.expected_label(a)) for key, a in actions.items()
            if a.text().replace("&", "").strip()
        ]
        key_of = {id(a): k for k, a in actions.items()}

        got = [(key_of[id(a)], label)
               for a, label in zip(self.row_actions(), self.rows())]

        self.assertEqual(got, expected)
        # Le prime voci sono il menu File, nell'ordine di _act().
        self.assertEqual([k for k, _ in got[:5]],
                         ["new", "open", "open_selected", "save", "save_as"])

    def test_label_format_text_four_spaces_bracketed_shortcut(self):
        by_action = dict(zip(map(id, self.row_actions()), self.rows()))
        new = self.mw._actions["new"]
        save_as = self.mw._actions["save_as"]

        self.assertEqual(new.shortcut().toString(), "Ctrl+N")
        self.assertEqual(by_action[id(new)],
                         f"{new.text().replace('&', '').strip()}    [Ctrl+N]")
        # Senza scorciatoia: solo il testo, nessuna parentesi.
        self.assertEqual(save_as.shortcut().toString(), "")
        self.assertEqual(by_action[id(save_as)],
                         save_as.text().replace("&", "").strip())
        self.assertTrue(all("&" not in label.split("    [")[0] for label in self.rows()))

    def test_first_row_selected_on_open(self):
        self.assertGreater(self.proxy.rowCount(), 0)
        self.assertEqual(self.palette._list.currentIndex().row(), 0)

    def test_filter_matches_shortcut_text_case_insensitive(self):
        # QUIRK da preservare o registrare come divergenza: il filtro è una
        # sottostringa fissa, case-insensitive, sull'etichetta intera, quindi
        # cerca anche nella scorciatoia "[Ctrl+O]".
        self.palette._search.setText("ctrl+o")

        expected = [self.expected_label(a) for a in self.mw._actions.values()
                    if a.text().replace("&", "").strip()
                    and "ctrl+o" in self.expected_label(a).lower()]
        self.assertEqual(self.rows(), expected)
        open_action = self.mw._actions["open"]
        self.assertIn(open_action, self.row_actions())
        self.assertNotIn("ctrl+o", open_action.text().lower())
        self.assertEqual(self.palette._list.currentIndex().row(), 0)

    def test_filter_is_substring_not_fuzzy(self):
        # Nonostante la docstring dica "fuzzy", il filtro non salta caratteri.
        open_text = self.mw._actions["open"].text().replace("&", "").strip()
        self.palette._search.setText(open_text.upper())
        self.assertIn(self.mw._actions["open"], self.row_actions())

        self.palette._search.setText("ctrlo")
        self.assertNotIn(self.mw._actions["open"], self.row_actions())

    def test_filter_without_matches_leaves_no_valid_selection(self):
        self.palette._search.setText("zzzz-nessun-comando-zzzz")
        self.assertEqual(self.proxy.rowCount(), 0)
        self.assertFalse(self.palette._list.currentIndex().isValid())

    def test_clearing_filter_restores_all_and_reselects_first(self):
        total = self.proxy.rowCount()
        self.palette._search.setText("ctrl+o")
        QTest.keyClick(self.palette, Qt.Key.Key_Down)
        self.palette._search.setText("")
        self.assertEqual(self.proxy.rowCount(), total)
        self.assertEqual(self.palette._list.currentIndex().row(), 0)

    def test_arrow_keys_move_without_wrap(self):
        lst = self.palette._list
        QTest.keyClick(self.palette, Qt.Key.Key_Up)
        self.assertEqual(lst.currentIndex().row(), 0)  # niente wrap in alto
        QTest.keyClick(self.palette, Qt.Key.Key_Down)
        QTest.keyClick(self.palette, Qt.Key.Key_Down)
        self.assertEqual(lst.currentIndex().row(), 2)
        QTest.keyClick(self.palette, Qt.Key.Key_Up)
        self.assertEqual(lst.currentIndex().row(), 1)

        last = self.proxy.rowCount() - 1
        lst.setCurrentIndex(self.proxy.index(last, 0))
        QTest.keyClick(self.palette, Qt.Key.Key_Down)
        self.assertEqual(lst.currentIndex().row(), last)  # niente wrap in basso

    def test_enter_executes_selected_action_and_closes(self):
        fired = []
        action = self.mw._actions["new"]
        action.triggered.connect(lambda *_: fired.append("new"))
        self.palette._search.setText(action.text().replace("&", "").strip()
                                     + "    [Ctrl+N]")
        self.assertIs(self.row_actions()[0], action)
        before = self.tabs.count()

        QTest.keyClick(self.palette, Qt.Key.Key_Return)

        self.assertEqual(fired, ["new"])
        self.assertEqual(self.palette.result(), CommandPaletteDialog.DialogCode.Accepted)
        self.assertEqual(self.tabs.count(), before + 1)

    def test_escape_rejects_without_executing(self):
        fired = []
        self.row_actions()[0].triggered.connect(lambda *_: fired.append(1))
        QTest.keyClick(self.palette, Qt.Key.Key_Escape)
        self.assertEqual(fired, [])
        self.assertEqual(self.palette.result(), CommandPaletteDialog.DialogCode.Rejected)

    def test_enter_with_no_match_does_nothing(self):
        self.palette._search.setText("zzzz-nessun-comando-zzzz")
        QTest.keyClick(self.palette, Qt.Key.Key_Return)
        self.assertNotEqual(self.palette.result(), CommandPaletteDialog.DialogCode.Accepted)


# ── 2. Statusbar: cursore e selezione con caratteri multibyte ───────────────


class StatusBarFormatTests(unittest.TestCase):
    """Formato puro di ``StatusBar.set_cursor``/``set_selection``."""

    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])

    def setUp(self):
        self.sb = StatusBar()

    def tearDown(self):
        self.sb.deleteLater()

    def sel(self, chars, lines, byte_count=0) -> str:
        self.sb.set_selection(chars, lines, byte_count)
        return self.sb._lbl_sel.text()

    def test_cursor_label(self):
        self.sb.set_cursor(12, 34)
        self.assertEqual(self.sb._lbl_cursor.text(),
                         f"{tr('label.line')} 12, {tr('label.column')} 34")

    def test_selection_ascii_omits_bytes_when_equal(self):
        self.assertEqual(
            self.sel(5, 1, 5),
            f"({tr('label.selection')}: 5 {tr('label.chars')}, 1 {tr('label.lines_total')})")

    def test_selection_multibyte_shows_chars_and_bytes(self):
        self.assertEqual(
            self.sel(3, 1, 6),
            f"({tr('label.selection')}: 3 {tr('label.chars')} / 6 byte, "
            f"1 {tr('label.lines_total')})")

    def test_selection_without_byte_count_shows_only_chars(self):
        self.assertEqual(
            self.sel(4, 2),
            f"({tr('label.selection')}: 4 {tr('label.chars')}, 2 {tr('label.lines_total')})")

    def test_huge_selection_reports_only_bytes(self):
        # chars = -1: selezione > 1 MB, i caratteri non sono contati.
        self.assertEqual(
            self.sel(-1, 7, 2_000_000),
            f"({tr('label.selection')}: 2000000 byte, 7 {tr('label.lines_total')})")

    def test_empty_selection_clears_label(self):
        self.sel(3, 1, 6)
        self.assertEqual(self.sel(0, 0, 0), "")


class StatusBarMultibyteOracleTests(_MainWindowCase):
    """Collegamento editor → statusbar sulla MainWindow reale.

    Unità (misurate sulla 2.3.0):
    - colonna del cursore = indice QScintilla + 1, contato in **caratteri**
      (code point Unicode), non in byte UTF-8 né in unità UTF-16;
    - selezione: ``chars`` = ``len(selectedText())`` (code point Python),
      ``byte`` = lunghezza in byte UTF-8 (SCI_GETSELECTIONSTART/END),
      ``righe`` = numero di "\\n" nella selezione + 1.
    """

    def setUp(self):
        super().setUp()
        self.path = self.make_file("multi.txt", MULTIBYTE_TEXT)
        self.open_and_wait(self.path)
        self.editor = self.mw._tab_manager.current_editor()
        self.assertEqual(self.editor.text(), MULTIBYTE_TEXT)

    def cursor_label(self) -> str:
        return self.mw._statusbar._lbl_cursor.text()

    def sel_label(self) -> str:
        return self.mw._statusbar._lbl_sel.text()

    def move(self, line: int, index: int) -> None:
        self.editor.setCursorPosition(line, index)
        QTest.qWait(30)

    def select(self, l1, i1, l2, i2) -> None:
        self.editor.setSelection(l1, i1, l2, i2)
        # _emit_selection_info è differito da un QTimer.
        QTest.qWait(300)

    def expected_cursor(self, line: int, col: int) -> str:
        return f"{tr('label.line')} {line}, {tr('label.column')} {col}"

    def test_column_counts_characters_after_accented_letters(self):
        # Fine di "città è": 7 caratteri, 9 byte → colonna 8 (non 10).
        self.move(0, 7)
        self.assertEqual(self.editor.SendScintilla(self.editor.SCI_GETCURRENTPOS), 9)
        self.assertEqual(self.editor.get_cursor_position_1based(), (1, 8))
        self.assertEqual(self.cursor_label(), self.expected_cursor(1, 8))

    def test_column_counts_astral_emoji_as_one_character(self):
        # Dopo "😀" (4 byte UTF-8, 2 unità UTF-16) la colonna è 2.
        line_start = len("città è\n".encode("utf-8"))
        self.move(1, 1)
        self.assertEqual(self.editor.SendScintilla(self.editor.SCI_GETCURRENTPOS),
                         line_start + 4)
        self.assertEqual(self.cursor_label(), self.expected_cursor(2, 2))
        self.move(1, 3)
        self.assertEqual(self.editor.SendScintilla(self.editor.SCI_GETCURRENTPOS),
                         line_start + 6)
        self.assertEqual(self.cursor_label(), self.expected_cursor(2, 4))

    def test_selection_reports_characters_and_utf8_bytes(self):
        self.select(1, 0, 1, 3)
        self.assertEqual(self.editor.selectedText(), "😀ab")
        self.assertEqual(
            self.sel_label(),
            f"({tr('label.selection')}: 3 {tr('label.chars')} / 6 byte, "
            f"1 {tr('label.lines_total')})")

    def test_selection_across_lines_counts_newlines_plus_one(self):
        self.select(0, 0, 1, 1)
        self.assertEqual(self.editor.selectedText(), "città è\n😀")
        self.assertEqual(
            self.sel_label(),
            f"({tr('label.selection')}: 9 {tr('label.chars')} / 14 byte, "
            f"2 {tr('label.lines_total')})")

    def test_selection_ending_at_line_start_counts_next_line(self):
        # QUIRK: "città è\n" (cursore a inizio riga 2) conta 2 righe.
        self.select(0, 0, 1, 0)
        self.assertEqual(
            self.sel_label(),
            f"({tr('label.selection')}: 8 {tr('label.chars')} / 10 byte, "
            f"2 {tr('label.lines_total')})")

    def test_ascii_selection_hides_byte_count(self):
        self.select(1, 1, 1, 3)
        self.assertEqual(
            self.sel_label(),
            f"({tr('label.selection')}: 2 {tr('label.chars')}, 1 {tr('label.lines_total')})")

    def test_clearing_selection_clears_label(self):
        self.select(1, 0, 1, 3)
        self.select(0, 0, 0, 0)
        self.assertEqual(self.sel_label(), "")


# ── 3. Titolo "modificato" ──────────────────────────────────────────────────


class ModifiedTitleOracleTests(_MainWindowCase):
    def test_tab_title_gets_star_prefix_when_modified(self):
        path = self.make_file("doc.txt")
        self.open_and_wait(path)
        editor = self.mw._tab_manager.current_editor()
        app = MainWindow.APP_NAME

        self.assertEqual(self.tab_titles(), ["doc.txt"])
        self.assertEqual(self.mw.windowTitle(), f"{path} — {app}")

        editor.insert("z")
        QTest.qWait(30)
        # Tab: prefisso "* " sul nome del file.
        self.assertEqual(self.tab_titles(), ["* doc.txt"])
        # QUIRK: la finestra usa il percorso completo e un *suffisso* " *",
        # non il prefisso "* " del tab.
        self.assertEqual(self.mw.windowTitle(), f"{path} * — {app}")

        editor.setModified(False)
        QTest.qWait(30)
        self.assertEqual(self.tab_titles(), ["doc.txt"])
        self.assertEqual(self.mw.windowTitle(), f"{path} — {app}")

    def test_untitled_tab_uses_translated_label(self):
        self.mw._actions["new"].trigger()
        QTest.qWait(30)
        editor = self.mw._tab_manager.current_editor()
        untitled = tr("label.untitled")
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), untitled)

        editor.insert("z")
        QTest.qWait(30)
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), f"* {untitled}")
        self.assertEqual(self.mw.windowTitle(), f"{untitled} * — {MainWindow.APP_NAME}")


# ── 4. MRU e "file già aperto → attiva quel tab" ────────────────────────────


class TabMruOracleTests(_MainWindowCase):
    def setUp(self):
        super().setUp()
        self.a = self.make_file("a.txt", "a\n")
        self.b = self.make_file("b.txt", "b\n")
        self.c = self.make_file("c.txt", "c\n")
        self.open_and_wait(self.a, self.b, self.c)

    def activate(self, title: str) -> None:
        self.tabs.setCurrentIndex(self.tab_titles().index(title))
        QTest.qWait(20)

    def test_open_order_and_current_tab(self):
        self.assertEqual(self.tab_titles(), ["a.txt", "b.txt", "c.txt"])
        self.assertEqual(self.tabs.currentIndex(), 2)
        self.assertEqual(self.mru_titles(), ["c.txt", "b.txt", "a.txt"])

    def test_activation_moves_tab_to_mru_head(self):
        self.activate("a.txt")
        self.assertEqual(self.mru_titles(), ["a.txt", "c.txt", "b.txt"])
        self.activate("b.txt")
        self.assertEqual(self.mru_titles(), ["b.txt", "a.txt", "c.txt"])
        # L'ordine visivo dei tab non cambia.
        self.assertEqual(self.tab_titles(), ["a.txt", "b.txt", "c.txt"])

    def test_never_activated_tabs_are_appended_in_tab_order(self):
        # Simula tab creati senza diventare correnti (come i tab di sessione
        # differiti): con i segnali bloccati currentChanged non arriva.
        tm = self.tabs
        tm.blockSignals(True)
        try:
            tm.new_tab(path=self.make_file("y.txt"))
            tm.new_tab(path=self.make_file("x.txt"))
            tm.setCurrentIndex(0)
        finally:
            tm.blockSignals(False)
        self.assertEqual(self.mru_titles(),
                         ["c.txt", "b.txt", "a.txt", "y.txt", "x.txt"])

    def test_closing_tab_removes_it_from_mru(self):
        self.activate("a.txt")
        self.tabs._on_close_requested(self.tab_titles().index("a.txt"))
        QTest.qWait(20)
        self.assertEqual(self.tab_titles(), ["b.txt", "c.txt"])
        self.assertNotIn("a.txt", self.mru_titles())
        # QUIRK: dopo la chiusura Qt sceglie il tab per posizione
        # (SelectRightTab di default), non il precedente in MRU; il tab
        # attivato va poi in testa alla MRU.
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), "b.txt")
        self.assertEqual(self.mru_titles(), ["b.txt", "c.txt"])

    def test_reopening_open_file_activates_existing_tab(self):
        self.activate("c.txt")
        self.mw.open_files([self.a])
        QTest.qWait(50)
        self.assertEqual(self.tab_titles(), ["a.txt", "b.txt", "c.txt"])
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), "a.txt")
        self.assertEqual(self.mru_titles(), ["a.txt", "c.txt", "b.txt"])

    def test_reopening_matches_resolved_path(self):
        sub = self.tmp / "sub"
        sub.mkdir()
        alias = sub / ".." / "b.txt"
        link = self.tmp / "link-to-a.txt"
        link.symlink_to(self.a)

        self.mw.open_files([alias])
        QTest.qWait(50)
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), "b.txt")

        self.mw.open_files([link])
        QTest.qWait(50)
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), "a.txt")
        self.assertEqual(self.tabs.count(), 3)

    def test_reopening_modified_file_keeps_unsaved_text(self):
        editor = self.mw._tab_manager.current_editor()
        self.assertEqual(editor.file_path, self.c)
        editor.insert("EDIT ")
        self.activate("a.txt")

        self.mw.open_files([self.c])
        QTest.qWait(50)

        self.assertIs(self.mw._tab_manager.current_editor(), editor)
        self.assertEqual(editor.text(), "EDIT c\n")
        self.assertEqual(self.tabs.tabText(self.tabs.currentIndex()), "* c.txt")

    def test_duplicate_paths_in_one_call_open_once(self):
        d = self.make_file("d.txt", "d\n")
        self.mw.open_files([d, d])
        _wait_for(lambda: self.tabs.count() >= 4)
        QTest.qWait(50)
        self.assertEqual(self.tab_titles(), ["a.txt", "b.txt", "c.txt", "d.txt"])

    def test_missing_path_is_skipped_silently(self):
        self.mw.open_files([self.tmp / "nope.txt"])
        QTest.qWait(30)
        self.assertEqual(self.tab_titles(), ["a.txt", "b.txt", "c.txt"])


if __name__ == "__main__":
    unittest.main()
