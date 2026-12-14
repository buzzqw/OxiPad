# OxiPad

A fast, self-contained desktop editor for LaTeX, Markdown, Typst, CSV/TSV and
plain text — written entirely in Rust. No Python, no Qt, no runtime
interpreters: one native binary plus the external command-line tools you
already use (TeX Live, `texlab`, `rustfmt`, `pandoc`, …).

## Highlights

- **Editor core in Rust** — UTF-8 piece-table buffer with undo/redo,
  multi-cursor, word wrap, folding, minimap, bracket matching and a
  memory-mapped viewport that opens multi-gigabyte documents without loading
  them fully.
- **Syntax highlighting** — LaTeX (stateful, incremental: only visible lines
  are restyled), Markdown, Typst and 32 code languages, plus partial
  reStructuredText.
- **LaTeX workflow** — project root/included-files resolution, incremental
  index, outline, labels, citations, BibTeX wizard, table editing,
  ChkTeX/lacheck/latexindent, makeindex/glossaries/nomencl, SyncTeX in both
  directions with click-to-source, and complete build profiles (Python, C/C++,
  LaTeX engines, Make, Bash, JavaScript, Rust, Go) with user/project profiles,
  overrides and `% !TEX program` support.
- **Live preview** — PDF rendered in Rust (hayro) with continuous scroll or
  single page, fit width/page, custom zoom, margin crop, external viewer and
  SyncTeX follow/highlight; Markdown rendered natively, Typst via the `typst`
  CLI.
- **Panels everywhere** — file browser with project highlighting, outline,
  Find in Files with filters and global replace, build log with clickable
  diagnostics, streaming terminal output, clipboard history, CSV/TSV
  spreadsheet view and project manager. Panels are resizable, dockable
  left/right and reorderable; the preview can sit right, left or bottom.
- **Plugins** — signed (Ed25519) WASM plugins in a sandboxed ABI 1 + 2
  runtime (fuel and memory caps, capability declarations) plus 15 built-in
  Rust plugins (text tools, encrypt, Git, hex, compare, formatter, REST,
  LanguageTool, AI, database, FTP, rich text). Start from
  `samples/hello-plugin/`.
- **Localized interface** — menus and tooltips in Italian, English, German,
  Spanish, French, Polish, Russian, Simplified Chinese and Hindi (YAML tables
  in `assets/i18n/`, switchable in Preferences → Language). 17 built-in themes
  plus importable/editable user themes.
- **Session and settings** — versioned TOML settings with a one-time import
  of earlier 2.x settings, session restore including unsaved buffers (hot
  exit), atomic saves that preserve encoding, permissions and line endings.

## Build & run

Requirements: Rust **1.92+** (edition 2024) and the X11/Wayland libraries used
by iced (`libxkbcommon`, `libxcb-*`, fontconfig).

```bash
./install.sh                 # fast profile → ~/.local/bin/oxipad
./install.sh --deps          # also install system libraries
PROFILE=release ./install.sh # full LTO, ~5 min (distribution)
```

`install.sh` also leaves the last local build in `./oxipad`. It detects
Debian/Ubuntu, Fedora, Arch, openSUSE and macOS and can install optional
components (TeX Live, Pandoc, LSP servers, Git, hunspell, printing, Typst).

## Performance (measured)

- LaTeX lexer: **11.5 ms for 3 MB** on `samples/OBSSv2.tex` (261 MB/s, best
  of 5, 256 KiB chunks) — see `docs/bench/lexer.md`.
- Incremental highlighting restyles only visible lines. Typing latency
  instrumentation (`OXIPAD_UI_BENCH=1`) measured 2.4 ms p50 key→draw on an
  Intel i7-1355U under Xvfb; on an Intel N97 under software rendering,
  rasterization dominates.
- Startup **121 ms**, RSS **63 MB** (small document) / **124 MB** (3 MB
  LaTeX document), idle CPU **0.37 %** / **0.00 %** on the same test machine.

## Documentation

| Document | Content |
|---|---|
| [`docs/status.md`](docs/status.md) | current state, measured numbers, limits |
| [`docs/todo.md`](docs/todo.md) | remaining work, in order |
| [`docs/architecture.md`](docs/architecture.md) | workspace map and data flow |
| [`docs/handoff.md`](docs/handoff.md) | resume development on another machine |
| [`docs/plugin-format.md`](docs/plugin-format.md) | plugin manifest, ABI, signing |
| [`docs/ledger.md`](docs/ledger.md) | feature ledger and its validation |
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | user manual (LaTeX companion: `MANUAL_LATEX_EN.md`) |
| [`docs/bench/`](docs/bench/) | benchmarks (lexer) |

Developer rules and commands live in [`AGENTS.md`](AGENTS.md); contributions
are described in [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md).

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
