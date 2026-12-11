# AGENTS.md

Quick guide for agents and anyone resuming the project after a break.

## What this repository is

**OxiPad** is a standalone Rust desktop editor. Kernel, desktop,
plugins and build tooling are Rust; the repository no longer contains
the Python 2.3.0 application or its oracle (the reference behaviour is
captured in fixtures and differential tests).

## Reading order

1. [`README.md`](README.md) — product overview
2. [`docs/status.md`](docs/status.md) — where we are and what is blocked
3. [`docs/todo.md`](docs/todo.md) — remaining work, in order
4. [`docs/architecture.md`](docs/architecture.md) — workspace map
5. [`docs/handoff.md`](docs/handoff.md) — resume on another machine
6. [`docs/adr/`](docs/adr/) — recorded decisions (do not relitigate silently)
7. [`docs/storico/`](docs/storico/) — archived history (Italian, pre-2026-12-11)

## Rules

1. Do not invent behaviours: contracts and Rust tests are the truth.
   Behavioural parity target: NotePadPQ 2.3.0 menus, submenus and
   functions — verify against `fixtures/ui/menubar.json` +
   `fixtures/ui/parity.tsv` and the upstream sources when needed.
2. All new code is Rust. Prefer well-made crates with
   Apache-2.0-compatible licences (see `docs/storico/analisi/crates-esterni.md`)
   over hand-rolled implementations.
3. Do not rewrite working code. One change at a time, with targeted tests.
4. Accumulate related fixes into batches; run the test suite only at
   milestones (compile times are high), but never claim "done"
   without green tests and measured numbers.
5. Do not make irreversible decisions without recording them (ADR).
6. Work directly on `master`: commit and push there; do not create
   feature branches unless asked.
7. Never commit secrets, host data or user data. Tests must use
   `OXIPAD_HOME` pointing at a temporary directory, never the real config.

## Commands

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
./install.sh                    # `fast` profile: rebuilds in seconds
PROFILE=release ./install.sh    # full LTO, ~5 min: for distribution only
```

Executables: `target/debug/oxipad`, `target/fast/oxipad`,
`target/release/oxipad`; `install.sh` copies the chosen profile to
`~/.local/bin/oxipad`.

## Structure

```text
crates/     Rust kernel and desktop (oxi-*)
assets/     icons, desktop files, i18n YAML tables (assets/i18n/)
fixtures/   test data and generated tables
docs/       current documentation (English); docs/storico/ is archive
samples/    sample documents and the example plugin (samples/hello-plugin/)
tools/      development and verification scripts
legacy/     frozen historical native code
```

## License

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
