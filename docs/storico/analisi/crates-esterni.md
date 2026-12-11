# Crate esterni valutati (2026-12-10)

Valutazione rapida dei crate indicati, con stato al 2026-12-10.

| Crate | Versione | Licenza | Utilità per OxiPad | Azione |
|---|---|---|---|---|
| `text-document` | 1.16.2 | MPL-2.0 | Modello documento ricco, posizioni, frammenti | Solo idee: MPL non allineata all'allowlist Apache-2.0 |
| `lopdf` | 0.48.0 | MIT | Manipolazione PDF, metadati pagina, estrazione testo | Utile per SyncTeX inverso preciso e ricerca nel PDF; valutare accanto a `oxi-pdf`/`hayro` |
| `krilla` | 0.8.2 | MIT OR Apache-2.0 | Scrittura PDF professionale (testo/font/shaping, stessa famiglia hayro) | **Adottato** in `oxi-pdf` per Genera PDF (feature `pdf`+`simple-text`, niente raster/svg) |
| `codebook-tree-sitter-latex` | 0.6.1 | MIT | Grammatica tree-sitter LaTeX, usata da LaTeX LSP | Utile se si adotta tree-sitter per LaTeX (D-16) |
| `tree-sitter-latex` | 0.1.0 | MIT | Parser resiliente LaTeX | Alternativa/ispirazione, non urgente |
| `lala` | 0.1.0 | MIT OR Apache-2.0 | Editor Rust GUI/CLI per Markdown/HTML/LaTeX | Solo idee UI (menu, minimap) |
| `biblatex` | 0.12.0 | MIT OR Apache-2.0 | Parsing/scrittura BibTeX/BibLaTeX, valutazione | Candidato per sostituire/estendere `oxi-bibtex` con semantica BibLaTeX |
| `typst-syntax` | 0.15.1 | Apache-2.0 | Parser e syntax tree Typst | Base per highlight Typst in `oxi-editor` |
| `typst-utils` | 0.15.1 | Apache-2.0 | Utility Typst | Supporto accessorio |
| `typst` | 0.15.1 | Apache-2.0 | Motore di composizione Typst | Compilazione/preview `.typ` nativa |

## Raccomandazioni

1. **Typst**: aggiungere supporto come linguaggio di prima classe:
   - `typst-syntax` per l'highlight (nuovo `HighlightMode::Typst`).
   - `typst` per compilare e generare PDF/PNG nel pannello Preview.
   - `typst-utils` solo se serve per path/errori.
   - Non abilitare subito tutto il motore se il costo di compilazione è alto; valutare feature minimali.

2. **BibLaTeX**: valutare `biblatex` come sostituto di `oxi-bibtex` per il
   supporto BibLaTeX/Biber; è dello stesso ecosistema Typst, licenza
   compatibile, ma va confrontato con l'oracolo 2.3.0 prima di sostituirlo.

3. **PDF**: tenere `hayro` per il rendering CPU, ma usare `lopdf` per estrarre
   testo/coordinate e migliorare il SyncTeX inverso (click preciso sul PDF).

4. **Tree-sitter LaTeX**: utile solo dopo la decisione D-16 sul backend
   sintassi. `codebook-tree-sitter-latex` è la grammatica più matura per
   l'integrazione LSP/LaTeX, ma oggi `oxi-syntax` copre già 12 linguaggi.

5. **UI**: `lala` e `text-document` sono fonti di idee, non dipendenze.

Vedi anche: [`typst-integrazione.md`](typst-integrazione.md) per lo stato e i prossimi passi.

## Dettagli API e idee applicative

### text-document (MPL-2.0)
- Entry point `TextDocument` + `TextCursor`, ispirato a Qt `QTextDocument`.
- Può ispirare una futura astrazione per documenti rich text, ma **non** va
  adottato come dipendenza: licenza MPL non allineata all'allowlist.

### lopdf (MIT)
- API `Document`, `Object`, stream e decodifica; feature default includono
  `chrono`, `jiff`, `rayon`, `time`.
- Utile per:
  - estrarre testo/coordinate reali dal PDF;
  - migliorare ricerca e selezione;
  - validare/riparare PDF.
- Complementare a `hayro` (rendering) e non sostitutivo.

### codebook-tree-sitter-latex (MIT)
- Grammatica tree-sitter LaTeX usata da `latex-lsp`.
- Parser incrementale, adatto a LSP e highlight robusto.
- Candidato principale se si adotta tree-sitter per LaTeX (D-16).

### tree-sitter-latex (MIT)
- Crate ufficiale `tree-sitter` con costante `LANGUAGE`.
- Più basso livello; va combinato con `tree-sitter` e un layer semantico.

### lala (MIT OR Apache-2.0)
- Editor `egui` con moduli `cli`, `core`, `file_tree`, `gui`, `search`, `llm`.
- Utile come riferimento UX e architettura modulare, non come dipendenza.

### biblatex (MIT OR Apache-2.0)
- API principale `Bibliography::parse`; entry tipizzate.
- Più ricco di `oxi-bibtex` su BibLaTeX/Biber.
- Prima di sostituire `oxi-bibtex`: confronto differenziale su corpus 2.3.0,
  prestazioni e gestione degli errori malformati.
