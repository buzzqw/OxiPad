# Integrazione Typst

## Stato attuale

- File `.typ` riconosciuti da `HighlightMode::for_path`.
- Highlight con `typst-syntax` in `oxi-editor`:
  - titoli, commenti, codice, math, stringhe, numeri, link, liste, keyword.
- Build/preview via CLI `typst`:
  - `start_build` esegue `typst compile <file> <output>.pdf`.
  - `request_pdf_preview` accetta anche `.typ` e riusa `oxi-pdf`.
- Test:
  - `crates/oxi-editor/src/highlight.rs::typst_highlights_markup_comments_code_and_math`.

Verifica reale eseguita: un documento `.typ` con markup, math e codice è stato
compilato correttamente in PDF e PNG con `typst 0.15.1`.

## Cosa resta per una integrazione più profonda

1. **Compilazione nativa senza CLI**
   - Usare i crate `typst` + `typst-pdf` al posto del processo esterno.
   - Vantaggi: diagnostiche tipizzate, package resolution, niente dipendenza dal
     PATH.
   - Costo: aumenta il binario e richiede un `World` per file system/font.

2. **Diagnostica clickabile**
   - Oggi le diagnostiche Typst passano dal log di build come testo.
   - Con `typst` nativo si possono ottenere span e portare il click a
     file:riga.

3. **Preview senza passare dal PDF**
   - `typst compile --format png` o SVG può dare anteprime più immediate.
   - Oggi il PDF è il formato intermedio e va bene come prima versione.

4. **Highlight incrementale**
   - `typst-syntax` oggi viene rieseguito sul testo completo a ogni frame visibile.
   - Va bene per file piccoli; per file grandi serve una cache per revisione.

## Note sui crate indicati

- `typst-syntax`: già usato, ottimo per l'highlight.
- `typst`: da usare quando vorremo compilazione nativa.
- `typst-utils`: utile solo come supporto interno, non necessario ora.
