# OxiPad — operational TODO

> Updated: **2026-12-14**, OxiPad 1.0.x. Current state:
> [`status.md`](status.md). Resume on another machine:
> [`handoff.md`](handoff.md). Feature ledger: `docs/ledger.toml`.

## Review plan (from the 2026-12-14 critical review, Windows excluded)

Decisions taken with the maintainer on 2026-12-14:

- **Macros**: record high-level actions (menu commands, Find/Replace with
  their parameters) instead of raw keys, plus scripting with **Rhai**
  (pure Rust, sandboxed). **Done** (point 3). Rhai pulls in `smartstring`,
  the first MPL-2.0 dependency: accepted as an unmodified binary
  dependency (file-level copyleft, source on crates.io), noted in NOTICE.
  Still open: one undo group for a whole macro, cancelling a running
  script (the UI waits; 10 s / 50 M operations limit).
- **ru/zh/hi**: complete the UI tables (machine-translated, flagged for
  native review) instead of falling back to English.
- **Shortcut profiles** (point 4): Notepad++, UltraEdit and VS Code are
  layers over the OxiPad shortcuts, chosen in Preferences › Language or on
  the welcome page; custom shortcuts still win. The compact LaTeX menu is
  off by default so the menu bar keeps matching the reference
  (`fixtures/ui/menubar.json`); the hidden snippet submenus stay in the
  command palette with the same paths and shortcuts.
- **Plugin catalog**: a dedicated GitHub repository (`buzzqw/oxipad-plugins`)
  with an Ed25519-signed `index.json`; the Plugin Manager installs signed
  `.wasm` plugins from it.

Order: (1) i18n gaps + stronger literal test + ru/zh/hi; (2) typing
latency on N97 with real GPU + partial redraw; (3) ✅ action macros + Rhai;
(4) ✅ shortcut profiles + slimmer LaTeX menu; (5) ✅ undo/redo fuzz property;
(6) ✅ piece-based snapshot + single block line index; (7) ✅ RAM audit + lazy
subsystems; (8) periodic backup + crash recovery; (9) ✅ user grammars +
editable hex; (10) plugin catalog; (11) ✅ runtime-less features finished or
hidden; (12) status/README consistency.

## Open items, in order

### 1. LaTeX

- [ ] SyncTeX: check Tectonic output (Tectonic is not installed on the test box).
- [x] Full build/LSP run with TeX Live and `texlab`: menu collaudo 642/642,
      `cargo test --workspace` green (0 skipped for missing tools).

### 2. Documents and preview

- [ ] DOCX/ODT fallback: embed local images (alt text is kept today).
- [ ] PDF viewer: `/PageLabels` (text selection is done).
- [x] Panels: top/bottom dock areas and tabbed stacking (drag-to-merge) —
      see `docs/docking.md`. Floating windows remain deferred (needs the
      multi-window `daemon()` conversion).

### 3. Editor and plugins

- [ ] Plugin depth: AI, DB drivers beyond SQLite, FTP upload/SFTP/SMB command
      parity, hex, compare, spreadsheet features, REST, web-search settings.
- [x] Full UI i18n: Russian, Chinese and Hindi tables complete
      (machine-translated, native review still welcome).
- [ ] Windows/macOS builds and a full link/run check.
- [x] Real-GPU measurement (wgpu backend) of typing latency (see status).

### 4. Platform and accessibility

- [x] Real-GPU measurement (wgpu backend) of typing latency (see status).
- [ ] Windows/macOS builds and a full link/run check.
- [ ] IME: manual IBus/Fcitx5 matrix on X11; Wayland feature decision.
- [ ] Accessibility: screen readers need newer iced plumbing (absent in 0.14);
      real startup/RSS/latency measurements.
- [ ] Re-enable GitHub Actions after 2026-12-31 (CI minutes exhausted on
      maintainer request).

## Useful commands

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
python3 tools/ledger_acceptance.py
cargo build --release -p oxi-desktop
./install.sh                    # fast profile, seconds
PROFILE=release ./install.sh    # full LTO, ~5 min (distribution)
```
