<div align="center">

<img src="assets/icons/oxipad_128.png" width="96" alt="OxiPad logo">

# OxiPad

**Write LaTeX at the speed of thought — in one native Rust binary.**

LaTeX · Markdown · Typst · CSV · plain text — no Python, no Qt, no runtime interpreters.
GPU-accelerated rendering with a software fallback, plus the command-line tools you already use
(TeX Live, `texlab`, `rustfmt`, `pandoc`, …).

[Manual](docs/manuali/MANUAL_EN.md) ·
[Status](docs/status.md) ·
[Architecture](docs/architecture.md) ·
[Docking](docs/docking.md)

</div>

![OxiPad editing a LaTeX document in the light theme](assets/screenshot.png)

## Install

```bash
./install.sh                  # fast profile → ~/.local/bin/oxipad
./install.sh --deps           # also install the system libraries
PROFILE=release ./install.sh  # full LTO build (~5 min, for distribution)
```

Rust **1.92+** (edition 2024) and the X11/Wayland libraries used by iced
(`libxkbcommon`, `libxcb-*`, fontconfig) are required.
`install.sh` detects Debian/Ubuntu, Fedora, Arch, openSUSE and macOS, installs the
optional components you choose (TeX Live, Pandoc, LSP servers, Git, hunspell,
printing, Poppler, Typst), and keeps the latest build also at `./oxipad`.

## What it does

| Area | Highlights |
|---|---|
| **LaTeX workflow** | Project root and included files, incremental index, outline, labels, citations, BibTeX wizard, table editing, ChkTeX/lacheck/latexindent, makeindex/glossaries/nomencl, SyncTeX in both directions, full build profiles (LaTeX engines, Python, C/C++, Rust, Go, Make, Bash, JavaScript) with user/project profiles and `% !TEX program` overrides |
| **Live preview** | PDF rendered in Rust (hayro) with an optional Poppler (`pdftoppm`) backend — continuous or single page, fit/zoom, margin crop, clickable links, SyncTeX follow. Markdown renders natively; Typst via the `typst` CLI |
| **Editor core** | Piece-table buffer, multi-cursor, word wrap, folding, minimap, bracket matching, and a memory-mapped viewport that opens multi-gigabyte documents without loading them fully |
| **Highlighting** | Incremental, visible-lines-only styling for LaTeX, Markdown, Typst and 30+ code languages, plus partial reStructuredText |
| **Workspace** | Panels dock to any side and stack into tabbed groups; drag titles to rearrange, layouts persist in the session. File browser, outline/Function List, Find in Files with global replace, build log with clickable diagnostics, VT terminal, Git (status/log/diff/branches/stash), spreadsheet grid (create, edit, chart, export), clipboard history, project manager |
| **Plugins** | Signed (Ed25519) sandboxed WASM plugins (ABI 1 + 2, fuel and memory caps, capability declarations), 15 built-in Rust plugins — text tools, encryption, Git, hex, compare, formatter, REST, LanguageTool, AI, database, FTP/SFTP/SMB, rich text — and a starter in [`samples/hello-plugin/`](samples/hello-plugin/) |
| **Languages & themes** | Menus and tooltips in 9 languages (it/en/de/es/fr/pl/ru/zh/hi), full dialog translations in five of them, 17 built-in themes plus importable user themes |
| **Sessions** | Versioned TOML settings (one-time import of 2.x), session restore including unsaved buffers, atomic saves preserving encoding, permissions and line endings |

## Measured performance

| Metric | Value |
|---|---|
| LaTeX lexer, 3 MB (`samples/OBSSv2.tex`) | **11.5 ms** (261 MB/s) — see [`docs/bench/lexer.md`](docs/bench/lexer.md) |
| Startup | **121 ms** |
| Resident memory | **63 MB** (small document) · **124 MB** (3 MB LaTeX document) |
| Idle CPU (Intel N97, Xvfb) | **0.37 % / 0.00 %** |

Typing latency is instrumented with `OXIPAD_UI_BENCH=1` (~2.4 ms p50 key→draw on an
Intel i7-1355U under Xvfb; under software rendering the rasterizer dominates, hence
the GPU-first renderer with tiny-skia fallback).

A same-machine comparison of startup, 3 MB file opening, memory and idle CPU
against Geany, Gedit, Mousepad and Zed is in
[`docs/bench/editors.md`](docs/bench/editors.md) (reproduce it with
`python3 tools/bench_editors.py`).

## Documentation

| Document | What's inside |
|---|---|
| [`docs/status.md`](docs/status.md) | Current state, measured numbers, known limits |
| [`docs/todo.md`](docs/todo.md) | Remaining work, in order |
| [`docs/architecture.md`](docs/architecture.md) | Workspace map and data flow |
| [`docs/docking.md`](docs/docking.md) | Panel docking model and the decisions behind it |
| [`docs/handoff.md`](docs/handoff.md) | Resume development on another machine |
| [`docs/plugin-format.md`](docs/plugin-format.md) | Plugin manifest, ABI and signing |
| [`docs/ledger.md`](docs/ledger.md) | Feature ledger and its validation |
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | User manual (with the [LaTeX companion](docs/manuali/MANUAL_LATEX_EN.md)) |
| [`docs/bench/`](docs/bench/) | Benchmarks (lexer, cross-editor comparison) |

## Development

Behaviour is pinned by the Rust test suite: `cargo test --profile fast --workspace`,
plus a full menu audit ("collaudo") that executes every menu entry.
The version in [`VERSION`](VERSION) grows by one patch per commit via the
pre-commit hook; releases are cut with [`./versiona.sh`](versiona.sh).
Contributors start from [`AGENTS.md`](AGENTS.md).

## Support

If OxiPad is useful to you, you can support development through
[PayPal](https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project).

[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20me-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/buzzqw)

## License

Apache-2.0 — see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
