# OxiPad — operational TODO

> Updated: **2026-12-15**, OxiPad 1.0.x. Feature ledger:
> `docs/ledger.toml` (schema and rules in its header).

## Decisions still in force

- **Plugin catalog inside this repository** (`catalog/`, no separate
  `oxipad-plugins` repository). This repository becomes public at the
  first real release, which also makes the default catalog URL and the
  update check reachable anonymously.
- **Macros deferred for now** (maintainer, 2026-12-15): one undo group
  per macro and cancelling a running Rhai script stay open, untouched.
- **No behaviour invented**: contracts, fixtures (`fixtures/ui/`) and
  the Rust test suite are the truth; menus/functions stay pinned there.

## Open, in order

### Release blockers (maintainer)

- [ ] Official plugin key pair (private key kept offline), release
      builds with `OXIPAD_PLUGIN_PUBKEY`, first signed catalog in
      `catalog/` — see `docs/plugin-format.md` § Catalog.
- [ ] Make the repository public at the first real release (catalog
      URL and update check answer 404 until then).
- [ ] Re-enable GitHub Actions after 2026-12-31 (CI minutes exhausted
      on maintainer request).

### Editor and documents

- [ ] PDF viewer: `/PageLabels` (text selection and links are done).
- [ ] Plugin depth, remaining (stime dall'audit): REST builtin sullo
      swap completo su `oxi-rest` (M), DB builtin su `oxi-db` con
      driver Postgres/MySQL e segreti iniettati (L), FTP upload/FTPS/
      SFTP nel builtin (L; SMB escluso: resta il mount del pannello),
      AI: unificazione dei due store di configurazione e provider
      nativi/streaming (M/L). Fatti: web-search settings, routing
      compare, spreadsheet evaluate/sort/tabularx.
- [ ] Find panel: full dock integration (today only the floating mode
      is draggable; no drop targets / tabbing like the side panels).
- [ ] Sessions: «save-and-load» with modified documents (today the
      load is safely refused and explained in the dialog).

### Platform and accessibility

- [ ] Windows/macOS: full build and run check (Windows only
      `cargo check --target x86_64-pc-windows-gnu` for three crates
      when MinGW is present; macOS untouched).
- [ ] IME: manual IBus/Fcitx5 matrix on X11; Wayland feature decision
      (today only the `x11` feature is compiled, Wayland runs via
      XWayland; iced 0.14 has no surrounding-text API).
- [ ] Screen readers: blocked on iced exposing AccessKit; plan in
      `accessibility.md`.
- [ ] Floating panel windows: deferred (needs the multi-window
      `daemon()` conversion).

### i18n

- [ ] Native review of ru/zh/hi (machine-translated). The UI tables are
      complete as key sets; the upstream tables still carry most
      `tooltip.*`/`msg.*`/`build_panel.*` strings in English
      (84% identical in ru/zh/hi), and `oxipad.*` tooltips are English
      also in de/es/fr/pl. Mechanical completion is done (missing keys
      filled with English placeholders, visible to audits).

## Done recently (2026-12-15)

Pre-release full run green (1111 passed, clippy/fmt/ledger clean) and a
batch of fixes from maintainer testing: DOCX/ODT embedded images,
Tectonic SyncTeX live test, unified simple/incremental search with
working F3, minimap click/drag + hover auto-enable, bookmark gutter
markers, Ctrl+W/Esc deadlock, undo-to-saved clears the modified mark,
external-change conflict dialog (reload/diff/keep/close), global
references and word frequency as real panels, clipboard history
movable, sessions dialog, find panel floating drag + overlap fix,
colour picker creator + eyedropper, compact regex tester, spell-check
startup (dedup + verdict cache + off the UI thread), dynamic hunspell
dictionary list, paragraph-focus dimming under word wrap, live
character panel, focus-mode PDF scroll restore, Italian formatter
labels with visible errors, «oracle» wording removed from the UI,
Auto language for new documents, BOM toggle on non-UTF8 documents,
shortcut profiles inside the Shortcut Editor, `PROFILE=auto` builds,
complete English manual, docs rationalised (docking/handoff/ledger/
status documents removed; essentials folded into the manual, this
file, `README.md` and the `ledger.toml` header).

## Useful commands

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
python3 tools/ledger_acceptance.py
cargo build --release -p oxi-desktop
./install.sh                    # fast profile, seconds
PROFILE=auto ./install.sh       # profile sized to cores/RAM (agent binary builds)
PROFILE=release ./install.sh    # full LTO, ~5 min (distribution)
```
