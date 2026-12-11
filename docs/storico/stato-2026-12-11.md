# Stato del progetto

> Aggiornato: **2026-12-10** (sessione 10: Markdown/ODT/CSV, LSP, plugin Rust, packaging rimosso).
> Ripresa da un altro computer: [`handoff.md`](handoff.md).
> Questo file è la memoria tra una sessione e l'altra: all'inizio di ogni
> sessione si legge, alla fine si aggiorna. Il prossimo agente riparte da qui.
> Piano operativo: [`todo.md`](todo.md).

---

## Dove siamo in una riga

Il workspace Rust esiste e i kernel della Fase 0 sono portati e testati: lexer
LaTeX (`P5` raggiunto: 8,5 ms su 3 MB), guardia ReDoS e `text_search`
(`core.pq_regex_native`), parser/struttura/label/checker LaTeX (`oxi-latex`),
risoluzione del progetto (`oxi-latex-project`), BibTeX, parti deterministiche
dell'encoding, crypto AEAD, impostazioni QSettings, CWL, espansione comandi di
build e la ricerca su disco di Find in Files (`oxi-search`, walking e matcher).
Il rilevamento encoding e' ora in Rust (`encoding_rs` + `chardetng`) con
`needs_review` sui casi ambigui; `chardet` resta solo come oracolo nei test.
L'editor OxiPad evidenzia LaTeX e 31 linguaggi di codice (piu' RST parziale)
**solo nelle righe visibili**: p99 0,15 ms per frame su OBSSv2 (45.177 righe). OxiPad ha ora i
pannelli file browser/outline/build/terminale/preview, impostazioni TOML
collegate alla UI, sessione versionata con ripristino cursori e pannelli, e un
runtime plugin WASM firmato (Ed25519, capability, fuel) con i primi plugin
integrati in Rust (testo e cifratura).

### Checkpoint 2026-12-10 (pannelli, sessione, plugin)

Ultimo lavoro completato e pushato:

| Unità | Crate | Stato |
|---|---|---|
| Matcher Find in Files + walking/filtri/esclusioni | `oxi-search` | port, differenziale verde |
| Root/inclusi/magic comment LaTeX | `oxi-latex-project` | port, differenziale verde |
| Classificatore label | `oxi-latex::labels` | port, differenziale verde |
| Checker tabellare e TikZ | `oxi-latex::tabular`/`tikz` | port, 36 differenziali verdi |
| Motore sintassi + 29 lingue | `oxi-syntax` | U0-U5, token identici; 29 lingue + RST parziale |
| Quickfix ChkTeX | `oxi-latex::quickfix` | port, differenziale verde |
| Diagnostiche dai log | `oxi-build::diagnostics` | port, differenziale verde |
| Indice incrementale | `oxi-latex::index` + cache Python | 4,96 ms per file su 4, cold 10 ms |
| EOL | `oxi-encoding` | port, differenziale verde |
| Replace Find/Replace | `oxi-regex::python_compat` | port, UI cablata, fallback |
| Packaging Python | rimosso | wheel/setup/AppImage/deb/Windows eliminati |
| P2 (proxy) | `tools/bench/bench_typing.py` | p99 9,42 ms su 1 MB |
| UI: test-oracolo U0 + modello U1 | `oxi-ui-model` | 35 test Python + 18 test Rust |
| UI: fixture U2 | `fixtures/ui/` | 193 azioni, 17 temi, mappa stili |
| UI: guscio U3 | `crates/oxi-desktop` | iced 0.14, menubar nativa (ADR-0013, `menu.rs`), tab/statusbar |
| UI: viewport U5 | `oxi-editor-view` | mmap, 100k righe/4 GB, sola lettura |
| UI: highlight visibile | `oxi-editor::highlight` | LaTeX con stato + codice, p99 0,15 ms/frame |
| UI: pannelli | `crates/oxi-desktop` | file browser, outline, build, terminale, preview |
| UI: impostazioni | `oxi-config` + desktop | font/tab/numeri/tema/toolbar/statusbar, TOML |
| Sessione OxiPad | `oxi-session::workspace` | schema 1, tab+cursori, pannelli, backup atomico |
| Build processi | `oxi-build::process` | timeout con kill del gruppo, stdout/stderr |
| Plugin WASM | `oxi-plugin` | Ed25519, capability, fuel, ABI JSON v1, wasmi |
| Plugin integrati | `oxi-plugin::builtin` | text tools + encrypt AEAD |
| Preview Markdown/PDF | `oxi-pdf` + iced markdown | Markdown nativo, PDF con hayro |
| Find in Files | `oxi-search` + desktop | pannello laterale, filtri glob/esclusioni, 500 risultati, click alla riga |
| Selettore lingua | `oxi-desktop` | statusbar cliccabile, `Ctrl+Alt+L`, 34 modalità |
| File browser progetto | `oxi-desktop` | inclusi LaTeX evidenziati (icona piena + sfondo) |
| Salvataggio foglio | `oxi-desktop` | `Salva come…` CSV/TSV dal pannello Data |
| Profili build | `oxi-config` + `oxi-desktop` | `build/engine` latexmk/pdflatex persistito |
| Minimap | `oxi-desktop` | canvas laterale campionata, toggle persistito |
| Fuzz buffer | `oxi-text` | 200 edit casuali, undo/redo, modello stringa |
| Replace globale | `oxi-regex` + desktop | conferma, scrittura atomica, dirty saltati |
| Outline progetto | `oxi-latex-project` | sezioni da tutti gli inclusi, click al file |
| Clipboard | desktop | Ctrl+C/X/V + cronologia nel pannello Clip |
| Plugin Git/Hex/Compare/Formatter | `oxi-plugin` | comandi Rust su repository/selezione |
| PDF viewer | `oxi-pdf` | pagine, zoom, cache; SyncTeX avanti/indietro e click preciso |
| Diagnostiche build | `oxi-build` + desktop | log parsato, click a file:riga |
| Buffer non salvati | `oxi-session` | contenuto in sessione, ripristino con dirty |
| Dock resize | desktop | splitter mouse, dimensioni persistite |
| Albero file | desktop | espansione cartelle, skip diritti di build |
| Plugin REST/Web | `oxi-http` + `oxi-plugin` | GET e Wikipedia, net su azione esplicita |
| LanguageTool | `oxi-http` + `oxi-plugin` | POST form, suggerimenti |
| Client LSP | `oxi-lsp` | JSON-RPC stdio, diagnostiche on-demand |
| Spreadsheet CSV | `oxi-spreadsheet` | parser CSV/TSV, anteprima, conversioni |
| Plugin AI | `oxi-plugin` + `oxi-http` | endpoint OpenAI-compatibile, chiave da env |
| Plugin DB/FTP/Rich | `oxi-plugin` | Limbo SQLite, suppaftp, Markdown |
| LSP completo | `oxi-lsp` | diagnostiche, completion, hover |
| Spreadsheet UI | `oxi-spreadsheet` + desktop | tabella editabile, import, delimitatore |
| Markdown | `oxi-editor::highlight` | titoli, liste, tabelle, task, immagini, HTML, fence |
| Import fogli | `oxi-spreadsheet` | XLS/XLSX/ODS valori (no formule) |
| Salvataggio fogli | desktop | solo CSV con avviso integrità |
| ODT | `oxi-odf` | apertura come Markdown, salvataggio solo .md |
| Buffer Rust | `oxi-text` | piece table, offset, undo, 10k cursori <16 ms |
| Encoding Rust | `oxi-encoding` | BOM/UTF-8/chardetng, encode con BOM |
| Config TOML | `oxi-config` | schema 1 + import QSettings |
| Sessione | `oxi-session` | parser read-only + tab ripristinati |
| UI: editor OxiPad | `oxi-editor` | canvas editabile, encoding preservato, Find in file |
| UI: palette e scorciatoie | `crates/oxi-desktop` | Ctrl+Shift+P, Ctrl+N/W/Q/Tab, tab con × |
| UI: apertura file | `crates/oxi-desktop` | dialogo nativo `rfd` + CLI |
| UI: toolbar | `crates/oxi-desktop` | icone reali schiarite per tema scuro |
| Sessione (lettura) | `oxi-session` | parser/validator read-only + tab ripristinati all'avvio |
| UI: chiusura sicura | `crates/oxi-desktop` | modale Discard/Cancel su tab modificato |
| UI: save/undo | `crates/oxi-desktop` | salvataggio atomico UTF-8, Save As, Undo/Redo |
| Benchmark UI | `tools/bench/frameworks/` | iced 60 fps vs GPUI ~20 fps (software) |
| Fallback Python senza kernel | `PQ_DISABLE_NATIVE=1` | suite completa verde in CI |
| Baseline anti-regressione | `tools/bench/regression.py` | rapporti nativo/Python, soglia +5% |

### Direzione frontend (deciso, 2026-12-09)

Il maintainer ha **saltato la Fase 2 (TUI)** e scelto di partire direttamente
dalla Fase 3 (desktop). Toolkit: **iced 0.14.0**, MIT, Rust stabile.
gpui-kit/GPUI è stato scartato: `gpui-pre` è uno snapshot pre-rilascio e usa
`DropGuard` instabile; la release stabile `gpui 0.2.2` non compila. Dettagli,
benchmark e verifica: `docs/adr/0007-desktop-iced.md` e
`docs/bench/ui-frameworks.md`. ADR-0003 e ADR-0006 sono superati.

La TUI resta un frontend opzionale successivo. Il contratto `oxi-ui-model`
(comandi → snapshot → eventi) resta il confine tra core e desktop.
U0 (35 test-oracolo sulla 2.3.0), U1 (crate `oxi-ui-model`: tab, MRU,
ConfirmClose, close others/all), U2 (fixture: 193 azioni, 17 temi, mappa
stili), U3 (guscio iced con menubar reale, icone, tab e statusbar) e U5
(viewport mmap per file grandi) sono fatti. La palette (U7) c'è con le 193
azioni e le scorciatoie globali.

OxiPad usa il core Rust per buffer, editor, encoding, config, sessione,
pannelli, processi e plugin. Il workspace è `oxi-*`; i moduli Python
`core.pq_*_native` restano solo come oracolo/ponte di test, non sono usati dal
desktop. Prossimi passi: portare i restanti plugin 2.3.0, resize/dock dei
pannelli, renderer PDF/Markdown, accessibilità/IME e rimozione finale del ponte
Python. Il piano di dismissione è in [`migrazione-python.md`](migrazione-python.md).

### Packaging Python rimosso (2026-12-10)

Il packaging della 2.3.0 è stato eliminato: niente `pyproject.toml`, `setup.py`,
`MANIFEST.in`, wheel, AppImage/deb/Flatpak, installer Windows o workflow di
release Python. I test-oracolo restano eseguibili con `pytest.ini` e
`tools/install_native.sh`; i crate `*-py` sono fuori dalla build predefinita e
servono solo a produrre i moduli per l'oracolo.

### Misura P2 (proxy)

`tools/bench/bench_typing.py` inietta 500 tasti in un LaTeX da 1 MB con
`QTest.keyClick` e misura evento → restyle Scintilla (offscreen). Risultato su
questa macchina: **p50 5,86 ms, p99 9,42 ms, max 31,8 ms**. La soglia P2
(p99 < 16 ms) è rispettata nel proxy; manca la conferma su GPU con timestamp
nel present, che richiede il frontend desktop.

### Gap verso G0 (aggiornato 2026-12-09)

| Criterio G0 | Stato | Cosa manca |
|---|---|---|
| P5 < 15 ms su OBSSv2 | **fatto** | Core: 10,8 ms OBSSv2, 13,7 ms SADE (chunk 256 KB, best of 5) |
| Tutti i test verdi, kernel e fallback | **fatto** | nativo: 1767 pass, 0 fail, 22 skip; fallback (`PQ_DISABLE_NATIVE=1`): 991 pass, 0 fail, 19 skip; CI Linux in `.github/workflows/tests.yml` |
| P2 p99 < 16 ms digitando 1 MB | **fatto (proxy)** | `tools/bench/bench_typing.py`: p50 5,86 ms, p99 9,42 ms, max 31,8 ms; offscreen, evento→restyle, non pixel su GPU |
| Wheel Linux | **superato** | packaging Python rimosso 2026-12-10; OxiPad si distribuisce come binario Rust |
| Nessuna regressione > 5% | **fatto** | `tools/bench/regression.py`: rapporti nativo/Python su LaTeX, Find in Files e sintassi; baseline in `tools/bench/baseline.json`, CI fallisce oltre +5% |

**Gate G0 (Linux)**: chiuso. Le deroghe consapevoli sono P2 misurato come
proxy evento→restyle (la conferma pixel arriva con U8 desktop), wheel
Windows/macOS rinviate su indicazione del maintainer, e nessuna regressione
misurata come rapporto kernel/Python invece che come soglia assoluta.

Lavoro kernel rimasto per la Fase 0:

1. **Motore sintassi**: 12 lingue token-identiche; 11 usano il kernel Rust di
   default. Resta PHP su C++/Pygments solo per `startinline`; il resto e'
   fatto.
2. **Offset byte/char/UTF-16 e multicursore** (P4): non iniziato; richiede la decisione D-03 sul modello del buffer (irreversibile, non presa).
3. **Encoding probabilistico**: `chardet` resta Python; D-15 (chardet vs chardetng) e` aperta e richiede un corpus reale.
4. **Progetto/config**: root e inclusi hanno il crate; l'indice incrementale e'
   ora sotto i 5 ms. `oxi-config` e` un lettore completo ma non e` cablato in
   attesa di D-01.

Corpus reale: `OBSSv2.tex` indice 91 ms (620 sezioni, 508 label, 0 errori di
bilanciamento); `SADE.tex` 59 ms (864 sezioni, 667 label). Le immagini mancanti
non incidono su lexer, indice o benchmark; incidono solo sulla compilazione.

---

## Cosa esiste

| Artefatto | Stato |
|---|---|
| Codice 2.3.0 (oracolo) | copiato, non modificato |
| Requisiti / decisioni / percorso / architettura / verifica | scritti (bozze da approvare) |
| ADR | 6 (0001–0006) |
| Ledger + validatore | attivi (`python tools/ledger_check.py`) |
| Workspace Rust | 17 crate (kernel + binding) |
| Kernel lexer LaTeX | portato, testato, integrato nel lexer Python |
| Tabelle comandi | generate da `core/latex_commands.py` da `tools/oracle/gen_command_tables.py` |

---

## Il kernel LaTeX (primo pezzo della Fase 0)

### Cosa è stato fatto

- `crates/oxi-latex-lexer`: port in Rust puro di `LaTeXLexer._scan_state`,
  `_style_with_state` (pittura), `_command`, `_is_escaped`,
  `_verbatim_environment_token`, `_math_environment_token`,
  `_verb_inline_span`. Nessuna dipendenza, nessun `unsafe`.
- `crates/oxi-latex-py`: binding PyO3 con la **stessa API** del C++:
  `style(text, start, end, mode, envs) -> (safe, styles, checkpoints)` e
  `state(text, start, end, mode, envs) -> (mode, envs)`.
- `editor/lexer_latex_custom.py`: l'import preferisce `core.pq_latex_native`,
  poi `core._latex_native`, poi il Python. Il fallback resta.
- `tests/test_pq_latex_native.py`: riusa i test-oracolo di
  `tests/test_latex_native.py` (importati via `importlib`, non copiati), più un
  corpus di casi difficili, un fuzz deterministico (120 testi casuali) e un test
  di finestra troncata a 256 KB.

### Comandi

```bash
# le tabelle dei comandi (solo dopo aver toccato core/latex_commands.py)
python tools/oracle/gen_command_tables.py

# test Rust
CARGO_HTTP_CAINFO=/home/azanzani/.mitmproxy/mitmproxy-ca-cert.pem cargo test --release

# build + installazione del modulo nel pacchetto Python
CARGO_HTTP_CAINFO=/home/azanzani/.mitmproxy/mitmproxy-ca-cert.pem cargo build --release
cp target/release/libpq_latex_native.so \
   "core/pq_latex_native$(python -c 'import sysconfig; print(sysconfig.get_config_var("EXT_SUFFIX"))')"

# test differenziali Python
QT_QPA_PLATFORM=offscreen python -m pytest -q tests/test_pq_latex_native.py

# benchmark
QT_QPA_PLATFORM=offscreen python tools/bench/bench_latex_native.py
cargo run --release --example bench -p oxi-latex-lexer -- MANUAL_IT.md
```

> Rete: in questo ambiente cargo richiede la CA del proxy:
> `export CARGO_HTTP_CAINFO=/home/azanzani/.mitmproxy/mitmproxy-ca-cert.pem`.

### Risultati misurati

| Implementazione | 3 MB, chunk 256 KB |
|---|---|
| Python | 607 ms (4,9 MB/s) |
| C++ (2.3.0) | 5,3 ms (565 MB/s) |
| **Rust (port)** | **8,5 ms (354 MB/s)** via binding · **7,1 ms (422 MB/s)** core puro |

Obiettivo `P5` (< 15 ms per 3 MB): **raggiunto**. Sui file reali del
maintainer, con il benchmark core (`examples/bench`, chunk 256 KB):
**OBSSv2.tex 10,8 ms**, **SADE.tex 13,7 ms** (best of 5). Le due
ottimizzazioni decisive: tabella `[bool; 256]` per i byte speciali (da 15,2 a
10,8 ms) e classificazione unica math/verbatim di ogni `\begin` senza
allocazioni per gli ambienti non rilevanti.
L'ottimizzazione decisiva è stata unire in una sola passata la ricerca del
"carattere speciale" e del newline (prima erano due scansioni della stessa
porzione: 35 ms → 7 ms).

### Prossimi passi su questo kernel (per il prossimo agente)

1. (facoltativo) Chiudere il divario col C++ (5,3 ms): candidati
   `ascii_name` che alloca una `String` per ogni `\begin`/`\end`, e il clone di
   `envs` per ogni checkpoint.
2. Estendere il corpus del fuzz oltre i 120 testi attuali, se si tocca il core.

---

## Il kernel ReDoS (`oxi-regex`, primo pezzo)

### Cosa è stato fatto

- `crates/oxi-regex`: `has_catastrophic_backtracking` portato da
  `core/safe_regex.py`. Il lookbehind `(?<!\\)` del Python è sostituito dal
  controllo del byte precedente sul match di `find_at` (il crate `regex` non ha
  lookaround). Il rilevatore stesso usa `regex`, quindi è a tempo lineare: non
  può andare in backtracking catastrofico.
- `crates/oxi-regex-py`: binding `core.pq_regex_native`.
- `core/safe_regex.py`: preferisce il kernel, fallback Python invariato.
- `tests/test_pq_regex_native.py`: corpus di casi limite + fuzz su 2000 pattern
  casuali confrontati con il regex Python. I test comportamentali esistenti
  (`tests/test_non_latex_replace_unicode.py`, 36 test) passano con il kernel.

#### `core/text_search.py` (portato)

- `crates/oxi-regex/src/text_search.rs`: `fold_typography` e
  `literal_search_source` (NFC/NFD con `unicode-normalization`, `re.escape`
  fedele al Python 3.7+). Esposti da `core.pq_regex_native`.
- `core/text_search.py` preferisce il kernel; `lru_cache` e fallback invariati.
- Differenziale: corpus di 40 query + 400 query casuali identiche al Python;
  `tests/test_toolbar_quick_search.py` (16 test) verde col kernel attivo.

### Cosa resta di `oxi-regex`

La compatibilità della sintassi `re` per ricerca/sostituzione (`\1`, `\g<1>`,
`(?P<nome>)`, `\Z`, lookaround) con il §18 del manuale come corpus, e il
collegamento alla ricerca su disco.

---

## Il kernel BibTeX (`oxi-bibtex`)

- `crates/oxi-bibtex`: port di `core/bibtex_parser.py` (220 righe):
  `strip_bib_comments`, `split_bibtex_items`, `find_bibtex_entry_end`,
  `find_bibtex_keys`, `parse_bibtex_entries`. Nessuna dipendenza.
- `crates/oxi-bibtex-py`: binding `core.pq_bibtex_native`.
- `core/bibtex_parser.py` preferisce il kernel, fallback invariato.
- Differenziale: corpus di 19 casi difficili + 500 input casuali, identici al
  Python; 25 test esistenti (`test_bibtex_parser`, `test_bibtex_format`,
  `test_latex_bib_metadata`) verdi col kernel attivo.

Note di fedeltà: gli indici sono in caratteri (come il Python). `casefold()`
Python è reso con `to_lowercase()`: differisce solo per nomi di campo non ASCII
(irrealistico in BibTeX).

---

## `oxi-encoding`: A + C

### Fatto (A): le parti deterministiche

- `crates/oxi-encoding`: `detect_bom`, `detect_bomless_unicode`,
  `encoding_sample`, `looks_binary` (nessuna dipendenza).
- `crates/oxi-encoding-py`: binding `core.pq_encoding_native`.
- `core/file_manager.py` preferisce il kernel per queste funzioni; il resto
  (orchestrazione, fallback, `chardet`) è invariato.
- Differenziale: file reali del repo + encoding generati + 300 input casuali,
  identico al Python.

### Fatto (EOL): rilevamento line ending

- `oxi-encoding::detect_line_ending`: port di `LineEnding.detect`
  (`editor/editor_widget.py`), con la stessa precedenza LF/CRLF/CR.
- Cablato in `LineEnding.detect` con fallback; differenziale
  `tests/test_pq_line_ending_native.py` su 20 seed × 200 testi, più 24 test
  di encoding verdi.

### Rinviato (C): il rilevamento probabilistico

`_chardet_detect` resta in Python. Studio fatto:

- `chardet` (Rust) è **LGPL-3.0**: escluso dall'allowlist.
- `chardet-rs` (0BSD, "port di chardet 7") produce nomi simili ma **confidenze
  incomparabili**: sul corpus di prova dà 0,06–0,56 dove Python chardet 6 dà
  0,61–0,99. Con la soglia 0,7 usata dall'app cambierebbe quale encoding viene
  scelto → rischio di perdita dati (`S7`, `D2`).
- `chardetng` è un algoritmo diverso (WHATWG) e `charset-norm` implementa
  `charset_normalizer`, non `chardet`: stesso problema.

Per sostituirlo serve un corpus di 100+ file reali con l'encoding atteso e una
decisione (`D-15`): se il nuovo detector sceglie un encoding diverso, il file
viene aperto e risalvato diversamente. Fino ad allora `chardet` resta.

---

## Il kernel crypto (`oxi-crypto`)

- `crates/oxi-crypto`: PBKDF2-HMAC-SHA256, buste `NPQ1:AGCM` / `NPQ1:C20P`
  (AES-256-GCM e ChaCha20-Poly1305 con AAD), lettori legacy pre-NPQ1, XOR e
  Caesar. RustCrypto (`aes-gcm`, `chacha20poly1305`, `pbkdf2`, `sha2`), `base64`,
  `getrandom`.
- `crates/oxi-crypto-py`: binding `core.pq_crypto_native` con gli stessi nomi
  delle funzioni Python (`aes_gcm_encrypt`, `aes_gcm_decrypt`,
  `legacy_*_decrypt`, `xor_decrypt`, `caesar_decrypt`, più
  `*_encrypt_with(salt, nonce)` deterministiche per i test).
- `plugins/encrypt_plugin.py` preferisce il kernel; le implementazioni Python
  restano come fallback.
- Differenziale (`tests/test_pq_crypto_native.py`): 21 test. Verifica
  Python cifra → Rust decifra, Rust cifra → Python decifra, **stessa identica
  busta** a parità di salt/nonce, legacy AEAD, errori e fuzz su XOR/Caesar.
- Test esistenti `test_security_hardening.py`: 12 verdi.
- **Resta in Python**: i lettori legacy CBC (AES-CBC, 3DES/DES). Richiedono i
  crate `cbc`/`des`; non sono urgenti perché servono solo a decifrare formati
  vecchi.

---

## Livello di compatibilita' `re` (`oxi-regex::python_compat`)

- `classify(pattern)` -> `Engine::Linear` | `Engine::Fancy` | `Unsupported`:
  riconosce lookaround e backreference (fancy), gruppi condizionali,
  quantificatori possessivi e flag solo-Python (non supportati). Traduce `\Z`
  -> `\z`, `{n}` letterale -> `\{n}`, `]` iniziale nelle classi, `&&`/`~~`/`--`
  nelle classi.
- `parse_replacement` + `sub`: template Python (`\1`, `\g<nome>`, `\n`, `\\`)
  espansi sui gruppi; `find_all` e `sub` funzionano sia con `regex` sia con
  `fancy-regex`.
- Binding `core.pq_regex_native`: `classify`, `find_all`, `sub` con offset in
  **caratteri** (convertiti in una passata).
- Differenziale `tests/test_pq_regex_compat.py` (52 test) sugli 82 esempi del §18
  estratti dai manuali in `fixtures/regex/manual_examples.json`: 41 pattern
  unici, 0 divergenze (match e sostituzioni). `IGNORECASE` verificato; resta la
  divergenza di case folding su `İ` (DIV-012).
- **Non ancora cablato** nella UI (`ui/find_replace.py` usa ancora `re`): il
  livello esiste e ha l'oracolo, l'integrazione e' il passo successivo
  (vedi `docs/analisi/latex-parser.md` per il parser e l'analisi regex per il resto).

---

## Parser LaTeX (`oxi-latex`)

- Nuovo crate `oxi-latex` con `is_latex_escaped`, `mask_latex_comments`,
  `strip_latex_comments`, `read_latex_group` (port di `core/latex_parser.py`) e
  `scan_annotations` completo (`crates/oxi-latex/src/annotations.rs`): label,
  reference, citazioni, argomenti opachi/verbatim, commenti, riga/colonna.
- `scan_annotations` è cablato in `core/latex_parser.py` e verificato: 42 test
  differenziali (corpus, file reali, 300 input casuali) e i test LaTeX esistenti
  verdi; i test di performance restano sotto i 2 s (0,15 s per il file intero).
- Le tabelle dei comandi sono ora in `crates/oxi-latex-commands`, condivise da
  lexer e parser (fonte unica, generata da `tools/oracle/gen_command_tables.py`).
- Binding in `core.pq_latex_native`; `core/latex_parser.py` delega al kernel
  **solo** `mask_latex_comments` e `strip_latex_comments`.
- `crates/oxi-latex/src/tokenizer.rs`: port di `core/latex_tokenizer.py`
  (`scan_document` e viste: package, opzioni, comandi custom, ambienti,
  hypertarget, bibliografia, chiavi BibTeX e citazioni), cablato in
  `core/latex_tokenizer.py` con fallback.
- `crates/oxi-latex/src/structure.rs`: port di `core/latex_structure.py`
  (`wrap_with_environment`, `toggle_math_delimiters`, `section_shift_edits`),
  con `fancy-regex` per lookaround e backreference, cablato in
  `core/latex_structure.py` con fallback.
- Differenziale `tests/test_pq_latex_parser_native.py` (43 test): corpus, file
  reali e input casuali. `tests/test_pq_latex_structure_native.py`: 38 test tra
  differenziale e oracolo esistente. Ha trovato e fatto correggere due bug reali nel port:
  conteggio dei byte invece dei caratteri nel mascheramento dei commenti, e
  indice-carattere letto come indice-byte in `is_latex_escaped`.
- **Perché `is_latex_escaped` e `read_latex_group` non sono ancora cablati**:
  ricevono e restituiscono indici in caratteri; convertirli a ogni chiamata è
  O(prefisso) e rende quadratico `scan_annotations` (i test di performance
  passavano da 0,2 s a oltre 20 s). Vanno accelerati portando il consumatore
  (`scan_annotations`/`extract_sections`) in modo che gli offset restino in byte
  all'interno e si convertano solo ai bordi. Analisi dettagliata:
  `docs/analisi/latex-parser.md`.

---

## Import delle impostazioni QSettings (`oxi-config`)

- `crates/oxi-config`: parser INI di QSettings (sezioni, gruppi con `\`, escape,
  continuazioni, liste, tipi speciali `@Invalid()`, `@String()`, `@ByteArray()`)
  e `get(key, fallback)` con la stessa coercizione di `config/settings.py`
  (bool `"true"/"1"/"yes"`, int con `trim`). Nessuna dipendenza.
- Oracolo: `tools/oracle/gen_qsettings_fixture.py` scrive con QSettings in un
  file temporaneo e **rilegge in un processo figlio** (nello stesso processo Qt
  restituisce i tipi originali in cache), producendo
  `fixtures/config/qsettings.json`.
- `crates/oxi-config/tests/oracle.rs` confronta chiave e valore 1:1 con la
  fixture: 25 unit test + differenziale, tutti verdi, clippy pulito.
- **Non cablato in `config/settings.py`**: le impostazioni sono dati utente e la
  decisione sul formato è aperta (D-01). Il kernel è pronto; l'integrazione
  (lettura nativa su Linux con invalidazione dopo ogni `set()`) richiede
  l'approvazione del maintainer.
- Limiti noti: `@Variant(...)` non decodificato (l'app non lo scrive); ordine
  delle chiavi in code point invece che UTF-16 (differisce solo per non-BMP).

---

## CWL (`oxi-cwl`)

- `crates/oxi-cwl`: port delle parti pure di `editor/cwl.py` (parsing dei file
  `.cwl`, metadati `#D`/`#S`/`#N`, ambienti, keyvals, include anche condizionali,
  merge dei pacchetti, query e completamenti). Nessuna dipendenza.
- `crates/oxi-cwl-py`: binding PyO3, modulo `core.pq_cwl_native` con
  `parse_cwl` e le query `commands_for`, `environments_for`,
  `option_candidates_for`.
- `editor/cwl.py` preferisce il kernel per parsing e query; le implementazioni
  Python restano come fallback (`_native = None` le riattiva). Lettura file,
  cache e popup Qt restano Python.
- Verificato sul corpus reale `editor/cwl/`: 72 pacchetti, 708 comandi, 110
  ambienti, 762 varianti: **identici** al Python; 19 test Rust verdi, clippy
  pulito.
- Differenziale: 72 file di parsing + modello completo + query confrontati col
  fallback, **0 differenze**; `tests/test_cwl.py` 25 test verdi sia col kernel
  sia con `_native = None`.
- Divergenze note: `casefold` copre i casi latini comuni (non quelli esotici);
  cifre Unicode non accettate in `#N{n}`.

---

## Ricerca su disco (`oxi-search`)

- `crates/oxi-search`: matcher per-file di Find in Files, port di `_search_text`
  in `ui/find_replace.py`. Scansiona `text.split("\n")`, conta **tutti** i
  match e riporta il primo di ogni riga, con il cap di 5000 righe. Il motore
  regex è `oxi_regex::python_compat` (nuovo `CompiledRegex` riusabile, compilato
  una volta per file).
- `crates/oxi-search-py`: binding `core.pq_search_native`; gli offset tornano in
  **caratteri**, come `re`, non in byte.
- `ui/find_replace.py`: `_search_text` preferisce il kernel; su
  `ValueError` (costrutto Python non esprimibile) usa il loop di riferimento.
  I/O, walking, filtri `fnmatch` e decodifica restano in Python: lì `chardet`
  è ancora l'oracolo (D-15).
- Anche la scansione live delle occorrenze ("Tutti i doc", `_scan_occurrences`)
  usa lo stesso matcher quando non c'è la ricerca "smart" AND; il fallback
  Python resta.
- Differenziale `tests/test_pq_search_native.py` (25 test): corpus con accenti
  decomposti, CRLF, controlli U+001C–U+001F, match vuoti (`a|`), `\w`, `\s`,
  `\b`, `\B`, lookaround e backreference; 20 seed × 20 testi casuali, più il
  confronto riga-per-riga della scansione occorrenze col fallback.
  Verdi anche `tests/test_find_in_files_search.py` (34, col worker reale) e
  `tests/test_non_latex_replace_unicode.py` (36).
- Prestazioni misurate su 3 MB, pattern `\balfa\b` case-insensitive:
  **29,5 ms** con il kernel contro **120,4 ms** del Python (4,1×). Su righe
  ASCII il boundary usa il motore lineare; sulle righe non ASCII la variante
  esatta con lookaround. Senza l'ibrido la variante esatta era 314 ms.
- Miglioramenti al livello `re` trovati da questo differenziale:
  - `\w`/`\W` tradotti nell'insieme esatto di Python (`\p{L}\p{N}_`): Rust
    includeva i segni combinanti, Python no;
  - `\b`/`\B` tradotti con lookaround sullo stesso insieme (Rust includeva i
    combinanti; `\B` non deve matchare la stringa vuota);
  - `\s`/`\S` tradotti su `str.isspace()` (Python include U+001C–U+001F);
  - iterazione dei match vuoti allineata a Python 3.7+ (un match vuoto subito
    dopo uno non vuoto viene restituito).
- Resta da portare: walking con `ignore`, filtri `fnmatch`, limite di dimensione
  e skip dei binari (oggi sono Python; il crate ha già le dipendenze pronte).

---

## Sintassi: motore e primi linguaggi (U2)

- `crates/oxi-syntax/src/engine.rs`: interprete delle tabelle U0 — stati in
  ordine, `include`, azioni `token`/`bygroups`, `using(this)` ri-tokenizzato
  con lo stack indicato, transizioni push/pop/push_current e regola `default`
  che riprocessa lo stesso carattere.
- Offset interni in byte; il binding li converte in caratteri come Pygments.
- **Trentuno lingue token-identiche** a Pygments: le dodici storiche (Go,
  Rust, PHP, Swift, Kotlin, Scala, Dart, R, Haskell, Elixir, Julia, TOML) più i
  tipi di file di Documento › Linguaggio chiusi il 2026-12-10 (Bash, C#, C++,
  CMake, CSS, Diff, HTML, INI, JSON, Java, JavaScript, Lua, Makefile, Python,
  SQL, TypeScript, XML) e, dal 2026-12-10, Ruby e YAML. Ruby usa il contesto
  `ExtendedRegexLexer` per heredoc annidati e stringhe interpolate; YAML per lo
  stack di indentazione mutabile e i block scalar. Entrambi sono descritti dal
  generatore come callback strutturati (`ruby_heredoc`, `ruby_interpolated`,
  `yaml_*`) ed eseguiti dall'interprete Rust. I lookbehind e `\A` sono valutati sul
  prefisso reale, come `re.match(text, pos)` di Python (non più sul solo resto
  della riga: `\A#!` non colora più come hashbang ogni `#!` a metà file), e
  `python_compat` traduce le classi negate annidate (`[\W_]`, `[\S\t ]`). reStructuredText è supportato, ma resta
  `manca` in parità: vedi sotto. Il differenziale token per token è in
  `fixtures/syntax/differential.json` + `crates/oxi-syntax/tests/fixture.rs`.
  Inclusi i post-filtri Swift (Cocoa), PHP (`Name.Other` → builtin), Elixir
  (keyword/builtin/costanti) e Lua (builtin e nomi puntati), `#pop` dentro le
  liste di push e le ancore `^` di riga.
- **U3**: `oxi-syntax::style` produce i byte di stile (buchi → Default,
  troncamento a `span`, newline finale solo per la tokenizzazione) e il binding
  espone `style()` + `tables_json()` con cache del lexer compilato per alias.
  Differenziale contro `PygmentsLexer._style_runs` su 7 linguaggi, UTF-8, CRLF
  e span arbitrari: 10 test verdi.
- **Prestazioni e default**: una guardia lineare sul prefisso obbligatorio
  evita a `fancy-regex` di scansionare tutta la finestra quando il lookaround
  non può scattare; il match `bygroups` usa la fetta intera per non perdere i
  lookahead finali. Misure best-of-3 su 8 KB: Go 2,1 ms, Swift 1,6, Kotlin
  3,0, Dart 3,2, Haskell 2,5, Elixir 2,2, TOML 2,2; su 32 KB restano sotto
  13 ms. Queste **7 lingue usano il kernel Rust di default**.
- Restano sul percorso C++/Pygments Rust (20 ms su 8 KB), PHP (341 ms), Scala
  (200 ms), R (65 ms) e Julia (630 ms): la guardia a larghezza zero aiuta ma
  non basta; restano sul percorso C++/Pygments. `NOTEPADPQ_RUST_SYNTAX=1` forza tutti
  i 12 per prova.

---

## Sintassi: tabelle Pygments (U0)

- `tools/oracle/gen_pygments_tables.py` esporta per introspezione i 32 alias
  (12 storici + 20 tipi di file) in `fixtures/syntax/lexers.json`, le tabelle
  dei post-filtri in `fixtures/syntax/post_filters.json` e i token attesi da
  Pygments in `fixtures/syntax/differential.json`, con versione Pygments,
  stati, regole in ordine, azioni strutturate, `words()`, stack iniziale e
  flag. Output deterministico (`--check`, exit 1 se stale).
- Copertura: 32 alias, **1 725 regole `match`**, 254 `include`, 25 `default`
  (Pygments 2.21.0). Le regole `combined` sono espanse in stati sintetici dal
  generatore.
- **Una limitazione rimasta: reStructuredText.** Il lexer RST è interpretato
  per intero, compresa `_handle_sourcecode`, e i code-block che nominano uno
  dei 32 alias esportati sono token-identici. Ma Pygments 2.21 conosce 927
  alias: 895 non sono esportati (688 `RegexLexer`, di cui 44 con
  `get_tokens_unprocessed` riscritto, 31 `ExtendedRegexLexer`, 176 lexer
  manuali o con azioni custom). Un documento
  con `.. code:: brainfuck` (seguito da riga vuota) in Pygments produce
  `Name.Builtin`/`Keyword`/`Name.Variable`/`Name.Tag`, qui un unico
  `Literal.String`; la voce resta quindi `manca` in `fixtures/ui/parity.tsv`.
  Il differenziale RST usa solo alias esportati e un alias inesistente (che in
  entrambi i motori ricade su `String`). Le classi negate annidate non più
  usate dai linguaggi spediti sono tradotte per i casi esatti (`[^\W\d]`,
  `[^\S\n]`, `[\s\S]`, `[^<&\S]`), oltre alla forma generale ora necessaria
  per `[\W_]` e `[\S\t ]`.
- Il generatore ha scoperto un bug reale in `python_compat`: una classe che
  inizia con `:` (es. `[:!#$...]`) veniva rifiutata come POSIX. Ora `[` dentro
  una classe è tradotto come letterale, come in Python; `[[:alpha:]]` resta
  fedele e i test regex sono verdi.
- Test `tests/test_pq_syntax_tables.py` (2): schema del fixture e stabilità del
  generatore (`--check`).

---

## Sintassi: stili (`oxi-syntax`, U1)

- Primo crate del rimpiazzo Pygments (analisi in
  `docs/analisi/syntax-highlight.md`): `Style` con gli ID QScintilla 0–16, nomi,
  chiavi tema e `is_safe_restart`, più `classify` fedele alla gerarchia dei
  token Pygments (inclusi i percorsi `Token.Comment` e gli alias
  `Literal.Number`/`Literal.String`).
- Metadati delle 12 lingue Pygments (`oxi-syntax::languages`): alias, nome
  display, estensioni, commento di riga e di blocco; lookup per alias ed
  estensione senza distinzione di maiuscole.
- Binding temporaneo `core.pq_syntax_native`.
- Differenziale `tests/test_pq_syntax_native.py` (4 test): tutti i tipi token
  standard e dei 12 lexer, le mappe `_STYLE_NAMES`/`_STYLE_TO_TOKEN_KEY`, 1000
  percorsi casuali e i metadati confrontati con `_PYGMENTS_EXT_MAP` e
  `get_comment_chars`. Il motore delle grammatiche resta da fare (U2+).
- La decisione sul backend (interprete Pygments in Rust vs tree-sitter) è
  proposta come D-16 e **non** è stata presa.

---

## Indice condiviso (`oxi-latex::index`)

- `crates/oxi-latex/src/index.rs`: port di `LatexIndex` in Rust puro. Costruisce
  definizioni/riferimenti, sezioni, package, ambienti e comandi personalizzati,
  hypertarget, citazioni, chiavi BibTeX (incluse le bibliografie referenziate),
  duplicati/non usati/non definiti, contesti dei label e parole del documento.
- `IndexedSource` calcola mascheramento commenti e inizi riga (char e byte) in
  una passata; `line_for_offset` usa gli offset in caratteri del parser,
  `line_text` usa quelli in byte.
- Binding temporaneo `pq_latex_native.Index` con `to_dict()` e
  `current_document_words()`, usato solo dal differenziale.
- Differenziale `tests/test_pq_latex_index_native.py` (21 test): 20 seed di
  documenti casuali multi-sorgente più un progetto con file e bibliografia;
  confronto di tutte le collezioni. Le parole sono confrontate come insiemi:
  l'ordine di Python dipende dall'hash della `set`, non è un contratto.
- **Cablato** in `core/latex_index.py` come ramo nativo con fallback:
  `LatexIndex._from_native` costruisce lo snapshot dal binding senza `_build`,
  converte i `file` negli oggetti `Path` delle sorgenti e delega
  `document_words`/`current_document_words`/`balance_issues`. La cache per
  revisione, l'invalidazione e la costruzione degli `IndexedSource` restano
  Python (impalcatura Fase 0).
- Verifica: 57 test mirati verdi (`test_latex_index`, `test_latex_caches`,
  `test_latex_checks`, `test_latex_checker_refactor`, differenziale), incluso
  il contratto che ogni `file` sia un `Path` identico a quello della sorgente
  e il riuso della cache.
- Prestazioni su un documento sintetico da 3 MB con 60.000 label: il build
  Rust puro scende a **123 ms** (era 2,6 s per una scansione quadratica),
  `get_latex_index` ibrido a **247 ms** contro **291 ms** del fallback (1,18×).
  La scansione `scan_document` passa da 2.575 ms a **17,7 ms**: `char_at` per
  ogni comando è stato sostituito da un contatore incrementale in
  `scan_document` e `iter_command_calls`.

---

## Diagnostiche dai log (`oxi-build::diagnostics`)

- `crates/oxi-build/src/diagnostics.rs`: port di
  `core/latex_external_tools.py::parse_latex_diagnostics` — formati ChkTeX
  (`Warning 1 in file line N`), lacheck tra virgolette e
  `file:line[:column]:`, severità dal campo o dal messaggio, deduplica,
  fallback sul file corrente. Anche `detect_latex_auxiliary_tools`
  (makeindex/nomencl/makeglossaries, con commenti esclusi).
- Cablati in `core/latex_external_tools.py` con fallback.
- Differenziale `tests/test_pq_latex_diagnostics_native.py` (21 test):
  20 seed di log casuali e 300 stringhe per i tool ausiliari, identici al
  Python; 13 test oracolo di `test_latex_external_tools.py` verdi.

---

## Quickfix ChkTeX (`oxi-latex::quickfix`)

- `crates/oxi-latex/src/quickfix.rs`: port di `core/latex_quickfixes.py` —
  comando seguito da spazio, spazio non separabile prima di `\ref`, `...`,
  virgolette tipografiche, delimitatori math inline/display. Edit in
  **caratteri**, applicazione in ordine inverso.
- Cablato in `core/latex_quickfixes.py` con fallback.
- Differenziale `tests/test_pq_latex_quickfix_native.py` (20 seed × 40 casi) e
  11 test oracolo verdi; il differenziale ha trovato una divergenza reale
  (ricerca della virgoletta in avanti, non all'indietro).

---

## Utility di testo (`oxi-latex::text`)

- `crates/oxi-latex/src/text.rs`: port di `core/latex_text.py` —
  `find_open_environments`, `count_words` (preambolo e comandi esclusi, classi
  `\w`/`\s` come Python), `is_in_math_mode` (delimitatori `$`, `$$`, `\(`,
  `\[`, ambienti math, commenti ed escape).
- Cablato in `core/latex_text.py` con fallback.
- Differenziale `tests/test_pq_latex_text_native.py` (32 test): 30 seed di
  documenti casuali con ambienti, commenti, math e Unicode, più i casi del
  conteggio parole; verdi anche i 16 test mirati di `test_latex_support.py`.

---

## Checker tabellare e TikZ (`oxi-latex::tabular`, `oxi-latex::tikz`)

- `crates/oxi-latex/src/tabular.rs`: port di `read_group`,
  `looks_like_length`, `separator_positions`, `multicolumn_counts`,
  `count_tabular_cols`, `count_row_cols`, `nth_ampersand_pos`,
  `extract_col_spec` (incluse le varianti `tabular*`/`tabularx`/`tabulary` e
  `colspec=` di tabularray), `excess_col_positions` e
  `tabular_column_issues`. Offset in **caratteri**.
- `crates/oxi-latex/src/tikz.rs`: port di `tikz_semicolon_issues`, con gli
  stessi confini tra comandi e la ricerca lineare del `;`.
- Cablati in `core/latex_checks.py` con fallback; i test oracolo esistenti
  restano verdi.
- Differenziale `tests/test_pq_latex_checks_native.py` (36 test): 25 seed di
  tabelle casuali (specifiche con `*{n}`, `p{}`/`>{}`/`@{}`, `X[...]`,
  `\multicolumn`, righe con `\hline`, commenti, `tblr` con `colspec`), 10
  seed di TikZ e 400 stringhe casuali sui primitivi. Verdi anche
  `test_latex_checks.py` (17) e i test di checker/magic comment (22).
- Nota: il kernel non onora il callback `cancelled` (la scansione è una sola
  passata veloce); l'output è identico.

---

## Classificatore label (`oxi-latex::labels`)

- `crates/oxi-latex/src/labels.rs`: port di `core/latex_labels.py`. Prefisso della
  chiave, poi sezione/ambiente più vicino nei 600 caratteri precedenti, con i
  commenti rimossi.
- Cablato in `core/latex_labels.py` con fallback; usato dall'indice e dal
  support adapter.
- Differenziale `tests/test_pq_latex_labels_native.py`: 300 contesti casuali
  (sezioni, ambienti, commenti, prefissi) identici al fallback; verdi anche i
  test dell'indice.

---

## Progetto LaTeX (`oxi-latex-project`)

- Nuovo crate **puro Rust** `crates/oxi-latex-project` (nessuna dipendenza da
  PyO3): port di `core/latex_project.py` per risoluzione del root (`% !TEX
  root`, subfiles, `.latexmkrc`, `\documentclass`, `main.tex` antenato,
  scansione con verifica degli inclusi), raccolta degli inclusi, magic comment
  (`program`, `TS-program`, `!BIB program`, `spellcheck`) e percorsi di output.
- `crates/oxi-latex-project-py` è solo l'adattatore temporaneo
  (`core.pq_latex_project_native`).
- Cablati nel Python **solo gli helper puri** (`resolve_relative_path`,
  `detect_*`, `get_output_directory`, `expected_pdf_path`); root e inclusi
  restano Python finché la cache per path+signature non ha un equivalente Rust.
- Differenziale `tests/test_pq_latex_project_native.py` (16 test): marker,
  subfiles, latexmkrc, documentclass autonomo, main antenato, documento
  antenato non correlato, inclusi annidati/import, limiti di profondità,
  encoding marker, output relativi/assoluti. Verdi anche i 12 test oracolo di
  `tests/test_latex_project.py`.
- Decodifica: UTF-8 con replacement; i costrutti cercati sono ASCII. La
  differenza con `chardet` è registrata in `docs/divergenze.md` (DIV-013).

---

## Osservazioni sull'oracolo (importanti)

1. **`.so` vecchio, non un bug del sorgente.** All'inizio
   `tests/test_latex_native.py` falliva. La causa era l'artefatto compilato
   (`core/_latex_native*.so`) più vecchio del `.cpp`: il corpo `verbatim` non
   veniva colorato, fix già presente nel sorgente. Dopo
   `python setup.py build_ext --inplace` il test passa. Nessuna modifica al
   codice 2.3.0.
2. **I checkpoint dello styler non sono uno stato autorevole.** In `$}%` e in
   altri casi, lo stato registrato dallo styler ai newline può differire da una
   scansione `_scan_state` fresca dall'inizio del documento. Succede anche nel
   Python puro (33 casi su 120 testi casuali) e nel C++ (81). È una cache
   euristica, non un invariante: i test non devono assumerlo. Il port Rust ha
   lo stesso comportamento della reference.
3. **Divergenza reale del C++** rispetto alla reference Python: in modalità
   math usa un insieme di caratteri speciali diverso, quindi `$}%` non colora
   `%` come commento. Registrata come `DIV-009` in `docs/divergenze.md`. Il port
   Rust segue la reference Python.

---

## Domande aperte per il maintainer

| # | Domanda | Opzioni | Raccomandazione |
|---|---|---|---|
| 1 | Quali tagli approvi? | vedi `requisiti.md` §10 | rinviare Oracle, formule, WYSIWYG, REST client, appunti, DAP |
| 2 | I plugin Python 2.x vanno supportati (D3)? | supporto via JSON-RPC / taglio | supporto minimo via JSON-RPC |
| 3 | Il toolkit desktop: GPUI o alternativa? | cancello al mese 2 | decidere **solo** con i criteri del gate |
| 4 | "Avvio < 80 ms": cache calda o fredda? | proposta: calda p50 80 ms, fredda p95 400 ms | accettare la distinzione (`P1`/`P1b`) |
| 5 | Le lingue diverse dall'inglese sono ~200 chiavi indietro: la parità include completarle? | sì / no | sì, ma dopo la parità funzionale |
| 6 | La licenza Apache-2.0 sostituisce definitivamente l'EUPL per le nuove release? | sì / tenere EUPL per il 2.3.0 copiato | sì (ADR-0005) |

---

## Blocchi

Nessun blocco tecnico. Il lavoro procede sui kernel della Fase 0, che non
dipendono dalle decisioni irreversibili ancora aperte.

---

## Registro delle sessioni

| Data | Cosa è stato fatto |
|---|---|
| 2026-12-09 | Creata la cartella, copiato il sorgente 2.3.0, scritti documenti v2, ADR, ledger e validatore; licenza consolidata su Apache-2.0 |
| 2026-12-09 | Sbloccata la rete cargo (CA del proxy); creato il workspace Rust; portato il lexer LaTeX con binding PyO3; integrazione nel lexer Python; test differenziali (60) e suite completa (910) verdi; benchmark: Rust 11,5x più veloce del Python, 9x più lento del C++ (ottimizzazione in corso) |
| 2026-12-09 | Ottimizzato il core (una sola passata per speciali+newline): 35,3 ms → 7,1 ms su 3 MB. P5 raggiunto (8,5 ms via binding, soglia 15 ms). 60 test differenziali verdi. Ledger `latex.lexer` → `done`. Clippy e fmt puliti |
| 2026-12-09 | Portata la guardia ReDoS (`oxi-regex` + `oxi-regex-py`), integrata in `core/safe_regex.py` con fallback; differenziale su 2000 pattern casuali e corpus: identico al Python; 36 test UI esistenti verdi |
| 2026-12-09 | Portato `core/text_search.py` (varianti tipografiche + NFC/NFD) nel kernel `oxi-regex`, integrato con fallback; differenziale su corpus e 400 query casuali identico al Python; 16 test della quick search verdi |
| 2026-12-09 | Portato `core/bibtex_parser.py` in `oxi-bibtex` + binding; integrazione con fallback; differenziale su corpus e 500 input casuali identico al Python; 25 test esistenti verdi. `oxi-encoding` rinviato in attesa di decisione (chardet vs chardetng) |
| 2026-12-09 | Portate le parti deterministiche dell'encoding (`oxi-encoding` + binding): BOM, UTF-16/32 senza BOM, campione, binary check; differenziale su file reali, encoding generati e 300 input casuali identico al Python. Studio del detector probabilistico: `chardet-rs` non è compatibile per confidenza, `chardet` Rust è LGPL → `chardet` resta (D-15) |
| 2026-12-09 | Collegato il kernel `format.rs` alla Python: binding `parse_bib_entries`/`format_bibtex`/`sort_bibtex`/`find_duplicate_keys`, integrazione con fallback in `core/bibtex_format.py`, differenziale su corpus di casi difficili e 300 input casuali identico al Python |
| 2026-12-09 | Portate le buste cifrate AEAD in `oxi-crypto` + binding, integrate nel plugin con fallback; differenziale: 21 test (round-trip incrociato, busta identica a salt/nonce fissi, legacy, errori, fuzz XOR/Caesar), 12 test di sicurezza verdi. Sub-agente in parallelo su `bibtex_format` |
| 2026-12-09 | Il binding crypto ora solleva lo stesso `InvalidTag` del Python (drop-in anche nelle eccezioni), scoperto da `test_spreadsheet_db_workers`: suite completa 1298 test verdi, clippy pulito |
| 2026-12-09 | Implementato `oxi-regex::python_compat` (classificazione, template di sostituzione, find_all/sub con regex e fancy-regex), binding con offset in caratteri; differenziale sui 41 pattern unici del §18: 0 divergenze, 52 test. Sub-agenti: corpus §18 estratto, analisi del parser LaTeX salvata in docs/analisi/latex-parser.md |
| 2026-12-09 | Creato `oxi-latex` (mask/strip commenti, gruppi bilanciati) e `oxi-latex-commands` condiviso; binding nel lexer; differenziale 27 test con 2 bug reali corretti. I primitivi a indice non sono cablati: conversione O(prefisso) quadratica, documentato in docs/analisi/latex-parser.md |
| 2026-12-09 | Portato `scan_annotations` in Rust (offset in byte interni, conversione ai bordi), binding e integrazione in core/latex_parser.py; 42 differenziali verdi, suite completa 1392 test verdi. Sub-agente in parallelo su oxi-config |
| 2026-12-09 | Sub-agente su `oxi-config`: parser INI di QSettings portato con oracolo PyQt6 (25 unit test + differenziale verdi). Non cablato in `config/settings.py` perche' le impostazioni sono dati utente (D-01) |
| 2026-12-09 | Portato `latex_tokenizer` (scan_document + viste) in `oxi-latex`, binding e integrazione con fallback; 43 differenziali verdi, suite completa 1393 test verdi, clippy pulito. Sub-agente in parallelo su oxi-cwl |
| 2026-12-09 | Sub-agente su `oxi-cwl`: port delle parti pure di editor/cwl.py; 72 pacchetti / 708 comandi / 110 ambienti identici al Python sul corpus reale, 19 test Rust verdi |
| 2026-12-09 | Cablato `oxi-cwl` in `editor/cwl.py` via `oxi-cwl-py` (`core.pq_cwl_native`): parsing e query preferiscono il kernel, fallback Python intatto; differenziale su 72 file e modello completo con 0 differenze, 25 test CWL verdi col kernel e senza |
| 2026-12-09 | Portato `latex_structure` in `oxi-latex` (fancy-regex), binding e integrazione con fallback; 38 test verdi tra differenziale e oracolo. Sub-agente in parallelo sull'integrazione CWL |
| 2026-12-09 | Portata l'espansione comandi di build in `oxi-build` + binding `core.pq_build_native`, integrata in `core/build_manager.py` con fallback; 58 differenziali verdi, 68 test esistenti verdi (il fallimento di `test_latex_profiles` dopo `test_build_manager` esiste anche nel repo originale: isolamento tra test preesistente). Workspace Rust: 126 test verdi |
| 2026-12-09 | Implementato `oxi-search` (matcher di Find in Files) + binding `core.pq_search_native`, integrato in `_search_text` e nella scansione occorrenze con fallback. `python_compat` traduce `\w`, `\s`, `\b`, `\B` sull'insieme esatto di Python e replica i match vuoti di Python 3.7+; boundary ibrido ASCII/esatto. Differenziale 25 test, 34 Find in Files e 36 comportamentali verdi; 29,5 ms vs 120,4 ms su 3 MB; clippy e fmt puliti |
| 2026-12-09 | Creato `oxi-latex-project` (Rust puro) per root, inclusi, magic comment e output LaTeX; binding temporaneo e helper puri cablati con fallback. Differenziale 16 test + 12 oracolo verdi. |
| 2026-12-09 | Portato `latex_labels` in `oxi-latex::labels`, cablato con fallback; differenziale su 300 contesti casuali e test indice verdi. |
| 2026-12-09 | Portati checker tabellare e TikZ in `oxi-latex` (tabella: specifiche, multicolumn, excess; TikZ: punti e virgola), cablati con fallback. Differenziale 36 test + 17 oracolo + 22 checker verdi. |
| 2026-12-09 | Checkpoint: committati e pushati `oxi-search` (matcher+walker), `oxi-latex-project`, label e checker tabellare/TikZ. Tutti i differenziali mirati verdi; prossimo passo l'indice condiviso. |
| 2026-12-09 | Portate `latex_text` in `oxi-latex::text` (ambienti aperti, conteggi, math mode), cablate con fallback; 32 differenziali + 16 test mirati verdi. |
| 2026-12-09 | Portato `LatexIndex` in `oxi-latex::index` (Rust puro) e aggiunto il differenziale su 20 seed multi-sorgente + progetto con bibliografia (21 test). Non ancora cablato nella cache Python. |
| 2026-12-09 | Creato `oxi-syntax` (U1): `Style` e `classify` identici a `editor/pygments_lexer.py`, verificati su tutti i tipi token Pygments, le mappe tema e 1000 percorsi casuali. |
| 2026-12-09 | `oxi-syntax`: aggiunti i metadati delle 12 lingue (estensioni, display, commenti) e il lookup case-insensitive; differenziale portato a 4 test verdi. |
| 2026-12-09 | U0 sintassi: generatore e fixture dei 12 lexer Pygments (759 regole match, 119 include), post-filtri e pattern non supportati; corretto il falso POSIX di `python_compat`. |
| 2026-12-09 | Ottimizzazioni: `is_in_math_mode` non usa piu' `byte_at` per iterazione (O(n) invece di O(n^2)); `label_contexts` mappa carattere->byte in una passata per sorgente. |
| 2026-12-09 | Cablato l'indice Rust in `core/latex_index.py` con `_from_native` e fallback; file come `Path`, document_words/balance nativi, cache Python invariata. 57 test mirati verdi. |
| 2026-12-09 | Eliminate due quadratiche: `char_at` per comando in `scan_document`/`iter_command_calls` (2.575->17,7 ms su 3 MB) e ricerche lineari nei label. Indice ibrido 247 ms vs 291 ms; build Rust 123 ms. |
| 2026-12-09 | P5 verificato sui file reali: OBSSv2 10,8 ms e SADE 13,7 ms (soglia 15). Lookup table per i byte speciali e parsing unico degli ambienti; 58 test lexer/differenziali verdi. |
| 2026-12-09 | U3 sintassi: pipeline `style` con cache, Go/Rust cablati nell'editor (38 ms vs 158 ms); 41 differenziali token + 3 stile + 19 test lexer verdi. Rimosso un trace temporaneo. |
| 2026-12-09 | Proposta del maintainer: saltare la Fase 2 e passare direttamente alla Fase 3; registrata come proposta, ADR-0003 ancora vigente finché non confermata. |
| 2026-12-09 | Portati i quickfix ChkTeX in `oxi-latex::quickfix`, cablati con fallback; 20 seed × 40 casi + 11 test oracolo verdi. |
| 2026-12-09 | Portate le diagnostiche dei log in `oxi-build::diagnostics`; 21 differenziali + 13 oracolo verdi. Ledger corretto sul sorgente reale. |
| 2026-12-09 | Portato `LineEnding.detect` in `oxi-encoding`; differenziale 20 seed × 200 testi verde. |
| 2026-12-09 | Harness P2 `bench_typing.py` su 1 MB: p50 5,86 ms, p99 9,42 ms (proxy evento→restyle, offscreen). |
| 2026-12-09 | Wheel self-contained Linux: 10 moduli nativi, installato in venv pulito senza deps; workflow 3 OS pronto. |
| 2026-12-09 | Decisione D-04: desktop-first con gpui-kit/GPUI (Apache-2.0); ADR-0006 accettata, ADR-0003 superato. |
| 2026-12-09 | Cablato il Replace su file intero a `python_compat.sub` via `core.text_search.regex_subn`: pattern lineari sul kernel (`\d+` 3,8x, `\s+` 1,6x), pattern fancy in Python per non regredire (`\b\w+\b` 3,3x più lento); 57 differenziali + 86 test replace/search verdi. |
| 2026-12-09 | Sintassi: chiuse le 12 lingue (Haskell, Elixir, TOML inclusi), post-filtri PHP/Swift/Elixir, `#pop` nei push e ancore `^`; 119 test Python + test Rust verdi. Il percorso Rust resta dietro flag per le regole fancy quadratiche. |
| 2026-12-09 | Avviata la preparazione UI: analisi in `docs/analisi/ui-desktop.md` (contratto `oxi-ui-model`, spike `oxi-desktop`, 12 unità U0-U11, 7 domande al maintainer). |
| 2026-12-09 | Test-oracolo UI U0 (35 test) e modello `oxi-ui-model` U1 (17 test Rust): tab, MRU, ConfirmClose, close others/all; `PQ_DISABLE_NATIVE=1` e workflow CI Linux per nativo+fallback. Suite: 1743 nativo / 977 fallback, 0 fail. |
| 2026-12-09 | Sintassi: guardia lineare per le regole fancy (Haskell 13 s → 26 ms, Elixir 65 → 2,2 ms, Swift 42 → 1,6 ms su 8 KB), `bygroups` con lookahead finale, 7 lingue accese di default; restano Rust/PHP/Scala/R/Julia su C++/Pygments. 10 differenziali di stile e 12 di token verdi. |
| 2026-12-09 | Baseline anti-regressione relativa (`tools/bench/regression.py`): LaTeX 0,012, Find in Files 0,136, sintassi 0,206 rispetto al Python; tre corse entro ±2%, soglia +5% in CI. |
| 2026-12-09 | Checkpoint `5e623c2`: 12 lingue sintassi (7 Rust di default), replace su kernel lineare, fallback `PQ_DISABLE_NATIVE` verde (977 pass), 35 test UI U0 + crate `oxi-ui-model` U1, baseline P11 relativa in CI. Suite nativa 1750 pass, 0 fail. |
| 2026-12-09 | U2 UI: generatore `tools/oracle/gen_ui_tables.py` e fixture (193 azioni ordinate, 17 temi built-in, mappa stili LaTeX/Pygments); 6 test verdi. Gate G0 Linux chiuso con deroghe registrate (P2 proxy, wheel Win/mac rinviate, regressione relativa). |
| 2026-12-09 | Toolkit desktop: gpui-kit/GPUI scartato (gpui-pre pre-rilascio, DropGuard instabile, gpui 0.2.2 non compila); benchmark 100k–4GB in `docs/bench/ui-frameworks.md` (iced p95 <=2 ms vs GPUI ~33 ms, 6,9 MB vs 36 MB); ADR-0007, spike iced U3 verde. |
| 2026-12-09 | Guscio iced U3: menubar esportata dalla QMenuBar reale (`fixtures/ui/menubar.json`, 13 menu, 494 voci, 31 sottomenu, 85 separatori, profondità 3), rendering con sottomenu, tab e statusbar da `oxi-ui-model`; test di stabilità del fixture. LaTeX resta dinamico (nascosto senza .tex). |
| 2026-12-09 | Viewport `oxi-editor-view` (U5, sola lettura): mmap + indice sparso, solo righe visibili, spacer per la barra; 9 test Rust. Integrato in `oxi-desktop` sopra 2 MB, `text_editor` sotto; OBSSv2 si apre senza i ~20 s del caricamento integrale. |
| 2026-12-09 | Menu con icone: 164 icone reali (97 PNG deduplicati, ISC/Lucide) embeddate in `src/icons.rs`; generatore `gen_menu_icons_rs.py` con `--check`, test di stabilita`. Attribuzione in NOTICE. |
| 2026-12-09 | Palette comandi (Ctrl+Shift+P) con le 193 azioni reali, filtro, selezione da tastiera e dispatcher condiviso con la menubar; icone della menubar embeddate. |
| 2026-12-09 | Sintassi: guardia relaxed + lookbehind, tutte le 11 lingue sotto 3,5 ms su 8 KB (Rust 20->3,4; Scala 200->3,4; R 65->1,3; Julia 630->2,7; PHP 341->1,5 ma resta su C++ per startinline). Default Rust esteso a 11 lingue; 82 test verdi. |
| 2026-12-09 | Guscio: scorciatoie globali Ctrl+N/W/Q/Tab (MRU), pulsanti di chiusura sui tab, palette che esegue il dispatcher dei menu. Screenshot verificati. |
| 2026-12-09 | Checkpoint UI: guscio iced con menubar 2.3.0 (494 voci, icone reali), palette Ctrl+Shift+P, tab con ×, scorciatoie Ctrl+N/W/Q/Tab, statusbar con righe/byte, viewport mmap fino a 4 GB. Suite 1767 nativo / 991 fallback. |
| 2026-12-09 | Apertura file da dialogo nativo (`rfd`, xdg-portal) oltre che da CLI; i file aperti passano da `oxi-ui-model` e dal viewport/text_editor. |
| 2026-12-09 | Toolbar con icone reali, schiarite a runtime per il tema scuro; titolo finestra dinamico con `*`; palette con scorciatoie allineate. |
| 2026-12-09 | Chiusura protetta: `ConfirmClose` di oxi-ui-model collegato a una modale Discard/Cancel; nessun tab modificato viene piu` scartato in silenzio. |
| 2026-12-09 | Checkpoint finale: UI iced con menubar 2.3.0 e icone, toolbar, palette, tab, modale di chiusura, apertura file, viewport 4 GB; sintassi 11 lingue Rust. `cargo test --workspace` verde (escluso oxi-desktop), Python 1767 nativo / 991 fallback, ledger 28 voci. |
| 2026-12-09 | Salvataggio atomico UTF-8 (permessi preservati) e Undo/Redo per i documenti piccoli; Ctrl+S/Z/Y/O; apertura non-UTF-8 rifiutata senza scritture pericolose. |
| 2026-12-09 | `oxi-session`: parser/validator read-only di session.json (tab, buffer, spreadsheet, layout tiling) con 5 test; nessuna scrittura finche` D-01 non e` decisa. |
| 2026-12-09 | `oxi-desktop` ripristina i tab da `session.json` all'avvio (read-only, senza scrivere formati); layout e cursori restano fuori. |
| 2026-12-09 | Indice LaTeX incrementale: cache per sorgente/IndexedSource/Path e scelta Python-per-piccoli/nativo-per-grandi; 4 file/600 sezioni: 7,17 -> 4,96 ms per file modificato, cold 10 ms. 19 test verdi. |
| 2026-12-09 | Verifica finale: Rust workspace verde (escluso oxi-desktop), Python 1767/991, ledger 29 voci con 0 errori. `latex.index` chiuso: 4,96 ms per file su 4, cold 10 ms. |
| 2026-12-09 | `oxi-text`: buffer UTF-8 con piece table (mmap/owned), edit batch atomico, undo/redo a transazioni, offset byte/char/UTF-16; 7 test inclusi 10.000 cursori in una transazione <16 ms. |
| 2026-12-09 | Encoding Rust completo (BOM, UTF-8, chardetng + round-trip, needs_review): 9 test e DIV-014/015/016/017. Config TOML schema 1 + import QSettings in `[legacy]`: 14 test. |
| 2026-12-09 | Il nuovo editor si chiama **OxiPad** (ADR-0011); titolo finestra e README aggiornati. I crate restano `pq-*` fino al rename meccanico. |
| 2026-12-09 | OxiPad usa `oxi-editor` (canvas + oxi-text) al posto di text_editor/oxi-editor-view: editing reale, cursore/selezione, undo/redo, file grandi in mmap. 14 test; integrazione verificata su piccolo.tex e OBSSv2. |
| 2026-12-09 | OxiPad apre file non UTF-8 con `oxi-encoding` (detection Rust) e li mostra in sola lettura; UTF-8 resta mmap/editabile. |
| 2026-12-09 | OxiPad salva preservando l'encoding (encode_text in oxi-encoding): Latin-1 modificato e riscritto in Latin-1, BOM/UTF-16/32 round-trip testati. Statusbar con cursore reale. |
| 2026-12-09 | Find in file (Ctrl+F) in OxiPad: 687 occorrenze su OBSSv2, selezione e scroll alla prima; Invio/Shift+Invio, Esc. |
| 2026-12-09 | Checkpoint OxiPad: core Rust `oxi-text`/`oxi-editor`/`oxi-encoding`/`oxi-config`/`oxi-session`; editor canvas editabile, file grandi mmap, encoding preservato, Find, menu/toolbar/palette. Rust workspace verde, Python 1767/991, ledger 31 voci. |
| 2026-12-10 | Highlight sintattico in OxiPad: `oxi-editor::highlight` calcola solo le righe visibili, riusa `oxi-latex-lexer` (stato math/ambienti con checkpoint) e `oxi-syntax` (finestra dal più vicino separatore vuoto). Colori dal tema Dark 2.3.0. 8 test differenziali; p99 0,15 ms/frame su OBSSv2, cold 6 ms al salto. Screenshot verificato. |
| 2026-12-10 | Rinomina meccanica del workspace `pq-* → oxi-*` (crate, cartelle, import Rust, CI, docs); i cdylib Python mantengono il nome `pq_*_native` come ponte finché esiste il fallback. Binario desktop `oxipad`. |
| 2026-12-10 | Pannelli OxiPad: file browser con navigazione, outline LaTeX dalle sezioni dell'indice, build (latexmk/pdflatex) con log, terminale con comandi nella cartella del documento, preview testo/PDF. Layout persistente con sidebar e pannello inferiore. |
| 2026-12-10 | Impostazioni collegate alla UI: font, tab width, numeri di riga, tema Dark/Light, toolbar, statusbar, ripristino sessione; salvataggio TOML e import QSettings una tantum con backup. |
| 2026-12-10 | Sessione OxiPad versionata (`schema=1`) con tab, cursore e pannelli; salvataggio atomico con `.bak` alla chiusura e ripristino all'avvio. Modale di chiusura globale per documenti modificati. |
| 2026-12-10 | `oxi-plugin`: manifest, firma Ed25519 obbligatoria, runtime wasmi con memoria/fuel limitati, capability solo dichiarate, ABI JSON v1, tool `oxipad-plugin-sign`, test negativi. Plugin integrati Rust: text tools e encrypt AEAD, pannello Plugins nella UI. |
| 2026-12-10 | Preview: Markdown col widget nativo iced; PDF con `oxi-pdf` (hayro, puro Rust, CPU), prima pagina rasterizzata e cache per tab. Verificato su PDF reale; nessuna WebView. |
| 2026-12-10 | Find in Files nel pannello Find (Ctrl+Shift+F): walker e matcher `oxi-search`, risultati raggruppati per file, apertura alla riga. Verificato su due sorgenti .tex. |
| 2026-12-10 | Replace globale con conferma e scrittura atomica; outline di progetto con inclusi; clipboard Ctrl+C/X/V con cronologia; plugin Rust Git, Hex, Compare e Formatter. Corretto il gate tastiera (gli input non modificano più il documento) e il flag "modificato" sui soli cambi di revisione. |
| 2026-12-10 | PDF viewer completo: conteggio pagine, navigazione e zoom con rendering per pagina; diagnostiche di build cliccabili dal log. |
| 2026-12-10 | Buffer non salvati persistiti nella sessione (contenuto, cursore, path) e ripristinati come dirty; splitter mouse per sidebar e pannello inferiore con dimensioni salvate. |
| 2026-12-10 | File browser ad albero espandibile; PDF viewer con pagine/zoom; diagnostiche build cliccabili. |
| 2026-12-10 | `oxi-http` (ureq) e plugin REST GET / Wikipedia: solo http(s), timeout, cap 2 MiB, capability `net`, azione esplicita. |
| 2026-12-10 | LanguageTool (POST form), client LSP one-shot (texlab/rust-analyzer/pylsp/gopls/tsserver) con diagnostiche cliccabili, spreadsheet CSV/TSV con parser tollerante. README e CI dichiarano e verificano il desktop Python-free; Pygments resta solo oracolo/fixture, non runtime. |
| 2026-12-10 | Plugin AI OpenAI-compatibile con endpoint/chiave/modello da ambiente. Build predefinita senza crate `*-py`: restano opt-in solo per l'oracolo Python. |
| 2026-12-10 | Plugin database (Limbo), FTP (suppaftp), rich text (Markdown); LSP completion/hover con popup; vista tabellare CSV/TSV nel pannello Data. Spike syntect documentato: 6/12 lingue, 10–130 ms, non adottato. |
| 2026-12-10 | Highlight Markdown (titoli, liste, citazioni, codice inline/fence, link, grassetto/corsivo, tabelle, task list, immagini, HTML); tabella CSV/TSV editabile con selezione cella, add/remove righe e colonne, cambio delimitatore, import e salvataggio. |
| 2026-12-10 | Import valori da XLS/XLSX/ODS con calamine (niente formule): il primo foglio diventa un buffer CSV editabile. Salvataggio vincolato a CSV con modale di avviso; origine persistita nella sessione. GitHub Actions disattivata su richiesta del maintainer; workflow `tests` in `disabled_manually`. |
| 2026-12-10 | Apertura ODT come Markdown con `oxi-odf` (quick-xml): titoli, paragrafi, liste, tabelle; salvataggio solo `.md` con avviso. ODS continua a essere letto come tabella di valori. |
| 2026-12-10 | Rimosso il packaging Python legacy (wheel, setup, AppImage/deb/Flatpak, installer Windows, workflow di release) e `tools/build_wheel.py`; aggiunti `pytest.ini` e `tools/install_native.sh` per l'oracolo. La build predefinita è solo Rust. |
| 2026-12-10 | Aggiunto ODT→Markdown con `oxi-odf` (quick-xml) e ODS→valori; salvataggio vincolato `.md`/`.csv` con avviso. Actions disattivate su richiesta del maintainer. Handoff per altro computer in `docs/handoff.md`. |
| 2026-12-10 | Find in Files: aggiunti filtri glob ed esclusioni `fnmatch` nel pannello Find (`Filtro`/`Escludi`, separati da `;`), applicati sia alla ricerca sia alla sostituzione globale; default filtro `*.py;*.txt;*.md;*.tex`. Walker `oxi-search` esteso con `exclude_filters` e 2 test, `oxi-search-py` allineato; `cargo check -p oxi-desktop` e clippy dei crate toccati verdi. |
| 2026-12-10 | Selettore/override lingua nell'editor: indicatore cliccabile in statusbar e scorciatoia `Ctrl+Alt+L` per ciclare Plain/LaTeX/Markdown/12 linguaggi; ri-esportate le `languages` da `oxi-editor`, 2 test desktop e 28 test editor verdi. |
| 2026-12-10 | File browser: gli inclusi del progetto LaTeX attivo sono evidenziati con icona piena e sfondo distinto; helper `active_latex_sources` condivisa con l'outline, path canonici nel campo `project_includes`. Test desktop verdi, clippy pulito. |
| 2026-12-10 | Pannello Data: aggiunto `Salva come…` con filtro CSV/TSV; il delimitatore segue l'estensione scelta (TSV = tab, altrimenti virgola), percorso aggiornato e origine import rimossa prima del salvataggio. Test desktop verdi, clippy pulito. |
| 2026-12-10 | Profili build: chiave `build/engine` (latexmk/pdflatex) nello schema `oxi-config`, pulsanti nel pannello Build e comando eseguito di conseguenza; latexmk mantiene il fallback a pdflatex. Test config/desktop verdi, clippy pulito. |
| 2026-12-10 | Fuzz deterministico di `oxi-text`: 200 edit casuali (insert/replace/delete, Unicode e newline) confrontati con un modello `String`, undo completo fino all'originale e redo fino allo stato finale. 8 test buffer verdi. |
| 2026-12-10 | SyncTeX bidirezionale: nuovo crate `oxi-synctex` (wrapper CLI `synctex view/edit`, parser puri testati), `page_dimensions` in `oxi-pdf`, `source_position` in `oxi-editor`, pulsanti `TeX→PDF`/`PDF→TeX` nel pannello Preview. Test parser + integrazione reale con TeX Live verdi. |
| 2026-12-10 | Minimap laterale canvas (campiona le righe, colori tema) e toggle persistito `editor/show_minimap`; toggle `editor/word_wrap` persistito ma rendering word wrap ancora da collegare. Nota UI: menu da rifinire esteticamente. |
| 2026-12-10 | Menu a tema con hover, supporto Typst (highlight `typst-syntax`, build/preview via CLI `typst`), SyncTeX inverso al click sul PDF con overlay canvas. Word wrap resta da collegare al modello righe visuali. |
| 2026-12-10 | Word wrap prima iterazione: `Editor` espone `set_word_wrap`/`wrap_width`/`visual_line_count`/`line_at_visual_row`; la view disegna righe visuali e il click le mappa. Limiti: in wrap la selezione/highlight/navigazione verticale restano su righe logiche. |
| 2026-12-10 | Word wrap completato come prima versione: navigazione verticale tra righe visuali, selezione per riga visuale, highlight per riga visuale. Il wrap è ancora a colonne fisse; il wrap a parole è il prossimo miglioramento. |
| 2026-12-10 | Word wrap a parole: indice `wrap_row_starts`, break sugli spazi, righe visuali inesistenti gestite. Lo spazio che precede il break resta incluso nella riga precedente. |
| 2026-12-10 | Word wrap: spazi finali nascosti al break; menu top-level con hover e bordo. |
| 2026-12-10 | Fuzz encoding deterministico per round-trip con BOM; TODO P2 aggiornato a misura frontend iced (GPU present da strumentare). |
| 2026-12-10 | Aggiunto `tools/ledger_acceptance.py`; valutazioni `biblatex`/`lopdf`/tree-sitter registrate nel TODO. |
| 2026-12-10 | Fuzz deterministico di `oxi-bibtex` (800 input casuali, no panico, invarianti chiavi/entry). |
| 2026-12-10 | UI: menubar e dropdown più curati (altezza, padding, hover, shortcut attenuati); pannello Impostazioni ridisegnato con helper tipizzate, sezioni e pulsanti tema-aware. |
| 2026-12-10 | Menubar rifatta (ADR-0013): modello `menu.rs` con azioni reali (≈150 voci, tutte funzionanti), scorciatoie unica fonte per menu e tastiera, palette dalle stesse voci, menu LaTeX/Markdown contestuale, Plugin dinamico, Finestre, file recenti, Vai alla riga, Sostituisci nel file, operazioni su righe/maiuscole (`textops.rs`). Resa nuova (`menu_view.rs`): colonne allineate, larghezze dal contenuto, sottomenu dentro la finestra, navigazione F10/frecce/Invio/Esc. 375 test workspace verdi. Analisi: `docs/analisi/menu.md`. |
| 2026-12-10 | Menu in stile Qt Fusion come NotePadPQ (barra piatta, angoli vivi, caselle ☑/☐ e radio). Collaudo `menu_audit.rs`: 240/240 voci eseguite davvero (latexmk, synctex, texlab, git, rustfmt) con verifica dell'effetto, scorciatoie e navigazione da tastiera. Corretti 5 difetti preesistenti: plugin con `output` rifiutati, Git senza cartella, rustfmt con intestazione, build senza `-synctex=1`, Trova precedente. Workspace 378 test verdi. |
| 2026-12-10 | Profilo `fast` (opt-level 3, niente LTO, 16 codegen-units, incrementale): ricompilazione dopo una modifica 2,6 s contro 4 min 52 s della release; P2 p50 1,46 ms contro 0,47 ms (sotto il budget). `install.sh` usa `fast`, `PROFILE=release` per la build piena. mold provato: nessun guadagno (Rust 1.97 usa già lld). |
| 2026-12-10 | Menu **Righe** portato da NotePadPQ: ordinamenti alfabetici senza distinzione di maiuscole e stabili, lunghezza, casuale, duplicati, righe uniche/kept, vuote/spazi, ogni N-esima. `textops.rs` con 19 test; dialoghi «Ordina righe…» (5 criteri) e «Rimuovi ogni N-esima…» (2–100); le voci per riga lasciano il menu Testo. Parity `Lines`: 13/13 ok. `cargo test -p oxi-desktop` verde. |
| 2026-12-10 | Parità menu 355/464 (8 non applicabili): pannello anteprima **a destra** ridimensionabile e persistito in sessione (tolto dal pannello inferiore); menu **Strumenti** con macro (registra/ferma/esegui/N volte/salva/carica), sessioni nominate (salva/carica dal vivo), confronto file, selettore colore, tester regex, convertitore numerico, statistiche colonna, Lorem Ipsum, converti testo (ROT13/URL/Base64/HTML/Hex), ricarica configurazione, terminale qui; Documento: auto-rientro, auto-chiusura parentesi/virgolette, auto-indent su incolla, 12 codifiche al salvataggio (verificate byte per byte), fine riga LF/CRLF/CR, BOM, clone, attività Markdown, indice TOC, wikilink, backlink, frequenza parole, obiettivo di scrittura, rimozione marcatori/errori. File: modelli C/C++/JavaScript/report, apri file selezionato, diff col salvato, proprietà. Testo: grassetto/corsivo/barrato per linguaggio, avvolgi in ambiente, a capo. Cerca: segnalibri. Visualizza: pannello caratteri, riferimenti LaTeX globali. `cargo test -p oxi-desktop` verde con collaudo esaustivo; parity minima alzata a 355. |
| 2026-12-10 | Parità menu **375/464** (8 non applicabili, 81 mancanti). Chiusi i 20 mancanti LaTeX dell'area bibliografia/tabelle/strumenti: `latex_tools.rs` con parser tabelle (`&`, `\\`, `\hline`, `\midrule`, `\multicolumn`), modifica righe/colonne in un passo di annullamento, estrazione chiavi `.bib` e metadati per «Scegli citazione», BibTeX Wizard a campi, import `.bib`, dashboard/ricette/toolchain reali, ChkTeX/lacheck/latexindent/tex-fmt su file temporaneo, makeindex/makeglossaries/nomencl nella cartella del documento, ChkTeX automatico al salvataggio (`latex/chktex_background`). 20 nuove voci collaudate in `menu_audit`; `PARITY_OK_MIN` 355→375. |
| 2026-12-10 | Visualizza: **spazi/tab visibili** (`·`, `→`) e **fine riga** (`¶`), **modalità senza distrazioni** (F11, nasconde barre/pannelli senza perdere le impostazioni), **macchina da scrivere** (riga del cursore al centro), **Project Manager** (scheda Progetto con sorgenti LaTeX o file del browser), **anteprima minimappa al passaggio del mouse**, **Git gutter** e **Git blame per riga** (`git diff --unified=0`, `git blame --line-porcelain`, con cache per revisione e throttle). Parity minima alzata a 363. |
| 2026-12-10 | Visualizza: **Personalizza barra degli strumenti…** (overlay per mostrare/nascondere i pulsanti, persistito in `toolbar/items`), **Barra di ricerca rapida** (campo nella toolbar, `view/quick_search`, Invio/◀/▶ riusano il motore Trova) e **Margine di piegatura** (`editor/show_fold_margin`, frecce ▾/▸ nel gutter e clic per piegare/espandere le regioni di `fold_regions`). Parity menu **445/464**; `PARITY_OK_MIN` 442→445. `cargo test -p oxi-desktop -p oxi-editor` verde, clippy verde. |
| 2026-12-10 | Parità menu **455/464** (8 non applicabili, 1 mancante: `reStructuredText` documentato). Completati in parallelo: Righe; Strumenti (macro/sessioni/confronto/colore/regex/numeri/statistiche/Lorem/converti/shortcut/terminale); Documento (encoding byte-per-byte, EOL/BOM, auto-rientro/chiusura/incolla, clone, task, TOC/wikilink/backlink, frequenza/obiettivo, tipografia, focus paragrafo, tail -f, fold, tipi di file); File (modelli, apri selezionato, diff, proprietà, pagina, stampa, PDF, export, recenti); Testo (markup/commenti/tabelle/colonne/wrap/smart indent/format); Cerca (segnalibri, vai a, documenti aperti, parentesi); Visualizza (anteprima a destra, caratteri, refs LaTeX, whitespace/EOL, focus/typewriter, project manager, minimappa hover, git gutter/blame, split view, toolbar, ricerca rapida, fold margin); Compila/Run (build annullabile, profili, aux, draft, trigger, errori, LSP def/refs/rename/format); LaTeX (citazioni/BibTeX/tabelle/strumenti progetto); Edit (multicursore); Aiuto; +18 linguaggi Pygments (Ruby/YAML token-identici). Prestazioni: highlighter incrementale, tasto→fine draw 6,04→2,39 ms p50 e p99 12,09→6,33 ms, outline 30,9→8,4 ms (`docs/bench/typing-latency.md`). Verificatori indipendenti: fix a ricarica senza conferma, build sul root LaTeX e salvataggio pre-build, sessioni senza perdita dati, rename LSP canonico, nomencl, path plugin, permessi, troncamento HTTP. `cargo test --workspace`, clippy e fmt verdi; `PARITY_OK_MIN=455`. |
| 2026-12-10 | Verifica indipendente Cerca/Visualizza/Documento: corretti difetti reali con test di regressione — «Segui file» non sovrascrive più modifiche non salvate; F3 ignora occorrenze calcolate su un altro documento; gutter/blame Git si caricano all'avvio e dal file browser (non solo al cambio tab); lo zoom sincronizzato della vista divisa persiste (`view/split_sync_zoom`); BOM UTF-8 coerente tra menu Codifica, casella BOM e proprietà; backlink Markdown esatti (niente falsi positivi `[[notebook]]`, inclusi i `.markdown`) e wikilink che conservano le estensioni non Markdown; ripristinato «Automatico» nel tipo di file e le 6 lingue del dizionario. 99 test `oxi-desktop` verdi, clippy pulito. |
| 2026-12-10 | Chiusura sessione: master `17a2901`, parità **455/464** (8 non applicabili, 1 mancante RST). Unito `verify2` con 9 fix (tail -f senza perdita dati, F3 per documento, git all'avvio/dopo salvataggio, BOM coerente, backlink/wikilink, zoom sync split, Set File Type Auto, 6 dizionari) e test di regressione. Restano due lavori in corso salvati come snapshot nei branch `agent/profiles-20261210` (`e5b443a`, segnalazione #1 profili di compilazione completi) e `agent/verify4-20261210` (`b5d707a`, verifica UI trasversale). Rilievi aperti e istruzioni di ripresa in `docs/handoff-menu.md` e `docs/segnalazioni.md`. Suite completa da rilanciare alla ripresa, come richiesto dal maintainer. |
