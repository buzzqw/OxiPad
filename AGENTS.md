# AGENTS.md

Quick guide for agents and anyone resuming the project after a break.

## What this repository is

**OxiPad** is a standalone Rust desktop editor. Kernel, desktop, plugins and
build tooling are Rust; behaviour is pinned by the Rust test suite and the
reference data under `fixtures/`.

## Reading order

1. [`README.md`](README.md) — product overview
2. [`docs/manuali/MANUAL_EN.md`](docs/manuali/MANUAL_EN.md) — product behaviour
3. [`docs/plugin-format.md`](docs/plugin-format.md) — plugin guide (when working on plugins)

## Rules

1. Do not invent behaviours: contracts and Rust tests are the truth.
   Menus and functions are pinned by `fixtures/ui/menubar.json` and
   `fixtures/ui/parity.tsv`; keep them green.
2. All new code is Rust. Prefer well-made crates with
   Apache-2.0-compatible licences over hand-rolled implementations.
3. Do not rewrite working code. One change at a time, with targeted tests.
4. Accumulate related fixes into batches; run the test suite only at
   milestones (compile times are high), but never claim "done"
   without green tests and measured numbers.
4b. **Limit compilations** (maintainer rule, 2026-12-15): building is
   expensive on this machine — batch all edits first, re-read the
   risky spots by hand, and compile only at the end of the batch
   (targeted tests only when a final run actually fails). No
   per-change compile/test loops.
4c. **Minimum CPU priority while compiling** (maintainer rule,
   2026-12-15): every build/test/clippy invocation runs under
   `nice -n 19` so compilation never starves interactive use of the
   machine (e.g. `nice -n 19 cargo test ...`, and renice any build
   already running when this rule is applied).
4d. **Docs-only commits don't bump VERSION** (maintainer rule,
   2026-12-15): the pre-commit hook skips the patch bump when every
   staged file is documentation/non-code (`*.md`, `docs/**`, the
   hook itself, `VERSION`, `.gitignore`) — see
   `tools/git-hooks/pre-commit`.
4e. **Compile only what's needed** (maintainer rule, 2026-12-15):
   target the crates/tests the change actually touches
   (`-p <crate>`, named tests) instead of building the whole
   workspace by default; full-workspace runs are for release
   milestones only.
5. Do not make irreversible decisions without recording them in the
   relevant document under `docs/`.
6. Work directly on `master`: commit and push there; do not create
   feature branches unless asked.
7. Never commit secrets, host data or user data. Tests must use
   `OXIPAD_HOME` pointing at a temporary directory, never the real config.
8. **Keep the manual in sync (maintainer rule, 2026-12-16):** every time a
   feature is added or its behaviour changes, update the user manual
   (`docs/manuali/MANUAL_EN.md`, and `MANUAL_LATEX_EN.md` when relevant)
   in the same batch so the documented behaviour matches what ships.
9. **Commit messages in English (maintainer rule, 2026-12-17):** every
   commit message must be in English and describe the work done (what
   changed and why, concise).
10. **Menu changes are verified visually (maintainer rule, 2026-12-20):**
   whenever a menu is touched (structure, labels, grouping, shortcuts),
   test the result visually — run the real app (e.g. under `Xvfb` with
   `xdotool` and `import` screenshots, `--disable-gpu --no-session
   --user-data-dir <tmp>`), open the menu and look at it. Green menu tests
   alone are not enough.
11. **Language files must always be complete (maintainer rule, 2026-12-21):**
    every `assets/i18n/ui.*.yaml` table (`en`, `de`, `es`, `fr`, `pl`,
    `ru`, `zh`, `hi`) must contain every key of `ui.en.yaml` with a
    non-empty translation: no partial tables, no English fallback for new
    strings. When adding or changing UI text, update all language tables in
    the same batch and verify with `python3 tools/i18n_check.py --strict`
    (the Rust test `i18n::tests::all_ui_tables_have_the_english_keys`
    enforces the same rule).
12. **Release notes in English and complete (maintainer rule, 2026-12-21):**
    the GitHub release description must always be written in English and
    must cover **everything done since the previous published release** to
    the new one (all commits/features/fixes in between, not just the last
    batch). Before publishing, review
    `git log v<previous>..v<new>` and the diff to build the full changelog.

## Commands

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
./tools/install-git-hooks.sh    # version patch bumps on every commit
./install.sh                    # `fast` profile: rebuilds in seconds
./install.sh --deps             # also install system libraries
PROFILE=release ./install.sh    # full LTO, ~5 min: for distribution only
PROFILE=auto ./install.sh       # sized to cores/RAM (thin-LTO parallel or fast): use for agent binary builds, not bare `cargo build --profile release`; only explicit `cargo test/clippy` commands keep their literal profiles
```

Executables: `target/debug/oxipad`, `target/fast/oxipad`,
`target/release/oxipad`; `install.sh` copies the chosen profile to
`~/.local/bin/oxipad`.

## Structure

```text
crates/     Rust kernel and desktop (oxi-*)
VERSION     application version (1.0.xxx), bumped by the commit hook
assets/     icons, desktop files, i18n YAML tables (assets/i18n/)
fixtures/   test data and generated tables
docs/       current documentation (English)
samples/    sample documents and the example plugin (samples/hello-plugin/)
tools/      development and verification scripts
```

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
