//! Dialoghi degli strumenti: colori, scorciatoie, convertitori, regex, AI, temi.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Overlay «Selettore colore» (traduttore upstream): input con
/// anteprima e rappresentazioni CSS/RGB/HSL inseribili o copiabili.
pub(crate) fn color_picker_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(picker) = &state.color_picker else {
        return Space::new().into();
    };
    let parsed = tools::parse_color_input(&picker.input);
    let representations: Vec<(&str, Option<String>)> = match parsed {
        Some((r, g, b)) => vec![
            (
                "Nome CSS",
                css_colors::name_for_rgb(r, g, b).map(str::to_string),
            ),
            ("HEX maiuscolo", Some(format!("#{r:02X}{g:02X}{b:02X}"))),
            ("HEX minuscolo", Some(format!("#{r:02x}{g:02x}{b:02x}"))),
            ("RGB", Some(format!("rgb({r}, {g}, {b})"))),
            ("RGB %", Some(tools::rgb_percent_string(r, g, b))),
            ("HSL", Some(tools::hsl_string(r, g, b))),
        ],
        None => vec![
            ("Nome CSS", None),
            ("HEX maiuscolo", None),
            ("HEX minuscolo", None),
            ("RGB", None),
            ("RGB %", None),
            ("HSL", None),
        ],
    };
    let mut rows = column![].spacing(6);
    for (label, value) in &representations {
        let mut row = row![
            text(label.to_string())
                .size(12)
                .color(c.text_dim)
                .width(Length::Fixed(110.0)),
            text(value.clone().unwrap_or_else(|| "—".to_string()))
                .size(13)
                .color(c.text)
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if let Some(value) = value {
            row = row.push(settings_button(
                c,
                "Inserisci",
                Msg::ColorInsert(value.clone()),
            ));
            row = row.push(settings_button(c, "Copia", Msg::ColorCopy(value.clone())));
        }
        rows = rows.push(row);
    }
    let swatch_color = parsed.map(|(r, g, b)| Color::from_rgb8(r, g, b));
    let panel = container(
        column![
            row![
                text("Selettore colore").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColorClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                text_input("Colore (#RGB, nome CSS, rgb(…))", &picker.input)
                    .style(qt_line_edit_style(c))
                    .id(COLOR_INPUT)
                    .on_input(Msg::ColorInput)
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
                container(
                    Space::new()
                        .width(Length::Fixed(28.0))
                        .height(Length::Fixed(28.0))
                )
                .style(move |_| container::Style {
                    background: swatch_color.map(Background::Color),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            if parsed.is_none() {
                text("Colore non valido").size(12).color(c.text_dim)
            } else {
                text("Rappresentazioni:").size(12).color(c.text_dim)
            },
            rows,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ColorClose)
    .into()
}

/// Overlay «Editor scorciatoie» a tabella come il dialogo upstream.
pub(crate) fn keybinding_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(keybinding) = &state.keybinding else {
        return Space::new().into();
    };
    let error_color = Color::from_rgb(0.92, 0.29, 0.28);
    let selected_bg = if dark {
        Color::from_rgb8(0x2b, 0x36, 0x46)
    } else {
        Color::from_rgb8(0xd8, 0xe6, 0xf7)
    };
    let mut rows = column![].spacing(1);
    for &index in keybinding.filtered.iter().take(400) {
        let Some(row) = keybinding.rows.get(index) else {
            continue;
        };
        let selected = keybinding.selected == Some(index);
        let line = row![
            text(row.label.clone())
                .size(12)
                .color(c.text)
                .width(Length::Fill),
            text(if row.current.is_empty() {
                "—".to_string()
            } else {
                row.current.clone()
            })
            .size(12)
            .font(Font::MONOSPACE)
            .color(c.text)
            .width(Length::Fixed(160.0)),
            text(if row.default.is_empty() {
                "—".to_string()
            } else {
                row.default.clone()
            })
            .size(12)
            .font(Font::MONOSPACE)
            .color(c.text_dim)
            .width(Length::Fixed(160.0)),
        ]
        .spacing(8);
        let entry = mouse_area(
            container(line)
                .padding(Padding::from([3.0, 6.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: selected.then_some(Background::Color(selected_bg)),
                    ..Default::default()
                }),
        )
        .on_press(Msg::KeybindingSelect(index));
        rows = rows.push(entry);
    }
    let panel = container(
        column![
            row![
                text("Editor scorciatoie").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::KeybindingCancel),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text_input("Filtra azioni o scorciatoie", &keybinding.filter)
                .style(qt_line_edit_style(c))
                .on_input(Msg::KeybindingFilter)
                .padding(Padding::from([6.0, 10.0])),
            row![
                text("Azione")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fill),
                text("Scorciatoia")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(160.0)),
                text("Predefinita")
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(160.0)),
            ]
            .spacing(8),
            scrollable(rows).height(Length::Fixed(380.0)),
            row![
                text_input("Nuova scorciatoia", &keybinding.draft)
                    .style(qt_line_edit_style(c))
                    .on_input(Msg::KeybindingDraft)
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
                settings_button(
                    c,
                    if keybinding.capturing {
                        "Premi…"
                    } else {
                        "Cattura"
                    },
                    Msg::KeybindingCapture
                ),
                settings_button(c, "Assegna", Msg::KeybindingAssign),
                settings_button(c, "Rimuovi", Msg::KeybindingRemove),
                settings_button(c, "Ripristina voce", Msg::KeybindingResetOne),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
            {
                let message: Element<'_, Msg> = if keybinding.conflict.is_empty() {
                    Space::new().height(Length::Fixed(0.0)).into()
                } else {
                    text(keybinding.conflict.clone())
                        .size(12)
                        .color(error_color)
                        .into()
                };
                message
            },
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Ripristina tutto", Msg::KeybindingResetAll),
                settings_button(c, "Annulla", Msg::KeybindingCancel),
                settings_button(c, "OK", Msg::KeybindingOk),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(900.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::KeybindingCancel)
    .into()
}

/// Overlay «Statistiche colonna» con la tabella del dialogo upstream.
pub(crate) fn column_stats_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(column_stats) = &state.column_stats else {
        return Space::new().into();
    };
    let mut table = column![].spacing(4);
    for (label, value) in &column_stats.stats.rows {
        table = table.push(
            row![
                text(label.clone())
                    .size(13)
                    .color(c.text)
                    .width(Length::Fill),
                text(value.clone())
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(c.text)
                    .width(Length::Fixed(180.0)),
            ]
            .spacing(8),
        );
    }
    if column_stats.stats.rows.is_empty() {
        table = table.push(text("Nessun numero nel testo.").size(13).color(c.text_dim));
    }
    let panel = container(
        column![
            row![
                text("Statistiche colonna").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColumnStatsClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text(format!(
                "Ambito: {}  —  {} numeri trovati",
                column_stats.scope, column_stats.stats.numbers
            ))
            .size(11)
            .color(c.text_dim),
            scrollable(table).height(Length::Fixed(300.0)),
            row![
                settings_button(c, "Copia tutto", Msg::ColumnStatsCopy),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColumnStatsClose),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(480.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ColumnStatsClose)
    .into()
}

/// Overlay «Converti testo» con le cinque schede del dialogo upstream.
pub(crate) fn text_converter_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(converter) = &state.text_converter else {
        return Space::new().into();
    };
    const KINDS: [&str; 5] = ["ROT13", "URL", "Base64", "HTML entities", "Hex"];
    const ENCODE: [&str; 5] = [
        "ROT13 →/←",
        "URL encode →",
        "Base64 encode →",
        "HTML escape →",
        "HEX encode →",
    ];
    const DECODE: [&str; 5] = [
        "ROT13 →/←",
        "← URL decode",
        "← Base64 decode",
        "← HTML unescape",
        "← HEX decode",
    ];
    let mut tabs: iced::widget::Row<'_, Msg> = row![].spacing(6).align_y(iced::Alignment::Center);
    for (index, label) in KINDS.iter().enumerate() {
        tabs = tabs.push(dynamic_button(
            c,
            &format!(
                "{} {label}",
                if converter.kind == index { "•" } else { " " }
            ),
            Msg::TextConverterKind(index as u8),
        ));
    }
    let error_color = Color::from_rgb(0.92, 0.29, 0.28);
    let panel = container(
        column![
            row![
                text("Converti testo").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::TextConverterClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            tabs,
            text("Testo di input").size(12).color(c.text_dim),
            iced::widget::text_editor(&converter.input)
                .placeholder("Testo da convertire")
                .on_action(Msg::TextConverterText)
                .height(Length::Fixed(150.0))
                .padding(Padding::from([6.0, 8.0])),
            row![
                dynamic_button(c, ENCODE[converter.kind], Msg::TextConverterRun(true)),
                dynamic_button(c, DECODE[converter.kind], Msg::TextConverterRun(false)),
                Space::new().width(Length::Fill),
                settings_button(c, "Scambia", Msg::TextConverterSwap),
                settings_button(c, "Copia output", Msg::TextConverterCopy),
            ]
            .spacing(8),
            text("Risultato").size(12).color(c.text_dim),
            scrollable(
                text(converter.output.clone())
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text)
            )
            .height(Length::Fixed(150.0)),
            {
                let status: Element<'_, Msg> = if converter.status.is_empty() {
                    Space::new().height(Length::Fixed(0.0)).into()
                } else {
                    text(converter.status.clone())
                        .size(12)
                        .color(error_color)
                        .into()
                };
                status
            },
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::TextConverterClose),
            ],
        ]
        .spacing(10),
    )
    .width(Length::Fixed(680.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::TextConverterClose)
    .into()
}

/// Overlay «Genera testo segnaposto» con le opzioni del dialogo upstream.
pub(crate) fn lorem_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(lorem) = &state.lorem else {
        return Space::new().into();
    };
    let counter = |label: &'static str, value: usize, which: u8| {
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(170.0)),
            settings_button(c, "−", Msg::LoremAdjust(which, -1)),
            text(value.to_string())
                .size(14)
                .color(c.text)
                .width(Length::Fixed(34.0)),
            settings_button(c, "+", Msg::LoremAdjust(which, 1)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center)
    };
    let separator = |label: &'static str, index: u8| {
        dynamic_button(
            c,
            &format!(
                "{} {label}",
                if lorem.separator == index as usize {
                    "☑"
                } else {
                    "☐"
                }
            ),
            Msg::LoremSeparator(index),
        )
    };
    let panel = container(
        column![
            row![
                text("Genera testo segnaposto").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::LoremClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text("Opzioni").size(12).color(c.text_dim),
            counter("Paragrafi", lorem.paragraphs, 0),
            counter("Frasi per paragrafo", lorem.sentences, 1),
            row![
                text("Separatore")
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(170.0)),
                separator("Riga vuota", 0),
                separator("A capo", 1),
                separator("Nessuno", 2),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
            dynamic_button(
                c,
                &format!(
                    "{} Primo paragrafo classico",
                    if lorem.classic_first { "☑" } else { "☐" }
                ),
                Msg::LoremClassic(!lorem.classic_first),
            ),
            text("Anteprima").size(12).color(c.text_dim),
            scrollable(
                text(lorem.preview.clone())
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text)
            )
            .height(Length::Fixed(240.0)),
            row![
                settings_button(c, "Genera", Msg::LoremGenerate),
                Space::new().width(Length::Fill),
                settings_button(c, "Inserisci", Msg::LoremInsert),
                settings_button(c, "Chiudi", Msg::LoremClose),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(640.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::LoremClose)
    .into()
}

/// Overlay «Convertitore numerico»: quattro campi sincronizzati come il
/// dialogo upstream (decimale, esadecimale, binario, ottale).
pub(crate) fn number_converter_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(converter) = &state.number_converter else {
        return Space::new().into();
    };
    let row_for = |label: &'static str, index: usize| {
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(110.0)),
            text_input("", &converter.fields[index])
                .style(qt_line_edit_style(c))
                .font(Font::MONOSPACE)
                .on_input(move |value| Msg::NumberConverterInput(index as u8, value))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let panel = container(
        column![
            row![
                text("Convertitore numerico").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::NumberConverterClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row_for("Decimale", 0),
            row_for("Esadecimale", 1),
            row_for("Binario", 2),
            row_for("Ottale", 3),
            text("Un campo non valido svuota gli altri, come nell'oracle.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Pulisci", Msg::NumberConverterClear),
                settings_button(c, "Chiudi", Msg::NumberConverterClose),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(420.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::NumberConverterClose)
    .into()
}

/// Riferimento sintassi sempre visibile a destra (testo upstream).
pub(crate) const REGEX_SYNTAX_REFERENCE: &str = "\
CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n";

/// Overlay «Tester espressioni regolari» con risultati live.
pub(crate) fn regex_tester_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(tester) = &state.regex_tester else {
        return Space::new().into();
    };
    let error_color = Color::from_rgb(0.92, 0.29, 0.28);
    let mut matches = String::new();
    const MAX_ROWS: usize = 200;
    for (index, matched) in tester.report.matches.iter().take(MAX_ROWS).enumerate() {
        matches.push_str(&format!(
            "{}. \"{}\"  [{}..{}]\n",
            index + 1,
            matched.text,
            matched.start,
            matched.end
        ));
        for group in &matched.groups {
            matches.push_str(&format!(
                "   └ gruppo {}: {}\n",
                group.index,
                group.text.as_deref().unwrap_or("None")
            ));
        }
    }
    if tester.report.matches.len() > MAX_ROWS {
        matches.push_str("…\n");
    }
    if matches.is_empty() {
        matches.push_str("Nessun match.\n");
    }
    let error = tester.report.error.clone().unwrap_or_default();
    let (replacement_text, replacement_is_error) = match &tester.report.replacement {
        None => (String::new(), false),
        Some(Ok(text)) => (text.clone(), false),
        Some(Err(error)) => (error.clone(), true),
    };
    let flag = |label: &str, active: bool, message: Msg| {
        dynamic_button(
            c,
            &format!("{} {label}", if active { "☑" } else { "☐" }),
            message,
        )
    };
    let flags_row = row![
        flag(
            "Ignora maiuscole (i)",
            tester.flags.ignore_case,
            Msg::RegexTesterToggleFlag(0, !tester.flags.ignore_case),
        ),
        flag(
            "Multiriga (m)",
            tester.flags.multiline,
            Msg::RegexTesterToggleFlag(1, !tester.flags.multiline),
        ),
        flag(
            "Punto=tutto (s)",
            tester.flags.dot_all,
            Msg::RegexTesterToggleFlag(2, !tester.flags.dot_all),
        ),
        flag(
            "Verbose (x)",
            tester.flags.verbose,
            Msg::RegexTesterToggleFlag(3, !tester.flags.verbose),
        ),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let left = column![
        text("Pattern").size(12).color(c.text_dim),
        text_input("Regex (es. (\\w+)\\s+(\\d+))", &tester.pattern)
            .style(qt_line_edit_style(c))
            .id(REGEX_TESTER_INPUT)
            .on_input(Msg::RegexTesterInput)
            .padding(Padding::from([6.0, 10.0])),
        flags_row,
        {
            let error_element: Element<'_, Msg> = if error.is_empty() {
                Space::new().height(Length::Fixed(0.0)).into()
            } else {
                text(error).size(12).color(error_color).into()
            };
            error_element
        },
        text("Sostituzione (backreference)")
            .size(12)
            .color(c.text_dim),
        text_input(
            "Replace (es. \\1 - \\2 oppure \\g<nome>)",
            &tester.replacement
        )
        .style(qt_line_edit_style(c))
        .on_input(Msg::RegexTesterReplace)
        .padding(Padding::from([6.0, 10.0])),
        text("Testo di test").size(12).color(c.text_dim),
        iced::widget::text_editor(&tester.text)
            .placeholder("Incolla qui il testo su cui testare la regex...")
            .on_action(Msg::RegexTesterText)
            .height(Length::Fixed(130.0))
            .padding(Padding::from([6.0, 8.0])),
        text(tester.report.count_label()).size(12).color(c.text),
        {
            let limit: Element<'_, Msg> =
                if tester.report.truncated || tester.report.limited_matches {
                    text(format!(
                        "(campione max {} caratteri, primi {} match)",
                        tools::REGEX_TEST_MAX_CHARS,
                        tools::REGEX_TEST_MAX_MATCHES
                    ))
                    .size(10)
                    .color(c.text_dim)
                    .into()
                } else {
                    Space::new().height(Length::Fixed(0.0)).into()
                };
            limit
        },
        scrollable(text(matches).size(11).font(Font::MONOSPACE).color(c.text))
            .height(Length::Fixed(120.0)),
        text("Risultato sostituzione:").size(12).color(c.text_dim),
        scrollable(text(replacement_text).size(11).font(Font::MONOSPACE).color(
            if replacement_is_error {
                error_color
            } else {
                c.text
            }
        ))
        .height(Length::Fixed(70.0)),
        row![
            settings_button(c, "Copia pattern", Msg::RegexTesterCopy),
            settings_button(c, "Pulisci tutto", Msg::RegexTesterClear),
            Space::new().width(Length::Fill),
            settings_button(c, "Chiudi", Msg::RegexTesterClose),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(8);
    let reference = column![
        text("Riferimento sintassi").size(13).color(c.text),
        scrollable(
            text(REGEX_SYNTAX_REFERENCE)
                .size(10)
                .font(Font::MONOSPACE)
                .color(c.text_dim)
        )
        .height(Length::Fill),
    ]
    .spacing(6);
    let panel = container(
        column![
            row![
                text("Tester espressioni regolari").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::RegexTesterClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            row![
                container(left).width(Length::Fill),
                container(reference).width(Length::Fixed(250.0)),
            ]
            .spacing(16),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(880.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::RegexTesterClose)
    .into()
}

/// Overlay «Impostazioni LanguageTool» (come il dialogo plugin
/// upstream): endpoint HTTP, comando del server locale, lingua e
/// limite caratteri; persistiti in `languagetool/*`.
/// Dialogo «Impostazioni AI»: endpoint/modello nelle impostazioni, chiave
/// API nel file segreti dedicato (0600). Campo vuoto = non cambiare.
pub(crate) fn ai_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let field = |label: &'static str, value: &str, index: u8| {
        let id = match index {
            0 => AI_ENDPOINT_INPUT,
            1 => AI_MODEL_INPUT,
            _ => AI_KEY_INPUT,
        };
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            text_input("", value)
                .style(qt_line_edit_style(c))
                .id(id)
                .on_input(move |input| Msg::AiInput(index, input))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let key_field = row![
        text("Chiave API")
            .size(13)
            .color(c.text)
            .width(Length::Fixed(150.0)),
        text_input(
            if state.settings.ai_api_key().is_empty() {
                "non impostata"
            } else {
                "•••••••• (invariata se vuoto)"
            },
            &state.ai_key_draft,
        )
        .secure(true)
        .style(qt_line_edit_style(c))
        .id(AI_KEY_INPUT)
        .on_input(|input| Msg::AiInput(2, input))
        .padding(Padding::from([6.0, 10.0]))
        .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let panel = container(
        column![
            row![
                text("Impostazioni AI").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::AiClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            field("Endpoint", &state.ai_endpoint, 0),
            field("Modello", &state.ai_model, 1),
            key_field,
            text("Endpoint vuoto = OpenAI di default; modello vuoto = gpt-4o-mini. La chiave è salvata in un file segreti separato (permessi 0600), mai in settings.toml. Le variabili OXIPAD_AI_* hanno precedenza.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::AiSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::AiClose)
    .into()
}

pub(crate) fn languagetool_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let field = |label: &'static str, value: &str, index: u8| {
        let id = match index {
            0 => LT_ENDPOINT_INPUT,
            1 => LT_COMMAND_INPUT,
            2 => LT_LANGUAGE_INPUT,
            _ => LT_MAX_INPUT,
        };
        row![
            text(label)
                .size(13)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            text_input("", value)
                .style(qt_line_edit_style(c))
                .id(id)
                .on_input(move |input| Msg::LtInput(index, input))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let panel = container(
        column![
            row![
                text("Impostazioni LanguageTool").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::LtClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            settings_toggle_row(
                c,
                "Controllo grammaticale attivo",
                state.settings.languagetool_enabled(),
                SettingKind::LanguageToolEnabled
            ),
            settings_toggle_row(
                c,
                "Avvio automatico server locale",
                state.settings.languagetool_auto_start(),
                SettingKind::LanguageToolAutoStart
            ),
            field("Endpoint", &state.lt_endpoint, 0),
            field("Comando server", &state.lt_command, 1),
            field("Lingua", &state.lt_language, 2),
            field("Max caratteri", &state.lt_max_chars, 3),
            text("Auto-avvio: se il server locale non risponde, il controllo lo avvia (se il binario è nel PATH) e riprova una volta; disattivarlo lascia solo l'errore spiegato. Il controllo grammaticale segue l'interruttore «Controllo grammaticale».")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::LtSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::LtClose)
    .into()
}

/// Overlay «Preferenze Formatter» (come upstream): un comando per
/// linguaggio, stato di disponibilità nel PATH e format-on-save.
pub(crate) fn formatter_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut rows = column![].spacing(8);
    for (index, (lang, _)) in FORMATTER_LANGS.iter().enumerate() {
        let command = state
            .fmt_commands
            .get(index)
            .map(String::as_str)
            .unwrap_or_default();
        let exe = command.split_whitespace().next().unwrap_or_default();
        let status = match latex_tools::resolve_in_path(exe) {
            Some(path) => format!("trovato: {}", path.display()),
            None => "non trovato nel PATH".to_string(),
        };
        rows = rows.push(
            row![
                text(lang.to_string())
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(95.0)),
                text_input("", command)
                    .style(qt_line_edit_style(c))
                    .id(iced::widget::Id::from(format!("oxi-fmt-{index}")))
                    .on_input(move |value| Msg::FmtInput(index as u8, value))
                    .padding(Padding::from([5.0, 8.0]))
                    .width(Length::Fill),
                text(status)
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::Fixed(190.0)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    let panel =
        container(
            column![
            row![
                text("Preferenze Formatter").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::FmtClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            text("Comando per linguaggio (vuoto = default). `{stdin}` o `-` = stdin del formatter.")
                .size(11)
                .color(c.text_dim),
            rows,
            dynamic_button(
                c,
                &format!(
                    "{} Formatta automaticamente al salvataggio",
                    if state.fmt_draft_on_save { "●" } else { "○" }
                ),
                Msg::FmtToggleOnSave,
            ),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::FmtSave),
            ]
            .spacing(8),
        ]
            .spacing(12),
        )
        .width(Length::Fixed(720.0))
        .padding(Padding::from(24))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::FmtClose)
    .into()
}

/// Overlay «Modifica tema»: colori UI del tema attivo salvati come
/// tema personalizzato (token e resto invariati dal tema di base).
pub(crate) fn theme_editor_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut rows = column![].spacing(8);
    for (index, key) in themes::THEME_UI_KEYS.iter().enumerate() {
        let value = state
            .th_fields
            .get(index)
            .map(String::as_str)
            .unwrap_or_default();
        rows = rows.push(
            row![
                text(key.to_string())
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(150.0)),
                text_input("#rrggbb", value)
                    .style(qt_line_edit_style(c))
                    .on_input(move |input| Msg::ThemeEditorInput(index as u8, input))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    let panel = container(
        column![
            row![
                text("Modifica tema").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ThemeEditorClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            {
                // Anteprima dal vivo: campione colorato con i token del tema
                // corrente (i campi UI qui sotto ne cambiano lo sfondo).
                let palette = theme_palette(&state.settings);
                let seg = |label: &'static str, class: oxi_editor::HighlightClass| {
                    text(label)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(palette.syntax.color(class))
                };
                container(
                    column![
                        row![
                            seg("fn ", oxi_editor::HighlightClass::Keyword),
                            seg("main", oxi_editor::HighlightClass::Function),
                            seg("() {  ", oxi_editor::HighlightClass::Default),
                            seg("// commento", oxi_editor::HighlightClass::Comment),
                        ],
                        row![
                            seg("    return ", oxi_editor::HighlightClass::Keyword),
                            seg("\"testo\"", oxi_editor::HighlightClass::String),
                            seg(" + ", oxi_editor::HighlightClass::Operator),
                            seg("42", oxi_editor::HighlightClass::Number),
                        ],
                    ]
                    .spacing(2),
                )
                .padding(Padding::from([8.0, 10.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(palette.background)),
                    ..Default::default()
                })
            },
            row![
                text("Nome")
                    .size(13)
                    .color(c.text)
                    .width(Length::Fixed(150.0)),
                text_input("Nome del tema", &state.th_name)
                    .style(qt_line_edit_style(c))
                    .on_input(|value| Msg::ThemeEditorInput(
                        themes::THEME_UI_KEYS.len() as u8,
                        value
                    ))
                    .padding(Padding::from([6.0, 10.0]))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            rows,
            text("Il salvataggio crea (o sostituisce) un tema personalizzato e lo attiva.")
                .size(11)
                .color(c.text_dim),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Salva e attiva", Msg::ThemeEditorSave),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ThemeEditorClose)
    .into()
}
