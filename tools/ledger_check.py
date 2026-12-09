#!/usr/bin/env python3
"""Valida docs/ledger.toml. Vedi docs/ledger.md §4.

Uso:
    python tools/ledger_check.py
    python tools/ledger_check.py --strict   # una voce 'done' senza test e' errore

Non richiede dipendenze: usa tomllib (Python 3.11+).
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEDGER = ROOT / "docs" / "ledger.toml"
REQUISITI = ROOT / "docs" / "requisiti.md"
DIVERGENZE = ROOT / "docs" / "divergenze.md"
DECISIONI = ROOT / "docs" / "decisioni.md"
CRATES = ROOT / "crates"

STATES = {"todo", "spec", "test", "port", "review", "done", "cut"}
AREAS = {"latex", "editor", "build", "ui", "plugin", "data", "platform"}
ID_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*\.[a-z0-9]+(?:-[a-z0-9]+)*$")
PLANNED_CRATES = {
    "pq-text", "pq-encoding", "pq-regex", "pq-latex", "pq-latex-lexer",
    "pq-bibtex", "pq-cwl", "pq-syntax", "pq-config", "pq-session",
    "pq-build", "pq-search", "pq-crypto", "pq-platform", "pq-tui",
    "pq-ui", "pq-ui-model", "pq-plugin-host", "pq-preview", "pq-pdf",
    "pq-terminal", "pq-lsp", "pq-git", "pq-spell", "pq-compare",
    "pq-format", "pq-tools", "pq-vim", "pq-i18n", "pq-data",
    "pq-http", "pq-remote", "pq-ai", "pq-dap", "pq-synctex",
    "pq-latex-tools", "pq-math", "pq-docs", "pq-secrets", "pq-workspace",
}


def req_ids() -> set[str]:
    if not REQUISITI.exists():
        return set()
    text = REQUISITI.read_text(encoding="utf-8")
    return set(re.findall(r"\|\s*\*\*([A-Z]\d+[a-z]?)\*\*\s*\|", text))


def divergence_ids() -> set[str]:
    if not DIVERGENZE.exists():
        return set()
    return set(re.findall(r"^\|\s*(DIV-\d+)\s*\|", DIVERGENZE.read_text(encoding="utf-8"), re.M))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args()

    if not LEDGER.exists():
        print(f"ERRORE: {LEDGER} non esiste")
        return 1

    data = tomllib.loads(LEDGER.read_text(encoding="utf-8"))
    features = data.get("feature", [])
    errors: list[str] = []
    warnings: list[str] = []
    seen: set[str] = set()

    valid_reqs = req_ids()
    valid_divs = divergence_ids()

    for f in features:
        fid = f.get("id", "<senza id>")
        if fid in seen:
            errors.append(f"{fid}: id duplicato")
        seen.add(fid)

        if not ID_RE.match(fid):
            errors.append(f"{fid}: id non valido (atteso area.nome in kebab-case)")

        area = f.get("area")
        if area not in AREAS:
            errors.append(f"{fid}: area '{area}' non ammessa")

        state = f.get("state")
        if state not in STATES:
            errors.append(f"{fid}: stato '{state}' non ammesso")

        for r in f.get("requirements", []):
            if r not in valid_reqs:
                errors.append(f"{fid}: requisito '{r}' non esiste in requisiti.md")

        tests = f.get("tests", [])
        if state in {"test", "port", "review", "done"}:
            if not tests:
                (errors if args.strict or state == "done" else warnings).append(
                    f"{fid}: stato '{state}' senza test"
                )
            for t in tests:
                if not (ROOT / t).exists():
                    errors.append(f"{fid}: test '{t}' non esiste su disco")

        crate = f.get("crate", "")
        if crate and not (CRATES / crate).exists() and crate not in PLANNED_CRATES:
            errors.append(f"{fid}: crate '{crate}' sconosciuto")

        for s in f.get("source", []):
            if not (ROOT / s).exists():
                errors.append(f"{fid}: sorgente '{s}' non esiste")

        for d in f.get("divergences", []):
            if d not in valid_divs:
                errors.append(f"{fid}: divergenza '{d}' non esiste in divergenze.md")

        if state == "cut" and "cut" not in DECISIONI.read_text(encoding="utf-8").lower():
            errors.append(f"{fid}: stato 'cut' senza sezione dei tagli in decisioni.md")

    for w in warnings:
        print(f"ATTENZIONE: {w}")
    for e in errors:
        print(f"ERRORE: {e}")

    print(f"\n{len(features)} voci, {len(errors)} errori, {len(warnings)} avvisi")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
