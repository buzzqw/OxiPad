#!/usr/bin/env python3
"""Testi italiani dell'interfaccia senza traduzione inglese e tabelle incomplete (ADR 0019).

Legge le stringhe letterali di `oxi-desktop` e `oxi-arcade` (test esclusi) e
segnala quelle che sembrano testo per l'utente ma non hanno una voce in
`assets/i18n/ui.en.yaml` né un valore italiano con chiave tradotta in
`assets/i18n/en.yaml`. Inoltre verifica che ogni tabella `ui.<lang>.yaml`
(esclusa `ui.it.yaml`, che è il dizionario inglese→italiano) abbia
esattamente le stesse chiavi non vuote di `ui.en.yaml`: le tabelle delle
lingue devono essere sempre complete. Uscita 1 con `--strict` se trova
problemi.

    python3 tools/i18n_check.py [--strict]
"""
import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
SKIP_FILES = ("menu_audit.rs", "visual_tests.rs", "data.rs", "css_colors.rs")
# Parole che rendono una stringa «testo italiano per l'utente».
ITALIAN = re.compile(
    r"\b(di|il|la|le|lo|per|non|un|una|del|della|con|nel|alla|dei|gli|è|riga|righe|"
    r"nuovo|nuova|salva|apri|mostra|usa|chiudi|nessun|nessuna|impossibile|errore|"
    r"annulla|cerca|sostituisci|scegli|inserisci|seleziona)\b",
    re.IGNORECASE,
)
LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
# Falsi positivi documentati: titoli tooltip già in francese/spagnolo
# nella tabella multilingua, classe di caratteri, scorciatoia "Del".
ALLOWLIST = {
    "Nouveau depuis un modèle",
    "Posición de la vista previa",
    "il.,:;'|!ìí",
}


def unescape(text: str) -> str:
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), text)


def covered() -> set:
    italian = yaml.safe_load((ROOT / "assets/i18n/it.yaml").read_text())["strings"]
    english = yaml.safe_load((ROOT / "assets/i18n/en.yaml").read_text())["strings"]
    ui = yaml.safe_load((ROOT / "assets/i18n/ui.en.yaml").read_text())["strings"]
    return set(ui) | {value for key, value in italian.items() if key in english}


def incomplete_tables() -> list[str]:
    """Tabelle delle lingue non complete rispetto a ui.en.yaml."""
    base = ROOT / "assets/i18n"
    en = yaml.safe_load((base / "ui.en.yaml").read_text())["strings"]
    problems = []
    for path in sorted(base.glob("ui.*.yaml")):
        if path.name in ("ui.en.yaml", "ui.it.yaml"):
            continue
        strings = yaml.safe_load(path.read_text())["strings"]
        missing = sorted(set(en) - set(strings))
        extra = sorted(set(strings) - set(en))
        empty = sorted(key for key, value in strings.items() if not str(value).strip())
        if missing:
            problems.append(f"{path.name}: mancano {len(missing)} chiavi, es. {missing[:3]}")
        if extra:
            problems.append(f"{path.name}: {len(extra)} chiavi orfane, es. {extra[:3]}")
        if empty:
            problems.append(f"{path.name}: {len(empty)} valori vuoti, es. {empty[:3]}")
        if not strings:
            problems.append(f"{path.name}: tabella vuota")
    return problems


def main() -> int:
    table_problems = incomplete_tables()
    for problem in table_problems:
        print(f"{problem}", file=sys.stderr)
    known = covered()
    missing = {}
    sources = [
        path
        for crate in (
            "oxi-desktop",
            "oxi-arcade",
            "oxi-completion",
            "oxi-git",
            "oxi-latex",
        )
        for path in sorted((ROOT / "crates" / crate / "src").rglob("*.rs"))
    ]
    for path in sources:
        if path.name in SKIP_FILES:
            continue
        source = path.read_text()
        cut = re.search(r"\n#\[cfg\(test\)\]\nmod tests", source)
        if cut:
            source = source[: cut.start()]
        for number, line in enumerate(source.split("\n"), 1):
            stripped = line.strip()
            if stripped.startswith(("//", "#[", "assert")):
                continue
            # Frammenti di confronto e messaggi di panic non sono testo UI.
            if "starts_with(" in line or "unreachable!" in line:
                continue
            for match in LITERAL.finditer(line):
                raw = match.group(1)
                text = unescape(raw)
                if text in known or text in ALLOWLIST or not ITALIAN.search(text):
                    continue
                if len(text) <= 3:
                    continue
                # Identificatori in maiuscolo (UTF-16-LE, costanti, chiavi).
                if re.fullmatch(r"[A-Z0-9_\-]+", text):
                    continue
                if re.search(r"\\[a-zA-Z]|^%|^\s|::|^https?:|^[a-z0-9_./-]+$", raw):
                    continue
                missing.setdefault(text, f"{path.relative_to(ROOT)}:{number}")
    for text, where in missing.items():
        print(f"{where}\t{text!r}")
    print(f"{len(missing)} testi senza traduzione", file=sys.stderr)
    problems = bool(missing) or bool(table_problems)
    return 1 if problems and "--strict" in sys.argv else 0


if __name__ == "__main__":
    sys.exit(main())
