# Optimization audit (December 2026)

Full code review (static, no build run for the audit):
rendering/UI, text/syntax/search core, I/O-LSP-sync, workspace/dependencies/build.
Evidence is `file:line`; where the cost cannot be measured statically it
is marked as an estimate. Measurement tools already present: `tools/bench/`
(JSON baseline) and benches in `oxi-editor`/`oxi-syntax`/`oxi-latex-lexer`.

## Overview

- 191k LOC; **`oxi-desktop` alone is 120,710 LOC (63%)**, 119 files: it is the
  architectural bottleneck (compilation, tests: 527 of the ~1,221 `#[test]`s).
- The text core is already well designed: piece table (`oxi-text`), block
  line index, mmap snapshots ≥64 MiB, incremental LaTeX/Typst/Markdown
  highlighters with checkpoints. The problems are where that design
  is not applied all the way through.
- Recurring pattern: correct synchronous leaf crates, but dispatch on the
  wrong thread (`async move { blocking }` in iced, or even inline in
  `update()`). Only 2 uses of `spawn_blocking` in all of `oxi-desktop`.

## Measured after the optimization pass (2026-12-17)

Profile `fast`, commit `9b50e2d`, same machine and Xvfb software display as the
README baseline. Raw UI samples: `docs/bench/2026-12-17-fast-ui.json`.
These numbers are not directly comparable with the release-profile figures in
the README (LTO), so both references are kept with their profile stated.

- UI typing latency, 1 MB LaTeX, 200 measured keys (key to frame):
  base p50 3.26 ms / p99 4.75 ms; outline 3.22 / 4.62 ms;
  preview 3.55 / 5.05 ms; minimap 3.42 / 5.22 ms.
- Headless P2 benchmark (`OXIPAD_P2_BENCH=1`, 300 samples): p50 0.19 ms,
  p99 0.26 ms, max 10.42 ms.
- Startup/memory (`tools/bench_editors.py`, 3 runs):
  OxiPad 0.24 s startup, 0.32 s open 3 MB `.tex`, PSS 54 MB idle / 68 MB with
  file, CPU 0 %; Geany 0.41 s / 0.49 s / 72 MB / 85 MB / 0.25 %;
  Mousepad 0.27 s / 0.37 s / 56 MB / 86 MB / 0 %.
- LaTeX lexer (`samples/OBSSv2.tex`, 3 MB): 12.2 ms, 245 MB/s (`fast`;
  the release-profile baseline is 7.5 ms, 398 MB/s).

## LaTeX pass (2026-12-23)

Measured on `samples/OBSSv2.tex` (3 MB, 569-page PDF), same machine, old and
new binary back to back, software rendering under Xvfb, 300 keys typed in
the middle of the document (`tools/bench/bench_ui_latency.py`).

| What | Before | After |
|---|---|---|
| Key to frame, median | 5.2–5.3 ms | 3.4–3.5 ms |
| Key to frame, p99 | 10.8–11.6 ms | 5.5–5.6 ms |
| Memory after typing | 299–303 MB | 187 MB |
| Full LaTeX index | 67 ms | 32 ms |
| SyncTeX file load (51 MB unpacked) | 490–507 ms | 160–221 ms |
| Links of all PDF pages, once read | 83–119 ms | 3 ms |

Opening does not use less memory: about 146 MB instead of 136 MB for the
document alone, and the same 188 MB with the PDF preview open, which now
includes the SyncTeX index. The CPU left while typing after this pass was mostly
drawing: see the next section.

What changed:

- `oxi-latex`, `oxi-bibtex`: scanners jump between the bytes that matter
  (`memchr`) instead of visiting every character.
- Completion: the word index rereads only the text after the first edited
  byte and patches the sorted list; only words that can start like the prefix
  are compared; CWL commands are borrowed, not cloned.
- The background index rebuild waits at least 20 times its own duration
  (400 ms to 3 s). Above 256 KB the structure panel uses an index built in
  background instead of building it on the UI thread.
- SyncTeX: lines are parsed in place and points take 20 bytes. The index is
  loaded in background when the PDF preview appears.
- PDF: links and outline are extracted once, then the `lopdf` tree is freed.
- glibc only: two malloc arenas, set at startup (`limit_malloc_arenas`).
  Every rebuild thread used to keep its own. `MALLOC_*` or `GLIBC_TUNABLES`
  in the environment take precedence.

Repeat the kernel measurements with the examples `index_bench` (`oxi-latex`),
`synctex_bench` (`oxi-synctex`) and `preview_bench` (`oxi-pdf`); each prints a
fingerprint of its results, which must not change.

## Drawing and colouring pass (2026-12-23)

Same document and method as above, software rendering. CPU per key counts
only the typing (`bench_ui_latency.py` used to include the 800 Page Up keys
that place the cursor). "Before" is the version preceding both passes.

| What | Before | After |
|---|---|---|
| CPU per key | 42 ms | 12 ms |
| CPU per key, minimap on | 137 ms | 15 ms |
| CPU per key, preview panel open | 46 ms | 18 ms |
| CPU while typing (preview closed) | about 100% of a core | 30% |
| Memory after typing | 285 MB | 173 MB |
| First jump to a far line, colouring | 6.2–6.5 ms | 2.4–2.8 ms |

- Scrollbar, minimap and PDF link overlay keep their drawing until what they
  show changes (`KeptDrawing`). The scrollbar alone caused two more redraws
  per key; the minimap reread the document on every frame. This also helps
  with a GPU, but only software rendering was measured.
- `oxi-latex-lexer`: the state scan jumps to the next `%`, `$` or `\`; a
  property test compares it with the byte-by-byte scan. Bracket depth skips
  text the same way. Colouring while typing was already incremental.
- PDF preview: pages loaded while scrolling no longer move the view back to
  the top of the current page, which swallowed part of slow wheel scrolling.
- **Decision:** `vendor/iced_tiny_skia` is a patched copy of the software
  renderer, because these fixes cannot be made from outside the crate. The
  reasons, the pixel test and how to update or drop it are in
  `vendor/iced_tiny_skia/OXIPAD.md`.

## Startup and first-key pass (2026-12-29)

Xvfb, software rendering, about 2,500 installed font files (2,172 of them
Noto), medians of 10 starts; typing on a 2.5 MB Markdown file. "Before" is the
1.0.167 release build, "after" the slightly slower `fast` profile.

| What | Before | After |
|---|---|---|
| Start, no session | 0.25 s | 0.18 s |
| Start, real session (2.5 MB `.md` active, 3 MB unsaved `.tex`) | 0.40 s | 0.36 s |
| Font files opened at start | about 5,070 | about 2,540 |
| First key after placing the cursor | 58 ms | under 8 ms |
| Worst key while typing | 39 ms | 3.3 ms |

- Icons: the SVG renderers read every system font to draw the first icon.
  They now do it only for an SVG with text, and the one icon with text
  (`file-pdf.svg`) uses paths. **Decision:** this needs a patched copy of
  `iced_wgpu` next to `iced_tiny_skia`; see `vendor/iced_wgpu/OXIPAD.md`.
- Word index: after an edit the blocks that follow it keep their boundaries.
  A boundary moving by one line used to shift all the next ones, so half of
  the document was read again every few dozen keys.
- Word and LaTeX indexes of documents over 256 KB are prepared in background
  at the first click or cursor movement. Typing before they are ready builds
  them at once, as before.
- Left: the single font scan that the text engine needs (about 0.06 s here).
  With a GPU, start time was not measured.

## P0 — verified freezes and per-keystroke costs

1. **Synchronous Git gutter/blame in `update()`** — `ensure_git()` →
   `gitview::inspect()` (2–3 subprocesses without timeout) on every tab change,
   after a typing pause and on save
   (`crates/oxi-desktop/src/app/state_documents.rs:157`,
   `gitview.rs:323-377`). Fix: worker thread+oneshot as the Git panel
   already does (`GitRefresh`), apply the result per revision.
2. **Synchronous format-on-save and ChkTeX on the save path** — formatter
   up to 30 s inline; ChkTeX `Command::output()` without timeout
   (`app/state_documents.rs:1500-1514,1578`, `latex_tools.rs:1862-1910`).
   Fix: background task (pattern `export_as.rs`) and single runner
   `oxi_build::process` with timeout.
3. **`gsettings` spawned from `view()`** with an active system theme
   (`themes.rs:174-196`): 1–2 processes per frame. Fix: cache the result.
4. **Mouse flood** — every pixel generates `Msg::Pointer` → full rebuild of
   `view_inner` (menubar, dock, overlay) plus canvas redraw
   (`main.rs:3358-3360,3517-3520`, `app/layout.rs:157-444`). Fix: subscribe
   to raw pointer events only during drag/resize; coalescing.
5. **No damage tracking in the editor canvas** — `Program::draw` recreates a
   full-page `Frame` and redraws everything on every message; per line:
   gutter string, segment extraction (allocation), `styled_runs_abs`
   with **one `String` per visible character**, `Advanced` shaping per run
   (`oxi-editor/src/view.rs:1391-1867`, `editor.rs:5306-5360`).
   Fix: `canvas::Cache` keyed by `(revision, viewport, size, palette)`;
   runs as byte ranges instead of strings.
6. **Non-incremental Code highlighting** — every keystroke invalidates and
   retokenizes the whole window (up to 400 lines/64 KiB); cache only with an
   identical window, so misses even when scrolling by 1 line
   (`oxi-editor/src/highlight.rs:438-440,657-670`). Fix: same treatment
   as LaTeX (lexer stack checkpoint, `tokenize_with_stack` already exists
   in `oxi-syntax/src/engine.rs:1290`).

## P1 — high structural costs

7. **Edits on owned snapshots under 64 MiB**: `replace_range` shifts the whole
   file tail on every keystroke (`editor.rs:4767-4770`) and
   `from_text` holds **two copies** of the document (`lib.rs:276-283`,
   `editor.rs:901-904`). Fix: lower the pieces threshold or default to pieces;
   move owned bytes instead of copying them.
8. **Piece table**: `apply` recreates all pieces and the index on every edit
   (`oxi-text/src/lib.rs:742-835`); `edit_bytes` is append-only, undo copies
   text: memory grows monotonically. Fix: splice in-place +
   compaction when dead bytes exceed a threshold.
9. **O(document) wrap mode**: resize → re-wraps the entire document
   during draw (`editor.rs:2050-2064,2377-2384`); on every newline the
   whole prefix-sum tail shifts (`editor.rs:2119-2123`); cache
   validation scans every line on every edit
   (`editor.rs:2090-2091`). Fix: debounce widths on resize; block/Fenwick
   structure like `LineIndex::Blocks`.
10. **One-shot full-document LSP**: new process per request,
    `initialize` + `didOpen` with the full text, no `didChange`
    (`oxi-lsp/src/lib.rs:460-547`); desktop side clones the text on the
    UI thread and completion has no anti-overlap guard (`app/lsp.rs:12-34`).
    Interim: `spawn_blocking` + guard; goal: persistent server per
    workspace with incremental sync.
11. **Tick (20/60 s) with synchronous FS work**: recursive file browser
    scan with `canonicalize()` per file, project walk depth 5,
    synchronous reloads, recovery with serialization+`sync_all` of all
    buffers (`main.rs:2979-3011,5853-5934`, `recovery.rs:101-135`).
    Fix: scans and recovery writes on a thread; `notify` long term.
12. **Workspace search**: single-threaded, reads every file whole, recompiles
    the regex on every `replace` (`oxi-search/src/pq.rs:206-222,449-465`);
    the `grep-searcher`/`ignore`/`oxi-encoding` dependencies are declared
    but **never used**. Fix: cache compiled regexes in `oxi-regex`, parallel
    `ignore` walker, per-line streaming.
13. **`oxi-text` offset conversions copy the whole buffer** on each call
    (`byte_of_char`, `point_of_byte`, `lib.rs:492-497,977-1028`) — exactly
    those used by LSP on every keystroke. Fix: iterate pieces as
    `text_range` already does.

## P2 — workspace, build, dependencies

14. **Spike crates in members**: `oxi-syntect` (declared unwired) and
    `oxi-editor-view` (zero dependents) compiled on every `--workspace` build;
    `syntect` drags in a second `fancy-regex`. Exclude or remove.
15. **Version dedup**: `fontdb` 0.16 (`oxi-pdf`) vs 0.23 (desktop) → font
    stack compiled multiple times (`read-fonts`/`skrifa` ×5 in the lock);
    `toml` in 3 versions; duplicate crypto families via `russh`.
    Fix: `[workspace.dependencies]` with one version per family.
16. **`lopdf` only to extract PDF links** (83 ms vs 5 ms for hayro, with
    `catch_unwind`): 24 lock dependencies. Extract via `hayro-syntax`.
17. **Feature leak**: `oxi-editor` default includes `view` (iced) despite being
    a kernel member; `typst-syntax` unconditional but used only with
    `highlight`; `oxi-build`/`oxi-db` drag in formats/drivers for everyone
    (feature unification). Make them optional and enable from desktop.
18. **Unused dependencies**: `serde` in `oxi-lsp`; `grep-searcher` and
    `oxi-encoding` in `oxi-search`. Zero-risk removal.
19. **HTTP bypassed**: `oxi-http` exists but `oxi-rest`, plugin catalog,
    update-check reimplement `ureq::AgentBuilder` (one with a hand-written
    rustls verifier). Route everything through `oxi-http`.
20. **Release profile**: add `strip = "symbols"` (size only);
    consider CI tests without fat-LTO (`cargo test --release --workspace`
    pays LTO+codegen-1 on tests too). **Not** `panic="abort"`:
    `oxi-pdf` uses `catch_unwind`.
21. **`oxi-ai` listed twice** in the workspace members (`Cargo.toml:9-10`).
22. **`oxi-desktop` test cost**: ~25% of the crate is `#[cfg(test)]`
    (`menu_audit.rs` 9,462 LOC): moving tests to `tests/` would help
    incremental test builds, not production.

## P3 — allocations and micro-optimizations

- `styled_runs_abs`: one string per character (see P0.5); `display_column`
  rescans from the start of the line on every call (`editor.rs:5103-5109`).
- `oxi-fuzzy`: ~5 structures allocated per candidate + nested DP matrix
  (`lib.rs:143-168`). Reusable scratch buffers, top-k with
  `select_nth_unstable`.
- `oxi-encoding`: decodes the whole file 2–3 times for detection;
  `encoding_sample` (cap 8 KiB) never used in the detect path
  (`lib.rs:130-187`, `detect.rs:215-300`).
- `oxi-syntax` engine: state name clone + hash per token, clone of
  `token_type` per emitted token (`engine.rs:1376-1488`): intern states.
- `Walker` O(n²): `pending.remove(0)` and patterns converted per file
  (`oxi-search/src/lib.rs:314-340`). `VecDeque` + precompiled patterns.
- SyncTeX: lock held during parse, cache with 1 entry,
  `canonicalize` per jump (`oxi-synctex/src/lib.rs:74-92`, `index.rs:252-269`).
- DB: schema with up to 500 sequential queries in `load_schema`
  (`db_tab.rs:332-349`); `update_cell` with CAST on every column
  (`oxi-db/src/lib.rs:669-702`).
- AI streaming: reparse of the entire markdown response on every flush
  (40 ms) → O(n²) on long responses (`ai_panel.rs:957-963`);
  `post_json_lines` without a total cap (`oxi-http/src/lib.rs:191-228`).
- `view()` builds popups/splitters/tooltips even when invisible
  (`app/layout.rs:183-218,683-1151`): lazy construction in handlers.
- PDF lens: new texture upload per mouse pixel (`pdf_tab.rs:341-346`).
- Undo grouping: `format!` concatenation per merge → O(group²) on
  held backspace (`oxi-text/src/lib.rs:464`).
- Anti-ReDoS guard present but never called in the production path
  (`oxi-regex/src/lib.rs:34-49` vs `python_compat.rs:516-547`).

## Already good (do not regress)

- `oxi-text`: piece table, zero-copy `text_range`, streaming save;
  block line index; incremental LaTeX/Typst/Markdown highlighters;
  lexers compiled with `Weak` cache (one compilation per N files).
- `oxi-desktop`: LaTeX/pandoc/export build, DB, FTP/SFTP, AI, web-search
  and update download already on separate threads with cancel handle; menus
  memoized with generation counter; status counts with cache;
  bench instrumentation with ~zero cost when disabled.
- Workspace: `resolver="2"`, `default-features=false` on `zip`/`image`/
  `iced`/`russh`, unique `rustls`/`ring` in the lock, `fast`/`auto` profile
  for everyday use, good dead-code hygiene (14 `allow(dead_code)`, 5 TODOs).

## Suggested order of attack

1. Pointer flood (gate/coalesce) + canvas/highlight runs cache — it is the
   constant cost on every interaction.
2. Git inspect and format/chktex off the UI thread + timeout everywhere
   (eliminates guaranteed freezes).
3. Incremental Code highlight (checkpoint like LaTeX).
4. In-place piece table splice + compaction; lower pieces threshold.
5. Wrap: resize debounce + block/Fenwick prefix sums.
6. Regex cache + parallel/streaming search; active ReDoS guard.
7. LSP: interim `spawn_blocking`+guard, then persistent server.
8. Workspace cleanup: exclude spikes, dedup versions, drop `lopdf`,
   unused dependencies, `strip="symbols"`.
9. Measure with `tools/bench/` before/after each change (existing
   baseline); do not optimize renderer/features (wgpu vs tiny-skia, svg)
   without a measurement.
