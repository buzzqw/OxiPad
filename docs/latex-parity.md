# LaTeX parity vs TeXstudio

> Audit 2026-12-11. Target: lexer quality and LaTeX functionality at
> least equal to TeXstudio. Reference behaviour for the port remains
> NotePadPQ 2.3.0 (itself TeXstudio-inspired); divergences from
> 2.3.0 stay registered in [`divergences.md`](divergences.md).

## Already at parity or beyond

| Area | TeXstudio | OxiPad |
|---|---|---|
| Lexer speed | QSyntaxHighlighter, ~26 MB/s class | **261 MB/s** worst case (`bench/lexer.md`), incremental visible-lines only |
| Lexer coverage | math/verbatim/comment/env modes, `\verb`, starred envs | same, plus checkpointed line states across jumps (`oxi-latex-lexer`) |
| Highlight classes | command/structure/ref-arg/option | same set (S_OPTION, S_REF_ARG distinct palette) |
| Completion | CWL commands/env/labels/packages/files, keyvals | local engine (`completion.rs`): CWL bundled+user+project, custom commands, contexts, snippets, API dicts, fuzzy citations |
| Project index | multi-file root, included files | same (`oxi-latex` index, incremental-ish cache) |
| Build | latexmk chains, profiles, log errors clickable | profiles + streaming + clickable diagnostics |
| PDF/SyncTeX | embedded viewer, forward/inverse | preview panel: continuous, crop, fit, zoom, SyncTeX follow/highlight, external viewer |
| Insert wizards | sections/envs/images/tables via menus | LaTeX menu + symbol palette + table ops + image insert |
| External checkers | ChkTeX/lacheck/latexindent | same tools via external palette |

## Gaps found by the audit (all implemented 2026-12-11)

1. **Reference checker surfacing** — the index computes undefined
   references/citations, duplicate and unused labels, but the desktop
   never showed them. TeXstudio has a dedicated checker panel.
2. **Inline diagnostics** — no squiggles in the editor for undefined
   refs/cites, duplicate labels, or hunspell results (spellcheck was
   a status count only). TeXstudio underlines them inline.
3. **Citation completion detail** — candidates were bare keys;
   TeXstudio shows author/year from the .bib entry.
4. **Bracket/environment matching highlight** — none in the editor.
   TeXstudio highlights the matching `\begin`/`\end` and braces.
5. **Command calltip** — no signature tooltip while typing a command
   (TeXstudio shows the CWL signature). Status-bar calltip added.
6. **Environment auto-close on completion** — accepting `\begin{env`
   left the user to type `\end{env}` manually.
7. **Lexer markers** — `% !TEX` magic comments and TODO/FIXME inside
   comments get the special style instead of plain comment colour.
8. **ChkTeX quickfixes** — `oxi-latex::quickfix` existed but was not
   wired to diagnostics (click applies goto only). Now: "Correggi"
   button on fixable build diagnostics applies the fix to the source
   line and drops the diagnostic.

## Deferred (documented, not in this pass)

- Structure tree drag&drop section moving across files: same-file
  and cross-file (open tabs) implemented 2026-12-11 (one undo step
  same-file; insert-then-delete, two undo steps, cross-file).
- Visual tabular editor dialog (menu text ops exist).
- Math formula preview rendering.
- Bracket-pair *colourization* by nesting depth: implemented
  2026-12-11 (Bracket1-5 theme classes, depth from a bracket stack
  seeded at the lexer window start).
- Structure drag&drop (see above) and math preview remain deferred.
  (Usage-count ranking and snippet tabstop cycling, initially
  deferred here, were implemented with the completion engine.)
