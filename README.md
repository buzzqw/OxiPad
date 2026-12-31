<div align="center">

<img src="assets/icons/oxipad_128.png" width="96" alt="OxiPad logo">

# OxiPad

**The fast, native text editor for LaTeX, Markdown and everything else you write.**

One Rust binary. Opens in a tenth of a second. No Electron, no Qt, no Python runtime.

[![Release](https://img.shields.io/github/v/release/buzzqw/OxiPad?label=release)](https://github.com/buzzqw/OxiPad/releases/latest)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20X11%20%7C%20Wayland-lightgrey)](#install)

[**Download**](https://github.com/buzzqw/OxiPad/releases/latest) · [Manual](docs/manuali/MANUAL_EN.md) · [Plugin guide](docs/plugin-format.md) · [Support the project](#support-oxipad)

</div>

![A LaTeX paper in OxiPad: structure on the left, source in the middle, build log below and the compiled PDF on the right](docs/images/latex.png)

## Why OxiPad

- **It stays out of your way.** 0.09 s to start, 43 MB of memory, 0 % CPU when
  idle ([measured](#performance), with the scripts to repeat it).
- **It handles the big ones.** Multi-gigabyte files open through a memory map
  instead of being loaded into RAM.
- **It is a real writing environment.** LaTeX with live PDF and SyncTeX, native
  Markdown preview, Typst and LyX, without a separate IDE for each.
- **It protects your work.** Atomic saves, crash recovery, local history, and a
  question instead of a surprise when another program changes an open file.
- **It uses the tools you already have.** TeX Live, `texlab`, `pandoc`, Git,
  hunspell, Typst, `rustfmt`: OxiPad drives them rather than replacing them.

## Install

**Linux x86_64** (glibc 2.35 or newer: Ubuntu 22.04+, Debian 12+, Fedora 37+).
Download the binary from the
[latest release](https://github.com/buzzqw/OxiPad/releases/latest), make it
executable and run it. Later versions install from inside the app, and only if
their Ed25519 signature is valid.

**From source** (Rust 1.92 or newer):

```bash
git clone https://github.com/buzzqw/OxiPad.git
cd OxiPad
./install.sh --deps   # system libraries + the optional tools you choose
./install.sh          # builds and installs ~/.local/bin/oxipad + desktop entry
```

`./install.sh --help` lists the build profiles and other options.

**Windows x86_64** builds are attached to each release, but have not been fully
tested yet: consider them experimental.

## A tour

### LaTeX, from the first line to the PDF

OxiPad understands the whole project, not just the open file: root document,
includes, labels, citations and bibliography.

- **Built-in PDF preview** with SyncTeX in both directions: jump from the source
  to the page and back.
- **Live outline, completion and go-to-definition** for labels, citations and
  the commands your document defines.
- **Clickable diagnostics** from the build log, ChkTeX and `texlab`.
- **Table editor, BibTeX wizard, symbol palette and math templates** for the
  parts nobody enjoys typing.
- **Build profiles** per project, with `% !TEX root` and `% !TEX program`
  respected. A TeXstudio-style layout and shortcut profile are one setting away.

### Markdown that looks finished while you write it

![Markdown source next to its rendered preview, with a table, a checklist and a code block](docs/images/markdown.png)

The preview is rendered natively, with local images, and exports to PDF, HTML,
DOCX and ODT. Typst documents preview and compile through the `typst` CLI, and
LyX files convert to compilable LaTeX without pandoc.

### Git, code and the tools around them

![Rust code with change markers in the margin, the minimap and the Git panel](docs/images/git.png)

Stage, commit, branch, stash and push from a compact panel, with change markers
in the margin and inline blame. Around it: language servers, debugger, terminal,
test runner and build profiles for C/C++, Rust, Go, Python, JavaScript and more.

### Compare and merge

![Two versions of a file side by side with character-level differences highlighted](docs/images/compare.png)

Two- or three-way comparison with character-level highlighting. Take changes one
at a time, edit either side in place, and apply the result to your documents.

### Spreadsheets and data

![A CSV file open as a spreadsheet, with a bar chart built from its columns](docs/images/spreadsheet.png)

CSV files open as a grid with formulas, filters, search and charts, and convert
to Markdown or LaTeX tables. A database browser and a REST client are built in too.

### Yours to arrange

![The same file in four of the built-in themes: Dracula, Gruvbox Dark, Solarized Light and Monokai](docs/images/themes.png)

Choose among 17 built-in themes or make your own. Every panel docks to any side,
stacks into tabs or detaches into its own window. The interface is available in
9 languages: English, Italian, German, Spanish, French, Polish, Russian, Chinese
and Hindi.

## And also

| | |
|---|---|
| **Editing** | Multi-cursor, Vim mode, folding, minimap, bookmarks, macros (recorded or Rhai scripts), command palette |
| **Search** | Incremental, regex, in open documents or whole folders, with replace |
| **Files** | Encoding detection, line endings and permissions preserved, hex editor, FTP/SFTP/SMB browser, encryption |
| **AI assistant** | Optional; works with your document, proposes edits as diffs and asks before running Git commands that change anything. External agents through the Agent Client Protocol |
| **Plugins** | Signed WebAssembly plugins with declared permissions and resource limits. [Write one](docs/plugin-format.md) from the [example](samples/hello-plugin/) |

**Coming from another editor?** Shortcut profiles for Notepad++, VS Code,
UltraEdit and TeXstudio are included, so your fingers already know the way.

## Performance

Median of 5 runs with a 3 MB LaTeX file. All editors ran on the same laptop
(Intel i7-1355U, 30 GB RAM, CachyOS) with a fresh profile, under a virtual
display with software rendering.

| Editor | Startup (no file) | Open 3 MB `.tex` | Memory idle, no file | Memory idle, 3 MB | CPU idle |
|---|---:|---:|---:|---:|---:|
| **OxiPad** | **0.09 s** | **0.16 s** | **43 MB** | **58 MB** | **0 %** |
| Geany | 0.26 s | 0.32 s | 66 MB | 81 MB | 0.25 % |
| Gedit | 0.25 s | 0.28 s | 71 MB | 96 MB | 0.25 % |
| Mousepad | 0.19 s | 0.25 s | 53 MB | 80 MB | 0 % |
| Zed | n/a\* | 0.33 s | 304 MB | 312 MB | 1 % |

Release build of OxiPad 1.0.65. Startup is measured until the window appears;
memory is PSS after 2 seconds. \*Zed's empty window is not detected by the test
script. Typing latency on a 1 MB LaTeX file is 2.4 ms at the median and 5.8 ms at
the 99th percentile.

Repeat it yourself with `python3 tools/bench_editors.py` and
`tools/bench/bench_ui_latency.py`. Later measurements are in
[`docs/bench/`](docs/bench/).

## Documentation

| Document | What's inside |
|---|---|
| [User manual](docs/manuali/MANUAL_EN.md) | Every feature, shortcut and menu entry |
| [LaTeX manual](docs/manuali/MANUAL_LATEX_EN.md) | The LaTeX workflow in depth |
| [Plugin guide](docs/plugin-format.md) | Manifest, ABI, signing and catalog |
| [Release guide](docs/RELEASE.md) | How the published binaries are built and signed |

## Contributing

Bug reports, ideas and pull requests are welcome. Start from
[`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md), and
run these checks before you submit:

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/i18n_check.py --strict
python3 tools/ledger_check.py --strict
```

## Support OxiPad

OxiPad is a free, open-source project built and maintained in my spare time.
**Donations are what keep the project going**: they fund development time,
testing hardware, releases and the long-term maintenance of features such as
the LaTeX tooling, the spreadsheet and the AI assistant.

If OxiPad is useful to you, please consider supporting it:

- **PayPal** — [Donate to OxiPad](https://www.paypal.com/cgi-bin/webscr?cmd=_donations&business=azanzani@gmail.com&item_name=Support+OxiPad+Project)
- **Ko-fi** — [ko-fi.com/buzzqw](https://ko-fi.com/buzzqw)

Every contribution, however small, makes a real difference and helps keep
OxiPad alive and actively developed. If you cannot donate, **a GitHub star is
also very much appreciated**: stars help other users discover OxiPad and are a
genuine sign of support. Thank you! ⭐

## License

Apache-2.0; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
