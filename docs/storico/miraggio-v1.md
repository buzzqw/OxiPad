# Progetto MIRAGGIO
### Piano di riscrittura di NotePadPQ in linguaggio nativo, con risorse illimitate

> *"Un editor. Ogni linguaggio. Ogni flusso di lavoro."* Stessa promessa,
> ma con un binario di pochi MB che si avvia in meno di 100 ms e funziona
> ovunque: desktop, terminale, browser, ARM, RISC-V.

---

## 0. Sintesi

| Decisione | Scelta |
|---|---|
| **Linguaggio** | **Rust** (Go scartato: vedi §2) |
| **Architettura** | Un *core* senza UI e più *frontend* sottili: desktop GPU, TUI, Web/WASM |
| **UI desktop** | Toolkit proprio su `wgpu` + `winit` + `parley` + `accesskit` (fork controllato di GPUI come base di partenza) |
| **Buffer di testo** | Albero B+ (sum-tree / rope) con file originale in `mmap` → file da più GB senza "modalità paginata" |
| **Sintassi** | `tree-sitter` incrementale + grammatiche TextMate (`syntect`) di riserva + lexer LaTeX dedicato (porting di `native/latex_native.cpp`) |
| **Plugin** | WebAssembly Component Model (`wasmtime`) con interfacce WIT + plugin fuori processo via JSON-RPC |
| **Obiettivi misurabili** | Avvio a freddo < 80 ms · RAM a vuoto < 35 MB · input-to-photon < 8 ms · binario base < 15 MB |
| **Durata stimata** | 30 mesi alla parità completa, 12 mesi a un MVP "daily-driver" |
| **Squadra ideale** | 18–24 persone a regime (vedi §12) |

---

## 1. Punto di partenza: cosa c'è oggi

Inventario fatto sul repository (v2.3.0):

| Area | Moduli principali | Righe circa |
|---|---|---|
| Finestra principale / UI | `ui/main_window.py` (7.5k), `preview_panel`, `find_replace`, `split_view`, `tab_manager`, `preferences`, `language_toolbar`… | ~45k |
| Editor | `editor_widget` (4.1k), `autocomplete` (3k), `latex_support`, `latex_tooltips`, `lexers`, `vim_mode`, `multicursor`, `snippets`, `spellcheck`, `lsp_client`, `cwl` (73 file CWL) | ~22k |
| Core | `build_manager` (2.4k), `latex_*` (parser, index, checks, labels, citations, toolchain, quickfixes…), `session`, `lazy_loader`, `git_framework`, `text_search`, `safe_regex` | ~20k |
| Plugin (19) | AI (3.2k), REST client (3.3k), search results, FTP/SFTP, Git, compare, LanguageTool, code formatter, encrypt, DB, spreadsheet, richtext, PDF, hex, clipboard history, websearch | ~22k |
| Pannelli dati | `db_widget` (3k), `spreadsheet_widget` (2.6k), `richtext_widget`, `pdf_viewer_widget`, `json_xml_panel` | ~10k |
| Nativo | `native/latex_native.cpp`, `native/code_native.cpp` + tabelle generate | C++ |
| Test | 82 file, 804 test | — |
| i18n | 6 lingue (it, en, de, es, fr, pl), 2064 chiavi | — |

**Dipendenze critiche da sostituire:** PyQt6, QScintilla, QtWebEngine (anteprima,
PDF, terminale, richtext), Pygments, chardet, markdown/docutils, pyspellchecker/spylls,
PyMuPDF, openpyxl/xlrd/odfpy, mammoth/htmldocx/pypandoc, psycopg2/mysql/oracledb,
paramiko, cryptography, requests, PyGithub/python-gitlab, keyring, psutil.

**Colli di bottiglia strutturali da risolvere (e non da riprodurre):**
1. QtWebEngine pesa da solo 150–300 MB di RAM ed è il motivo principale del consumo.
2. Il GIL e l'interprete Python obbligano a usare acceleratori C++ e caricamento lazy.
3. La "modalità paginata" per file ≥ 200 MB è una scelta forzata: una buona struttura dati la rende superflua.
4. La distribuzione (PyInstaller, AppImage, Flatpak) è pesante: 150–400 MB per pacchetto.

---

## 2. Rust o Go? La scelta

| Criterio | Rust | Go | Peso |
|---|---|---|---|
| Latenza (nessuna pausa GC durante la digitazione) | ★★★★★ | ★★★☆☆ | Alto |
| RAM a riposo | ★★★★★ (nessun runtime) | ★★★☆☆ (runtime + GC, heap ×2) | Alto |
| Ecosistema per editor (tree-sitter, rope, terminale, LSP, regex, grep) | ★★★★★ (Zed, Helix, Lapce, Alacritty, ripgrep, WezTerm) | ★★☆☆☆ | Molto alto |
| GUI nativa accelerata via GPU | ★★★★☆ (wgpu, GPUI, Xilem, iced, Slint) | ★★☆☆☆ (Fyne, Gio) | Molto alto |
| Target WASM / browser | ★★★★★ | ★★★☆☆ (binari WASM grandi) | Medio |
| Embedded / ARM / RISC-V / Android / iOS | ★★★★★ | ★★★★☆ | Medio |
| Cross-compilazione semplice | ★★★★☆ (`cargo-zigbuild`, `cross`) | ★★★★★ | Medio |
| FFI con C/C++ (pdfium, tree-sitter, hunspell) | ★★★★★ costo zero | ★★★☆☆ cgo rompe la cross-compilazione | Alto |
| Plugin sandbox (wasmtime è scritto in Rust) | ★★★★★ | ★★★☆☆ (wazero) | Alto |
| Curva di apprendimento / velocità di sviluppo | ★★★☆☆ | ★★★★★ | Basso (risorse illimitate) |

**Verdetto: Rust.** Con risorse illimitate l'unico vero vantaggio di Go
(sviluppo più rapido) perde peso, mentre su tutti e quattro gli obiettivi
dichiarati (portabilità, leggerezza, velocità, completezza) Rust vince o
pareggia. Go resta un'opzione **solo** per strumenti accessori (es. un server
di sincronizzazione), mai per il core.

---

## 3. Principi di architettura

1. **Core senza UI.** Tutta la logica (buffer, sintassi, LaTeX, build, LSP, git, sessioni) vive in crate che non sanno nulla di pixel. Requisito: `cargo test` del core senza display.
2. **Frontend sottili e intercambiabili.** Il core espone un *view model* (righe visibili, span di stile, cursori, decorazioni, pannelli) e riceve *comandi*. Desktop, TUI e Web sono tre implementazioni dello stesso contratto.
3. **Zero costo per ciò che non usi.** Ogni funzione pesante (PDF, DB, spreadsheet, AI) è una *feature* Cargo **e** un modulo caricato su richiesta. L'avvio non ne paga il costo.
4. **Mai bloccare il thread UI.** Il thread UI fa solo layout e rendering. Parsing, ricerca, indicizzazione, I/O e rete girano su un pool di lavoro (`rayon` per CPU, `tokio` per I/O) con cancellazione cooperativa.
5. **Dati immutabili e snapshot.** Il buffer è persistente (strutture condivise copy-on-write): ogni analisi lavora su uno snapshot coerente senza lock, come fa oggi il "debounced analysis snapshot" LaTeX, ma per tutto.
6. **Nessuna WebView obbligatoria.** La WebView di sistema (`wry`) è *opzionale* e caricata solo per HTML arbitrario e Mermaid. Tutto il resto è renderizzato nativamente.
7. **Compatibilità dei dati.** Sessioni, impostazioni, profili di build, snippet, CWL, template, file cifrati e traduzioni vengono importati automaticamente dalla versione Python.

### Diagramma dei livelli

```
┌───────────────────────────────────────────────────────────────────────┐
│ Frontend:  oxi-desktop (wgpu)  │  oxi-tui (ratatui)  │  oxi-web (WASM)    │
├───────────────────────────────────────────────────────────────────────┤
│ oxi-ui-model: view model, comandi, keymap, temi, layout tiling         │
├───────────────────────────────────────────────────────────────────────┤
│ Servizi: workspace · sessioni · build · terminale · lsp · git · ai    │
│          search · preview · pdf · spreadsheet · db · remote · plugin  │
├───────────────────────────────────────────────────────────────────────┤
│ Motore: oxi-text (rope + undo) · oxi-syntax · oxi-latex · oxi-encoding    │
├───────────────────────────────────────────────────────────────────────┤
│ oxi-platform: fs, watch, pty, clipboard, keyring, IPC single-instance  │
└───────────────────────────────────────────────────────────────────────┘
```

---

## 4. Workspace Cargo: mappa dei crate

Ogni modulo Python ha una destinazione precisa. Nessuna funzione resta senza casa.

### 4.1 Motore

| Crate | Sostituisce | Tecnologia |
|---|---|---|
| `oxi-text` | QScintilla buffer, `text_access`, `line_operations`, `multicursor`, `macro` | Sum-tree/rope proprio (modello Zed) con indici per righe, UTF-16, grafemi; buffer originale in `mmap`; albero di undo con branch; multi-selezione nativa |
| `oxi-encoding` | `chardet`, gestione encoding/EOL | `encoding_rs` + `chardetng`, rilevamento BOM/EOL, salvataggio in streaming |
| `oxi-syntax` | `lexers.py`, `pygments_lexer.py`, `native/code_native.cpp`, `folding.py` | `tree-sitter` incrementale (40+ grammatiche), query di highlight/fold/indent/textobject; `syntect` per i linguaggi senza grammatica; evidenziazione solo della regione visibile |
| `oxi-latex-lexer` | `lexer_latex_custom.py`, `native/latex_native.cpp` | Porting diretto del lexer C++ in Rust + tabelle comandi generate da `build.rs` (stessa garanzia "non possono divergere") |
| `oxi-regex` | `safe_regex.py`, `text_search.py` | `regex` (DFA, tempo lineare) + `fancy-regex` per lookaround/backreference; livello di compatibilità con la sintassi Python `re` (`\1`, `(?P<nome>)`, `\g<1>`) e timeout |
| `oxi-search` | `find_replace`, `search_results_plugin`, ricerca su disco | `grep-searcher` + `ignore` (motore di ripgrep), ricerca parallela, rimpiazzo transazionale con anteprima |

### 4.2 LaTeX (il cuore distintivo: priorità massima)

| Crate | Sostituisce |
|---|---|
| `oxi-latex` | `latex_parser`, `latex_tokenizer`, `latex_structure`, `latex_labels`, `latex_references`, `latex_citations`, `latex_index`, `latex_project`, `latex_checks`, `latex_lint`, `latex_quickfixes`, `latex_math`, `latex_text`, `latex_artifacts`, `latex_commands` |
| `oxi-bibtex` | `bibtex_parser`, `bibtex_format`, `latex_bib_metadata`, `bibtex_wizard` (logica) |
| `oxi-cwl` | `editor/cwl.py` + 73 file `.cwl` (incorporati nel binario e compressi) |
| `oxi-synctex` | `editor/synctex.py`: parser SyncTeX nativo (niente più chiamate al binario `synctex`) |
| `oxi-latex-tools` | `latex_toolchain`, `latex_external_tools`: latexmk, tectonic, arara, latexindent, tex-fmt, texlab |

Modello: indice di progetto **incrementale per file** con query in stile
*salsa* (calcolo memoizzato e invalidazione fine). Modificare un file di un
progetto da 4 file deve costare < 5 ms (oggi ~31 ms).

### 4.3 Servizi

| Crate | Sostituisce | Tecnologia |
|---|---|---|
| `oxi-workspace` | `file_manager`, `project_watcher`, `recent_files`, `external_open`, `project_manager` | `notify` (inotify/FSEvents/ReadDirectoryChangesW), cache di metadati |
| `oxi-session` | `session.py`, `named_sessions`, ripristino buffer non salvati | Snapshot serde, scrittura atomica, journaling crash-safe ogni N secondi |
| `oxi-config` | `config/settings.py` (QSettings), `themes.py`, `keybinding.py` | TOML versionato con migrazioni + import da QSettings/INI; hot reload |
| `oxi-i18n` | `i18n/*.json` | Project Fluent (`fluent-rs`) con conversione automatica delle 2064 chiavi esistenti; plurali corretti per pl/de |
| `oxi-build` | `build_manager.py`, `build_panel` (logica), `diagnostics.py` | Profili, variabili `${FILE}`/`$(FILE)`, hook pre/post, pipeline, job concorrenti, scoperta task (Makefile, package.json, Cargo.toml, CMake, Gradle, justfile, Compose…), parser di errori con matcher configurabili |
| `oxi-terminal` | `terminal_panel`, `terminal_tab` (oggi su WebEngine) | `alacritty_terminal` (emulazione VT) + `portable-pty` (ConPTY su Windows), rendering con la stessa pipeline GPU dell'editor |
| `oxi-lsp` | `lsp_client.py`, `lsp_panel` | `lsp-types` + client async, più server per buffer, semantic tokens, inlay hints, code actions, rename |
| `oxi-dap` (nuovo) | — | Debug Adapter Protocol: funzione in più quasi gratuita una volta che c'è l'infrastruttura LSP |
| `oxi-git` | `git_framework`, `git_plugin`, `git_gutter`, `git_blame_inline` | `gix` (gitoxide, puro Rust) + `git2` di riserva; API GitHub/GitLab con `octocrab`/REST |
| `oxi-preview` | `preview_panel`, `markdown_support`, `markdown_features` | Markdown: `comrak` (GFM) renderizzato **nativamente** in rich text; reST: parser proprio (sottoinsieme docutils) con `docutils` esterno come opzione; HTML/Mermaid: WebView di sistema caricata solo su richiesta |
| `oxi-math` | rendering equazioni (oggi matplotlib/sympy) | `ReX`/`pulldown-latex` + MathML nativo; sympy sostituito dal CAS esterno opzionale |
| `oxi-pdf` | `pdf_viewer_widget`, `pdf_tools` (PyMuPDF, AGPL) | `pdfium-render` (BSD, libreria scaricata su richiesta) + `hayro` (puro Rust) come fallback; ricerca, selezione, SyncTeX inverso, tiling dei tile su GPU |
| `oxi-spell` | `spellcheck.py`, `spell_check_dialog` | `spellbook` (compatibile Hunspell, puro Rust), dizionari `.dic/.aff` di sistema |
| `oxi-ai` | `ai_plugin.py` | Client HTTP streaming SSE (`reqwest` + `rustls`), provider multipli e modelli locali (Ollama/llama.cpp server), pannello pensieri, azioni contestuali |
| `oxi-remote` | `ftp_browser_plugin` (paramiko) | `russh` + `russh-sftp`, `suppaftp` (FTP/FTPS); file system remoto montato nel workspace |
| `oxi-http` | `rest_client_plugin` | `reqwest`, collezioni, ambienti, cronologia, esportazione curl/HTTP file |
| `oxi-data` | `spreadsheet_widget`, `db_widget`, `json_xml_panel` | Spreadsheet: `calamine` (lettura xlsx/xls/ods) + `rust_xlsxwriter`/`umya-spreadsheet` + **IronCalc** come motore di formule; DB: `sqlx` (Postgres, MySQL, SQLite) + `oracle` opzionale; JSON/XML: `serde_json`, `quick-xml` con vista ad albero virtualizzata |
| `oxi-docs` | `richtext_widget` (mammoth, htmldocx, pypandoc) | `docx-rs` per DOCX, pandoc esterno opzionale, editor WYSIWYG nativo |
| `oxi-crypto` | `encrypt_plugin.py` | RustCrypto (`aes-gcm`, `chacha20poly1305`, `pbkdf2`): **compatibilità byte per byte** con le buste `NPQ1:AGCM`, `NPQ1:C20P` e il vecchio formato pre-NPQ1, verificata da test incrociati |
| `oxi-secrets` | `core/secrets.py`, keyring | crate `keyring` (Secret Service, Keychain, Credential Manager) |
| `oxi-compare` | `compare_plugin`, `ui/compare.py` | `imara-diff` (Histogram/Myers), merge a 3 vie, diff per carattere |
| `oxi-format` | `code_formatter_plugin` | Runner esterni (black, ruff, prettier, latexindent, tex-fmt…) + formattatori integrati dove esistono in Rust (`taplo`, `ruff` come libreria, `tex-fmt` come libreria) |
| `oxi-tools` | `text_tools`, `lorem_ipsum`, `number_converter`, `color_translator`, `text_converter`, `column_stats`, `regex_tester`, `character_panel`, hex viewer, clipboard history | Moduli puri, ciascuno ben sotto le 1000 righe |
| `oxi-vim` | `vim_mode.py` | Motore modale completo (normal/insert/visual/blockwise, text object tree-sitter, registri, `:` comandi, `:!`) |
| `oxi-plugin-host` | `plugin_manager`, `base_plugin` | Vedi §7 |

### 4.4 Piattaforma

`oxi-platform`: istanza singola (`interprocess`, socket locale / named pipe),
clipboard (`arboard` + primary selection X11/Wayland), dialoghi di file
nativi (`rfd` / XDG Desktop Portal), drag & drop, notifiche, apertura con
l'applicazione esterna, misurazione della memoria (sostituisce `psutil`).

---

## 5. Il frontend desktop: rendering e UI

### 5.1 Scelta del toolkit

Valutate: Qt via `cxx-qt`, GTK4 (`gtk4-rs`), Slint, iced, egui, Floem (Lapce),
Xilem/Masonry, GPUI (Zed).

| Opzione | Pro | Contro | Esito |
|---|---|---|---|
| Qt (`cxx-qt`) | Widget maturi, porting "facile" | Pesante, C++ al centro, non va su WASM/TUI | ✗ va contro l'obiettivo di leggerezza |
| GTK4 | Nativo su Linux | Mediocre su Windows/macOS | ✗ |
| egui | Semplicissimo, va su WASM | Immediate mode: ridisegna tutto, testo complesso limitato, consumo CPU a riposo | ✗ per l'editor, ✓ per strumenti di debug |
| iced / Slint | Buoni, multipiattaforma | Testo editor avanzato immaturo; Slint ha licenza GPL/commerciale | ~ |
| **GPUI** | Progettato per un editor (Zed): testo velocissimo, 120 fps, Apache-2.0 | Legato al ciclo di vita di Zed, poca accessibilità, niente WASM | ✓ come **base del fork** |
| Xilem/Masonry + Vello | Accessibilità (`accesskit`), testo `parley`, va su WASM | Ancora giovane | ✓ come **fonte di componenti** |

**Decisione:** costruire `oxi-ui`, un toolkit proprio, partendo da un **fork
controllato di GPUI** (modello a entità, layout `taffy`, rendering di testo su
atlante GPU) e integrando `parley` (shaping/bidi), `accesskit`
(accessibilità) e `wgpu` (Vulkan / Metal / DX12 / GL / WebGPU). Con risorse
illimitate, possedere il toolkit è il modo più sicuro per garantire latenza,
consumo e portabilità nel lungo periodo.

Mese 0–2: *spike* comparativo (GPUI fork vs Xilem vs Floem) con un benchmark
fisso: file da 1 GB, 10.000 cursori, scorrimento a 120 Hz, IME CJK, screen
reader. Cancello decisionale al mese 2.

### 5.2 Requisiti del renderer

- Renderer dell'editor dedicato: glifi in cache su atlante, ridisegno solo delle righe modificate, scroll a sub-pixel.
- Fallback software (`tiny-skia`) per macchine senza GPU, VM e desktop remoti.
- IME completo (Wayland text-input-v3, X11 XIM, TSF Windows, NSTextInputClient macOS).
- HiDPI con scala frazionaria per monitor; legature e font variabili.
- Accessibilità: albero `accesskit` completo, navigazione da tastiera ovunque, temi ad alto contrasto.
- Temi: importazione dei temi esistenti di `config/themes.py` + temi TextMate/VS Code.

### 5.3 Componenti UI da ricostruire

Tab e tiling ricorsivo con drag & drop (`split_view`, `tab_manager`), minimap,
command palette, Goto Anything, ricerca incrementale e barra rapida, function
list, include list, file browser, project manager, pannello build, terminale,
pannello LSP, preferenze, customizzazione toolbar, tab switcher MRU,
statusbar, barra contestuale per linguaggio (`language_toolbar`), palette
simboli LaTeX, dashboard di progetto LaTeX, wizard (tabelle, equazioni,
BibTeX, immagini), griglia di tabella rapida, editor di temi, modalità
scrittura senza distrazioni, typewriter scrolling, hover preview.

Uno **storybook interno** (`oxi-ui-gallery`) mostra ogni componente in ogni
tema e lingua e produce screenshot di regressione.

---

## 6. Portabilità: dove deve girare MIRAGGIO

| Ambiente | Frontend | Note |
|---|---|---|
| Linux x86_64 / aarch64 / riscv64 (Wayland + X11) | desktop | Binario statico musl opzionale |
| Windows 10/11 x86_64 / ARM64 | desktop | MSI + portabile in un solo `.exe` |
| macOS 12+ universal (Intel + Apple Silicon) | desktop | Firmato e notarizzato |
| FreeBSD / OpenBSD | desktop + TUI | CI dedicata |
| SSH, container, server senza grafica | **TUI** (`ratatui`) | Stessi comandi, keymap, LSP, build, LaTeX |
| Browser | **Web** (WASM + WebGPU/WebGL2) | File system tramite File System Access API o backend remoto |
| ChromeOS, Android tablet | desktop (Android via `winit`) | Fase successiva |
| Modalità remota | client desktop + `oxi-server` headless | Modifica di file remoti con la latenza locale (stile VS Code Remote, ma nativo) |

Funzioni che dipendono da GPU o WebView degradano con grazia in TUI: l'anteprima
PDF diventa "apri esterno", il Markdown viene mostrato come testo formattato ANSI,
le immagini usano il protocollo grafico kitty/sixel quando il terminale lo supporta.

---

## 7. Sistema di plugin

Oggi i plugin sono moduli Python con accesso totale alla `MainWindow`. Il
nuovo sistema ha tre livelli:

1. **Plugin integrati** (i 19 attuali): crate Rust compilati nel binario e attivabili come *feature*. Nessun costo se disattivati.
2. **Plugin WASM** (`wasmtime`, Component Model): API definita in WIT (`pq:editor/buffer`, `commands`, `ui-panel`, `decorations`, `fs` con permessi). Sandbox, permessi dichiarati nel manifest, multipiattaforma, compilabili da Rust, Go (TinyGo), C, Zig, AssemblyScript, Python (componentize-py).
3. **Plugin esterni** via JSON-RPC su stdio (stesso modello di LSP): per chi vuole scrivere in qualsiasi linguaggio o riusare codice Python esistente. È anche il **ponte di compatibilità** per i plugin di terze parti scritti per la versione Python.

Più un registro di plugin firmati, aggiornamento automatico e un'API stabile
semver-versionata.

---

## 8. Prestazioni: obiettivi e budget

| Metrica | Oggi (Python, stima) | Obiettivo MIRAGGIO |
|---|---|---|
| Avvio a freddo fino alla finestra utilizzabile | 1,5–3 s | **< 80 ms** |
| RAM a vuoto | 150–350 MB | **< 35 MB** |
| RAM con 50 tab + LSP + anteprima Markdown | > 600 MB | **< 150 MB** (LSP esclusi) |
| Latenza tasto → pixel | 15–40 ms | **< 8 ms** (p99 < 16 ms) |
| Apertura file da 1 GB | modalità paginata | **< 300 ms**, editing completo |
| Highlight LaTeX 3 MB (`OBSSv2.tex`) | 47,5 ms (C++) / 625 ms (Python) | **< 15 ms** a freddo, < 1 ms incrementale |
| Indice di progetto LaTeX a freddo | ~135 ms | **< 30 ms** |
| Ricerca regex in un repository da 100k file | secondi | ripgrep-class (< 1 s) |
| Binario base | 150–400 MB distribuiti | **< 15 MB** (completo con tutte le feature < 40 MB) |
| CPU a riposo | > 0 | **0%** (nessun timer attivo) |

**Applicazione:** benchmark automatici (`criterion` + `divan`) e test di
latenza end-to-end in CI su hardware reale; una regressione > 5% blocca il
merge. Profilazione continua con `tracy` e `samply`.

---

## 9. Completezza: come garantire che nessuna funzione vada persa

1. **Registro delle funzioni (Feature Ledger).** Prima di scrivere codice si estrae l'elenco completo dalle sezioni di `MANUAL_EN.md`/`MANUAL_IT.md`, `MANUAL_LATEX_*.md`, dai menu di `main_window.py`, dalle azioni registrate, dalle chiavi di impostazione e dalle 2064 stringhe i18n. Ogni voce ha un ID, un responsabile, uno stato e un test di accettazione.
2. **Oracolo di test: la versione Python.** Le 804 funzioni di test diventano specifiche. Per parser, checker LaTeX, build-variable expansion, encoding, regex e rimpiazzi si costruisce un **harness differenziale**: stessi input per la versione Python e per quella Rust, output confrontati. Corpus: documenti LaTeX reali, file con encoding difficili, regex del manuale (§18).
3. **Fuzzing** (`cargo-fuzz`) su buffer, parser LaTeX/BibTeX, SyncTeX, decodifica encoding, buste crittografiche, protocollo plugin.
4. **Test di proprietà** (`proptest`): ogni sequenza di edit/undo/redo deve riportare il buffer allo stato atteso.
5. **Parità visiva:** screenshot di riferimento per ogni pannello, in ogni tema.
6. **Dogfooding:** dal mese 9 il team di sviluppo usa MIRAGGIO per scrivere MIRAGGIO e i manuali LaTeX.

---

## 10. Fasi e tabella di marcia (30 mesi)

### Fase 0 — Fondamenta (mesi 0–3)
- Feature Ledger completo, harness differenziale, corpus di test.
- Spike sul toolkit UI e cancello decisionale (mese 2).
- `oxi-text`, `oxi-encoding`, `oxi-config` con import delle impostazioni, CI multipiattaforma (Linux/Windows/macOS/ARM/WASM).
- **Uscita:** un editor minimale che apre, modifica e salva file da 1 GB a 120 fps.

### Fase 1 — L'editor (mesi 3–9)
- `oxi-syntax` (tree-sitter, 40+ linguaggi), folding, minimap, multi-cursore, snippet, macro, autocompletamento da documento.
- Tab, tiling, sessioni, istanza singola, file recenti, rilevamento modifiche esterne, autosave/recupero.
- Find/replace con compatibilità regex Python, ricerca nei file, command palette, Goto Anything.
- Temi, i18n (6 lingue), preferenze, keymap.
- TUI di base sullo stesso core.
- **Uscita (mese 9): MVP alpha**, utilizzabile ogni giorno come editor di codice.

### Fase 2 — LaTeX e build (mesi 6–15, in parallelo)
- `oxi-latex` completo: root resolution, magic comment, label/ref/cite, indice incrementale, checker, quickfix, CWL, tooltip, wizard, palette simboli, dashboard.
- `oxi-build` con tutti gli 11 profili, variabili, hook, pipeline, scoperta task, diagnostiche cliccabili, build-on-save.
- `oxi-terminal` nativo, `oxi-pdf` con SyncTeX bidirezionale, `oxi-lsp` (texlab, rust-analyzer, pyright…).
- **Uscita (mese 12): MVP beta** "daily-driver" per LaTeX e sviluppo.

### Fase 3 — Strumenti di sviluppo (mesi 12–20)
- Git completo (gutter, blame inline, stage per hunk, GitHub/GitLab), compare/merge, REST client, formatter, Vim mode completo, DAP.
- Anteprima Markdown/reST/HTML/Mermaid, equazioni, hover preview.
- Assistente AI multi-provider con streaming e modelli locali.
- Sistema di plugin WASM + JSON-RPC con SDK e documentazione.

### Fase 4 — Dati e documenti (mesi 16–24)
- Spreadsheet con IronCalc (formule, filtri, ordinamenti), browser di database, rich text/WYSIWYG con DOCX, JSON/XML, hex viewer, FTP/SFTP, cifratura compatibile, LanguageTool, spellcheck.
- Frontend Web/WASM e modalità remota `oxi-server`.

### Fase 5 — Parità e rilascio (mesi 24–30)
- Chiusura del Feature Ledger al 100%, audit di accessibilità, audit di sicurezza esterno, fuzzing prolungato.
- Strumento di migrazione con un clic (impostazioni, sessioni, profili, snippet, template, plugin).
- Packaging (§11), manuali aggiornati in 6 lingue.
- **Rilascio MIRAGGIO 3.0**, con la versione Python mantenuta in manutenzione per 12 mesi.

```
Mese:      0    3    6    9    12   15   18   21   24   27   30
Fase 0     ████
Fase 1          ██████████
Fase 2               ████████████████
Fase 3                         ████████████████
Fase 4                                   ████████████████
Fase 5                                                 ██████████
Milestone            alpha ▲     beta ▲                    3.0 ▲
```

---

## 11. Distribuzione

| Canale | Formato |
|---|---|
| Linux | binario unico, AppImage (< 20 MB), Flatpak, `.deb`, `.rpm`, AUR, Nix, Homebrew su Linux |
| Windows | MSI, installer Inno Setup (riuso di `windowsbuild/create_installer.iss`), `.exe` portabile, winget, Scoop |
| macOS | `.dmg` universal firmato e notarizzato, Homebrew cask |
| Web | PWA installabile |
| Sviluppatori | `cargo install notepadpq` |

- Aggiornamento automatico con firme (`minisign`) e delta binari.
- Build riproducibili, SBOM (CycloneDX), `cargo-deny` e `cargo-audit` in CI.
- Componenti pesanti opzionali (pdfium, dizionari, grammatiche extra) **scaricati su richiesta**, così il binario base resta piccolo.

---

## 12. Squadra (risorse illimitate, ma non sprecate)

Oltre ~25 persone il coordinamento rallenta il progetto anziché accelerarlo.

| Gruppo | Persone | Responsabilità |
|---|---|---|
| Architettura e core | 3 | `oxi-text`, snapshot, concorrenza, API interne |
| UI / rendering | 4 | `oxi-ui`, renderer editor, IME, accessibilità, TUI |
| Linguaggi e sintassi | 2 | tree-sitter, query, LSP, DAP |
| LaTeX | 3 | `oxi-latex`, BibTeX, SyncTeX, PDF, toolchain (con almeno un esperto TeX) |
| Servizi e plugin | 3 | build, terminale, git, AI, plugin host WASM |
| Dati e documenti | 2 | spreadsheet, DB, rich text, remoto |
| Qualità e performance | 2 | harness differenziale, benchmark, fuzzing, CI |
| Design e UX | 1 | sistema di design, temi, flussi |
| Documentazione e localizzazione | 1 + traduttori | manuali, Fluent, 6 lingue |
| Release e sicurezza | 1 | packaging, firme, audit |
| **Totale** | **~22** | |

Il maintainer attuale fa da *product owner*: ha l'ultima parola sul
comportamento atteso e sul Feature Ledger.

---

## 13. Rischi e contromisure

| Rischio | Probabilità | Impatto | Contromisura |
|---|---|---|---|
| Il toolkit UI non regge (IME, accessibilità, Windows) | Media | Alto | Spike con cancello al mese 2; il core è indipendente dalla UI, quindi si può cambiare frontend senza riscrivere |
| Parità LaTeX sottostimata (la logica più fine è lì) | Alta | Alto | Harness differenziale su corpus reale, squadra LaTeX dedicata dal mese 0 |
| Regex: differenze tra Python `re` e Rust | Alta | Medio | Livello di traduzione + `fancy-regex` + test sul §18 del manuale; avviso esplicito per i costrutti non supportati |
| Rendering PDF: licenze (PyMuPDF è AGPL) | Media | Medio | pdfium (BSD) + hayro (MIT/Apache), nessuna dipendenza AGPL |
| Licenze delle dipendenze vs EUPL-1.2 | Bassa | Alto | `cargo-deny` con allowlist (MIT, Apache-2.0, BSD, MPL-2.0, Zlib); niente GPL nel binario distribuito |
| Mermaid e HTML arbitrario richiedono un motore JS | Certa | Basso | WebView di sistema caricata su richiesta; in futuro renderer Mermaid nativo |
| Effetto "secondo sistema" (troppe funzioni nuove) | Alta | Alto | Regola: nessuna funzione nuova prima della parità, tranne DAP e modalità remota, già a piano |
| Gli utenti attuali non migrano | Media | Medio | Importazione automatica, ponte per i plugin Python, versione Python mantenuta per 12 mesi |

---

## 14. Metriche di successo per il rilascio 3.0

- [ ] 100% delle voci del Feature Ledger chiuse (o deprecate con motivazione approvata).
- [ ] Tutti gli obiettivi del §8 rispettati in CI su Linux, Windows e macOS.
- [ ] Zero differenze nell'harness differenziale sul corpus LaTeX di riferimento.
- [ ] 72 ore di fuzzing continuo senza crash sui parser.
- [ ] Audit WCAG 2.2 AA superato (desktop) e utilizzabilità con screen reader (Orca, NVDA, VoiceOver).
- [ ] Migrazione da 2.x riuscita su 100 profili utente reali (beta tester).
- [ ] Binario base < 15 MB, avvio < 80 ms su un portatile di 5 anni fa.

---

## 15. Primi 30 giorni

1. Creare il repository `miraggio` (workspace Cargo, CI su 6 target, `cargo-deny`).
2. Estrarre il Feature Ledger in modo semiautomatico (script sui manuali, sui menu e sulle chiavi i18n).
3. Configurare l'harness differenziale e il corpus (incluso `OBSSv2.tex`).
4. Portare `native/latex_native.cpp` in `oxi-latex-lexer` come primo crate: è autonomo, misurabile, ha già un oracolo e dimostra subito il guadagno.
5. Prototipo di `oxi-text` con benchmark su un file da 1 GB.
6. Avviare lo spike sul toolkit UI con il benchmark fisso del §5.1.
7. Scrivere gli ADR (Architecture Decision Record) per le decisioni del §0.

---

*MIRAGGIO: perché da lontano sembrava impossibile.*
