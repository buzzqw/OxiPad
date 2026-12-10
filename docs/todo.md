# OxiPad — TODO operativo

> Aggiornato: **2026-12-09** — checkpoint `55eae1a`.
> Fonte di verità: `docs/stato.md`, `docs/ledger.toml`, `docs/decisioni.md`.
> Ultima verifica: Rust workspace verde (escluso binario desktop), Python
> **1767 nativo / 991 fallback**, ledger **31 voci / 0 errori**.

## Fatto

- [x] Fase 0: kernel Rust dietro Python, G0 Linux chiuso.
- [x] Decisioni D-01/D-02/D-03/D-05/D-15: ADR-0008/0009/0010.
- [x] Nome del prodotto: **OxiPad** (ADR-0011).
- [x] `pq-text`: piece table UTF-8, offset, undo, 10k cursori <16 ms.
- [x] `pq-editor`: canvas editabile sopra `pq-text`, cursore/selezione/tastiera/undo.
- [x] `pq-encoding`: BOM, UTF-8/16/32, `chardetng`, `needs_review`, `encode_text`.
- [x] `pq-config`: TOML schema 1 + import QSettings in `[legacy]`.
- [x] `pq-session`: parser/validator read-only + ripristino tab all'avvio.
- [x] Menu 2.3.0 fedele (13 menu, 494 voci, icone), toolbar, tab, palette, Find,
      statusbar, conferma chiusura, Save/Save As, encoding preservato.
- [x] Viewport/file grandi via mmap; OBSSv2 3 MB editabile.
- [x] Indice LaTeX incrementale <5 ms su 4 file; cold 10 ms.

## Prossimo — ordine consigliato

### 1. Syntax highlighting in OxiPad
- [ ] `pq-editor`: intervallo di stile per le righe visibili, non tutto il documento.
- [ ] LaTeX: riusare `pq-latex-lexer` (stati/math/commenti/verbatim).
- [ ] Codice: riusare `pq-syntax` (11 lingue Rust di default; PHP su C++ finché manca `startinline`).
- [ ] Mappa stile → colore tema; test differenziali contro i kernel già portati.
- [ ] Verifica P2: digitazione su 1 MB senza regressione >5%.

### 2. Pannelli e flusso di lavoro
- [ ] File browser e apertura/cartella di progetto.
- [ ] Function list / outline LaTeX.
- [ ] Build panel: esecuzione, log, diagnostiche cliccabili.
- [ ] Terminale e preview (Markdown/PDF) come pannelli separati.
- [ ] Dock/resize e layout persistente.

### 3. Impostazioni e sessione
- [ ] Collegare `pq-config` alla UI (tema, font, tab width, word wrap, minimap).
- [ ] Scrivere la sessione con `pq-session` (tab, cursore, layout) in formato nuovo.
- [ ] Importatore 2.x una tantum con backup e test di non-perdita.

### 4. Plugin
- [ ] Runtime WASM con capability (`fs`, `net`, `process`; rete off di default).
- [ ] Firma obbligatoria dei plugin esterni e test negativi.
- [ ] Riscrivere i plugin integrati in Rust dietro la stessa interfaccia.
- [ ] Pannelli plugin dichiarativi.

### 5. Rinomina e pulizia
- [ ] Rename `pq-* → oxi-*` (commit meccanico, aggiornare Cargo/CI/wheel).
- [ ] Binario `oxipad` (pacchetto e install).
- [ ] Rimuovere il Python quando la parità è chiusa; tenere l'oracolo 2.3.0
      solo nel repo storico/fixture.
- [ ] Semplificare la struttura cartelle/file.

### 6. Parità e piattaforme
- [ ] Test di accettazione per ogni voce del ledger.
- [ ] Fuzz parser, buffer, encoding; `proptest` edit/undo.
- [ ] Accessibilità e IME sul desktop; misura P1/P2/P8/P9 reali.
- [ ] Linux → Windows/macOS.

## Comandi utili

```bash
cargo test --release --workspace --exclude pq-desktop
QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/
PQ_DISABLE_NATIVE=1 QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/
python3 tools/ledger_check.py --strict
cargo build --release -p pq-desktop
DISPLAY=:99 ./target/release/pq-desktop OBSSv2.tex
```
