# fixtures/ui — reference data, not OxiPad's own UI

These files are **oracles**: snapshots taken from NotePadPQ 2.x (the
application OxiPad replaces) so the Rust tests can prove parity. They are
not a description of OxiPad's current menus or toolbars.

- `menubar.json`: NotePadPQ's menu bar as it was, including entries that
  only made sense there ("About Qt...", "About NotePadPQ...", "○ Fallback
  Python LaTeX attivo"). OxiPad's real menu is built in
  `crates/oxi-desktop/src/menu.rs`; the tests check that every reference
  entry has an equivalent, and `parity.tsv` records deliberate differences.
- `parity.tsv`: reference entry → OxiPad action, with the reason for every
  difference.
- `npq_*.{tsv,json}`: other NotePadPQ snapshots (context menus, toolbars,
  LaTeX dialogs and tooltips, tables, crypto test vectors, spelling words).
- `themes.json`: the 17 built-in themes, carried over unchanged (contrast
  measurements-note: contrast enforced by the WCAG AA tests).
- `actions.json` (NotePadPQ's 193 actions and shortcuts), `style_map.json`
  (its lexer style → theme key table) and `icons/` (its toolbar icons):
  kept for reference while porting; no test reads them today.
- `menubar.json` and `parity.tsv` are read by `menu_audit`
  (`notepadpq_parity`); `npq_spell_words.json` by `spell.rs`.

Changing a file here changes what the tests treat as true: do it only with
a recorded reason (see `AGENTS.md`, rule 1).
