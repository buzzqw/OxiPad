# Handoff — resume development

> Updated: **2026-12-14**. State: [`status.md`](status.md).
> Remaining work: [`todo.md`](todo.md). Product overview:
> [`../README.md`](../README.md).

## First steps on a new machine

```bash
git clone https://github.com/buzzqw/OxiPad.git
cd OxiPad
./tools/install-git-hooks.sh                # version bump on every commit
cargo test --release --workspace            # full suite (long)
cargo clippy --workspace --all-targets -- -D warnings
python3 tools/ledger_check.py --strict      # 67 entries, 0 errors
./install.sh                                 # fast profile → ~/.local/bin/oxipad
```

Requirements: Rust **1.92+** (edition 2024) and the X11/Wayland libraries
used by iced (`libxkbcommon`, `libxcb-*`, fontconfig) — `./install.sh --deps`
installs them on Debian/Ubuntu, Fedora, Arch and openSUSE. TeX Live
(`latexmk`, `pdflatex`, `texlab`, `pandoc`) is **optional**: without it, the
collaudo skips build/LSP items explicitly and three tests print `SKIP:`.

## Working rules

- Work directly on `master`; commit and push there.
- Accumulate related changes in batches; `cargo check` while accumulating,
  run tests at milestones (compiles are slow).
- Never commit secrets, hosts or user data. Tests must run with `OXIPAD_HOME`
  pointing at a temporary directory.
- Contracts and Rust tests are the truth. The app version lives in
  `VERSION` and the patch (`1.0.xxx`) is bumped automatically by the
  pre-commit hook; `OXIPAD_SKIP_VERSION_BUMP=1` skips it for one commit.
- `install.sh` leaves the last local build in `./oxipad` (ignored by git).

## Where things are

| Topic | Location |
|---|---|
| Menubar model, tooltips | `crates/oxi-desktop/src/menu.rs`, `menu_view.rs` |
| i18n (9 languages) | `assets/i18n/*.yaml`, `crates/oxi-desktop/src/i18n.rs` |
| Settings schema | `crates/oxi-config/src/schema.rs`, `crates/oxi-desktop/src/settings.rs` |
| Build profiles/diagnostics | `crates/oxi-build/src/profiles.rs`, `diagnostics.rs` |
| Preview/SyncTeX | `crates/oxi-desktop/src/main.rs` (`preview_view`), `crates/oxi-pdf` |
| Plugins | `crates/oxi-plugin`, example in `samples/hello-plugin/` |
| Benchmarks | `docs/bench/lexer.md` |

## Known limits (see status.md)

PDF `/PageLabels` and text selection, images in the DOCX/ODT fallback,
Tectonic SyncTeX, Windows/macOS verification, accessibility. GitHub Actions
are disabled until 2026-12-31 (CI minutes).
