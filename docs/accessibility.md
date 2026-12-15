# Accessibility

State as of 2026-12-15 and the plan for screen readers.

## What works today

### Keyboard

| Key | Effect |
|---|---|
| F10 | Opens the menu bar on File, first item highlighted |
| Alt+letter | Opens the menu with that initial (Alt+F File, Alt+V Visualizza…); pressing it again moves to the next menu with the same initial (C: Cerca → Compila/Esegui). Alt+letter shortcuts that already exist (Alt+E, Alt+T, Alt+C, Alt+Shift+F) keep priority |
| Letter in an open menu | Highlights the next enabled item with that initial, without running it |
| ↑ ↓ ← → Enter Space Esc Tab | Menu navigation, submenus and switching between menus |
| Tab / Shift+Tab | Move between the fields of dialogs and panels |
| Esc | Closes only the topmost dialog |
| Enter | Default button only where nothing is lost: crash recovery (Ripristina) and information windows. Dialogs that discard changes need an explicit click |
| Ctrl+Shift+P | Command palette: every menu action by name |

Every key binding can be changed in Strumenti › Editor scorciatoie…; Preferences › "Scorciatoie e menu" also offers Notepad++, UltraEdit and VS Code profiles.

### Contrast (WCAG 2.x)

- **Interface text is always AA.** Menus, labels, the status bar and dimmed
  text reach at least 4.5:1 on bars and panels with every theme. Before this
  change, secondary text took the theme's `margin_fg` (Nord: 1.69:1).
- **Option "Contrasto minimo WCAG AA"** (Preferences › Aspetto,
  `theme/min_contrast`):
  - raises text, line numbers, dimmed text and every syntax token to at
    least 4.5:1, measured against the token's own background where it has
    one;
  - raises borders to 3:1;
  - moves each colour that falls short toward white or black only as far
    as needed, so it keeps its hue; colours that already pass do not
    change.
  - It is off by default because it changes how third-party themes look.
- Built-in themes measured without the option (editor text / worst
  token; script in § Measuring):

| Theme | Text | Tokens below 4.5:1 |
|---|---|---|
| Dark, GitHub Light, Plain Dark/Light | 10–21:1 | 0 |
| Monokai, Dracula, Matrix, Catppuccin, Tokyo Night, Ayu | 8–15:1 | comments (2.8–3.8:1) and a few others |
| Nord | 9.3:1 | 10 (comments 2.4:1) |
| Solarized Dark / Light | 4.8 / 4.1:1 | 16 / 31 |

With the option on, every built-in theme passes; this is pinned by the
test `every_builtin_theme_reaches_wcag_aa_when_enforced`.

### Interface zoom

Preferences › Aspetto › "Zoom dell'interfaccia" (`view/ui_scale`) runs from
80 % to 200 % in steps of 10.
- It scales the whole window: menus, dialogs, panels and the editor.
- It applies immediately.
- The minimum window size grows with the zoom, so the whole menu bar stays
  reachable.
- It is independent of the editor zoom (Ctrl+= / Ctrl+-) and of the
  desktop's scale factor, and multiplies with both.

## Screen readers: blocked upstream

iced 0.14 exposes no accessibility tree, so Orca, NVDA and VoiceOver see a
single canvas. The editor is a custom canvas widget, so even native widgets
would not make the text readable on their own.

**Decision:** we will not build a parallel accessibility layer outside iced,
such as a hidden GTK window or AT-SPI by hand. It would be costly, fragile
and would duplicate work iced is doing upstream with AccessKit.

**Plan for when iced exposes AccessKit:**

1. Update iced. This is an ordinary dependency change; we have no fork to
   rebase.
2. Roles and names for buttons, menus and toolbars. The names already
   exist: they are the translated `oxipad.tooltip.*` strings and the menu
   labels.
3. The editor as a text node: the visible lines, the cursor and the
   selection, from `Editor::text()` and `selection()`. For documents in
   piece mode, only the visible window.
4. Announcements: messages in the status bar and dialog openings, as live
   regions.
5. Test with Orca on GNOME as the reference platform.

Until then, the alternatives for anyone who needs a screen reader:
- command palette and menus fully usable from the keyboard;
- the minimum-contrast option plus interface zoom for low vision.

## Measuring

```bash
python3 - <<'EOF'
import json
themes = json.load(open('fixtures/ui/themes.json'))
def lum(h):
    r, g, b = [int(h.lstrip('#')[i:i+2], 16) / 255 for i in (0, 2, 4)]
    f = lambda c: c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
def ratio(a, b):
    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)
for name, t in themes.items():
    bg = t['ui']['editor_bg']
    low = [k for k, v in t['tokens'].items()
           if isinstance(v, dict) and v.get('fg') and ratio(v['fg'], v.get('bg') or bg) < 4.5]
    print(f"{name:18} {ratio(t['ui']['editor_fg'], bg):5.2f} {len(low)}")
EOF
```
