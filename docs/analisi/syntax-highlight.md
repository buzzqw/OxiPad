# Analisi per sostituire Pygments (`editor.syntax-highlight` → `oxi-syntax`)

> Prodotta da un sub-agente in sola lettura il 2026-12-09. Nessun codice, test
> o altro documento modificato; nessun test eseguito. Fonti: `AGENTS.md`,
> `docs/{stato,requisiti,decisioni,divergenze,architettura}.md`,
> `docs/ledger.toml`, `editor/pygments_lexer.py`, `editor/lexers.py`,
> `native/code_native.cpp`, `native/generate_code_tables.py`,
> `plugins/compare_plugin.py`, `editor/autocomplete.py`, `config/themes.py`,
> `tests/test_{pygments_lexer,perf_regressions,lexer_lifecycle,autocomplete_languages}.py`.
> Pygments installato nell'ambiente: **2.18.0** (`pyproject.toml:31` chiede
> solo `>=2.10`).

---

## 1. Censimento

### 1.1 `editor/pygments_lexer.py` (355 righe)

**Costanti pubbliche (il contratto verso Scintilla e i temi)**

| ID | Nome (`:32-52`) | Chiave tema (`_STYLE_TO_TOKEN_KEY`, `:75-93`) |
|---|---|---|
| 0 | `S_DEFAULT` | `default` |
| 1 | `S_KEYWORD` | `keyword` |
| 2 | `S_KWTYPE` | `keyword2` |
| 3 | `S_BUILTIN` | `identifier` |
| 4 | `S_COMMENT` | `comment` |
| 5 | `S_DOCSTR` | `comment_block` |
| 6 | `S_STRING` | `string` |
| 7 | `S_NUMBER` | `number` |
| 8 | `S_OPERATOR` | `operator` |
| 9 | `S_FUNCTION` | `function` |
| 10 | `S_CLASS` | `class_name` |
| 11 | `S_DECORATOR` | `decorator` |
| 12 | `S_NAMESPACE` | `keyword` (stesso colore delle keyword) |
| 13 | `S_PREPROC` | `preprocessor` |
| 14 | `S_ESCAPE` | `string_raw` |
| 15 | `S_ERROR` | `unclosed_string` |
| 16 | `S_COMMENT_LINE` | `comment` (stessi colori di 4, ma punto di ripartenza sicuro) |

`_STYLE_NAMES` (`:54-72`) dà le descrizioni (`description(style)`).
`NATIVE_LANGUAGES` (`:23-25`) = `_code_native.languages()` o vuoto.

**Classificazione token → stile** (`_classify_token`, `:103-137`): catena
ordinata, il primo che corrisponde vince. Conseguenze non ovvie da replicare:

- `Keyword.Type` prima di `Keyword`; `Keyword.Namespace`/`Keyword.Pseudo`/
  `Keyword.Constant` → `S_KEYWORD`.
- `Comment.Preproc` e `Comment.PreprocFile` → `S_PREPROC` (prima di `Comment`).
- `Comment.Single` → `S_COMMENT_LINE`; ogni altro `Comment.*` (Multiline,
  Special, Hashbang) → `S_COMMENT`.
- `String.Doc` prima di `String.Escape` prima di `String` (Affix, Interpol,
  Char, Regex… → `S_STRING`).
- `Name.Class`, `Name.Function` (anche `.Magic`), `Name.Decorator`,
  `Name.Namespace`, `Name.Builtin` (anche `.Pseudo`); ogni altro `Name.*`
  (Variable, Constant, Attribute, Tag, Exception, Other) → `S_DEFAULT`.
- `Operator` (anche `.Word`) → `S_OPERATOR`; `Punctuation` → `S_DEFAULT`.
- `Error` solo per **identità** (`ttype is Error`, `:135`): i sottotipi di
  Error, se esistono, vanno a default.
- Cache per tipo (`_STYLE_CACHE`, `:100`) — solo ottimizzazione.

**Classe `PygmentsLexer(QsciLexerCustom)`** (`:148-355`)

- `__init__(alias, lang_name, parent)`: carica il lexer Pygments con
  `stripnl=False, stripall=False, ensurenl=False` (`:189`); per `php` anche un
  secondo lexer `startinline=True` (`:191-193`). Se l'alias non esiste,
  `_pygments_lexer = None` e `lexers.py:576` rifiuta il lexer.
- `language()`, `description(style)`.
- `styleText(start, end)` (`:206-235`): algoritmo a finestra.
  1. `end = min(max(end, start+1), total)`;
  2. `restart = _restart_position(start)`: risale riga per riga finché lo stile
     del byte **prima** dell'inizio riga è in `{S_DEFAULT, S_COMMENT_LINE}`
     (`:178`), al massimo 256 KB (`:180`); altrimenti riparte dal bordo;
  3. `limit = _line_end_after(end)`: estende alla fine della riga;
  4. legge fino a `limit + 256 KB` di lookahead (`:184`), ma stila solo
     `limit - restart` byte;
  5. percorso nativo: `_code_native.style(alias, bytes, span)` + un'unica
     `SCI_SETSTYLINGEX` (`:227-231`); altrimenti `_style_runs`.
- `_style_runs(lexer, bytes, span)` (`:237-278`, **funzione pura, testabile
  senza Qt**): decodifica UTF-8 con `replace`, aggiunge `"\n"` se manca,
  usa `get_tokens_unprocessed` (non `lex()`, che normalizzerebbe `\r\n` e
  sfaserebbe gli stili, `:241-244`); i buchi fra token diventano `S_DEFAULT`;
  le larghezze sono in **byte UTF-8** (scorciatoia ASCII); tronca a `span`;
  riempie il residuo con `S_DEFAULT`.
- `_lexer_for(editor, restart)` (`:304-313`, solo PHP): nei 256 KB precedenti,
  se l'ultimo `<?php`/`<?=`/`<?\n`/`<? ` è dopo l'ultimo `?>` usa il lexer
  `startinline`.
- `set_colors(tokens, font_family, font_size, bg, fg)` (`:329-355`): per ogni
  stile prende `fg` del token o quello di `default`, `bg` del token o quello di
  `default`, `bold`/`italic`. Chiamato da `config/themes.py:1238-1244`.
- **Nessun folding**: il lexer non scrive livelli di fold, quindi i 12
  linguaggi Pygments oggi non si piegano (`editor/folding.py` legge solo i
  livelli prodotti dal lexer, `:80-107`).

### 1.2 `editor/lexers.py` (700 righe)

Funzioni pubbliche: `set_lexer_by_extension` (`:220`), `set_lexer_by_path`
(`:238`), `set_lexer_auto` (`:275`), `set_lexer_by_name` (`:295`),
`get_language_name` (`:310`), `get_comment_chars` (`:323`),
`refresh_language_support` (`:426`). Interne rilevanti: `_set_pygments_lexer`
(`:570-613`), `_detect_from_content` (`:659-700`).

**Lingue Pygments** (`_PYGMENTS_EXT_MAP`, `:197-216`), 12 alias, 16 estensioni:

| Alias | Estensioni | Scanner C++ (`code_native.cpp:112-210`) | Lexer Pygments | Override `get_tokens_unprocessed` |
|---|---|---|---|---|
| `go` | `.go` | sì | `GoLexer`, 1 stato, 26 regole | no |
| `rust` | `.rs` | sì | `RustLexer`, 13 stati, 83 regole | no |
| `php` | `.php` `.phtml` | no | `PhpLexer`, 10/58, `using(this)` | sì: `startinline` + `Name.Other`→`Name.Builtin` per le funzioni note |
| `swift` | `.swift` | sì | `SwiftLexer`, 11/55 | sì: nomi Cocoa → `Name.Builtin.Pseudo` |
| `kotlin` | `.kt` `.kts` | sì | `KotlinLexer`, 12/70, `using(this)` | no |
| `scala` | `.scala` | sì | `ScalaLexer`, 35/129 | no |
| `dart` | `.dart` | sì | `DartLexer`, 9/55, `using(this)` | no |
| `r` | `.r` | no | `SLexer`, 11/26 | no |
| `haskell` | `.hs` `.lhs` | no | `HaskellLexer`, 8/69 | no |
| `elixir` | `.ex` `.exs` | no | `ElixirLexer`, 38/176 | sì: tabelle di nomi → Keyword/Operator.Word/Name.Constant… |
| `julia` | `.jl` | no | `JuliaLexer`, 13/87 | no |
| `toml` | `.toml` | no | `TOMLLexer`, 11/55 | no |

(Conteggi stati/regole ricavati da Pygments 2.18.0 per introspezione.) Tutti
sono `RegexLexer`; i tre override sono **post-filtri su tabelle di parole**,
non logica arbitraria. Il PHP fuori da `<?php` emette `Other` (→ default): non
serve un lexer HTML.

Altre tabelle che nominano questi linguaggi: `_NAME_TO_EXT` (`:181-193`, menu
Documento), `get_comment_chars` (`:342-379`), il menu in
`ui/main_window.py:1806-1808`.

**Casi limite osservati**

- `.lhs` usa il lexer Haskell normale, non `LiterateHaskellLexer` (`:211`).
- `set_lexer_by_extension` dà precedenza a `_EXT_MAP` (QScintilla) su
  `_PYGMENTS_EXT_MAP` (`:226-234`); `.r` minuscolo soltanto (l'estensione è
  già abbassata a `:225`).
- `_set_pygments_lexer` non chiama `_configure_lexer` né imposta
  `SCI_SETIDLESTYLING` (lo fa invece `_apply_lexer`, `:488-491`): resta il
  valore precedente o quello impostato da `_clear_lexer`.
- Il tema si applica due volte (subito e dopo 50 ms, `:589-597`).

### 1.3 Altri usi di Pygments nel repository

| Dove | Uso | Sostituibile da `oxi-syntax`? |
|---|---|---|
| `native/code_native.cpp` (759 righe) | scanner a mano per 6 linguaggi; stessi ID 0–13; **non emette mai** 14, 15, 16 (il commento di riga è `S_COMMENT` e il `\n` resta default, `:297-304`); API `style(lang, bytes, span) -> bytes`, `languages()`, `ValueError` su lingua ignota, `span` troncato, GIL rilasciato (`:700-745`) | congelato: si porta il comportamento, non il testo |
| `native/generate_code_tables.py` + `code_lexer_tables.inc` | tabelle keyword/type/builtin **generate da Pygments** | il generatore è il modello per il nuovo `tools/oracle` |
| `plugins/compare_plugin.py:126-216` | highlighting nel diff (`QTextCharFormat`), ~30 alias (`:336-350`: python, c, cpp, html, css, json, sql, latex, …) | sì, ma con una **mappa diversa** (vedi §5) |
| `editor/autocomplete.py:599-627` (`_code_language_terms`) | elenco degli alias Pygments per `\begin{minted}{…}`, `\mint`, `\lstset{language=…}` (`editor_widget.py:3604`) | **no come motore**: minted esegue Pygments al momento della compilazione LaTeX, quindi gli alias devono restare quelli di Pygments. Basta una tabella statica generata |
| `editor/latex_tooltips.py:1459,2259` | solo testo | no |
| `windowsbuild/*.spec:35-41`, `packaging/appimage/notepadpq.spec:83-86` | packaging | spariscono con l'ultimo uso |
| `MANUAL_{IT,EN}.md:610/598` | documentazione | da aggiornare a porting finito |

Nell'ambiente attuale `core/_code_native*.so` **non è compilato** (in `core/`
ci sono solo i moduli `pq_*_native`): i test `needs_native` vengono saltati e
l'oracolo effettivo è Pygments.

---

## 2. Test che fanno da oracolo

| File::test | Cosa pinna |
|---|---|
| `tests/test_pygments_lexer.py::test_full_document_matches_reference` | stile per byte dell'editor == tokenizzazione completa (`_reference_styles`, `:48-56`) su Go con UTF-8 (`è€`) |
| `::test_random_edits_restyle_like_a_full_relex` | 60 edit casuali (seed 7) con ristile a finestra di 300 byte → identico al relex completo |
| `::test_windowed_styling_matches_reference` | stile a finestre di 400 byte == relex completo |
| `::test_opening_a_block_comment_restyles_following_lines` | `/* ` inserito in testa colora le righe successive come `S_COMMENT` |
| `::test_crlf_line_endings_keep_styles_aligned` | `\r\n` non sfasa gli stili (`S_STRING` sulla stringa, `S_DEFAULT` dopo) |
| `::test_php_restart_inside_code_block_stays_in_php_mode` | ripartenza dentro `<?php … ?>` usa il lexer inline |
| `::test_other_languages_survive_edits[rust,kotlin,swift,scala,dart,toml]` | stringhe raw/triple multiriga, commenti annidati Rust, dopo un `\n` inserito a metà |
| `::test_edit_after_a_multiline_comment_restarts_before_it` | la ripartenza risale oltre un commento multiriga |
| `::test_line_comment_newline_is_a_safe_restart[rust,scala]` | il commento di riga che include il `\n` (`S_COMMENT_LINE`) è un punto di ripartenza: restart entro 200 byte |
| `::test_native_incremental_edits_match_a_full_native_scan` (skip senza C++) | incrementale nativo == scan nativo completo, 6 linguaggi |
| `::test_native_scanner_keeps_pygments_colours` (skip senza C++) | accordo ≥ 90% col Pygments, normalizzando 16→4 e 14→6, spazi esclusi |
| `::test_native_scanner_releases_the_gil_and_validates_input` (skip) | `ValueError` su `cobol`, `b""` su input vuoto, `span` oltre la fine troncato |
| `::test_without_native_extension_pygments_is_used` | fallback senza estensione |
| `tests/test_perf_regressions.py::test_pygments_edit_restyles_only_the_window_near_the_change` (`:200-251`) | un tasto su ~30 KB produce < 1/10 dei token del documento; col nativo < 1/5 dei byte |
| `tests/test_lexer_lifecycle.py::test_pygments_transition_also_clears_latex_state` (`:88`) | `.tex` → `.go` spegne checker e support LaTeX; segnali `["LaTeX", "Go"]` |
| `tests/test_autocomplete_languages.py` (`:35-…`) | `py  [Python]` presente e prima di `python  [Python]`; inserimento in minted/lstset |

Non coperti da test: `set_colors`/`themes.py:1238`, il diff del compare
plugin, `get_comment_chars` per i 12 linguaggi, i 6 linguaggi senza C++ (R,
Haskell, Elixir, Julia, PHP oltre al restart, TOML oltre a un campione).

Nota di metodo: i test usano `_reference_styles` costruito **dal lexer stesso**
(`:48-56`). Se il motore cambia, il riferimento cambia con lui: quei test
verificano l'**invarianza incrementale**, non i colori. La fedeltà dei colori
va verificata con un differenziale separato contro Pygments.

---

## 3. Opzioni Rust

Allowlist (`docs/architettura.md:110-112`): Apache-2.0, MIT, BSD-2/3, ISC,
Zlib, Unicode-3.0, MPL-2.0. Pygments è BSD-2-Clause: dati derivati da Pygments
sono ammessi con attribuzione (oggi `NOTICE` **non** cita Pygments, benché
`code_lexer_tables.inc` ne derivi: da sistemare, vedi §5).

Le prestazioni sotto sono **stime d'ordine di grandezza, non misure**:
vanno misurate prima di qualunque scelta (regola 5 di `AGENTS.md`).
Riferimento: Pygments 2–4 MB/s (`code_native.cpp:4`), C++ > 100 MB/s.

| Opzione | Licenze | Rust puro? | Copertura dei 12 | Fedeltà alla 2.3.0 | Costo | Prestazioni attese |
|---|---|---|---|---|---|---|
| **A. tree-sitter + `tree-sitter-highlight`** | runtime MIT; grammatiche quasi tutte MIT (alcune Apache-2.0; da verificare una per una) | **no**: runtime e `parser.c` sono C (serve `cc`; WASM fattibile ma più laborioso) | tutte esistono, qualità variabile (Swift, Kotlin, Dart, Julia sono di comunità) | bassa: confini e categorie diversi (capture `@function.call`, `@type.builtin`…) → serve una mappa capture→stile e cambia la resa | alto: 12 grammatiche, query `highlights.scm` da adattare, mappa capture, binario più grande (grammatiche da 0,5 a diversi MB l'una) | parse iniziale decine di MB/s, **incrementale sub-ms**; in più folding/indent/textobject |
| **B. `syntect`** (feature `default-fancy`) | crate MIT; sintassi Sublime con licenze **per pacchetto** (da auditare; il set di `bat`/`two-face` è misto) | sì con `fancy-regex` | Go, Rust, PHP, Scala, R, Haskell nel set base; gli altri solo da pacchetti terzi | bassa: scope TextMate ≠ token Pygments | medio | qualche MB/s; stato salvabile **per riga** (ripartenza esatta, adatta a Scintilla) |
| **C. Grammatiche TextMate/VS Code** | grammatiche per lo più MIT | no (Oniguruma C) o motori Rust immaturi | ottima | bassa | alto | simile a B |
| **D. Interprete dei `RegexLexer` Pygments** (tabelle esportate da Pygments, regex via `oxi-regex::python_compat`) | dati BSD-2 (attribuzione) | **sì** | tutte e 12 + i ~30 del compare plugin + gli altri lexer QScintilla, se servisse | **massima**: stesso algoritmo, stessi confini → il differenziale byte per byte contro Pygments è possibile | medio: un interprete (stati, `include`, `default`, `#push`/`#pop:n`, `combined`, `bygroups`, `using(this)`, `words()`), un generatore e 3 post-filtri | stima 10–50 MB/s (regex ancorata per regola, `fancy-regex` solo dove serve) |
| **E. Port Rust dello scanner C++** | nostro | sì | 6 su 12 | 98–100% del Pygments (`test_pygments_lexer.py:262-263`) | basso per i 6, ma scritto a mano per linguaggio | > 100 MB/s |

Punti chiave:

- **`python_compat` esiste già** (`docs/stato.md`, sezione `oxi-regex`):
  traduce `\w`, `\s`, `\b`, `\Z`, classi e lookaround nella semantica Python,
  con 0 divergenze sul corpus del §18. È esattamente il pezzo che rende D
  economica. Il generatore può verificare **offline** che ogni regex dei 12
  lexer venga classificata `Linear`/`Fancy` e non `Unsupported`.
- Le flag di Pygments: `RegexLexer.flags = re.MULTILINE` per default, alcune
  lexer aggiungono `re.DOTALL`/`re.UNICODE`; vanno esportate per lexer.
- A è l'obiettivo dichiarato in `docs/architettura.md:81` e in
  `docs/divergenze.md:32` (DIV-005 "prevista"), ma il valore aggiunto
  (incrementale vero, folding, textobject) si sfrutta solo con un buffer Rust
  (D-03). Nella Fase 0 la finestra la decide Scintilla. In più il runtime C
  contrasta con la nota del maintainer "il bersaglio è Rust puro"
  (`AGENTS.md`, nota 3): è una decisione da prendere, non da dare per scontata.

---

## 4. Proposta: crate `oxi-syntax`

### 4.1 Raccomandazione

1. **Fase 0: opzione D** come motore unico per i 12 linguaggi, in Rust puro,
   dietro la **stessa API** di `_code_native` (`style(alias, bytes, span) ->
   bytes`, `languages()`). Elimina Pygments dal percorso dell'editor con
   colori identici per costruzione e verificabili byte per byte.
2. **E solo se le misure lo chiedono** (P2 su file grandi): per i 6 linguaggi
   dello scanner C++, come "acceleratore" dietro lo stesso trait. Il
   differenziale è D (non Pygments), con la soglia di accordo dei test attuali.
3. **A (tree-sitter) come backend futuro** dello stesso crate quando esistono
   buffer e frontend Rust, previa decisione sul runtime C (proposta `D-16`,
   sotto). Gli ID di stile e le chiavi tema restano il contratto, quindi il
   cambio di backend è reversibile.

Nessuna di queste scelte è irreversibile: il contratto visibile (ID 0–16,
chiavi tema, alias, estensioni) non cambia.

### 4.2 API (bozza, in byte; newtype come da `architettura.md:104`)

```rust
// oxi-syntax (Rust puro, #![forbid(unsafe_code)], nessuna dipendenza da PyO3)
#[repr(u8)]
pub enum Style { Default = 0, Keyword, KwType, Builtin, Comment, DocString,
                 String, Number, Operator, Function, Class, Decorator,
                 Namespace, Preproc, Escape, Error, CommentLine }      // ID stabili 0..=16

impl Style {
    pub fn name(self) -> &'static str;       // _STYLE_NAMES
    pub fn theme_key(self) -> &'static str;  // _STYLE_TO_TOKEN_KEY
    pub fn is_safe_restart(self) -> bool;    // Default | CommentLine
}

pub struct TokenType(/* percorso tipo "Comment.Single" */);
pub fn classify(t: TokenType) -> Style;      // _classify_token

pub struct Language { alias, display, extensions, line_comment, block_comment }
pub fn languages() -> &'static [Language];
pub fn language_by_alias(alias: &str) -> Option<&'static Language>;

pub enum StartState { Root, PhpInline }
pub fn php_start_state(prefix: &[u8]) -> StartState;   // _lexer_for

pub fn style(lang: &Language, text: &[u8], span: ByteLen, start: StartState)
    -> Vec<u8>;                                          // _style_runs / _code_native.style
pub fn tokens(lang, text: &str, start) -> impl Iterator<Item = (CharOffset, TokenType, &str)>;
                                                        // get_tokens_unprocessed, per i differenziali

pub fn pygments_aliases() -> &'static [(&'static str, &'static str)]; // per minted/listings
```

Struttura interna: `style.rs` (enum, classify, nomi, chiavi), `engine.rs`
(interprete RegexLexer), `grammars/` (tabelle generate, una per lingua, dietro
feature Cargo come da `architettura.md:109`), `filters.rs` (i 3 post-filtri:
Swift Cocoa, Elixir, PHP funzioni), `aliases.rs` (generato).

Binding temporaneo `crates/oxi-syntax-py` → `core.pq_syntax_native`;
`editor/pygments_lexer.py` preferirebbe `pq_syntax_native`, poi `_code_native`,
poi Pygments, come già fa `lexer_latex_custom.py`.

### 4.3 Confine con `oxi-latex-lexer`

- Nessuna dipendenza reciproca. Il LaTeX ha ID di stile propri, stato con pila
  di ambienti e checkpoint propri (`docs/stato.md`, osservazione 2): non si
  unificano.
- In comune solo l'idea di "stile per byte + punto di ripartenza". Un trait
  condiviso (`Styler`) va introdotto **solo** quando esiste il buffer Rust
  (D-03), non ora.
- Il codice dentro `minted`/`lstlisting` resta verbatim per il lexer LaTeX:
  colorarlo con `oxi-syntax` è una funzione nuova, non parità.
- `oxi-syntax` fornisce a `editor/autocomplete.py` la tabella degli alias
  Pygments: dato, non motore.

### 4.4 Mappatura sullo stile dell'editor

Invariata: `Style as u8` è il byte passato a `SCI_SETSTYLINGEX`;
`set_colors` continua a usare `theme_key()`, quindi i temi 2.x (D4) non
cambiano. Il compare plugin ha una mappa sua (§5): `oxi-syntax` può esporre i
token tipizzati (`tokens()`) e lasciare la mappa al chiamante.

### 4.5 Piano di porting a unità (ognuna con differenziale)

| # | Unità | Differenziale / oracolo |
|---|---|---|
| U0 | `tools/oracle/gen_pygments_tables.py`: esporta stati, regole, flag, azioni e tabelle dei post-filtri dei 12 lexer in fixture JSON (`fixtures/syntax/`), con la versione di Pygments in testa; elenca le regex che `python_compat` non accetta | il generatore fallisce se una regex è `Unsupported` o se un'azione non è nel sottoinsieme gestito |
| U1 | `Style`, `classify`, nomi, chiavi | tutti i tipi in `pygments.token` + quelli emessi dai 12 lexer sul corpus, confrontati con `_token_to_style` |
| U2 | interprete + **Go** (1 stato) | `tokens()` == `get_tokens_unprocessed` (indice, tipo, valore) su `GO_SOURCE` e fuzz deterministico |
| U3 | `style(…)`: byte UTF-8, buchi → default, `"\n"` aggiunto, troncamento a `span`, decodifica `replace` | == `PygmentsLexer._style_runs` (pura, senza Qt) su corpus con UTF-8, CRLF, span parziali |
| U4 | Rust, TOML, Kotlin, Scala, Dart, Haskell, Julia, R | come U2; corpus reale: `crates/**/*.rs`, `Cargo.toml`, `pyproject.toml`, più i campioni di `test_pygments_lexer.py:163-236` |
| U5 | post-filtri: Swift, Elixir, PHP (+ `startinline`) | come U2; per PHP anche `php_start_state` == logica di `_lexer_for` |
| U6 | binding + cablaggio con fallback | tutti i test del §2 verdi col kernel attivo e con `_native = None`; `test_perf_regressions` verde |
| U7 | `pygments_aliases()` | == `_code_language_terms()` (contenuto e ordinamento) |
| U8 (opz.) | lingue del compare plugin | differenziale come U2 sugli alias di `compare_plugin.py:336-350` |
| U9 (opz.) | benchmark | Rust vs Pygments vs C++ su 3 MB (Rust concatenato da `crates/`); misura via binding e core puro, come per P5 |

Comandi di riferimento (da eseguire solo quando l'unità è in corso):
`QT_QPA_PLATFORM=offscreen python -m pytest -q tests/test_pygments_lexer.py tests/test_perf_regressions.py -k pygments`.

---

## 5. Rischi e divergenze da registrare

**Rischi tecnici**

1. **Regex non esprimibili**: costrutti Python fuori da `python_compat`
   (condizionali, possessivi, flag solo-Python). Si misura in U0 prima di
   scrivere l'interprete; se un lexer non passa, quel lexer resta su Pygments.
2. **Backtracking**: `fancy-regex` ha un limite di backtracking e può
   restituire errore a metà riga. L'interprete deve degradare a `Default`
   fino al `\n` (come fa Pygments con `Error`) senza panic (S1); fuzz
   obbligatorio (`cargo-fuzz`).
3. **Caratteri vs byte**: Pygments lavora in caratteri; `style()` in byte. Due
   bug della stessa classe sono già stati trovati in `oxi-latex`
   (`docs/stato.md`, sezione parser): servono testi non ASCII in ogni
   differenziale.
4. **Deriva di versione**: l'oracolo dipende dalla versione installata
   (2.18.0, mentre `pyproject.toml` ammette `>=2.10`). Le tabelle vanno
   fissate a una versione, come `code_lexer_tables.inc`.
5. **Ripartenza euristica**: "newline in stile default" non garantisce che la
   pila di stati del lexer sia `root` (stringhe interpolate multiriga in
   Kotlin/Scala/Dart, PHP con `?>` in una stringa). I test campionano casi, non
   lo dimostrano. Il kernel può restituire la pila per riga e rendere la
   ripartenza esatta: miglioramento possibile, da registrare come divergenza.
6. **Binario** (P10): le tabelle di 12 lexer sono piccole (decine di KB); con
   tree-sitter le grammatiche contano di più, ma `requisiti.md` P10 le esclude
   se scaricate su richiesta.
7. **Licenza**: `NOTICE` non attribuisce Pygments (BSD-2) anche se
   `native/code_lexer_tables.inc` ne deriva già; con D i dati derivati
   aumentano. Va aggiunta l'attribuzione (decisione del maintainer, non di
   questo documento).

**Divergenze candidate (`docs/divergenze.md`)**

| Candidata | Classe | Contenuto |
|---|---|---|
| DIV-005 (esiste, "prevista") | B | resta valida solo se si sceglie A/B/C; con D i confini coincidono e la voce va aggiornata |
| nuova | B | chi oggi ha `_code_native` compilato vede i colori del C++ (98–100% Pygments); con D vedrà quelli Pygments esatti su Go/Rust/Kotlin/Swift/Scala/Dart. Il C++ non produce mai gli stili 14/15/16 |
| nuova | B (miglioramento) | ripartenza esatta con stato per riga invece dell'euristica a 256 KB |
| nuova | C (da decidere) | `.lhs` colorato come Haskell non letterato (`lexers.py:211`) |
| nuova | C (da decidere) | decodifica `replace` in `_style_runs`: un byte UTF-8 non valido diventa U+FFFD (3 byte) e sposta gli stili successivi; rilevante solo se il buffer Scintilla contiene UTF-8 non valido |
| nuova | B | il compare plugin usa una mappa diversa dall'editor (`Name`→`identifier`, `Error`→`error`, `Comment.Special` esplicito; `compare_plugin.py:137-155`) e `lex()`, che normalizza i newline: due contratti distinti, da non unificare in silenzio |
| eventuale | A | folding per i 12 linguaggi (oggi assente): è una funzione nuova, richiede approvazione |

**Decisione proposta (da aprire, non presa)**

- **D-16 — backend dell'highlighting**: D (interprete Pygments, Rust puro) in
  Fase 0; tree-sitter (runtime C) come backend futuro o no? Impatta "Rust
  puro", WASM (T6), binario (P10) e DIV-005. Reversibile finché il contratto
  resta `Style` 0–16 + chiavi tema.
- Il ledger (`docs/ledger.toml:20-30`) copre solo i 12 linguaggi Pygments. I
  ~25 linguaggi QScintilla nativi (`lexers.py:56-151`) non hanno una voce: in
  3.0, senza Scintilla, vanno sostituiti anch'essi. L'opzione D li coprirebbe
  con lo stesso motore; serve una voce di ledger separata.


---

## Spike syntect (2026-12-10)

Provato `syntect 5.3` con `default-fancy` (fancy-regex, niente Oniguruma).
Copre solo 6 delle 12 lingue 2.3.0 (mancano Swift, Kotlin, Dart, Elixir, Julia,
TOML) e su 8 KB impiega 10–130 ms contro ≤3,5 ms di `oxi-syntax`.
Dettagli: [`../bench/syntect.md`](../bench/syntect.md). Non si adotta come
backend predefinito; resta un'opzione futura per grammatiche VS Code.

---

## Aggiornamento 2026-12-10: tipi di file

`oxi-syntax` interpreta **31 linguaggi** con token identici a Pygments 2.21.0,
più reStructuredText con i code-block limitati ai lexer esportati. Oltre ai 12
della 2.3.0 sono coperti Bash, C#, C++, CMake, CSS, Diff, HTML (con lexer
annidati JavaScript/CSS), INI, JSON (lexer manuale), Java, JavaScript, Lua,
Makefile (wrapper manuale su `BaseMakefileLexer` + Bash), Python, SQL,
TypeScript, XML, Ruby e YAML. Le tabelle sono in
`fixtures/syntax/lexers.json`, il corpus e i token attesi in
`fixtures/syntax/corpus.json` e `fixtures/syntax/differential.json`; il test
Rust è `crates/oxi-syntax/tests/fixture.rs`.

### Ruby e YAML (2026-12-10)

I due lexer sono `ExtendedRegexLexer`: il ciclo di tokenizzazione non è più
"posizione nello stack + fetta di testo", ma un contesto mutabile con `pos`,
`end` e `stack`. L'interprete Rust ora lo modella:

- `run_extended` riproduce `ExtendedRegexLexer.get_tokens_unprocessed`, incluso
  il fallback `Text` (non `Whitespace`) per il newline non consumato e il
  rispetto di `ctx.end`;
- il generatore classifica i callback per nome e li esporta in forma
  strutturata (`ruby_heredoc`, `ruby_interpolated`, `yaml_something`,
  `yaml_reset_indent`, `yaml_save_indent`, `yaml_set_indent`,
  `yaml_set_block_scalar_indent`, `yaml_block_scalar_empty_line`,
  `yaml_block_scalar_indent`, `yaml_plain_scalar_indent`), con i token e i
  flag presi dalle closure; nessun callback arbitrario resta
  "non rappresentabile" nei due lexer;
- Ruby: l'heredoc lessicalizza ricorsivamente il resto della riga con lo
  stesso contesto, poi consuma i corpi e i terminatori (tolleranti per `<<-`/
  `<<~`), con stack condiviso e limite di ricorsione 100; le stringhe
  interpolate (`%r`, `%Q`, `%x`, …) creano un contesto nuovo con stato
  `interpolated-regex`/`interpolated-string`;
- YAML: i callback riproducono lo stack di indentazione, `next_indent`,
  `block_scalar_indent`, i pop impliciti di block/plain scalar e le righe
  vuote dei block scalar.

I due cambi di semantica che ne sono usciti valgono per tutti i linguaggi:

1. **contesto reale (lookbehind e `\A`)**: una regola con `(?<=…)`/`(?<!…)`
   oppure con `\A` viene compilata non ancorata e cercata con `find_at` sul
   prefisso reale, accettando solo un match che parte da `pos`. È il
   comportamento di `re.match(text, pos)`, non quello (errato) di un match
   sulla sola fetta `text[pos..]`: corregge i lookbehind negativi (prima sempre
   veri) e impedisce che `\A#!` trasformi in hashbang ogni `#!` a metà file
   (trovato su 59 file Ruby reali, tutti poi token-identici).
2. **classi negate annidate**: `python_compat` traduce `\W` e `\S` dentro una
   classe in classi annidate Rust (`[\W_]` → `[[^\p{L}\p{N}_]_]`, `[\S\t ]`),
   necessarie a Ruby e YAML. Inoltre `\\'` dentro una classe non viene più
   confuso con la sequenza `\'`.

Corpus e differenziale sono cresciuti: 28 campioni Ruby, 24 YAML e 10 RST,
con heredoc annidati e non terminati, `%`-literal, regex multilinea, block
scalar YAML con indicatori e chomping, flow collection, dedent, directive e
code-block annidati. I token attesi sono generati da Pygments 2.21.0; il test
`every_shipped_language_is_token_identical_to_pygments` li confronta token per
token e `differential_is_consistent_and_pins_every_shipped_language` verifica
che ogni lingua spedita abbia campioni contigui e completi.

### Perché reStructuredText resta `manca`

Il lexer RST è interpretato per intero, `_handle_sourcecode` compreso, e i
code-block che nominano uno dei 32 alias esportati sono token-identici (il
differenziale include Python, Ruby, YAML, Go, C++, HTML, CSS, JavaScript, JSON
e un alias inesistente, che ricade su `String` in entrambi i motori). La
parità **su input arbitrario** è però impossibile con le tabelle esportate:

- Pygments 2.21 conosce **927 alias**; quelli esportati sono 32, quindi **895
  mancano**: 688 sottoclassi `RegexLexer` (44 con `get_tokens_unprocessed`
  riscritto), 31 `ExtendedRegexLexer` e 176 lexer non-`RegexLexer` o con
  azioni custom. Anche tra i 644 `RegexLexer` "semplici" restano callback
  arbitrari che l'interprete non esporta.
- `.. code:: alias` accetta qualunque alias noto a Pygments. Esempio misurato
  con `.. code:: brainfuck` seguito da una riga vuota: Pygments emette
  `Name.Builtin` (`+++++`), `Keyword` (`[`), `Name.Variable` (`>`),
  `Name.Tag` (`.`); `oxi-syntax`, che non ha `brainfuck`, emette un solo
  `Literal.String` per il corpo.
- Portare tutti i 895 lexer significherebbe esportare e interpretare anche i
  callback dei 31 `ExtendedRegexLexer`, i 44 override e i 176 lexer manuali:
  è un lavoro di porting dell'intera libreria Pygments, non un'estensione
  dell'interprete.
  La voce resta quindi `manca` in `fixtures/ui/parity.tsv` (444/464).

Per rendere RST `ok` servirà o un set chiuso di alias dichiarato nel
prodotto (e documentato come divergenza), oppure l'export completo; fino ad
allora il differenziale RST non può essere completo.
