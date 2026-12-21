<div align="center">

<img src="assets/icons/oxipad_128.png" width="96" alt="OxiPad logo">

# OxiPad

A native desktop text editor written in Rust. LaTeX, Markdown, Typst and code;
one binary, no Electron, Qt or Python runtime.

[Manual](docs/manuali/MANUAL_EN.md) · [Plugin guide](docs/plugin-format.md) · [Releases](https://github.com/buzzqw/OxiPad/releases)

</div>

![OxiPad editing LaTeX with the PDF preview and Find panel open](assets/screenshot.png)

OxiPad is built with Rust and iced for Linux desktop sessions (X11 and Wayland).
It uses the command-line tools already on your machine — TeX Live, `texlab`,
`pandoc`, Git, hunspell, Typst, `rustfmt` — rather than replacing them. It opens
multi-gigabyte files through a memory-mapped piece table and renders with the
GPU, with a software fallback. A Windows x86_64 build is produced by CI, but a
full Windows run is not yet verified.

## Install

Download the latest Linux x86_64 binary from
[Releases](https://github.com/buzzqw/OxiPad/releases). It updates itself from
inside the app.

Or build it from source (Rust 1.92+):

```bash
git clone https://github.com/buzzqw/OxiPad.git
cd OxiPad
./install.sh --deps   # system libraries + optional tools you choose
./install.sh          # fast build -> ~/.local/bin/oxipad + desktop entry
```

`PROFILE=auto ./install.sh` picks a thin-LTO release build on machines with at
least 4 cores and the `fast` profile below that. `PROFILE=release ./install.sh`
is the full-LTO distribution build (~5 minutes). `install.sh --help` lists the
other options.

## LaTeX

Project-aware editing without a separate IDE: root detection (`% !TEX root`,
`.latexmkrc`, `main.tex`), included files, a live outline, labels and citations
with go-to-definition, a BibTeX wizard and editor, a table editor, ChkTeX and
helper-tool integration, and index/glossary commands. Build profiles cover TeX
engines, Python, C/C++, Rust, Go, Make, Bash and JavaScript, with per-project
profiles and `% !TEX program` overrides. The built-in PDF preview supports
SyncTeX in both directions and uses hayro, with optional Poppler
(`pdftoppm`) rendering. Diagnostics are clickable.

## Markdown, Typst and rich text

Markdown preview renders natively, embeds local images, and exports to
PDF/HTML/DOCX/ODT without an external renderer. Typst preview and compilation
use the `typst` CLI when it is installed. Rich-text conversions (HTML, Markdown,
RTF, plain text) are built in as a plugin.

## Editing

- Memory-mapped piece-table buffer; multi-gigabyte files open without loading
  everything into RAM.
- Multi-cursor, word wrap, folding, minimap, bracket matching, gutter
  bookmarks, paragraph focus and Vim mode.
- Recordable macros (menu actions or Rhai scripts), user-defined languages in
  TOML, and a byte-level hex editor with atomic save.
- Encoding detection, BOM toggling, line-ending preservation, permissions and
  timestamps preserved on atomic saves, and a conflict dialog when a file
  changes underneath you.
- Sessions and unsaved buffers survive restarts and crashes; undo knows when
  you are back at the saved state.

## Panels, search and plugins

Every panel docks to any side, stacks into tabbed groups, drags between areas,
or detaches into its own OS window. There is a file browser, outline, Git
panel, hex viewer, AI assistant, FTP/SFTP browser, spreadsheet grid, REST
client, database browser, clipboard history, word frequency, LaTeX references,
character inspector, build log and terminal.

Search covers the open document, a directory or all open documents; the
incremental bar follows your typing (`F3`/`Shift+F3`), and regex uses
Python-compatible semantics with a built-in tester.

Built-in Rust plugins: Text Tools, Git, Hex Viewer, Compare & Merge,
Code Formatter, REST Client, Web Search, LanguageTool, Spreadsheet, AI
Assistant, Database, FTP/SFTP/SMB Navigator, Rich Text and Advanced Search.
Encrypt/Decrypt is a native OxiPad feature (`Tools → Encrypt/Decrypt`).
External plugins are signed WASM (ABI 1 to 3) with declared capabilities,
fuel/memory limits and a signed catalog in the Plugin Manager. Start from
[`samples/hello-plugin/`](samples/hello-plugin/) or read
[`docs/plugin-format.md`](docs/plugin-format.md).

The interface is translated into 9 languages (it, en, de, es, fr, pl, ru, zh,
hi) and ships 17 built-in themes, plus importable user themes.

## Coming from Notepad++ or NotePadPQ?

The menu layout, docking panels, Find/Replace, function list, macros and
command palette are familiar. Shortcut profiles for OxiPad, Notepad++, UltraEdit
and VS Code are built in (shortcut editor included), so you do not have to
relearn your muscle memory. The [manual](docs/manuali/MANUAL_EN.md) documents
every menu entry in Appendix A.

## Measured performance

Figures from the 1.0.65 release binary on an HP ProBook 450 G10 (Intel i7-1355U,
12 threads, 30 GB RAM, CachyOS, glibc 2.44), all editors under the same virtual
display (Xvfb, software rendering), fresh profile, median of 5 runs, 3 MB LaTeX
file `samples/OBSSv2.tex`:

| Editor | Startup (no file) | Open 3 MB `.tex` | Memory idle, no file | Memory idle, 3 MB | CPU idle |
|---|---:|---:|---:|---:|---:|
| **OxiPad** | **0.09 s** | **0.16 s** | **43 MB** | **58 MB** | **0 %** |
| Geany | 0.26 s | 0.32 s | 66 MB | 81 MB | 0.25 % |
| Gedit | 0.25 s | 0.28 s | 71 MB | 96 MB | 0.25 % |
| Mousepad | 0.19 s | 0.25 s | 53 MB | 80 MB | 0 % |
| Zed | n/a\* | 0.33 s | 304 MB | 312 MB | 1 % |

Startup is until the window is mapped. Memory is PSS (proportional set size)
after a 2 s settle. \*Zed's empty-workspace window is not detected by the title
poll. On the same machine OxiPad's typing latency on a 1 MB LaTeX file (key to
frame) is p50 2.4 ms, p99 5.8 ms; the LaTeX lexer scans 3 MB in 7.5 ms
(398 MB/s); the release binary is 95 MB. Reproduce with
`python3 tools/bench_editors.py`, `tools/bench/bench_ui_latency.py` and
`cargo run --release -p oxi-latex-lexer --example bench -- samples/OBSSv2.tex`.

After the December 2026 optimization pass, measurements on the same machine
with the `fast` profile (commit `9b50e2d`, Xvfb, software rendering; raw UI
samples in [`docs/bench/2026-12-17-fast-ui.json`](docs/bench/2026-12-17-fast-ui.json)):

- Typing latency on a 1 MB LaTeX file (200 keys, key to frame):
  base p50 3.26 ms / p99 4.75 ms; outline 3.22 / 4.62 ms;
  preview 3.55 / 5.05 ms; minimap 3.42 / 5.22 ms.
- Headless P2 benchmark (300 samples): p50 0.19 ms, p99 0.26 ms, max 10.42 ms.
- Startup 0.24 s, open 3 MB `.tex` 0.32 s, PSS 54 MB idle / 68 MB with the
  3 MB file, idle CPU 0 % (3-run medians). Geany: 0.41 s / 0.49 s / 72 MB /
  85 MB / 0.25 %; Mousepad: 0.27 s / 0.37 s / 56 MB / 86 MB / 0 %.
- LaTeX lexer: 3 MB in 12.2 ms (245 MB/s). The 7.5 ms / 398 MB/s figure
  above is from the `release` (LTO) profile, so the two are not directly
  comparable.

## Documentation

| Document | What's inside |
|---|---|
| [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) | User manual, shortcut reference and complete menu index |
| [`docs/manuali/MANUAL_LATEX_EN.md`](docs/manuali/MANUAL_LATEX_EN.md) | LaTeX companion manual |
| [`docs/plugin-format.md`](docs/plugin-format.md) | Plugin manifest, ABI 1 to 3, signing and catalog |

## Development

```bash
cargo test --profile fast --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
```

Behaviour is pinned by the Rust test suite, including a menu audit that
executes every menu entry. The version in [`VERSION`](VERSION) grows by one patch
per code commit via the pre-commit hook (documentation-only commits do not bump
it). Contributors start from [`AGENTS.md`](AGENTS.md).

## Support

If OxiPad is useful to you:
[PayPal](https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project) ·
[Ko-fi](https://ko-fi.com/buzzqw)

## License

Apache-2.0; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
