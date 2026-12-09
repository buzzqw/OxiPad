#!/usr/bin/env python3
"""P2 harness: key-to-restyle latency on a 1 MB LaTeX document.

This is a proxy for key-to-pixel: it times the Qt key event and the synchronous
Scintilla restyle it triggers.  Run with:

    QT_QPA_PLATFORM=offscreen python tools/bench/bench_typing.py
"""

from __future__ import annotations

import statistics
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from PyQt6.QtCore import Qt  # noqa: E402
from PyQt6.QtTest import QTest  # noqa: E402
from PyQt6.QtWidgets import QApplication  # noqa: E402

from editor.editor_widget import EditorWidget  # noqa: E402
from editor.lexers import set_lexer_by_extension  # noqa: E402

TARGET_BYTES = 1024 * 1024
KEYS = 500


def corpus() -> str:
    unit = (
        "\\section{Sezione}\n"
        "Testo con $x^2$ e \\textbf{grassetto}.\n"
        "\\begin{equation}\n  a = b + c\n\\end{equation}\n"
    )
    return (unit * (TARGET_BYTES // len(unit) + 2))[:TARGET_BYTES]


def main() -> int:
    app = QApplication.instance() or QApplication([])
    editor = EditorWidget()
    editor.resize(1200, 800)
    editor.setText(corpus())
    set_lexer_by_extension(editor, ".tex")
    editor.show()
    app.processEvents()

    # Put the caret at the end, then type into a plain region.
    editor.setCursorPosition(editor.lines() - 1, 0)
    app.processEvents()

    samples = []
    for _ in range(KEYS):
        start = time.perf_counter_ns()
        QTest.keyClick(editor, Qt.Key.Key_A)
        app.processEvents()
        samples.append((time.perf_counter_ns() - start) / 1e6)

    samples.sort()
    p50 = statistics.median(samples)
    p99 = samples[int(len(samples) * 0.99) - 1]
    print(f"file: {len(corpus()) / 1024:.0f} KB, keys: {KEYS}")
    print(f"p50 {p50:.2f} ms  p99 {p99:.2f} ms  max {max(samples):.2f} ms")
    editor.deleteLater()
    app.processEvents()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
