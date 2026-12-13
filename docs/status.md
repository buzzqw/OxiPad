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

## Update 2026-12-12 (audit + performance)

- **Desktop:** `cargo test --profile fast -p oxi-desktop` → **286 passed**;
  `every_menu_item_works` executes **625** entries (20 skipped for missing
  external programs); `NOT_YET` is down to Rich Text (out of scope) and
  About Qt (not applicable).
- **Workspace:** `cargo test --profile fast --workspace` green; clippy
  `-D warnings` and `fmt --check` green on the touched crates.
- **Exports:** DOCX/ODT are opened by LibreOffice (headings, bullet and
  numbered lists, multi-column tables, quotes, code); Markdown PDF is read by
  `pdftotext` and contains embedded images (`pdfimages`). Checked by
  `tools/export_validate.sh`; DOCX/ODT XML parts are parsed by a unit test.
- **Crypto:** byte-compatible vectors generated with the real Python
  `cryptography` (AES-256-GCM, ChaCha20-Poly1305, legacy envelopes).
- **LaTeX:** F1 manual search, 339-command hover tooltips, formatter, PDF
  viewer, build tabs, commit/push/pull/stash in the Git panel.
- **Measured against NotePadPQ 2.3.2, same Xvfb/X11 software rendering, same
  files:** startup **121 ms vs 640 ms**; RSS **63 MB vs 186 MB** (small doc)
  and **124 MB vs 252 MB** (`OBSSv2.tex`, 3 MB); idle CPU **0.37 % vs 0.40 %**
  (small) and **0.00 % vs 0.20 %** (3 MB). Method: window-up time (median of
  5), `VmRSS`, `utime+stime` deltas from `/proc`.
- **Idle tick:** adaptive (20 s under 1 MB, 60 s for large documents or when
  the status bar is hidden). This avoids a full-window redraw on huge files;
  RAM/CPU/clock on large documents refresh once a minute.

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

## Verified (2026-12-11 milestone, historical)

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

- This machine has **no pandoc, no TeX Live and no hunspell**: the Rust
  fallbacks are used and tested, but the pandoc/TeX paths still need a run on
  a machine that has them. DOCX/ODT fallback embeds structure but not images
  (alt text is kept); Markdown PDF does embed local PNG/JPEG.
- Legacy crypto readers for AES-CBC/128-CBC, 3DES-CBC and DES-CBC are not in
  Rust yet (modern and legacy GCM/ChaCha, XOR and Caesar are).
- Large Markdown documents (>600 blocks) use the virtualized source preview
  instead of a rendered preview; this is the main remaining rendering gap.
- The PDF viewer is a tab with the upstream toolbar (no `/PageLabels` or
  text selection yet); i18n covers menus/tooltips,
  not every dialog. The Git panel matches NotePadPQ (tabs, per-file commit,
  discard, tokens); SVN is out of scope (ADR-0016). The Build panel
  matches upstream and hosts a real VT terminal (alacritty_terminal).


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
