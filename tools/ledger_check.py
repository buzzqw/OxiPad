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
REQUISITI = ROOT / "docs" / "storico" / "requisiti.md"
DIVERGENZE = ROOT / "docs" / "divergences.md"
DECISIONI = ROOT / "docs" / "storico" / "decisioni.md"
CRATES = ROOT / "crates"

STATES = {"todo", "spec", "test", "port", "review", "done", "cut"}
AREAS = {"latex", "editor", "build", "ui", "plugin", "data", "platform"}
ID_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*\.[a-z0-9]+(?:-[a-z0-9]+)*$")
PLANNED_CRATES = {
    "oxi-text", "oxi-encoding", "oxi-regex", "oxi-latex", "oxi-latex-lexer",
    "oxi-bibtex", "oxi-cwl", "oxi-syntax", "oxi-config", "oxi-session",
    "oxi-build", "oxi-search", "oxi-crypto", "oxi-platform", "oxi-tui",
    "oxi-ui", "oxi-ui-model", "oxi-plugin-host", "oxi-preview", "oxi-pdf",
    "oxi-terminal", "oxi-lsp", "oxi-git", "oxi-spell", "oxi-compare",
    "oxi-format", "oxi-tools", "oxi-vim", "oxi-i18n", "oxi-data",
    "oxi-http", "oxi-remote", "oxi-ai", "oxi-dap", "oxi-synctex",
    "oxi-latex-tools", "oxi-math", "oxi-docs", "oxi-secrets", "oxi-workspace",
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
    historical = ("core/", "editor/", "ui/", "plugins/", "tests/", "native/", "config/", "test_security_hardening.py", "test_core_reliability.py", "main.py")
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
                    if t.startswith(historical):
                        warnings.append(f"{fid}: test storico '{t}'")
                    else:
                        errors.append(f"{fid}: test '{t}' non esiste su disco")

        crate = f.get("crate", "")
        if crate and not (CRATES / crate).exists() and crate not in PLANNED_CRATES:
            errors.append(f"{fid}: crate '{crate}' sconosciuto")

        for s in f.get("source", []):
            if not (ROOT / s).exists():
                if s.startswith(historical):
                    warnings.append(f"{fid}: sorgente storico '{s}'")
                else:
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
