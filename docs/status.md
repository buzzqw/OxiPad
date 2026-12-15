# Project status

> Updated: **2026-12-15**, OxiPad 1.0.x. Operational plan:
> [`todo.md`](todo.md). Resume guide: [`handoff.md`](handoff.md).

## Objective

Functions must be complete and idempotent, the interface coherent, and
CPU/RAM/latency low. Every closed item needs behavioural and (where visual)
screenshot proof; hot paths need before/after numbers. LaTeX comes first when
in doubt.

## Current state

- **Desktop:** `cargo test --profile fast -p oxi-desktop` green (437 tests,
  1 ignored). `every_menu_item_works` on the development mini PC (Intel N97,
  no TeX Live / pandoc / hunspell): **626 entries run, 0 failed, 20 skipped**
  for missing programs. The 642/642 zero-skip run was on the retired test PC
  that had TeX Live, `latexmk`, `texlab`, `synctex` and `pandoc`.
- **Per-crate suites** (`-p oxi-editor`, `oxi-config`, `oxi-plugin`,
  `oxi-syntax`) green after every change. Full workspace, clippy and LTO runs
  are not repeated on the mini PC at every step (compile time); `fmt --check`
  runs at every commit.
- **Exports:** DOCX/ODT open in LibreOffice (headings, lists, tables, quotes,
  code); Markdown PDF contains embedded images. Checked by
  `tools/export_validate.sh`; DOCX/ODT parts are parsed by a unit test.
- **Crypto:** byte-compatible vectors (AES-256-GCM, ChaCha20-Poly1305,
  legacy envelopes).
- **LaTeX:** manual search, 339-command hover tooltips, formatter, PDF viewer,
  build tabs, commit/push/pull/stash in the Git panel.
- **Performance (Xvfb, software rendering, Intel N97, `fast` profile,
  2026-12-15):** startup to mapped window **118 ms** (no file) and **259 ms**
  (`OBSSv2.tex`, 3 MB); PSS at rest **49 MB** and **73 MB**; idle CPU **0
  ticks in 4 s** in both cases. Method: median of 5, fresh `OXIPAD_HOME`,
  `xdotool` poll for the window, `Pss` from `smaps_rollup` after 3 s, `/proc`
  `utime+stime`. "Mapped window" is not the first painted frame. On the real
  display: idle PSS 69 MB and typing p50/p95 6.0/11.7 ms (point 7).
- **Idle tick:** adaptive (20 s under 1 MB, 60 s for large documents or when
  the status bar is hidden), so huge files do not redraw the whole window.

## In one line

OxiPad is a pure-Rust editor with a piece-table buffer, incremental syntax
highlighting, mmap viewport for large files and an iced frontend: build
profiles with streaming output, PDF/SyncTeX preview, movable panels, context
menus, signed WASM plugins plus built-in Rust plugins, 17 themes and a
nine-language interface (it/en/de/es/fr/pl/ru/zh/hi).

## Verified

- Per-crate `cargo test --profile fast -p …`: green (see above). Full
  `--workspace` release run and workspace clippy: green on a faster machine
  on 2026-12-15 (see the final section below).
- `cargo fmt --all -- --check`: green.
- `python3 tools/ledger_check.py --strict`: 75 entries, 0 errors.
- Full menu collaudo (`every_menu_item_works`): green — every menu leaf is
  executed with real effects (latexmk, synctex, texlab, git, rustfmt where
  present); entries whose program is missing are reported as skipped.

Environment note: the current development machine (Intel N97 mini PC) has
no TeX Live, `latexmk`, `texlab`, `pandoc` or hunspell, so 20 menu entries
are skipped there. The zero-skip run (`642/642`) dates from the retired test
PC that had them; SyncTeX with Tectonic has never been verified.

## Performance

- LaTeX lexer: **11.5 ms / 3 MB** (261 MB/s) on `samples/OBSSv2.tex`, 18.7 ms
  on denser `samples/SADE.tex` — methodology in [`bench/lexer.md`](bench/lexer.md).
- Typing latency, Intel N97, 1 MB LaTeX document, cursor at the end
  (`tools/bench/bench_ui_latency.py`, `fast` profile, 200 keys):
  - Xvfb (software): key→draw **p50 4.0 ms, p95 5.3 ms** (was 81 / 104);
    outline 4.0/5.6, preview 4.1/5.3, minimap 3.8/5.1.
  - Real display (Xorg, Intel ADL-N GPU via wgpu/Vulkan, `--display :0`):
    **p50 9.4 ms, p95 12.7 ms** (was 80 / 101): under the 16 ms target.
  - The old figure was *not* rasterization: the real GPU measured the same
    80 ms. Causes, all on the UI thread:
    - a quadratic loop in `Editor::fold_markers` on every draw (73 ms);
    - completion rescanning the whole prefix and resolving project files;
    - the menu context re-resolving the LaTeX build profile (project root
      on disk, regexes over the first 256 KB, ~8 ms) on every key release
      and every debounce message: key releases no longer invalidate it,
      and the profile name is memoised (2 s, or 30 s while the first
      256 KB are unchanged; cleared when a menu opens or the profile store
      changes; builds always resolve afresh). With the 2 s limit alone a
      key every 2 s paid the full resolution again: view p99 11.6 ms,
      now 0.7–1.0 ms;
    - the LaTeX structure in the preview panel built every row (thousands
      on 1 MB): only the visible window is built now.
  - Partial redraw was not needed: iced 0.14 has no damage regions, and
    the editor draw is 0.4–1 ms; the rest of a frame is vsync wait.

## Code check and optimization (2026-12-15)

- Clippy `-D warnings` clean on the crates touched in this round
  (`oxi-syntax`, `oxi-editor`, `oxi-config`, `oxi-plugin`, `oxi-desktop`,
  all targets): six findings fixed.
- Compiled lexers are shared between open documents (`Lexer::shared`, held
  by `Weak`): a Python lexer costs ~70 ms to compile on the N97, so twenty
  Python files restored from a session went from ~1.4 s to 89 ms on the UI
  thread. Memory is released when the last document of a language closes.
- Themes are handed out as `Arc` instead of a full clone (maps plus the
  theme's raw JSON) on each of the many `chrome()` calls per frame. This
  also fixes a bug: a theme re-imported or edited under the same name kept
  showing the old colours until another theme was picked.
- Six size checks no longer copy a huge document to measure it (point 12).
- Typing latency after the batch (N97, Xvfb, 1 MB LaTeX): p50 3.09 ms,
  p99 5.03 ms (was 3.2 / 5.0).

## Accessibility

- Alt+letter opens menus (existing Alt shortcuts win), letters jump to items
  in an open menu, Enter is the default only in non-destructive dialogs.
- Interface text is WCAG AA (≥ 4.5:1) with every theme; the option
  "Contrasto minimo WCAG AA" raises the editor palette and tokens of any
  theme too (all 17 built-ins pass, test-pinned).
- Interface zoom 80–200 % (`view/ui_scale`), applied live.
- Screen readers remain blocked on iced exposing AccessKit; plan and
  measurements in [`accessibility.md`](accessibility.md).

## Honest states (point 12)

- The four features listed as "runtime-less" were re-checked: they work.
  Two toggles were inert until restart and now apply at once (Vim mode on
  open documents, Mermaid in the open preview); re-applying any other
  preference no longer drops Vim out of Insert mode.
- A document opened in piece mode (over 64 MB) shows «⚠ File enorme» in
  the status bar, with a tooltip naming what is off (syntax colours,
  folding, local completion) and what stays fast.
- Six size checks called `text().len()`, copying a huge document whole
  just to measure it; they use `len_bytes()` now.

## Plugin catalog (point 11)

- Plugin Manager › Catalogo downloads a signed `index.json`
  (`plugin/catalog_url`), lists the plugins with their installed state and
  installs, updates or uninstalls them; new plugins are loaded at once.
  Checks: index signature (own Ed25519 domain), size and SHA-256 per file,
  plugin signature, id/version match, atomic replacement; `file://`
  catalogs work. `oxipad-plugin-sign catalog` builds and signs the index.
  Verified in the GUI with a local catalog and a development key.
- **Open (maintainer):** official key pair, release builds with
  `OXIPAD_PLUGIN_PUBKEY`, the public `oxipad-plugins` repository and its
  first plugins. Until then the default URL answers 404 and builds without
  the key refuse to install (both shown in the dialog).

## User languages and hex editing (point 9)

- **User-defined languages:** TOML files in `<config>/languages/` (name,
  extensions, line/block comment, keywords, types, builtins, string
  delimiters, operators, case option) become rule tables for the same
  engine as the shipped lexers; they win over a shipped language with the
  same extension and appear in Documento › Linguaggio. «Definisci
  linguaggio utente…» writes a commented template and opens it; saving any
  file in that folder reloads the languages and recolours open documents;
  invalid files are reported by name and reason. Not a full Notepad++ UDL
  (no folding keywords, no delimiters with nesting).
- **Hex editor:** the hex dock edits files on disk — click a byte for the
  cursor, overwrite / insert / delete, Replace All on byte sequences, undo
  and redo, changed bytes in red. A byte piece table keeps the original on
  disk: only the visible rows are read, at any file size. Saving streams to
  a temporary file in the same folder, syncs it, keeps the permissions and
  renames it over the original; a text tab of the same file is reloaded,
  and saving is refused while that tab has unsaved edits. Unsaved
  documents stay read-only in the dock.

## Interface font fallback

- cosmic-text's default sans-serif is «Open Sans»; where it is not
  installed (plain Debian, the N97) Medium-weight ASCII labels — the whole
  menu bar, most buttons — rendered **empty**. `ensure_sans_serif_family`
  now points sans-serif at the first installed family among Open Sans,
  Noto Sans, Cantarell, Ubuntu, Inter, DejaVu Sans, Liberation Sans, Lato.
  Verified by screenshot on a fresh profile (Xvfb and real display).

## Crash recovery (point 8)

- Every 30 s, when an unsaved or untitled buffer changed, all unsaved
  buffers are written atomically to `<data>/recovery.json` (session
  format). A regular exit removes it; if it is still there at startup the
  last run crashed and a dialog lists the buffers: **Restore** reopens
  them (replacing older untitled buffers from the session, no duplicates),
  **Discard**/Esc keeps the file as `recovery.prev.json`. On by default
  (`file/crash_recovery`, Preferences › File). Restored file-backed
  buffers stay modified, so «Confronta con file salvato» shows the
  differences. Not covered: huge documents opened in piece mode.
- Verified end to end under Xvfb: text typed in a new document, process
  killed with SIGKILL, restart shows the dialog and restores the text.

## Memory (point 7)

- Only the GPU's own Vulkan driver is loaded (`select_gpu_drivers`, see
  `docs/bench/editors.md`): PSS idle on the real display 131.5 → 69.4 MB,
  Xvfb bench RSS 236 → 76 MB, typing latency better on both. Opt-out:
  `OXIPAD_GPU_PROBE_ALL=1`. LSP, terminal, PDF, database, dictionaries
  and translations were already loaded on first use.

## Huge files: editing without copying

- Files ≥ 64 MB (`MAPPED_SNAPSHOT_MIN_BYTES`) open on the mapping as
  before; the **first edit no longer copies the file**: the editor reads
  from the piece table (`TextSnapshot::Pieces`), slices inside one piece
  are borrowed, the few that cross pieces are copied once per edit
  (`elsa::FrozenMap`). Adjacent typed pieces merge; piece lookup is a
  binary search.
- One line index instead of two: the buffer releases its index after the
  editor takes it; on huge edited files the index is block-based
  (4096 starts per block with a per-block shift), so an edit costs
  O(block + blocks), not O(lines).
- Undo/redo apply only the transaction's edits (no full rebuild).
- Measured on the N97, 1 GB / 17.3 M lines (`costo_modifica_file_enorme`,
  ignored test with `OXIPAD_HUGE_FILE`): first edit 0.6 s → 97 ms and RSS
  2.3 GB → 137 MB; keystroke 190 ms → 15 µs; newline 290 ms → 43 µs;
  undo 2.6 s → 17 µs.
- Desktop: save streams the pieces to a temporary file and renames it;
  search runs in 8 MB line-aligned windows with 64 KB of context
  (identical results to the whole-text search in the test); bracket
  matching uses a 1 MB window; the build profile reads the first 1 MB.
- Guarded by `oxi_editor::materializations()`: typing, moving, drawing,
  timers, search and save on a huge edited file make **no** full copy
  (`huge_file_typing_never_copies_the_whole_text`,
  `huge_file_search_and_save_stream_without_copies`; reference-model fuzz
  in both modes).
- Limits in piece mode: no syntax colours, folding or local completion
  (like outline and the LaTeX index above 64 MB); a match longer than
  64 KB across two search windows can be missed; no save formatting or
  local-history snapshot; non-UTF-8 or BOM huge files, Replace All and a
  few rare commands (Vim registers, sorting) still build one full copy.

## Undo/redo

- The random-operation stress (`oxi-editor` tests,
  `operazioni_casuali_mai_panico_e_undo_redo_coerenti`) checks the editor
  against a reference model of linear history (list of texts + index) at
  every step: text, undo/redo depth, return value of `undo()`/`redo()`,
  the 256-step limit, and that a step leaving the text unchanged adds no
  undo step. 6 documents × 8 seeds, about 96,000 checked steps. The old
  "known limit" (full redo not reaching the snapshot) was the test's own
  mistake: a sequence ending with undos leaves the snapshot in the middle
  of history; full redo reaches the tip, and now this is asserted. A
  mutation (redo stack not cleared after an edit) fails at step 31.

## Shortcut profiles and compact LaTeX menu

- Profiles Notepad++, UltraEdit, VS Code (`keymaps.rs`): each key goes to
  the equivalent command and leaves every other command that used it;
  custom shortcuts apply afterwards. Keys the editor would consume
  (Ctrl+Shift+↑, Alt+↑) reach the application only while a profile claims
  them (per-thread filter in `oxi-editor`); default profile: no filter.
  Chosen in Preferences › Language and on the welcome page.
- Compact LaTeX menu (Preferences, off by default): 84 snippet entries
  (boxes, character styles, font size, spacing, accents, review comments,
  magic comments) leave the bar and stay in the command palette.
- Tests: `keymaps::tests`; typing latency unchanged (N97, Xvfb: p50 3.9,
  p95 5.4, p99 5.9 ms).

## Macros

- Recorded as actions, not keys: menu commands by their untranslated
  path, Find/Replace with every option, editor keys. Readable JSON in
  `macros/`; old key-only files still load. Run once, N times, or to the
  end of the file; saved macros and `.rhai` scripts are menu items
  (palette, custom shortcuts). Rhai scripts run on their own thread and
  ask the UI thread for each operation (no `unsafe`); stopped after 10 s
  or 50 M operations. Manual: `docs/manuali/MANUAL_EN.md` › Macros.
- Tests: `macros::tests` (recording without duplicates, formats, replay,
  errors, to end of file, saved macros, Rhai, translations, the manual
  example) and the menu collaudo.

## Known limitations

- The development mini PC has **no pandoc, no TeX Live and no hunspell**: the Rust
  fallbacks are used and tested, but the pandoc/TeX paths still need a run on
  a machine that has them. DOCX/ODT fallback embeds structure but not images
  (alt text is kept); Markdown PDF does embed local PNG/JPEG.
- Legacy crypto readers (AES-256/128-CBC, 3DES-CBC, DES-CBC) are implemented
  and covered by the upstream vectors.
- Markdown books above 600 lines are split into rendered parts with ◀ ▶;
  Typst highlighting reparses incrementally (`Source::replace`) and styles
  only the visible window.
- The PDF viewer is a tab with text selection and link clicks (external links
  and internal destinations); `/PageLabels` is still missing. i18n covers
  menus, tooltips, dialogs and panels in all nine languages; the ru/zh/hi UI
  tables are machine-translated and await native review. Interpolated
  fragments (on/off, added/removed, …) are translated too and pinned by a
  test. The Git panel supports tabs, per-file commit,
  discard, a status filter, fetch/stash-pop and tokens; SVN is out of scope.
  The Build panel hosts a real VT terminal (alacritty_terminal).
- Side panels dock to any of the four areas and can be tabbed: drag a panel
  title (or tab) to an edge/centre drop target — transacted drag with
  snapshot cancel (Esc/right-click) — or with ▲▼◀▶ in the header; the layout
  persists in the session (see `docs/docking.md`). Floating windows are the
  remaining gap (needs the multi-window daemon conversion).
- Terminal builds keep piped stdout (`/dev/null` stdin); the terminal panel
  itself is a persistent PTY shell with interactive stdin. PDF links are
  clickable and margin crop includes auto-crop to content bounds.
- Preferences use the tabbed layout with iced widgets (Checkbox, PickList,
  Button, Radio). The local completion engine exists (typing trigger,
  CWL/API/snippet/word/index sources, usage ranking, snippet tabstop
  cycling); LSP is gated by `autocomplete/enabled|lsp`. IME in the canvas
  editor is implemented via a delegating wrapper widget (preedit passthrough
  to the winit overlay; manual IBus/Fcitx5 matrix still to run; Wayland needs
  a separate feature decision). Vim engine, tiling drag&drop, Mermaid
  renderer and per-language Function List presets are operational (point
  12 re-check, each pinned by a test; the Vim toggle used to apply only
  after a restart). Screen readers are blocked on iced 0.14 having no accessibility
  plumbing.
- GitHub Actions are disabled until 2026-12-31 (CI minutes exhausted on
  maintainer request).
- Windows: `cargo check --target x86_64-pc-windows-gnu` passes for
  `oxi-editor`/`oxi-editor-view`/`oxi-desktop` when MinGW is present; a full
  Windows build/run is not yet verified. macOS is untouched.

## Pre-release full run (2026-12-15)

Run on a faster machine than the N97 mini PC, which never completed it,
with `OXIPAD_HOME` pointed at a temporary directory throughout:

- `cargo clippy --workspace --all-targets -- -D warnings`: **clean**
  (first run 32.9 s). Two findings fixed: `needless_borrow` in
  `oxi-syntect` (`parse_line(line, set)`) and `chunks_exact_to_as_chunks`
  in an `oxi-pdf` test (`as_chunks::<4>().0.iter()`). The `bench` example
  name collided between `oxi-syntect` and `oxi-latex-lexer`; the syntect
  one is now `syntect_bench`.
- `cargo fmt --all -- --check`: **clean**.
- `python3 tools/ledger_check.py --strict`: **75 entries, 0 errors**.
- `cargo test --release --workspace`: **1111 passed, 0 failed, 6 ignored**
  (final run 648 s; cold run 1049 s, of which 15m54s of compilation; the
  `oxi-desktop` test binary alone takes ~9 min of LTO to build).
  Per crate, unit + integration tests: `oxi-desktop` 439 passed / 1
  ignored, `oxi-editor` 134 / 2, `oxi-build` 62, `oxi-config` 50,
  `oxi-plugin` 58, `oxi-latex` 52, `oxi-bibtex` 26, `oxi-syntax` 30,
  `oxi-regex` 31, `oxi-cwl` 22, `oxi-text` 22, `oxi-ui-model` 19,
  `oxi-search` 18, `oxi-pdf` 17, `oxi-session` 17, `oxi-encoding` 16,
  `oxi-spreadsheet` 15, `oxi-fuzzy` 11, `oxi-lsp` 11, `oxi-latex-lexer`
  10, `oxi-editor-view` 9, `oxi-crypto` 8, `oxi-synctex` 8 / 1 ignored,
  `oxi-http` 4, `oxi-rest` 4, `oxi-db` 3 / 1 ignored,
  `oxi-latex-project` 3, `oxi-remote` 3 / 1 ignored, `oxi-odf` 2,
  `oxi-syntect` 2, `oxi-latex-commands` 1, plus 4 doctests.
  The 6 ignored tests need a live database/remote server, the native
  SyncTeX CLI comparison, or are manual/huge-file cost probes.
- **Update check:** the GitHub repository is private and has no
  published releases yet, so the anonymous `releases/latest` request
  answers 404 — including, for anonymous callers, after a first release
  is published while the repository stays private. The checker now maps
  404 to a dedicated «no release available» message (translated in all
  eight UI languages, pinned by a test) instead of «check failed»; real
  network/HTTP errors still report as failures. The full update flow
  needs the repository (or at least the release) public.
