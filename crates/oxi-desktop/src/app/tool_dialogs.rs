//! Dialoghi degli strumenti: colori, scorciatoie, convertitori, regex, AI, temi.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

/// Overlay «Impostazioni LanguageTool» (come il dialogo plugin
/// upstream): endpoint HTTP, comando del server locale, lingua e
/// limite caratteri; persistiti in `languagetool/*`.
/// Dialogo «Impostazioni AI»: endpoint/modello nelle impostazioni, chiave
/// API nel file segreti dedicato (0600). Campo vuoto = non cambiare.
pub(crate) fn ai_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let help = |line: String| text(line).size(11).color(c.text_dim);
    let preset = ai_form::preset_for(&state.ai_endpoint);
    let saved_key = !state.settings.ai_api_key().is_empty();
    let has_key = saved_key || !state.ai_key_draft.trim().is_empty();
    let field = |label: &'static str, placeholder: String, value: &str, index: u8| {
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
            text_input(&placeholder, value)
                .style(qt_line_edit_style(c))
                .id(id)
                .on_input(move |input| Msg::AiInput(index, input))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    // 1. Servizio: un preset compila endpoint e modello suggerito.
    let service = choice_row(
        c,
        "Servizio",
        ai_form::preset_names(),
        preset.map_or_else(|| ai_form::CUSTOM.to_string(), |p| p.name.to_string()),
        Msg::AiPreset,
    );
    let service_help = match preset {
        Some(p) if p.key_url.is_empty() => {
            let name = p.name;
            format!("{name}: servizio locale, nessuna chiave. Avvia il server prima di usare l'AI.")
        }
        Some(p) => {
            let url = p.key_url;
            format!("Chiave API: {url}")
        }
        None => "Endpoint personalizzato: qualunque servizio compatibile OpenAI.".to_string(),
    };
    // 2. Endpoint e modello con esempi nel segnaposto.
    let endpoint = field(
        "Endpoint",
        ai_form::PRESETS[0].endpoint.to_string(),
        &state.ai_endpoint,
        0,
    );
    let model_placeholder = preset
        .map(|p| p.model)
        .filter(|model| !model.is_empty())
        .unwrap_or("gpt-4o-mini")
        .to_string();
    let model = row![
        field("Modello", model_placeholder, &state.ai_model, 1),
        settings_button(c, "Elenca modelli", Msg::AiFetchModels),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let mut models = column![].spacing(2);
    for name in &state.ai_models {
        models = models.push(dynamic_button(c, name, Msg::AiInput(1, name.clone())));
    }
    // 3. Chiave: nel file segreti, campo vuoto = invariata.
    let key_field = row![
        text("Chiave API")
            .size(13)
            .color(c.text)
            .width(Length::Fixed(150.0)),
        text_input(
            if saved_key {
                "•••••••• (invariata se vuoto)"
            } else {
                "non impostata"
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
    let mut form = column![
        row![
            text("Impostazioni AI").size(20).color(c.text),
            Space::new().width(Length::Fill),
            settings_button(c, "Chiudi", Msg::AiClose),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        settings_divider(c),
        service,
        help(service_help),
        endpoint,
        help("URL completo: …/chat/completions per i servizi compatibili OpenAI, …/api/generate per Ollama nativo. Vuoto = OpenAI.".to_string()),
        model,
    ]
    .spacing(10);
    if !state.ai_models_status.is_empty() {
        form = form.push(help(state.ai_models_status.clone()));
    }
    if !state.ai_models.is_empty() {
        form = form.push(scrollable(models).height(Length::Fixed(140.0)));
    }
    form = form.push(help(
        "Il nome esatto dipende dal servizio: «Elenca modelli» lo chiede al server (serve la chiave per i servizi remoti).".to_string(),
    ));
    form = form.push(key_field);
    form = form.push(help(
        "La chiave è salvata in un file segreti separato (permessi 0600), mai in settings.toml."
            .to_string(),
    ));
    // 4. Controlli in tempo reale.
    let problems = ai_form::problems(&state.ai_endpoint, &state.ai_model, has_key);
    if problems.is_empty() {
        form = form.push(
            row![
                text("✓").size(12).color(c.text),
                text("Configurazione completa").size(12).color(c.text)
            ]
            .spacing(6),
        );
    } else {
        for problem in problems {
            form = form.push(
                row![
                    text("⚠").size(12).color(c.text),
                    text(problem).size(12).color(c.text)
                ]
                .spacing(6),
            );
        }
    }
    let overrides = ai_form::env_overrides();
    if !overrides.is_empty() {
        let vars = overrides.join(", ");
        form = form.push(help(format!(
            "Attenzione: {vars} impostate nell'ambiente hanno precedenza su questi campi."
        )));
    }
    form = form.push(
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "Salva", Msg::AiSave),
        ]
        .spacing(8),
    );
    let panel = container(scrollable(form))
        .width(Length::Fixed(640.0))
        .max_height((state.window_size.1 - 40.0).max(300.0))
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
            container(
                column![
                    text("Genera da 2 colori (sfondo + testo)")
                        .size(12)
                        .color(c.text_dim),
                    row![
                        text("Sfondo")
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(60.0)),
                        text_input("#rrggbb", &state.th_bg)
                            .style(qt_line_edit_style(c))
                            .on_input(Msg::ThemeSeedBg)
                            .padding(Padding::from([4.0, 8.0]))
                            .width(Length::Fixed(110.0)),
                        text("Testo")
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(48.0)),
                        text_input("#rrggbb", &state.th_fg)
                            .style(qt_line_edit_style(c))
                            .on_input(Msg::ThemeSeedFg)
                            .padding(Padding::from([4.0, 8.0]))
                            .width(Length::Fixed(110.0)),
                        Space::new().width(Length::Fill),
                        settings_button(c, "Genera tema", Msg::ThemeGenerate),
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center),
                ]
                .spacing(4),
            )
            .padding(Padding::from([8.0, 10.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.bar)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            }),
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
