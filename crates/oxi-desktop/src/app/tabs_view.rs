//! Barre delle schede e vista divisa dell'editor.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Linguetta documento stile Qt6: attiva con accento superiore,
/// angoli superiori arrotondati e bordo; inattiva attenuata.
/// Una scheda: etichetta e × dentro il riquadro; tasto centrale per
/// chiudere, destro per il menu, trascinamento per riordinare, percorso in
/// tooltip.
pub(crate) fn doc_tab(
    c: Chrome,
    tab: TabId,
    label: String,
    active: bool,
    path: Option<String>,
) -> Element<'static, Msg> {
    let accent = if active {
        Color::from_rgb8(0x30, 0x8c, 0xc6)
    } else {
        Color::TRANSPARENT
    };
    let tab_tip = match &path {
        Some(path) => format!(
            "{path}\nClicca sulla scheda per attivarla; trascinala per riordinare o \
             spostare in un pannello; tasto destro per il menu della scheda; tasto \
             centrale o × per chiuderla."
        ),
        None => "Scheda senza percorso su disco. Clicca sulla scheda per attivarla; \
             trascinala per riordinare o spostare in un pannello; tasto destro per \
             il menu della scheda; tasto centrale o × per chiuderla."
            .to_string(),
    };
    let title_el: Element<'static, Msg> = iced::widget::tooltip(
        // Nome file leggibile a colpo d'occhio: più grande del resto
        // del chrome e marcato (bold sulla scheda attiva, semibold sulle
        // altre, che restano anche attenuate di colore).
        text(label)
            .size(14)
            .font(iced::Font {
                weight: if active {
                    iced::font::Weight::Bold
                } else {
                    iced::font::Weight::Semibold
                },
                ..Default::default()
            })
            .color(if active { c.text } else { c.text_dim }),
        menu_view::tooltip_box(&tab_tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into();
    let close_el: Element<'static, Msg> = iced::widget::tooltip(
        mouse_area(
            container(text("×").size(13).color(c.text_dim)).padding(Padding::from([0.0, 4.0])),
        )
        .on_press(Msg::CloseTab(tab)),
        menu_view::tooltip_box(
            "Chiude questa scheda, come il tasto centrale del mouse sulla scheda; se \
             il documento ha modifiche non salvate, prima chiede conferma.",
            c.panel_alt,
            c.border,
            c.text,
        ),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into();
    let item = container(
        column![
            container(Space::new().height(Length::Fixed(2.0)))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(accent)),
                    ..Default::default()
                }),
            row![title_el, close_el]
                .spacing(6)
                .align_y(iced::alignment::Vertical::Center),
        ]
        .spacing(3)
        .width(Length::Shrink)
        .padding(Padding {
            top: 4.0,
            bottom: 4.0,
            left: 12.0,
            right: 6.0,
        })
        .align_x(iced::Alignment::Center),
    )
    .style(move |_| container::Style {
        background: Some(Background::Color(if active { c.panel } else { c.tab_idle })),
        border: Border {
            color: if active { c.border } else { Color::TRANSPARENT },
            width: 1.0,
            radius: iced::border::Radius {
                top_left: 6.0,
                top_right: 6.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        ..Default::default()
    });
    mouse_area(item)
        .on_press(Msg::TabDragStart(tab))
        .on_enter(Msg::TabHover(tab))
        .on_right_press(Msg::TabContextMenu(tab))
        .on_middle_press(Msg::CloseTab(tab))
        .into()
}

/// Titolo della linguetta: il nome del file remoto per le schede FTP.
pub(crate) fn tab_title(state: &State, tab: TabId) -> String {
    if let Some(remote) = state.remote_tabs.get(&tab) {
        return remote.name();
    }
    if let Some(db) = state.db_tabs.get(&tab) {
        return db.info.name.clone();
    }
    let snapshot = state.model.snapshot();
    match snapshot
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .map(|entry| &entry.title)
    {
        Some(TabTitle::Name(name)) => name.clone(),
        _ => "Untitled".to_string(),
    }
}

pub(crate) fn tabs_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let snapshot = state.model.snapshot();
    let mut tabs = row![].spacing(1).height(Length::Fixed(34.0));
    for tab in snapshot.tabs.iter() {
        let title = tab_title(state, tab.id);
        let active = snapshot.active == Some(tab.id);
        let label = if tab.modified {
            format!("* {title}")
        } else {
            title
        };
        let path = tab.path.as_ref().map(|path| path.display().to_string());
        tabs = tabs.push(doc_tab(c, tab.id, label, active, path));
    }
    let strip = scrollable(tabs).direction(scrollable::Direction::Horizontal(
        scrollable::Scrollbar::new().width(3).scroller_width(3),
    ));
    let base: Element<'_, Msg> = mouse_area(
        container(strip)
            .width(Length::Fill)
            .padding(Padding::from([0.0, 0.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                ..Default::default()
            }),
    )
    .on_double_click(Msg::Activate(Action::New))
    .into();
    base
}

pub(crate) fn panel_tabs_view(state: &State, panel: usize) -> Element<'_, Msg> {
    let c = chrome(state);
    let snapshot = state.model.snapshot();
    let mut tabs = row![
        iced::widget::tooltip(
            container(text(if panel == 0 { "①" } else { "②" }).size(11))
                .padding(Padding::from([6.0, 6.0])),
            menu_view::tooltip_box(
                &format!(
                    "Pannello {} della vista divisa: raccoglie le schede assegnate a \
                     questo pannello; trascinando una scheda sull'altro pannello la \
                     sposti lì.",
                    panel + 1
                ),
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Bottom,
        )
        .delay(std::time::Duration::from_millis(500)),
    ]
    .spacing(1)
    .height(Length::Fixed(34.0));
    for tab in snapshot.tabs.iter() {
        if state.panel_of.get(&tab.id).copied().unwrap_or(0) != panel {
            continue;
        }
        let title = tab_title(state, tab.id);
        let active = state.split_panel_tab(panel) == Some(tab.id);
        let label = if tab.modified {
            format!("* {title}")
        } else {
            title
        };
        let path = tab.path.as_ref().map(|path| path.display().to_string());
        tabs = tabs.push(doc_tab(c, tab.id, label, active, path));
    }
    container(tabs)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        })
        .into()
}

pub(crate) fn panel_editor_view(state: &State, panel: usize) -> Element<'_, Msg> {
    let tab = state.split_panel_tab(panel);
    let readonly = tab.is_some_and(|tab| state.readonly.contains(&tab));
    if readonly {
        return text("File non UTF-8: la modifica arriva con D-15")
            .size(14)
            .into();
    }
    let palette = theme_palette(&state.settings);
    let background = palette.background;
    let line_color = if state.settings.is_dark() {
        Color::from_rgb(0.38, 0.46, 0.55)
    } else {
        Color::from_rgb(0.72, 0.76, 0.80)
    };
    let body: Element<'_, Msg> = match tab.and_then(|tab| state.documents.get(&tab)) {
        Some(editor) => {
            let editor_element = editor
                .view_with(palette)
                .map(move |action| Msg::PanelEditor(panel, action));
            let mut body = row![
                container(editor_element)
                    .width(Length::Fill)
                    .height(Length::Fill),
                scrollbar_view_for(editor, state.settings.is_dark(), Some(panel)),
            ]
            .height(Length::Fill);
            if state.settings.show_minimap() {
                body = body.push(minimap_view(
                    editor,
                    background,
                    line_color,
                    state.settings.minimap_hover_preview(),
                ));
            }
            body.into()
        }
        None => text("Nessun documento").size(14).into(),
    };
    let base: Element<'_, Msg> = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(background)),
            ..Default::default()
        })
        .into();
    base
}

/// Editor con striscia dei tab e scrollbar propri, per la vista divisa.
pub(crate) fn split_panel(state: &State, panel: usize) -> Element<'_, Msg> {
    column![
        panel_tabs_view(state, panel),
        panel_editor_view(state, panel)
    ]
    .height(Length::Fill)
    .into()
}

pub(crate) fn split_editor_area(state: &State) -> Element<'_, Msg> {
    let Some(split) = &state.split else {
        return column![tabs_view(state), editor_view(state)]
            .height(Length::Fill)
            .into();
    };
    let c = chrome(state);
    let splitter: Element<'_, Msg> = iced::widget::tooltip(
        mouse_area(
            container(if split.orientation.top_bottom() {
                Space::new().width(Length::Fill).height(Length::Fixed(5.0))
            } else {
                Space::new().width(Length::Fixed(5.0)).height(Length::Fill)
            })
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.22, 0.25, 0.30))),
                ..Default::default()
            }),
        )
        .on_press(Msg::StartResizeSplit),
        menu_view::tooltip_box(
            "Trascina per ridimensionare i due pannelli della vista divisa: la \
             proporzione del primo pannello resta tra il 20% e l'80%.",
            c.panel_alt,
            c.border,
            c.text,
        ),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into();
    let ratio = split.ratio.clamp(20, 80);
    let first = Length::FillPortion(ratio);
    let second = Length::FillPortion(100 - ratio);
    if split.orientation.top_bottom() {
        column![
            container(split_panel(state, 0)).height(first),
            splitter,
            container(split_panel(state, 1)).height(second),
        ]
        .height(Length::Fill)
        .into()
    } else {
        row![
            container(split_panel(state, 0)).width(first),
            splitter,
            container(split_panel(state, 1)).width(second),
        ]
        .height(Length::Fill)
        .into()
    }
}
