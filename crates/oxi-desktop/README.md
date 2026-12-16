# OxiPad desktop (oxi-desktop)

OxiPad: iced 0.14 shell with the **real 2.3.0 menubar**, tabs and statusbar.

- `fixtures/ui/menubar.json` is exported from `QMenuBar` with
  `tools/oracle/export_menubar.py`: 13 menus, 494 items, 31 submenus,
  depth 3, identical labels/shortcuts/separators.
- LaTeX is hidden until there is a `.tex` document, as in the original.
- Icons are OxiPad's lucide SVGs (`assets/icons/lucide`),
  colored with the theme text color; `src/icons.rs` assigns them per action. The
  reference is `fixtures/ui/npq_menu.tsv` (`tools/npq_export.py`).
- Menu commands are still a shell: the real action arrives with U4+.
- Tabs and state go through `oxi-ui-model`.

```bash
cargo build --release -p oxi-desktop
DISPLAY=:0 cargo run --release -p oxi-desktop
```

Render: `tiny-skia` + X11 (no GPU required). Linux dependencies: X11 and
fontconfig at runtime; for Wayland/GPU add the `wayland`/`wgpu` features.
