# OxiPad — operational TODO

> Updated: **2026-12-12**. Current state: [`status.md`](status.md).
> Resume on another machine: [`handoff.md`](handoff.md).
> Truth sources: `docs/ledger.toml`, `fixtures/ui/parity.tsv`,
> archived history in [`storico/`](storico/).
> Last verification (2026-12-11): full release workspace green,
> clippy/fmt green, ledger 67 entries / 0 errors, menubar parity
> 460/464 (4 not applicable, 0 missing).

## Done (highlights)

- [x] Phase 0: Rust kernels behind the former Python app, G0 Linux closed.
- [x] Product renamed to **OxiPad** (ADR-0011); crates `pq-* → oxi-*`,
      binary `oxipad`.
- [x] `oxi-text` (UTF-8 piece table, undo, mmap large-file viewport),
      `oxi-editor` canvas, encoding with BOM/UTF-16/32 + `chardetng`.
- [x] NotePadPQ 2.3.0 menubar parity: 13 menus, 460/464 items, every
      item executed by the `every_menu_item_works` collaudo.
- [x] Full build profiles (all engines), streaming build/terminal
      output, clickable LaTeX log diagnostics.
- [x] PDF preview panel (continuous, crop, fit, zoom, SyncTeX
      follow/highlight, external viewer) and Markdown/Typst preview.
- [x] Movable/resizable panels, configurable left tabs, context
      menus (editor and tabs), pinned recent files.
- [x] 17 themes + user theme editor/import/export; 9-language
      menubar/tooltip localization (it/en/de/es/fr/pl/ru/zh/hi).
- [x] Signed Ed25519 WASM plugins (ABI 1) + 15 built-in Rust plugins;
      example plugin source in `samples/hello-plugin/`.
- [x] TOML settings with one-time QSettings import, versioned
      session with hot-exit unsaved buffers, atomic saves.
- [x] LaTeX lexer benchmarked: 11.5 ms / 3 MB (`docs/bench/lexer.md`).

## Remaining, in order

### Next audit items (2026-12-12)

- [x] X-6: rendered preview for Markdown books, one part at a time following
      the cursor (2026-12-13).
- [x] Native SyncTeX confirmed against `synctex view/edit` (TeX Live 2026:
      pdfLaTeX, XeLaTeX, LuaLaTeX; OBSSv2 578 pages): forward page equal
      99–100%, backward exact line 74–78% (rest in margins/whitespace).
      Harness: `crates/oxi-synctex/tests/compare_cli.rs` (ignored).
- [ ] Native SyncTeX: check Tectonic output (not installed on the test box).
- [ ] Typst (low priority, per the user): incremental reparse (`Source::edit`) — today ~29 ms per edit
      on a 265 KB file (was 40 s per frame).
- [ ] DOCX/ODT fallback: embed local images (alt text is kept today).
- [x] TeX Live/hunspell/chktex/latexindent/typst/pandoc paths run on a machine
      that has them (`crates/oxi-build/tests/live_tools.rs` and strict tool
      tests; found makeindex never writing the index — fixed).
- [ ] Legacy crypto readers: AES-CBC/128-CBC, 3DES-CBC, DES-CBC.
- [x] Git panel parity: Status/Log/Diff/Branch/Config, per-file commit.
- [x] PDF viewer as a tab (thumbnails, bookmarks, continuous/single page, zoom modes, search, links, magnifier, print, auto-reload). Remaining: `/PageLabels`, text selection.
- [x] Build panel parity (Profile/Override, Stop, AI log analysis, Task with PTY input) and a real VT terminal (alacritty_terminal) in the Build panel. SVN is out of scope (ADR-0016).
- [ ] Plugin depth: AI, DB connections, FTP/SFTP/SMB, Hex, Compare,
      Spreadsheet features, REST, Web Search settings.
- [ ] A-03 modal stack and A-05 command registry; full UI i18n (T-01).
- [x] Typing latency with a 3 MB LaTeX document (software rendering, Xvfb):
      OBSSv2.tex 227 → 8.7 ms median, p95 435 → 22 ms; RSS 118 MB after typing.
- [ ] Same measurement on a real GPU (wgpu backend).


### 0. Widget kit / accessibility

- [x] Built-in iced widgets integrated: Checkbox (settings toggles),
      PickList (encoding/line-ending), Button internals behind the
      existing button wrappers, Radio (sort dialog), tooltip delay
      500 ms. Prototype kit in /tmp during development; inventory at
      the session notes (no new iced features needed). Qt6/Fusion
      styling pass: theme-aware buttons (no more fixed dark buttons
      on light theme), `qt_line_edit_style` with focus ring on the
      main inputs, panel tabs outlined when active.
- [x] IME for the canvas editor (EditorWidget wrapper delegating to
      the internal Canvas, `advanced` feature on oxi-editor, commit →
      `Message::Key`, preedit passthrough to the winit overlay; ADR-0014)
      and initial focus for dialog fields (prompt incl. BibWizard next
      fields and chooser-spawned prompts, LT, AI, color, regex;
      formatter/theme get ids only). Manual IBus/Fcitx5 matrix on X11
      still to run (design §8.2); Wayland IME needs the `wayland`
      feature, separate decision.

### 1. Interactive terminal (PTY)

- [x] Persistent PTY shell (`portable-pty`): session survives between
      commands (cwd/env/programs), line stdin + Ctrl+C, restart/stop/
      clear buttons, ANSI display processing, one-shot pipe fallback
      when PTY spawn fails. Builds keep piped stdout (no stdin).

### 2. Plugin ABI 2 and AI key management

- [x] ABI 2: fs/net/process host imports gated by capabilities,
      sandbox-confined fs (desktop: startup cwd), network off by
      default (`HostLimits.allow_network`).
- [x] AI plugin dialog: endpoint/model in settings, API key in a
      dedicated `secrets.toml` (0600); env vars still take precedence.
- [x] Declarative plugin panels (widgets, not pixels): manifest
      `[[panels]]` with label/button/input/checkbox widgets rendered
      in the Plugins panel; button clicks pass `params`
      {inputs, checks} JSON to the command. Demo panel on the
      built-in Text tools plugin and in samples/hello-plugin.

### 3. Autocomplete / editor leftovers

- [x] Preferences dialog parity: every upstream tab/control is present
      (`preferences_controls_match_notepadpq` audit); submenu/shortcut
      structural audit (`submenu_structure_matches_notepadpq`): Restore
      As Reload item, Search shortcuts reassigned to upstream mapping,
      Alt+Up/Down errors, F6 Compile, task/TOC/plain-mode shortcuts.
- [x] Local completion engine (`completion.rs`): typing trigger with
      `threshold`, document/cross-tab words, static API dicts and
      snippets (generated from upstream lists), LaTeX contexts
      (environments, options/keyvals, `\ref`/`\cite` fuzzy, packages,
      classes, file paths, minted/listings languages), CWL commands
      for loaded packages (bundled corpus embedded in `oxi-cwl` +
      user/configured/project dirs), custom commands from the project
      index; Esc dismissal suppression like upstream, usage-count
      ranking, and Tab cycling through snippet tabstops.
- [x] TeXstudio-class LaTeX parity pass (lexer + features): audit and
      implemented gaps in [`latex-parity.md`](latex-parity.md)
      (reference checker, inline diagnostics, bracket/env matching,
      command calltip, citation details, ChkTeX quickfixes, lexer
      markers). Still open from that audit:
- [x] Structure drag&drop (same-file + cross-file): drag outline
      rows to move a section subtree (pure move/extract/insert in
      oxi-latex, `Section.end_line`; drop indicator, Esc cancels,
      click still goes to line). Same file = one undo step;
      cross-file inserts into the target tab first, then deletes
      from the source (two undo steps, tabs opened on demand).
- [x] Math preview phase 1: explicit command (LaTeX menu
      "Anteprima formula") on selection/formula at cursor, extraction
      + normalization in oxi-latex, typst-CLI backend with in-memory
      cache and graceful fallback when typst is absent. Hover-dwell
      is phase 2.
- [x] Visual tabular editor dialog: `TableModel` parse/generate
      round-trip in latex_tools (Rule/Raw verbatim, \multicolumn
      rejected to text ops) + grid overlay dialog applying as one
      undo step. Wizard-style creation from an empty grid remains.
- [x] Mermaid renderer behind `preview/mermaid`: `oxmaid` (puro
      Rust, Apache-2.0) look classic (etichette SVG, niente
      foreignObject invisibile a resvg) renderizzato nella preview
      Markdown con cache per sorgente.
- [x] Per-language Function List presets: JSON loader compatible
      with upstream `config/function_list/*.json` (user dir wins),
      bundled authored presets (python/rust/markdown/bash/c_cpp/
      javascript/go), `function_list/disabled_presets` honored;
      symbols feed the outline for non-LaTeX files.
- [x] Vim engine (base) behind `editor/vim_mode_enabled`: Normal/
      Insert/Visual, motion hjkl/0/^/$/w/b/e/gg/G, d/y operators
      (dd/yy/dw/de/db/d$/d0), x, i/a/A/I/o/O, v, p/P, u; Esc in
      Insert returns to Normal (widget captures it only in Vim
      mode, dialogs keep their Esc). Counts and `:` commands remain.
- [x] Editor tiling drag&drop behind `view/tiling_enabled`:
      drag a document tab onto the other panel's tabs to move it,
      or onto a window edge strip (highlighted while dragging) to
      open/move into a split on that side; Esc cancels, plain click
      still activates.

### 4. Preview leftovers

- [x] PDF links overlay (`preview/links_highlight`): annotations via
      `lopdf`, highlighted rects, URI/destination click-through.
- [x] Auto-crop to content bounds when all crop margins are zero
      (pixel bounding box + 15 pt padding, upstream semantics).

### 5. Platform and accessibility

- [x] Re-verify build/LSP paths on a machine with TeX Live
      (archryzen 2026-12-11: full menu collaudo green incl. LSP
      completion; the setup now enables the opt-in `autocomplete/lsp`
      for that item, default off as upstream).
- [ ] Linux → Windows/macOS builds (Windows `cargo check` for
      editor/desktop passes with MinGW present — see `status.md`;
      full link/run and macOS unverified. Re-attempted 2026-12-11 on
      archryzen: no rustup/MinGW/SDK on this Arch host, so the check
      cannot run here; needs a Windows machine or CI after §5-CI).
- [ ] Accessibility on the desktop (IME done, §0; screen readers
      need newer iced plumbing, absent in 0.14); real P1/P2/P8/P9
      measures.
- [ ] Re-enable GitHub Actions after 2026-12-31 (currently
      `enabled=false`, CI minutes exhausted on maintainer request).

### 6. Cleanup

- [x] Remove Python oracle crates: `oxi-*-py` deleted, workspace and
      CI are Rust-only, ledger remapped to Rust tests (66 done / 1 cut);
      2.3.0 preserved at tag `v2.3.0-oracle`.
- [x] `proptest` for CWL, LaTeX lexer and regex (14 property tests;
      found and fixed a multibyte char-boundary panic in `oxi-cwl`).

## Useful commands

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
python3 tools/ledger_acceptance.py
cargo build --release -p oxi-desktop
./install.sh                    # fast profile, seconds
PROFILE=release ./install.sh    # full LTO, ~5 min (distribution)
```
