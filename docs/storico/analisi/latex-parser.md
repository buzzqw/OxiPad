# Analisi per il porting di `oxi-latex` (parser)

> Prodotta da un sub-agente in sola lettura il 2026-12-09. Fonti:
> `miraggio-ai.md` §3–4, `docs/stato.md`,
> `core/latex_{parser,tokenizer,structure,commands}.py`,
> `tests/test_latex_{parser,tokenizer,structure}.py`.

## 1. API pubblica

**`core/latex_commands.py`** (nessuna dipendenza, nessun side effect)
- Solo costanti `frozenset`: `STRUCTURE_COMMANDS`, `REFERENCE_COMMANDS`,
  `MATH_ENVIRONMENTS`, `VERBATIM_ENVIRONMENTS`.

**`core/latex_parser.py`** (primitivi puri; `__all__` righe 621–632)
- `is_latex_escaped(text, position) -> bool` — vero se il carattere è preceduto
  da un numero dispari di `\`.
- `mask_latex_comments(text) -> str` — sostituisce i commenti con spazi,
  lunghezza invariata.
- `strip_latex_comments(text) -> str` — rimuove i commenti conservando i `\n`.
- `read_latex_group(text, start, opening='{') -> (content_start, content_end) | None`
  — span del contenuto di un gruppo bilanciato, delimitatori esclusi, `end`
  esclusivo.
- `scan_annotations(text, *, tokens=True, citations=True) -> AnnotationSpans` —
  una passata che raccoglie `\label`/`\ref`/`\hyperref` e citazioni, saltando
  commenti, verbatim e argomenti opachi.
- `label_reference_tokens(text) -> list[LatexToken]` — vista di
  `scan_annotations(citations=False).tokens`.
- `extract_label_reference_occurrences(text) -> list[LatexOccurrence]` — token
  label/reference con `line`/`column` zero-based.
- `extract_sections(text) -> list[(kind, title, line)]` — maschera i commenti,
  chiama `scan_sections`, converte l'offset in riga con `bisect`.
- `BEGIN_END_RE` — regex condivisa `\\(begin|end)\{([^}]+)\}` (usata anche da
  `core/latex_checks.py`).

**`core/latex_tokenizer.py`** (scanner group-aware)
- `skip_space(text, index) -> int` — salta spazi e commenti TeX.
- `read_bracket(text, start) -> (content_start, content_end) | None` — gruppo
  `[...]` bilanciato.
- `iter_command_calls(code, names, n_optional=0, n_mandatory=1)` — genera
  `(name, command_start, optionals, mandatories)`; i comandi annidati sono
  comunque emessi.
- `scan_document(code) -> DocumentSpans` — classifica in una passata sezioni,
  pacchetti, definizioni, ambienti, hypertarget, bibliografie.
- `scan_sections(code) -> list[SectionSpan]`; `scan_packages(code) -> set[str]`;
  `scan_custom_command_definitions(code) -> list[CustomCommandSpan]`;
  `scan_custom_environment_spans(code) -> list[CustomEnvironmentSpan]`;
  `scan_custom_environments(code) -> set[str]`; `scan_hypertargets(code) -> set[str]`;
  `scan_bibliography_references(code) -> list[str]` — viste su `scan_document`.
- `scan_used_packages(code) -> set[str]` — come `scan_packages` ma esclude
  `\documentclass`.
- `scan_package_options(code) -> dict[str, set[str]]` — `{pacchetto: {opzioni}}`,
  tiene solo la parte prima di `=`, casefold.
- `scan_bib_entries(code) -> set[str]`; `scan_citation_keys(code) -> set[str]`
  (delega a `core.latex_citations`, scarta `*`).

**`core/latex_structure.py`** (refactoring per riga)
- `SECTION_LEVELS` — tupla `part..subparagraph`.
- `wrap_with_environment(selected, environment, options='') -> str` — avvolge in
  `\begin`/`\end`, `rstrip("\n")` del corpo.
- `toggle_math_delimiters(text, line_index, column) -> SelectionEdit | None` —
  cicla `$`↔`\(`, `$$`→`\[`, `\[`→`equation*`→`align*`→`\[` (rifiuta `align*`
  con `&`).
- `section_shift_edits(text, line_index, delta) -> list[SectionEdit]` —
  promuove/abbassa la sezione che contiene la riga e tutto il sottoalbero; `[]`
  se impossibile.

## 2. Tipi di dato scambiati

- `LatexToken` = `TypedDict{kind:str, key:str, start:int, end:int, command_start:int}`
  (`latex_parser.py:18-25`); `LatexOccurrence` aggiunge `line:int, column:int`
  (`:28-32`).
- `AnnotationSpans` = dataclass frozen+slots con
  `tokens: tuple[LatexToken,...]`, `citations: tuple[LatexOccurrence,...]`
  (`:390-396`).
- `SectionSpan{kind,name,offset}`, `CustomCommandSpan{name,offset,arguments:int|None,has_default:bool}`,
  `CustomEnvironmentSpan{name,offset}`,
  `DocumentSpans{sections, packages:frozenset, custom_commands, custom_environments, hypertargets:frozenset, bibliography_references:tuple}`
  (`latex_tokenizer.py:38-68`).
- `SectionEdit{line,start_column,end_column,replacement}`,
  `SelectionEdit{start_line,start_column,end_line,end_column,replacement}`
  (`latex_structure.py:27-45`).
- Tutti gli offset sono indici di `str` Python = **code point Unicode**;
  `line`/`column` zero-based, colonna contata dal `\n` precedente (`:500-511`).
  Gli span di gruppo sono `[start, end)` senza delimitatori.

## 3. Casi limite trattati

- **Graffe annidate**: `read_latex_group` conta la profondità
  (`latex_parser.py:220-237`); fast path C-level quando il primo `}` non ha
  `{`/`\`/`%` prima (`:215-219`).
- **Multiriga**: i gruppi attraversano i `\n` senza casi speciali (`:222-236`);
  titoli di sezione multiriga (`latex_tokenizer.py:200-208`, test
  `test_latex_tokenizer.py:32-37`).
- **Commenti**: `_transform_comments` salta con `find` e preserva la lunghezza
  (`:147-189`); `\%` non apre commento (`:174-177`); `%` dentro gruppo
  (`:223-226`); `skip_space` (`latex_tokenizer.py:78-80`).
- **Opachi/verbatim**: `%` letterale in `\verb`, `\lstinline`, `\mintinline`,
  `\url/\path/\href` (`:76-144`); ambienti verbatim (`:113-128`, `:252-255`,
  `:317-339`); comandi opachi (`:294-314`).
- **Escape**: parità delle barre (`:40-47`); `\}` non chiude (`:227-229`);
  `\\` non apre comando (`:431-433`, `:117-119`, `:196-197`).
- **Input troncato**: gruppo non chiuso → `None` (`:237`); `[...]` non chiuso →
  `length` (`latex_tokenizer.py:291`); comando/ambiente opaco non chiuso →
  `length` (`latex_parser.py:310-314`, `:339`, `:122-123`).
- **`\hyperref[target]{testo}`**: gestito a parte, lo span `[...]` è spezzato
  sulle virgole (`:535-546`).
- **Citazioni multiple `\cites`/`\parencites`**: ciclo `plural` su più gruppi
  opzionali+obbligatori (`:457-517`).
- **Costo lineare**: posizioni dei `\n` precalcolate (`:490-511`, `:609-617`),
  test di performance (`test_latex_parser.py:95-114`).
- **Sezioni `*`**: `_COMMAND_RE` cattura lo star (`latex_tokenizer.py:23`),
  `latex_structure.py:21-24,143-162`.

## 4. Dipendenze

- `latex_commands`: nessuna (stdlib assente) — foglia.
- `latex_parser`: `bisect`, `re`, `dataclasses`, `typing.TypedDict`,
  `core.latex_commands` (`:15`); import lazy di `core.latex_tokenizer` in
  `extract_sections` (`:603-605`).
- `latex_tokenizer`: `re`, `dataclasses`, `core.latex_parser` (`:21`); import
  lazy di `core.latex_citations` in `scan_citation_keys` (`:353-359`).
- `latex_structure`: `bisect`, `re`, `dataclasses`,
  `core.latex_parser.mask_latex_comments`,
  `core.latex_tokenizer.is_latex_escaped` (in realtà re-export del parser:
  `latex_tokenizer.py` lo importa da lì).
- Tutti e quattro sono **puri** (niente Qt/fs/rete): portabili direttamente.
  `core/latex_citations.py` è un wrapper di 2 righe su `scan_annotations`.

## 5. Ordine di porting consigliato

L'ordine `tokenizer → parser` non è realizzabile: `latex_tokenizer` importa da
`latex_parser`. Ordine corretto per dipendenza:

1. `latex_commands` (tabelle) — oracolo: `tools/oracle/gen_command_tables.py` +
   i test che usano il lexer (`tests/test_latex_native.py`); nessun test
   dedicato.
2. `latex_parser` primitivi (`is_latex_escaped`, `mask/strip`,
   `read_latex_group`) — oracolo: `tests/test_latex_parser.py:15-38`.
3. `latex_parser.scan_annotations` + `label_reference_tokens`/
   `extract_label_reference_occurrences` — oracolo:
   `tests/test_latex_parser.py:40-103` (con `core/latex_citations` come shim di
   2 righe).
4. `latex_tokenizer` (`scan_document` e viste) + `latex_parser.extract_sections`
   (che chiude il ciclo lazy) — oracolo: `tests/test_latex_tokenizer.py` (e
   `test_latex_parser.py:64-67,105-114`).
5. `latex_structure` (`section_shift_edits`, `toggle_math_delimiters`,
   `wrap_with_environment`) — oracolo: `tests/test_latex_structure.py`.

## 6. Bug sospetti / comportamenti strani

1. **`\section` su riga diversa ignorato dal promote/demote.** `_section_spans`
   salta solo `" \t"`, non `\n` né commenti (`latex_structure.py:150-155`),
   mentre il tokenizer usa `skip_space`. Ripro:
   `section_shift_edits("\\section\n{A}\n", 0, 1)` → `[]`, ma
   `scan_sections(mask_latex_comments(...))` trova `SectionSpan('section','A',0)`.
2. **Colonna non limitata alla riga in `toggle_math_delimiters`**
   (`latex_structure.py:94-95`): con `text="$a$\n$b$"`, `(line=0, column=4)`
   produce un edit su `$b$` della riga 1 invece di `None`.
3. **`\href` non è opaco per `scan_annotations`.** `_OPAQUE_GROUP_COMMANDS`
   contiene `url/path/nolinkurl` ma non `href` (`latex_parser.py:247-250`),
   mentre `_LITERAL_ARG_COMMANDS` lo tratta come tale (`:52`):
   `scan_annotations(r"\href{https://example.com/\ref{not-a-ref}}{text}")`
   restituisce un token reference `not-a-ref`. Forma affine:
   `\hyperref{url}{testo}` senza `[...]` cade nel ramo reference generico
   (`:561-565`).
4. **Riga con più sezioni**: `section_shift_edits` sceglie l'ultima sezione con
   `line <= line_index` (`latex_structure.py:183-190`), quindi su
   `"\section{A}\subsection{B}\n"` con riga 0 sposta solo `B`.
5. **Ramo morto `"verb*"`** in `_opaque_spans` (`latex_parser.py:99`):
   `_CMD_NAME_RE` non cattura mai `*` (`:53`); lo star è gestito da `cursor`
   (`:96-97`). Innocuo.
6. **`_opaque_spans` ignora i commenti** quando calcola gli span (`:76-144`): un
   `\url{...}` non chiuso dentro un commento può coprire righe successive e
   rendere letterale un `%` che TeX tratterebbe come commento.

## 7. Rischi di divergenza Rust/Python

- **Indici**: Python indicizza per code point; Rust `&str` per byte. Il test
  oracolo fa `text[start:end] == key` (`test_latex_parser.py:60-62`): l'API deve
  esporre offset in code point (o convertire ai bordi). Definire un tipo
  `Offset` esplicito; niente `usize` nudi.
- **Unicode**: `str.isspace()`/`str.isalpha()`/`str.strip()` sono Unicode-aware;
  `char::is_whitespace`/`is_alphabetic` quasi coincidono ma U+001C–U+001F sono
  spazi per Python e non per Rust. `casefold()` (`latex_tokenizer.py:334-341`)
  ≠ `to_lowercase()`.
- **Regex**: `latex_structure._MATH_PATTERNS` usa backreference `\1\2` (`:53-55`)
  e lookbehind/lookahead `(?<!\\)`, `(?<!\$)`, `(?!\$)` (`:49-60`): il crate
  `regex` non li supporta → parsing manuale o `fancy-regex`. Anche `_SCAN_RE`
  con `(?i:...)` è semplice, ma va verificata l'alternanza più lunga prima
  (`latex_parser.py:378-387`).
- **Ricorsione**: il codice è iterativo; la profondità delle graffe è illimitata
  (`read_latex_group`). In Rust restare iterativi per non rischiare stack
  overflow; nessun limite di profondità è imposto dal Python.
- **Semantica `find`/`rfind`/slicing**: in Rust `find` è su byte, in Python su
  code point; per delimitatori ASCII non cambia, ma per il `delimiter` arbitrario
  di `\verb` (`latex_parser.py:101-104`) sì.
- **Prestazioni**: il Python è lineare grazie a `find`/`bisect`; un port Rust
  ingenuo per-carattere ricadrebbe nel costo quadratico già corretto
  (`:490-511`, `:609-617`).
- **Ordine e insiemi**: `frozenset`/`set` nel `DocumentSpans` non hanno ordine;
  `bibliography_references` è una tupla ordinata: non uniformare.
