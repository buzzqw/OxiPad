#!/usr/bin/env python3
"""Estrae LATEX_CMD_DOCS da reference in una fixture JSON per OxiPad.

Uso:
    python3 tools/npq_latex_tooltips.py /percorso/reference/editor/latex_tooltips.py

La fixture (fixtures/ui/npq_latex_tooltips.json) è la verità per i tooltip
al passaggio del mouse: firma, descrizione, pacchetto ed esempio di ogni
comando, senza dipendere dal sorgente Python a runtime.
Le descrizioni HTML dell'upstream vengono ripulite mantenendo gli a capo
(<br>) e decodificando le entità (&gt;, &lt;, &amp;); le voci locali
arricchite in OVERRIDES completano opzioni ed esempi dei casi più usati.
"""

from __future__ import annotations

import html
import importlib.util
import json
import re
import sys
from pathlib import Path

DEFAULT = Path.home() / "Progetti/reference/editor/latex_tooltips.py"
OUT = Path(__file__).resolve().parent.parent / "fixtures/ui/npq_latex_tooltips.json"

# Integrazioni locali (non presenti nell'upstream): opzioni comuni ed
# esempi più completi per gli ambienti usati di frequente.
OVERRIDES: dict[str, dict[str, str]] = {
    "itemize": {
        "signature": r"\begin{itemize}[opzioni] \item ... \end{itemize}",
        "description": r"""Ambiente per creare un elenco puntato (non ordinato). Ogni elemento inizia con il comando \item.

Opzioni comuni (pacchetto enumitem):
• leftmargin=* — riduce il rientro e sfrutta il margine disponibile
• label=\textbullet / \textendash / $\triangleright$ — cambia il simbolo
• noitemsep — elimina lo spazio verticale tra gli elementi
• topsep=2pt, itemsep=0pt, parsep=0pt — controllo fine delle spaziature
• start=3 — cambia l'etichetta iniziale
• resume — riprende la numerazione di una lista precedente

Esempio:
\begin{itemize}[leftmargin=*, noitemsep]
  \item Primo punto
  \item Secondo punto
\end{itemize}

Senza enumitem si può ridefinire \labelitemi con \renewcommand. Per applicare lo stile a tutte le liste: \setlist[itemize]{...}.""",
        "example": r"""\begin{itemize}[leftmargin=*, noitemsep]
  \item Primo punto
  \item Secondo punto
\end{itemize}""",
    },
    "enumerate": {
        "signature": r"\begin{enumerate}[opzioni] \item ... \end{enumerate}",
        "description": r"""Ambiente per creare un elenco numerato (ordinato). Ogni elemento inizia con il comando \item.

Opzioni comuni (pacchetto enumitem):
• label=\alph*) / \roman*. / \Roman*. — stile dei numeri
• leftmargin=* — riduce il rientro e sfrutta il margine disponibile
• start=3 — imposta il numero iniziale
• resume — riprende la numerazione da una lista precedente
• noitemsep — elimina lo spazio verticale tra gli elementi

Esempio:
\begin{enumerate}[label=\alph*), leftmargin=*, noitemsep]
  \item Primo passaggio
  \item Secondo passaggio
\end{enumerate}

Per uno stile globale usare \setlist[enumerate]{...}.""",
        "example": r"""\begin{enumerate}[label=\alph*), leftmargin=*, noitemsep]
  \item Primo passaggio
  \item Secondo passaggio
\end{enumerate}""",
    },
    "description": {
        "signature": r"\begin{description}[opzioni] \item[Termine] ... \end{description}",
        "description": r"""Ambiente per glossari o elenchi descrittivi. Ogni voce inizia con \item[termine]: il termine tra parentesi quadre viene stampato in grassetto all'inizio del rigo.

Opzioni comuni (pacchetto enumitem):
• style=nextline — mette il termine su una riga separata
• leftmargin=* — riduce il rientro e sfrutta il margine disponibile
• labelwidth=... / font=\bfseries — larghezza e stile del termine
• noitemsep — elimina lo spazio verticale tra le voci

Esempio:
\begin{description}[style=nextline, leftmargin=*]
  \item[API] Application Programming Interface
  \item[CLI] Command Line Interface
\end{description}""",
        "example": r"""\begin{description}[style=nextline, leftmargin=*]
  \item[API] Application Programming Interface
  \item[CLI] Command Line Interface
\end{description}""",
    },
    "minipage": {
        "description": r"""Crea una 'pagina in miniatura' indipendente con una larghezza specificata. Indispensabile per affiancare figure, tabelle o blocchi di testo.

pos (opzionale): c (centrata verticalmente, predefinita), t (allineata in alto), b (allineata in basso).
La larghezza può essere una frazione di \textwidth, ad esempio {0.45\textwidth}.""",
        "example": r"""\begin{minipage}[t]{0.45\textwidth}
  Colonna sinistra
\end{minipage}
\hfill
\begin{minipage}[t]{0.45\textwidth}
  Colonna destra
\end{minipage}""",
    },
    "lstlisting": {
        "description": r"""Ambiente per inserire blocchi di codice sorgente multiriga. Ignora i comandi LaTeX interni e usa un font monospaziato. Richiede il pacchetto listings.

Opzioni comuni:
• language=Python / C / Java / SQL — evidenziazione sintattica
• caption=... / label=... — didascalia e riferimento
• numbers=left — numeri di riga
• frame=single — cornice attorno al blocco
• basicstyle=\ttfamily\small — font e dimensione""",
        "example": r"""\begin{lstlisting}[language=Python, caption=Esempio, label=lst:esempio, numbers=left]
def saluta(nome):
    print(f"Ciao {nome}")
\end{lstlisting}""",
    },
    "minted": {
        "description": r"""Ambiente avanzato per codice sorgente con colorazione sintattica superiore tramite Pygments. Richiede di compilare LaTeX con il flag -shell-escape e avere Python installato.

Opzioni comuni:
• linenos — numeri di riga
• frame=single — cornice attorno al blocco
• fontsize=\small — dimensione del codice
• breaklines — manda a capo le righe lunghe""",
        "example": r"""\begin{minted}[linenos, frame=single]{python}
def saluta(nome):
    print(f"Ciao {nome}")
\end{minted}""",
    },
}


def load(path: Path):
    spec = importlib.util.spec_from_file_location("npq_latex_tooltips", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# L'upstream ha alcune stringhe non raw: \raggedright, \nocite, \addcontentsline,
# \acf e \textwidth arrivano come caratteri di controllo. Li ripristiniamo
# nella forma LaTeX letterale prima di ripulire l'HTML.
CONTROL_ESCAPES = {
    "\x07": r"\a",
    "\x08": r"\b",
    "\t": r"\t",
    "\n": r"\n",
    "\x0b": r"\v",
    "\x0c": r"\f",
    "\r": r"\r",
}


def restore_latex_escapes(text: str) -> str:
    return "".join(CONTROL_ESCAPES.get(ch, ch) for ch in text)


def clean_html(text: str) -> str:
    """Converte l'HTML dell'upstream in testo semplice leggibile."""
    text = re.sub(r"<br\s*/?>", "\n", text, flags=re.IGNORECASE)
    text = re.sub(r"</(?:li|p|div|tr)>", "\n", text, flags=re.IGNORECASE)
    text = re.sub(r"<li[^>]*>", "\n• ", text, flags=re.IGNORECASE)
    text = re.sub(r"<[^>]+>", "", text)
    text = html.unescape(text)
    lines = [line.strip() for line in text.splitlines()]
    return "\n".join(line for line in lines if line)


def main() -> int:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT
    if not source.is_file():
        print(f"sorgente non trovato: {source}", file=sys.stderr)
        return 1
    docs = load(source).LATEX_CMD_DOCS
    fixture = {}
    for command, (signature, description, package, example) in docs.items():
        fixture[command] = {
            "signature": restore_latex_escapes(signature),
            "description": clean_html(restore_latex_escapes(description)).strip(),
            "package": restore_latex_escapes(package),
            "example": example,
        }
    for command, patch in OVERRIDES.items():
        fixture.setdefault(command, {}).update(patch)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        json.dumps(fixture, ensure_ascii=False, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    print(f"{len(fixture)} comandi -> {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
