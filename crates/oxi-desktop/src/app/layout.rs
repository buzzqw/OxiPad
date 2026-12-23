//! Disposizione della finestra: `view`, divisori, pagina di benvenuto, pannelli agganciati.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;
use oxi_session::{DockArea, DockGroup};

pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let bench = oxi_editor::bench::view_begin();
    let element = view_inner(state);
    oxi_editor::bench::view_done(bench);
    if let Some(bench) = &state.p2_bench {
        bench.record_frame();
    }
    element
}

/// Splitter verticale (9 px) con cursore di resize e tooltip.
pub(crate) fn vertical_splitter<'a>(
    message: Msg,
    reset: Msg,
    tooltip_text: String,
    c: Chrome,
) -> Element<'a, Msg> {
    // Nessuna scanalatura disegnata: il bordo del pannello è già il
    // separatore visivo; un tratto in più a fianco della scrollbar
    // dell'editor si leggeva come una seconda barra di scorrimento.
    // L'area di presa resta 9 px, col cursore di resize al passaggio.
    let groove = container(Space::new().width(Length::Fixed(2.0)).height(Length::Fill));
    let area: Element<'a, Msg> = mouse_area(
        row![
            Space::new().width(Length::Fixed(3.5)),
            groove,
            Space::new().width(Length::Fixed(3.5))
        ]
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .on_press(message)
    .on_double_click(reset)
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .into();
    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
        area,
        menu_view::tooltip_box(&tooltip_text, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

/// Splitter orizzontale (9 px) con cursore di resize e tooltip.
pub(crate) fn horizontal_splitter<'a>(
    message: Msg,
    reset: Msg,
    tooltip_text: String,
    c: Chrome,
) -> Element<'a, Msg> {
    let groove = container(Space::new().width(Length::Fill).height(Length::Fixed(2.0)));
    let area: Element<'a, Msg> = mouse_area(
        column![
            Space::new().height(Length::Fixed(3.5)),
            groove,
            Space::new().height(Length::Fixed(3.5))
        ]
        .width(Length::Fill)
        .align_x(iced::Alignment::Center),
    )
    .on_press(message)
    .on_double_click(reset)
    .interaction(iced::mouse::Interaction::ResizingVertically)
    .into();
    iced::widget::tooltip::<Msg, iced::Theme, iced::Renderer>(
        area,
        menu_view::tooltip_box(&tooltip_text, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Top,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

pub(crate) fn welcome_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut col = column![
        text("Benvenuto in OxiPad").size(28).color(c.text),
        text("L'editor di testo e LaTeX ispirato all'editor di riferimento, interamente in Rust.")
            .size(13)
            .color(c.text_dim),
        dynamic_button(c, "Apri un file…", Msg::WelcomeAct(Action::Open)),
        dynamic_button(c, "Nuovo documento", Msg::WelcomeAct(Action::New)),
        dynamic_button(c, "Preferenze…", Msg::WelcomeAct(Action::Preferences)),
        dynamic_button(
            c,
            if state.settings.is_dark() {
                "Tema chiaro"
            } else {
                "Tema scuro"
            },
            Msg::WelcomeAct(Action::ToggleTheme),
        ),
    ]
    .spacing(10)
    .align_x(iced::Alignment::Center);
    // Primo avvio: chi arriva da un altro editor sceglie qui le sue
    // scorciatoie (le stesse di Preferenze › Lingua).
    let current = crate::keymaps::profile(&state.settings.shortcut_profile()).id;
    let mut profiles = row![text("Scorciatoie:").size(13).color(c.text_dim)]
        .spacing(8)
        .align_y(iced::Alignment::Center);
    for profile in crate::keymaps::PROFILES {
        let label = if profile.id == current {
            format!("● {}", profile.label)
        } else {
            profile.label.to_string()
        };
        profiles = profiles.push(dynamic_button(
            c,
            &label,
            Msg::Preferences(crate::utilities::preferences::Edit::ShortcutProfile(
                profile.label.to_string(),
            )),
        ));
    }
    col = col.push(profiles);
    col = col.push(
        text("Ctrl+Shift+P apre la palette comandi: cerca qualunque comando per nome, anche quelli fuori dalla barra dei menu.")
            .size(11)
            .color(c.text_dim),
    );
    let recent = state.settings.recent_files();
    if !recent.is_empty() {
        col = col.push(text("Recenti").size(13).color(c.text_dim));
        for path in recent.iter().take(5) {
            col = col.push(dynamic_button(
                c,
                &path.display().to_string(),
                Msg::WelcomeRecent(path.clone()),
            ));
        }
    }
    col = col.push(dynamic_button(c, "Chiudi", Msg::WelcomeClose));
    col = col.push(
        text("Le impostazioni dell'editor di riferimento 2.x trovate sul disco vengono importate automaticamente all'avvio.")
            .size(11)
            .color(c.text_dim),
    );
    container(col)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::from(24))
        .into()
}

pub(crate) fn view_inner(state: &State) -> Element<'_, Msg> {
    if state.welcome {
        let c = chrome(state);
        let mut base = column![menubar_view(state), toolbars::hairline(c)].height(Length::Fill);
        if state.settings.toolbar() && !state.focus_mode {
            base = base.push(toolbar_view(state));
            base = base.push(toolbars::hairline(c));
        }
        base = base.push(welcome_view(state));
        if state.settings.statusbar() && !state.focus_mode {
            base = base.push(status_view(state));
        }
        return base.into();
    }
    let editor_area: Element<'_, Msg> = if state.split.is_some() {
        split_editor_area(state)
    } else {
        let mut col = column![tabs_view(state)];
        if let Some(bar) = breadcrumb_view(state) {
            col = col.push(bar);
        }
        col.push(editor_view(state)).height(Length::Fill).into()
    };
    let lang = i18n::effective_language(&state.settings);
    let tip = i18n::translate_key(&lang, "oxipad.tooltip.splitter_resize");
    let splitter_chrome = chrome(state);
    // Costruiti solo dove servono: prima tutti e sei (con tooltip) a
    // ogni frame, anche quelli dei pannelli chiusi.
    let splitter_docks = || {
        vertical_splitter(
            Msg::StartResizeDocks,
            Msg::ResetPanelSize(ResizeKind::Docks),
            tip.clone(),
            splitter_chrome,
        )
    };
    let splitter_left = || {
        vertical_splitter(
            Msg::StartResizeLeft,
            Msg::ResetPanelSize(ResizeKind::Left),
            tip.clone(),
            splitter_chrome,
        )
    };
    let splitter_bottom = || {
        horizontal_splitter(
            Msg::StartResizeBottom,
            Msg::ResetPanelSize(ResizeKind::Bottom),
            tip.clone(),
            splitter_chrome,
        )
    };
    let splitter_right = || {
        vertical_splitter(
            Msg::StartResizeRight,
            Msg::ResetPanelSize(ResizeKind::Right),
            tip.clone(),
            splitter_chrome,
        )
    };
    let splitter_preview_left = || {
        vertical_splitter(
            Msg::StartResizePreviewLeft,
            Msg::ResetPanelSize(ResizeKind::PreviewLeft),
            tip.clone(),
            splitter_chrome,
        )
    };
    let splitter_preview_bottom = || {
        horizontal_splitter(
            Msg::StartResizePreviewBottom,
            Msg::ResetPanelSize(ResizeKind::PreviewBottom),
            tip.clone(),
            splitter_chrome,
        )
    };
    let preview_pos = state.settings.preview_position();
    // Layout ad aree (step 3): con un `dock_layout` popolato le aree
    // sostituiscono colonne legacy e iniezione dell'anteprima (che ora
    // è il pannello 12, i cui wrapper sotto sono disattivati da
    // `!use_areas`). Senza layout (sessioni pre-migrazione, test) si
    // resta sul rendering storico qui sotto, invariato.
    let use_areas = state.panels.has_dock_layout();
    let main: Element<'_, Msg> = if use_areas {
        dock_areas_main(state, editor_area)
    } else if state.panels.right_open && !state.focus_mode {
        match preview_pos.as_str() {
            "bottom" => column![
                container(editor_area).height(Length::Fill),
                splitter_preview_bottom(),
                right_panel(state, true),
            ]
            .height(Length::Fill)
            .into(),
            "left" => row![
                right_panel(state, false),
                splitter_preview_left(),
                container(editor_area).width(Length::Fill),
            ]
            .height(Length::Fill)
            .into(),
            _ => row![
                container(editor_area).width(Length::Fill),
                splitter_right(),
                right_panel(state, false),
            ]
            .height(Length::Fill)
            .into(),
        }
    } else {
        editor_area
    };
    let zoomed_left =
        !use_areas && state.panel_zoom && state.panels.docks_open != 0 && !state.focus_mode;
    let zoomed_bottom = !use_areas
        && state.panel_zoom
        && !zoomed_left
        && state.panels.bottom_open
        && !state.focus_mode;
    let main: Element<'_, Msg> = if zoomed_left {
        dock_column(state, docks_on(state, false), Length::Fill)
    } else if zoomed_bottom {
        bottom_panel(state)
    } else {
        main
    };
    let main: Element<'_, Msg> =
        if !use_areas && !zoomed_left && !zoomed_bottom && !state.focus_mode {
            let mut columns = row![].height(Length::Fill);
            if docks_on(state, false) {
                columns = columns
                    .push(dock_column(
                        state,
                        false,
                        Length::Fixed(f32::from(state.panels.left_width.max(160))),
                    ))
                    .push(splitter_left());
            }
            columns = columns.push(container(main).width(Length::Fill));
            if docks_on(state, true) {
                columns = columns.push(splitter_docks()).push(dock_column(
                    state,
                    true,
                    Length::Fixed(f32::from(state.panels.docks_right_width.max(160))),
                ));
            }
            columns.into()
        } else {
            main
        };
    let main: Element<'_, Msg> = if !use_areas
        && !zoomed_left
        && !zoomed_bottom
        && state.panels.bottom_open
        && !state.focus_mode
    {
        column![
            container(main).height(Length::Fill),
            splitter_bottom(),
            bottom_panel(state),
        ]
        .height(Length::Fill)
        .into()
    } else {
        main
    };

    let c = chrome(state);
    let mut base = column![menubar_view(state), toolbars::hairline(c)].height(Length::Fill);
    if state.settings.toolbar() && !state.focus_mode {
        base = base.push(toolbar_view(state));
        base = base.push(toolbars::hairline(c));
    }
    if !state.focus_mode
        && let Some(bar) = lang_toolbar_view(state)
    {
        base = base.push(bar);
        base = base.push(toolbars::hairline(c));
    }
    base = base.push(main);
    // Cerca agganciato: è un pannello come gli altri (id 21), reso da
    // `dock_body`/`bottom_panel`. Resta solo il ramo fluttuante sotto.
    if let Some((message_text, _, action)) = &state.toast {
        let c = chrome(state);
        let mut row = row![
            text(message_text.clone()).size(12).color(c.text),
            Space::new().width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if let Some(action) = action {
            let label = match **action {
                Msg::SaveRetry(..) => "Riprova",
                Msg::ExportCancel => "Annulla",
                _ => "Apri",
            };
            row = row.push(settings_button(c, label, Msg::ToastAction));
        }
        row = row.push(settings_button(c, "✕", Msg::ToastDismiss));
        base = base.push(
            container(row)
                .padding(Padding::from([4.0, 12.0]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.panel_alt)),
                    ..Default::default()
                }),
        );
    }
    // La barra Ctrl+F non sta più nella colonna: è un overlay
    // flottante trascinabile (vedi sotto, nello stack).
    if state.settings.statusbar() && !state.focus_mode {
        base = base.push(status_view(state));
    }

    let mut root = stack![base];
    // Cerca/Sostituisci staccato: sopra l'editor, sotto menu e dialoghi.
    // Da finestra staccata il corpo vive lì: niente overlay duplicato.
    if state.find_open
        && state.settings.find_floating()
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == oxi_session::PANEL_FIND)
    {
        root = root.push(find_dock::view(state));
    }
    // Strisce magnetiche sotto il flottante trascinato (il bordo
    // attivo si accende; al rilascio aggancia lì).
    if state.floating_drag.is_some() {
        root = root.push(float_snap_overlay(state));
    }
    // Pannelli flottanti generici: sopra l'editor, sotto menu e
    // dialoghi; ordine stabile per id (gli ultimi agganciati sopra
    // quelli prima non conta: coprono aree diverse o si spostano).
    let mut floating: Vec<u8> = state
        .floating_panels
        .keys()
        .copied()
        .filter(|&panel| {
            panel != oxi_session::PANEL_FIND
                && state.panels.panel_open(panel)
                && !state
                    .detached_panels
                    .values()
                    .any(|&detached| detached == panel)
        })
        .collect();
    floating.sort_unstable();
    for panel in floating {
        root = root.push(floating_panel_view(state, panel));
    }
    if state.inline_math.is_some()
        && !state.dialog_open()
        && !state.completion_open
        && state.open_top.is_none()
        && state.context_menu.is_none()
        && let Some(overlay) = inline_math::overlay(state)
    {
        root = root.push(overlay);
    }
    if (state.latex_hover.is_some() || state.lsp_hover.is_some())
        && !state.dialog_open()
        && state.open_top.is_none()
        && state.context_menu.is_none()
    {
        root = root.push(if state.latex_hover.is_some() {
            latex_tooltip_overlay(state)
        } else {
            lsp_hover_overlay(state)
        });
    }
    if state.palette_open {
        root = root.push(palette_overlay(state));
    }
    if state.tab_drag.as_ref().is_some_and(|drag| drag.moved) && state.split.is_none() {
        root = root.push(tab_edge_overlay(state));
    }
    if state.dock_drag.as_ref().is_some_and(|drag| drag.moved) {
        root = root.push(crate::dock_drop_overlay(state));
    }
    if state.goto_anything_open {
        root = root.push(goto_anything_overlay(state));
    }
    if state.goto_open {
        root = root.push(goto_overlay(state));
    }
    if state.math_preview.is_some() {
        root = root.push(math_preview_overlay(state));
    }
    if state.completion_open {
        root = root.push(completion_overlay(state));
    }
    // A-03: i dialoghi nell'ordine in cui sono stati aperti, l'ultimo
    // sopra (il selettore di «Scegli lingua…» sopra le Preferenze, un
    // dialogo aperto da un altro sopra di lui).
    for modal in state.open_modals() {
        // Il dialogo deve coprire il cursore «testo» dell'editor sotto:
        // senza interazione esplicita i widget riportano None e la
        // ricerca scende fino al canvas (freccia «I» su tutto il dialogo).
        root = root
            .push(mouse_area(state.modal_view(modal)).interaction(iced::mouse::Interaction::Idle));
    }
    if state.open_top.is_some() || state.popup.is_some() {
        root = root.push(menu_overlay(state));
    }
    root.into()
}

/// Vista di una finestra staccata: intestazione con nome e
/// riaggancio, corpo del solo pannello (`detached_dock_body`, mai
/// `view_inner`). «Riaggancia» e «✕» chiudono la finestra e
/// restituiscono il pannello al dock (`ReattachPanel`); anche la
/// chiusura OS passa da lì lato `main.rs`.
pub(crate) fn detached_panel_view(
    state: &State,
    window: iced::window::Id,
    panel: u8,
) -> Element<'_, Msg> {
    let c = chrome(state);
    let header = row![
        text(panel_name(panel)).size(12).color(c.text),
        Space::new().width(Length::Fill),
        dynamic_button(c, "Riaggancia", Msg::ReattachPanel(window)),
        dynamic_button(c, "✕", Msg::ReattachPanel(window)),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let header = container(header)
        .padding(Padding::from([4.0, 8.0]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        });
    let body = container(detached_dock_body(state, panel))
        .width(Length::Fill)
        .height(Length::Fill);
    container(column![header, body].height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Area fisica di un'area canonica: l'opzione «pannello sinistro a
/// destra» specchia Left/Right (stesso XOR di `dock_side`).
pub(crate) fn physical_area(state: &State, canonical: DockArea) -> DockArea {
    if state.settings.left_panel_on_right() {
        match canonical {
            DockArea::Left => DockArea::Right,
            DockArea::Right => DockArea::Left,
            area => area,
        }
    } else {
        canonical
    }
}

/// Pannello attivo e mostrato di un gruppo: l'attivo se aperto (e
/// ammesso tra le schede), altrimenti il primo aperto ammesso.
fn group_active_panel(state: &State, group: &DockGroup) -> Option<u8> {
    let active = group.panels.get(group.active).copied();
    let shown = |panel: &u8| {
        *panel < oxi_session::PANELS_TOTAL
            && state.panels.panel_open(*panel)
            && panel_tab_visible(state, *panel, active == Some(*panel))
    };
    active
        .filter(|panel| shown(panel))
        .or_else(|| group.panels.iter().find(|panel| shown(panel)).copied())
}

/// Splitter sul bordo interno di un'area: trascinamento via
/// `StartResizeArea(canonical)`, doppio click ripristina la misura.
fn area_splitter(state: &State, area: DockArea) -> Element<'_, Msg> {
    let lang = i18n::effective_language(&state.settings);
    let tip = i18n::translate_key(&lang, "oxipad.tooltip.splitter_resize");
    if area.vertical() {
        vertical_splitter(
            Msg::StartResizeArea(area),
            Msg::ResetPanelSize(ResizeKind::Area(area)),
            tip,
            chrome(state),
        )
    } else {
        horizontal_splitter(
            Msg::StartResizeArea(area),
            Msg::ResetPanelSize(ResizeKind::Area(area)),
            tip,
            chrome(state),
        )
    }
}

/// Composizione ad aree (step 3): Top a tutta larghezza sopra la riga
/// centrale; Left/Right ai lati tutta altezza; Bottom sotto il solo
/// centro (editor), così l'anteprima laterale arriva fino in fondo.
/// `panel_zoom` conserva la precedenza storica: prima un'area
/// laterale (a sinistra fisico, poi a destra), poi Bottom, poi Top.
fn dock_areas_main<'a>(state: &'a State, editor_area: Element<'a, Msg>) -> Element<'a, Msg> {
    if state.focus_mode {
        return editor_area;
    }
    if state.panel_zoom {
        let mut sides = [DockArea::Left, DockArea::Right];
        if physical_area(state, DockArea::Left) == DockArea::Right {
            sides.reverse();
        }
        for canonical in sides {
            if let Some(area) = dock_area_view_sized(state, canonical, Some(Length::Fill)) {
                return area;
            }
        }
        if let Some(area) = dock_area_view_sized(state, DockArea::Bottom, Some(Length::Fill)) {
            return area;
        }
        if let Some(area) = dock_area_view_sized(state, DockArea::Top, Some(Length::Fill)) {
            return area;
        }
    }
    let mut column = column![].height(Length::Fill);
    if let Some(top) = dock_area_view(state, DockArea::Top) {
        column = column.push(top).push(area_splitter(state, DockArea::Top));
    }
    let mut center = column![].height(Length::Fill);
    center = center.push(container(editor_area).height(Length::Fill));
    if let Some(bottom) = dock_area_view(state, DockArea::Bottom) {
        center = center
            .push(area_splitter(state, DockArea::Bottom))
            .push(bottom);
    }
    let mut row = row![].height(Length::Fill);
    if let Some(left) = dock_area_view(state, DockArea::Left) {
        row = row.push(left).push(area_splitter(state, DockArea::Left));
    }
    row = row.push(container(center).width(Length::Fill));
    if let Some(right) = dock_area_view(state, DockArea::Right) {
        row = row.push(area_splitter(state, DockArea::Right)).push(right);
    }
    column = column.push(container(row).height(Length::Fill));
    column.into()
}

/// Vista di un'area: i gruppi visibili impilati (colonna per
/// Left/Right, riga per Top/Bottom), ciascuno con quota
/// `FillPortion(weight.max(1))`. Nessun gruppo visibile = `None`
/// (nessuno splitter, nessuna striscia vuota). Gli splitter tra
/// gruppi sono omessi: `StartResizeArea` ridimensiona l'intera area,
/// non i pesi dei gruppi, quindi non ha qui la semantica giusta.
pub(crate) fn dock_area_view(state: &State, canonical_area: DockArea) -> Option<Element<'_, Msg>> {
    dock_area_view_sized(state, canonical_area, None)
}

fn dock_area_view_sized(
    state: &State,
    canonical_area: DockArea,
    size_override: Option<Length>,
) -> Option<Element<'_, Msg>> {
    let physical = physical_area(state, canonical_area);
    let area_state = &state.panels.dock_layout.areas[canonical_area.index()];
    let visible: Vec<&DockGroup> = area_state
        .groups
        .iter()
        .filter(|group| group_active_panel(state, group).is_some())
        .collect();
    if visible.is_empty() {
        return None;
    }
    let c = chrome(state);
    let children: Vec<Element<'_, Msg>> = visible
        .iter()
        .map(|group| {
            let view = dock_group_view(state, canonical_area, physical, group);
            if canonical_area.vertical() {
                container(view)
                    .height(Length::FillPortion(group.weight.max(1)))
                    .into()
            } else {
                container(view)
                    .width(Length::FillPortion(group.weight.max(1)))
                    .into()
            }
        })
        .collect();
    let stack: Element<'_, Msg> = if canonical_area.vertical() {
        iced::widget::Column::with_children(children)
            .spacing(2)
            .height(Length::Fill)
            .into()
    } else {
        iced::widget::Row::with_children(children)
            .spacing(2)
            .width(Length::Fill)
            .into()
    };
    let size = Length::Fixed(f32::from(area_state.size_or(canonical_area)));
    let (width, height) = if canonical_area.vertical() {
        (size_override.unwrap_or(size), Length::Fill)
    } else {
        (Length::Fill, size_override.unwrap_or(size))
    };
    Some(
        container(stack)
            .width(width)
            .height(height)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into(),
    )
}

/// Barra del titolo storica di un dock laterale (0..=11): nome, frecce
/// ▲▼◀▶, ×, menu contestuale e inizio trascinamento. `right` è il
/// lato fisico su cui il titolo è reso. (La stessa sequenza resta
/// inline in `dock_column`, percorso legacy.)
fn dock_title(state: &State, dock: usize, _right: bool) -> Element<'_, Msg> {
    let c = chrome(state);
    let close = mouse_area(
        container(text("×").size(13).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
    )
    .on_press(Msg::CloseDock(dock));
    let mirrored = state.settings.left_panel_on_right();
    let move_button = |glyph: &'static str, message: Msg| -> Element<'static, Msg> {
        mouse_area(
            container(text(glyph).size(10).color(c.text_dim)).padding(Padding::from([2.0, 4.0])),
        )
        .on_press(message)
        .into()
    };
    let dragging = state
        .dock_drag
        .as_ref()
        .is_some_and(|drag| drag.panel == dock as u8);
    let mut popup_items: Vec<PopupItem> = vec![
        PopupItem::Item(
            "Sposta a sinistra".to_string(),
            Msg::DockMoveTo(dock as u8, DockArea::Left, false),
        ),
        PopupItem::Item(
            "Sposta a destra".to_string(),
            Msg::DockMoveTo(dock as u8, DockArea::Right, false),
        ),
        PopupItem::Item(
            "Sposta in alto".to_string(),
            Msg::DockMoveTo(dock as u8, DockArea::Top, false),
        ),
        PopupItem::Item(
            "Sposta in basso".to_string(),
            Msg::DockMoveTo(dock as u8, DockArea::Bottom, false),
        ),
        PopupItem::Sep,
        PopupItem::Item("Sposta su".to_string(), Msg::DockMove(dock, -1)),
        PopupItem::Item("Sposta giù".to_string(), Msg::DockMove(dock, 1)),
    ];
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == dock as u8)
    {
        popup_items.push(PopupItem::Sep);
        popup_items.push(PopupItem::Item(
            "Stacca in finestra".to_string(),
            Msg::DetachPanel(dock as u8),
        ));
        popup_items.push(PopupItem::Item(
            if state.floating_panels.contains_key(&(dock as u8)) {
                "Aggancia nel dock"
            } else {
                "Flottante"
            }
            .to_string(),
            Msg::FloatPanel(dock as u8),
        ));
    }
    popup_items.push(PopupItem::Sep);
    popup_items.push(PopupItem::Item("Chiudi".to_string(), Msg::CloseDock(dock)));
    mouse_area(
        container(
            row![
                text(menu::LEFT_TABS[dock]).size(12).color(c.text),
                Space::new().width(Length::Fill),
                move_button("▲", Msg::DockMove(dock, -1)),
                move_button("▼", Msg::DockMove(dock, 1)),
                move_button("◀", Msg::DockSide(dock, mirrored)),
                move_button("▶", Msg::DockSide(dock, !mirrored)),
                close,
            ]
            .align_y(iced::alignment::Vertical::Center),
        )
        .padding(Padding::from([2.0, 8.0]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(if dragging {
                c.tab_active
            } else {
                c.bar
            })),
            ..Default::default()
        }),
    )
    .on_press(Msg::DockDragStart(dock as u8))
    .on_right_press(Msg::PopupOpen(popup_items))
    .into()
}

/// Vista di un gruppo: con un solo pannello aperto mostra la storica
/// barra del titolo; con più pannelli aperti una striscia di schede
/// (solo aperti, REST/LT/PQ condizionati come oggi) sopra il corpo
/// del pannello attivo. Schede e corpo registrano la destinazione
/// del trascinamento (`DockDragHover`, step 5).
pub(crate) fn dock_group_view<'a>(
    state: &'a State,
    _canonical_area: DockArea,
    physical_area: DockArea,
    group: &'a DockGroup,
) -> Element<'a, Msg> {
    let c = chrome(state);
    let Some(active_panel) = group_active_panel(state, group) else {
        return Space::new().into();
    };
    let visible: Vec<u8> = group
        .panels
        .iter()
        .copied()
        .filter(|panel| {
            *panel < oxi_session::PANELS_TOTAL
                && state.panels.panel_open(*panel)
                && panel_tab_visible(state, *panel, *panel == active_panel)
        })
        .collect();
    let body: Element<'_, Msg> =
        mouse_area(container(dock_body(state, active_panel)).height(Length::Fill))
            .on_enter(Msg::DockDragHover(DockDropTarget::Group {
                group: group.id,
            }))
            .into();
    if visible.len() <= 1 {
        let title: Element<'_, Msg> = if active_panel < 12 {
            dock_title(
                state,
                usize::from(active_panel),
                matches!(physical_area, DockArea::Right),
            )
        } else {
            // Anteprima e pannelli inferiori: titolo semplice (nome +
            // chiudi), come le intestazioni di `right_panel`/`bottom_panel`.
            let dragging = state
                .dock_drag
                .as_ref()
                .is_some_and(|drag| drag.panel == active_panel);
            let close = mouse_area(
                container(text("×").size(13).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
            )
            .on_press(Msg::CloseDock(usize::from(active_panel)));
            let mut popup_items: Vec<PopupItem> = vec![
                PopupItem::Item(
                    "Sposta a sinistra".to_string(),
                    Msg::DockMoveTo(active_panel, DockArea::Left, false),
                ),
                PopupItem::Item(
                    "Sposta a destra".to_string(),
                    Msg::DockMoveTo(active_panel, DockArea::Right, false),
                ),
                PopupItem::Item(
                    "Sposta in alto".to_string(),
                    Msg::DockMoveTo(active_panel, DockArea::Top, false),
                ),
                PopupItem::Item(
                    "Sposta in basso".to_string(),
                    Msg::DockMoveTo(active_panel, DockArea::Bottom, false),
                ),
            ];
            if !state
                .detached_panels
                .values()
                .any(|&detached| detached == active_panel)
            {
                popup_items.push(PopupItem::Sep);
                popup_items.push(PopupItem::Item(
                    "Stacca in finestra".to_string(),
                    Msg::DetachPanel(active_panel),
                ));
                if active_panel != oxi_session::PANEL_FIND {
                    popup_items.push(PopupItem::Item(
                        if state.floating_panels.contains_key(&active_panel) {
                            "Aggancia nel dock"
                        } else {
                            "Flottante"
                        }
                        .to_string(),
                        Msg::FloatPanel(active_panel),
                    ));
                }
            }
            popup_items.push(PopupItem::Sep);
            popup_items.push(PopupItem::Item(
                "Chiudi".to_string(),
                Msg::CloseDock(usize::from(active_panel)),
            ));
            mouse_area(
                container(
                    row![
                        text(panel_name(active_panel)).size(12).color(c.text),
                        Space::new().width(Length::Fill),
                        close,
                    ]
                    .align_y(iced::alignment::Vertical::Center),
                )
                .padding(Padding::from([2.0, 8.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if dragging {
                        c.tab_active
                    } else {
                        c.bar
                    })),
                    ..Default::default()
                }),
            )
            .on_press(Msg::DockDragStart(active_panel))
            .on_right_press(Msg::PopupOpen(popup_items))
            .into()
        };
        column![title, body].height(Length::Fill).into()
    } else {
        let mut strip = row![].spacing(1);
        for panel in visible {
            let index = group
                .panels
                .iter()
                .position(|entry| *entry == panel)
                .unwrap_or(usize::MAX);
            let mut tab_popup_items: Vec<PopupItem> = vec![
                PopupItem::Item(
                    "Sposta a sinistra".to_string(),
                    Msg::DockMoveTo(panel, DockArea::Left, false),
                ),
                PopupItem::Item(
                    "Sposta a destra".to_string(),
                    Msg::DockMoveTo(panel, DockArea::Right, false),
                ),
                PopupItem::Item(
                    "Sposta in alto".to_string(),
                    Msg::DockMoveTo(panel, DockArea::Top, false),
                ),
                PopupItem::Item(
                    "Sposta in basso".to_string(),
                    Msg::DockMoveTo(panel, DockArea::Bottom, false),
                ),
            ];
            if !state
                .detached_panels
                .values()
                .any(|&detached| detached == panel)
            {
                tab_popup_items.push(PopupItem::Sep);
                tab_popup_items.push(PopupItem::Item(
                    "Stacca in finestra".to_string(),
                    Msg::DetachPanel(panel),
                ));
                if panel != oxi_session::PANEL_FIND {
                    tab_popup_items.push(PopupItem::Item(
                        if state.floating_panels.contains_key(&panel) {
                            "Aggancia nel dock"
                        } else {
                            "Flottante"
                        }
                        .to_string(),
                        Msg::FloatPanel(panel),
                    ));
                }
            }
            tab_popup_items.push(PopupItem::Sep);
            tab_popup_items.push(PopupItem::Item(
                "Chiudi".to_string(),
                Msg::CloseDock(usize::from(panel)),
            ));
            let tab = mouse_area(panel_tab(
                panel_name(panel),
                panel == active_panel,
                Msg::DockActivate(panel),
                c,
            ))
            .on_enter(Msg::DockDragHover(DockDropTarget::Tab {
                group: group.id,
                index,
            }))
            .on_right_press(Msg::PopupOpen(tab_popup_items));
            strip = strip.push(tab);
        }
        strip = strip.push(Space::new().width(Length::Fill)).push(panel_tab(
            "×",
            false,
            Msg::CloseDock(usize::from(active_panel)),
            c,
        ));
        column![strip, body].height(Length::Fill).into()
    }
}

pub(crate) fn panel_tab(
    label: &'static str,
    active: bool,
    message: Msg,
    c: Chrome,
) -> Element<'static, Msg> {
    let background = if active {
        Background::Color(c.tab_active)
    } else {
        Background::Color(c.bar)
    };
    mouse_area(
        container(text(label).size(12))
            .padding(Padding::from([5.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(background),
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
            }),
    )
    .on_press(message)
    .into()
}

/// Righe necessarie alle schede del pannello sinistro: con la larghezza
/// iniziale (240 px) una sola riga sborda sopra la scheda dell'editor e
/// nasconde la ×; le schede vanno quindi a capo.
/// Dimensioni (numero di linguette) di ogni riga dell'intestazione
/// del pannello laterale, bilanciate: disabilitando delle voci le
/// rimanenti si riallineano invece di restare sparse su più righe.
/// Il lato su cui compare un dock (l'opzione «a destra» li specchia).
pub(crate) fn dock_side(state: &State, dock: usize) -> bool {
    state.panels.dock_on_right(dock) != state.settings.left_panel_on_right()
}

/// C'è almeno un dock aperto su quel lato.
pub(crate) fn docks_on(state: &State, right: bool) -> bool {
    (0..menu::LEFT_TABS.len())
        .any(|dock| state.panels.dock_open(dock) && dock_side(state, dock) == right)
}

/// Apre un dock e ne aggiorna il contenuto.
pub(crate) fn open_dock(state: &mut State, dock: usize) -> Task<Msg> {
    let dock = dock.min(menu::LEFT_TABS.len() - 1);
    state.focus_mode = false;
    state.panels.set_dock(dock, true);
    state.set_editor_keyboard(true);
    match dock {
        0 => {
            state.refresh_file_browser();
            state.refresh_project_includes();
        }
        1 => {
            if let Some(tab) = state.active() {
                state.outline_cache.remove(&tab);
            }
            state.refresh_outline();
        }
        6 => return update(state, Msg::GitRefresh),
        8 => {
            // 16 byte con la resa ASCII: la colonna si allarga se stretta,
            // senza superare metà finestra.
            let wanted = hex_view::DOCK_WIDTH.min((state.window_size.0 * 0.5) as u16);
            let width = if state.panels.dock_on_right(8) {
                &mut state.panels.docks_right_width
            } else {
                &mut state.panels.left_width
            };
            *width = (*width).max(wanted);
            hex_view::load_current(state);
        }
        11 => {
            let wanted = ftp_panel::DOCK_WIDTH.min((state.window_size.0 * 0.4) as u16);
            let width = if state.panels.dock_on_right(11) {
                &mut state.panels.docks_right_width
            } else {
                &mut state.panels.left_width
            };
            *width = (*width).max(wanted);
        }
        10 => {
            let wanted = ai_panel::DOCK_WIDTH.min((state.window_size.0 * 0.4) as u16);
            let width = if state.panels.dock_on_right(10) {
                &mut state.panels.docks_right_width
            } else {
                &mut state.panels.left_width
            };
            *width = (*width).max(wanted);
        }
        9 => {
            let wanted = web_search::DOCK_WIDTH.min((state.window_size.0 * 0.4) as u16);
            let width = if state.panels.dock_on_right(9) {
                &mut state.panels.docks_right_width
            } else {
                &mut state.panels.left_width
            };
            *width = (*width).max(wanted);
        }
        _ => {}
    }
    Task::none()
}

/// I dock aperti su un lato, impilati, ciascuno con il suo titolo.
pub(crate) fn dock_column(state: &State, right: bool, width: Length) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut column = column![].spacing(2);
    for dock in state.settings.dock_order() {
        if !state.panels.dock_open(dock) || dock_side(state, dock) != right {
            continue;
        }
        // Pannello staccato: sta nella sua finestra, non duplicato qui.
        if state
            .detached_panels
            .values()
            .any(|&detached| detached == dock as u8)
        {
            continue;
        }
        let close = mouse_area(
            container(text("×").size(13).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
        )
        .on_press(Msg::CloseDock(dock));
        let mirrored = state.settings.left_panel_on_right();
        // Frecce sempre visibili: spostamento immediato senza tasto destro.
        let move_button = |glyph: &'static str, message: Msg| -> Element<'static, Msg> {
            mouse_area(
                container(text(glyph).size(10).color(c.text_dim))
                    .padding(Padding::from([2.0, 4.0])),
            )
            .on_press(message)
            .into()
        };
        // Tasto destro sul titolo: sposta o chiudi; trascinamento col mouse.
        let dragging = state
            .dock_drag
            .as_ref()
            .is_some_and(|drag| drag.panel == dock as u8);
        let title = mouse_area(
            container(
                row![
                    text(menu::LEFT_TABS[dock]).size(12).color(c.text),
                    Space::new().width(Length::Fill),
                    move_button("▲", Msg::DockMove(dock, -1)),
                    move_button("▼", Msg::DockMove(dock, 1)),
                    move_button("◀", Msg::DockSide(dock, mirrored)),
                    move_button("▶", Msg::DockSide(dock, !mirrored)),
                    close,
                ]
                .align_y(iced::alignment::Vertical::Center),
            )
            .padding(Padding::from([2.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if dragging {
                    c.tab_active
                } else {
                    c.bar
                })),
                ..Default::default()
            }),
        )
        .on_press(Msg::DockDragStart(dock as u8))
        .on_right_press(Msg::PopupOpen(vec![
            PopupItem::Item(
                if right {
                    "Sposta a sinistra"
                } else {
                    "Sposta a destra"
                }
                .to_string(),
                Msg::DockSide(dock, !right != mirrored),
            ),
            PopupItem::Sep,
            PopupItem::Item("Sposta su".to_string(), Msg::DockMove(dock, -1)),
            PopupItem::Item("Sposta giù".to_string(), Msg::DockMove(dock, 1)),
            PopupItem::Sep,
            PopupItem::Item(
                "Stacca in finestra".to_string(),
                Msg::DetachPanel(dock as u8),
            ),
            PopupItem::Item(
                if state.floating_panels.contains_key(&(dock as u8)) {
                    "Aggancia nel dock"
                } else {
                    "Flottante"
                }
                .to_string(),
                Msg::FloatPanel(dock as u8),
            ),
            PopupItem::Sep,
            PopupItem::Item("Chiudi".to_string(), Msg::CloseDock(dock)),
        ]));
        // Flottante: il corpo sta nell'overlay, qui resta vuoto.
        let body: Element<'_, Msg> = if state.floating_panels.contains_key(&(dock as u8)) {
            Space::new().into()
        } else {
            match dock {
                1 => outline_view(state),
                2 => plugins_view(state),
                3 => search_view(state),
                4 => project::view(state),
                5 => include_list::view(state),
                7 => json_xml::view(state),
                8 => hex_view::view(state),
                9 => web_search::view(state),
                10 => ai_panel::view(state),
                11 => ftp_panel::view(state),
                6 => git_panel::view(state),
                _ => file_browser::view(state),
            }
        };
        column = column.push(
            container(column![title, body].height(Length::Fill)).height(Length::FillPortion(1)),
        );
    }
    container(column.height(Length::Fill))
        .width(width)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
