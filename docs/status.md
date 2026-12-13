# Project status

> Updated: **2026-12-12**. This page replaces the former
> `docs/stato.md` session log (archived in
> [`storico/stato-2026-12-11.md`](storico/stato-2026-12-11.md)).
> Operational plan: [`todo.md`](todo.md). Resume guide:
> [`handoff.md`](handoff.md).

## Objective

OxiPad must not merely match NotePadPQ: functions must be at least equivalent
and idempotent, graphics at least equivalent, and CPU/RAM/latency better.
Every closed item needs behavioural and (where visual) screenshot proof; hot
paths need before/after numbers. LaTeX comes first when in doubt.
See [`adr/0015-obiettivo-superare-notepadpq.md`](adr/0015-obiettivo-superare-notepadpq.md).

## In one line

The Rust workspace is complete and green: all Phase-0 kernels are
ported and differentially tested, the Linux G0 gate is closed, and
the iced desktop (**OxiPad**) implements the full NotePadPQ 2.3.0
menubar (**460/464** tracked items: 4 not applicable, 0 missing;
`reStructuredText` closed with the documented DIV-020 alias set)
including build profiles, streaming build/terminal output,
a complete PDF/SyncTeX preview panel, movable/resizable panels,
context menus, signed WASM plugins plus 15 built-in Rust plugins,
17 themes plus user themes, and a 9-language menubar/tooltip
localization (it/en/de/es/fr/pl/ru/zh/hi).

## Verified (2026-12-11 milestone)

- `cargo test --release --workspace`: **all green** (Rust-only
  workspace since the PyO3 oracle removal; desktop suite alone is
  133 tests). The two `oxi-cwl`/`oxi-encoding` failures seen in an
  earlier milestone were stale-cache artefacts from a deleted
  worktree path, fixed by forced rebuild — not code defects.
- `cargo clippy --workspace --all-targets -- -D warnings`: green.
- `cargo fmt --all -- --check`: green.
- `python3 tools/ledger_check.py --strict`: 67 entries, 0 errors.
- Menu parity test: 460/464 (4 not applicable: Qt export placeholder,
  empty upstream `Windows` menu, Python-fallback indicator, About Qt).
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

- Terminal builds keep piped stdout (`/dev/null` stdin); the
  terminal panel itself is a persistent PTY shell with interactive
  stdin. PDF links are highlighted/clickable and margin crop
  includes upstream auto-crop to content bounds.
- Preferences-to-upstream parity is audited
  (`preferences_controls_match_notepadpq`,
  `submenu_structure_matches_notepadpq`) and the dialog now uses the
  upstream tabbed layout with built-in iced widgets (Checkbox,
  PickList, Button, Radio). The local completion engine exists
  (typing trigger, CWL/API/snippet/word/index sources, usage
  ranking, snippet tabstop cycling); LSP stays gated by
  `autocomplete/enabled|lsp`. IME in the canvas editor is implemented
  via a delegating wrapper widget (ADR-0014; preedit passthrough to
  the winit overlay, manual IBus/Fcitx5 matrix still to run, Wayland
  needs the separate `wayland` feature decision) and every dialog
  field gets initial focus on open. Still runtime-less behind their
  settings: Vim engine, tiling drag&drop, Mermaid renderer, and
  per-language Function List presets. Screen readers are blocked on
  iced 0.14 having no accessibility plumbing. The interface language
  localizes menus and tooltips (the rest of the UI remains Italian).
- GitHub Actions are disabled until 2026-12-31 (CI minutes exhausted
  on maintainer request).
- Windows: `cargo check --target x86_64-pc-windows-gnu` passes for
  `oxi-editor`/`oxi-editor-view`/`oxi-desktop` when MinGW is present
  (audit, 2026-12-11); a full Windows build/run is not yet verified.
  macOS is untouched.

## Recent history pointers

- Decision records: [`adr/`](adr/) (0013 menu model, 0012 plugin ABI).
- Divergences from 2.3.0: [`divergences.md`](divergences.md).
- TeXstudio-class LaTeX audit: [`latex-parity.md`](latex-parity.md).
- Archived session logs and analyses: [`storico/`](storico/).
