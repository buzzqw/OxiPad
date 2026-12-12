#!/usr/bin/env python3
"""Codice LaTeX prodotto dai dialoghi veri di NotePadPQ, per i test di OxiPad.

Uso: QT_QPA_PLATFORM=offscreen python3 tools/npq_dialog_oracle.py <NotePadPQ>
"""
import json
import os
import sys
import tempfile
from pathlib import Path

repo = Path(sys.argv[1]).resolve()
os.environ["HOME"] = tempfile.mkdtemp(prefix="npq-oracle-")
sys.path.insert(0, str(repo))

from PyQt6.QtWidgets import QApplication  # noqa: E402

app = QApplication([])
from ui.latex_insert_image_dialog import LatexInsertImageDialog  # noqa: E402
from ui.table_grid_picker import _LaTeXTableDialog  # noqa: E402


def table(**c):
    d = _LaTeXTableDialog(None)
    d._spin_cols.setValue(c.get("cols", 2))
    d._spin_rows.setValue(c.get("rows", 2))
    d._combo_env.setCurrentIndex(d._combo_env.findData(c.get("env", "tabular")))
    if c.get("booktabs"):
        d._chk_booktabs.setChecked(True)
    for i, (align, border) in enumerate(c.get("columns", [])):
        d._col_align[i], d._col_lborder[i] = align, border
    for i, hline in enumerate(c.get("hlines", [])):
        d._row_hline[i] = hline
    for i, merge in c.get("merges", {}).items():
        d._row_merge[int(i)] = tuple(merge)
    if "right" in c:
        d._right_border = c["right"]
    d._chk_bottom_hline.setChecked(c.get("bottom", True))
    d._chk_booktabs_pad.setChecked(c.get("pad", False))
    d._edit_caption.setText(c.get("caption", ""))
    d._edit_label.setText(c.get("label", "tab:"))
    return {"config": c, "code": d._generate_code()}


def image(**c):
    d = LatexInsertImageDialog()
    d._file_edit.setText(c.get("file", "img/a.png"))
    d._use_width.setChecked(c.get("use_width", True))
    d._width_val.setText(c.get("width", "0.8"))
    d._width_unit.setCurrentText(c.get("width_unit", "\\linewidth"))
    d._use_height.setChecked(c.get("use_height", False))
    d._height_val.setText(c.get("height", ""))
    d._height_unit.setCurrentText(c.get("height_unit", "\\textheight"))
    d._center_chk.setChecked(c.get("center", True))
    d._figure_gb.setChecked(c.get("figure", False))
    d._cap_pos.setCurrentIndex(1 if c.get("above") else 0)
    d._caption_short.setText(c.get("short", ""))
    d._caption_long.setPlainText(c.get("long", ""))
    d._label_edit.setText(c.get("label", ""))
    d._fig_pos_edit.setText(c.get("position", "htbp"))
    d._two_col_chk.setChecked(c.get("two", False))
    return {"config": c, "code": d.get_latex_code()}


out = {
    "tables": [
        table(),
        table(cols=3, rows=3, caption="Dati", label="tab:dati", pad=True),
        table(env="tabularx", columns=[["l", "|"], ["X", ""]], right="||", bottom=False),
        table(cols=3, rows=3, booktabs=True),
        table(cols=3, rows=2, merges={"0": [1, 2, "c"]}),
        table(cols=3, rows=3, merges={"1": [2, 3, "r"]}),
        table(env="longtable", caption="L", label="tab:l"),
        table(env="xltabular", booktabs=True, columns=[["X", ""], ["p", ""]]),
        table(env="tabulary", columns=[["L", "|"], ["C", "|"]]),
    ],
    "images": [
        image(),
        image(center=False, use_width=False),
        image(use_height=True, height="3", height_unit="cm", width="5", width_unit="cm"),
        image(figure=True, short="Breve", label="fig:a"),
        image(figure=True, above=True, two=True, short="B", long="Lunga", position=""),
        image(figure=True, center=False, long="solo lunga"),
    ],
}
Path("fixtures/ui/npq_latex_dialogs.json").write_text(
    json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
)
print(len(out["tables"]), "tabelle,", len(out["images"]), "immagini")
