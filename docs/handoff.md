# Ripresa da un altro computer

> Ultimo stato: 2026-12-10, branch `master`. Questo file è il punto di ingresso
> per chi riprende il lavoro su un'altra macchina.

## 1. Ottenere il codice

```bash
git clone https://github.com/buzzqw/NotePadPQv2.git
cd NotePadPQv2
git log -1 --oneline          # deve essere l'ultimo commit su master
```

## 2. Build di OxiPad (Rust puro)

```bash
cargo build --release -p oxi-desktop
./target/release/oxipad                    # GUI
DISPLAY=:99 ./target/release/oxipad file.tex
```

Requisiti: toolchain Rust recente (edition 2024), librerie X11/Wayland per iced.
Su Linux servono anche i pacchetti elencati in `.github/workflows/tests.yml`
(`libxkbcommon`, `libxcb-*`, fontconfig, ...). Il binario **non usa Python**.

Configurazione isolata per prove:

```bash
OXIPAD_HOME=/tmp/oxipad-home ./target/release/oxipad
# settings in $OXIPAD_HOME/config/settings.toml
# sessione in $OXIPAD_HOME/data/session.json
# plugin in $OXIPAD_HOME/data/plugins/
```

## 3. Test Rust

```bash
cargo test --release                       # build predefinita: solo Rust
cargo test --release -p oxi-desktop        # GUI + logica desktop
cargo clippy --workspace --all-targets -- -D warnings
```

`cargo test --release` non compila i crate `*-py`: sono opt-in per l'oracolo.

## 4. Oracolo Python (solo se serve la parità 2.3.0)

```bash
tools/install_native.sh                    # build workspace + copia moduli in core/
QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/          # 1767 pass
PQ_DISABLE_NATIVE=1 QT_QPA_PLATFORM=offscreen python3 -m pytest -q tests/  # 991 pass
```

Dipendenze in `requirements.txt`, configurazione in `pytest.ini`. Il packaging
Python (wheel, setup.py, AppImage/deb/Flatpak, installer Windows) è stato
rimosso: non c'è nulla da installare con `pip install -e .`.

## 5. CI GitHub

Le Actions sono **disattivate** su richiesta del maintainer fino a fine mese
(minuti esauriti):

```bash
gh workflow list --all                 # tests -> disabled_manually
gh api repos/buzzqw/NotePadPQv2/actions/permissions   # enabled=false
```

Per riattivare dopo il 2026-12-31:

```bash
gh api -X PUT repos/buzzqw/NotePadPQv2/actions/permissions -F enabled=true
gh workflow enable tests.yml
```

## 6. Cosa è già fatto

- Kernel Rust: LaTeX (lexer/parser/indice/structure/labels/checker), regex,
  BibTeX, encoding, crypto, CWL, build, search, syntax (12 lingue), text buffer.
- OxiPad: editor canvas, highlight visibile (LaTeX/codice/Markdown), find/replace,
  pannelli file/outline/build/terminale/preview/clipboard/dati, sessione,
  impostazioni, PDF (hayro), splitter, albero file.
- Plugin Rust: text tools, encrypt, Git, hex, compare, formatter, REST, websearch,
  LanguageTool, database (Limbo), FTP, rich text, AI, spreadsheet CSV.
- Import ODT→Markdown, XLS/XLSX/ODS→valori CSV; salvataggio solo `.md`/`.csv`
  con avviso di perdita del formato originale.

## 7. Prossimi passi consigliati

1. Verifica P2 reale nel binario (timestamp del frame, non proxy).
   (Selettore lingua per file senza estensione: fatto con `Ctrl+Alt+L` e statusbar cliccabile.)
2. ~~Filtri glob/esclusi in Find in Files e sostituzione per file~~ (fatto: campi Filtro/Escludi nel pannello Find).
3. ~~SyncTeX sorgente↔PDF~~ (fatto: `oxi-synctex`, pulsanti `TeX→PDF`/`PDF→TeX`).
   (Albero di progetto con inclusi LaTeX evidenziati: fatto nel file browser.)
4. ~~Minimap, profili build, menu, Typst base e SyncTeX inverso~~ (fatti); **word wrap** resta da collegare al renderer (serve il modello righe visuali).
5. Client LSP persistente (oggi one-shot) e completion/hover più ricchi.
   (Salvataggio con nome/filtro dal pannello Data: fatto con `Salva come…` CSV/TSV.)
6. ABI 2 plugin per `fs/net/process` con sandbox; pannelli plugin dichiarativi.
7. Migrazione dei test-oracolo a fixture Rust, poi rimozione dei crate `*-py`,
   del Python e degli ultimi residui di packaging.
8. Windows/macOS: build e test del binario iced.

## 8. Punti aperti / limiti noti

- `oxi-syntect` è uno spike misurato: 6/12 lingue, 10–130 ms su 8 KB; **non**
  è un backend attivo. Vedi `docs/bench/syntect.md`.
- Pygments non è un runtime: le tabelle sono fixture esportate; l'oracolo Python
  resta solo per i test.
- `oxi-session::Workspace` schema 1; i buffer non salvati sono inclusi.
- GitHub Actions disattivate: non aspettarti check automatici fino a riattivazione.
