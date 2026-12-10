# OxiPad — panoramica

OxiPad è un editor desktop per testo, LaTeX e Markdown scritto in Rust con
iced. Questa è la guida rapida; i manuali completi sono nella stessa cartella:

- `MANUAL_IT.md` — manuale italiano completo.
- `MANUAL_EN.md` — manuale inglese completo.
- `MANUAL_LATEX_IT.md`, `MANUAL_LATEX_EN.md` — funzioni LaTeX.

## Primi passi

- **File › Nuovo da modello** apre documenti di partenza (LaTeX article,
  beamer, report; Markdown; Typst; HTML; Python; Rust; Bash; C/C++; JavaScript).
- **File › Apri…** e **File › File recenti** riaprono i documenti; **File ›
  Ripristina come › File recenti** permette di sceglierne uno da un elenco.
- **File › Salva** (`Ctrl+S`), **Salva con nome…**, **Salva tutto**
  (`Ctrl+Shift+S`). **Ricarica dal disco** (`Ctrl+Shift+R`) rilegge il file.

## Modifica e testo

- Annulla/Ripeti, Taglia/Copia/Incolla, duplicazione e spostamento righe.
- **Testo** raccoglie maiuscole/minuscole, ordinamenti, rientri, tabelle,
  Grassetto/Corsivo/Barrato per Markdown e LaTeX.
- **Testo › Rientro intelligente** riallinea la selezione seguendo `{}`, `()`,
  `[]` e gli ambienti `\begin`/`\end`.
- **Testo › Formatta documento** fa il pretty-print di JSON e XML.

## Documento

- Linguaggio (evidenziazione), sola lettura, conteggio parole, frequenza,
  obiettivo di scrittura.
- **Tipografia intelligente** converte `--`, `---`, `...` e le virgolette
  dritte mentre si scrive (mai in LaTeX o nei blocchi di codice).
- **Focus paragrafo** attenua le righe fuori dal paragrafo del cursore.
- **Segui file (tail -f)** ricarica il documento quando cambia su disco,
  conservando il cursore.
- **Piega tutto** e **Espandi tutto** chiudono o riaprono i blocchi per
  rientro e gli ambienti LaTeX.
- Codifica, fine riga, BOM, controllo ortografico, dizionario.

## Cerca, Visualizza, Strumenti

- Trova/Sostituisci, cerca nei file e nei documenti aperti, vai alla riga,
  segnalibri, palette comandi (`Ctrl+Shift+P`).
- Barre, numeri di riga, a capo automatico, minimappa, pannelli laterali e
  anteprima a destra, temi chiaro/scuro.
- Macro, sessioni, confronto file, tester regex, convertitore numerico,
  statistiche colonna, Lorem Ipsum, converti testo, **Editor scorciatoie…**
  (le modifiche sono salvate in `oxi-config` e usate da menu e tastiera).

## Compila e aiuto

- **Compila** (`F7`/`F6`) con latexmk o pdflatex, anteprima PDF/Markdown
  (`F12`), SyncTeX, diagnostica/completamento/hover LSP, terminale integrato.
- **Aiuto › Manuale** apre questa panoramica; **Controlla aggiornamenti…**
  mostra versione e indirizzo delle release; **Sostieni il progetto (PayPal)**
  apre la pagina di donazione nel browser.

## Stampare

**File › Imposta pagina…** salva formato e margini (mm) nelle impostazioni.
**File › Stampa…** (`Ctrl+P`) invia il documento a `lpr` tramite un file
temporaneo; se `lpr` non è installato OxiPad spiega l'errore nella barra di
stato.
