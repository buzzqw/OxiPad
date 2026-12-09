import os
import re
import unittest
from pathlib import Path

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PyQt6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QDialogButtonBox,
    QFormLayout,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QSpinBox,
)

from ui.preferences import PreferencesDialog

_TOOLTIP_KEYS_RE = re.compile(r'tr\(\s*"(tooltip\.[\w.]+)"')


class PreferencesTooltipsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])

    def setUp(self):
        self.dialog = PreferencesDialog()

    def tearDown(self):
        self.dialog.deleteLater()
        self.app.processEvents()

    def _option_controls(self):
        return [
            *self.dialog.findChildren(QCheckBox),
            *self.dialog.findChildren(QComboBox),
            *self.dialog.findChildren(QSpinBox),
            self.dialog._autobackup_dir,
            self.dialog._cwl_dirs,
            self.dialog._preview_external_viewer,
            self.dialog._terminal_custom,
            self.dialog._fl_preset_list,
        ]

    def test_preference_controls_have_explanatory_tooltips(self):
        controls = list(self._option_controls())
        controls.extend(
            button for button in self.dialog.findChildren(QPushButton)
            if not isinstance(button.parent(), QDialogButtonBox)
        )

        missing = [control for control in controls if not control.toolTip().strip()]
        self.assertEqual(missing, [])

    def test_tooltips_are_translated_text_not_raw_keys(self):
        for control in self._option_controls():
            tip = control.toolTip().strip()
            self.assertFalse(
                tip.startswith(("tooltip.", "pref.", "dialog.")),
                f"Tooltip non tradotto su {control!r}: {tip!r}",
            )
            self.assertGreater(
                len(tip), 15,
                f"Tooltip troppo generico su {control!r}: {tip!r}",
            )

    def test_option_labels_repeat_the_control_tooltip(self):
        """Chi passa il mouse sul testo dell'opzione deve vedere la spiegazione."""

        def first_tooltip(item):
            widget = item.widget()
            if widget is not None:
                return widget.toolTip().strip()
            layout = item.layout()
            if layout is None:
                return ""
            for index in range(layout.count()):
                tip = first_tooltip(layout.itemAt(index))
                if tip:
                    return tip
            return ""

        for form in self.dialog.findChildren(QFormLayout):
            for row in range(form.rowCount()):
                label_item = form.itemAt(row, QFormLayout.ItemRole.LabelRole)
                field_item = form.itemAt(row, QFormLayout.ItemRole.FieldRole)
                if label_item is None or field_item is None:
                    continue
                label = label_item.widget()
                if not isinstance(label, QLabel) or not label.text().strip():
                    continue
                expected = first_tooltip(field_item)
                if not expected:
                    continue
                self.assertEqual(
                    label.toolTip().strip(), expected,
                    f"Etichetta senza tooltip coerente: {label.text()!r}",
                )

        for hbox in self.dialog.findChildren(QHBoxLayout):
            widgets = [hbox.itemAt(i).widget() for i in range(hbox.count())]
            for index, widget in enumerate(widgets):
                if not isinstance(widget, QLabel) or not widget.text().strip():
                    continue
                expected = next(
                    (w.toolTip().strip() for w in widgets[index + 1:]
                     if w is not None and not isinstance(w, QLabel)
                     and w.toolTip().strip()),
                    "",
                )
                if not expected:
                    continue
                self.assertEqual(
                    widget.toolTip().strip(), expected,
                    f"Etichetta senza tooltip coerente: {widget.text()!r}",
                )

    def test_every_tooltip_key_used_by_preferences_has_english_text(self):
        """Nessuna chiave deve degradare alla stringa grezza in inglese."""
        import json

        source = Path("ui/preferences.py").read_text(encoding="utf-8")
        keys = set(_TOOLTIP_KEYS_RE.findall(source))
        self.assertGreater(len(keys), 40)

        en = json.loads(Path("i18n/en.json").read_text(encoding="utf-8"))
        missing = []
        for key in sorted(keys):
            node = en
            for part in key.split("."):
                node = node.get(part) if isinstance(node, dict) else None
                if node is None:
                    break
            if not isinstance(node, str) or not node.strip():
                missing.append(key)
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()
