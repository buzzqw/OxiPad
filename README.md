# OxiPad

OxiPad è un editor desktop leggero, veloce e modulare per LaTeX, Markdown,
Typst, CSV/TSV e altri formati di testo. È scritto interamente in Rust e non
richiede Python, Qt, Pygments o componenti esterni per funzionare.

## Caratteristiche principali

- Editor canvas con buffer UTF-8, undo/redo, selezione multipla e word wrap.
- Highlight LaTeX, Markdown, Typst e 12 linguaggi di codice.
- File browser, outline LaTeX, Find in Files, replace globale.
- Pannelli Build, Terminale, Preview, Clipboard e Data.
- PDF viewer e anteprima Markdown/Typst.
- SyncTeX bidirezionale sorgente ↔ PDF.
- Plugin WASM firmati con capability e limiti di esecuzione.
- Sessione e impostazioni TOML con importazione una tantum delle versioni precedenti.
- Gestione encoding deterministico e sicuro.

## Build

```bash
cargo build --release -p oxi-desktop
./target/release/oxipad
```

Requisiti: toolchain Rust stabile (edition 2024) e le librerie X11/Wayland
richieste da iced.

## Installazione locale

```bash
./install.sh
```

Installa `oxipad` in `$HOME/.local/bin` e le risorse desktop in
`$HOME/.local/share`.

Per una directory diversa:

```bash
PREFIX="$HOME/.local" ./install.sh
```

## Configurazione isolata

```bash
OXIPAD_HOME=/tmp/oxipad-home ./target/release/oxipad
```

- impostazioni: `$OXIPAD_HOME/config/settings.toml`
- sessione: `$OXIPAD_HOME/data/session.json`
- plugin: `$OXIPAD_HOME/data/plugins/`

## Struttura

```
├── crates/          kernel e frontend Rust
├── assets/          icone, desktop, traduzioni
├── fixtures/        dati di test e tabelle generate
├── docs/            documentazione operativa e analisi
├── samples/         documenti di esempio
├── tools/           strumenti di sviluppo e verifica
├── legacy/          codice nativo storico congelato
└── install.sh       installazione locale
```

## Sviluppo e verifica

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
python3 tools/ledger_acceptance.py
```

## Documentazione

- [`AGENTS.md`](AGENTS.md): guida rapida per agenti e rientro nel progetto.
- [`docs/stato.md`](docs/stato.md): stato corrente.
- [`docs/percorso.md`](docs/percorso.md): fasi e gate.
- [`docs/requisiti.md`](docs/requisiti.md): definizione di “fatto”.
- [`docs/decisioni.md`](docs/decisioni.md): decisioni reversibili e irreversibili.
- [`docs/manuali/`](docs/manuali/): manuali utente.

## Licenza

Apache License 2.0. Vedi [`LICENSE`](LICENSE) e [`NOTICE`](NOTICE).
