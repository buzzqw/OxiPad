//! Disposizione della finestra: `view`, divisori, pagina di benvenuto, pannelli agganciati.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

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
    // Scanalatura sottile stile Qt (area di presa 9 px, linea 2 px).
    let groove =
        container(Space::new().width(Length::Fixed(2.0)).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }
        });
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
    let groove =
        container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }
        });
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
        text("L'editor di testo e LaTeX ispirato a NotePadPQ, interamente in Rust.")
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
        text("Le impostazioni di NotePadPQ 2.x trovate sul disco vengono importate automaticamente all'avvio.")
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
    let splitter_docks = vertical_splitter(
        Msg::StartResizeDocks,
        Msg::ResetPanelSize(ResizeKind::Docks),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_left = vertical_splitter(
        Msg::StartResizeLeft,
        Msg::ResetPanelSize(ResizeKind::Left),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_bottom = horizontal_splitter(
        Msg::StartResizeBottom,
        Msg::ResetPanelSize(ResizeKind::Bottom),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_right = vertical_splitter(
        Msg::StartResizeRight,
        Msg::ResetPanelSize(ResizeKind::Right),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_preview_left = vertical_splitter(
        Msg::StartResizePreviewLeft,
        Msg::ResetPanelSize(ResizeKind::PreviewLeft),
        tip.clone(),
        splitter_chrome,
    );
    let splitter_preview_bottom = horizontal_splitter(
        Msg::StartResizePreviewBottom,
        Msg::ResetPanelSize(ResizeKind::PreviewBottom),
        tip.clone(),
        splitter_chrome,
    );
    let preview_pos = state.settings.preview_position();
    let main: Element<'_, Msg> = if state.panels.right_open && !state.focus_mode {
        match preview_pos.as_str() {
            "bottom" => column![
                container(editor_area).height(Length::Fill),
                splitter_preview_bottom,
                right_panel(state, true),
            ]
            .height(Length::Fill)
            .into(),
            "left" => row![
                right_panel(state, false),
                splitter_preview_left,
                container(editor_area).width(Length::Fill),
            ]
            .height(Length::Fill)
            .into(),
            _ => row![
                container(editor_area).width(Length::Fill),
                splitter_right,
                right_panel(state, false),
            ]
            .height(Length::Fill)
            .into(),
        }
    } else {
        editor_area
    };
    let zoomed_left = state.panel_zoom && state.panels.docks_open != 0 && !state.focus_mode;
    let zoomed_bottom =
        state.panel_zoom && !zoomed_left && state.panels.bottom_open && !state.focus_mode;
    let main: Element<'_, Msg> = if zoomed_left {
        dock_column(state, docks_on(state, false), Length::Fill)
    } else if zoomed_bottom {
        bottom_panel(state)
    } else {
        main
    };
    let main: Element<'_, Msg> = if !zoomed_left && !zoomed_bottom && !state.focus_mode {
        let mut columns = row![].height(Length::Fill);
        if docks_on(state, false) {
            columns = columns
                .push(dock_column(
                    state,
                    false,
                    Length::Fixed(f32::from(state.panels.left_width.max(160))),
                ))
                .push(splitter_left);
        }
        columns = columns.push(container(main).width(Length::Fill));
        if docks_on(state, true) {
            columns = columns.push(splitter_docks).push(dock_column(
                state,
                true,
                Length::Fixed(f32::from(state.panels.docks_right_width.max(160))),
            ));
        }
        columns.into()
    } else {
        main
    };
    let main: Element<'_, Msg> =
        if !zoomed_left && !zoomed_bottom && state.panels.bottom_open && !state.focus_mode {
            column![
                container(main).height(Length::Fill),
                splitter_bottom,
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
    if state.find_open && !state.settings.find_floating() {
        base = base
            .push(horizontal_splitter(
                Msg::StartResizeFind,
                Msg::ResetPanelSize(ResizeKind::Find),
                tip.clone(),
                splitter_chrome,
            ))
            .push(find_dock::view(state));
    }
    if let Some((message_text, _, action)) = &state.toast {
        let c = chrome(state);
        let mut row = row![
            text(message_text.clone()).size(12).color(c.text),
            Space::new().width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if action.is_some() {
            row = row.push(settings_button(c, "Apri", Msg::ToastAction));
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
    if state.incremental.is_some() {
        base = base.push(incremental::view(state));
    }
    if state.settings.statusbar() && !state.focus_mode {
        base = base.push(status_view(state));
    }

    let mut root = stack![base];
    // Cerca/Sostituisci staccato: sopra l'editor, sotto menu e dialoghi.
    if state.find_open && state.settings.find_floating() {
        root = root.push(find_dock::view(state));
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
    if state.latex_hover.is_some()
        && !state.dialog_open()
        && state.open_top.is_none()
        && state.context_menu.is_none()
    {
        root = root.push(latex_tooltip_overlay(state));
    }
    if state.palette_open {
        root = root.push(palette_overlay(state));
    }
    if state.tab_drag.as_ref().is_some_and(|drag| drag.moved) && state.split.is_none() {
        root = root.push(tab_edge_overlay(state));
    }
    if state.goto_anything_open {
        root = root.push(goto_anything_overlay(state));
    }
    if state.goto_open {
        root = root.push(goto_overlay(state));
    }
    if state.sort_dialog {
        root = root.push(sort_dialog_overlay(state));
    }
    if state.prompt.is_some() {
        root = root.push(prompt_overlay(state));
    }
    if state.crypto.is_some() {
        root = root.push(crypto_overlay(state));
    }
    if state.help.is_some() {
        root = root.push(help_overlay(state));
    }
    if state.info.is_some() {
        root = root.push(info_overlay(state));
    }
    if state.settings_open {
        root = root.push(settings_overlay(state));
    }
    // Il chooser deve stare sopra le Preferenze: "Scegli lingua…"
    // lo apriva dietro il pannello impostazioni (invisibile).
    if state.chooser.is_some() {
        root = root.push(chooser_overlay(state));
    }
    if state.color_picker.is_some() {
        root = root.push(color_picker_overlay(state));
    }
    if state.regex_tester.is_some() {
        root = root.push(regex_tester_overlay(state));
    }
    if state.csv_ask.is_some() {
        root = root.push(sheet_tab::csv_overlay(state));
    }
    if state.ftp_profile.is_some() {
        root = root.push(ftp_panel::profile_overlay(state));
    }
    if state.rest.dialog.is_some() {
        root = root.push(rest_panel::dialog_overlay(state));
    }
    if state.bib_editor.is_some() {
        root = root.push(bib_editor::overlay(state));
    }
    if state.db_dialog.is_some() {
        root = root.push(db_tab::dialog_overlay(state));
    }
    if state.ai_settings.is_some() {
        root = root.push(ai_panel::settings_overlay(state));
    }
    if state.web_search_settings.is_some() {
        root = root.push(web_search::settings_overlay(state));
    }
    if state.plugin_manager.is_some() {
        root = root.push(plugin_manager::overlay(state));
    }
    if state.number_converter.is_some() {
        root = root.push(number_converter_overlay(state));
    }
    if state.lorem.is_some() {
        root = root.push(lorem_overlay(state));
    }
    if state.text_converter.is_some() {
        root = root.push(text_converter_overlay(state));
    }
    if state.column_stats.is_some() {
        root = root.push(column_stats_overlay(state));
    }
    if state.compare.is_some() {
        root = root.push(compare_view::overlay(state));
    }
    if state.keybinding.is_some() {
        root = root.push(keybinding_overlay(state));
    }
    if state.refcheck_open {
        root = root.push(refcheck_overlay(state));
    }
    if state.ai_open {
        root = root.push(ai_overlay(state));
    }
    if state.lt_open {
        root = root.push(languagetool_overlay(state));
    }
    if state.fmt_open {
        root = root.push(formatter_overlay(state));
    }
    if state.th_editor_open {
        root = root.push(theme_editor_overlay(state));
    }
    if state.profiles_ui.is_some() {
        root = root.push(profiles_overlay(state));
    }
    if state.math_preview.is_some() {
        root = root.push(math_preview_overlay(state));
    }
    if state.table_dialog.is_some() {
        root = root.push(table_editor_overlay(state));
    }
    if state.git_commit.is_some() {
        root = root.push(git_panel::commit_overlay(state));
    }
    if state.build_ai.is_some() {
        root = root.push(build_panel::ai_overlay(state));
    }
    if state.git_credentials.is_some() {
        root = root.push(git_panel::credentials_overlay(state));
    }
    if state.git_discard.is_some() {
        root = root.push(git_panel::discard_overlay(state));
    }
    if state.toolbar_dialog.is_some() {
        root = root.push(customize_toolbar::overlay(state));
    }
    if state.pending_plugin.is_some() {
        root = root.push(password_overlay(state));
    }
    if state.completion_open {
        root = root.push(completion_overlay(state));
    }
    if state.pending_spreadsheet_save.is_some() {
        root = root.push(spreadsheet_save_overlay(state));
    }
    if state.pending_odt_save.is_some() {
        root = root.push(odt_save_overlay(state));
    }
    if state.pending_quit || state.pending_window_close.is_some() {
        root = root.push(window_close_overlay(
            chrome(state),
            state.settings.is_dark(),
        ));
    }
    if state.confirm_replace {
        root = root.push(replace_overlay(state));
    }
    if state.confirm_close.is_some() {
        root = root.push(confirm_overlay(chrome(state), state.settings.is_dark()));
    }
    if state.confirm_reload {
        root = root.push(reload_overlay(chrome(state), state.settings.is_dark()));
    }
    if state.spell_review.is_some() {
        root = root.push(spell::overlay(state));
    }
    if state.column_dialog.is_some() {
        root = root.push(column_dialog::overlay(state));
    }
    if state.bar_dialog.is_some() {
        root = root.push(bar_dialogs::overlay(state));
    }
    if state.print.is_some() {
        root = root.push(print::overlay(state));
    }
    if state.history.is_some() {
        root = root.push(local_history::view(state));
    }
    if state.open_top.is_some() || state.popup.is_some() {
        root = root.push(menu_overlay(state));
    }
    root.into()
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
    for dock in 0..menu::LEFT_TABS.len() {
        if !state.panels.dock_open(dock) || dock_side(state, dock) != right {
            continue;
        }
        let close = mouse_area(
            container(text("×").size(13).color(c.text_dim)).padding(Padding::from([2.0, 8.0])),
        )
        .on_press(Msg::CloseDock(dock));
        // Tasto destro sul titolo: sposta o chiudi (in Qt si trascina).
        let mirrored = state.settings.left_panel_on_right();
        let title = mouse_area(
            container(
                row![
                    text(menu::LEFT_TABS[dock]).size(12).color(c.text),
                    Space::new().width(Length::Fill),
                    close,
                ]
                .align_y(iced::alignment::Vertical::Center),
            )
            .padding(Padding::from([2.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                ..Default::default()
            }),
        )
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
            PopupItem::Item("Chiudi".to_string(), Msg::CloseDock(dock)),
        ]));
        let body: Element<'_, Msg> = match dock {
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
