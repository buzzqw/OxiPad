# Consumatori di `core.latex_index` e piano di cablaggio di `oxi-latex::index`

> Prodotta da un sub-agente in sola lettura il 2026-12-09. Nessun codice, test
> o altro documento modificato; nessun test eseguito. Fonti: `AGENTS.md`,
> `docs/stato.md`, `docs/analisi/{latex-parser,syntax-highlight}.md`,
> `core/latex_index.py`, `crates/oxi-latex/src/index.rs`,
> `crates/oxi-latex-py/src/lib.rs:263-405`, i consumatori citati sotto.

---

## 0. Il contratto attuale in breve

- `get_latex_index(text, tex_path=None, include_project=True)`
  (`core/latex_index.py:475-526`): risolve `current = Path(tex_path).resolve()`,
  ottiene i file del progetto con `_source_paths` (cache per root, firma degli
  `\input` e `stat` dei file, `:431-464`), costruisce la chiave
  `(current, include_project, hash(text), len(text), stat di ogni path)`
  (`:485-492`), LRU di 4 indici, build serializzato da `build_lock` (`:499`).
- Il testo in memoria sostituisce quello su disco solo per `current`
  (`:507`); gli altri file passano da `read_cached_text` (encoding rilevato,
  `errors="replace"`, `core/latex_project.py:219-236`).
- `LatexIndex.__init__` (`:84-125`) esegue `_build` e poi **congela**: liste →
  `tuple`, insiemi → `frozenset`. Lo snapshot è condiviso fra thread: nessun
  consumatore deve mutarlo.
- Ogni `dict` di elemento ha `file: Path` **solo se** la sorgente ha un path
  (annotazioni e citazioni, `:151-152`, `:173-174`); sezioni e dichiarazioni
  hanno **sempre** la chiave `file`, eventualmente `None` (`:236`, `:246`,
  `:259`). I `Path` sono quelli risolti di `_source_paths`.
- Campi pigri: `document_words`, `current_document_words` (`:199-224`),
  `balance_issues` (`:263-284`).
- Cache a due livelli: indici per revisione + `SourceScan` per sorgente
  (chiave `(str(path), hash(text), len(text))`, `:127-140`, LRU 64).

---

## 1. Censimento dei consumatori

Grep su `core/ editor/ ui/ plugins/ tests/` per `latex_index`, `LatexIndex`,
`LatexAnalysisCache`, `get_latex_index`. `plugins/`: **nessun** consumatore.

### 1.1 `editor/autocomplete.py` — `_ApiRebuildWorker.run` (`:701-800`)

- **Quando**: `QThread` worker (`_ApiRebuildWorker`, `:676`), avviato da
  `_rebuild_api` (`:1200-1226`) dopo debounce; generazione `gen` scarta i
  risultati vecchi. Solo per `language in ("latex", "bibtex")`.
- **Argomenti**: `get_latex_index(self._text, self._file_path, True)` (`:734`):
  testo del buffer, `editor.file_path` (Path o `None`), progetto sempre.
- **Legge**: `custom_command_completions` (`:735`), `custom_environments`
  (`:736`, `:765`, ordinati con `sorted`), `packages` (`:741`, `:766`, `:773`,
  ordinati dove l'ordine conta, `package.lower()`), `label_contexts`
  (`:755`, `list(...)`), `bibtex_keys` (`:756`, `sorted`), `hypertargets`
  (`:757`, `sorted`), `current_document_words` (`:782`, `list(...)` emesso
  con `latex_document_words`).
- **Path**: nessun confronto. **Ordine**: `custom_command_completions` è
  già ordinato; `label_contexts` è usato così com'è (Python lo ordina in
  `core/latex_labels.py:72-73`); `current_document_words` **sì** (vedi §2).
- **Mutazioni**: nessuna (copie con `list`/`sorted`).
- **Eccezioni**: qualunque errore → `latex_index = None` e fallback
  `LaTeXSupport` (`:744-745`, `:784-795`).

### 1.2 `editor/latex_checker.py` — `_CheckWorker` (`:63-337`)

- **Quando**: `QThread` worker. Debounce di 1,5 s (`:377-380`) →
  `_run_live_check` → `include_project=False` (`:543-544`); salvataggio /
  `force_check` → `include_project=True` (`:546-554`). Argomenti:
  `(editor.text(), editor.file_path, include_project)` (`:556-573`, `:91-93`).
- **Legge**:
  - `balance_issues` (`:144`, copia con `dict(issue)`): chiavi
    `line, env, severity, msg` + `file` (`core/latex_checks.py:84-102`).
  - `current_path` + `references` (`:169-173`) e `citation_occurrences`
    (`:259-263`), filtrati con `item.get("file") == current_path`.
  - `definitions`, `references`, `duplicates`, `unused`, `undefined`
    (`:224-231`, copie `list`). `undefined` è copiato ma **mai letto**.
  - `bibtex_keys` (`:243`, `set(...)`).
  - `sources[*].path/.text/.code` (`:122`, `:286-291`, `:310-314`): tabular e
    TikZ girano su `source.code` (commenti mascherati) per ogni sorgente.
- **Path**: **confronto per uguaglianza fra `Path`** (`:172`, `:262`); il
  `file` degli elementi viene copiato in `issue["file"]` (`:207-218`,
  `:291`, `:314`) e poi in GUI confrontato con `Path(issue_file).resolve()
  == current_file` (`:603-620`), con cache `same_file` per valore di `file`.
- **Ordine**: le issue sono emesse nell'ordine dell'indice; i marker non
  dipendono dall'ordine, la lista nel pannello Build sì (§1.5).
- **Mutazioni**: nessuna sugli oggetti dell'indice (crea nuovi `dict`).

### 1.3 `ui/function_list.py` — `_ProjectLaTeXParseWorker.run` (`:563-613`)

- **Quando**: worker per file LaTeX con `file_path` (`:920-921`), debounce
  700 ms (`:654-657`). Argomenti: `(self._text, self._current_path, True)`
  (`:570`).
- **Legge**: `sections` (`kind, name, line, level, signature, icon, file`,
  `:576-585`), `custom_declarations` (`name, kind, line, signature, file`,
  `:586-595`), `sources[*].path` (`:596-599`).
- **Path**: `source_order = {source.path: pos}` e
  `source_order.get(symbol.file_path, -1)` (`:596-603`) → **lookup di dict per
  uguaglianza/hash di `Path`**. Poi in GUI `sym.file_path.name` (`:820`),
  `str(sym.file_path)` (`:824`), `sym.file_path.resolve()` (`:829`),
  raggruppamento `sym.file_path != previous_file` (`:850`). `FuncSymbol.file_path`
  è dichiarato `_Path | None` (`:75`).
- **Ordine**: riordina esplicitamente per `(ordine sorgente, riga, livello)`;
  `sort` è stabile, quindi a parità conta l'ordine di `sections` +
  `custom_declarations`.
- **Mutazioni**: nessuna.

### 1.4 `core/file_manager.py` — invalidazione (`:207-213`, `:423-426`)

- `invalidate_latex_index(path.resolve())` dopo il salvataggio (thread GUI) e
  in `_on_file_changed` del `QFileSystemWatcher` (thread GUI), sempre insieme a
  `invalidate_cached_text`. Motivo (`:209-212`): la firma `stat` non vede le
  riscritture con stessa mtime/dimensione.
- `LatexAnalysisCache.invalidate` (`core/latex_index.py:391-407`) scarta gli
  indici che contengono `source.path == resolved` → **uguaglianza fra `Path`**.

### 1.5 Consumatori indiretti (non importano il modulo)

- `ui/build_panel.py:633-643`: `issues_found` del checker → `issue.get("file", "")`
  messo in una riga del pannello; poi `Path(error.get("file", "")).resolve()`
  (`:1212-1213`). Accetta sia `Path` sia `str`, ma `item.get("file") ==
  error.get("file")` (`:1250`) confronta il valore grezzo (oggi solo per lint).
- `core/latex_labels.py:72-104`: `label_contexts(definitions, sources)` —
  ramo nativo converte già `file`/`path` in `str` (`:77-82`); ramo Python usa
  `{source.path: source}` e `definition.get("file")` (`:87-97`), quindi
  richiede che `file` e `source.path` siano dello **stesso tipo**.

### 1.6 Test

| Test | Cosa fissa |
|---|---|
| `tests/test_latex_index.py:12-25` | stessa revisione → **stesso oggetto** (`assertIs`); revisione diversa → nuovo; ordine `sections` |
| `tests/test_latex_index.py:27-54` | rebuild incrementale (cache per sorgente) = rebuild completo; `labels` |
| `tests/test_latex_index.py:56-80` | mascheramento commenti, progetto, `.bib` referenziata |
| `tests/test_latex_caches.py:43-62` | LRU di `LatexAnalysisCache`; `invalidate_latex_index(path)` forza un nuovo oggetto |
| `tests/test_latex_checks.py:49-80` | `balance_issues` = `LaTeXSupport.check_environment_balance` (msg, env); worker usa lo snapshot |
| `tests/test_latex_checker_refactor.py:129-149` | citazioni via indice con progetto e `\addbibresource` |
| `tests/test_pq_latex_index_native.py` | differenziale Rust/Python (`rust.Index(...).to_dict()`), normalizza `file` a `str` (`:45-51`), confronta `document_words` **come insieme** (`:80`, `:108`) |
| `tests/perf/bench.py:214-230` | monkeypatch di `li.resolve_project_root`, accesso a `li._DEFAULT_ANALYSIS_CACHE` |

### 1.7 Campi senza consumatori in produzione

`document_words` (solo il differenziale), `source_for` (nessun chiamante),
`custom_commands`, `citation_references`, `labels` (solo test), `undefined`
(copiato dal checker ma non letto). Il binding può esporli in modo pigro o
non esporli, ma l'oggetto Python deve conservarli finché esistono i test.

---

## 2. Cosa si rompe se …

### 2.1 … `file` / `source.path` fossero `str` invece di `Path`

| Punto | Effetto |
|---|---|
| `latex_checker.py:172`, `:262` (`str == Path` è sempre `False`) | con `tex_path` valorizzato nessun riferimento/citazione del file corrente passa il filtro → **spariscono in silenzio** i warning "Undefined label" e "BibTeX key not found". Nessun test lo rileva per le label; `test_latex_checker_refactor.py:129-149` sì per le citazioni. |
| `function_list.py:601` | `source_order.get(str)` → sempre `-1`: simboli di tutti i file mescolati per riga. |
| `function_list.py:820`, `:829` | `str.name` / `str.resolve()` → `AttributeError` **sul thread GUI** durante il popolamento dell'albero (non è dentro il `try` del worker). |
| `latex_index.py:405` (`invalidate`) | `str == Path` → nessun indice scartato: dopo un salvataggio con stessa mtime/dimensione resta lo snapshot vecchio. |
| `latex_index.py:314` (`source_for`) e `:204` (`.suffix`) | lookup fallito; `AttributeError` su `.suffix` in `_compute_words` se il calcolo restasse in Python. |
| `latex_labels.py:87-97` (ramo Python) | funziona solo se `file` e `source.path` hanno lo stesso tipo; con tipi misti il lookup fallisce e, per le label senza prefisso noto, il contesto (sezione/ambiente) viene cercato nella sorgente senza path o non trovato. |
| `latex_checker.py:603-620`, `build_panel.py` | tollerano `str` (passano da `Path(...)`). |

Conclusione: **la conversione a `Path` va fatta nel binding Python, una volta
per sorgente**, e lo stesso oggetto `Path` va riusato per tutti gli elementi di
quella sorgente (anche per non pagare N costruzioni di `Path` e perché la cache
`same_file` del checker è indicizzata per valore).

### 2.2 … `document_words` / `current_document_words` avessero un ordine diverso

- Solo `current_document_words` arriva in produzione (`autocomplete.py:781-782`
  → `_document_words_cache`, `:1260-1262`). `_CompletionIndex.matches`
  (`:884-899`) filtra per prefisso casefold ma **restituisce gli elementi
  nell'ordine della lista originale**; il popup li mostra in quell'ordine
  (prima di `_sort_by_usage`, stabile) e con `seen` per chiave casefold tiene
  **la prima variante** fra `Foo`/`foo` (`:1548-1556`).
- Quindi l'ordine è visibile in due modi: ordine del popup e quale variante di
  maiuscole compare. L'insieme dei candidati non cambia.
- Il Python stesso non è deterministico sui pareggi: `sorted(set, key=str.casefold)`
  conserva l'ordine d'iterazione del `set`, che dipende da `PYTHONHASHSEED`
  (`latex_index.py:206-211`). Il Rust ordina un `BTreeSet` con sort stabile per
  `to_lowercase` (`index.rs:347-395`): deterministico, ma **`to_lowercase` ≠
  `casefold`** (`ß`, `ﬁ`, sigma finale…) e la regex è `[\p{L}\p{N}_\\]` contro
  `(?u)[\w\\]` (possibili differenze su segni combinanti/cifre speciali).
- Proposta: adottare l'ordine Rust (più deterministico) e registrarlo in
  `docs/divergenze.md`; se si vuole la parità stretta sull'ordine primario,
  usare una chiave casefold vera nel crate. Il differenziale confronta già solo
  gli insiemi.

### 2.3 Altre differenze del dato nativo da gestire nel cablaggio

- `PyIndex.to_dict` mette **sempre** `file` (anche `None`) negli elementi di
  annotazione e citazione (`lib.rs:279`, `:381`); il Python la omette se la
  sorgente non ha path. Oggi è innocuo (il checker usa `.get("file")` e copia
  `file` nelle issue solo se non è `None`, `latex_checker.py:207-218`), ma un
  consumatore che usi `"file" in item` o `item.get("file", default)` vedrebbe
  la differenza: il binding deve omettere la chiave come il Python.
- `balance_issues` **non è esposto** dal binding; il Rust restituisce
  `BalanceIssue` grezzi (offset), non i `dict` formattati con riga.
- `current_path` è ignorato dal build Rust (`index.rs:343`): va tenuto lato
  Python.
- `.bib` referenziate: il Rust legge con `fs::read` + UTF-8 lossy
  (`index.rs:426-428`), il Python con `detect_source_encoding` e cache
  invalidabile (`latex_project.py:219-236`). Divergenza su `.bib` non UTF-8 con
  chiavi non ASCII, e lettura che sfugge a `invalidate_cached_text`.
- `PyIndex::new` non rilascia il GIL (`lib.rs:292-300`): con tre worker che
  costruiscono insieme, il build bloccherebbe il thread GUI.
- Il Rust non ha cache per sorgente (`index.rs:3-6`): ogni revisione riscansiona
  tutto il progetto.

---

## 3. Piano di cablaggio

1. **Binding: uno snapshot nativo per revisione, conversioni ai bordi.**
   `pq_latex_native.Index(sources, current)` resta, ma con `py.detach` durante
   `LatexIndex::build` e un metodo `to_dict()` che:
   (a) **omette** `file` quando la sorgente non ha path;
   (b) restituisce gli insiemi come liste (il Python li congela);
   (c) espone `balance_issues()` come lista di
   `(kind, environment, line, open_environment, open_line, file)` già in righe,
   così `format_balance_issue` resta l'unico produttore del testo;
   (d) lascia `document_words`/`current_document_words` come metodi separati
   (pigri, non dentro `to_dict`). I `file` restano `str` nel binding: è il
   wrapper Python a convertirli (punto 2). Le `.bib` referenziate le legge il
   Python (`read_cached_text`) e le passa come sorgenti o come lista
   `bib_texts`, per non duplicare encoding e invalidazione.

2. **`LatexIndex` Python costruito dal dato nativo, senza `_build`.**
   Aggiungere un costruttore alternativo (es. `LatexIndex._from_native(sources,
   current_path, native)`) che imposta `sources`, `current_path`, `_by_path`
   e i campi da `to_dict()`, mappando ogni `file: str` sull'**oggetto `Path`
   della sorgente** (`{str(s.path): s.path for s in sources}`), poi applica lo
   stesso congelamento di `:116-125`. Le property pigre delegano all'oggetto
   nativo trattenuto (`native.current_document_words(str(current_path))`,
   `native.balance_issues()` + `format_balance_issue` + `file` → `Path`).
   `IndexedSource` resta Python (serve `code` e `line_starts` al checker per
   tabular/TikZ, `latex_checker.py:286-314`), oppure `code` viene restituito
   dal nativo per evitare un secondo `mask_latex_comments`. `__init__` con
   `_build` resta come fallback se l'import nativo fallisce (impalcatura Fase 0).

3. **Cache per revisione e invalidazione: invariate in Python.**
   `get_latex_index` mantiene chiave, LRU, `build_lock`, `_source_paths` e
   `invalidate` così come sono (`latex_index.py:317-531`): cambia solo il passo
   `LatexIndex(sources, current)` (`:524`). Poiché `source.path` resta `Path`,
   `invalidate` (`:405`) e `source_for` funzionano senza modifiche, e
   `assertIs` di `test_latex_index.py:23` resta vero. La cache `SourceScan`
   diventa inutile per il ramo nativo: misurare prima un progetto multi-file
   grande; se il rebuild completo supera il budget (P-target del percorso),
   aggiungere nel crate una cache per sorgente `(path, hash del testo)` —
   in Rust puro, coerente con la nota 3 del maintainer — invece di tenerla in
   Python.

4. **Gate (test mirati, non la suite completa).**
   - Differenziale: `tests/test_pq_latex_index_native.py`, esteso a
     `balance_issues`, a `file` omesso/presente come nel Python e a un progetto
     con `.bib` referenziata.
   - Contratto Python con ramo nativo attivo: `tests/test_latex_index.py`,
     `tests/test_latex_caches.py`, `tests/test_latex_checks.py`,
     `tests/test_latex_checker_refactor.py`.
   - Nuovo test di tipo: con `tex_path` valorizzato ogni `file` di
     `definitions/references/sections/custom_declarations/citation_occurrences`
     è `isinstance(..., Path)` ed `is` il `path` di una sorgente; il checker
     segnala una label non definita nel file corrente (oggi non coperto: è la
     rottura silenziosa di §2.1).
   - Consumatori: i test di Function List e autocomplete LaTeX già esistenti
     (`QT_QPA_PLATFORM=offscreen`), mirati ai moduli toccati.

5. **Registrare le divergenze** in `docs/divergenze.md`: ordine di
   `current_document_words` sui pareggi (deterministico in Rust) e
   `to_lowercase` vs `casefold` se non riallineato; eventuale lettura UTF-8
   delle `.bib` se si sceglie di lasciarla al Rust.
