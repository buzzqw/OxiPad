# OxiPad

A fast, self-contained desktop editor for **LaTeX, Markdown, Typst and plain
text** — written entirely in Rust. No Python, no Qt, no runtime interpreters:
one native binary (GPU-accelerated, with a software fallback) plus the
command-line tools you already use (TeX Live, `texlab`, `rustfmt`, `pandoc`, …).

## Quick start

```bash
./install.sh                 # fast profile → ~/.local/bin/oxipad
./install.sh --deps          # also install system libraries
PROFILE=release ./install.sh # full LTO, ~5 min (distribution)
```

Requirements: Rust **1.92+** (edition 2024) and the X11/Wayland libraries used
by iced (`libxkbcommon`, `libxcb-*`, fontconfig). `install.sh` detects
Debian/Ubuntu, Fedora, Arch, openSUSE and macOS, installs optional components
(TeX Live, Pandoc, LSP servers, Git, hunspell, printing, Poppler, Typst) and
leaves the last local build in `./oxipad`.

## Why OxiPad

- **LaTeX first** — project-aware build profiles, incremental index, outline,
  labels and citations, BibTeX wizard, table editing, ChkTeX/latexindent,
  makeindex/glossaries/nomencl, and SyncTeX in both directions.
- **Built for large documents** — piece-table buffer, memory-mapped viewport
  (multi-gigabyte files open without loading them fully), incremental
  highlighting of visible lines only, multi-cursor, folding, minimap.
- **Live PDF preview** — in-Rust rendering (hayro) with an optional Poppler
  backend, continuous or single-page, fit/zoom, margin crop, clickable links
  and SyncTeX follow. Markdown renders natively; Typst via the `typst` CLI.
- **Dockable workspace** — panels dock to any side, stack as tabbed groups and
  rearrange by dragging their titles (or with the arrows in the header);
  layouts persist in the session. See [`docs/docking.md`](docs/docking.md).
- **Everything in panels** — file browser, outline/Function List, Find in
  Files with global replace, build log with clickable diagnostics, VT
  terminal, Git (status/log/diff/branches/stash), spreadsheet grid (create,
  edit, chart, export), clipboard history, project manager.
- **Plugins, sandboxed** — signed (Ed25519) WASM plugins (ABI 1 + 2, fuel and
  memory caps, capability declarations) plus 15 built-in Rust plugins:
  text tools, encrypt, Git, hex, compare, formatter, REST, LanguageTool,
  AI, database, FTP/SFTP/SMB, rich text and more. Start from
  [`samples/hello-plugin/`](samples/hello-plugin/).
- **Localized & themed** — menus and tooltips in 9 languages (it/en/de/es/fr/
  pl/ru/zh/hi), full dialog translations in five of them, 17 built-in themes
  plus importable user themes.
- **Forgiving sessions** — versioned TOML settings (one-time import of 2.x
  settings), session restore with unsaved buffers, atomic saves that preserve
  encoding, permissions and line endings.

Syntax highlighting covers LaTeX, Markdown, Typst and over 30 code languages
(plus partial reStructuredText).

## Performance (measured)

- LaTeX lexer: **11.5 ms for 3 MB** on `samples/OBSSv2.tex` (261 MB/s) —
  methodology in [`docs/bench/lexer.md`](docs/bench/lexer.md).
- Startup **121 ms**, RSS **63 MB** (small document) / **124 MB** (3 MB LaTeX
  document), idle CPU **0.37 % / 0.00 %** (Intel N97, Xvfb).
- Typing latency instrumentation (`OXIPAD_UI_BENCH=1`): ~2.4 ms p50
  key→draw on an Intel i7-1355U under Xvfb; under software rendering the
  rasterizer dominates, hence the GPU-first renderer with tiny-skia fallback.

## Development

Behaviour is pinned by the Rust test suite (`cargo test --profile fast
--workspace`, plus a full menu collaudo that executes every menu entry).
The version lives in [`VERSION`](VERSION) and grows by one patch per commit
via the pre-commit hook; release tags are cut with
[`./versiona.sh`](versiona.sh). Rules and the reading order for contributors
are in [`AGENTS.md`](AGENTS.md).

## Documentation

| Document | Content |
|---|---|
| [`docs/status.md`](docs/status.md) | current state, measured numbers, limits |
| [`docs/todo.md`](docs/todo.md) | remaining work, in order |
| [`docs/architecture.md`](docs/architecture.md) | workspace map and data flow |
| [`docs/docking.md`](docs/docking.md) | panel docking model and decisions |
| [`docs/handoff.md`](docs/handoff.md) | resume development on another machine |
| [`docs/plugin-format.md`](docs/plugin-format.md) | plugin manifest, ABI, signing |
| [`docs/ledger.md`](docs/ledger.md) | feature ledger and its validation |
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | user manual (LaTeX companion: [`MANUAL_LATEX_EN.md`](docs/manuali/MANUAL_LATEX_EN.md)) |
| [`docs/bench/`](docs/bench/) | benchmarks (lexer) |

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
