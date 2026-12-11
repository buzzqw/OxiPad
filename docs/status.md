# Project status

> Updated: **2026-12-11**. This page replaces the former
> `docs/stato.md` session log (archived in
> [`storico/stato-2026-12-11.md`](storico/stato-2026-12-11.md)).
> Operational plan: [`todo.md`](todo.md). Resume guide:
> [`handoff.md`](handoff.md).

## In one line

The Rust workspace is complete and green: all Phase-0 kernels are
ported and differentially tested, the Linux G0 gate is closed, and
the iced desktop (**OxiPad**) implements the full NotePadPQ 2.3.0
menubar (**455/464** tracked items: 8 not applicable, 1 documented
missing — `reStructuredText` beyond the 32 exported Pygments
aliases) including build profiles, streaming build/terminal output,
a complete PDF/SyncTeX preview panel, movable/resizable panels,
context menus, signed WASM plugins plus 15 built-in Rust plugins,
17 themes plus user themes, and a 9-language menubar/tooltip
localization (it/en/de/es/fr/pl/ru/zh/hi).

## Verified (2026-12-11 milestone)

- `cargo test --release --workspace`: **all green** (25 test
  binaries; two `oxi-cwl`/`oxi-encoding` failures seen mid-run were
  stale-cache artefacts from a deleted worktree path, fixed by
  forced rebuild — not code defects).
- `cargo clippy --workspace --all-targets -- -D warnings`: green.
- `cargo fmt --all -- --check`: green.
- `python3 tools/ledger_check.py --strict`: 67 entries, 0 errors.
- Menu parity test: 455/464 (`reStructuredText` documented missing).
- Full menu collaudo (`every_menu_item_works`): green — every menu
  leaf is executed with real effects (latexmk, synctex, texlab, git,
  rustfmt where present).

Environment caveat: this machine has no TeX Live (`latexmk`,
`pdflatex`, `texlab` absent), so build/LSP items are **skipped
explicitly** by the collaudo here (`missing_tool`) and the three
tests that need them skip with a printed notice. Re-verify on a
machine with TeX Live before releasing.

## Performance (measured 2026-12-11)

- LaTeX lexer: **11.5 ms / 3 MB** (261 MB/s) on `samples/OBSSv2.tex`,
  18.7 ms on denser `samples/SADE.tex` content — methodology and
  comparison in [`bench/lexer.md`](bench/lexer.md). The Python
  reference runs at ~5 MB/s on the same class of input.
- Typing latency (Xvfb, software rendering, Intel N97): key→draw
  p50 65.6 ms in release, dominated by tiny-skia rasterization on
  this hardware; the same harness measured 2.4 ms key→geometry on an
  Intel i7-1355U (see `storico/bench/typing-latency.md`). The
  application-side work (update+view+geometry) is ~6 ms p50 here.

## Known limitations

- PDF link highlighting toggle is persisted but the link overlay is
  not drawn yet; margin crop covers the manual case (auto-crop from
  text blocks is not ported).
- Terminal/build processes are stream-based pipes (stdin is
  `/dev/null` for builds; the terminal panel runs one-shot commands
  in the document folder). A persistent PTY shell with interactive
  stdin is planned.
- Preferences-to-upstream parity is audited
  (`preferences_controls_match_notepadpq`,
  `submenu_structure_matches_notepadpq`), with documented exclusions:
  no local completion engine yet (LSP completion gated by
  `autocomplete/enabled|lsp`; CWL directories are loaded/validated),
  no Vim engine, tiling drag&drop, Mermaid renderer, or per-language
  Function List presets behind their settings. The interface language
  localizes menus and tooltips (the rest of the UI remains Italian).
- GitHub Actions are disabled until 2026-12-31 (CI minutes exhausted
  on maintainer request).
- Windows/macOS builds are not yet verified.

## Recent history pointers

- Decision records: [`adr/`](adr/) (0013 menu model, 0012 plugin ABI).
- Divergences from 2.3.0: [`divergences.md`](divergences.md).
- Archived session logs and analyses: [`storico/`](storico/).
