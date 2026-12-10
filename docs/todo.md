# OxiPad — TODO operativo

> Aggiornato: **2026-12-10** — checkpoint Markdown/ODT/CSV/LSP/plugin.
> Ripresa da un altro computer: [`handoff.md`](handoff.md).
> Fonte di verità: `docs/stato.md`, `docs/ledger.toml`, `docs/decisioni.md`.
> Ultima verifica: Rust workspace verde (escluso binario desktop), Python
> **1767 nativo / 991 fallback**, ledger **65 voci / 0 errori**.

## Fatto

- [x] Fase 0: kernel Rust dietro Python, G0 Linux chiuso.
- [x] Decisioni D-01/D-02/D-03/D-05/D-15: ADR-0008/0009/0010.
- [x] Nome del prodotto: **OxiPad** (ADR-0011).
- [x] `oxi-text`: piece table UTF-8, offset, undo, 10k cursori <16 ms.
- [x] `oxi-editor`: canvas editabile sopra `oxi-text`, cursore/selezione/tastiera/undo.
- [x] `oxi-encoding`: BOM, UTF-8/16/32, `chardetng`, `needs_review`, `encode_text`.
- [x] `oxi-config`: TOML schema 1 + import QSettings in `[legacy]`.
- [x] `oxi-session`: parser/validator read-only + ripristino tab all'avvio.
- [x] Menu 2.3.0 fedele (13 menu, 494 voci, icone), toolbar, tab, palette, Find,
      statusbar, conferma chiusura, Save/Save As, encoding preservato.
- [x] Viewport/file grandi via mmap; OBSSv2 3 MB editabile.
- [x] Indice LaTeX incrementale <5 ms su 4 file; cold 10 ms.
- [x] Highlight in OxiPad: sole righe visibili, LaTeX con stato, 11 lingue di
      codice, colori tema Dark, test differenziali (8), p99 0,15 ms/frame.
- [x] Rename `pq-* → oxi-*` e binario `oxipad`; i moduli Python `pq_*_native`
      restano come ponte temporaneo.
- [x] Pannelli: file browser, outline LaTeX, build, terminale, preview.
- [x] Preview Markdown nativo e PDF con `oxi-pdf` (hayro, puro Rust).
- [x] Find in Files nel pannello laterale, con apertura alla riga e replace globale.
- [x] Outline di progetto con inclusi e apertura del file giusto.
- [x] Clipboard Ctrl+C/X/V e cronologia appunti.
- [x] Plugin Rust Git, Hex, Compare e Formatter.
- [x] PDF viewer con pagine e zoom; diagnostiche di build cliccabili.
- [x] Buffer non salvati persistiti e ripristinati come dirty.
- [x] Splitter mouse per sidebar e pannello inferiore.
- [x] File browser ad albero espandibile.
- [x] Plugin REST client e ricerca Wikipedia.
- [x] LanguageTool e client LSP con diagnostiche.
- [x] Spreadsheet CSV/TSV (parser, anteprima, conversioni).
- [x] Plugin AI OpenAI-compatibile (chiave da ambiente).
- [x] Plugin database (Limbo), FTP e rich text (Markdown).
- [x] LSP completion/hover e tabella CSV/TSV editabile.
- [x] Highlight Markdown completo (tabelle, task, immagini, HTML).
- [x] Import valori da XLS/XLSX/ODS (no formule) e salvataggio solo CSV
      con avviso esplicito.
- [x] Apertura ODT come Markdown e salvataggio solo .md con avviso.
- [x] Build predefinita senza crate `*-py` (solo oracolo opt-in).
- [x] Impostazioni TOML collegate alla UI, tema chiaro/scuro, metriche editor.
- [x] Sessione versionata con tab/cursori/pannelli, backup atomico, modale di
      chiusura globale.
- [x] Plugin WASM firmati Ed25519 con capability e fuel; primi plugin Rust
      (text tools, encrypt) e pannello Plugins.

## Prossimo — ordine consigliato

### 1. Rifinitura highlight
- [x] `oxi-editor`: intervallo di stile per le righe visibili, non tutto il documento.
- [x] LaTeX: riusare `oxi-latex-lexer` (stati/math/commenti/verbatim).
- [x] Codice: riusare `oxi-syntax` (11 lingue Rust di default).
- [x] Mappa stile → colore tema; test differenziali contro i kernel già portati.
- [x] Verifica P2 reale (frontend iced): modalità `OXIPAD_P2_BENCH` misura evento→`view`; GPU present resta da strumentare.
- [x] Selettore/override lingua per file senza estensione: indicatore cliccabile in statusbar e `Ctrl+Alt+L` (Plain → LaTeX → Markdown → 12 lingue); tema chiaro già presente.

### 2. Pannelli e flusso di lavoro
- [x] File browser e apertura/cartella di progetto.
- [x] Function list / outline LaTeX.
- [x] Build panel: esecuzione, log e diagnostiche cliccabili.
- [x] Terminale e preview come pannelli separati.
- [x] Layout con sidebar e pannello inferiore persistente.
- [x] Dock/resize col mouse; outline con inclusi.
- [x] Albero di progetto con inclusi LaTeX evidenziati: nel file browser i file del progetto attivo hanno icona piena e sfondo distinto.
- [x] Filtri di Find in Files (glob, esclusi) e sostituzione per file: campi `Filtro`/`Escludi` nel pannello Find, pattern `fnmatch` separati da `;`, applicati sia alla ricerca sia alla sostituzione globale.
- [x] Renderer Markdown/PDF nel preview.
- [x] SyncTeX avanti/indietro: `oxi-synctex` usa il CLI `synctex` (view/edit), pulsanti `TeX→PDF` e `PDF→TeX` nel pannello Preview; indietro naviga al centro pagina.

### 3. Impostazioni e sessione
- [x] Collegare `oxi-config` alla UI (tema, font, tab width, numeri di riga).
- [x] Scrivere la sessione con `oxi-session` (tab, cursore, layout) in formato nuovo.
- [x] Importatore 2.x una tantum con backup e test di non-perdita.
- [x] Minimap: canvas laterale campionata, toggle persistito in `editor/show_minimap`.
- [x] Word wrap: indice, rendering, click, selezione, highlight, navigazione verticale, wrap a parole e spazi finali nascosti.
- [x] Profili build: selezione `latexmk`/`pdflatex` persistita in TOML (`build/engine`) e usata dal pannello Build.
- [x] Menu: tema, hover, bordi, separatori e pannello Impostazioni ridisegnato.

### 4. Plugin
- [x] Runtime WASM firmato con capability (`fs`, `net`, `process` dichiarate;
      nessun import host per rete/processi nell'ABI 1).
- [x] Firma obbligatoria Ed25519 e test negativi (firma alterata, rete).
- [x] Primi plugin integrati Rust dietro la stessa interfaccia.
- [x] Pannello Plugins con comandi su selezione e prompt password.
- [x] Git, hex viewer, compare, formatter, text tools, encrypt, REST, websearch.
- [x] Salvataggio con nome/filtro dal pannello Data: `Salva come…` CSV/TSV con delimitatore automatico.
- [ ] **Riattivare GitHub Actions** dopo il 2026-12-31 (ora `enabled=false`,
      workflow `tests` in `disabled_manually` per minuti CI esauriti).
- [ ] API ABI 2 per fs/net/process con sandbox dei path e rete off.
- [ ] Pannelli plugin dichiarativi (widget, non pixel).

### 5. Rinomina e pulizia
- [x] Rename `pq-* → oxi-*` (commit meccanico, aggiornare Cargo/CI/wheel).
- [x] Binario `oxipad` (pacchetto e install).
- [ ] Rinominare i moduli Python `pq_*_native` quando il fallback sparisce.
- [ ] Rimuovere il Python quando la parità è chiusa; tenere l'oracolo 2.3.0
      solo nel repo storico/fixture. Piano: [`migrazione-python.md`](migrazione-python.md).
- [ ] Semplificare la struttura cartelle/file.

### 6b. Typst e supporti esterni
- [x] Highlight Typst con `typst-syntax` (`HighlightMode::Typst`).
- [x] Build/preview `.typ` via CLI `typst` (PDF).
- [x] Valutazione `biblatex`: candidato valido, da confrontare con l'oracolo prima di sostituire `oxi-bibtex` (vedi `docs/analisi/crates-esterni.md`).
- [x] Valutazione `lopdf`: utile per ricerca/estrazione testo e coordinate PDF; il SyncTeX inverso attuale usa il CLI e funziona.
- [x] Tree-sitter LaTeX rivalutato: da riprendere solo dopo la decisione D-16.

### 6. Parità e piattaforme
- [x] Smoke test di accettazione ledger: `tools/ledger_acceptance.py` (67 voci, 0 errori).
- [x] Fuzz buffer `oxi-text`: 200 edit casuali deterministici, undo/redo completo e confronto con modello stringa.
- [x] Fuzz encoding deterministico: round-trip UTF-8/UTF-16/UTF-32 con BOM su 120 testi casuali.
- [x] Fuzz `oxi-bibtex`: 800 input casuali senza panico e invarianti su chiavi/entry.
- [ ] `proptest` per i parser rimanenti (regex, LaTeX, CWL).
- [ ] Accessibilità e IME sul desktop; misura P1/P2/P8/P9 reali.
- [ ] Linux → Windows/macOS.

## Comandi utili

```bash
cargo test --release --workspace --exclude oxi-desktop
QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/
PQ_DISABLE_NATIVE=1 QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/
python3 tools/ledger_check.py --strict
cargo build --release -p oxi-desktop
DISPLAY=:99 ./target/release/oxipad OBSSv2.tex
```
