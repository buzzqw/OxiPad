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
FALLBACK = Path.home() / "Progetti/NotePadPQ/editor/latex_tooltips.py"
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "fixtures/ui/npq_latex_tooltips.json"
CWL_DIR = ROOT / "fixtures/cwl"


def opt(name: str, arg: str, description: str) -> dict[str, str]:
    return {"name": name, "arg": arg, "description": description}


# Integrazioni locali (non presenti nell'upstream): opzioni comuni ed
# esempi più completi per gli ambienti usati di frequente.
OVERRIDES: dict[str, dict[str, object]] = {
    "includegraphics": {
        "options": [
            opt("width", "lunghezza", "Scala l'immagine alla larghezza indicata (es. 0.8\\textwidth, 5cm)."),
            opt("height", "lunghezza", "Scala l'immagine all'altezza indicata."),
            opt("totalheight", "lunghezza", "Altezza totale comprensiva della profondità del glifo."),
            opt("keepaspectratio", "true/false", "Mantiene le proporzioni quando si indicano width e/o height."),
            opt("scale", "fattore", "Fattore di scala uniforme (es. 0.5 dimezza l'immagine)."),
            opt("angle", "gradi", "Ruota l'immagine in senso antiorario."),
            opt("origin", "l, r, c, t, b, L, R, C, T, B", "Punto di ancoraggio della rotazione; le maiuscole usano il bounding box."),
            opt("trim", "sinistra basso destra alto", "Ritaglia l'immagine lasciando le quattro lunghezze indicate."),
            opt("clip", "true/false", "Applica il ritaglio definito da trim/viewport."),
            opt("viewport", "sinistra basso destra alto", "Seleziona una finestra rettangolare dell'immagine."),
            opt("page", "numero", "Per i PDF multipagina sceglie la pagina da includere."),
            opt("pagebox", "mediabox, cropbox, bleedbox, trimbox, artbox", "Casella della pagina PDF usata come riferimento."),
            opt("draft", "true/false", "Disegna solo un riquadro segnaposto invece dell'immagine."),
            opt("interpolate", "true/false", "Abilita l'interpolazione delle immagini bitmap scalate."),
            opt("hiresbb", "true/false", "Usa i valori HiResBoundingBox dei file EPS."),
        ],
    },
    "geometry": {
        "options": [
            opt("paper", "a4paper, letterpaper, ...", "Formato carta (oppure opzione diretta come a4paper)."),
            opt("margin", "lunghezza", "Imposta insieme i quattro margini."),
            opt("top", "lunghezza", "Margine superiore."),
            opt("bottom", "lunghezza", "Margine inferiore."),
            opt("left", "lunghezza", "Margine sinistro."),
            opt("right", "lunghezza", "Margine destro."),
            opt("inner", "lunghezza", "Margine interno (lato rilegatura)."),
            opt("outer", "lunghezza", "Margine esterno."),
            opt("headheight", "lunghezza", "Altezza dell'intestazione."),
            opt("headsep", "lunghezza", "Distanza tra intestazione e corpo."),
            opt("footskip", "lunghezza", "Distanza tra corpo e piè di pagina."),
            opt("includehead", "", "Include l'intestazione nel calcolo dell'altezza del testo."),
            opt("includefoot", "", "Include il piè di pagina nel calcolo dell'altezza del testo."),
            opt("landscape", "", "Imposta la pagina in orizzontale."),
            opt("portrait", "", "Imposta la pagina in verticale."),
            opt("twoside", "", "Layout a due facciate con margini simmetrici."),
            opt("bindingoffset", "lunghezza", "Spazio aggiuntivo per la rilegatura."),
            opt("showframe", "", "Mostra i riquadri di layout per il controllo."),
            opt("verbose", "", "Stampa a log i calcoli del layout."),
        ],
    },
    "documentclass": {
        "options": [
            opt("10pt / 11pt / 12pt", "", "Dimensione del carattere base del documento."),
            opt("a4paper / letterpaper", "", "Formato della pagina."),
            opt("twocolumn", "", "Impagina il testo su due colonne."),
            opt("twoside", "", "Impagina per la stampa fronte-retro."),
            opt("landscape", "", "Pagina orizzontale."),
            opt("titlepage", "", "Forza la pagina di titolo separata (article)."),
            opt("draft", "", "Modalità bozza: segnala righe troppo lunghe e immagini."),
        ],
    },
    "figure": {
        "options": [
            opt("h", "", "Qui, dove appare nel sorgente, se c'è spazio."),
            opt("t", "", "In cima alla pagina corrente o alla successiva."),
            opt("b", "", "In fondo alla pagina."),
            opt("p", "", "Su una pagina dedicata ai float."),
            opt("!", "", "Ignora le restrizioni di LaTeX sul numero di float."),
            opt("H", "", "Posizione esatta con il pacchetto float."),
            opt("htbp", "", "Combinazione più comune: preferisce here, top, bottom, page."),
        ],
    },
    "table": {
        "options": [
            opt("h", "", "Qui, dove appare nel sorgente, se c'è spazio."),
            opt("t", "", "In cima alla pagina corrente o alla successiva."),
            opt("b", "", "In fondo alla pagina."),
            opt("p", "", "Su una pagina dedicata ai float."),
            opt("!", "", "Ignora le restrizioni di LaTeX sul numero di float."),
            opt("H", "", "Posizione esatta con il pacchetto float."),
        ],
    },
    "minipage": {
        "options": [
            opt("c", "", "Centrata verticalmente rispetto alla riga (predefinita)."),
            opt("t", "", "Allineata in alto."),
            opt("b", "", "Allineata in basso."),
            opt("larghezza", "", "Larghezza della minipage (es. 0.45\\textwidth)."),
        ],
    },
    "hypersetup": {
        "options": [
            opt("colorlinks", "true/false", "Colora i collegamenti invece di usare riquadri."),
            opt("hidelinks", "", "Nasconde i riquadri dei collegamenti."),
            opt("linkcolor", "colore", "Colore dei collegamenti interni."),
            opt("urlcolor", "colore", "Colore degli URL."),
            opt("citecolor", "colore", "Colore delle citazioni."),
            opt("filecolor", "colore", "Colore dei collegamenti a file."),
            opt("bookmarks", "true/false", "Genera i segnalibri PDF."),
            opt("bookmarksopen", "true/false", "Apre i segnalibri PDF all'apertura."),
            opt("bookmarksnumbered", "true/false", "Include i numeri di sezione nei segnalibri."),
            opt("pdftitle", "testo", "Titolo nei metadati PDF."),
            opt("pdfauthor", "testo", "Autore nei metadati PDF."),
        ],
    },
    "includepdf": {
        "options": [
            opt("pages", "elenco", "Pagine da includere (es. pages={1}, pages={2-4}, pages=-)."),
            opt("nup", "NxM", "Stampa più pagine per foglio (es. nup=2x2)."),
            opt("landscape / portrait", "", "Orientamento delle pagine inserite."),
            opt("frame", "", "Disegna una cornice attorno alle pagine."),
            opt("scale", "fattore", "Fattore di scala delle pagine inserite."),
            opt("offset", "dx dy", "Spostamento uniforme delle pagine."),
            opt("noautoscale", "", "Disattiva il ridimensionamento automatico."),
            opt("lastpage", "testo", "Testo mostrato nell'ultima pagina."),
        ],
    },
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

# Opzioni strutturate per le voci già presenti in OVERRIDES.
OPTIONS: dict[str, list[dict[str, str]]] = {
    "itemize": [
        opt("leftmargin", "lunghezza o *", "Riduce il rientro e sfrutta il margine disponibile."),
        opt("label", "simbolo", "Cambia il simbolo della voce (es. \\textbullet, \\textendash)."),
        opt("noitemsep", "", "Elimina lo spazio verticale tra gli elementi."),
        opt("topsep / itemsep / parsep", "lunghezza", "Controllo fine delle spaziature."),
        opt("start", "numero", "Cambia l'etichetta iniziale."),
        opt("resume", "", "Riprende la numerazione di una lista precedente."),
    ],
    "enumerate": [
        opt("label", "formato", "Stile dei numeri (es. \\alph*), \\roman*., \\Roman*.)."),
        opt("leftmargin", "lunghezza o *", "Riduce il rientro e sfrutta il margine disponibile."),
        opt("start", "numero", "Imposta il numero iniziale."),
        opt("resume", "", "Riprende la numerazione da una lista precedente."),
        opt("noitemsep", "", "Elimina lo spazio verticale tra gli elementi."),
    ],
    "description": [
        opt("style", "nextline", "Mette il termine su una riga separata."),
        opt("leftmargin", "lunghezza o *", "Riduce il rientro e sfrutta il margine disponibile."),
        opt("labelwidth", "lunghezza", "Larghezza della colonna del termine."),
        opt("font", "comando", "Stile del termine (es. \\bfseries)."),
        opt("noitemsep", "", "Elimina lo spazio verticale tra le voci."),
    ],
    "minipage": [
        opt("c", "", "Centrata verticalmente rispetto alla riga (predefinita)."),
        opt("t", "", "Allineata in alto."),
        opt("b", "", "Allineata in basso."),
        opt("larghezza", "", "Larghezza della minipage (es. 0.45\\textwidth)."),
    ],
    "lstlisting": [
        opt("language", "linguaggio", "Evidenziazione sintattica (Python, C, Java, SQL, ...)."),
        opt("caption / label", "testo", "Didascalia e riferimento del listato."),
        opt("numbers", "none, left, right", "Numeri di riga."),
        opt("frame", "none, single, ...", "Cornice attorno al blocco."),
        opt("basicstyle", "comando", "Font e dimensione del codice (es. \\ttfamily\\small)."),
    ],
    "minted": [
        opt("linenos", "", "Numeri di riga."),
        opt("frame", "none, leftline, topline, bottomline, lines, single", "Cornice attorno al blocco."),
        opt("fontsize", "dimensione", "Dimensione del codice (es. \\small)."),
        opt("breaklines", "true/false", "Manda a capo le righe lunghe."),
    ],
}


def load(path: Path):
    spec = importlib.util.spec_from_file_location("npq_latex_tooltips", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def parse_keyval_entry(line: str) -> dict[str, str] | None:
    """One CWL keyval line -> OptionDoc dict (name/arg/description)."""
    line = line.strip()
    if not line or line.startswith("#"):
        return None
    if "#" in line and not line.startswith("#"):
        left, right = line.split("#", 1)
        right = right.strip()
        if left.endswith("=") and right.startswith("#"):
            return {"name": left[:-1].strip(), "arg": right.lstrip("#").strip(), "description": ""}
        name = left.split("=", 1)[0].strip()
        if not name or not right:
            return None
        values = [value.strip() for value in right.split(",") if value.strip()]
        return {"name": name, "arg": ", ".join(values), "description": ""}
    if "=" in line:
        name = line.split("=", 1)[0].strip()
        if not name:
            return None
        return {"name": name, "arg": "valore", "description": ""}
    name = line.split("=", 1)[0].strip()
    if not name:
        return None
    return {"name": name, "arg": "", "description": ""}


def merge_options(base: list[dict[str, str]], curated: list[dict[str, str]]) -> list[dict[str, str]]:
    result: list[dict[str, str]] = []
    seen: set[str] = set()
    for item in curated:
        name = item.get("name", "")
        if not name or name in seen:
            continue
        seen.add(name)
        result.append(
            {
                "name": name,
                "arg": str(item.get("arg", "")),
                "description": str(item.get("description", "")),
            }
        )
    for item in base:
        name = item.get("name", "")
        if not name or name in seen:
            continue
        seen.add(name)
        result.append(item)
    return result


def parse_cwl_corpus(directory: Path) -> tuple[dict[str, dict], dict[str, dict]]:
    """Read fixtures/cwl/*.cwl -> command and environment draft entries.

    Each draft carries collected signatures, description, package and CWL
    key-value options. Existing upstream/override fields always win.
    """
    commands: dict[str, dict] = {}
    environments: dict[str, dict] = {}
    keyvals: dict[str, list[dict[str, str]]] = {}

    def record(bucket: dict[str, dict], key: str, signature: str, description: str, package: str) -> None:
        entry = bucket.setdefault(
            key,
            {
                "signatures": [],
                "description": "",
                "package": package,
            },
        )
        if signature and signature not in entry["signatures"]:
            entry["signatures"].append(signature)
        if not entry["description"] and description:
            entry["description"] = description

    for path in sorted(directory.glob("*.cwl")):
        text = path.read_text(encoding="utf-8", errors="ignore")
        package = path.stem
        for line in text.splitlines()[:8]:
            if line.strip().startswith("# package:"):
                package = line.split(":", 1)[1].strip() or package
                break
        for raw_line in text.splitlines():
            line = raw_line.strip()
            if not line.startswith("\\") or "#D{" not in line:
                continue
            head, rest = line.split("#D{", 1)
            description = rest.rsplit("}", 1)[0].strip()
            signature = head.strip()
            signature = signature.replace("[options]", "[opzioni]").replace("{options}", "{opzioni}")
            if signature.startswith("\\begin{"):
                name = signature[len("\\begin{"):].split("}", 1)[0].strip()
                if name:
                    record(environments, name, signature, description, package)
            else:
                rest = signature.lstrip("\\")
                name_chars: list[str] = []
                for ch in rest:
                    if ch.isalnum() or ch == "@":
                        name_chars.append(ch)
                    else:
                        break
                name = "".join(name_chars)
                if name:
                    record(commands, name, signature, description, package)

    # Second pass for key-values (simpler than tracking block state above).
    for path in sorted(directory.glob("*.cwl")):
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
        contexts: list[str] = []
        entries: list[dict[str, str]] = []
        in_block = False
        for raw_line in lines:
            line = raw_line.strip()
            if line.lower().startswith("#keyvals:"):
                contexts = [
                    context.strip()
                    for context in line.split(":", 1)[1].split(",")
                    if context.strip()
                ]
                entries = []
                in_block = True
                continue
            if in_block and line.lower().startswith("#endkeyvals"):
                for context in contexts:
                    base = context.split("#", 1)[0].split("/", 1)[0]
                    keyvals.setdefault(base, [])
                    for item in entries:
                        if not any(existing["name"] == item["name"] for existing in keyvals[base]):
                            keyvals[base].append(dict(item))
                in_block = False
                contexts = []
                entries = []
                continue
            if in_block:
                option = parse_keyval_entry(line)
                if option is not None:
                    entries.append(option)

    keyvals.pop("__pending__", None)
    keyvals.pop("__current__", None)

    def attach_options(bucket: dict[str, dict], is_env: bool) -> None:
        for key, entry in bucket.items():
            context = f"\\begin{{{key}}}" if is_env else f"\\{key}"
            entry["cwl_options"] = keyvals.get(context, [])

    attach_options(commands, False)
    attach_options(environments, True)
    return commands, environments


def merge_cwl(fixture: dict[str, dict]) -> None:
    commands, environments = parse_cwl_corpus(CWL_DIR)
    for key, draft in {**commands, **environments}.items():
        existing = fixture.get(key)
        if existing is None:
            signatures = draft["signatures"]
            fixture[key] = {
                "signature": signatures[0] if signatures else f"\\{key}",
                "description": draft["description"] or f"Documentazione CWL per \\{key}.",
                "package": draft["package"],
                "example": "",
            }
            if len(signatures) > 1:
                fixture[key]["variants"] = signatures[1:]
        else:
            variants = existing.setdefault("variants", [])
            primary = existing.get("signature", "")
            for signature in draft["signatures"]:
                # For entries already documented upstream, keep the local
                # (Italian) signature and add only clear variants such as
                # the starred form `\includegraphics*`.
                if "*" not in signature:
                    continue
                if signature and signature != primary and signature not in variants:
                    variants.append(signature)
            if not variants:
                existing.pop("variants", None)
        entry = fixture[key]
        cwl_options = draft.get("cwl_options", [])
        curated = entry.get("options", [])
        merged = merge_options(cwl_options, curated)
        if merged:
            entry["options"] = merged
        else:
            entry.pop("options", None)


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
    if not source.is_file() and not sys.argv[1:]:
        if FALLBACK.is_file():
            source = FALLBACK
        elif OUT.is_file():
            source = None
    if source is not None and not source.is_file():
        print(f"sorgente non trovato: {source}", file=sys.stderr)
        return 1
    fixture = {}
    if source is not None:
        docs = load(source).LATEX_CMD_DOCS
        for command, (signature, description, package, example) in docs.items():
            fixture[command] = {
                "signature": restore_latex_escapes(signature),
                "description": clean_html(restore_latex_escapes(description)).strip(),
                "package": restore_latex_escapes(package),
                "example": example,
            }
    else:
        fixture = json.loads(OUT.read_text(encoding="utf-8"))
    merge_cwl(fixture)
    for command, patch in OVERRIDES.items():
        entry = fixture.setdefault(
            command,
            {
                "signature": f"\\{command}",
                "description": f"Documentazione per \\{command}.",
                "package": "",
                "example": "",
            },
        )
        entry.update(patch)
    for command, options in OPTIONS.items():
        fixture.setdefault(command, {})["options"] = options
    merge_cwl(fixture)
    fixture = {key: fixture[key] for key in sorted(fixture)}
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        json.dumps(fixture, ensure_ascii=False, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    print(f"{len(fixture)} comandi -> {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
