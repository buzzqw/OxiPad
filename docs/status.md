# Project status

> Updated: **2026-12-14**, OxiPad 1.0.x. Operational plan:
> [`todo.md`](todo.md). Resume guide: [`handoff.md`](handoff.md).

## Objective

Functions must be complete and idempotent, the interface coherent, and
CPU/RAM/latency low. Every closed item needs behavioural and (where visual)
screenshot proof; hot paths need before/after numbers. LaTeX comes first when
in doubt.

## Current state

- **Desktop:** `cargo test --profile fast -p oxi-desktop` green (286 tests);
  `every_menu_item_works` executes 625 entries (20 skipped for missing
  external programs).
- **Workspace:** `cargo test --profile fast --workspace` green; clippy
  `-D warnings` and `fmt --check` green.
- **Exports:** DOCX/ODT open in LibreOffice (headings, lists, tables, quotes,
  code); Markdown PDF contains embedded images. Checked by
  `tools/export_validate.sh`; DOCX/ODT parts are parsed by a unit test.
- **Crypto:** byte-compatible vectors (AES-256-GCM, ChaCha20-Poly1305,
  legacy envelopes).
- **LaTeX:** manual search, 339-command hover tooltips, formatter, PDF viewer,
  build tabs, commit/push/pull/stash in the Git panel.
- **Performance (Xvfb, software rendering, Intel N97):** startup **121 ms**;
  RSS **63 MB** (small document) and **124 MB** (`OBSSv2.tex`, 3 MB); idle CPU
  **0.37 %** (small) and **0.00 %** (3 MB). Method: window-up time (median of
  5), `VmRSS`, `utime+stime` deltas from `/proc`.
- **Idle tick:** adaptive (20 s under 1 MB, 60 s for large documents or when
  the status bar is hidden), so huge files do not redraw the whole window.

## In one line

OxiPad is a pure-Rust editor with a piece-table buffer, incremental syntax
highlighting, mmap viewport for large files and an iced frontend: build
profiles with streaming output, PDF/SyncTeX preview, movable panels, context
menus, signed WASM plugins plus built-in Rust plugins, 17 themes and a
nine-language interface (it/en/de/es/fr/pl/ru/zh/hi).

## Verified

- `cargo test --release --workspace`: all green.
- `cargo clippy --workspace --all-targets -- -D warnings`: green.
- `cargo fmt --all -- --check`: green.
- `python3 tools/ledger_check.py --strict`: 67 entries, 0 errors.
- Full menu collaudo (`every_menu_item_works`): green — every menu leaf is
  executed with real effects (latexmk, synctex, texlab, git, rustfmt where
  present).

Environment caveat: this machine has no TeX Live (`latexmk`, `pdflatex`,
`texlab` absent), so build/LSP items are **skipped explicitly** by the
collaudo here (`missing_tool`) and the three tests that need them skip with a
printed notice. Re-verify on a machine with TeX Live before releasing.

## Performance

- LaTeX lexer: **11.5 ms / 3 MB** (261 MB/s) on `samples/OBSSv2.tex`, 18.7 ms
  on denser `samples/SADE.tex` — methodology in [`bench/lexer.md`](bench/lexer.md).
- Typing latency (Xvfb, software rendering, Intel N97): key→draw p50 65.6 ms
  in release, dominated by tiny-skia rasterization on this hardware; the same
  harness measured 2.4 ms key→geometry on an Intel i7-1355U. The
  application-side work (update+view+geometry) is ~6 ms p50 here.

## Known limitations

- This machine has **no pandoc, no TeX Live and no hunspell**: the Rust
  fallbacks are used and tested, but the pandoc/TeX paths still need a run on
  a machine that has them. DOCX/ODT fallback embeds structure but not images
  (alt text is kept); Markdown PDF does embed local PNG/JPEG.
- Legacy crypto readers for AES-CBC/128-CBC, 3DES-CBC and DES-CBC are not in
  Rust yet (modern and legacy GCM/ChaCha, XOR and Caesar are).
- Large Markdown documents (>600 blocks) use the virtualized source preview
  instead of a rendered preview; this is the main remaining rendering gap.
- The PDF viewer is a tab (no `/PageLabels` or text selection yet); i18n
  covers menus/tooltips, not every dialog. The Git panel supports tabs,
  per-file commit, discard and tokens; SVN is out of scope. The Build panel
  hosts a real VT terminal (alacritty_terminal).
- Terminal builds keep piped stdout (`/dev/null` stdin); the terminal panel
  itself is a persistent PTY shell with interactive stdin. PDF links are
  clickable and margin crop includes auto-crop to content bounds.
- Preferences use the tabbed layout with iced widgets (Checkbox, PickList,
  Button, Radio). The local completion engine exists (typing trigger,
  CWL/API/snippet/word/index sources, usage ranking, snippet tabstop
  cycling); LSP is gated by `autocomplete/enabled|lsp`. IME in the canvas
  editor is implemented via a delegating wrapper widget (preedit passthrough
  to the winit overlay; manual IBus/Fcitx5 matrix still to run; Wayland needs
  a separate feature decision). Still runtime-less behind their settings: Vim
  engine, tiling drag&drop, Mermaid renderer and per-language Function List
  presets. Screen readers are blocked on iced 0.14 having no accessibility
  plumbing. The interface language localizes menus and tooltips (the rest of
  the UI remains Italian).
- GitHub Actions are disabled until 2026-12-31 (CI minutes exhausted on
  maintainer request).
- Windows: `cargo check --target x86_64-pc-windows-gnu` passes for
  `oxi-editor`/`oxi-editor-view`/`oxi-desktop` when MinGW is present; a full
  Windows build/run is not yet verified. macOS is untouched.
