//! Dialoghi generici: conferme, prompt, palette, Vai a…, aiuto, cifratura.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Uscita con modifiche in sospeso: quali documenti sono, e la scelta fra
/// salvarli tutti, uscire comunque e restare.
pub(crate) fn window_close_overlay(state: &State) -> Element<'static, Msg> {
    const MAX_NAMES: usize = 8;
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let documents = state.modified_documents();
    let mut names = column![].spacing(2);
    for (_, path) in documents.iter().take(MAX_NAMES) {
        let name = path.as_deref().map_or_else(
            || "Senza nome".to_string(),
            |path| {
                path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                )
            },
        );
        names = names.push(text(format!("• {name}")).size(13).color(c.text));
    }
    if documents.len() > MAX_NAMES {
        let more = documents.len() - MAX_NAMES;
        names = names.push(text(format!("… e altri {more}")).size(13).color(c.text));
    }
    let mut body = column![
        text("Ci sono documenti modificati non salvati.")
            .size(15)
            .color(c.text),
        names,
    ]
    .spacing(12);
    if state.session_keeps_unsaved() {
        body = body.push(
            text("Anche senza salvare, le modifiche tornano al prossimo avvio con la sessione.")
                .size(12)
                .color(c.text),
        );
    }
    let panel = container(
        body.push(
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::CancelWindowClose),
                setting_button("Chiudi senza salvare", Msg::ConfirmWindowClose),
                setting_button("Salva tutto ed esci", Msg::SaveAllAndClose),
            ]
            .spacing(8),
        ),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(16))
    .style(move |_| {
        let mut style = overlay_style(c, dark);
        style.border.color = Color::from_rgb(0.45, 0.25, 0.25);
        style
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

pub(crate) fn reload_overlay(c: Chrome, dark: bool) -> Element<'static, Msg> {
    let panel = container(
        column![
            text("Il documento ha modifiche non salvate.")
                .size(15)
                .color(c.text),
            text("Ricaricare dal disco e scartare le modifiche?")
                .size(13)
                .color(c.text),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::ReloadCancel),
                setting_button("Ricarica", Msg::ReloadConfirm),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(460.0))
    .padding(Padding::from(16))
    .style(move |_| {
        let mut style = overlay_style(c, dark);
        style.border.color = Color::from_rgb(0.45, 0.25, 0.25);
        style
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Ripristino dopo un arresto anomalo: elenca i buffer trovati.
pub(crate) fn recovery_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let buffers = state.recovery_offer.as_deref().unwrap_or_default();
    let mut names = column![].spacing(2);
    for buffer in buffers.iter().take(12) {
        let name = buffer.path.as_ref().map_or_else(
            || crate::i18n::tr("Senza nome").into_owned(),
            |path| path.display().to_string(),
        );
        // Anteprima: la prima riga non vuota, troncata.
        let content = match &buffer.edits {
            Some(saved) => saved.edits.first().map_or("", |(_, _, text)| text),
            None => &buffer.content,
        };
        let preview: String = content
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
            .chars()
            .take(48)
            .collect();
        names = names.push(text(format!("• {name} — {preview}")).size(12).color(c.text));
    }
    if buffers.len() > 12 {
        names = names.push(
            text(format!("… +{}", buffers.len() - 12))
                .size(12)
                .color(c.text),
        );
    }
    let panel = container(
        column![
            text("OxiPad non è stato chiuso correttamente.")
                .size(15)
                .color(c.text),
            text(format!(
                "Trovati {} documenti non salvati. Ripristinarli?",
                buffers.len()
            ))
            .size(13)
            .color(c.text),
            names,
            text("Scarta li conserva in recovery.prev.json.")
                .size(11)
                .color(c.text),
            row![
                Space::new().width(Length::Fill),
                setting_button("Scarta", Msg::RecoveryDecline),
                setting_button("Ripristina", Msg::RecoveryAccept),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, state.settings.is_dark()));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

pub(crate) fn odt_save_overlay(state: &State) -> Element<'_, Msg> {
    let source = state
        .pending_odt_save
        .and_then(|tab| state.odt_sources.get(&tab))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let panel = container(
        column![
            text("Il documento è stato importato da ODT").size(15),
            text(format!("Origine: {source}")).size(11),
            text("Il formato ODT non può essere riscritto in modo sicuro.").size(11),
            text("Verrà salvato solo un file Markdown (.md). Formattazione, stili e oggetti originali non sono garantiti.").size(11),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SaveOdtCancel),
                setting_button("Salva .md", Msg::SaveOdtConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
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

pub(crate) fn spreadsheet_save_overlay(state: &State) -> Element<'_, Msg> {
    let source = state
        .pending_spreadsheet_save
        .and_then(|tab| state.spreadsheet_sources.get(&tab))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let panel = container(
        column![
            text("Il foglio è stato importato da Excel/ODS").size(15),
            text(format!("Origine: {source}")).size(11),
            text("Il file originale non può essere riscritto in modo sicuro.").size(11),
            text("Verrà salvato solo un file CSV. Formule, formattazione, più fogli e tipi originali non sono garantiti.").size(11),
            row![
                Space::new().width(Length::Fill),
                setting_button("Annulla", Msg::SaveSpreadsheetCancel),
                setting_button("Salva CSV", Msg::SaveSpreadsheetConfirm),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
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

fn completion_icon(kind: &str) -> &'static str {
    match kind {
        "function" | "fn" => "ƒ ",
        "method" | "constructor" => "⚙ ",
        "field" | "property" => "▪ ",
        "variable" | "const" | "word" => "· ",
        "class" | "struct" | "interface" | "trait" => "▣ ",
        "module" | "namespace" | "package" => "📦 ",
        "enum" => "≡ ",
        "type" => "T ",
        "keyword" => "K ",
        "snippet" => "✂ ",
        "event" => "⚡ ",
        "api" | "cwl" | "package-command" => "λ ",
        _ => "◆ ",
    }
}

fn lsp_completion_icon(kind: Option<u64>) -> &'static str {
    match kind {
        Some(2) | Some(4) => "⚙ ",
        Some(3) => "ƒ ",
        Some(5) | Some(10) => "▪ ",
        Some(6) | Some(12) | Some(21) => "· ",
        Some(7) | Some(8) | Some(22) => "▣ ",
        Some(9) => "📦 ",
        Some(13) => "≡ ",
        Some(14) => "K ",
        Some(15) => "✂ ",
        Some(23) => "⚡ ",
        Some(25) => "T ",
        _ => "◆ ",
    }
}

pub(crate) fn completion_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let highlight_bg = if dark {
        Color::from_rgb8(0x30, 0x8c, 0xc6)
    } else {
        Color::from_rgb8(0x27, 0x7b, 0xb0)
    };
    let idle_bg = if dark { c.panel_alt } else { Color::WHITE };
    let mut list = column![].spacing(0);
    let selected = state.completion_selected;
    if !state.completion_items.is_empty() {
        for (index, item) in state.completion_items.iter().take(80).enumerate() {
            let label = if item.detail.is_empty() {
                format!("{}{}", completion_icon(item.kind), item.label)
            } else {
                format!(
                    "{}{}  · {}",
                    completion_icon(item.kind),
                    item.label,
                    item.detail
                )
            };
            let highlight = index == selected;
            let fg = if highlight { Color::WHITE } else { c.text };
            list = list.push(
                mouse_area(
                    container(
                        text(label)
                            .size(13)
                            .font(Font::MONOSPACE)
                            .color(fg)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 8.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if highlight {
                            highlight_bg
                        } else {
                            idle_bg
                        })),
                        ..Default::default()
                    }),
                )
                .on_press(Msg::CompletionPick(index)),
            );
        }
    } else {
        for (index, item) in state.lsp_completions.iter().take(80).enumerate() {
            let label = match &item.detail {
                Some(detail) if !detail.is_empty() => {
                    format!(
                        "{}{}  · {detail}",
                        lsp_completion_icon(item.kind),
                        item.label
                    )
                }
                _ => format!("{}{}", lsp_completion_icon(item.kind), item.label),
            };
            let highlight = index == selected;
            let fg = if highlight { Color::WHITE } else { c.text };
            list = list.push(
                mouse_area(
                    container(
                        text(label)
                            .size(13)
                            .font(Font::MONOSPACE)
                            .color(fg)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 8.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if highlight {
                            highlight_bg
                        } else {
                            idle_bg
                        })),
                        ..Default::default()
                    }),
                )
                .on_press(Msg::CompletionPick(index)),
            );
        }
    }
    // Elenco compatto ancorato al caret, come il QCompleter dell'upstream:
    // prima era una finestra fissa al centro con titolo e ×, lontana dal
    // punto in cui si scrive. Esc chiude, Invio/Tab accettano.
    const WIDTH: f32 = 420.0;
    let rows = state
        .completion_items
        .len()
        .max(state.lsp_completions.len())
        .clamp(1, 12);
    #[allow(clippy::cast_precision_loss)]
    let height = rows as f32 * 22.5 + 4.0;
    let panel = container(scrollable(list).height(Length::Fixed(height)))
        .width(Length::Fixed(WIDTH))
        .padding(Padding::from(2))
        .style(move |_| container::Style {
            background: Some(Background::Color(chrome(state).panel_alt)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 8.0,
            },
            ..Default::default()
        });
    let editor = state.active_editor();
    let anchor = editor.and_then(Editor::caret_anchor);
    let area = editor.and_then(Editor::screen_bounds);
    let (Some(caret), Some((area_x, area_y, area_width, area_height))) = (anchor, area) else {
        return container(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into();
    };
    // Limiti: l'area dell'editor (`window_size` può non seguire la
    // finestra reale). Sotto il caret; sopra se in fondo non c'è spazio.
    let bottom = area_y + area_height;
    let below = caret.y + caret.height + 2.0;
    let total = height + 6.0;
    let y = if below + total <= bottom || caret.y - total < area_y {
        below.min((bottom - total).max(area_y))
    } else {
        caret.y - total - 2.0
    };
    let x = caret
        .x
        .min((area_x + area_width - WIDTH - 4.0).max(area_x))
        .max(0.0);
    column![
        Space::new().height(Length::Fixed(y)),
        row![Space::new().width(Length::Fixed(x)), panel],
    ]
    .into()
}

/// Il file è stato modificato fuori da OxiPad. Scelte: ricarica dal
/// disco, mostra le differenze (solo testo), mantieni questa versione e,
/// con modifiche non salvate, chiudi la scheda senza salvare. Esc
/// equivale a «mantieni».
pub(crate) fn external_change_overlay(state: &State) -> Element<'static, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some((tab, _, _)) = state.external_change else {
        return Space::new().into();
    };
    let snapshot = state.model.snapshot();
    let entry = snapshot.tabs.iter().find(|entry| entry.id == tab);
    let modified = entry.is_some_and(|entry| entry.modified);
    let path = entry
        .and_then(|entry| entry.path.clone())
        .map_or_else(|| "il file".to_string(), |path| path.display().to_string());
    let button = |label: &'static str, edit: ExternalEdit| {
        settings_button(c, label, Msg::ExternalChange(edit))
    };
    let message = if modified {
        format!(
            "{path} è stato modificato fuori da OxiPad e questo documento ha modifiche non salvate. Scegli come procedere:"
        )
    } else {
        format!("{path} è stato modificato fuori da OxiPad. Scegli come procedere:")
    };
    let mut buttons = row![button("Ricarica dal disco", ExternalEdit::Reload)].spacing(8);
    if state.documents.contains_key(&tab) && !state.sheet_tabs.contains_key(&tab) {
        buttons = buttons.push(button("Mostra differenze", ExternalEdit::Differences));
    }
    buttons = buttons.push(button("Mantieni la mia versione", ExternalEdit::Keep));
    if modified {
        buttons = buttons.push(button("Chiudi senza salvare", ExternalEdit::DiscardTab));
    }
    let panel = container(
        column![
            text("File modificato esternamente").size(16).color(c.text),
            settings_divider(c),
            text(message).size(12).color(c.text),
            buttons,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(640.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// della barra principale, con ripristino dei default.
/// Pulizia lista toolbar come upstream: niente separatori doppi, né in
/// testa né in coda, né lista di soli separatori.
pub(crate) fn confirm_overlay(c: Chrome, dark: bool) -> Element<'static, Msg> {
    let discard = mouse_area(
        container(text("Discard").size(13).color(Color::WHITE))
            .padding(Padding::from([6.0, 16.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.45, 0.20, 0.20))),
                border: Border {
                    color: Color::from_rgb(0.60, 0.28, 0.28),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Discard));
    let cancel = mouse_area(
        container(text("Cancel").size(13).color(c.text))
            .padding(Padding::from([6.0, 16.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel_alt)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Cancel));
    let save = mouse_area(
        container(text("Salva").size(13).color(Color::WHITE))
            .padding(Padding::from([6.0, 16.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.20, 0.35, 0.55))),
                border: Border {
                    color: Color::from_rgb(0.35, 0.50, 0.70),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Save));
    let panel = container(
        column![
            text("Chiudere il documento senza salvare?")
                .size(15)
                .color(c.text),
            row![save, discard, cancel].spacing(8),
        ]
        .spacing(14),
    )
    .width(Length::Fixed(380.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Voci della palette: `(percorso, azione, scorciatoia)`. Solo voci attive;
/// il filtro richiede tutte le parole della ricerca, in qualsiasi ordine.
pub(crate) fn filtered_actions(state: &State) -> Vec<(String, Action, String)> {
    let registry = state.registry();
    if let Some((query, cached_registry, entries)) = state.palette_cache.borrow().as_ref()
        && *query == state.palette_query
        && Arc::ptr_eq(cached_registry, &registry)
    {
        return entries.clone();
    }
    let words: Vec<&str> = state.palette_query.split_whitespace().collect();
    // Un scorer riutilizzabile per parola: gli scratch del DP non vengono
    // riallocati per ogni comando della palette.
    let mut scorers: Vec<oxi_fuzzy::Scorer> = words
        .iter()
        .map(|word| oxi_fuzzy::Scorer::new(word))
        .collect();
    // Dal registro dei comandi (A-05): un'azione una volta sola, con la
    // prima voce di menu che la contiene, come prima.
    let mut scored: Vec<(i32, String, Action, String)> = registry
        .iter()
        .filter(|command| command.enabled)
        .filter_map(|command| {
            // Fuzzy per parola (sottosequenza con bonus di confine):
            // «salvat» trova «Salva tutto», «mn» trova «main».
            let mut total = 0i32;
            for scorer in &mut scorers {
                total += scorer.score_value(&command.path)?;
            }
            Some((
                total,
                command.path.clone(),
                command.action.clone(),
                command.shortcut.clone(),
            ))
        })
        .collect();
    // Stabile: a pari punteggio resta l'ordine dei menu.
    scored.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    let entries: Vec<(String, Action, String)> = scored
        .into_iter()
        .map(|(_, path, action, shortcut)| (path, action, shortcut))
        .collect();
    *state.palette_cache.borrow_mut() =
        Some((state.palette_query.clone(), registry, entries.clone()));
    entries
}

/// Tiene la voce scelta della palette dentro le righe visibili: senza
/// questo, con più di 14 risultati le frecce spostavano la selezione su
/// comandi non disegnati e Invio ne eseguiva uno invisibile.
pub(crate) fn palette_scroll_task(state: &State) -> Task<Msg> {
    let top = (state.palette_selection as f32 - 6.0).max(0.0) * PALETTE_ROW_H;
    operation::scroll_to(
        PALETTE_LIST,
        iced::widget::scrollable::AbsoluteOffset {
            x: Some(0.0),
            y: Some(top),
        },
    )
}

pub(crate) fn palette_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let entries = filtered_actions(state);
    let registry = state.registry();
    let mut list = column![].spacing(1);
    for (index, (path, action, shortcut)) in entries.iter().enumerate() {
        let selected = index == state.palette_selection;
        let selected_bg = if dark {
            Color::from_rgb(0.20, 0.42, 0.78)
        } else {
            Color::from_rgb(0.80, 0.87, 0.98)
        };
        let fg = if selected && dark {
            Color::WHITE
        } else {
            c.text
        };
        // Icona del comando dal registro, la stessa di menu e barra.
        let icon: Element<'_, Msg> = registry
            .get(action)
            .and_then(|command| command.icon)
            .and_then(|name| icons::view(name, 16.0, fg))
            .unwrap_or_else(|| Space::new().width(Length::Fixed(16.0)).into());
        let row = row![
            icon,
            Space::new().width(Length::Fixed(8.0)),
            text(path.clone())
                .size(13)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..Default::default()
                })
                .color(fg),
            Space::new().width(Length::Fill),
            text(shortcut.clone())
                .size(13)
                .font(iced::Font {
                    weight: iced::font::Weight::Medium,
                    ..Default::default()
                })
                .color(if selected { fg } else { c.text_dim }),
        ]
        .align_y(iced::alignment::Vertical::Center);
        let item = container(row)
            .width(Length::Fill)
            .padding(Padding::from([5.0, 10.0]));
        list = list.push(list_row_button(
            c,
            item,
            selected,
            Some(selected_bg),
            Msg::PaletteRun(action.clone()),
        ));
    }
    if entries.is_empty() {
        list = list.push(
            container(text("Nessun comando").size(12).color(c.text_dim))
                .padding(Padding::from([5.0, 10.0])),
        );
    }
    let input = text_input(
        "Cerca un comando… (es. «ordina», «salva tutto»)",
        &state.palette_query,
    )
    .style(qt_line_edit_style(c))
    .id(PALETTE_INPUT)
    .on_input(Msg::PaletteInput)
    .on_submit(Msg::PaletteSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let list: Element<'_, Msg> = if entries.is_empty() {
        list.into()
    } else {
        scrollable(list)
            .id(PALETTE_LIST)
            .height(Length::Fixed(PALETTE_ROWS * PALETTE_ROW_H))
            .into()
    };
    let panel = container(column![input, list].spacing(6))
        .width(Length::Fixed(640.0))
        .padding(Padding::from(8))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::PaletteClose)
    .into()
}

/// Interpreta `riga` o `riga:colonna` (1-based) per l'overlay «Vai a…».
pub(crate) fn parse_goto_anything_line(query: &str) -> Option<(u64, u64)> {
    let (line, column) = match query.split_once(':') {
        Some((line, column)) => (line, Some(column)),
        None => (query, None),
    };
    let line = line.parse::<u64>().ok().filter(|line| *line > 0)?;
    let column = match column {
        Some(column) => column.parse::<u64>().ok().filter(|column| *column > 0)?,
        None => 1,
    };
    Some((line, column))
}

/// I file di testo/sorgente valgono più degli artefatti di build (.aux,
/// .log, .pdf...) quando il filtro corrisponde a entrambi.
pub(crate) fn goto_file_rank(path: &Path) -> u8 {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if matches!(
        extension.as_str(),
        "tex"
            | "md"
            | "markdown"
            | "txt"
            | "rs"
            | "py"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "js"
            | "ts"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "css"
            | "bib"
            | "typ"
            | "sh"
    ) {
        0
    } else {
        1
    }
}

/// Voci visibili: riga esplicita, poi file e simboli che contengono tutte le
/// parole cercate (come la palette comandi).
pub(crate) fn goto_anything_matches(state: &State) -> Vec<GotoTarget> {
    let query = state.goto_anything_query.trim().to_lowercase();
    if let Some((cached_query, generation, entries)) = state.goto_cache.borrow().as_ref()
        && *cached_query == query
        && *generation == state.goto_cache_generation
    {
        return entries.clone();
    }
    let mut out = Vec::new();
    if let Some((line, column)) = parse_goto_anything_line(&query) {
        out.push(GotoTarget::line(line, column));
    }
    if query.is_empty() {
        out.extend(state.goto_anything_all.iter().cloned());
    } else {
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut scorers: Vec<oxi_fuzzy::Scorer> = words
            .iter()
            .map(|word| oxi_fuzzy::Scorer::new(word))
            .collect();
        // Chiave di ranking calcolata una volta per voce (prima
        // `to_lowercase()` veniva rifatto a ogni confronto dell'ordinamento).
        let mut scored: Vec<((bool, u8), i32, GotoTarget)> = state
            .goto_anything_all
            .iter()
            .chain(state.goto_lsp_symbols.iter())
            .filter_map(|target| {
                let mut total = 0i32;
                for scorer in &mut scorers {
                    total += scorer.score_value(&target.haystack)?;
                }
                let source_rank = match &target.kind {
                    GotoKind::File(path) => goto_file_rank(path),
                    GotoKind::Line { .. } | GotoKind::Symbol { .. } => 0,
                };
                let rank = (
                    !target.primary().to_lowercase().contains(&query),
                    source_rank,
                );
                Some((rank, total, target.clone()))
            })
            .collect();
        // Ranking storico primario (nome sopra percorso, sorgenti sopra
        // artefatti di build); il punteggio fuzzy ordina a parità.
        scored.sort_by(|(rank_a, score_a, _), (rank_b, score_b, _)| {
            rank_a.cmp(rank_b).then_with(|| score_b.cmp(score_a))
        });
        out.extend(scored.into_iter().map(|(_, _, target)| target));
    }
    out.truncate(200);
    *state.goto_cache.borrow_mut() = Some((query, state.goto_cache_generation, out.clone()));
    out
}

/// Tutte le voci dell'overlay per lo stato corrente. Calcolate all'apertura:
/// i file e i simboli non cambiano mentre si digita il filtro.
pub(crate) fn goto_targets(state: &State) -> Vec<GotoTarget> {
    let mut targets: Vec<GotoTarget> = goto_project_files(state)
        .into_iter()
        .map(GotoTarget::file)
        .collect();
    let path = active_path(state);
    // Su un documento enorme niente copia integrale per i simboli:
    // il Vai a… resta disponibile per i file, senza i simboli LaTeX.
    let latex_ok = state
        .active_editor()
        .is_some_and(|editor| editor.len_bytes() <= 64 * 1024 * 1024);
    if latex_ok && let Some((latex_path, text, files)) = state.active_latex_sources() {
        push_latex_symbols(&mut targets, latex_path.as_ref(), &text, files);
    } else if state
        .active_editor()
        .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Markdown)
    {
        push_markdown_symbols(state, &mut targets, path);
    } else if let Some(tab) = state.active() {
        // File di codice: funzioni/classi del preset Function List anche
        // senza server LSP (il workspace/symbol LSP si aggiunge via query).
        let (items, _) = state.preset_outline_items(tab);
        for item in items.into_iter().take(400) {
            targets.push(GotoTarget::symbol(
                format!("{} ({})", item.name, item.kind),
                Some(item.file),
                item.line,
            ));
        }
    }
    targets
}

pub(crate) fn push_goto_file(files: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
    if !path.is_file() {
        return;
    }
    let key = path.canonicalize().unwrap_or_else(|_| path.clone());
    if seen.insert(key) {
        files.push(path);
    }
}

pub(crate) fn collect_goto_files(
    directory: &Path,
    depth: usize,
    files: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) {
    if depth > 4 || files.len() >= 600 {
        return;
    }
    let Ok(read) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if BROWSER_SKIP.contains(&name.as_ref()) {
                continue;
            }
            collect_goto_files(&path, depth + 1, files, seen);
        } else {
            push_goto_file(files, seen, path);
        }
    }
}

pub(crate) fn goto_project_files(state: &State) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for tab in state.model.snapshot().tabs.iter() {
        if let Some(path) = &tab.path {
            push_goto_file(&mut files, &mut seen, path.clone());
        }
    }
    for file in state.project.files() {
        push_goto_file(&mut files, &mut seen, file);
    }
    if let Some((_, _, latex_files)) = state.active_latex_sources() {
        for file in latex_files {
            push_goto_file(&mut files, &mut seen, file);
        }
    }
    let start = active_path(state)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| state.file_browser_root.clone());
    collect_goto_files(&start, 0, &mut files, &mut seen);
    files.sort_by(|a, b| {
        let name = |path: &PathBuf| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        name(a)
            .cmp(&name(b))
            .then_with(|| a.to_string_lossy().cmp(&b.to_string_lossy()))
    });
    files.truncate(600);
    files
}

pub(crate) fn push_latex_symbols(
    targets: &mut Vec<GotoTarget>,
    path: Option<&PathBuf>,
    text: &str,
    files: Vec<PathBuf>,
) {
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    let current = path.and_then(|path| path.canonicalize().ok());
    if files.is_empty() {
        sources.push(IndexedSource::new(path.cloned(), text.to_string()));
    }
    for file in files {
        let canonical = file.canonicalize().unwrap_or_else(|_| file.clone());
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let content = if current.as_ref() == Some(&canonical) {
            text.to_string()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.cloned());
    for section in &index.sections {
        targets.push(GotoTarget::symbol(
            format!("§ {} {}", section.icon, section.name),
            section.file.clone().or_else(|| path.cloned()),
            section.line as u64,
        ));
    }
    for definition in &index.definitions {
        if definition.kind == "label" {
            targets.push(GotoTarget::symbol(
                format!("\\label{{{}}}", definition.key),
                definition.file.clone().or_else(|| path.cloned()),
                definition.line as u64,
            ));
        }
    }
}

pub(crate) fn push_markdown_symbols(
    state: &State,
    targets: &mut Vec<GotoTarget>,
    path: Option<PathBuf>,
) {
    let Some(editor) = state.active_editor() else {
        return;
    };
    for (index, line) in editor.text().lines().enumerate() {
        let trimmed = line.trim_start();
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level == 0 || level > 6 {
            continue;
        }
        let name = trimmed[level..].trim();
        if name.is_empty() {
            continue;
        }
        targets.push(GotoTarget::symbol(
            format!("{} {name}", "#".repeat(level)),
            path.clone(),
            index as u64,
        ));
    }
}

pub(crate) fn run_goto_target(state: &mut State, target: GotoTarget) {
    use GotoKind::{File, Line, Symbol};
    state.goto_anything_open = false;
    state.set_editor_keyboard(true);
    match target.kind {
        File(path) => {
            let label = path.display().to_string();
            if state.open_path_at(path, 1, 1) {
                state.status = format!("Aperto {label}");
            } else {
                state.status = format!("Impossibile aprire {label}");
            }
        }
        Line { line, column } => {
            let Some(editor) = state.active_editor_mut() else {
                return;
            };
            let at = textops::offset_of_line(editor.text(), line as usize, column as usize);
            editor.set_selection(Selection::caret(ByteOffset(at as u64)));
            editor.ensure_cursor_visible();
            state.status = format!("Riga {line}:{column}");
        }
        Symbol { path, line } => {
            let moved = if let Some(path) = path {
                state.open_path_at(path, line + 1, 1)
            } else if let Some(editor) = state.active_editor_mut() {
                let at = editor.offset_for(line, 0);
                editor.set_selection(Selection::caret(at));
                editor.ensure_cursor_visible();
                true
            } else {
                false
            };
            if moved {
                state.status = format!("Riga {}", line + 1);
            } else {
                state.status = "Simbolo non raggiungibile".to_string();
            }
        }
    }
}

pub(crate) fn goto_anything_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let entries = goto_anything_matches(state);
    let mut list = column![].spacing(1);
    for (index, target) in entries.iter().take(14).enumerate() {
        let selected = index == state.goto_anything_selection;
        let selected_bg = if dark {
            Color::from_rgb(0.20, 0.42, 0.78)
        } else {
            Color::from_rgb(0.80, 0.87, 0.98)
        };
        let fg = if selected && dark {
            Color::WHITE
        } else {
            c.text
        };
        let item = container(
            text(target.label.clone())
                .size(13)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..Default::default()
                })
                .color(fg),
        )
        .width(Length::Fill)
        .padding(Padding::from([5.0, 10.0]));
        list = list.push(list_row_button(
            c,
            item,
            selected,
            Some(selected_bg),
            Msg::GotoAnythingRun(index),
        ));
    }
    if entries.is_empty() {
        list = list.push(
            container(
                text("Nessun file, riga o simbolo")
                    .size(12)
                    .color(c.text_dim),
            )
            .padding(Padding::from([5.0, 10.0])),
        );
    }
    let input = text_input(
        "File, riga[:colonna] o simbolo… (es. «doc», «12:5», «Introduzione»)",
        &state.goto_anything_query,
    )
    .style(qt_line_edit_style(c))
    .id(GOTO_ANYTHING_INPUT)
    .on_input(Msg::GotoAnythingInput)
    .on_submit(Msg::GotoAnythingSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let panel = container(
        column![
            text("Vai a…").size(13).color(c.text),
            input,
            list,
            text("Invio: apri  ·  ↑↓: scegli  ·  Esc: chiudi")
                .size(11)
                .color(c.text_dim),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(720.0))
    .padding(Padding::from(8))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::GotoAnythingClose)
    .into()
}

pub(crate) fn goto_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let total = state.active_editor().map_or(0, Editor::line_count);
    let input = text_input(
        &format!("Riga (1–{total}), opzionale :colonna"),
        &state.goto_query,
    )
    .style(qt_line_edit_style(c))
    .id(GOTO_INPUT)
    .on_input(Msg::GotoInput)
    .on_submit(Msg::GotoSubmit)
    .padding(Padding::from([6.0, 10.0]));
    let panel = container(
        column![
            text("Vai alla riga").size(13).color(c.text),
            input,
            text("Invio: vai  ·  Esc: chiudi")
                .size(11)
                .color(c.text_dim),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(380.0))
    .padding(Padding::from(10))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([60.0, 0.0])),
    )
    .on_press(Msg::GotoClose)
    .into()
}

pub(crate) fn prompt_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(prompt) = &state.prompt else {
        return Space::new().into();
    };
    // L'aggiornamento non chiede testo: niente campo (il cui placeholder
    // troncava il messaggio), hint come testo a capo e pulsante Aggiorna.
    let is_update = matches!(
        prompt.kind,
        PromptKind::UpdateInstall | PromptKind::UpdateRestart
    );
    let restart = prompt.kind == PromptKind::UpdateRestart;
    let input: Element<'_, Msg> = if is_update {
        text(prompt.hint.clone())
            .size(12)
            .color(c.text)
            .width(Length::Fill)
            .into()
    } else {
        let field = text_input(&prompt.hint, &prompt.value)
            .style(qt_line_edit_style(c))
            .id(PROMPT_INPUT)
            .on_input(Msg::PromptInput)
            .on_submit(Msg::PromptSubmit)
            .padding(Padding::from([6.0, 10.0]));
        if prompt.kind.integer() {
            row![
                setting_button("−", Msg::PromptStep(-1)),
                field,
                setting_button("+", Msg::PromptStep(1)),
            ]
            .spacing(6)
            .align_y(iced::alignment::Vertical::Center)
            .into()
        } else {
            field.into()
        }
    };
    let panel = container(
        column![
            row![
                text(prompt.title.clone())
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill),
                setting_button("✕", Msg::PromptClose),
            ]
            .align_y(iced::alignment::Vertical::Center)
            .spacing(8),
            settings_divider(c),
            input,
            row![
                Space::new().width(Length::Fill),
                settings_button(
                    c,
                    if restart { "Più tardi" } else { "Annulla" },
                    Msg::PromptClose,
                ),
                settings_button(
                    c,
                    if restart {
                        "Riavvia ora"
                    } else if is_update {
                        "Aggiorna"
                    } else {
                        "OK"
                    },
                    Msg::PromptSubmit,
                ),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(PROMPT_W))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    modal_layer(panel.into(), dark, Msg::PromptClose)
}

/// Dialogo «Aiuto contestuale»: ricerca nell'indice del manuale.
pub(crate) fn help_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(help) = &state.help else {
        return Space::new().into();
    };
    let input = text_input("Cerca un argomento nel manuale…", &help.query)
        .style(qt_line_edit_style(c))
        .id(HELP_INPUT)
        .on_input(Msg::HelpQuery)
        .on_submit(Msg::HelpPick(0))
        .padding(Padding::from([6.0, 10.0]));
    let mut list = column![].spacing(3);
    for (index, entry) in help.entries.iter().enumerate() {
        list = list.push(dialog_option_button(
            c,
            text(entry.label.clone())
                .size(11)
                .color(c.text)
                .width(Length::Fill),
            Msg::HelpPick(index),
        ));
    }
    if help.entries.is_empty() {
        list = list.push(
            text("Nessun argomento trovato nel manuale")
                .size(11)
                .color(c.text_dim),
        );
    }
    let panel = container(
        column![
            row![
                text("Aiuto contestuale")
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill),
                setting_button("✕", Msg::HelpClose),
            ]
            .align_y(iced::alignment::Vertical::Center)
            .spacing(8),
            settings_divider(c),
            input,
            scrollable(list).height(Length::Fixed(340.0)),
            text("Invio: apri la prima voce  ·  Esc: chiudi")
                .size(10)
                .color(c.text_dim),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(640.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    modal_layer(panel.into(), dark, Msg::HelpClose)
}

/// Aggiorna il tooltip LaTeX dal puntatore: comando/ambiente sotto la
/// cella, opzione attiva dentro `[...]`, documentazione statica o
/// definizione locale del documento. Fuori dal LaTeX non mostra nulla.
pub(crate) fn update_latex_hover(state: &mut State, line: u64, column: u64) {
    state.latex_hover = None;
    state.latex_hover_option = None;
    if line == u64::MAX {
        return;
    }
    let Some(tab) = state.active() else {
        return;
    };
    let Some((revision, offset, piecewise)) = state.active_editor().and_then(|editor| {
        if editor.highlight_mode() != HighlightMode::Latex {
            return None;
        }
        Some((
            editor.revision(),
            editor.offset_for(line, column).0 as usize,
            editor.is_piecewise(),
        ))
    }) else {
        return;
    };
    let need_scan = !matches!(
        &state.latex_custom_defs,
        Some((cached_tab, cached_revision, _))
            if *cached_tab == tab && *cached_revision == revision
    );
    if need_scan && !piecewise {
        let defs = if state.settings.latex_user_constructs() {
            let file_name = crate::active_path(state).and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
            state
                .active_editor()
                .map(|editor| {
                    latex_tooltips::scan_custom_definitions(editor.text(), file_name.as_deref())
                })
                .unwrap_or_default()
        } else {
            latex_tooltips::CustomDefinitions::default()
        };
        state.latex_custom_defs = Some((tab, revision, defs));
    }
    let result = {
        let Some(editor) = state.active_editor() else {
            return;
        };
        let empty = latex_tooltips::CustomDefinitions::default();
        let custom = match &state.latex_custom_defs {
            Some((cached_tab, cached_revision, defs))
                if *cached_tab == tab && *cached_revision == revision =>
            {
                defs
            }
            _ => &empty,
        };
        latex_tooltips::entry_at_with_custom(editor.text(), offset, custom)
    };
    if let Some((command, entry, active_option)) = result {
        state.latex_hover = Some((command, entry));
        state.latex_hover_option = active_option;
    }
}

pub(crate) fn latex_tooltip_style(c: Chrome, dark: bool) -> container::Style {
    container::Style {
        background: Some(Background::Color(if dark {
            c.panel_alt
        } else {
            Color::from_rgb(0.99, 0.96, 0.84)
        })),
        border: Border {
            color: if dark {
                c.border
            } else {
                Color::from_rgb(0.78, 0.68, 0.0)
            },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Rende leggibile in testo semplice il markdown dell'hover LSP (via
/// backtick, grassetti, titoli e recinti di codice).
fn clean_hover_markdown(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            continue;
        }
        let cleaned = trimmed.trim_start_matches('#').trim();
        let cleaned = cleaned.replace("**", "").replace("__", "").replace('`', "");
        let cleaned = if let Some(rest) = cleaned.strip_prefix("- ") {
            format!("• {rest}")
        } else {
            cleaned
        };
        if cleaned.is_empty() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&cleaned);
        out.push('\n');
    }
    out.trim_end().to_string()
}

/// Tooltip dell'hover LSP (file di codice), ancorato al puntatore e tenuto
/// dentro la finestra; il testo è limitato alle prime righe utili.
pub(crate) fn lsp_hover_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(hover_text) = &state.lsp_hover else {
        return Space::new().into();
    };
    const MAX_LINES: usize = 16;
    const MAX_CHARS: usize = 1200;
    let cleaned = clean_hover_markdown(hover_text);
    let mut body_text = String::new();
    for line in cleaned.lines().take(MAX_LINES) {
        let line = line.trim_end();
        if !body_text.is_empty() {
            body_text.push('\n');
        }
        let remaining = MAX_CHARS.saturating_sub(body_text.len());
        if line.len() <= remaining {
            body_text.push_str(line);
        } else {
            body_text.extend(line.chars().take(remaining));
            body_text.push('…');
            break;
        }
    }
    let panel = container(text(body_text).size(12).font(Font::MONOSPACE).color(c.text))
        .width(Length::Fixed(520.0))
        .padding(Padding::from(10))
        .style(move |_| latex_tooltip_style(c, dark));
    let width = 536.0;
    let (pointer_x, pointer_y) = state.pointer_pos;
    let x = (pointer_x + 16.0).min((state.window_size.0 - width).max(0.0));
    let y = (pointer_y + 18.0).min((state.window_size.1 - 220.0).max(0.0));
    column![
        Space::new().height(Length::Fixed(y)),
        row![Space::new().width(Length::Fixed(x)), panel],
    ]
    .into()
}

/// Righe del blocco «codice» in cima al tooltip LaTeX: le firme (anche
/// varianti come `\includegraphics*`) e, se distinta, l'esempio d'uso
/// concreto. Il secondo valore indica se la riga è una firma (in grassetto).
pub(crate) fn latex_tooltip_code_lines(entry: &latex_tooltips::Entry) -> Vec<(&str, bool)> {
    let signature = entry.signature.trim();
    let example = entry.example.trim();
    let mut lines = Vec::new();
    if !signature.is_empty() {
        lines.push((signature, true));
    }
    for variant in &entry.variants {
        let variant = variant.trim();
        if !variant.is_empty()
            && variant != signature
            && !lines.iter().any(|(line, _)| *line == variant)
        {
            lines.push((variant, true));
        }
    }
    if !example.is_empty()
        && example != signature
        && !lines.iter().any(|(line, _)| *line == example)
    {
        lines.push((example, false));
    }
    lines
}

const MAX_TOOLTIP_OPTIONS: usize = 18;

/// Riga leggibile di un'opzione: `• width (lunghezza) — descrizione`.
pub(crate) fn latex_tooltip_option_line(option: &latex_tooltips::OptionDoc) -> String {
    let mut line = format!("• {}", option.name);
    if !option.arg.is_empty() {
        line.push_str(&format!(" ({})", option.arg));
    }
    if !option.description.is_empty() {
        line.push_str(&format!(" — {}", option.description));
    }
    line
}

/// Opzioni da mostrare nel tooltip (limitate per non coprire la finestra),
/// garantendo la chiave attiva sotto il puntatore; il secondo valore è il
/// numero di opzioni nascoste.
pub(crate) fn latex_tooltip_visible_options<'a>(
    entry: &'a latex_tooltips::Entry,
    active_option: Option<&str>,
) -> (Vec<&'a latex_tooltips::OptionDoc>, usize) {
    let total = entry.options.len();
    if total <= MAX_TOOLTIP_OPTIONS {
        return (entry.options.iter().collect(), 0);
    }
    let mut shown: Vec<&latex_tooltips::OptionDoc> =
        entry.options.iter().take(MAX_TOOLTIP_OPTIONS).collect();
    if let Some(active) = active_option
        && !shown
            .iter()
            .any(|option| option.name.eq_ignore_ascii_case(active))
        && let Some(found) = entry
            .options
            .iter()
            .find(|option| option.name.eq_ignore_ascii_case(active))
        && let Some(last) = shown.last_mut()
    {
        *last = found;
    }
    let hidden = total.saturating_sub(shown.len());
    (shown, hidden)
}

/// Riquadro della documentazione del comando LaTeX, ancorato al puntatore
/// e tenuto dentro la finestra. Segue lo stile dell'hover di VS Code: in
/// alto il blocco monospaziato con firma ed esempio d'uso, in basso la
/// descrizione, il pacchetto e il nome del comando.
pub(crate) fn latex_tooltip_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some((command, entry)) = &state.latex_hover else {
        return Space::new().into();
    };
    let active_option = state.latex_hover_option.as_deref();
    let code_lines = latex_tooltip_code_lines(entry);
    let (visible_options, hidden_options) = latex_tooltip_visible_options(entry, active_option);
    let mut code = column![].spacing(4);
    for (line, is_signature) in &code_lines {
        let font = if *is_signature {
            Font {
                weight: iced::font::Weight::Bold,
                ..Font::MONOSPACE
            }
        } else {
            Font::MONOSPACE
        };
        code = code.push(text((*line).to_string()).size(12).font(font).color(c.text));
    }
    let code_bg = if dark {
        color_mix(c.panel_alt, c.text, 0.10)
    } else {
        color_mix(Color::WHITE, Color::from_rgb(0.78, 0.68, 0.0), 0.14)
    };
    let code_border = if dark {
        c.border
    } else {
        Color::from_rgb(0.82, 0.74, 0.35)
    };
    let code_block = container(code)
        .width(Length::Fill)
        .padding(Padding::from([8, 10]))
        .style(move |_| container::Style {
            background: Some(Background::Color(code_bg)),
            border: Border {
                color: code_border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
    let mut body = column![code_block].spacing(8);
    if !entry.description.is_empty() {
        body = body.push(text(entry.description.clone()).size(12).color(c.text));
    }
    if !entry.options.is_empty() {
        let accent = if dark {
            Color::from_rgb(0.95, 0.80, 0.30)
        } else {
            Color::from_rgb(0.55, 0.42, 0.0)
        };
        let mut options_column = column![
            text("Opzioni")
                .size(11)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::default()
                })
                .color(c.text_dim)
        ]
        .spacing(3);
        for option in &visible_options {
            let active =
                active_option.is_some_and(|value| value.eq_ignore_ascii_case(&option.name));
            let line = latex_tooltip_option_line(option);
            let line = if active {
                line.replacen('•', "▸", 1)
            } else {
                line
            };
            let font = if active {
                Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::default()
                }
            } else {
                Font::default()
            };
            options_column = options_column.push(text(line).size(11).font(font).color(if active {
                accent
            } else {
                c.text
            }));
        }
        if hidden_options > 0 {
            options_column = options_column.push(
                text(format!("… e altre {hidden_options} opzioni"))
                    .size(10)
                    .color(c.text_dim),
            );
        }
        body = body.push(options_column);
    }
    let mut footer = row![]
        .spacing(12)
        .align_y(iced::alignment::Vertical::Center);
    if !entry.package.is_empty() {
        footer = footer.push(
            text(format!("Pacchetto: {}", entry.package))
                .size(10)
                .color(c.text_dim),
        );
    }
    if !entry.source.is_empty() {
        footer = footer.push(text(entry.source.clone()).size(10).color(c.text_dim));
    }
    footer = footer.push(Space::new().width(Length::Fill));
    footer = footer.push(
        text(format!("\\{command}"))
            .size(10)
            .font(Font::MONOSPACE)
            .color(c.text_dim),
    );
    body = body.push(footer);
    let panel = container(body)
        .width(Length::Fixed(520.0))
        .padding(Padding::from(12))
        .style(move |_| latex_tooltip_style(c, dark));
    let width = 536.0;
    let (pointer_x, pointer_y) = state.pointer_pos;
    let x = (pointer_x + 16.0).min((state.window_size.0 - width).max(0.0));
    // Stima prudente dell'altezza per non uscire dal bordo inferiore anche
    // con esempi, descrizioni e opzioni su più righe.
    let code_rows: usize = code_lines
        .iter()
        .map(|(line, _)| {
            line.lines()
                .map(|part| part.chars().count().div_ceil(64).max(1))
                .sum::<usize>()
        })
        .sum();
    let desc_rows: usize = entry
        .description
        .lines()
        .map(|line| line.chars().count().div_ceil(78).max(1))
        .sum::<usize>()
        .max(1);
    let option_rows: usize = if visible_options.is_empty() {
        0
    } else {
        1 + visible_options
            .iter()
            .map(|option| {
                latex_tooltip_option_line(option)
                    .chars()
                    .count()
                    .div_ceil(76)
                    .max(1)
            })
            .sum::<usize>()
            + usize::from(hidden_options > 0)
    };
    let height = 64.0
        + code_rows as f32 * 17.0
        + desc_rows as f32 * 17.0
        + option_rows as f32 * 15.0
        + if option_rows > 0 { 8.0 } else { 0.0 };
    let y = (pointer_y + 18.0).min((state.window_size.1 - height).max(0.0));
    column![
        Space::new().height(Length::Fixed(y)),
        row![Space::new().width(Length::Fixed(x)), panel],
    ]
    .into()
}

/// Riga-bottone del selettore: pannello cliccabile sempre delimitato
/// (fondo e bordo), con freccia a destra per indicare che apre/choosing.
fn chooser_row<'a>(c: Chrome, content: Element<'a, Msg>, on_pick: Msg) -> Element<'a, Msg> {
    let content: Element<'a, Msg> = row![
        container(content)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Left),
        text("›").size(15).color(c.text_dim),
    ]
    .spacing(8)
    .align_y(iced::alignment::Vertical::Center)
    .into();
    dialog_option_button(c, content, on_pick)
}

/// Descrizione breve per i formati di «Esporta come…» (chiave: estensione).
fn export_format_hint(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "docx" => "Documento Word",
        "odt" => "Testo OpenDocument",
        "html" => "Pagina web",
        "tex" => "Sorgente LaTeX",
        _ => return None,
    })
}

pub(crate) fn chooser_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(chooser) = &state.chooser else {
        return Space::new().into();
    };
    let is_export = chooser.kind == ChooserKind::ExportFormat;
    let searchable = matches!(
        chooser.kind,
        ChooserKind::Symbols
            | ChooserKind::LatexWizard
            | ChooserKind::Citation
            | ChooserKind::BibWizard
            | ChooserKind::Theme
            | ChooserKind::Language
            | ChooserKind::ExternalTools
    );
    let query = chooser.filter.trim().to_lowercase();
    let mut list = column![].spacing(2);
    let mut shown = 0usize;
    for (index, label) in chooser.items.iter().enumerate() {
        if searchable && !query.is_empty() && !label.to_lowercase().contains(&query) {
            continue;
        }
        shown += 1;
        let content: Element<'_, Msg> = if is_export {
            let ext = chooser.data.get(index).map(String::as_str).unwrap_or("");
            let head: Element<'_, Msg> = row![
                text(label.clone()).size(13).color(c.text),
                Space::new().width(Length::Fill),
                text(format!(".{ext}"))
                    .size(11)
                    .color(c.text_dim)
                    .font(Font::MONOSPACE),
            ]
            .align_y(iced::alignment::Vertical::Center)
            .into();
            match export_format_hint(ext) {
                Some(hint) => column![head, text(hint).size(11).color(c.text_dim)]
                    .spacing(1)
                    .into(),
                None => head,
            }
        } else {
            text(label.clone()).size(12).color(c.text).into()
        };
        list = list.push(chooser_row(c, content, Msg::ChooserPick(index)));
    }
    if searchable && shown == 0 {
        list = list.push(
            container(text("Nessun risultato").size(12).color(c.text_dim))
                .padding(Padding::from([8.0, 4.0])),
        );
    }
    let mut body = column![].spacing(10);
    body = body.push(
        row![
            text(chooser.title.clone())
                .size(14)
                .color(c.text)
                .width(Length::Fill),
            setting_button("✕", Msg::ChooserClose),
        ]
        .align_y(iced::alignment::Vertical::Center)
        .spacing(8),
    );
    body = body.push(settings_divider(c));
    if searchable {
        body = body.push(
            text_input("Filtra…", &chooser.filter)
                .on_input(Msg::ChooserFilter)
                .style(qt_line_edit_style(c))
                .padding(Padding::from([5.0, 8.0]))
                .width(Length::Fill),
        );
    }
    body = body.push(list);
    body = body.push(
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "Annulla", Msg::ChooserClose),
        ]
        .spacing(8),
    );
    let panel = container(body)
        .width(Length::Fixed(if is_export { 460.0 } else { 420.0 }))
        .padding(Padding::from(16))
        .style(move |_| overlay_style(c, dark));
    modal_layer(panel.into(), dark, Msg::ChooserClose)
}

pub(crate) fn info_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some((title, body)) = &state.info else {
        return Space::new().into();
    };
    let editor = iced::widget::text_editor(&state.info_editor)
        .size(12)
        .font(Font::MONOSPACE)
        .height(Length::Shrink)
        .padding(Padding::from([2.0, 4.0]))
        .style(move |_, _| iced::widget::text_editor::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            placeholder: c.text_dim,
            value: c.text,
            selection: Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35),
        })
        .on_action(Msg::InfoAction);
    let panel = container(
        column![
            row![
                text(title.clone()).size(15).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Copia output", Msg::CopyText(body.clone())),
                settings_button(c, "Salva", Msg::InfoSave),
                settings_button(c, "Chiudi", Msg::InfoClose),
            ]
            .spacing(8)
            .align_y(iced::alignment::Vertical::Center),
            settings_divider(c),
            scrollable(editor).height(Length::Shrink),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(720.0))
    .max_height(state.window_size.1 - 120.0)
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    modal_layer(panel.into(), dark, Msg::InfoClose)
}
