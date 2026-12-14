#!/usr/bin/env python3
"""Genera fixtures/ui/npq_spell_words.json: le parole che reference controlla.

Esegue `iter_spell_words` di reference su testi di prova; gli offset sono in
byte UTF-8, come li usa OxiPad.

Uso: tools/npq_spell_oracle.py [percorso di reference]
"""

import json
import pathlib
import sys

upstream = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "../reference").resolve()
sys.path.insert(0, str(upstream))

from editor.spellcheck import iter_spell_words  # noqa: E402

CASES = [
    "",
    "Ciao mondo, questa è una prova.",
    r"\documentclass[11pt]{article}" + "\n" + r"\usepackage{graphicx}",
    r"\section*{Introduzione} Testo \textbf{grassetto} e \emph{corsivo}.",
    r"\cite{chiave} parolasbagliata" + "\n" + r"$x + y$ \label{sec:uno}",
    r"\begin{equation} alfa = beta \end{equation} dopo",
    r"\begin{itemize}[leftmargin=2em] \item primo \end{itemize}",
    r"perch\'e citt\`a \'{e}tat",
    r"dell'articolo quest'altra ``virgolette'' po'",
    r"% commento intero" + "\n" + "riga vera % coda",
    r"Vedi www.esempio.org e nome@posta.it oppure inc/Images/mappa.pdf",
    r"\newcommand{\mio}[1]{testo} e \newtheorem{thm}{Teo}[section] Testo",
    r"\lstinline{codice} e poi \verb|codice| parola \verb|%| fine",
    r"\textcolor{rosso}{scritta} \href{http://a.b}{collegamento}",
    "$$ somma totale $$ fuori \\( dentro \\) ancora \\[ altro \\] ultimo",
    "abc123def un XY oltre ééé",
]


def words(text):
    offset = lambda index: len(text[:index].encode("utf-8"))
    return [[offset(start), offset(end), word] for start, end, word in iter_spell_words(text)]


out = pathlib.Path(__file__).resolve().parent.parent / "fixtures/ui/npq_spell_words.json"
out.write_text(
    json.dumps([{"text": t, "words": words(t)} for t in CASES], ensure_ascii=False, indent=1) + "\n",
    encoding="utf-8",
)
print(f"{len(CASES)} casi in {out}")
