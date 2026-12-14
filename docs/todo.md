# OxiPad — operational TODO

> Updated: **2026-12-14**, OxiPad 1.0.x. Current state:
> [`status.md`](status.md). Resume on another machine:
> [`handoff.md`](handoff.md). Feature ledger: `docs/ledger.toml`.

## Open items, in order

### 1. LaTeX

- [ ] SyncTeX: check Tectonic output (Tectonic is not installed on the test box).
- [x] Full build/LSP run with TeX Live and `texlab`: menu collaudo 642/642,
      `cargo test --workspace` green (0 skipped for missing tools).

### 2. Documents and preview

- [ ] DOCX/ODT fallback: embed local images (alt text is kept today).
- [ ] PDF viewer: `/PageLabels` (text selection is done).
- [ ] Panels: top/bottom dock areas and tabbed stacking (drag-to-merge).
      Moving left/right and reordering up/down already works by dragging the
      panel title or with the arrows in its header.

### 3. Editor and plugins

- [ ] Plugin depth: AI, DB drivers beyond SQLite, FTP upload/SFTP/SMB command
      parity, hex, compare, spreadsheet features, REST, web-search settings.
- [ ] Full UI i18n: Russian, Chinese and Hindi still fall back to English
      outside menus/tooltips.
- [ ] Windows/macOS builds and a full link/run check.
- [ ] Real-GPU measurement (wgpu backend) of typing latency.

### 4. Platform and accessibility

- [ ] Real-GPU measurement (wgpu backend) of typing latency.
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
