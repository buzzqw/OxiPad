# OxiPad

A fast, modern desktop editor for LaTeX, Markdown, Typst, CSV/TSV and
plain text — written entirely in Rust. No Python, no Qt, no Pygments
at runtime: one self-contained binary plus the external command-line
tools you already use (TeX Live, `texlab`, `rustfmt`, `pandoc`, …).

OxiPad is the Rust successor of NotePadPQ 2.3.0: same menus, same
workflows, rebuilt on a pure-Rust core (piece-table buffer, incremental
syntax highlighting, mmap viewport for huge files) and a native
iced frontend with a Qt-Fusion-style menu bar.

## Highlights

- **Editor core in Rust** — UTF-8 piece-table buffer with undo/redo,
  multi-cursor, word wrap, folding, minimap, bracket matching and
  bracket-pair colouring, large-file viewport via mmap (documents of
  several GB open without loading them fully).
- **Syntax highlighting** — LaTeX (stateful, incremental: only visible
  lines are restyled), Markdown (tables, tasks, fences, HTML), Typst
  and 33 code languages token-identical to the Pygments tables of
  NotePadPQ, plus partial reStructuredText.
- **LaTeX workflow** — project root/included-files resolution,
  incremental index (<5 ms per changed file), outline, labels,
  citations, BibTeX wizard, table editing, ChkTeX/lacheck/latexindent,
  makeindex/glossaries/nomencl, SyncTeX in both directions with
  click-to-source, and complete build profiles (Python, C/C++, LaTeX
  engines, Make, Bash, JavaScript, Rust, Go) with user/project
  profiles, overrides and `% !TEX program` support.
- **Live preview** — PDF (pure-Rust rendering via hayro) with
  continuous scroll or single page, fit width/page, custom zoom,
  margin crop, external viewer and SyncTeX follow/highlight;
  Markdown rendered natively, Typst via the `typst` CLI.
- **Panels everywhere** — file browser with project highlighting,
  outline, Find in Files with filters and global replace, build log
  with clickable diagnostics, real-time streaming terminal output,
  clipboard history, CSV/TSV spreadsheet view, project manager.
  Panels are resizable, dockable left/right, reorderable by
  visibility, and the preview can sit right, left or bottom.
- **Plugins** — signed (Ed25519) WASM plugins in a sandboxed ABI 1
  runtime (fuel + memory caps, capability declarations) plus the
  built-in Rust plugins (text tools, encrypt, Git, hex, compare,
  formatter, REST, LanguageTool, AI, database, FTP, rich text).
  Start from `samples/hello-plugin/`.
- **Localized interface** — menus and tooltips in Italian, English,
  German, Spanish, French, Polish, Russian, Simplified Chinese and
  Hindi (YAML tables in `assets/i18n/`, switchable in Preferences →
  Language). 17 built-in themes plus importable/editable user themes.
- **Session & settings** — versioned TOML settings with one-time
  QSettings import, session restore including unsaved buffers
  (hot exit), atomic saves that preserve encoding, permissions and
  line endings.

## Performance (measured)

- LaTeX lexer: **11.5 ms for 3 MB** on `samples/OBSSv2.tex`
  (261 MB/s, best of 5, 256 KiB chunks) — see
  `docs/bench/lexer.md`. The Python reference implementation needs
  ~600 ms for the same input class.
- Incremental highlighting restyles only visible lines; typing
  latency instrumentation (`OXIPAD_UI_BENCH=1`) is documented in
  `docs/storico/bench/typing-latency.md` (2.4 ms p50 key→draw on an
  Intel i7-1355U under Xvfb; re-measured 2026-12-11 on an Intel N97
  under software rendering, where rasterization dominates).

## Build & run

Requirements: a recent stable Rust toolchain (edition 2024) and the
X11/Wayland libraries used by iced (`libxkbcommon`, `libxcb-*`,
fontconfig, …; see `.github/workflows/tests.yml`).

```bash
cargo build --release -p oxi-desktop
./target/release/oxipad            # GUI
./target/release/oxipad file.tex   # open a file
```

For day-to-day development the `fast` profile rebuilds in seconds
and `./install.sh` installs it to `~/.local/bin/oxipad`
(`PROFILE=release ./install.sh` for the full LTO build).

Isolated runs (tests, screenshots) never touch your real config:

```bash
OXIPAD_HOME=/tmp/oxipad-home ./target/release/oxipad
# settings: $OXIPAD_HOME/config/settings.toml
# session:  $OXIPAD_HOME/data/session.json
# plugins:  $OXIPAD_HOME/data/plugins/
```

## Try the sample plugin

```bash
cd samples/hello-plugin
cargo build --release --target wasm32-unknown-unknown
```

Then follow the sign/install steps in `samples/hello-plugin/README.md`.

## Documentation

| Document | Contents |
|---|---|
| [`docs/status.md`](docs/status.md) | current project state and known limitations |
| [`docs/todo.md`](docs/todo.md) | remaining work, in order |
| [`docs/architecture.md`](docs/architecture.md) | workspace map and data flow |
| [`docs/handoff.md`](docs/handoff.md) | resume development on another machine |
| [`docs/plugin-format.md`](docs/plugin-format.md) | plugin manifest, ABI, signing |
| [`docs/divergences.md`](docs/divergences.md) | every intentional behaviour difference vs 2.3.0 |
| [`docs/adr/`](docs/adr/) | architecture decision records |
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | user manual (LaTeX companion: `MANUAL_LATEX_EN.md`) |
| [`docs/bench/`](docs/bench/) | benchmarks (lexer, typing latency) |
| [`docs/storico/`](docs/storico/) | archived project history (pre-2026-12-11 documents, in Italian) |

Developer rules and commands live in [`AGENTS.md`](AGENTS.md);
contributions are described in
[`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md).

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
