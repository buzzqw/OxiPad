"""The `PQ_DISABLE_NATIVE` switch really removes the extensions."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_disable_native_blocks_extension_imports():
    code = (
        "import core.text_search as t, core.safe_regex as s\n"
        "from core import latex_structure, latex_checks\n"
        "assert t._native is None, t._native\n"
        "assert s._native is None, s._native\n"
        "print('fallback attivo')\n"
    )
    env = {**os.environ, "PQ_DISABLE_NATIVE": "1", "QT_QPA_PLATFORM": "offscreen"}
    result = subprocess.run(
        [sys.executable, "-c", code], cwd=ROOT, env=env,
        capture_output=True, text=True, timeout=60)
    assert result.returncode == 0, result.stdout + result.stderr
    assert "fallback attivo" in result.stdout
