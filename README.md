<div align="center">

<img src="assets/icons/oxipad_128.png" width="96" alt="OxiPad logo">

# OxiPad

**Your fast, native editor. Fully prepared for LaTeX and Markdown.**

OxiPad is a standalone Rust desktop editor for code, writing and documents;
LaTeX, Markdown, Typst, CSV and plain text alike. No Python, no Qt, no
Electron: one native binary, GPU-accelerated rendering with a software
fallback, and instant startup even on modest hardware. It runs natively on both X11 and Wayland sessions. It talks to the
command-line tools you already use; TeX Live, `texlab`, `rustfmt`, `pandoc`,
Git, hunspell, Typst, instead of replacing them.

[The Manual](docs/manuali/MANUAL_EN.md) · [Plugin guide](docs/plugin-format.md)

</div>

![OxiPad editing LaTeX with the PDF preview and Find panel open](assets/screenshot.png)

## Try it in 30 seconds

Grab the latest build from [the Releases page](https://github.com/buzzqw/OxiPad/releases);
one self-contained binary for Linux x86_64, update-checked from inside the app,
or build it yourself (Rust 1.92+ required):

```bash
git clone https://github.com/buzzqw/OxiPad.git
cd OxiPad
./install.sh --deps   # system libraries + your choice of optional tools
./install.sh          # fast build → ~/.local/bin/oxipad
```

Prefer a sized-to-your-machine build? `PROFILE=auto ./install.sh` picks thin-LTO
parallel release on ≥4 cores and the fast profile below that;
`PROFILE=release ./install.sh` is the full-LTO distribution build (~5 min).
The same binary runs natively on **X11 and Wayland** sessions (no XWayland in
between); `./install.sh --deps` installs the libraries for both.

## Why people switch

- **It feels instant.** The window is mapped in 0.09 s, a 3 MB LaTeX file
  opens in 0.16 s and typing latency stays in single-digit milliseconds,
  with less memory than Geany, Gedit or Mousepad (numbers below).
- **Your workspace, your layout.** Every panel docks to any side, stacks into
  tabbed groups, drags between areas, and detaches into its own real OS window
  for a second monitor. Layouts, sessions and even unsaved buffers survive
  restarts and crashes.
- **LaTeX without the friction.** Project root detection, included files,
  outline, labels and citations with goto-definition, a BibTeX wizard,
  table/editor dialogs, ChkTeX, SyncTeX both ways, and build profiles for
  LaTeX engines, Python, C/C++, Rust, Go, Make and more, with live diagnostics
  you can click through.
- **Markdown that behaves.** Native rendering, images in the preview, export to
  PDF/HTML/DOCX/ODT with local images embedded; no external renderer needed.
- **Honest about your files.** Encoding detection, BOM toggling, atomic saves
  that preserve permissions and line endings, and conflict dialogs when a file
  changes under you. Nothing is silently overwritten, nothing is lost.
- **Extensible without the risk.** Signed, sandboxed WASM plugins (ABI 1 to 3,
  capability-gated, fuel-capped) plus 15 built-in Rust plugins, REST client,
  database browser (SQLite/PostgreSQL/MySQL), FTP/SFTP, Git, formatter, AI
  assistant over six providers, and more.

## Coming from Notepad++ or NotePadPQ?

Notepad++ set the bar for fast, no-nonsense text editing on Windows; if that's
your home editor and you work on Linux (or you're tired of Wine for your daily
editor), OxiPad is built to feel familiar from minute one: tabbed documents,
docking panels, Find/Replace, function lists, macros, themes, and a plugin
system; then it keeps going where Notepad++ stops:

- **Native Linux, no compatibility layer.** One Rust binary, X11 and Wayland,
  instant startup, tens of megabytes at idle; not an emulator tax.
- **LaTeX and Markdown as first-class citizens.** Live PDF preview, SyncTeX,
  outline and citations, a real table editor, without a plugin hunt.
- **Panels that move.** Dock anywhere, stack tabs, or detach a panel into its
  own window on a second monitor; the same for every panel, including search.
- **Your files, respected.** Hardcore notepad users live in other people's
  files: OxiPad detects encodings, preserves line endings and permissions,
  recovers unsaved buffers after a crash, and asks before overwriting when a
  file changed underneath you.
- **Extensible and signed.** WASM plugins are capability-gated and
  Ed25519-signed; the built-ins (REST, database, FTP/SFTP, Git, AI) don't need
  a plugin store at all.

Keep Notepad++ for Windows-only days; but give your Linux desktop an editor
that was born there. Clone, `./install.sh`, and your first document is in
about 30 seconds.

## What it does

| Area | Highlights |
|---|---|
| **LaTeX workflow** | Project root and included files, incremental index, outline, labels, citations, BibTeX wizard, table editing, ChkTeX/lacheck/latexindent, makeindex/glossaries/nomencl, SyncTeX in both directions, full build profiles (LaTeX engines, Python, C/C++, Rust, Go, Make, Bash, JavaScript) with user/project profiles and `% !TEX program` overrides |
| **Live preview** | PDF rendered in Rust (hayro) with an optional Poppler (`pdftoppm`) backend; continuous or single page, fit/zoom, margin crop, clickable links, SyncTeX follow. Markdown renders natively; Typst via the `typst` CLI |
| **Editor core** | Piece-table buffer over a memory-mapped file (multi-gigabyte files open by mapping), multi-cursor, word wrap, folding, minimap, bracket matching, bookmarks in the gutter, paragraph focus, Vim mode, recordable macros (actions + Rhai), user-defined languages (TOML) and a byte-level hex editor with atomic save |
| **Search** | One unified search: incremental bar while you type (F3/Shift+F3), a full Find/Replace dock panel (document, directory, open documents) that docks, detaches and drags like any other panel, smart multi-word search, regex with Python-compatible semantics and a built-in tester |
| **Panels & windows** | Drag panels between Left/Right/Top/Bottom areas, stack tabs, or detach them into real windows ("Detach into window" in every panel menu). File browser, outline, Git, hex, AI assistant (Anthropic/OpenAI/Gemini/DeepSeek/Ollama/llama.cpp, streaming), FTP/SFTP browser, spreadsheet grid, REST client, database browser, clipboard history, word frequency, global LaTeX references, character inspector, build log/terminal |
| **Highlighting** | Incremental, visible-lines-only styling for LaTeX, Markdown, Typst and 30+ code languages, plus partial reStructuredText |
| **Plugins** | Signed (Ed25519) sandboxed WASM plugins (ABI 1 to 3: filesystem, network, processes, `ai_chat` streaming, fuel/memory caps, capability declarations), a signed catalog in the Plugin Manager, 15 built-in Rust plugins, and a starter in [`samples/hello-plugin/`](samples/hello-plugin/). Guide: [`docs/plugin-format.md`](docs/plugin-format.md) |
| **Languages & themes** | Interface in 9 languages (it/en/de/es/fr/pl/ru/zh/hi), informative tooltips throughout, 17 built-in themes plus importable user themes |
| **Sessions & safety** | Versioned TOML settings (one-time import of 2.x), session restore including unsaved buffers, crash recovery offered at next start, external-change conflict dialogs, undo that knows when you're back to the saved state |

## Measured performance

All figures: OxiPad 1.0.65 release binary on an HP ProBook 450 G10 (Intel
i7-1355U, 12 threads, 30 GB RAM, CachyOS, glibc 2.44), every editor under
the same virtual display (Xvfb, software rendering), fresh profile,
median of 5 runs, 3 MB LaTeX file `samples/OBSSv2.tex`:

| Editor | Startup (no file) | Open 3 MB `.tex` | Memory idle, no file | Memory idle, 3 MB | CPU idle |
|---|---:|---:|---:|---:|---:|
| **OxiPad** | **0.09 s** | **0.16 s** | **43 MB** | **58 MB** | **0 %** |
| Geany | 0.26 s | 0.32 s | 66 MB | 81 MB | 0.25 % |
| Gedit | 0.25 s | 0.28 s | 71 MB | 96 MB | 0.25 % |
| Mousepad | 0.19 s | 0.25 s | 53 MB | 80 MB | 0 % |
| Zed | n/a\* | 0.33 s | 304 MB | 312 MB | 1 % |

Startup = until the window is mapped. Memory = PSS (proportional set
size: shared pages split between the processes using them), after a 2 s
settle. \*Zed's empty-workspace window is not detected by the title poll.
On the same machine OxiPad's typing latency on a 1 MB LaTeX file
(key → frame drawn) is p50 2.4 ms, p99 5.8 ms; the LaTeX lexer scans
3 MB in 7.5 ms (398 MB/s); the release binary is 95 MB. Reproduce with
`python3 tools/bench_editors.py`, `tools/bench/bench_ui_latency.py` and
`cargo run --release -p oxi-latex-lexer --example bench -- samples/OBSSv2.tex`.

## Documentation

| Document | What's inside |
|---|---|
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | User manual (with the [LaTeX companion](docs/manuali/MANUAL_LATEX_EN.md)) |
| [`docs/plugin-format.md`](docs/plugin-format.md) | Write a plugin: manifest, ABI 1 to 3, signing, catalog |

## Development

Behaviour is pinned by the Rust test suite: `cargo test --profile fast --workspace`,
plus a full menu audit ("collaudo") that executes every menu entry.
The version in [`VERSION`](VERSION) grows by one patch per code commit via the
pre-commit hook (documentation-only commits don't bump it). Contributors start
from [`AGENTS.md`](AGENTS.md).

## Support

If OxiPad is useful to you, you can support development through
[PayPal](https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project).

[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20me-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/buzzqw)

## License

Apache-2.0; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
