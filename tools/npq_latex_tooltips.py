#!/usr/bin/env python3
"""Estrae LATEX_CMD_DOCS da reference in una fixture JSON per OxiPad.

Uso:
    python3 tools/npq_latex_tooltips.py /percorso/reference/editor/latex_tooltips.py

La fixture (fixtures/ui/npq_latex_tooltips.json) è la verità per i tooltip
al passaggio del mouse: firma, descrizione, pacchetto ed esempio di ogni
comando, senza dipendere dal sorgente Python a runtime.
"""

from __future__ import annotations

import importlib.util
import json
import re
import sys
from pathlib import Path

DEFAULT = Path.home() / "Progetti/reference/editor/latex_tooltips.py"
OUT = Path(__file__).resolve().parent.parent / "fixtures/ui/npq_latex_tooltips.json"


def load(path: Path):
    spec = importlib.util.spec_from_file_location("npq_latex_tooltips", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def strip_html(text: str) -> str:
    return re.sub(r"<[^>]+>", "", text)


def main() -> int:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT
    if not source.is_file():
        print(f"sorgente non trovato: {source}", file=sys.stderr)
        return 1
    docs = load(source).LATEX_CMD_DOCS
    fixture = {}
    for command, (signature, description, package, example) in docs.items():
        fixture[command] = {
            "signature": signature,
            "description": strip_html(description).strip(),
            "package": package,
            "example": example,
        }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        json.dumps(fixture, ensure_ascii=False, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    print(f"{len(fixture)} comandi -> {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
