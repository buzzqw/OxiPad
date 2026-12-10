# Analisi per la UI desktop (`oxi-ui-model` + spike `oxi-desktop`)

> **Aggiornamento 2026-12-09 — toolkit cambiato a iced 0.14.0 (ADR-0007).**
> Le parti che citano gpui-kit/GPUI restano come analisi storica e per il
> contratto `oxi-ui-model`, ma il frontend da costruire usa iced. Motivo:
> `gpui-pre` richiede nightly/`DropGuard` instabile ed è pre-rilascio; benchmark
> in `docs/bench/ui-frameworks.md`. `oxi-ui-model` è indipendente dal toolkit.

> Prodotta da un sub-agente in sola lettura il 2026-12-09. Nessun codice, test
> o altro documento modificato; nessun test eseguito; nessun accesso di rete.
> Fonti: `AGENTS.md`, `docs/{stato,requisiti,decisioni,percorso,architettura,divergenze}.md`,
> `docs/adr/0006-desktop-gpui-kit.md`, `docs/analisi/syntax-highlight.md`,
> `docs/ledger.toml`, `ui/{tab_manager,statusbar,command_palette,keybinding,tab_switcher,main_window,main_window_parts}.py`,
> `core/{file_manager,lazy_loader}.py`, `config/themes.py`,
> `editor/{editor_widget,lexers}.py`, i test elencati al §1.8, e il sorgente di
> `gpui-pre` 0.3.16 presente nella cache cargo locale
> (`~/.cargo/registry/src/*/gpui-pre-0.3.16`). **`gpui-kit` 0.13.0 non è in
> cache**: tutto ciò che lo riguarda qui sotto è da verificare sul lockfile reale.

---

## 0. Sintesi in cinque righe

1. Il primo spike copre: apri file (UTF-8), tab con MRU e chiusura con conferma,
   editor con highlight LaTeX + 9 lingue `oxi-syntax`, statusbar, palette comandi,
   tema built-in in sola lettura. Niente salvataggio di impostazioni né di sessione (D-01).
2. `oxi-ui-model` è un crate Rust puro, sincrono, senza GPUI né PyO3: `apply(Command)
   -> Vec<Event>` + `snapshot() -> Arc<Snapshot>` con contatori di versione per sezione.
3. `oxi-desktop` disegna lo snapshot con GPUI; i componenti gpui-kit servono per il
   contorno (tab, liste, palette, statusbar), **non** per l'editor (vedi rischio R3).
4. P2 si misura in due livelli: L1 evento→frame costruito (automatico, nel binario),
   L2 evento→pixel (esterno, manuale). GPUI 0.3.16 non espone il timestamp di present.
5. Servono 7 decisioni del maintainer (§5.3), nessuna bloccante per le unità U1–U4.

---

## 1. Censimento delle funzioni UI della 2.3.0 per il primo spike

Legenda colonna "Spike": **S** = nel primo spike; **P** = parziale (sottoinsieme
dichiarato); **F** = fuori (vedi §4.2).

### 1.1 Apertura file

| Funzione | Riferimento Python | Comportamento da replicare | Spike |
|---|---|---|---|
| Apri file (dialog) | `ui/main_window.py:2834` `action_open`, scorciatoia `Ctrl+O` (`:1273`) | dialog nativo → `open_files` | S (dialog nativo GPUI `prompt_for_paths`, da verificare) |
| `open_files(paths)` | `ui/main_window.py:2913-2984` | salta i non-file; intercetta spreadsheet/richtext/PDF (plugin); se il path è già aperto **attiva quel tab** invece di duplicarlo (`find_tab`, `:2964`); altrimenti `new_tab(path)` + caricamento asincrono | P: niente intercettazione plugin (si apre come testo, che è anche il fallback Python quando il plugin non c'è) |
| Caricamento asincrono | `ui/main_window.py:2986` `_start_load_into` → `core/lazy_loader.py` (`LazyLoader`); errore → `msg.file_read_error` | il tab esiste subito, il contenuto arriva dopo | S (lettura su thread di I/O, §2.6) |
| Post-apertura | `ui/main_window.py:3009` `_after_open` | rilevamento lingua dal contenuto se l'estensione non basta (`set_lexer_by_path`), statusbar aggiornata, cursore differito di sessione | P: solo lingua da estensione; contenuto (shebang) in U8 |
| Decodifica | `core/file_manager.py:64-131` `FileManager.read`/`decode_bytes` | BOM → UTF-16/32 senza BOM → UTF-8 stretto → `chardet` → fallback list → latin-1 `replace`; etichetta visualizzata (`"UTF-8 BOM"`, `"UTF-16-LE BOM"`…) | P: BOM UTF-8 e UTF-8 stretto via `oxi-encoding::detect_bom`; ogni altro caso → evento `OpenRefused{UnsupportedEncoding}` (limite dello spike, non divergenza: lo spike non si rilascia) |
| Line ending | `editor/editor_widget.py:535-570` `LineEnding.detect`/`label` | maggioranza (già in Rust: `oxi-encoding::detect_line_ending`) | S |
| File binari | `core/file_manager.py:227` `looks_binary` (Rust: `oxi-encoding::looks_binary`) | — | S (rifiuto con evento) |

### 1.2 Tab

| Funzione | Riferimento | Comportamento | Spike |
|---|---|---|---|
| Nuovo tab | `ui/tab_manager.py:259` `new_tab`; `Ctrl+N` (`main_window.py:1264`) | titolo `tr("label.untitled")` o `path.name`; tooltip = path; diventa corrente | S |
| Titolo "modificato" | `ui/tab_manager.py:839-863` `_on_editor_modified` | prefisso `"* "` sul titolo | S |
| Cambio tab + MRU | `ui/tab_manager.py:865-886` `_on_current_changed`, `mru_widgets` | MRU: corrente in testa; tab mai attivati in coda in ordine di tab | S (lo stato MRU sta nel modello) |
| Switch MRU `Ctrl+Tab` | `ui/tab_switcher.py`, `main_window.py:7348` `_setup_tab_switcher` | popup mentre Ctrl è premuto, conferma al rilascio | F (U9); nel primo spike `Ctrl+Tab` = attiva il secondo MRU |
| Chiudi tab | `ui/tab_manager.py:700-753` `_on_close_requested`; `Ctrl+W` (`main_window.py:1308`) | se modificato: Save/Discard/Cancel (`msg.unsaved_changes`); Cancel annulla | S senza "Save" (vedi §2.4: il modello chiede conferma con un evento) |
| Ultimo tab chiuso | `ui/tab_manager.py:799-803` | con `_keep_empty_tab` crea un tab vuoto, altrimenti `last_tab_closed` | S (comportamento `_keep_empty_tab`: va verificato il default usato da `MainWindow`) |
| Chiudi altri / tutti | `ui/tab_manager.py:808-837` | sequenziale, dall'ultimo; si ferma al primo Cancel e ripristina il corrente | S |
| Drag, split, tiling, detach, clone | `ui/tab_manager.py:88-200`, `:564-663`, `:992` | — | F |

### 1.3 Editor

| Funzione | Riferimento | Spike |
|---|---|---|
| Inserimento testo, Backspace/Delete, frecce, Home/End, PgUp/PgDn, selezione con Shift | `editor/editor_widget.py` (QScintilla) | S (singolo cursore) |
| Highlight LaTeX | `editor/lexer_latex_custom.py` → `crates/oxi-latex-lexer` (`style`, `state`) | S |
| Highlight codice 9 lingue | `editor/pygments_lexer.py` → `crates/oxi-syntax` (`style_bytes`) | S per le lingue token-identiche; Haskell/Elixir/TOML e i ~25 lexer QScintilla → testo semplice |
| Numeri di riga, riga del cursore | `config/themes.py:35-53` chiavi `margin_*`, `caret_line_bg` | S |
| Undo/redo | QScintilla | F (dipende da D-03) |
| Multicursore, folding, wrap, zoom, autocompletamento, checker, minimap | vari | F |
| Find (barra) | `ui/find_replace.py` (3463 righe) | F nel primo spike; è nel gate ADR-0006 §Verifica 1, quindi è l'unità U10 |

### 1.4 Statusbar

Riferimento: `ui/statusbar.py:36-170`; alimentata da `update_from_editor` (`:82`)
e dai segnali di `EditorWidget` (`editor/editor_widget.py:613-622`:
`cursor_changed`, `encoding_changed`, `line_ending_changed`,
`selection_changed_info`, `zoom_changed`, `overwrite_changed`, `language_changed`).

| Campo | Formato Python | Spike |
|---|---|---|
| Messaggio | testo a sinistra, timeout default 3000 ms (`show_message`, `:143`) | S |
| Cursore | `f"{tr('label.line')} {line}, {tr('label.column')} {col}"`, 1-based (`get_cursor_position_1based`, `editor_widget.py:1873`) | S, con la questione dell'unità di colonna (§5.3 Q4) |
| Selezione | `(Selezione: N caratteri / M byte, K righe)` con le regole di `set_selection` (`:97-109`) | S |
| Encoding, EOL | etichette di `decode_bytes` e `LineEnding.label()` | S |
| Lingua | `editor/lexers.py:310` `get_language_name` | S |
| Insert/Overwrite | `label.insert_mode` / `label.overwrite_mode` | S (solo insert) |
| Sola lettura | `label.read_only` | S |
| Vim, zoom, obiettivo parole | `:123-169` | F |

### 1.5 Comandi e scorciatoie

| Elemento | Riferimento | Contratto osservabile |
|---|---|---|
| Registro azioni | `ui/main_window.py:1229-1253` `_act(key, shortcut, slot)` → `self._actions[key]` | ogni comando ha una **chiave stabile** (`"open"`, `"close"`, `"command_palette"`…), un'etichetta `tr("action.<key>")` e zero o più scorciatoie Qt (`"Ctrl+O"`) |
| Default e conflitti | `ui/keybinding.py:44-110` (`_SHIPPED_DEFAULT_OVERRIDES`, `_capture_default_shortcuts`) | nessuna scorciatoia di default duplicata: se due azioni la condividono, la seconda la perde |
| Scorciatoie utente | `ui/keybinding.py:395-434` (`_shortcuts_path`, `_save`, `load_and_apply_shortcuts`) | **formato utente (D-01)**: lo spike non lo legge né lo scrive |
| Comandi del primo spike | `new` `Ctrl+N`, `open` `Ctrl+O`, `close` `Ctrl+W`, `close_others`, `close_all` `Shift+Ctrl+W`, `command_palette` `Ctrl+Shift+P`, `quit` `Ctrl+Q` (`main_window.py:1264-1313`, `:1526`) + i movimenti dell'editor | S |

Nota piattaforma: Qt su macOS traduce `Ctrl` in ⌘. La keymap del desktop deve
replicarlo (in GPUI il modificatore "secondario" o una tabella per OS; da
verificare l'esistenza di `secondary-` nel parser di `Keystroke` di 0.3.16).

### 1.6 Palette comandi

Riferimento: `ui/command_palette.py:29-127`. Comportamento osservabile da
replicare (nessun test lo copre oggi):

1. Voci = tutte le azioni di `_actions` **in ordine di registrazione**, testo senza
   `&`, vuote escluse; etichetta `"<testo>    [<scorciatoia>]"` se c'è una scorciatoia.
2. Filtro = sottostringa fissa, case-insensitive, **sull'etichetta intera**
   (quindi digitare `ctrl+o` trova "Apri"): quirk da preservare o da registrare
   come divergenza B.
3. Dopo ogni filtro è selezionata la prima riga; ↑/↓ muovono senza wrap; Invio
   esegue e chiude; Esc chiude; doppio clic esegue.
4. Posizione: centrata orizzontalmente, 80 px dal bordo alto; 520 px min, 420 px max.

Nello spike: modello (stato query/selezione/risultati) in `oxi-ui-model`, disegno
con il componente lista di gpui-kit.

### 1.7 Tema

Riferimento: `config/themes.py`. `UI_KEYS` (`:35-53`, 17 chiavi), `BUILTIN_THEMES`
(`:57`, 17 temi rilevati: Dark, Light, Monokai, Nord, Dracula, Solarized, SynthWave '84
Dark/Light, One Dark, Matrix, Catppuccin Mocha, Gruvbox Dark, Tokyo Night,
GitHub Light, Ayu Dark, Plain Dark/Light — il conteggio esatto lo dà il
generatore U2), `tokens` per chiave tema, `font` (`family` None = monospace di
piattaforma, `size`). `apply_to_editor` (`:1094-1203`): le preferenze utente
`editor/font_family`/`editor/font_size` battono il font del tema; `selection_fg`
None = conserva il colore del token. `_apply_tokens_to_lexer` (`:1205`) mappa
stili lexer → chiavi tema (per Pygments: `Style::theme_key` già in
`crates/oxi-syntax/src/lib.rs:87`).

Temi utente (`<data_dir>/themes/*.json`), tema attivo e font salvati in
impostazioni sono **formati utente (D-01)**: fuori dallo spike. Lo spike usa
solo i built-in, esportati in un fixture in sola lettura.

### 1.8 Test-oracolo esistenti

| Area | Test | Cosa pinna |
|---|---|---|
| Chiusura tab | `tests/test_non_latex_reliability.py::test_close_others_requests_every_close_and_keeps_current_tab` (`:54`), `::test_close_all_closes_clean_tabs_and_stops_after_cancel` (`:63`) | ordine delle richieste, stop al Cancel, corrente preservato |
| Default editor | `::test_new_editor_uses_configured_defaults` (`:88`) | impostazioni applicate al nuovo tab (lettura settings → fuori spike, ma fissa i default) |
| EOL | `::test_line_ending_detection_uses_the_majority` (`:109`), `tests/test_pq_line_ending_native.py` | maggioranza |
| Encoding | `tests/test_persistence.py::test_bomless_utf16_and_utf32_are_detected` (`:207`), `::test_encode_text_handles_display_bom_names` (`:216`), `tests/test_pq_encoding_native.py`, `tests/test_perf_regressions.py:257,276` | rilevamento e etichette |
| Temi | `tests/test_persistence.py::test_invalid_theme_is_archived_instead_of_loaded` (`:160`), `tests/test_non_latex_ui_ux.py::test_preferences_cancel_restores_previewed_theme` (`:25`) | validazione e anteprima (fuori spike, ma vincolano il futuro) |
| Scorciatoie | `tests/test_lsp_completion.py` (`:395-419`) | default unici, override `lsp_format` = `Ctrl+Alt+Shift+F` |
| Highlight | `tests/test_pq_latex_native.py`, `tests/test_pygments_lexer.py`, `tests/test_pq_syntax_*.py` | già differenziali sui kernel |
| Digitazione | `tests/test_perf_regressions.py:67-129` (fast typing, bulk edit), `tools/bench/bench_typing.py` | una notifica per tasto; baseline P2 proxy |
| Tiling/sessione | `tests/test_tiling_view.py` (30) | fuori spike |

**Mancano** test-oracolo per: palette, statusbar (formato stringhe), MRU, titolo
`"* "`, "path già aperto → attiva". Vanno scritti **contro la 2.3.0** (pytest
offscreen, nessuna modifica al codice Python) prima di replicarli in Rust: è
l'unità U0.

---

## 2. Contratto `oxi-ui-model`

### 2.1 Principi

- Crate Rust puro: `#![forbid(unsafe_code)]`, nessuna dipendenza da GPUI, PyO3,
  async runtime. Dipende da `oxi-encoding`, `oxi-latex-lexer`, `oxi-syntax`
  (gli ultimi due dietro feature Cargo, `architettura.md` §4.7).
- API **sincrona**: `apply` e `snapshot`. Dove gira (thread UI o thread dedicato)
  lo decide il frontend (§2.6); il contratto non lo impone.
- Il frontend tiene solo stato di presentazione: scroll in pixel, hover, fuoco,
  animazioni (`architettura.md` §2).
- Nessuna stringa utente nel modello: solo chiavi i18n + argomenti (C4). Il
  frontend risolve con `i18n/*.json` (D-11: si resta sul JSON).
- Nessun formato utente: il modello non legge né scrive impostazioni, sessioni,
  temi utente, scorciatoie utente (D-01). I dati built-in arrivano da fixture
  generati dall'oracolo e incorporati (`include_str!`).
- Nessuna struttura del buffer nelle API pubbliche (D-03 aperta): lo snapshot
  espone righe e colonne, non rope né offset assoluti.
- I tipi pubblici di comando ed evento derivano `Debug, Clone, PartialEq`; serde
  **non** è nel contratto finché un formato non serve (ogni serializzazione
  persistita sarebbe un formato da decidere).

### 2.2 Identificatori e versioni

```rust
pub struct TabId(u64);            // monotono, mai riusato nella vita del processo
pub struct Revision(u64);         // per documento; +1 a ogni modifica del testo
pub struct SnapshotSeq(u64);      // +1 a ogni snapshot pubblicato
pub struct LineIx(u32);           // 0-based nel modello; la UI mostra +1
pub struct ByteCol(u32);          // colonna in byte UTF-8 dentro la riga
pub struct CommandKey(&'static str); // "open", "close", ... = chiavi di _act
pub struct MsgKey(&'static str);  // "label.untitled", "msg.unsaved_changes", ...
pub struct ThemeId(u16);          // indice nel fixture dei built-in
```

`LineIx`/`ByteCol` sono coordinate di **visualizzazione**, non la scelta di D-03:
quando esisterà `oxi-text` cambia l'implementazione, non lo snapshot.

### 2.3 Comandi (input)

```rust
pub enum Command {
    // file e tab
    NewUntitled,
    OpenPaths(Vec<PathBuf>),                 // = open_files
    DocumentLoaded(LoadResult),              // risultato dell'I/O (§2.6), mai dal frontend direttamente
    ActivateTab(TabId),
    ActivateMru(usize),                      // 1 = Ctrl+Tab nel primo spike
    CloseTab { tab: TabId, unsaved: UnsavedPolicy },
    CloseOthers { keep: TabId, unsaved: UnsavedPolicy },
    CloseAll { unsaved: UnsavedPolicy },
    // editor (sul tab attivo)
    InsertText(String),                      // anche da IME commit
    DeleteBackward, DeleteForward,
    Move { motion: Motion, extend: bool },   // Left/Right/Up/Down/LineStart/LineEnd/PageUp/PageDown/DocStart/DocEnd
    SetCursor { line: LineIx, col: ByteCol, extend: bool }, // clic
    SetViewport { tab: TabId, first: LineIx, rows: u32 },   // cosa deve contenere lo snapshot
    // palette e comandi
    Run(CommandKey),
    PaletteOpen, PaletteQuery(String), PaletteMove(i32), PaletteAccept, PaletteClose,
    // tema (solo in memoria)
    SetTheme(ThemeId),
}
pub enum UnsavedPolicy { Ask, Discard }      // "Save" arriva con il salvataggio (U11)
```

`Run(CommandKey)` è l'unico ingresso usato da keymap e palette: la keymap mappa
tasto → `CommandKey`, il modello mappa `CommandKey` → `Command`. Una chiave non
implementata nello spike produce `Event::Notice(MsgKey("…not_available"))`
invece di sparire in silenzio.

### 2.4 Eventi (output)

Gli eventi sono notifiche **una tantum**; tutto ciò che è stato sta nello snapshot.

```rust
pub enum Event {
    ConfirmClose { tabs: Vec<TabId> },       // il frontend mostra Save/Discard/Cancel e rimanda CloseTab{Discard}
    LoadRequested { tab: TabId, path: PathBuf }, // il runtime avvia l'I/O
    OpenRefused { path: PathBuf, reason: OpenError }, // NotAFile, Binary, UnsupportedEncoding, Io(kind)
    Notice { key: MsgKey, args: Vec<(&'static str, String)>, timeout_ms: u32 },
    QuitRequested,
}
```

`ConfirmClose` sostituisce il `QMessageBox` di `_on_close_requested`: il modello
resta senza UI, e "chiudi tutti" si ferma al primo annullamento come oggi
(il frontend non rimanda il comando).

### 2.5 Snapshot (stato osservabile)

```rust
pub struct Snapshot {
    pub seq: SnapshotSeq,
    pub versions: Versions,                  // invalidation per sezione
    pub tabs: Arc<[TabSummary]>,             // ordine visivo
    pub active: Option<TabId>,
    pub mru: Arc<[TabId]>,
    pub editor: Option<Arc<EditorView>>,     // solo il tab attivo, solo il viewport
    pub status: StatusView,
    pub palette: Option<Arc<PaletteView>>,
    pub theme: Arc<ThemeView>,
    pub message: Option<(MsgKey, Vec<(&'static str, String)>)>,
}
pub struct Versions { tabs: u64, text: u64, styles: u64, cursor: u64,
                      status: u64, palette: u64, theme: u64 }
pub struct TabSummary { id: TabId, title: TabTitle, tooltip: Option<PathBuf>,
                        modified: bool, loading: bool }
pub enum TabTitle { Untitled, Name(String) }        // la UI aggiunge "* " e traduce
pub struct EditorView {
    tab: TabId, revision: Revision, total_lines: u32,
    first: LineIx, lines: Vec<LineView>,             // viewport + margine
    cursor: Caret, selection: Option<(Caret, Caret)>,
}
pub struct LineView { ix: LineIx, text: Arc<str>, runs: Arc<[StyleRun]> }
pub struct StyleRun { start: ByteCol, len: u32, token: TokenKey }  // runs adiacenti uguali fusi
pub struct StatusView { line_1: u32, col_1: u32, selection: Option<SelInfo>,
                        encoding: String, eol: Eol, language: Option<String>,
                        overwrite: bool, read_only: bool }
pub struct PaletteView { query: String, items: Vec<PaletteItem>, selected: Option<usize> }
pub struct PaletteItem { key: CommandKey, shortcut: Option<String> }  // etichetta = tr + shortcut, nel frontend
pub struct ThemeView { id: ThemeId, dark: bool, ui: [Option<Rgba>; 17],
                       tokens: Vec<TokenStyle>, font_size: f32 }
```

Regole di invalidazione:

1. Ogni sezione ha un contatore; il frontend ridisegna o ricalcola il layout solo
   delle sezioni cambiate (in GPUI: un `Entity` per sezione e `cx.notify()` mirato).
2. `text` cambia con `Revision`; `styles` può cambiare **senza** `text` (restyle
   differito dopo un edit che apre un ambiente o un commento multiriga).
3. Righe e run sono `Arc`: uno snapshot nuovo riusa le righe non toccate; il
   costo di uno snapshot è O(righe del viewport), mai O(documento) (P3, P8c).
4. Uno snapshot è immutabile e `Send + Sync`. Un risultato calcolato su una
   `Revision` vecchia si scarta (`decisioni.md` D-03 punto 4).

Mappa degli stili: il modello traduce gli ID dei lexer in `TokenKey` (chiave
tema interned: `default`, `keyword`, `command`, `math`…) usando
`Style::theme_key` per `oxi-syntax` e la mappa di `config/themes.py:1205`
(`_apply_tokens_to_lexer`) per il LaTeX, esportata dall'oracolo. Il frontend non
conosce gli ID numerici dei lexer.

### 2.6 Confine thread

```
 thread UI (GPUI)                         thread I/O (std::thread)
 ─────────────────                        ────────────────────────
 key/IME/mouse ─► keymap ─► Command
                     Model::apply ──Event::LoadRequested──► read + oxi-encoding
                     Model::snapshot()                      │
 Entity::notify ◄── Arc<Snapshot>   ◄── Command::DocumentLoaded(LoadResult)
```

- Primo spike: `Model` **sul thread UI**. L'edit di un carattere + restyle della
  finestra costa < 1 ms (P5 incrementale), quindi un canale aggiungerebbe solo
  latenza e non determinismo. Lettura file e decodifica stanno su un thread di
  I/O (non blocca il thread chiamante, gate G1).
- Il restyle di un documento grande (primo highlight di 3 MB: ~10 ms) si fa per
  finestra di viewport; quello completo, se serve, va su un worker che produce
  run per `Revision` e rientra come comando. Da introdurre solo se L1 lo chiede.
- Spostare `Model` su un thread dedicato resta possibile senza cambiare il
  contratto: tipi `Send`, snapshot in `Arc`. È una decisione reversibile.

### 2.7 Cosa il contratto non impegna

Nessun formato su disco; nessuna struttura del buffer; nessun undo; nessuna API
plugin (D-02); nessuna gerarchia di pannelli. Il fixture dei built-in (temi,
azioni, scorciatoie di default, mappa stili LaTeX) è dato generato, rigenerabile
dall'oracolo, non un formato utente.

---

## 3. Piano dello spike `crates/oxi-desktop`

### 3.1 Dipendenze Rust

- `gpui-kit = "=0.13.0"` e la versione di GPUI che si porta dietro, pinnate
  esatte (`ADR-0006` §Decisione 4). In `gpui-pre` 0.3.16 il crate core **non
  contiene i backend di piattaforma** (`src/platform/` ha solo tastiera, menu e
  il backend di test): il backend vive in un crate separato (`gpui_platform` nel
  README, nome pubblicato da verificare nel `Cargo.toml` di gpui-kit). Va pinnato
  anch'esso.
- `oxi-ui-model` (path). Nient'altro del workspace: `oxi-desktop` non parla con i
  crate di dominio (`ADR-0006` §Decisione 3).
- `oxi-desktop` resta **fuori dal workspace di default** (`default-members`) o in
  un workspace separato, finché la build della matrice non è verde: la CI dei
  kernel e `tools/build_wheel.py` non devono pagare GPUI.

### 3.2 Dipendenze di sistema

Lista di partenza, **da confermare con la prima build reale** (la fonte di verità
è lo script di setup di Zed per la revisione `344bcda`, citata in
`package.metadata.gpui-pre`):

| OS | Build | Runtime |
|---|---|---|
| Linux (Debian/Ubuntu) | `pkg-config`, `clang` o `gcc`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`, `libxcb1-dev`, `libfontconfig-dev`, `libfreetype-dev`; eventualmente `libvulkan-dev` | driver Vulkan (`libvulkan1` + `mesa-vulkan-drivers` o proprietario); compositor Wayland o server X11 |
| Windows 10/11 | MSVC Build Tools, Windows SDK (compilatore HLSL `fxc` e `rc.exe`: la feature di default `windows-manifest` usa `embed-resource`) | DirectX 11 (o quello richiesto dal renderer della revisione) |
| macOS 12+ | **Xcode completo**, non solo i Command Line Tools: gli shader Metal si compilano in build (`README.md` di gpui-pre, §Dependencies) | Metal (qualsiasi Mac supportato da macOS 12) |

### 3.3 Rischi di compilazione

| # | Rischio | Mitigazione |
|---|---|---|
| B1 | MSRV: `gpui-pre` è edition 2024 e chiede "l'ultima stable"; il workspace dichiara `rust-version = "1.85"` | `rust-version` proprio per `oxi-desktop` + `rust-toolchain.toml` locale al crate; non alzare il MSRV dei kernel |
| B2 | Pin esatti di decine di crate `gpui-pre-*` (`=0.3.16`): un `cargo update` rompe la build | lockfile committato per `oxi-desktop`; aggiornamenti come commit dedicati |
| B3 | Albero di dipendenze pesante: `image` con 15 decoder, `resvg`, `icu_segmenter` con dati compilati, `accesskit`, `http_client` obbligatorio | misurare binario (P10 base < 15 MB) e tempo di build alla U3; capire se `http_client` tira dentro TLS |
| B4 | Rete: in questo ambiente cargo richiede `CARGO_HTTP_CAINFO` (`docs/stato.md`) | stessa variabile; vendoring se la CI la richiede |
| B5 | Linux headless/VM senza Vulkan: il renderer non parte o va in software | gli unit test usano `TestAppContext` (feature `test-support`) senza GPU; le misure L1/L2 solo su macchine `REF-*` |
| B6 | Licenze transitive non verificate (`ADR-0006`) | `cargo-deny` con l'allowlist di `architettura.md` §4.8 sul lockfile reale, prima del merge di U3 |
| B7 | Feature opzionali con dipendenze inattese (`hot-reload` → dioxus/subsecond, `screen-capture` → scap) | non abilitarle; verificare che gpui-kit non le attivi |

### 3.4 Struttura minima

```
crates/oxi-ui-model/            # Rust puro, testato senza GPU
  src/lib.rs                   # Model, apply, snapshot
  src/command.rs  event.rs  snapshot.rs
  src/tabs.rs                  # ordine, MRU, chiusura con conferma
  src/doc.rs                   # testo PROVVISORIO (Vec<String> per righe), privato: sostituito da oxi-text
  src/style.rs                 # lexer -> TokenKey, restyle per finestra
  src/palette.rs  keymap.rs    # CommandKey, filtro palette, tabella default
  src/theme.rs                 # built-in dal fixture
  data/                        # fixture generati (include_str!)
crates/oxi-desktop/
  src/main.rs                  # Application, finestra, P1 (main -> primo frame)
  src/app_view.rs              # root view: tab bar + editor + statusbar + palette overlay
  src/editor_element.rs        # Element GPUI che disegna EditorView (righe + run + caret)
  src/keymap.rs                # actions!() GPUI -> Command::Run(CommandKey); tabella per OS
  src/input.rs                 # EntityInputHandler (IME) -> InsertText
  src/i18n.rs                  # risoluzione MsgKey da i18n/*.json
  src/latency.rs               # strumentazione P2 (feature "latency")
tools/oracle/gen_ui_tables.py  # azioni, scorciatoie, temi, mappa stili LaTeX -> fixture
```

Collegamento al modello: un `Entity<ModelHost>` possiede `Model`; ogni handler
GPUI traduce l'input in `Command`, chiama `apply`, gestisce gli eventi (dialog,
spawn dell'I/O con `background_spawn`), prende `snapshot()` e notifica le view
le cui `Versions` sono cambiate. L'editor è un `Element` scritto da noi
(GPUI basso livello), non l'input/editor di gpui-kit (R3).

### 3.5 Misura P2 (tasto → pixel)

Il requisito (`requisiti.md` P2) chiede il timestamp nel gestore evento e nel
present. In `gpui-pre` 0.3.16 non c'è un callback di present: c'è
`on_next_frame` (`src/app/context.rs:283`), che scatta al frame successivo.

| Livello | T0 | T1 | Dove | Uso |
|---|---|---|---|---|
| **L1** | `Instant::now()` nel gestore tasto/IME, prima di `apply` | `on_next_frame` del frame che contiene la `Revision` (il frontend associa `Revision` → T0) | binario, feature `latency`; istogramma p50/p99/max su stderr o file | regressioni, CI su macchina con GPU |
| **L1-headless** | come L1 | fine `apply` + `snapshot` + layout in `TestAppContext` | `cargo test` | regressioni del modello senza GPU; **non** vale come P2 |
| **L2** | iniezione dal sistema (`ydotool`/`xdotool` su Linux, `SendInput` su Windows) | cambio dei pixel catturato da fuori (metodo tipo Typometer) o hook di present | macchine `REF-*`, manuale | la misura P2 vera |

Hook di present nativi (Wayland `wp_presentation`, DXGI frame statistics,
`MTLDrawable` presented handler) richiederebbero di toccare il backend GPUI:
vietato senza fork (ADR-0006, pin esatto e niente patch). È una domanda al
maintainer (Q6).

Protocollo, confrontabile con `tools/bench/bench_typing.py`: stesso LaTeX da
1 MB, 500 tasti, stessa sequenza, cursore a metà documento, finestra 1920×1080,
build release; si registrano macchina, OS, driver, compositor.

P1 si misura con lo stesso meccanismo: `main()` → primo `on_next_frame`.

---

## 4. Ordine di lavoro

### 4.1 Unità verificabili

| # | Unità | Verifica |
|---|---|---|
| U0 | Test-oracolo mancanti sulla 2.3.0: palette (ordine, etichette, filtro su `ctrl+o`, selezione), statusbar (stringhe cursore/selezione con caratteri multibyte), titolo `"* "`, MRU, "già aperto → attiva" | pytest offscreen verdi sulla 2.3.0, codice Python invariato |
| U1 | `oxi-ui-model`: tab, MRU, chiusura con `ConfirmClose`, close others/all | unit test Rust che replicano U0 e `test_non_latex_reliability.py:54,63` |
| U2 | `tools/oracle/gen_ui_tables.py` + fixture: azioni in ordine, scorciatoie di default dopo `_capture_default_shortcuts`, temi built-in, mappa stili LaTeX → chiave tema | il generatore fallisce su scorciatoie duplicate; fixture stabili a rigenerazione |
| U3 | `oxi-desktop` "hello window" con gpui-kit pinnato: finestra vuota + tema | build Linux verde; `cargo-deny` verde; binario e tempo di build misurati (B3) |
| U4 | Apertura file: `OpenPaths` → I/O → `DocumentLoaded`; rifiuti con evento | test Rust su UTF-8, BOM, binario, UTF-16 (rifiuto); etichette == `decode_bytes` |
| U5 | `EditorElement` in sola lettura: righe, numeri, riga cursore, highlight LaTeX e `oxi-syntax`, scroll con `SetViewport` | run dello snapshot == `oxi-latex-lexer::style`/`oxi-syntax::style_bytes` sullo stesso testo; prova visiva su `OBSSv2.tex` |
| U6 | Editing a cursore singolo + restyle a finestra + statusbar | differenziale: stessa sequenza di tasti nella 2.3.0 (offscreen) e nel modello → stesso testo, stesso cursore, stessa stringa di statusbar |
| U7 | Keymap + palette | ordine/filtro/selezione == U0; tabella per OS (`Ctrl`→⌘ su macOS) |
| U8 | Misura L1 di P2 e P1 | numeri registrati in `docs/stato.md`, confronto col proxy (p99 9,42 ms) |
| U9 | Popup `Ctrl+Tab` MRU, rilevamento lingua dal contenuto | come U0 |
| U10 | Find (barra) sul kernel `oxi-regex::python_compat` | gate ADR-0006 §Verifica 1; test di `ui/find_replace.py` come oracolo |
| U11 | Salvataggio documento (atomico, UTF-8 + EOL conservato) | S7 (kill a offset casuali), S9; richiede le domande Q2/Q3 |

U0–U2 non toccano GPUI e si possono fare subito. U3 è il punto in cui si scopre
il costo reale della toolchain: va fatto presto, in parallelo a U1.

### 4.2 Fuori dal primo spike

Undo/redo e multicursore (D-03); salvataggio (U11, dopo le domande); impostazioni,
sessione, recenti, temi e scorciatoie utente (D-01); tiling, split, drag dei tab;
pannelli (build, terminale, file browser, outline LaTeX, preview, PDF); plugin
(D-02); autocompletamento, checker, LSP, vim; menu nativi; encoding non UTF-8
(D-15); i ~25 lexer QScintilla e Haskell/Elixir/TOML; WASM; accessibilità
oltre a quanto GPUI/accesskit dà gratis (va però **provata** prima di G3, A1–A4).

---

## 5. Rischi, licenze, domande

### 5.1 Rischi

| # | Rischio | Impatto | Mitigazione |
|---|---|---|---|
| R1 | API GPUI instabile tra snapshot | riscritture del frontend | pin esatto; frontend sottile; tutta la logica in `oxi-ui-model` |
| R2 | P2 non misurabile al present senza toccare il backend | P2 dichiarato solo come L1 | L2 esterno; decisione Q6 |
| R3 | L'editor di gpui-kit porta un proprio buffer e un proprio highlight (nelle versioni di `gpui-component` note: rope + tree-sitter, runtime C) | doppio modello del testo, highlight diverso da `oxi-syntax` (D-16), "Rust puro" violato | editor come `Element` nostro; verificare con `cargo tree` se tree-sitter entra comunque come dipendenza di gpui-kit e se è dietro feature |
| R4 | IME CJK e accessibilità non provati sul nostro elemento custom | gate D-04 punti 2–3 falliti tardi | `EntityInputHandler` da U6, prova IME su Wayland/Windows prima di U10 |
| R5 | Testo provvisorio in `doc.rs` usato più a lungo del previsto | debito su P3/P4 | privato al crate; nessun tipo esposto; sostituzione con `oxi-text` come prerequisito di G1 |
| R6 | Colonna statusbar: QScintilla la conta in byte o caratteri? | stringa diversa con testo non ASCII | test U0 con `è€` sulla riga |
| R7 | Driver Vulkan su `REF-OLD` o VM | app non avviabile o lenta | rilevare e segnalare; misurare su `REF-OLD` presto |
| R8 | Binario e RAM (P8 < 35 MB, P10 < 15 MB) con l'albero di GPUI | requisiti `MUST` a rischio | misurare alla U3, prima di investire |

### 5.2 Licenze

- `gpui-kit` 0.13.0, `gpui-pre` 0.3.16: Apache-2.0 (ADR-0006; per `gpui-pre`
  confermato anche nel `Cargo.toml` in cache). Il crate di piattaforma e i
  `gpui-pre-*` vanno verificati uno per uno con `cargo-deny`.
- Font: se lo spike incorpora un font monospace, la sua licenza (OFL è fuori
  dall'allowlist di `architettura.md` §4.8 come licenza di *codice*, ma è la
  norma per i font) va decisa esplicitamente. Alternativa: solo font di sistema,
  come fa oggi `get_preferred_monospace_font`.
- Fixture generati da `config/themes.py` e dalle tabelle azioni: codice del
  progetto, stessa licenza Apache-2.0; nessuna attribuzione esterna.
- Icone di `icons/`: da verificare prima di incorporarle (non usate nello spike).

### 5.3 Domande per il maintainer

| # | Domanda | Perché serve | Raccomandazione |
|---|---|---|---|
| Q1 | Il desktop può avere la propria toolchain (MSRV più alto, workspace separato o fuori da `default-members`)? | B1, B2, e non rallentare kernel e wheel | sì, `oxi-desktop` isolato |
| Q2 | Lo spike può **salvare documenti** prima di D-03/`oxi-text`? | U11, rischio di perdita dati (S7, S9) | solo UTF-8/BOM UTF-8, scrittura atomica, dopo U6 |
| Q3 | Lo spike legge le impostazioni 2.x in sola lettura (font, tema attivo) via `oxi-config`? | resa fedele senza scrivere nulla | sì, sola lettura; la scrittura resta bloccata da D-01 |
| Q4 | Il filtro della palette sull'etichetta con scorciatoia (quirk) si conserva? | parità vs comportamento migliore (nota 2 di `AGENTS.md`) | conservare; eventuale fuzzy match come divergenza A |
| Q5 | Testo provvisorio nel modello o anticipare `oxi-text` (D-03)? | R5 | provvisorio privato per lo spike, D-03 prima di G1 |
| Q6 | P2 si può dichiarare con L1 + L2 esterno, o serve l'hook di present (fork/patch di GPUI)? | R2, regola anti-inganno di `requisiti.md` §2 | L1 in CI + L2 esterno su `REF-*`; nessun fork per ora |
| Q7 | Font: solo di sistema, o se ne incorpora uno (e con quale licenza)? | §5.2, resa identica tra OS | solo di sistema nello spike |

Divergenze candidate da registrare in `docs/divergenze.md` quando si
implementano: rifiuto dei file non UTF-8 (solo spike, non rilasciabile);
eventuale cambio del filtro palette (Q4); `ActivateMru(1)` al posto del popup
`Ctrl+Tab` finché non c'è U9.

---

## Nota del maintainer (2026-12-09)

L'interfaccia del prodotto originale (NotePadPQ 2.3.0) era, a suo giudizio,
**buona**. Non è un requisito replicarla pixel per pixel: se una scelta
migliore serve il prodotto, si può cambiare. Le modifiche sostanziali vanno
però presentate e riviste **insieme al maintainer** dopo il primo spike, non
decise in autonomia.
