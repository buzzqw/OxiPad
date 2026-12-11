# Handoff — resume development

> Updated: **2026-12-11**. State: [`status.md`](status.md).
> Remaining work: [`todo.md`](todo.md). Product overview:
> [`../README.md`](../README.md). Full history (Italian, archived):
> [`storico/`](storico/).

## First steps on a new machine

```bash
git clone https://github.com/buzzqw/NotePadPQv2.git
cd NotePadPQv2
cargo test --release --workspace          # full suite (long)
cargo clippy --workspace --all-targets -- -D warnings
python3 tools/ledger_check.py --strict    # 67 entries, 0 errors
./install.sh                               # fast profile → ~/.local/bin/oxipad
```

Requirements: recent stable Rust (edition 2024) and the X11/Wayland
libraries used by iced (`libxkbcommon`, `libxcb-*`, fontconfig) —
see `.github/workflows/tests.yml`. TeX Live (`latexmk`, `pdflatex`,
`texlab`, `pandoc`) is **optional**: without it, the collaudo skips
build/LSP items explicitly and three tests print `SKIP:`. Re-verify
those paths where TeX Live exists before releasing.

## Working rules

- Work directly on `master`; commit and push there.
- Accumulate related changes in batches; `cargo check` while
  accumulating, run tests at milestones (compiles are slow).
- Never commit secrets, hosts or user data. Tests must run with
  `OXIPAD_HOME` pointing at a temporary directory.
- Behavioural parity target: NotePadPQ 2.3.0. Contracts and Rust
  tests are the truth; intentional differences go to
  [`divergences.md`](divergences.md).

## Where things are

| Topic | Location |
|---|---|
| Menubar model, tooltips | `crates/oxi-desktop/src/menu.rs`, `menu_view.rs` |
| i18n (9 languages) | `assets/i18n/*.yaml`, `crates/oxi-desktop/src/i18n.rs` |
| Settings schema | `crates/oxi-config/src/schema.rs`, `crates/oxi-desktop/src/settings.rs` |
| Build profiles/diagnostics | `crates/oxi-build/src/profiles.rs`, `diagnostics.rs` |
| Preview/SyncTeX | `crates/oxi-desktop/src/main.rs` (`preview_view`), `crates/oxi-pdf` |
| Plugins | `crates/oxi-plugin`, example in `samples/hello-plugin/` |
| Benchmarks | `docs/bench/lexer.md`, `docs/storico/bench/` |

## Known limits (see status.md)

PTY interactive terminal, ABI 2, PDF links overlay and auto-crop,
CWL user directories at runtime, Windows/macOS verification.
GitHub Actions are disabled until 2026-12-31 (CI minutes).
