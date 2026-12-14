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

## 3. Toggle storm (contradictory options at speed)

Test: `raffica_toggle_contrastanti_non_crolla` (`visual_tests.rs`,
headless iced simulator). 400 deterministic random steps mixing:
25 toggle actions (wrap, minimap, line numbers, panels, toolbar,
status bar, whitespace/EOL, auto-indent, auto-close, smart
typography, paragraph focus, read-only, focus/typewriter modes,
plain-text mode, git gutter, theme...), cycling through **all
built-in themes**, cycling through **all highlight modes**
(plain/LaTeX/Markdown/Typst + every code language), and opening the
Preferences dialog. Full window layout every 50 steps; the active tab
must survive every step.

**Result: PASS** (2.1 s). No panic, no lost tab, final theme valid.

## 4. The 8 GB document — **limitation found**

A sparse 8 GiB file (marker lines every 256 MiB, otherwise NUL bytes;
136 KiB on disk) was opened with the installed binary under Xvfb,
fresh home, RSS sampled every few seconds (guard: kill above 4 GB
after the first observation):

- Within ~5 s the process reached **~16 GB RSS** and was killed by
  the guard. On a smaller machine this is an OOM-kill risk.
- Cause, from code inspection: `TextBuffer::from_path` does map the
  file (`memmap2`, no copy) and lazily builds line starts, but
  `Editor::new` then calls `refresh()`, which materializes the whole
  buffer into the editor's own `String text` snapshot
  (`TextBuffer::text()` copies every piece). Resident set is then
  ≈ mapped pages touched + an 8 GiB heap string. The byte-by-byte
  line-start scan adds seconds-to-minutes before the first frame on
  cold caches.
- In other words, the mmap is real at the `oxi-text` layer, but the
  editor widget defeats it: a multi-gigabyte file currently needs
  comparable free RAM. The README claim has been corrected to say
  so. A proper fix means removing the editor's full-text snapshot
  and reading ranges from the buffer on demand (typing path already
  uses range reads) — a dedicated refactor, not a tweak.

Reproduce (careful: on a machine with little free RAM this can OOM):

```bash
python3 -c "open('/tmp/tex8.tex','wb').truncate(8*1024**3)"
OXIPAD_HOME=/tmp/big8-home oxipad /tmp/tex8.tex &  # watch RSS!
```

## Limits of this campaign

- GUI driving is via scripted `xdotool` keys on Xvfb (software
  rendering); rendering-specific crashes on a real GPU are out of scope.
- The fuzz covers the editor core operations and public queries, not
  the full desktop command set (the menu audit test,
  `every_menu_item_works`, covers executing every menu entry instead).
- No power-loss/disk-full fault injection: save atomicity under a
  killed process mid-write is covered only indirectly by D.
