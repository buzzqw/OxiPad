//! Pannelli laterali e in basso: struttura, plugin, ricerca, foglio di calcolo, diagnostica.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Barra di navigazione (breadcrumbs): file corrente e catena di sezioni
/// dell'outline che contiene il cursore; click su un segmento salta lì.
pub(crate) fn breadcrumb_view(state: &State) -> Option<Element<'_, Msg>> {
    if !state.settings.breadcrumbs_enabled() || state.focus_mode {
        return None;
    }
    let tab = state.active()?;
    let editor = state.documents.get(&tab)?;
    let items = &state.outline_cache.get(&tab)?.items;
    if items.is_empty() {
        return None;
    }
    let (cursor_line, _) = editor.cursor_position();
    let mut chain: Vec<usize> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if item.line > cursor_line {
            break;
        }
        while chain.last().is_some_and(|&i| items[i].level >= item.level) {
            chain.pop();
        }
        chain.push(index);
    }
    let c = chrome(state);
    let mut row = row![].spacing(4).align_y(iced::Alignment::Center);
    if let Some(path) = active_path(state) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        row = row.push(text(name).size(11).color(c.text_dim));
    }
    for &index in &chain {
        row = row.push(text("›").size(11).color(c.text_dim)).push(
            iced::widget::button(
                container(text(items[index].name.clone()).size(11).color(c.text))
                    .padding(Padding::from([1.0, 4.0])),
            )
            .on_press(Msg::OutlineJumpTo(index))
            .padding(0)
            .style(list_row_style(c, false, None)),
        );
    }
    Some(
        container(row)
            .padding(Padding::from([2.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                ..Default::default()
            })
            .into(),
    )
}

/// Albero della struttura LaTeX nell'anteprima senza PDF.
/// Altezza fissa di una riga della struttura: permette di costruire solo
/// le righe visibili (un documento da 1 MB ne ha migliaia, e costruirle
/// tutte costava ~5 ms per vista, due viste per tasto).
const STRUCTURE_ROW_H: f32 = 20.0;

pub(crate) fn latex_structure_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let Some(cache) = state.active().and_then(|tab| state.outline_cache.get(&tab)) else {
        return text("Struttura in aggiornamento...")
            .size(11)
            .color(c.text_dim)
            .into();
    };
    if cache.structure.is_empty() {
        return text("Nessuna sezione, etichetta, figura o tabella")
            .size(11)
            .color(c.text_dim)
            .into();
    }
    // Solo la finestra visibile (più una riga di margine) diventa widget;
    // sopra e sotto, spazi della stessa altezza: lo scroll resta identico.
    let (scroll, view_h) = state.structure_scroll;
    let total = cache.structure.len();
    let first = ((scroll / STRUCTURE_ROW_H).floor().max(0.0) as usize).min(total);
    let shown = ((view_h.max(600.0) / STRUCTURE_ROW_H).ceil() as usize + 2).min(total - first);
    let mut list =
        column![Space::new().height(Length::Fixed(first as f32 * STRUCTURE_ROW_H))].spacing(0);
    for row in &cache.structure[first..first + shown] {
        let (size, color) = match row.kind {
            latex_structure::Kind::File | latex_structure::Kind::Section => (12, c.text),
            _ => (11, c.text_dim),
        };
        let label = container(text(row.text.clone()).size(size).color(color))
            .padding(Padding::from([0.0, 6.0 + f32::from(row.depth) * 14.0]))
            .height(Length::Fixed(STRUCTURE_ROW_H))
            .align_y(iced::Alignment::Center)
            .width(Length::Fill);
        list = list.push(match &row.target {
            Some((path, line)) => {
                let tip = format!("Riga {}", line + 1);
                let element: Element<'_, Msg> = iced::widget::tooltip(
                    list_row_button(c, label, false, None, Msg::OutlineGoto(path.clone(), *line)),
                    menu_view::tooltip_box(&tip, c.panel_alt, c.border, c.text),
                    iced::widget::tooltip::Position::Bottom,
                )
                .delay(std::time::Duration::from_millis(500))
                .into();
                element
            }
            None => label.into(),
        });
    }
    list = list.push(Space::new().height(Length::Fixed(
        (total - first - shown) as f32 * STRUCTURE_ROW_H,
    )));
    scrollable(list)
        .on_scroll(|viewport| {
            Msg::StructureScroll(viewport.absolute_offset().y, viewport.bounds().height)
        })
        .height(Length::Fill)
        .into()
}

pub(crate) fn outline_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let cache = state.active().and_then(|tab| state.outline_cache.get(&tab));
    let items = cache.map(|cache| cache.items.as_slice()).unwrap_or(&[]);
    let grouped = cache.is_some_and(|cache| cache.grouped);
    let active = active_path(state);
    let symbols: Vec<outline::Symbol> = items
        .iter()
        .map(|item| {
            let other = active
                .as_ref()
                .filter(|path| !item.file.as_os_str().is_empty() && **path != item.file)
                .and_then(|_| item.file.file_name())
                .map_or_else(String::new, |name| format!("{}: ", name.to_string_lossy()));
            outline::Symbol {
                level: item.level,
                kind: item.kind.clone(),
                label: format!("{other}{}  ({})", item.name, item.line + 1),
            }
        })
        .collect();
    // Preselezione alla Zed: evidenzia la voce che contiene il cursore.
    let cursor_line = state
        .active_editor()
        .map(|editor| editor.cursor_position().0)
        .unwrap_or(0);
    let current = items.iter().rposition(|item| item.line <= cursor_line);
    let mut list = column![].spacing(0);
    for row in outline::rows(
        &symbols,
        grouped,
        &state.outline_filter,
        state.outline_sorted,
    ) {
        let indent = f32::from(row.depth) * 10.0;
        let Some(index) = row.index else {
            list = list.push(
                container(text(row.text).size(11).color(c.text_dim))
                    .padding(Padding::from([3.0, 8.0 + indent]))
                    .width(Length::Fill),
            );
            continue;
        };
        let item = &items[index];
        let drag = state.outline_drag.as_ref();
        let is_target = drag.is_some_and(|d| d.target == Some(index) && d.src != index);
        let is_source = drag.is_some_and(|d| d.src == index) || current == Some(index);
        if is_target {
            list = list.push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(
                    move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x30, 0x8c, 0xc6))),
                        ..Default::default()
                    },
                ),
            );
        }
        list = list.push(
            iced::widget::tooltip(
                mouse_area(
                    container(text(row.text).size(12).width(Length::Fill))
                        .padding(Padding::from([3.0, 8.0 + indent]))
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: is_source.then_some(Background::Color(c.panel_alt)),
                            ..Default::default()
                        }),
                )
                .on_press(Msg::OutlineDragStart(index))
                .on_right_press(Msg::PopupOpen(vec![
                    PopupItem::Item("Vai alla riga".to_string(), Msg::OutlineJumpTo(index)),
                    PopupItem::Item("Copia nome".to_string(), Msg::CopyText(item.name.clone())),
                    PopupItem::Item("Aggiorna struttura".to_string(), Msg::OutlineRefresh),
                ]))
                .on_enter(Msg::OutlineDragHover(index))
                .interaction(iced::mouse::Interaction::Pointer),
                menu_view::tooltip_box(
                    &outline::kind_label(&item.kind),
                    c.panel_alt,
                    c.border,
                    c.text,
                ),
                iced::widget::tooltip::Position::Bottom,
            )
            .delay(std::time::Duration::from_millis(500)),
        );
    }
    if items.is_empty() {
        list = list.push(
            container(text("Nessuna funzione trovata").size(11)).padding(Padding::from([6.0, 8.0])),
        );
    }
    let filter = text_input("Filtra funzioni…", &state.outline_filter)
        .on_input(Msg::OutlineFilter)
        .style(qt_line_edit_style(c))
        .size(12)
        .padding(Padding::from([3.0, 8.0]));
    let top = row![
        filter,
        dynamic_button(
            c,
            if state.outline_sorted { "1↓" } else { "A↓" },
            Msg::OutlineSort
        ),
        dynamic_button(c, "↻", Msg::OutlineRefresh),
    ]
    .spacing(4)
    .padding(4)
    .align_y(iced::Alignment::Center);
    let extension = active
        .as_ref()
        .and_then(|path| path.extension())
        .map_or_else(String::new, |ext| format!(".{}", ext.to_string_lossy()));
    let info = text(format!("{} simboli trovati  {extension}", items.len()))
        .size(11)
        .color(c.text_dim);
    column![
        top,
        scrollable(list).height(Length::Fill),
        container(info).padding(Padding::from([2.0, 8.0])),
    ]
    .height(Length::Fill)
    .into()
}

/// Righe dei pannelli dichiarativi di un plugin (widgets, non pixel).
pub(crate) fn plugin_panel_rows<'a>(
    state: &'a State,
    plugin_id: &'a str,
    manifest: &'a oxi_plugin::Manifest,
    c: Chrome,
) -> Vec<Element<'a, Msg>> {
    let mut rows = Vec::new();
    for panel in &manifest.panels {
        rows.push(
            container(text(panel.title.clone()).size(12).color(c.text))
                .padding(Padding::from([4.0, 8.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.bar)),
                    ..Default::default()
                })
                .into(),
        );
        for widget in &panel.widgets {
            match widget {
                oxi_plugin::PanelWidget::Label { text: label_text } => {
                    rows.push(
                        container(text(label_text.clone()).size(11).color(c.text_dim))
                            .padding(Padding::from([2.0, 8.0]))
                            .width(Length::Fill)
                            .into(),
                    );
                }
                oxi_plugin::PanelWidget::Input { id, placeholder } => {
                    let key = (plugin_id.to_string(), panel.id.clone(), id.clone());
                    // I campi collegati a un'impostazione (Database,
                    // algoritmo Cifra/Decifra) partono dal valore salvato
                    // finché l'utente non digita nel campo.
                    let saved;
                    let value = match state.plugin_panel_inputs.get(&key) {
                        Some(value) => value.as_str(),
                        None => {
                            saved = if plugin_id == "oxipad.db" && id == "database" {
                                state.settings.database_path()
                            } else if plugin_id == "oxipad.encrypt"
                                && panel.id == "encrypt"
                                && id == "algorithm"
                            {
                                state.settings.encrypt_algorithm().to_string()
                            } else {
                                String::new()
                            };
                            saved.as_str()
                        }
                    };
                    rows.push(
                        mouse_area(
                            container(
                                text_input(placeholder.as_str(), value)
                                    .style(qt_line_edit_style(c))
                                    .on_input(move |input| {
                                        Msg::PluginPanelInput(
                                            plugin_id.to_string(),
                                            panel.id.clone(),
                                            id.clone(),
                                            input,
                                        )
                                    })
                                    .padding(Padding::from([4.0, 8.0])),
                            )
                            .width(Length::Fill)
                            .padding(Padding::from([2.0, 8.0])),
                        )
                        .on_press(Msg::PluginPanelFocus)
                        .interaction(iced::mouse::Interaction::Pointer)
                        .into(),
                    );
                }
                oxi_plugin::PanelWidget::Checkbox { id, label, default } => {
                    let key = (plugin_id.to_string(), panel.id.clone(), id.clone());
                    let value = state
                        .plugin_panel_checks
                        .get(&key)
                        .copied()
                        .unwrap_or(*default);
                    rows.push(
                        container(
                            iced::widget::Checkbox::new(value)
                                .label(crate::i18n::tr(label.clone()))
                                .on_toggle(move |checked| {
                                    Msg::PluginPanelCheck(
                                        plugin_id.to_string(),
                                        panel.id.clone(),
                                        id.clone(),
                                        checked,
                                    )
                                })
                                .size(16.0)
                                .text_size(12.0)
                                .style(move |_, _status| iced::widget::checkbox::Style {
                                    background: Background::Color(c.panel),
                                    icon_color: c.text,
                                    border: Border {
                                        color: c.border,
                                        width: 1.0,
                                        radius: 3.0.into(),
                                    },
                                    text_color: Some(c.text),
                                }),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([2.0, 8.0]))
                        .into(),
                    );
                }
                oxi_plugin::PanelWidget::Button { command, label } => {
                    rows.push(
                        container(dynamic_button(
                            c,
                            label,
                            Msg::PluginPanelButton(
                                plugin_id.to_string(),
                                panel.id.clone(),
                                command.clone(),
                            ),
                        ))
                        .width(Length::Fill)
                        .padding(Padding::from([2.0, 8.0]))
                        .into(),
                    );
                }
            }
        }
    }
    rows
}

pub(crate) fn plugins_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(2);
    for plugin in state.plugins.plugins() {
        let manifest = plugin.manifest();
        list = list.push(
            container(text(manifest.name.clone()).size(12).font(Font::DEFAULT))
                .padding(Padding::from([6.0, 8.0]))
                .width(Length::Fill),
        );
        for command in &manifest.commands {
            list = list.push(list_row_button(
                c,
                container(
                    text(format!("  {}", command.title))
                        .size(12)
                        .width(Length::Fill),
                )
                .padding(Padding::from([3.0, 12.0]))
                .width(Length::Fill),
                false,
                None,
                Msg::RunPlugin(manifest.id.clone(), command.id.clone()),
            ));
        }
        for row in plugin_panel_rows(state, &manifest.id, manifest, c) {
            list = list.push(row);
        }
    }
    for plugin in &state.external_plugins {
        list = list.push(
            container(text(format!("{} (WASM)", plugin.manifest.name)).size(12))
                .padding(Padding::from([6.0, 8.0]))
                .width(Length::Fill),
        );
        for command in &plugin.manifest.commands {
            list = list.push(list_row_button(
                c,
                container(
                    text(format!("  {}", command.title))
                        .size(12)
                        .width(Length::Fill),
                )
                .padding(Padding::from([3.0, 12.0]))
                .width(Length::Fill),
                false,
                None,
                Msg::RunPlugin(plugin.manifest.id.clone(), command.id.clone()),
            ));
        }
        for row in plugin_panel_rows(state, &plugin.manifest.id, &plugin.manifest, c) {
            list = list.push(row);
        }
    }
    if !state.plugin_note.is_empty() {
        list = list.push(
            container(text(state.plugin_note.clone()).size(10)).padding(Padding::from([4.0, 8.0])),
        );
    }
    if !state.plugin_output.is_empty() {
        list = list.push(
            container(
                text(state.plugin_output.clone())
                    .size(10)
                    .font(Font::MONOSPACE),
            )
            .padding(Padding::from([4.0, 8.0])),
        );
    }
    scrollable(list).height(Length::Fill).into()
}

pub(crate) fn search_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let input = text_input("Cerca nella cartella...", &state.search_query)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_INPUT)
        .on_input(Msg::SearchInput)
        .on_submit(Msg::SearchRun)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let filter_input = text_input("Filtro: *.py;*.txt;*.md;*.tex", &state.search_filter)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_FILTER_INPUT)
        .on_input(Msg::SearchFilterInput)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let exclude_input = text_input("Escludi: *.log;target", &state.search_exclude)
        .style(qt_line_edit_style(chrome(state)))
        .id(SEARCH_EXCLUDE_INPUT)
        .on_input(Msg::SearchExcludeInput)
        .width(Length::Fill)
        .padding(Padding::from([4.0, 8.0]));
    let case_label = if state.search_case { "Aa ✓" } else { "Aa" };
    let regex_label = if state.search_regex { ".* ✓" } else { ".*" };
    let whole_label = if state.search_whole_word {
        "Parola ✓"
    } else {
        "Parola"
    };
    let mut history_row = row![].spacing(4);
    for entry in state.search_history.iter().take(5) {
        history_row = history_row.push(dynamic_button(c, entry, Msg::SearchInput(entry.clone())));
    }
    let controls = column![
        input,
        row![filter_input, exclude_input].spacing(4),
        row![
            setting_button(case_label, Msg::SearchToggleCase),
            setting_button(regex_label, Msg::SearchToggleRegex),
            setting_button(whole_label, Msg::SearchToggleWholeWord),
            setting_button(
                if state.search_replace_open {
                    "↔ ✓"
                } else {
                    "↔"
                },
                Msg::SearchReplaceToggle
            ),
            setting_button("Cerca", Msg::SearchRun),
        ]
        .spacing(4),
        history_row,
    ]
    .spacing(4)
    .padding(Padding::from([4.0, 4.0]));
    let mut replace_row: Element<'_, Msg> = Space::new().height(Length::Fixed(0.0)).into();
    if state.search_replace_open {
        replace_row = row![
            text_input("Sostituisci con...", &state.search_replace)
                .style(qt_line_edit_style(chrome(state)))
                .id(SEARCH_REPLACE_INPUT)
                .on_input(Msg::SearchReplaceInput)
                .on_submit(Msg::SearchReplaceAsk)
                .padding(Padding::from([4.0, 8.0])),
            setting_button("Tutti", Msg::SearchReplaceAsk),
        ]
        .spacing(4)
        .padding(Padding::from([0.0, 4.0]))
        .into();
    }
    let mut list = column![].spacing(0);
    let mut current: Option<&Path> = None;
    for hit in &state.search_results {
        if current != Some(hit.path.as_path()) {
            current = Some(hit.path.as_path());
            let name = hit
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| hit.path.display().to_string());
            list = list.push(
                container(text(name).size(11).font(Font::DEFAULT))
                    .padding(Padding::from([5.0, 6.0])),
            );
        }
        let row_button = list_row_button(
            c,
            container(
                text(format!("{}: {}", hit.line, hit.text.trim()))
                    .size(11)
                    .font(Font::MONOSPACE)
                    .width(Length::Fill),
            )
            .padding(Padding::from([2.0, 14.0]))
            .width(Length::Fill),
            false,
            None,
            Msg::SearchOpen(hit.path.clone(), hit.line),
        );
        let row_tip = format!(
            "Apre {} alla riga {} e porta il cursore sul risultato; clic destro per le altre azioni.",
            hit.path.display(),
            hit.line
        );
        let result = iced::widget::tooltip(
            mouse_area(row_button).on_right_press(Msg::PopupOpen(vec![
                PopupItem::Item(
                    "Vai alla riga".to_string(),
                    Msg::SearchOpen(hit.path.clone(), hit.line),
                ),
                PopupItem::Item(
                    "Copia testo".to_string(),
                    Msg::CopyText(hit.text.trim().to_string()),
                ),
                PopupItem::Item(
                    "Copia posizione".to_string(),
                    Msg::CopyText(format!("{}:{}", hit.path.display(), hit.line)),
                ),
                PopupItem::Sep,
                PopupItem::Item(
                    "Copia tutto".to_string(),
                    Msg::CopyText(
                        state
                            .search_results
                            .iter()
                            .map(|h| format!("{}:{}: {}", h.path.display(), h.line, h.text.trim()))
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                ),
                PopupItem::Item(
                    "Copia CSV".to_string(),
                    Msg::CopyText(
                        state
                            .search_results
                            .iter()
                            .map(|h| {
                                format!(
                                    "{},{},\"{}\"",
                                    h.path.display(),
                                    h.line,
                                    h.text.trim().replace('"', "\"\"")
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                ),
                PopupItem::Item(
                    "Sostituisci nel file".to_string(),
                    Msg::SearchReplaceHit(hit.path.clone(), hit.line),
                ),
            ])),
            menu_view::tooltip_box(&row_tip, c.panel_alt, c.border, c.text),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4);
        list = list.push(result);
    }
    if !state.search_note.is_empty() {
        list = list.push(
            container(text(state.search_note.clone()).size(10)).padding(Padding::from([4.0, 6.0])),
        );
    }
    column![controls, replace_row, scrollable(list).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

pub(crate) fn replace_overlay(state: &State) -> Element<'_, Msg> {
    let panel = container(
        column![
            text("Sostituire in tutti i file?").size(15),
            text(format!(
                "{} → {} sotto {}",
                state.search_query,
                state.search_replace,
                state.file_browser_root.display()
            ))
            .size(11),
            text(format!(
                "Filtro: {} · Escludi: {}",
                state.search_filter, state.search_exclude
            ))
            .size(10),
            text("I documenti modificati non salvati vengono saltati.").size(10),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SearchReplaceCancel),
                setting_button("Sostituisci", Msg::SearchReplaceConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(16))
    .style(move |_| container::Style {
        background: Some(Background::Color(chrome(state).panel_alt)),
        border: Border {
            color: chrome(state).border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

pub(crate) fn spreadsheet_view(state: &State) -> Element<'_, Msg> {
    let Some(tab) = state.active() else {
        return text("Nessun documento attivo").size(12).into();
    };
    let Some((_, table)) = state.spreadsheet_cache.get(&tab) else {
        return text("Anteprima tabella non disponibile").size(12).into();
    };
    let controls = row![
        text_input("Valore cella", &state.spreadsheet_cell)
            .style(qt_line_edit_style(chrome(state)))
            .on_input(Msg::SpreadsheetInput)
            .on_submit(Msg::SpreadsheetCommit)
            .padding(Padding::from([3.0, 8.0])),
        setting_button("Applica", Msg::SpreadsheetCommit),
        setting_button("Riga +", Msg::SpreadsheetAddRow),
        setting_button("Riga −", Msg::SpreadsheetDeleteRow),
        setting_button("Col +", Msg::SpreadsheetAddColumn),
        setting_button("Col −", Msg::SpreadsheetDeleteColumn),
        setting_button(",", Msg::SpreadsheetDelimiter(',')),
        setting_button(";", Msg::SpreadsheetDelimiter(';')),
        setting_button("Tab", Msg::SpreadsheetDelimiter('\t')),
        setting_button("Salva", Msg::SpreadsheetSave),
        setting_button("Salva come…", Msg::SpreadsheetSaveAs),
        setting_button("Importa", Msg::SpreadsheetImport),
    ]
    .spacing(4)
    .padding(Padding::from([4.0, 6.0]));
    if table.rows.is_empty() {
        return column![
            controls,
            container(text("Apri o importa un file .csv/.tsv").size(12)).padding(Padding::from(8)),
        ]
        .height(Length::Fill)
        .into();
    }
    let mut grid = column![].spacing(0);
    for (row_index, row) in table.rows.iter().take(2000).enumerate() {
        let mut line = row![].spacing(0);
        line = line.push(
            container(
                text(format!("{row_index:>4}"))
                    .size(11)
                    .font(Font::MONOSPACE),
            )
            .width(Length::Fixed(52.0))
            .padding(Padding::from([2.0, 4.0])),
        );
        for (col_index, field) in row.iter().take(64).enumerate() {
            let selected = state.spreadsheet_selection == Some((row_index, col_index));
            let background = if selected {
                Color::from_rgb(0.22, 0.32, 0.48)
            } else {
                Color::TRANSPARENT
            };
            line = line.push(
                mouse_area(
                    container(text(field.clone()).size(11).font(Font::MONOSPACE))
                        .width(Length::Fixed(140.0))
                        .padding(Padding::from([2.0, 4.0]))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(background)),
                            ..Default::default()
                        }),
                )
                .on_press(Msg::SpreadsheetSelect(row_index, col_index))
                .interaction(iced::mouse::Interaction::Pointer),
            );
        }
        grid = grid.push(line);
    }
    column![
        controls,
        scrollable(
            scrollable(grid).direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            ))
        )
        .height(Length::Fill)
        .width(Length::Fill),
    ]
    .height(Length::Fill)
    .into()
}

/// Nome visualizzato di un pannello agganciabile (0..=23): i 12 laterali
/// da `menu::LEFT_TABS`, poi anteprima e pannelli inferiori con le stesse
/// etichette delle intestazioni storiche (`right_panel`/`bottom_panel`).
pub(crate) fn panel_name(panel: u8) -> &'static str {
    match panel {
        0..=11 => menu::LEFT_TABS[usize::from(panel)],
        12 => "Anteprima",
        13 => "Build",
        14 => "Clip",
        15 => "Data",
        16 => "REST",
        17 => "Ricerca",
        18 => "LanguageTool",
        19 => "Riferimenti",
        20 => "Frequenza",
        oxi_session::PANEL_FIND => "Cerca",
        oxi_session::PANEL_CHARACTER => "Caratteri",
        oxi_session::PANEL_REFCHECK => "Controllo riferimenti",
        _ => "",
    }
}

/// Se un pannello compare tra le schede di un gruppo: come nelle
/// intestazioni storiche, REST/Ricerca compaiono solo dopo l'apertura
/// (il pannello attivo del gruppo resta comunque visibile),
/// LanguageTool solo se abilitato (o attivo), Caratteri dopo il primo
/// calcolo sul carattere al cursore e Controllo riferimenti dopo la
/// prima verifica (o attivo).
pub(crate) fn panel_tab_visible(state: &State, panel: u8, is_active: bool) -> bool {
    // Pannello staccato in una finestra separata: non compare tra le
    // schede del gruppo (e il gruppo ripiega su un altro pannello).
    // Flottante: idem, vive nell'overlay sopra l'editor.
    if state
        .detached_panels
        .values()
        .any(|&detached| detached == panel)
        || state.floating_panels.contains_key(&panel)
    {
        return false;
    }
    match panel {
        16 => state.rest.loaded || is_active,
        17 => state.pq.loaded || is_active,
        18 => state.settings.languagetool_enabled() || is_active,
        19 => state.global_refs.loaded || is_active,
        20 => state.word_freq.loaded || is_active,
        oxi_session::PANEL_CHARACTER => is_active || !state.character_text.is_empty(),
        oxi_session::PANEL_REFCHECK => {
            is_active || state.refcheck_open || !state.refcheck_items.is_empty()
        }
        // Da fluttuante il pannello vive sopra l'editor, non nel gruppo.
        oxi_session::PANEL_FIND => {
            !state.settings.find_floating() && (state.find.loaded || is_active)
        }
        _ => true,
    }
}

/// Corpo di un singolo pannello agganciabile, senza intestazione né
/// contenitore: 0..=11 laterali (stesso match di `dock_column`),
/// 12 anteprima (corpo di `right_panel`), 13..=23 pannelli inferiori
/// (stesso match di `bottom_panel`: Build, Clip, Data, REST, Ricerca,
/// LanguageTool, Riferimenti, Frequenza, Caratteri, Controllo
/// riferimenti).
pub(crate) fn dock_body(state: &State, panel: u8) -> Element<'_, Msg> {
    // Pannello staccato: nella finestra principale non si rende (lo
    // mostra solo la sua finestra, via `detached_dock_body`).
    // Flottante: idem, sta nell'overlay sopra l'editor.
    if state
        .detached_panels
        .values()
        .any(|&detached| detached == panel)
        || state.floating_panels.contains_key(&panel)
    {
        return Space::new().into();
    }
    dock_body_render(state, panel)
}

/// Corpo del pannello nella finestra in cui è staccato: come
/// `dock_body` senza la guardia anti-duplicazione. Per Cerca il
/// corpo si rende anche da fluttuante, perché qui sostituisce
/// l'overlay fluttuante (che il layout non mostra più, da staccato).
/// Trascinamento dell'intestazione di un pannello flottante: `grab` è
/// lo scarto fra puntatore e angolo alla pressione, `start` l'angolo
/// di partenza (ripristinato all'annullo, come il Cerca fluttuante).
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatPanelDrag {
    pub panel: u8,
    pub grab: (f32, f32),
    pub start: (f32, f32),
}

/// Dimensioni predefinite dell'overlay flottante di un pannello.
pub(crate) const FLOAT_PANEL_W: f32 = 620.0;
pub(crate) const FLOAT_PANEL_H: f32 = 440.0;

/// Angolo del flottante tenuto dentro la finestra principale.
pub(crate) fn clamp_float_origin(state: &State, pos: (f32, f32)) -> (f32, f32) {
    (
        pos.0
            .clamp(0.0, (state.window_size.0 - FLOAT_PANEL_W).max(0.0)),
        pos.1
            .clamp(0.0, (state.window_size.1 - FLOAT_PANEL_H).max(0.0)),
    )
}

/// Origine predefinita al primo "flottante": centrata sullo schermo,
/// con un piccolo sfasamento per pannello così non si sovrappongono
/// tutti allo stesso punto.
pub(crate) fn default_float_origin(state: &State, panel: u8) -> (f32, f32) {
    let shift = f32::from(panel % 4) * 28.0;
    clamp_float_origin(
        state,
        (
            ((state.window_size.0 - FLOAT_PANEL_W) / 2.0).max(0.0) + shift,
            ((state.window_size.1 - FLOAT_PANEL_H) / 2.0).max(0.0) + shift,
        ),
    )
}

/// Larghezza/altezza occupata da un'area dock se ha pannelli aperti.
fn dock_used(state: &State, area: oxi_session::DockArea) -> f32 {
    if !state.panels.has_dock_layout() {
        return 0.0;
    }
    let area_state = &state.panels.dock_layout.areas[area.index()];
    let open = area_state
        .groups
        .iter()
        .flat_map(|group| group.panels.iter())
        .any(|&panel| state.panels.panel_open(panel));
    if open {
        f32::from(area_state.size_or(area))
    } else {
        0.0
    }
}

/// Il punto è nell'area centrale dell'editor (lontano dai dock):
/// un drag titolo rilasciato lì diventa flottante, quindi la
/// destinazione registrata dai dock va azzerata entrando qui.
fn in_central_editor(state: &State, at: iced::Point) -> bool {
    let (w, h) = state.window_size;
    let (left_area, right_area) = if state.settings.left_panel_on_right() {
        (oxi_session::DockArea::Right, oxi_session::DockArea::Left)
    } else {
        (oxi_session::DockArea::Left, oxi_session::DockArea::Right)
    };
    let x0 = dock_used(state, left_area);
    let x1 = w - dock_used(state, right_area);
    let y0 = toolbars::editor_top(state) + dock_used(state, oxi_session::DockArea::Top);
    let statusbar = if state.settings.statusbar() && !state.focus_mode {
        26.0
    } else {
        0.0
    };
    let y1 = h - dock_used(state, oxi_session::DockArea::Bottom) - statusbar;
    at.x > x0 && at.x < x1 && at.y > y0 && at.y < y1
}

/// Durante un drag titolo mosso, entrare nell'area centrale azzera la
/// destinazione dock: al rilascio il pannello diventa flottante
/// (`finish_dock_drag`). I bordi restano magnetici via le strisce di
/// `dock_drop_overlay` e le coperture di tab/corpo dei gruppi.
pub(crate) fn dock_drag_remember(state: &mut State, msg: &Msg) {
    if let Msg::Pointer(at) = msg
        && state.dock_drag.as_ref().is_some_and(|drag| drag.moved)
        && in_central_editor(state, *at)
        && let Some(drag) = &mut state.dock_drag
    {
        drag.target = None;
    }
}

/// Bordo magnetico sotto il puntatore: le strisce ai margini della
/// finestra (stessa percentuale delle strisce di drop dei dock).
fn float_snap_area(state: &State, at: iced::Point) -> Option<oxi_session::DockArea> {
    let (w, h) = state.window_size;
    let edge = state.settings.tiling_edge_percent() as f32 / 100.0;
    if at.x < w * edge {
        Some(oxi_session::DockArea::Left)
    } else if at.x > w * (1.0 - edge) {
        Some(oxi_session::DockArea::Right)
    } else if at.y < h * edge {
        Some(oxi_session::DockArea::Top)
    } else if at.y > h * (1.0 - edge) {
        Some(oxi_session::DockArea::Bottom)
    } else {
        None
    }
}

/// Aggancia un flottante rilasciato su un bordo: entra nel primo
/// gruppo dell'area (o in uno nuovo), con l'orientamento dell'area
/// (verticale a tutta altezza a sinistra/destra, orizzontale a tutta
/// larghezza in alto/in basso), come ogni pannello agganciato.
fn dock_floating_panel(state: &mut State, panel: u8, area: oxi_session::DockArea) {
    state.floating_panels.remove(&panel);
    ensure_dock_layout(state);
    if let Some(group) = state.panels.dock_layout.areas[area.index()]
        .groups
        .first()
        .map(|group| group.id)
    {
        state
            .panels
            .move_panel(panel, area, Some(group), usize::MAX);
    } else {
        state.panels.move_panel(panel, area, None, usize::MAX);
    }
    state.panels.activate_panel(panel);
    state.panels.sync_legacy();
    state.save_workspace();
    state.persist_floating_panels();
    state.status = format!(
        "Pannello agganciato: {}",
        match area {
            oxi_session::DockArea::Left => "sinistra",
            oxi_session::DockArea::Right => "destra",
            oxi_session::DockArea::Top => "sopra",
            oxi_session::DockArea::Bottom => "sotto",
        }
    );
}

/// Segue il trascinamento dei flottanti dai `Msg::Pointer` globali
/// (come `find_dock::remember` per il Cerca): rilascio = fine e
/// salvataggio (o aggancio magnetico sul bordo sotto il puntatore),
/// perdita di fuoco = annullo alla posizione di partenza.
pub(crate) fn float_remember(state: &mut State, msg: &Msg) {
    match msg {
        Msg::Pointer(at) => {
            if let Some(drag) = state.floating_drag {
                let target = clamp_float_origin(state, (at.x - drag.grab.0, at.y - drag.grab.1));
                if let Some(pos) = state.floating_panels.get_mut(&drag.panel) {
                    *pos = target;
                }
                state.floating_snap = float_snap_area(state, *at);
            }
        }
        Msg::PointerRelease => {
            if let Some(drag) = state.floating_drag.take() {
                match state.floating_snap.take() {
                    Some(area) => dock_floating_panel(state, drag.panel, area),
                    None => state.persist_floating_panels(),
                }
            }
        }
        Msg::WindowUnfocused(_) => {
            state.floating_snap = None;
            if let Some(drag) = state.floating_drag.take()
                && let Some(pos) = state.floating_panels.get_mut(&drag.panel)
            {
                *pos = drag.start;
            }
        }
        _ => {}
    }
}

/// Strisce magnetiche ai bordi durante il trascinamento di un
/// flottante: quella sotto il puntatore si accende (stessi colori
/// delle strisce di drop dei dock), al rilascio aggancia lì.
pub(crate) fn float_snap_overlay(state: &State) -> Element<'_, Msg> {
    if state.floating_drag.is_none() {
        return Space::new().width(Length::Fill).height(Length::Fill).into();
    }
    let snap = state.floating_snap;
    let edge = state.settings.tiling_edge_percent() as u16;
    let strip = |area: oxi_session::DockArea, width: Length, height: Length| {
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(width)
            .height(height)
            .style(move |_| container::Style {
                background: Some(Background::Color(if snap == Some(area) {
                    Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35)
                } else {
                    Color::TRANSPARENT
                })),
                ..Default::default()
            })
    };
    let side = Length::FillPortion(edge);
    let middle = Length::FillPortion(100 - 2 * edge);
    column![
        Space::new().height(Length::Fixed(toolbars::editor_top(state))),
        column![
            strip(oxi_session::DockArea::Top, Length::Fill, side),
            row![
                strip(oxi_session::DockArea::Left, side, Length::Fill),
                Space::new().width(middle).height(Length::Fill),
                strip(oxi_session::DockArea::Right, side, Length::Fill),
            ]
            .height(middle),
            strip(oxi_session::DockArea::Bottom, Length::Fill, side),
        ]
        .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Maniglia canvas dell'intestazione flottante (come quella del
/// Cerca, che riceve la pressione sotto la riga delle schede):
/// pubblica l'inizio del trascinamento col punto di finestra.
struct FloatHeaderProgram {
    panel: u8,
    dragging: bool,
    grip: Color,
}

impl canvas::Program<Msg> for FloatHeaderProgram {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        use iced::mouse::{Button, Event as Mouse};
        match event {
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)) => {
                cursor.position_in(bounds)?;
                let at = cursor.position()?;
                Some(
                    canvas::Action::publish(Msg::FloatPanelDragStart(self.panel, at)).and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        if bounds.width < 240.0 {
            return Vec::new();
        }
        let mut frame = Frame::new(renderer, bounds.size());
        let cy = bounds.height / 2.0;
        for row in 0..2 {
            for col in 0..3 {
                frame.fill_rectangle(
                    Point::new(
                        bounds.width - 172.0 + col as f32 * 8.0,
                        cy - 5.0 + row as f32 * 8.0,
                    ),
                    Size::new(3.0, 3.0),
                    self.grip,
                );
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        _bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if self.dragging {
            iced::mouse::Interaction::Grabbing
        } else {
            iced::mouse::Interaction::Grab
        }
    }
}

/// Vista di un pannello flottante: intestazione trascinabile (tutto lo
/// spazio vuoto è la maniglia, come i titoli dei dock), corpo del
/// pannello, «Aggancia» per tornare al dock e «×» per chiuderlo.
/// Sta sopra l'editor nello stack del layout, sotto menu e dialoghi.
pub(crate) fn floating_panel_view(state: &State, panel: u8) -> Element<'_, Msg> {
    let c = chrome(state);
    let Some(&stored) = state.floating_panels.get(&panel) else {
        return Space::new().into();
    };
    let origin = clamp_float_origin(state, stored);
    let grip = Canvas::new(FloatHeaderProgram {
        panel,
        dragging: state.floating_drag.is_some(),
        grip: c.text_dim,
    })
    .width(Length::Fill)
    .height(Length::Fill);
    let header = stack![
        grip,
        row![
            container(text(panel_name(panel)).size(12).color(c.text))
                .padding(Padding::from([3.0, 8.0])),
            Space::new().width(Length::Fill),
            dynamic_button(c, "Aggancia", Msg::FloatPanel(panel)),
            dynamic_button(c, "✕", Msg::FloatPanelClose(panel)),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center),
    ]
    .width(Length::Fill)
    .height(Length::Fixed(28.0));
    let header = container(header)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            border: Border {
                color: c.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });
    let panel_box = container(column![
        header,
        container(dock_body_render(state, panel))
            .width(Length::Fill)
            .height(Length::Fill),
    ])
    .width(Length::Fixed(FLOAT_PANEL_W))
    .height(Length::Fixed(FLOAT_PANEL_H))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    });
    // I clic sul pannello non arrivano all'editor sotto (come il Cerca).
    let hover = mouse_area(panel_box).on_press(Msg::Nothing);
    container(hover)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Top)
        .padding(Padding {
            top: origin.1,
            right: 0.0,
            bottom: 0.0,
            left: origin.0,
        })
        .into()
}

pub(crate) fn detached_dock_body(state: &State, panel: u8) -> Element<'_, Msg> {
    if panel == oxi_session::PANEL_FIND {
        find_dock::view(state)
    } else {
        dock_body_render(state, panel)
    }
}

fn dock_body_render(state: &State, panel: u8) -> Element<'_, Msg> {
    match panel {
        0 => file_browser::view(state),
        1 => outline_view(state),
        2 => plugins_view(state),
        3 => search_view(state),
        4 => project::view(state),
        5 => include_list::view(state),
        6 => git_panel::view(state),
        7 => json_xml::view(state),
        8 => hex_view::view(state),
        9 => web_search::view(state),
        10 => ai_panel::view(state),
        11 => ftp_panel::view(state),
        oxi_session::PANEL_PREVIEW => preview_view(state),
        13 => build_panel::view(state),
        14 => clip_history::view(state),
        15 => spreadsheet_view(state),
        16 => rest_panel::view(state),
        17 => pq_panel::view(state),
        18 => lt_panel::view(state),
        19 => global_refs_panel::view(state),
        20 => word_freq_panel::view(state),
        oxi_session::PANEL_CHARACTER => character_panel::view(state),
        oxi_session::PANEL_REFCHECK => refcheck_panel::view(state),
        // Da fluttuante il corpo sta allo stack sopra l'editor
        // (`layout.rs`), qui resta vuoto per non duplicarlo.
        oxi_session::PANEL_FIND => {
            if state.settings.find_floating() {
                Space::new().into()
            } else {
                find_dock::view(state)
            }
        }
        _ => Space::new().into(),
    }
}

/// Scheda di intestazione pannello con tooltip informativo: in basso
/// (pannelli inferiori) il suggerimento si apre verso l'alto, sul
/// pannello laterale destro verso il basso.
fn panel_tab_tooltip(
    label: &'static str,
    active: bool,
    message: Msg,
    c: Chrome,
    tip: &str,
    position: iced::widget::tooltip::Position,
) -> Element<'static, Msg> {
    iced::widget::tooltip(
        panel_tab(label, active, message, c),
        menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        position,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

/// Voci del menu contestuale di una scheda legacy del pannello
/// inferiore: sposta tra le aree, stacca in finestra (se non già
/// staccata) e chiudi, come nei titoli dei dock ad aree.
fn legacy_bottom_tab_popup_items(state: &State, panel: u8) -> Vec<PopupItem> {
    let mut items: Vec<PopupItem> = vec![
        PopupItem::Item(
            "Sposta a sinistra".to_string(),
            Msg::DockMoveTo(panel, oxi_session::DockArea::Left, false),
        ),
        PopupItem::Item(
            "Sposta a destra".to_string(),
            Msg::DockMoveTo(panel, oxi_session::DockArea::Right, false),
        ),
        PopupItem::Item(
            "Sposta in alto".to_string(),
            Msg::DockMoveTo(panel, oxi_session::DockArea::Top, false),
        ),
        PopupItem::Item(
            "Sposta in basso".to_string(),
            Msg::DockMoveTo(panel, oxi_session::DockArea::Bottom, false),
        ),
    ];
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == panel)
    {
        items.push(PopupItem::Sep);
        items.push(PopupItem::Item(
            "Stacca in finestra".to_string(),
            Msg::DetachPanel(panel),
        ));
        if panel != oxi_session::PANEL_FIND {
            items.push(PopupItem::Item(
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
    items.push(PopupItem::Sep);
    items.push(PopupItem::Item(
        "Chiudi".to_string(),
        Msg::CloseDock(usize::from(panel)),
    ));
    items
}

/// Scheda legacy con menu contestuale: la pressione a sinistra resta
/// quella interna (`DockActivate`, che migra e arma il drag).
fn with_legacy_bottom_tab_popup(
    state: &State,
    panel: u8,
    tab: Element<'static, Msg>,
) -> Element<'static, Msg> {
    mouse_area(tab)
        .on_right_press(Msg::PopupOpen(legacy_bottom_tab_popup_items(state, panel)))
        .into()
}

pub(crate) fn bottom_panel(state: &State) -> Element<'_, Msg> {
    // Intestazione legacy (senza layout ad aree): le schede mandano
    // `DockActivate(panel)` come in modalità ad aree. L'attivazione arma
    // il trascinamento (`dock_drag`) e, senza layout, `update_panels`
    // migra prima ad aree: così anche qui una scheda si può staccare
    // dal gruppo inferiore invece di restare «attaccata» a Build.
    let c = chrome(state);
    let mut header = row![].spacing(1);
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == 13)
    {
        header = header.push(with_legacy_bottom_tab_popup(
            state,
            13,
            panel_tab_tooltip(
                "Build",
                state.panels.bottom_tab <= 1,
                Msg::DockActivate(13),
                c,
                "Mostra qui sotto il pannello di compilazione: comandi Compila/Esegui/Build, \
             log di uscita, errori e diagnostica del documento attivo.",
                iced::widget::tooltip::Position::Top,
            ),
        ));
    }
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == 14)
    {
        header = header.push(with_legacy_bottom_tab_popup(
            state,
            14,
            panel_tab_tooltip(
                "Clip",
                state.panels.bottom_tab == 3,
                Msg::DockActivate(14),
                c,
                "Mostra la cronologia degli ultimi testi copiati, anche da altre \
             applicazioni: filtro, anteprima e doppio clic per incollare nell'editor.",
                iced::widget::tooltip::Position::Top,
            ),
        ));
    }
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == 15)
    {
        header = header.push(with_legacy_bottom_tab_popup(
            state,
            15,
            panel_tab_tooltip(
                "Data",
                state.panels.bottom_tab == 4,
                Msg::DockActivate(15),
                c,
                "Mostra la tabella del documento CSV/TSV attivo: selezione della cella, \
             modifica dei valori in riga, righe e colonne, salvataggio nel formato scelto.",
                iced::widget::tooltip::Position::Top,
            ),
        ));
    }
    // La scheda REST compare quando il REST Client è stato aperto.
    let header = if (state.rest.loaded || state.panels.bottom_tab == rest_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == 16)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            16,
            panel_tab_tooltip(
                "REST",
                state.panels.bottom_tab == rest_panel::TAB,
                Msg::DockActivate(16),
                c,
                "Mostra il client REST: richieste salvate in cartelle, invio con metodo, \
             URL e parametri, e risposta con stato, tempo e corpo formattato.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.settings.languagetool_enabled()
        || state.panels.bottom_tab == lt_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == 18)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            18,
            panel_tab_tooltip(
                "LanguageTool",
                state.panels.bottom_tab == lt_panel::TAB,
                Msg::DockActivate(18),
                c,
                "Mostra i problemi di lingua rilevati nel documento attivo, con \
                 riga:colonna e messaggio; un clic seleziona il punto nel testo.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.pq.loaded || state.panels.bottom_tab == pq_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == 17)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            17,
            panel_tab_tooltip(
                "Ricerca",
                state.panels.bottom_tab == pq_panel::TAB,
                Msg::DockActivate(17),
                c,
                "Mostra la ricerca avanzata nel documento e nei file: risultati ad albero \
             file → riga, filtro dei risultati e sostituzione guidata.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.global_refs.loaded || state.panels.bottom_tab == global_refs_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == 19)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            19,
            panel_tab_tooltip(
                "Riferimenti",
                state.panels.bottom_tab == global_refs_panel::TAB,
                Msg::DockActivate(19),
                c,
                "Mostra le definizioni \\label raccolte da tutti i file del progetto LaTeX \
             attivo; un clic apre il file alla riga dell'etichetta e la seleziona.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.word_freq.loaded || state.panels.bottom_tab == word_freq_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == 20)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            20,
            panel_tab_tooltip(
                "Frequenza",
                state.panels.bottom_tab == word_freq_panel::TAB,
                Msg::DockActivate(20),
                c,
                "Mostra la tabella parola → occorrenze del documento (o della selezione \
             conteggiata all'apertura); un clic evidenzia la parola nel testo.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (!state.character_text.is_empty()
        || state.panels.bottom_tab == character_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == oxi_session::PANEL_CHARACTER)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            oxi_session::PANEL_CHARACTER,
            panel_tab_tooltip(
                "Caratteri",
                state.panels.bottom_tab == character_panel::TAB,
                Msg::DockActivate(oxi_session::PANEL_CHARACTER),
                c,
                "Mostra il pannello caratteri: il carattere al cursore con code \
             point, valore decimale e byte UTF-8, aggiornato mentre il \
             cursore si sposta.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.refcheck_open
        || !state.refcheck_items.is_empty()
        || state.panels.bottom_tab == refcheck_panel::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == oxi_session::PANEL_REFCHECK)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            oxi_session::PANEL_REFCHECK,
            panel_tab_tooltip(
                "Controllo riferimenti",
                state.panels.bottom_tab == refcheck_panel::TAB,
                Msg::DockActivate(oxi_session::PANEL_REFCHECK),
                c,
                "Mostra il controllo riferimenti LaTeX: riferimenti e citazioni \
             non definiti, label duplicate e inutilizzate; un clic salta \
             alla riga indicata.",
                iced::widget::tooltip::Position::Top,
            ),
        ))
    } else {
        header
    };
    let header = if (state.find.loaded || state.panels.bottom_tab == find_dock::TAB)
        && !state
            .detached_panels
            .values()
            .any(|&detached| detached == oxi_session::PANEL_FIND)
    {
        header.push(with_legacy_bottom_tab_popup(
            state,
            oxi_session::PANEL_FIND,
            panel_tab_tooltip(
            "Cerca",
            state.panels.bottom_tab == find_dock::TAB,
            Msg::DockActivate(oxi_session::PANEL_FIND),
            c,
            "Mostra Cerca e sostituisci agganciato in basso (trascinalo in un'altra area come gli altri pannelli): quattro schede per documento, directory e documenti aperti.",
            iced::widget::tooltip::Position::Top,
            )))
    } else {
        header
    };
    let header = row![
        header,
        Space::new().width(Length::Fill),
        panel_tab_tooltip(
            "×",
            false,
            Msg::ToggleBottomPanel,
            c,
            "Nasconde il pannello inferiore attivo e restituisce l'altezza \
             all'editor; log, cronologia e conteggi già caricati restano in memoria \
             per la riapertura.",
            iced::widget::tooltip::Position::Top,
        ),
    ]
    .spacing(1);
    // Pannello inferiore staccato: il corpo vive nella sua finestra.
    let body: Element<'_, Msg> = if oxi_session::panel_of_bottom_tab(state.panels.bottom_tab)
        .is_some_and(|panel| {
            state
                .detached_panels
                .values()
                .any(|&detached| detached == panel)
                || state.floating_panels.contains_key(&panel)
        }) {
        Space::new().into()
    } else {
        match state.panels.bottom_tab {
            3 => clip_history::view(state),
            4 => spreadsheet_view(state),
            rest_panel::TAB => rest_panel::view(state),
            pq_panel::TAB => pq_panel::view(state),
            lt_panel::TAB => lt_panel::view(state),
            global_refs_panel::TAB => global_refs_panel::view(state),
            word_freq_panel::TAB => word_freq_panel::view(state),
            character_panel::TAB => character_panel::view(state),
            refcheck_panel::TAB => refcheck_panel::view(state),
            find_dock::TAB => find_dock::view(state),
            _ => build_panel::view(state),
        }
    };
    container(column![header, body].height(Length::Fill))
        .height(Length::Fixed(f32::from(
            state.panels.bottom_height.max(120),
        )))
        .width(Length::Fill)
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

pub(crate) fn right_panel(state: &State, vertical: bool) -> Element<'_, Msg> {
    // Anteprima staccata in una finestra separata: niente duplicato.
    // Flottante: idem, sta nell'overlay.
    if state
        .detached_panels
        .values()
        .any(|&detached| detached == oxi_session::PANEL_PREVIEW)
        || state
            .floating_panels
            .contains_key(&oxi_session::PANEL_PREVIEW)
    {
        return Space::new().into();
    }
    let c = chrome(state);
    let header = row![
        iced::widget::tooltip(
            container(text("Anteprima").size(11).color(c.text_dim))
                .padding(Padding::from([4.0, 8.0])),
            menu_view::tooltip_box(
                "Mostra l'anteprima resa del documento attivo (Markdown, LaTeX o PDF, \
                 secondo il tipo di documento), aggiornata quando il documento cambia.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Bottom,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        Space::new().width(Length::Fill),
        panel_tab_tooltip(
            "×",
            false,
            Msg::ToggleRightPanel,
            c,
            "Nasconde il pannello laterale di anteprima e restituisce la larghezza \
             all'editor.",
            iced::widget::tooltip::Position::Bottom,
        ),
    ]
    .spacing(1);
    let mut popup_items: Vec<PopupItem> = vec![
        PopupItem::Item(
            "Sposta a sinistra".to_string(),
            Msg::DockMoveTo(
                oxi_session::PANEL_PREVIEW,
                oxi_session::DockArea::Left,
                false,
            ),
        ),
        PopupItem::Item(
            "Sposta a destra".to_string(),
            Msg::DockMoveTo(
                oxi_session::PANEL_PREVIEW,
                oxi_session::DockArea::Right,
                false,
            ),
        ),
        PopupItem::Item(
            "Sposta in alto".to_string(),
            Msg::DockMoveTo(
                oxi_session::PANEL_PREVIEW,
                oxi_session::DockArea::Top,
                false,
            ),
        ),
        PopupItem::Item(
            "Sposta in basso".to_string(),
            Msg::DockMoveTo(
                oxi_session::PANEL_PREVIEW,
                oxi_session::DockArea::Bottom,
                false,
            ),
        ),
        PopupItem::Sep,
        PopupItem::Item(
            "Sposta su".to_string(),
            Msg::DockMove(usize::from(oxi_session::PANEL_PREVIEW), -1),
        ),
        PopupItem::Item(
            "Sposta giù".to_string(),
            Msg::DockMove(usize::from(oxi_session::PANEL_PREVIEW), 1),
        ),
    ];
    if !state
        .detached_panels
        .values()
        .any(|&detached| detached == oxi_session::PANEL_PREVIEW)
    {
        popup_items.push(PopupItem::Sep);
        popup_items.push(PopupItem::Item(
            "Stacca in finestra".to_string(),
            Msg::DetachPanel(oxi_session::PANEL_PREVIEW),
        ));
        popup_items.push(PopupItem::Item(
            if state
                .floating_panels
                .contains_key(&oxi_session::PANEL_PREVIEW)
            {
                "Aggancia nel dock"
            } else {
                "Flottante"
            }
            .to_string(),
            Msg::FloatPanel(oxi_session::PANEL_PREVIEW),
        ));
    }
    popup_items.push(PopupItem::Sep);
    popup_items.push(PopupItem::Item("Chiudi".to_string(), Msg::ToggleRightPanel));
    let header: Element<'_, Msg> = mouse_area(header)
        .on_press(Msg::DockDragStart(oxi_session::PANEL_PREVIEW))
        .on_right_press(Msg::PopupOpen(popup_items))
        .into();
    container(column![header, preview_view(state)].height(Length::Fill))
        .height(if vertical {
            Length::Fixed(f32::from(state.settings.preview_height()))
        } else {
            Length::Fill
        })
        .width(if vertical {
            Length::Fill
        } else {
            Length::Fixed(f32::from(state.panels.right_width.max(240)))
        })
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

/// Scheda «Diagnostica»: marcatori inline dell'editor (errori, avvisi,
/// informazioni) con riga/colonna e salto al punto.
pub(crate) fn build_diagnostics_panel(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let Some(editor) = state.active_editor() else {
        return container(text("Nessun documento attivo").size(11).color(c.text_dim))
            .padding(Padding::from([8.0, 12.0]))
            .into();
    };
    if editor.diagnostics().is_empty() {
        return container(
            text("Nessun diagnostico per il documento attivo")
                .size(11)
                .color(c.text_dim),
        )
        .padding(Padding::from([8.0, 12.0]))
        .into();
    }
    let path = active_path(state);
    let mut list = column![].spacing(0);
    for diagnostic in editor.diagnostics() {
        let (line, column) = editor.cursor_position_of(ByteOffset(diagnostic.start));
        let kind = match diagnostic.kind {
            oxi_editor::DiagKind::Error => "Errore",
            oxi_editor::DiagKind::Warning => "Avviso",
            oxi_editor::DiagKind::Info => "Info",
            oxi_editor::DiagKind::Spell => "Ortografia",
            oxi_editor::DiagKind::Grammar => "LanguageTool",
        };
        let label = format!("{kind}  riga {line}:{column}");
        let row: Element<'_, Msg> = match path.clone() {
            Some(path) => list_row_button(
                c,
                container(text(label).size(10).font(Font::MONOSPACE))
                    .padding(Padding::from([2.0, 10.0]))
                    .width(Length::Fill),
                false,
                None,
                Msg::DiagnosticOpen(path, line, column),
            ),
            None => container(text(label).size(10).font(Font::MONOSPACE))
                .padding(Padding::from([2.0, 10.0]))
                .into(),
        };
        list = list.push(row);
    }
    scrollable(list).height(Length::Fill).into()
}
