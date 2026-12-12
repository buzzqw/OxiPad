#!/usr/bin/env python3
"""«Converti in tabella» di NotePadPQ applicata a casi fissi, per i test.

Uso: QT_QPA_PLATFORM=offscreen python3 tools/npq_table_oracle.py <NotePadPQ>
"""
import json
import os
import sys
import tempfile
from pathlib import Path

repo = Path(sys.argv[1]).resolve()
os.environ["HOME"] = tempfile.mkdtemp(prefix="npq-oracle-")
sys.path.insert(0, str(repo))

from editor import editor_widget as ew  # noqa: E402

CASES = [
    "nome\tetà\nAda\t36\nAlan\t41",
    "a,b,c\n1,2,3\n4,5,6",
    "a;b\n1;2",
    "| x | y |\n|---|---|\n| 1 | 2 |",
    "uno  due  tre\nalfa  beta  gamma",
    "k\t\tv\nlungo nome\t5",
    "a|b\n1|2\nnota senza separatore",
    "100%,a_b,#1\n{x},$y,~z^",
    "solo testo\nsenza tabella",
    "una riga, sola",
    "h1\th2\n\n1\t2\n3",
]

out = []
for text in CASES:
    rows = ew._parse_tabular_text(text)
    case = {"text": text, "results": {}}
    if rows is not None:
        for header in (True, False):
            headers, data = ew._split_rows_for_table(rows, header)
            key = "header" if header else "data"
            case["results"][f"md_{key}"] = ew._build_md_table(headers, data)
            case["results"][f"tex_{key}"] = ew._build_tabularx_table(headers, data)
    out.append(case)
Path("fixtures/ui/npq_tables.json").write_text(
    json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
)
print(len(out), "casi,", sum(bool(c["results"]) for c in out), "tabulari")
