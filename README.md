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
PROFILE=auto ./install.sh     # profile sized to the machine (thin-LTO parallel release on ≥4 cores, fast below)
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
| **Editor core** | Piece-table buffer over a memory-mapped file, multi-cursor, word wrap, folding, minimap, bracket matching (multi-gigabyte files open by mapping — viewing and navigating stay lazy, edits go into a piece table over the mapping without copying the file, and the status bar says which features are off; see [`docs/bench/stress.md`](docs/bench/stress.md)). Vim mode, recordable macros (actions + Rhai), user-defined languages (TOML) and a byte-level hex editor with atomic save |
| **Highlighting** | Incremental, visible-lines-only styling for LaTeX, Markdown, Typst and 30+ code languages, plus partial reStructuredText |
| **Workspace** | Panels dock to any side and stack into tabbed groups; drag titles to rearrange, layouts persist in the session. File browser, outline/Function List, Find in Files with global replace, build log with clickable diagnostics, VT terminal, Git (status/log/diff/branches/stash), spreadsheet grid (create, edit, chart, export), clipboard history, project manager |
| **Plugins** | Signed (Ed25519) sandboxed WASM plugins (ABI 1 + 2, fuel and memory caps, capability declarations) installable from a signed catalog in the Plugin Manager, 15 built-in Rust plugins — text tools, encryption, Git, hex, compare, formatter, REST, LanguageTool, AI, database, FTP/SFTP/SMB, rich text — and a starter in [`samples/hello-plugin/`](samples/hello-plugin/) |
| **Languages & themes** | Menus and tooltips in 9 languages (it/en/de/es/fr/pl/ru/zh/hi), full dialog translations in all of them (ru/zh/hi machine-translated), 17 built-in themes plus importable user themes |
| **Sessions** | Versioned TOML settings (one-time import of 2.x), session restore including unsaved buffers, crash recovery (unsaved buffers every 30 s, offered at the next start), atomic saves preserving encoding, permissions and line endings |
| **Accessibility** | Full keyboard access (F10, Alt+letter menus, letter jumps, command palette), interface text at WCAG AA in every theme plus an opt-in minimum-contrast mode for the editor, interface zoom 80–200 %. Screen readers wait on iced's AccessKit support — see [`docs/accessibility.md`](docs/accessibility.md) |

## Measured performance

| Metric | Value |
|---|---|
| LaTeX lexer, 3 MB (`samples/OBSSv2.tex`) | **11.5 ms** (261 MB/s) — see [`docs/bench/lexer.md`](docs/bench/lexer.md) |
| Startup to mapped window, no file / 3 MB document (Intel N97 mini PC, Xvfb, 2026-12-15) | **0.12 s / 0.26 s** |
| Idle memory (PSS, no file / 3 MB document, same run) | **49 MB / 73 MB** |
| Idle memory on the real display (N97, GPU) | **69 MB** |
| Typing latency key→draw, 1 MB LaTeX (N97, real display) | **p50 6.0 ms, p95 11.7 ms** |

"Mapped window" is when the window appears, before its first frame is
fully painted. Earlier live comparison on an Intel i7-1355U, before the
memory work of December 2026 (medians of 3; PSS = proportional memory):

| Editor | Startup | Open 3 MB `.tex` | PSS idle, no file / 3 MB |
|---|---:|---:|---:|
| **OxiPad** | **0.03 s** | 0.33 s | 83 MB / 106 MB |
| Geany | 0.50 s | 0.51 s | 57 MB / 57 MB |
| Gedit | 0.39 s | 0.40 s | 44 MB / 69 MB |
| Mousepad | 0.32 s | 0.41 s | 31 MB / 58 MB |
| Zed | —\* | 0.34 s | 218 MB / 229 MB |

\*Zed's empty-workspace startup is not detected by the title poll. Full
methodology, the Xvfb series and the caveats (e.g. live PSS splits shared
GTK library pages across the running desktop) are in
[`docs/bench/editors.md`](docs/bench/editors.md); reproduce with
`python3 tools/bench_editors.py --real-display`.

Typing latency is instrumented with `OXIPAD_UI_BENCH=1` and measured with
`tools/bench/bench_ui_latency.py` (N97 under Xvfb: p50 3.2 ms, p99 5.0 ms).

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
