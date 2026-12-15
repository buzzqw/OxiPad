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

## 4. The 8 GB document — **found, largely fixed**

First measurement (sparse 8 GiB file, marker lines every 256 MiB):
within ~5 s the process reached **~16 GB RSS** — the mmap was real at
the `oxi-text` layer, but `Editor::new` materialized the whole buffer
into its own `String` snapshot, and several desktop paths copied the
full text again (menu context per frame, LaTeX project resolution,
outline scan). Fixes applied, each found by sampling the running
process (`smaps`) and stack traces (`gdb` as parent):

- **Mapped snapshot**: `Editor` now borrows the mmap (`TextSnapshot`)
  until the first edit, **only for files ≥ 64 MB**
  (`MAPPED_SNAPSHOT_MIN_BYTES`). Below the threshold the snapshot stays
  an owned copy: an external in-place truncation/rewrite of an open
  file must not SIGBUS the renderer or change bytes under a `&str`
  (test `file_piccolo_non_usa_snapshot_mappato_e_resiste_al_troncamento`).
  Above it the risk is the accepted mmap-viewer limit documented in
  `oxi-editor-view`. Line-start scan uses `memchr` with
  `MADV_SEQUENTIAL` + `MADV_DONTNEED` (verified via `strace`), then
  the advice returns to `MADV_NORMAL` for the editor's random access.
- **Lazy wrap cache**: `mark_wrap_all` no longer allocates one `Vec`
  per line (that alone was ~3.2 GB at 134M lines).
- **No per-frame copies**: `document_text` returns `Cow<str>`;
  `resolve_project_root` works on references and scans only the
  head for preamble checks; `is_document_root` reads 256 KB;
  index/outline work is skipped above 64 MB.

Re-measurement (realistic 7.8 GB file, ~58-byte lines, 134M lines,
Xvfb, fresh home): **window after 16.7 s** (UTF-8 validation + line
scan + index conversion), then stable at **Private_Dirty ≈ 2.17 GB**
— almost exactly the two exact line indexes (buffer + editor,
8 B/line each). RSS reads higher (~9.6 GB) because ~7.4 GB are clean
evictable mmap pages. Ctrl+End/Home/PageDown work with no growth.
Remaining limits, honestly: the exact per-line indexes cost
16 B/line total (a sparse/block index would be the next step), and
the **first edit still materializes a full owned copy** — viewing
and navigating are lazy now, editing a multi-GB file is not.

### Update (point 6): editing without the full copy

The first edit no longer materializes the text: the editor reads the
piece table directly, the buffer's line index is released (one index,
not two) and huge edited files use a block line index. On the N97 with a
1 GB / 17.3 M-line file: first edit 0.6 s → 97 ms, RSS 2.3 GB → 137 MB,
keystroke at the start of the file 190 ms → 15 µs, undo 2.6 s → 17 µs.
Save streams the pieces; search works in windows. See `docs/status.md`
› Huge files.

## Limits of this campaign

- GUI driving is via scripted `xdotool` keys on Xvfb (software
  rendering); rendering-specific crashes on a real GPU are out of scope.
- The fuzz covers the editor core operations and public queries, not
  the full desktop command set (the menu audit test,
  `every_menu_item_works`, covers executing every menu entry instead).
- No power-loss/disk-full fault injection: save atomicity under a
  killed process mid-write is covered only indirectly by D.
