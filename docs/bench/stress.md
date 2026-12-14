# Stress / reliability checks

> Run: **2026-12-14**, OxiPad 1.0.33 (installed binary for the GUI
> campaign; `cargo test --profile fast` for the editor campaign),
> Intel i7-1355U. Goal: try to crash or corrupt the editor with
> hostile inputs and anomalous situations, and record what happens.

## 1. Editor fuzz (deterministic, in the test suite)

Test: `operazioni_casuali_mai_panico_e_undo_redo_coerenti`
(`crates/oxi-editor/src/tests.rs`). Six hostile documents (empty,
single newline, single char, LaTeX with wide unicode, CRLF+tabs,
embedded NULs) × 1500 pseudo-random operations each (LCG, fixed seeds):
insert fragments, delete selection, undo/redo, random selection,
arrow/Home/End/Page keys, backspace/delete, fold/unfold all,
highlight and paragraph queries past the end of the buffer.

Checked after every operation: selection inside the text and on char
boundaries. At the end of each sequence: undo-all must reproduce the
initial text exactly.

**Result: PASS** — 9 000 operations, no panic, selection invariants
held, undo-all exact on every document (124 editor tests green).

### Known limitation found by this fuzz

With undo/redo **interleaved** in the random sequence, a full
redo-all afterwards may not reproduce the final snapshot byte-for-byte
(the history branches; likely interaction with the 300 ms typing
grouping). Without interleaved undo/redo the property holds on all
six documents. Impact observed: redo fidelity after branchy
undo/redo use; the text itself stayed consistent, undo integrity
held, and no crash or data loss occurred. Recorded here and in the
test as a known limitation pending investigation of the transaction
grouping — not hidden.

## 2. GUI campaign (Xvfb, real binary, scripted keys)

| # | Scenario | Outcome |
|---|---|---|
| A | Corrupt `settings.toml` (binary garbage) in a fresh home | Starts with defaults, stays alive, no panic in log |
| B | Seven hostile files open at once: empty, binary bytes 0–255, invalid UTF-8 Latin-1, NULs, a single 5 MB line, 200 000 lines, CRLF-only; then Ctrl+End, typing, Ctrl+Home, undo×2 | Opens and edits without crash or panic |
| B2 | Nonexistent path, unreadable file (chmod 000), and a directory passed as file arguments | Window opens, process alive, no panic |
| C | File modified externally while open; then type + Ctrl+S | No crash; the save did **not** blindly overwrite the external version (file kept the external content) — external changes are not silently lost |
| D | `SIGKILL` while running, then relaunch on the same home | Session restore reopens normally, no panic |
| E | Second instance launched while the first is running | Handover: second process exits 0, first keeps running |

All scenarios: process alive at the end (except the intentional kills),
no `panicked` lines in any stderr log.

## Limits of this campaign

- GUI driving is via scripted `xdotool` keys on Xvfb (software
  rendering); rendering-specific crashes on a real GPU are out of scope.
- The fuzz covers the editor core operations and public queries, not
  the full desktop command set (the menu audit test,
  `every_menu_item_works`, covers executing every menu entry instead).
- No power-loss/disk-full fault injection: save atomicity under a
  killed process mid-write is covered only indirectly by D.
