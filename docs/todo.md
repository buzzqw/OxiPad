# OxiPad — operational TODO

> Updated: **2026-12-14**, OxiPad 1.0.x. Current state:
> [`status.md`](status.md). Resume on another machine:
> [`handoff.md`](handoff.md). Feature ledger: `docs/ledger.toml`.

## Open items, in order

### 1. LaTeX

- [ ] SyncTeX: check Tectonic output (Tectonic not installed on the test box).
- [ ] Full build/LSP run on a machine with TeX Live and `texlab`; re-run the
      three tests that skip without them.

### 2. Documents and preview

- [ ] DOCX/ODT fallback: embed local images (alt text is kept today).
- [ ] Typst incremental reparse (`Source::edit`): today ~29 ms per edit on a
      265 KB file.
- [ ] PDF viewer: `/PageLabels` and text selection.
- [ ] Markdown books: rendered preview for documents above 600 blocks.

### 3. Editor and plugins

- [ ] Legacy crypto readers: AES-CBC/128-CBC, 3DES-CBC and DES-CBC.
- [ ] Plugin depth: AI, DB connections, FTP/SFTP/SMB, hex, compare,
      spreadsheet features, REST, web-search settings.
- [ ] Full UI i18n: every dialog, not only menus and tooltips.
- [ ] Vim engine: counts and `:` commands.
- [ ] Tabular editor: creation wizard from an empty grid.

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
