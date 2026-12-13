# LaTeX completion: comparison and design

Status: 2026-12-13. Goal (ADR-0015): at least NotePadPQ 2.3 behaviour, and
better where it is cheap and predictable. Test bed: `samples/OBSSv2.tex`
(3 MB, ~13 600 `\textbf`, 6 300 `\item`, 1 300 `\hyperlink`, macros made
with `\NewDocumentCommand`). Priorities, as asked by the user: standard
LaTeX commands first, then the document's own habits; logic from what is
written before the caret, frequency from how the document uses a command.

## What the editors do

| Feature | NotePadPQ 2.3 | TeXstudio | LaTeX Workshop (VS Code) | Overleaf | OxiPad before | OxiPad now |
|---|---|---|---|---|---|---|
| Commands from loaded packages (CWL) | yes | yes | yes | yes | yes | yes, plus commands the document uses from undeclared packages (`\hyperlink` via `bookmark`) with their arguments |
| Matching | prefix | prefix + word start | fuzzy | fuzzy | prefix | prefix → segment start → subsequence, in tiers |
| Standard commands before custom ones | no | partly | no | partly | no | yes: dictionary/CWL source and a ranked list of the most common LaTeX commands |
| Ranking by the user's own choices | usage counts | usage counts | recency | — | usage counts | usage counts, still the strongest signal |
| What comes before the caret | no | no | no | no | no | command bigrams of the document (`\begin{description}` → `\item`, `\end{tabularx}` → `\smallskip`) |
| Arguments already used | no | no | no | no | no | per command, by frequency (`\textbf{` → `Livello` ×365) and by succession (`Lista` → `Livello` → `Lancio`…; first value of a block after `\begin{tabularx}`) |
| Math-mode awareness | no | partial | no | partial | no | math commands first in math; outside math `\sec` (secant) no longer hides `\section` |
| Preamble awareness | no | no | no | no | no | `\newcommand`, `\usepackage`… demoted after `\begin{document}` |
| Argument placeholders | caret in first `{}` | placeholders | snippets | placeholders | caret in first `{}` | caret in first `{}`, Tab to the next and out; form without optional `[]` preferred |
| `\ref{` / `\pageref{` | label keys | keys + context | keys + preview | keys + context | keys + section kind | + labels created by macros (`\incantesimo{X}` → `\label{X}`), kind affinity (`Figura~\ref{` → `fig:`), nearest first |
| `\hyperlink{` | — | — | — | — | explicit `\hypertarget` only | + targets created by macros: 1 470 on OBSSv2 |
| `\index{` | — | no | no | no | words | existing entries (2 375 on OBSSv2) |
| `\cite{` | fuzzy on key | key + info | key, title, author | key, title, author | fuzzy on key | + author/year in the detail |
| `\bibitem` keys | — | yes | yes | yes | no | yes |
| `\label{` proposal | no | no | no | no | no | `sec:`/`fig:`/`tab:`/`eq:` + slug of the heading or caption |
| `\beg` + environment | — | `\begin{env}` | — | — | `\begitemize}` (bug) | `\begin{itemize}…\end{itemize}` |
| Echo of the token being typed | — | no | no | no | yes | no |
| Duplicates (`\textbf` and `\textbf{}`) | yes | no | no | no | yes | merged |

## Design

1. **Context** (`completion::detect_context`): word/command, `\begin{`,
   options `[...]`, command argument `\cmd{` (also inside an option,
   `\item[\textbf{`), code languages.
2. **Matching tiers** (`completion_match::match_label`): 0 prefix,
   1 prefix of a segment (after `:` `-` `_` `.` `/` space, digit runs,
   camel case), 2 subsequence anchored on the first character or a segment
   start (`\tbf` → `\textbf`, `cap399` → `sec:capitolo3999`); subsequence
   only for commands and compound keys, never for plain words.
3. **Ranking**: tier, then the sum of
   - accepted before (10 000 per acceptance, persisted);
   - standard command (+1 500) and common-command prior (≤ 1 200);
   - succession in the document: `8 000·P(next | previous) + 300·ln(1+n)`,
     for commands (bigrams in the background `LatexIndex`) and arguments
     (`ArgumentModel`, keys `arg:<previous value>`, `start:<block>`,
     `cmd:<previous command>` at half weight);
   - math/preamble context (±), label kind (+3 000), label distance;
   - frequency of the word in the document (`100·ln(1+n)`, case-exact
     for commands); for arguments and environments the count with that
     command instead.
4. **Insertion**: mandatory arguments, caret in the first, Tab to the next
   and then after the command.
5. **Cost**: the LaTeX index (labels, targets, bigrams, macro effects)
   builds in a background thread (~100 ms on OBSSv2, ~12 MB); argument
   models are cached per command and refreshed at most every 1.5 s while
   typing. Per request on OBSSv2: 2–5 ms.

## Tests

- `completion_match::tests`: tiers, math mode, label kinds and proposals,
  argument model.
- `oxi_latex::index::tests::macros_that_create_targets_labels_and_index_entries`,
  `command_bigrams_follow_the_document`.
- `menu_audit::completion_follows_obss_sequences_and_prefers_standard_commands`:
  24 real cases on OBSSv2 (spell block, monster sheet, standard commands)
  and the `\beg` acceptance.
- `menu_audit::probe_completion_cost_on_obss` (ignored): cost and top
  proposals for 37 prefixes.
