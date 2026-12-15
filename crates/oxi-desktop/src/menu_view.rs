//! Resa della menubar e dei menu a tendina, navigazione da tastiera.
//!
//! Aspetto ripreso dall'upstream (Qt, stile Fusion) per la barra, con
//! tendine in stile elevazione (come i menu contestuali di Zed):
//! superficie rialzata con bordo, angoli arrotondati, ombra finta
//! sfalsata (con tiny-skia `Shadow` scurisce il riquadro), righe con
//! evidenziazione inset arrotondata, scorciatoie in grigio attenuato e
//! spunta in colore accent. Layout di una voce:
//! `[casella/icona] etichetta ........ scorciatoia [▸]`; la colonna di
//! sinistra è sempre riservata, come in Qt, così le etichette sono allineate.
//! Le larghezze vengono dal contenuto; i sottomenu si aprono a destra o, se
//! non c'è spazio, a sinistra, e restano dentro la finestra.

use iced::widget::{column, row, stack};

use super::*;
use crate::icons;

/// Larghezza stimata del testo (font di sistema proporzionale).
pub(crate) fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| {
            let factor = if c.is_uppercase() || "mwMW@%—".contains(c) {
                0.70
            } else if "il.,:;'|!ìí".contains(c) || c == ' ' {
                0.32
            } else {
                0.58
            };
            factor * size
        })
        .sum()
}

const LABEL_SIZE: f32 = 14.0;
const SHORTCUT_SIZE: f32 = 14.0;
const BAR_PAD_X: f32 = 8.0;
const BAR_LEFT: f32 = 2.0;
/// Colonna di sinistra (casella di spunta o icona), sempre presente.
const GLYPH_COL: f32 = 32.0;
const GLYPH: f32 = 18.0;
const ROW_PAD_RIGHT: f32 = 10.0;

fn bar_item_width(title: &str) -> f32 {
    (text_width(title, LABEL_SIZE) + 2.0 * BAR_PAD_X).ceil()
}

/// Ascissa del menu `index` nella barra.
fn bar_x(menus: &[menu::Menu], index: usize) -> f32 {
    BAR_LEFT
        + menus
            .iter()
            .take(index)
            .map(|m| bar_item_width(&m.title))
            .sum::<f32>()
}

/// Icona disegnata accanto alla voce.
pub(crate) fn entry_icon(entry: &Entry) -> Option<&'static str> {
    match entry {
        Entry::Item { action, .. } => icons::for_action(action),
        Entry::Sub { items, .. } => icons::for_submenu(items),
        _ => None,
    }
}

struct Columns {
    sub: bool,
    width: f32,
}

fn columns(items: &[Entry]) -> Columns {
    let mut sub = false;
    let mut label_w: f32 = 0.0;
    let mut shortcut_w: f32 = 0.0;
    for entry in items {
        match entry {
            Entry::Item {
                label, shortcut, ..
            } => {
                label_w = label_w.max(text_width(label, LABEL_SIZE));
                shortcut_w = shortcut_w.max(text_width(shortcut, SHORTCUT_SIZE));
            }
            Entry::Sub { label, .. } => {
                sub = true;
                label_w = label_w.max(text_width(label, LABEL_SIZE));
            }
            Entry::Note(label) => label_w = label_w.max(text_width(label, 11.5)),
            Entry::Sep => {}
        }
    }
    let mut width = GLYPH_COL + label_w + ROW_PAD_RIGHT + 2.0 * MENU_PAD + 10.0;
    if shortcut_w > 0.0 {
        width += shortcut_w + 32.0;
    }
    if sub {
        width += 16.0;
    }
    Columns {
        sub,
        width: width.clamp(180.0, 520.0).ceil(),
    }
}

fn entry_height(entry: &Entry) -> f32 {
    match entry {
        Entry::Sep => SEP_H,
        Entry::Note(_) => NOTE_H,
        _ => ITEM_H,
    }
}

fn column_height(items: &[Entry]) -> f32 {
    items.iter().map(entry_height).sum::<f32>() + 2.0 * MENU_PAD + 2.0
}

fn item_offset(items: &[Entry], index: usize) -> f32 {
    items.iter().take(index).map(entry_height).sum()
}

fn items_at<'a>(menu: &'a menu::Menu, path: &[usize]) -> &'a [Entry] {
    let mut items: &[Entry] = &menu.items;
    for &index in path {
        match items.get(index) {
            Some(entry) => items = entry.children(),
            None => return &[],
        }
    }
    items
}

/// Colori del menu in stile Qt Fusion/Breeze.
#[derive(Clone, Copy)]
struct Palette {
    surface: Color,
    border: Color,
    separator: Color,
    highlight: Color,
    on_highlight: Color,
    text: Color,
    dim: Color,
    /// Testo secondario (scorciatoie, note, frecce): più scuro del dim.
    secondary: Color,
    shadow: Color,
    check_box: Color,
}

fn palette(_c: Chrome, dark: bool) -> Palette {
    if dark {
        Palette {
            surface: Color::from_rgb8(0x31, 0x36, 0x3b),
            border: Color::from_rgb8(0x1b, 0x1e, 0x20),
            separator: Color::from_rgb8(0x47, 0x4d, 0x54),
            // `#308cc6`, l'evidenziazione predefinita di Qt Fusion.
            highlight: Color::from_rgb8(0x30, 0x8c, 0xc6),
            on_highlight: Color::WHITE,
            text: Color::from_rgb8(0xef, 0xf0, 0xf1),
            dim: Color::from_rgb8(0x8b, 0x91, 0x97),
            secondary: Color::from_rgb8(0x8b, 0x91, 0x97),
            shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.40),
            check_box: Color::from_rgb8(0x23, 0x26, 0x29),
        }
    } else {
        Palette {
            surface: Color::from_rgb8(0xfc, 0xfc, 0xfc),
            border: Color::from_rgb8(0x76, 0x76, 0x76),
            separator: Color::from_rgb8(0x8a, 0x8a, 0x8a),
            // Blu più scuro di Fusion: il bianco sopra `#308cc6`
            // è 3,7:1 (sotto AA); `#277bb0` arriva a ~4,6:1 restando
            // vicino alla tinta originale, senza blocchi troppo scuri.
            highlight: Color::from_rgb8(0x27, 0x7b, 0xb0),
            on_highlight: Color::WHITE,
            // Nero su superficie chiara: col rendering GPU i grigi
            // del tema si schiariscono e le voci risultano sbiadite.
            text: Color::from_rgb8(0x00, 0x00, 0x00),
            dim: Color::from_rgb8(0x59, 0x59, 0x59),
            secondary: Color::from_rgb8(0x40, 0x40, 0x40),
            shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
            check_box: Color::WHITE,
        }
    }
}

/// Tooltip del titolo `title` nella barra dei menu.
/// Con un menu aperto non ce n'è nessuno: coprirebbe la prima voce.
pub(crate) fn bar_tooltip(lang: &str, title: &str, any_open: bool) -> Option<String> {
    if any_open {
        return None;
    }
    crate::i18n::tooltip_for_title(lang, title)
}

pub(crate) fn menubar_view(state: &State) -> Element<'_, Msg> {
    let lang = crate::i18n::effective_language(&state.settings);
    let menus = state.menus();
    let c = chrome(state);
    let p = palette(c, state.settings.is_dark());
    let any_open = state.open_top.is_some();
    let mut bar = row![].spacing(0).height(Length::Fixed(MENU_TOP));
    for (index, menu) in menus.iter().enumerate() {
        let open = state.open_top == Some(index);
        let hovered = state.bar_hover == Some(index) && !any_open;
        let (background, color) = if open {
            (Some(p.highlight), p.on_highlight)
        } else if hovered {
            (
                Some(Color {
                    a: 0.22,
                    ..p.highlight
                }),
                p.text,
            )
        } else {
            (None, p.text)
        };
        let width = bar_item_width(&menu.title);
        let item = container(
            text(menu.title.clone())
                .size(LABEL_SIZE)
                .font(iced::Font {
                    weight: iced::font::Weight::Medium,
                    ..Default::default()
                })
                .color(color),
        )
        .width(Length::Fixed(width))
        .height(Length::Fixed(MENU_TOP))
        .center_x(Length::Fixed(width))
        .center_y(Length::Fixed(MENU_TOP))
        .style(move |_| container::Style {
            background: background.map(Background::Color),
            ..Default::default()
        });
        let area: Element<'_, Msg> = mouse_area(item)
            .on_press(Msg::ToggleTop(index))
            .on_enter(Msg::HoverTop(index))
            .on_exit(Msg::BarLeave(index))
            .into();
        bar = bar.push(match bar_tooltip(&lang, &menu.title, any_open) {
            Some(tip) => iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
                area,
                tooltip_box(&tip, p.surface, p.border, p.text),
                iced::widget::tooltip::Position::Bottom,
            )
            .delay(std::time::Duration::from_millis(500))
            .into(),
            None => area,
        });
    }
    // Orologio in alto a destra, come nella 2.x.
    let bar = bar.push(Space::new().width(Length::Fill)).push(
        container(
            text(state.clock.clone())
                .size(12)
                .font(iced::Font {
                    weight: iced::font::Weight::Medium,
                    ..Default::default()
                })
                .color(p.dim),
        )
        .height(Length::Fixed(MENU_TOP))
        .center_y(Length::Fixed(MENU_TOP))
        .padding(Padding::default().right(10.0)),
    );
    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(MENU_TOP))
        .padding(Padding::default().left(BAR_LEFT))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        })
        .into()
}

/// Box del tooltip: sfondo pieno e bordo (il testo nudo iced si
/// sovrappone illeggibile alle voci sotto il cursore).
pub(crate) fn tooltip_box(tip: &str, bg: Color, border: Color, fg: Color) -> Element<'static, Msg> {
    container(text(tip.to_string()).size(12).color(fg).width(Length::Fill))
        .width(Length::Fixed(320.0))
        .padding(6.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub(crate) fn menu_overlay(state: &State) -> Element<'_, Msg> {
    let lang = crate::i18n::effective_language(&state.settings);
    let menus = state.menus();
    let c = chrome(state);
    let p = palette(c, state.settings.is_dark());
    let (win_w, win_h) = state.window_size;
    let top = state.open_top.unwrap_or(0);
    // Menu a tendina di un pulsante della barra LaTeX/Markdown.
    let popup_menu;
    let (menu, origin) = if let Some(popup) = &state.popup {
        popup_menu = menu::Menu {
            title: String::new(),
            items: popup.items.clone(),
        };
        (&popup_menu, (popup.x, popup.y))
    } else {
        let Some(menu) = menus.get(top) else {
            return Space::new().into();
        };
        (menu, (bar_x(&menus, top), MENU_TOP))
    };
    let hovered = state.menu_hover.as_deref();

    // Il clic fuori dai menu li chiude; la barra resta cliccabile.
    let mut layers = stack![column![
        Space::new().height(Length::Fixed(MENU_TOP)),
        mouse_area(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
        )
        .on_press(Msg::CloseMenus),
    ]];

    let max_h = (win_h - MENU_TOP - 8.0).max(120.0);
    let mut x = origin.0.min((win_w - 180.0).max(0.0));
    let mut y = origin.1;
    let mut parent_w = 0.0;
    let mut path: Vec<usize> = Vec::new();
    // I menu contestuali e i popup delle barre nell'upstream non hanno icone:
    // solo le tendine della barra dei menu le mostrano.
    let show_icons = state.popup.is_none();
    for depth in 0..=state.open_path.len() {
        let items = items_at(menu, &path);
        if items.is_empty() {
            break;
        }
        let cols = columns(items);
        let height = column_height(items).min(max_h);
        // Se la colonna è scorsa, il sottomenu va ancorato alla riga
        // visibile, non alla posizione che avrebbe senza scorrimento.
        let scroll = if column_height(items) > max_h {
            state.menu_scroll.get(&depth).copied().unwrap_or(0.0)
        } else {
            0.0
        };
        if depth > 0 {
            // Attaccato al bordo destro della tendina madre (bordi sovrapposti).
            let right = x + parent_w - 1.0;
            x = if right + cols.width <= win_w {
                right
            } else {
                (x - cols.width + 1.0).max(0.0)
            };
        } else if x + cols.width > win_w {
            x = (win_w - cols.width).max(0.0);
        }
        if y + height > win_h - 4.0 {
            y = (win_h - 4.0 - height).max(MENU_TOP);
        }
        // Ombra finta: `Shadow` con tiny-skia viene disegnata sopra il riquadro
        // e lo scurisce; un livello scuro sfalsato sotto il menu non ha il
        // problema.
        let shadow = p.shadow;
        layers = layers.push(positioned(
            container(Space::new())
                .width(Length::Fixed(cols.width))
                .height(Length::Fixed(height))
                .style(move |_| container::Style {
                    background: Some(Background::Color(shadow)),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                })
                .into(),
            x + 3.0,
            y + 3.0,
        ));
        layers = layers.push(positioned(
            menu_column(
                show_icons,
                items,
                &path,
                &cols,
                p,
                hovered,
                height,
                state.menu_generation,
                &lang,
            ),
            x,
            y,
        ));
        let Some(&next) = state.open_path.get(depth) else {
            break;
        };
        // `MENU_PAD` è lo spazio sopra la prima riga della tendina; lo
        // scorrimento sposta le righe verso l'alto.
        y += MENU_PAD + item_offset(items, next) - scroll;
        parent_w = cols.width;
        path.push(next);
    }
    layers.into()
}

fn positioned<'a>(content: Element<'a, Msg>, x: f32, y: f32) -> Element<'a, Msg> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Top)
        .padding(Padding::default().top(y).left(x))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn menu_column<'a>(
    show_icons: bool,
    items: &[Entry],
    prefix: &[usize],
    cols: &Columns,
    p: Palette,
    hovered: Option<&[usize]>,
    height: f32,
    generation: u64,
    lang: &str,
) -> Element<'a, Msg> {
    let mut col = column![].spacing(0);
    for (index, entry) in items.iter().enumerate() {
        let mut path = prefix.to_vec();
        path.push(index);
        match entry {
            Entry::Sep => {
                col = col.push(
                    container(
                        container(Space::new().height(Length::Fixed(2.0)))
                            .width(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.separator)),
                                ..Default::default()
                            }),
                    )
                    .height(Length::Fixed(SEP_H))
                    .center_y(Length::Fixed(SEP_H))
                    .padding(Padding::from([0.0, 8.0])),
                );
            }
            Entry::Note(label) => {
                col = col.push(
                    container(
                        text(label.clone())
                            .size(12)
                            .font(iced::Font {
                                weight: iced::font::Weight::Medium,
                                ..Default::default()
                            })
                            .color(p.secondary),
                    )
                    .height(Length::Fixed(NOTE_H))
                    .center_y(Length::Fixed(NOTE_H))
                    .padding(Padding::default().left(GLYPH_COL)),
                );
            }
            Entry::Item { .. } | Entry::Sub { .. } => {
                col = col.push(menu_row(entry, path, cols, p, hovered, lang, show_icons));
            }
        }
    }
    let total = column_height(items);
    let depth = prefix.len();
    let body: Element<'a, Msg> = if total > height {
        scrollable(col)
            .id(menu_scroll_id(generation, prefix))
            .height(Length::Fixed(height - 2.0 * MENU_PAD - 2.0))
            .on_scroll(move |viewport| Msg::MenuScroll {
                depth,
                y: viewport.absolute_offset().y,
            })
            .into()
    } else {
        col.into()
    };
    container(body)
        .width(Length::Fixed(cols.width))
        .padding(Padding::from([MENU_PAD, 4.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Icona di una voce con spunta: con la spunta attiva sta in un riquadro
/// incassato, come il pulsante «premuto» di Qt.
fn checked_icon<'a>(icon: Element<'a, Msg>, checked: bool, p: Palette) -> Element<'a, Msg> {
    container(icon)
        .width(Length::Fixed(GLYPH + 4.0))
        .height(Length::Fixed(GLYPH + 4.0))
        .center_x(Length::Fixed(GLYPH + 4.0))
        .center_y(Length::Fixed(GLYPH + 4.0))
        .style(move |_| container::Style {
            // Su base bianca l'icona evidenziata (bianca) spariva:
            // il riquadro attivo è il blu di selezione in entrambi i temi.
            background: checked.then_some(Background::Color(p.highlight)),
            border: Border {
                color: if checked { p.dim } else { Color::TRANSPARENT },
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Casella di spunta (o pallino radio) in stile Fusion, nella colonna di
/// sinistra.
fn check_box<'a>(checked: bool, radio: bool, p: Palette, enabled: bool) -> Element<'a, Msg> {
    let mark = match (checked, radio) {
        (false, _) => "",
        (true, false) => "✓",
        (true, true) => "●",
    };
    let size = if radio { 8.0 } else { 11.0 };
    let radius = if radio { 7.0 } else { 2.0 };
    let color = if checked && enabled {
        p.highlight
    } else if enabled {
        p.text
    } else {
        p.dim
    };
    container(
        text(mark)
            .size(size)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..Default::default()
            })
            .color(color),
    )
    .width(Length::Fixed(14.0))
    .height(Length::Fixed(14.0))
    .center_x(Length::Fixed(14.0))
    .center_y(Length::Fixed(14.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(p.check_box)),
        border: Border {
            color: p.dim,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    })
    .into()
}

fn menu_row<'a>(
    entry: &Entry,
    path: Vec<usize>,
    cols: &Columns,
    p: Palette,
    hovered: Option<&[usize]>,
    lang: &str,
    show_icons: bool,
) -> Element<'a, Msg> {
    let is_hovered = hovered == Some(path.as_slice());
    let enabled = entry.is_selectable();
    let lit = is_hovered && enabled;
    let (label, shortcut, check, radio) = match entry {
        Entry::Item {
            label,
            shortcut,
            check,
            radio,
            ..
        } => (label.clone(), shortcut.clone(), *check, *radio),
        Entry::Sub { label, .. } => (label.clone(), "".into(), None, false),
        _ => unreachable!(),
    };
    let has_sub = matches!(entry, Entry::Sub { .. });
    let fg = if !enabled {
        p.dim
    } else if lit {
        p.on_highlight
    } else {
        p.text
    };
    let secondary = if lit { p.on_highlight } else { p.secondary };
    let icon = if !show_icons { None } else { entry_icon(entry) }.and_then(|name| match entry {
        Entry::Item {
            action: Action::MarkWithColor(color),
            ..
        } => Some(icons::swatch(*color, GLYPH)),
        _ => icons::view(name, GLYPH, fg),
    });
    // Come Qt Fusion nell'upstream: una voce con spunta che ha un'icona
    // mostra l'icona, incorniciata quando è attiva; senza icona la casella.
    let glyph: Element<'a, Msg> = match (check, icon) {
        (Some(checked), Some(icon)) if !radio => checked_icon(icon, checked, p),
        (Some(checked), _) => check_box(checked, radio, p, enabled),
        (None, icon) => icon.unwrap_or_else(|| Space::new().width(Length::Fixed(GLYPH)).into()),
    };
    let mut cells = row![
        container(glyph)
            .width(Length::Fixed(GLYPH_COL))
            .center_x(Length::Fixed(GLYPH_COL)),
        text(label)
            .size(LABEL_SIZE)
            .font(iced::Font {
                weight: iced::font::Weight::Medium,
                ..Default::default()
            })
            .color(fg)
            .wrapping(iced::widget::text::Wrapping::None)
            .width(Length::Fill),
    ]
    .spacing(0)
    .height(Length::Fill)
    .align_y(iced::alignment::Vertical::Center);
    if !shortcut.is_empty() {
        cells = cells.push(
            container(
                text(shortcut)
                    .size(SHORTCUT_SIZE)
                    .font(iced::Font {
                        weight: iced::font::Weight::Medium,
                        ..Default::default()
                    })
                    .color(secondary)
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .padding(Padding::default().left(32.0)),
        );
    }
    if cols.sub {
        cells = cells.push(
            container(
                text(if has_sub { "▸" } else { "" })
                    .size(13)
                    .font(iced::Font {
                        weight: iced::font::Weight::Bold,
                        ..Default::default()
                    })
                    .color(secondary),
            )
            .width(Length::Fixed(16.0))
            .align_x(iced::alignment::Horizontal::Right),
        );
    }
    let background = lit.then_some(p.highlight);
    let row_box = container(cells)
        .width(Length::Fill)
        .height(Length::Fixed(ITEM_H))
        .padding(Padding::default().right(ROW_PAD_RIGHT))
        .style(move |_| container::Style {
            background: background.map(Background::Color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
    let area = mouse_area(row_box).on_enter(Msg::HoverItem {
        path: path.clone(),
        has_sub,
    });
    let area = match entry {
        Entry::Item {
            action,
            enabled: true,
            ..
        } => area.on_press(Msg::Activate(action.clone())),
        Entry::Sub { .. } => area.on_press(Msg::OpenSub(path)),
        _ => area.on_press(Msg::Nothing),
    };
    let tip = match entry {
        // «Bar» e azioni avvolte in un contesto non hanno chiave i18n:
        // il ripiego descrive l'effetto reale della voce (toolbars).
        Entry::Item { label, action, .. } => crate::i18n::tooltip_for_action(lang, action)
            .or_else(|| crate::toolbars::bar_popup_tooltip(lang, label, action)),
        Entry::Sub { label, .. } => crate::i18n::tooltip_for_submenu(lang, label),
        _ => None,
    };
    match tip {
        Some(tip) => iced::widget::tooltip(
            area,
            tooltip_box(&tip, p.surface, p.border, p.text),
            iced::widget::tooltip::Position::FollowCursor,
        )
        .delay(std::time::Duration::from_millis(500))
        .into(),
        None => area.into(),
    }
}

/// Id dello scrollable di una tendina: la generazione cambia a ogni
/// apertura, il percorso distingue i sottomenu alla stessa profondità.
fn menu_scroll_id(generation: u64, path: &[usize]) -> iced::widget::Id {
    let path = path
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("-");
    iced::widget::Id::from(format!("oxipad-menu-{generation}-{path}"))
}

/// Nuovo offset di scorrimento perché la voce `index` resti visibile: si
/// muove solo se serve (sopra la finestra o sotto il bordo inferiore).
fn scroll_target(items: &[Entry], index: usize, viewport: f32, current: f32) -> f32 {
    if index >= items.len() {
        return current;
    }
    let content = items.iter().map(entry_height).sum::<f32>();
    let max_offset = (content - viewport).max(0.0);
    let top = item_offset(items, index);
    let bottom = top + entry_height(&items[index]);
    if top < current {
        top
    } else if bottom > current + viewport {
        (bottom - viewport).min(max_offset)
    } else {
        current
    }
}

/// Scorre la tendina quanto basta per mostrare la voce `index` (e non di
/// più: Qt non centra la riga a ogni freccia). Aggiorna subito l'offset
/// noto allo stato, così il sottomenu successivo viene ancorato bene anche
/// prima che arrivi il messaggio `on_scroll`.
fn menu_scroll_task(
    state: &mut State,
    items: &[Entry],
    index: usize,
    level: &[usize],
) -> Task<Msg> {
    if index >= items.len() {
        return Task::none();
    }
    let depth = level.len();
    let max_h = (state.window_size.1 - MENU_TOP - 8.0).max(120.0);
    let content = items.iter().map(entry_height).sum::<f32>();
    if content + 2.0 * MENU_PAD + 2.0 <= max_h {
        return Task::none();
    }
    let viewport = (max_h - 2.0 * MENU_PAD - 2.0).max(1.0);
    let current = state.menu_scroll.get(&depth).copied().unwrap_or(0.0);
    let target = scroll_target(items, index, viewport, current);
    if (target - current).abs() < 0.5 {
        return Task::none();
    }
    state.menu_scroll.insert(depth, target);
    operation::scroll_to(
        menu_scroll_id(state.menu_generation, level),
        iced::widget::scrollable::AbsoluteOffset {
            x: Some(0.0),
            y: Some(target),
        },
    )
}

/// Iniziale «da tastiera» di un'etichetta: il primo carattere alfanumerico
/// (le voci possono cominciare con un'emoji), minuscolo.
fn initial(label: &str) -> Option<char> {
    label
        .chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_lowercase().next())
}

/// Prossimo indice dopo `from` (ciclico) fra quelli che `matches`.
fn next_match(n: usize, from: Option<usize>, matches: impl Fn(usize) -> bool) -> Option<usize> {
    let start = from.map_or(0, |i| i + 1);
    (0..n).map(|k| (start + k) % n).find(|&i| matches(i))
}

/// Apre da tastiera il menu `index` della barra con la prima voce
/// evidenziata (F10, Alt+lettera).
pub(crate) fn open_top_from_keyboard(state: &mut State, index: usize) {
    let Some(menu) = state.menus().get(index).cloned() else {
        return;
    };
    let first = menu.items.iter().position(Entry::is_selectable);
    state.popup = None;
    state.open_top = Some(index);
    state.open_path.clear();
    state.menu_hover = first.map(|i| vec![i]);
    state.menu_scroll.clear();
    state.menu_generation = state.menu_generation.wrapping_add(1);
    state.menu_hover_switch = false;
    state.set_editor_keyboard(false);
}

/// Accesso da tastiera stile Notepad++ (accessibilità): Alt+lettera apre
/// il menu della barra con quell'iniziale; ripetere la lettera passa al
/// successivo con la stessa iniziale (C: Cerca, Compila/Esegui). Le
/// scorciatoie già assegnate ad Alt+lettera hanno la precedenza (le
/// controlla `dispatch_shortcut` prima di arrivare qui).
pub(crate) fn mnemonic(state: &mut State, letter: &str) -> bool {
    let Some(letter) = initial(letter) else {
        return false;
    };
    let menus = state.menus();
    let current = state.open_top.filter(|_| state.popup.is_none());
    let Some(index) = next_match(menus.len(), current, |i| {
        initial(&menus[i].title) == Some(letter)
    }) else {
        return false;
    };
    open_top_from_keyboard(state, index);
    true
}

/// Navigazione a menu aperto. `None` se il tasto non riguarda il menu.
pub(crate) fn menu_key(state: &mut State, key: &keyboard::Key) -> Option<Task<Msg>> {
    let menus = state.menus();
    // Menu a comparsa (contestuale o di una barra): stessa tastiera, senza
    // menu vicini a cui passare.
    let popup_menu = state.popup.as_ref().map(|popup| menu::Menu {
        title: String::new(),
        items: popup.items.clone(),
    });
    let top = state.open_top.unwrap_or(0);
    let menu = match &popup_menu {
        Some(menu) => menu,
        None => menus.get(state.open_top?)?,
    };
    let hover = state.menu_hover.clone().unwrap_or_default();
    let level: Vec<usize> = if hover.is_empty() {
        state.open_path.clone()
    } else {
        hover[..hover.len() - 1].to_vec()
    };
    let items = items_at(menu, &level);
    let step = |from: Option<usize>, forward: bool| -> Option<usize> {
        let n = items.len();
        if n == 0 {
            return None;
        }
        let mut index = from.unwrap_or(if forward { n - 1 } else { 0 });
        for _ in 0..n {
            index = if forward {
                (index + 1) % n
            } else {
                (index + n - 1) % n
            };
            if items[index].is_selectable() {
                return Some(index);
            }
        }
        None
    };
    let current = hover.last().copied().filter(|_| !hover.is_empty());
    let open_sub = |state: &mut State, path: Vec<usize>| {
        let children = items_at(menu, &path);
        let first = children.iter().position(Entry::is_selectable);
        state.open_path = path.clone();
        state.menu_hover = first.map(|i| {
            let mut p = path;
            p.push(i);
            p
        });
    };
    let switch_top = |state: &mut State, forward: bool| {
        if popup_menu.is_some() {
            return;
        }
        let n = menus.len();
        let next = if forward {
            (top + 1) % n
        } else {
            (top + n - 1) % n
        };
        state.open_top = Some(next);
        state.open_path.clear();
        let first = menus[next].items.iter().position(Entry::is_selectable);
        state.menu_hover = first.map(|i| vec![i]);
    };
    match key {
        keyboard::Key::Named(Named::Escape) => {
            if hover.len() > 1 {
                state.menu_hover = Some(level.clone());
                state.open_path = level[..level.len() - 1].to_vec();
            } else {
                state.close_menus();
            }
        }
        keyboard::Key::Named(Named::ArrowDown) | keyboard::Key::Named(Named::ArrowUp) => {
            let forward = matches!(key, keyboard::Key::Named(Named::ArrowDown));
            if let Some(index) = step(current, forward) {
                let mut path = level.clone();
                path.push(index);
                state.open_path = level.clone();
                state.menu_hover = Some(path);
                return Some(menu_scroll_task(state, items, index, &level));
            }
        }
        keyboard::Key::Named(Named::ArrowRight) => match current.and_then(|i| items.get(i)) {
            Some(Entry::Sub { .. }) => open_sub(state, hover),
            _ => switch_top(state, true),
        },
        keyboard::Key::Named(Named::ArrowLeft) => {
            if hover.len() > 1 {
                state.menu_hover = Some(level.clone());
                state.open_path = level[..level.len() - 1].to_vec();
            } else {
                switch_top(state, false);
            }
        }
        keyboard::Key::Named(Named::Enter) | keyboard::Key::Named(Named::Space) => {
            match current.and_then(|i| items.get(i)) {
                Some(Entry::Sub { .. }) => open_sub(state, hover),
                Some(Entry::Item {
                    action,
                    enabled: true,
                    ..
                }) => return Some(run_action(state, action.clone())),
                _ => {}
            }
        }
        keyboard::Key::Named(Named::Tab) => switch_top(state, true),
        // Lettera a menu aperto: evidenzia la prossima voce del livello
        // con quell'iniziale (come Qt/GTK), senza eseguirla.
        keyboard::Key::Character(typed) => {
            let letter = initial(typed)?;
            let label = |entry: &Entry| match entry {
                Entry::Item { label, .. } | Entry::Sub { label, .. } => initial(label),
                Entry::Note(_) | Entry::Sep => None,
            };
            if let Some(index) = next_match(items.len(), current, |i| {
                items[i].is_selectable() && label(&items[i]) == Some(letter)
            }) {
                let mut path = level.clone();
                path.push(index);
                state.open_path = level.clone();
                state.menu_hover = Some(path);
                return Some(menu_scroll_task(state, items, index, &level));
            }
        }
        _ => return None,
    }
    Some(Task::none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_positions_are_cumulative() {
        let menus = vec![
            menu::Menu {
                title: "File".to_string(),
                items: Vec::new(),
            },
            menu::Menu {
                title: "Modifica".to_string(),
                items: Vec::new(),
            },
        ];
        assert_eq!(bar_x(&menus, 0), BAR_LEFT);
        assert_eq!(bar_x(&menus, 1), BAR_LEFT + bar_item_width("File"));
        assert!(bar_item_width("Visualizza") > bar_item_width("File"));
    }

    #[test]
    fn column_width_grows_with_shortcuts_and_is_clamped() {
        let short = vec![Entry::Note("x".into())];
        assert_eq!(columns(&short).width, 180.0);
        let long = vec![Entry::Note("x".repeat(500))];
        assert_eq!(columns(&long).width, 520.0);
    }

    fn item() -> Entry {
        Entry::Item {
            label: "voce".into(),
            action: menu::Action::Undo,
            shortcut: "".into(),
            check: None,
            enabled: true,
            radio: false,
        }
    }

    #[test]
    fn keyboard_navigation_scrolls_tall_menus() {
        let items = vec![item(); 40];
        // 40 righe da ITEM_H px, finestra di 500 px.
        let h = crate::ITEM_H;
        assert_eq!(scroll_target(&items, 2, 500.0, 0.0), 0.0);
        assert_eq!(scroll_target(&items, 25, 500.0, 0.0), 26.0 * h - 500.0);
        // Tornando in alto la tendina risale.
        assert_eq!(scroll_target(&items, 5, 500.0, 400.0), 5.0 * h);
        // Oltre il fondo non si scende.
        assert_eq!(scroll_target(&items, 39, 500.0, 0.0), 40.0 * h - 500.0);
        assert_eq!(scroll_target(&items, 99, 500.0, 125.0), 125.0);
    }
}
