# Architecture

OxiPad is a pure-Rust workspace (`crates/oxi-*`) plus the iced
desktop application. Behaviour is pinned by the Rust test suite;
reference data lives under `fixtures/`.

## Workspace map

| Area | Crates | Role |
|---|---|---|
| Text core | `oxi-text`, `oxi-encoding`, `oxi-regex` | piece-table buffer with undo and mmap viewport, encoding detection/conversion, Python-compatible regex |
| Editor | `oxi-editor`, `oxi-editor-view`, `oxi-syntax`, `oxi-syntect` | canvas widget, incremental highlighting (visible lines only), 33 code languages + LaTeX/Markdown/Typst |
| LaTeX | `oxi-latex-lexer`, `oxi-latex`, `oxi-latex-project`, `oxi-latex-commands`, `oxi-cwl`, `oxi-bibtex`, `oxi-synctex` | stateful lexer (see `bench/lexer.md`), parser, project/index resolution, command/CWL data, SyncTeX via the `synctex` CLI |
| Build & preview | `oxi-build`, `oxi-pdf`, `oxi-odf`, `oxi-spreadsheet` | build profiles and streaming process runner, PDF rendering (hayro + krilla), ODT import, CSV/TSV/XLSX values |
| Platform | `oxi-config`, `oxi-session`, `oxi-ui-model`, `oxi-search`, `oxi-crypto`, `oxi-http`, `oxi-lsp`, `oxi-plugin` | TOML settings schema, session restore, menu model, search, crypto, HTTP, LSP client, signed WASM plugin runtime + built-in plugins |
| Desktop | `oxi-desktop` | iced 0.14 application: menubar (Qt-Fusion style), panels, preview, settings UI, i18n (YAML in `assets/i18n/`), themes |

Inside `oxi-desktop`, `main.rs` keeps the central types (`State`, `Msg`)
and the dispatch; the rest is split by function under `src/app/`
(views, dialogs, preview, LSP, terminal, build, `run_action`, the
`impl State` blocks and the six `update_*` message groups).

The interface is translated at draw time: the crate-level `text()` and
`text_input()` wrappers pass every string through `i18n::tr`, which
looks up the Italian text (or a `{}` template) in `assets/i18n/*.yaml`.

The fixtures under `fixtures/` hold the reference data used by the
tests; the crates themselves are pure Rust.

## Data flow (editor path)

1. Files open through `oxi-encoding` (BOM, `chardetng`, `needs_review`)
   into an `oxi-text` piece table; huge files stay memory-mapped.
2. `oxi-editor` renders only visible lines; styles come from
   `oxi-syntax` (code), `oxi-latex-lexer` (LaTeX, with per-line
   checkpoints) or the Markdown highlighter, mapped through the
   active theme palette.
3. Menus are built by `oxi-desktop::menu` from `oxi-ui-model`,
   localized via `assets/i18n/*.yaml`, and executed through a single
   `Action` dispatcher — the parity test (`fixtures/ui/parity.tsv`)
   and the `every_menu_item_works` collaudo pin every leaf to a
   real effect.
4. Builds run through `oxi-build` profiles with streamed output
   (`Task::stream`); LaTeX logs are parsed into clickable
   diagnostics (`oxi-build::diagnostics`).
5. Preview renders PDF pages asynchronously (`oxi-pdf`, hayro);
   SyncTeX calls the external `synctex` CLI in both directions.

## Settings and session

- Settings: `$OXIPAD_HOME/config/settings.toml` (schema in
  `crates/oxi-config/src/schema.rs`); one-time QSettings import into
  `[legacy]`. Without `OXIPAD_HOME`: `~/.config/oxipad/`.
- Session: `$OXIPAD_HOME/data/session.json` (versioned, atomic
  backup, hot-exit unsaved buffers restored as dirty).
- Plugins: `$OXIPAD_HOME/data/plugins/<id>/` (see
  [`plugin-format.md`](plugin-format.md)).

## Principles

- Full Rust: no Python or Qt at runtime.
- Own text buffer, encoding layer and plugin ABI.
- Native menu bar modelled in Rust, translated at draw time.
- Every user-visible behaviour is pinned by a test.
