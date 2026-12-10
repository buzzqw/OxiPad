# OxiPad desktop (oxi-desktop)

OxiPad: guscio iced 0.14 con la **menubar reale della 2.3.0**, tab e statusbar.

- `fixtures/ui/menubar.json` è esportato da `QMenuBar` con
  `tools/oracle/export_menubar.py`: 13 menu, 494 voci, 31 sottomenu,
  profondità 3, etichette/scorciatoie/separatori identici.
- LaTeX è nascosto finché non c'è un documento `.tex`, come nell'originale.
- Le **164 icone** reali (97 PNG deduplicati) sono embeddate da
  `fixtures/ui/icons/` in `src/icons.rs`; il generatore e'
  `tools/oracle/gen_menu_icons_rs.py`.
- I comandi del menu sono ancora un guscio: l'azione reale arriva con U4+.
- Tab e stato passano da `oxi-ui-model`.

```bash
cargo build --release -p oxi-desktop
DISPLAY=:0 cargo run --release -p oxi-desktop
```

Render: `tiny-skia` + X11 (nessuna GPU richiesta). Dipendenze Linux: X11 e
fontconfig a runtime; per Wayland/GPU si aggiungono le feature `wayland`/`wgpu`.
