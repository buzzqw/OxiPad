//! Dialogo Preferenze e Profili di compilazione, con le righe di impostazione.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

pub(crate) fn setting_button(label: &'static str, message: Msg) -> Element<'static, Msg> {
    iced::widget::button(text(label).size(12))
        .on_press(message)
        .padding(Padding::from([4.0, 10.0]))
        .style(
            |theme: &iced::Theme, status: iced::widget::button::Status| {
                // Stile pulsante Qt6/Fusion dal tema corrente (niente più
                // bottoni scuri fissi sul tema chiaro).
                let dark = color_lum(theme.palette().background) < 0.5;
                let (base, fg, border) = if dark {
                    (
                        Color::from_rgb8(0x2f, 0x35, 0x3c),
                        Color::from_rgb8(0xe8, 0xea, 0xec),
                        Color::from_rgb8(0x4a, 0x52, 0x5c),
                    )
                } else {
                    (
                        Color::from_rgb8(0xec, 0xec, 0xec),
                        Color::from_rgb8(0x1c, 0x1c, 0x1e),
                        Color::from_rgb8(0xa8, 0xa8, 0xa8),
                    )
                };
                let background = match status {
                    iced::widget::button::Status::Hovered => {
                        color_mix(base, Color::WHITE, if dark { 0.12 } else { 0.55 })
                    }
                    iced::widget::button::Status::Pressed => {
                        color_mix(base, Color::BLACK, if dark { 0.30 } else { 0.12 })
                    }
                    _ => base,
                };
                iced::widget::button::Style {
                    background: Some(Background::Color(background)),
                    text_color: fg,
                    border: Border {
                        color: border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    shadow: Default::default(),
                    snap: false,
                }
            },
        )
        .into()
}

pub(crate) fn settings_button(
    c: Chrome,
    label: &'static str,
    message: Msg,
) -> Element<'static, Msg> {
    iced::widget::button(text(label).size(13).color(c.text))
        .on_press(message)
        .padding(Padding::from([7.0, 16.0]))
        .style(chrome_button_style(c, 5.0))
        .into()
}

pub(crate) fn dynamic_button<'a>(c: Chrome, label: &str, message: Msg) -> Element<'a, Msg> {
    iced::widget::button(text(label.to_string()).size(12).color(c.text))
        .on_press(message)
        .padding(Padding::from([5.0, 10.0]))
        .style(chrome_button_style(c, 4.0))
        .into()
}

pub(crate) fn settings_divider(c: Chrome) -> Element<'static, Msg> {
    container(Space::new().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.border)),
            ..Default::default()
        })
        .into()
}

pub(crate) fn settings_numeric_row(
    c: Chrome,
    label: &str,
    value: String,
    minus: Msg,
    plus: Msg,
) -> Element<'static, Msg> {
    // Spinbox Qt-like: valore centrato e frecce ▲▼ impilate a destra.
    let mini = |glyph: &'static str, msg: Msg| {
        mouse_area(
            container(text(glyph).size(9).color(c.text))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(13.0))
                .center_x(Length::Fixed(24.0))
                .center_y(Length::Fixed(13.0)),
        )
        .on_press(msg)
    };
    row![
        text(label.to_string())
            .size(14)
            .color(c.text)
            .width(Length::Fill),
        container(
            row![
                text(value)
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
                container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill)).style(
                    move |_| container::Style {
                        background: Some(Background::Color(c.border)),
                        ..Default::default()
                    }
                ),
                column![mini("▲", plus), mini("▼", minus)].spacing(1),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fixed(136.0))
        .height(Length::Fixed(28.0))
        .padding(Padding::from([2.0, 6.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        }),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

pub(crate) fn settings_toggle_row(
    c: Chrome,
    label: &str,
    value: bool,
    kind: SettingKind,
) -> Element<'static, Msg> {
    // Checkbox built-in iced (equivalente Qt): stati hover/disabled dal widget.
    iced::widget::Checkbox::new(value)
        .label(crate::i18n::tr(label.to_string()))
        .on_toggle(move |_| Msg::SettingToggle(kind))
        .size(16.0)
        .text_size(14.0)
        .width(Length::Fill)
        .style(move |_, _status| iced::widget::checkbox::Style {
            background: Background::Color(c.panel),
            icon_color: c.text,
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            text_color: Some(c.text),
        })
        .into()
}

pub(crate) fn settings_group<'a>(
    c: Chrome,
    title: &str,
    body: Element<'a, Msg>,
) -> Element<'a, Msg> {
    let bordered = container(body)
        .width(Length::Fill)
        .padding(Padding {
            top: 16.0,
            bottom: 12.0,
            left: 12.0,
            right: 12.0,
        })
        .style(move |_| container::Style {
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
    let title_bar = container(
        container(text(title.to_string()).size(13).color(c.text))
            .padding(Padding::from([0.0, 4.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel)),
                ..Default::default()
            }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(18.0))
    .center_y(Length::Fixed(18.0))
    .padding(Padding {
        top: 0.0,
        bottom: 0.0,
        left: 10.0,
        right: 0.0,
    });
    stack![bordered, title_bar].width(Length::Fill).into()
}

/// Riga PickList Qt-like: label fissa + tendina built-in.
/// Voce di una scelta: il valore resta quello salvato, l'etichetta è
/// tradotta (ADR 0019).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) value: String,
    label: String,
}

impl Shown {
    fn new(value: String) -> Self {
        let label = crate::i18n::tr(value.as_str()).into_owned();
        Self { value, label }
    }
}

impl std::fmt::Display for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub(crate) fn choice_row(
    c: Chrome,
    label: &str,
    options: Vec<String>,
    current: String,
    on_select: fn(String) -> Msg,
) -> Element<'static, Msg> {
    row![
        text(label.to_string())
            .size(14)
            .color(c.text)
            .width(Length::Fixed(220.0)),
        iced::widget::PickList::new(
            options.into_iter().map(Shown::new).collect::<Vec<_>>(),
            Some(Shown::new(current)),
            move |shown: Shown| on_select(shown.value),
        )
        .width(Length::Fill)
        .padding(Padding::from([5.0, 10.0]))
        .text_size(13.0)
        .style(move |_, _status| iced::widget::pick_list::Style {
            text_color: c.text,
            placeholder_color: c.text_dim,
            handle_color: c.text_dim,
            background: Background::Color(c.panel),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 4.0.into(),
            },
        }),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Riga combo Qt-like: label a larghezza fissa + campo bordato con ▾.
pub(crate) fn combo_row(
    c: Chrome,
    label: &str,
    value: String,
    message: Msg,
) -> Element<'static, Msg> {
    mouse_area(
        container(
            row![
                text(label.to_string())
                    .size(14)
                    .color(c.text)
                    .width(Length::Fixed(220.0)),
                container(
                    row![
                        text(value).size(13).color(c.text).width(Length::Fill),
                        text("▾").size(12).color(c.text_dim),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([5.0, 10.0]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.panel)),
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
        )
        .width(Length::Fill),
    )
    .on_press(message)
    .into()
}

pub(crate) fn profile_input<'a>(
    c: Chrome,
    label: &str,
    value: &str,
    field: ProfileField,
) -> Element<'a, Msg> {
    column![
        text(label.to_string()).size(11).color(c.text_dim),
        text_input("", value)
            .style(qt_line_edit_style(c))
            .on_input(move |value| Msg::ProfilesField(field, value))
            .size(12)
            .padding(Padding::from([4.0, 6.0])),
    ]
    .spacing(2)
    .into()
}

pub(crate) fn profiles_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(ui) = &state.profiles_ui else {
        return Space::new().into();
    };
    let active = active_profile_name(state).unwrap_or_default();

    let mut list = column![].spacing(2);
    for (index, entry) in ui.entries.iter().enumerate() {
        let selected = index == ui.selected && !ui.is_new;
        let marker = if entry.profile.name == active {
            "▶"
        } else {
            " "
        };
        let label = format!(
            "{marker} {}  · {}",
            entry.profile.name,
            entry.source.label()
        );
        let background = if selected {
            Some(Background::Color(c.tab_active))
        } else {
            None
        };
        list = list.push(
            mouse_area(
                container(text(label).size(12).color(c.text))
                    .padding(Padding::from([4.0, 6.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background,
                        ..Default::default()
                    }),
            )
            .on_press(Msg::ProfilesSelect(index)),
        );
    }
    if ui.is_new {
        list = list.push(
            container(
                text(format!("✎ {} (non salvato)", ui.draft.name))
                    .size(12)
                    .color(c.text),
            )
            .padding(Padding::from([4.0, 6.0])),
        );
    }

    let left = column![
        text("Profili disponibili").size(13).color(c.text),
        text(format!(
            "Estensione documento: {}",
            if ui.extension.is_empty() {
                "nessuna"
            } else {
                &ui.extension
            }
        ))
        .size(11)
        .color(c.text_dim),
        scrollable(list).height(Length::Fill),
        row![
            dynamic_button(c, "Nuovo", Msg::ProfilesNew),
            dynamic_button(c, "Duplica", Msg::ProfilesDuplicate),
            dynamic_button(c, "▲", Msg::ProfilesMove(-1)),
            dynamic_button(c, "▼", Msg::ProfilesMove(1)),
        ]
        .spacing(6),
        row![
            dynamic_button(
                c,
                &format!(
                    "Imposta per {}",
                    if ui.extension.is_empty() {
                        "l'estensione"
                    } else {
                        &ui.extension
                    }
                ),
                Msg::ProfilesSetActive,
            ),
            dynamic_button(c, "Automatico", Msg::ProfilesClearActive),
        ]
        .spacing(6),
    ]
    .spacing(8)
    .width(Length::Fixed(300.0));

    let d = &ui.draft;
    let groups = row![
        column![
            text("Gruppo file").size(11).color(c.text_dim),
            text_input("1", &d.error_file_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorFileGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
        column![
            text("Gruppo riga").size(11).color(c.text_dim),
            text_input("2", &d.error_line_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorLineGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
        column![
            text("Gruppo colonna").size(11).color(c.text_dim),
            text_input("0", &d.error_column_group)
                .on_input(|value| Msg::ProfilesField(ProfileField::ErrorColumnGroup, value))
                .size(12)
                .padding(Padding::from([4.0, 6.0])),
        ]
        .spacing(2)
        .width(Length::FillPortion(1)),
    ]
    .spacing(8);

    let source = ui.source.label();
    // Campi solo-LaTeX (parser errori latex, backend bibliografico)
    // mostrati solo per i profili LaTeX: per gli altri sono fuorvianti.
    let is_latex_profile = {
        let ext_latex = d.extensions.split([' ', ',', ';']).any(|ext| {
            matches!(
                ext.trim().trim_start_matches('.'),
                "tex" | "ltx" | "sty" | "cls" | "bib"
            )
        });
        let cmds = format!("{} {} {}", d.compile, d.build, d.run).to_lowercase();
        ext_latex
            || [
                "latexmk",
                "pdflatex",
                "xelatex",
                "lualatex",
                "tectonic",
                "arara",
                "bibtex",
                "biber",
                "makeindex",
                "latex ",
            ]
            .iter()
            .any(|needle| cmds.contains(needle))
    };
    let mut details = column![
        row![
            text(format!("Dettaglio profilo · {source}"))
                .size(14)
                .color(c.text),
            Space::new().width(Length::Fill),
            dynamic_button(c, "Salva profilo", Msg::ProfilesSave),
            dynamic_button(c, "Ripristina", Msg::ProfilesReset),
            dynamic_button(c, "Elimina", Msg::ProfilesDelete),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        text(
            "Variabili: ${FILE}, ${DIR}, ${FILENAME}, ${BASENAME}, ${BASEFILE}, ${EXT}, \
             ${LINE}, ${COL}, ${OUTDIR}, ${ROOT}"
        )
        .size(10)
        .color(c.text_dim),
        profile_input(c, "Nome", &d.name, ProfileField::Name),
        profile_input(
            c,
            "Estensioni (separate da spazio o virgola)",
            &d.extensions,
            ProfileField::Extensions
        ),
        profile_input(c, "Compila →", &d.compile, ProfileField::Compile),
        profile_input(c, "Esegui →", &d.run, ProfileField::Run),
        profile_input(c, "Build →", &d.build, ProfileField::Build),
        profile_input(
            c,
            "Directory output (vuota = cartella del progetto)",
            &d.output_directory,
            ProfileField::OutputDirectory
        ),
        row![
            text("Build su RAM disk (tmpfs, $XDG_RUNTIME_DIR)")
                .size(13)
                .color(c.text)
                .width(Length::Fill),
            text(if d.ramdisk { "On" } else { "Off" })
                .size(12)
                .color(c.text_dim),
            settings_button(
                c,
                if d.ramdisk { "Disattiva" } else { "Attiva" },
                Msg::ProfilesField(ProfileField::Ramdisk, (!d.ramdisk).to_string()),
            ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        if is_latex_profile {
            row![
                container(profile_input(
                    c,
                    "Error parser (latex o vuoto)",
                    &d.error_parser,
                    ProfileField::ErrorParser
                ))
                .width(Length::FillPortion(1)),
                container(profile_input(
                    c,
                    "Error regex",
                    &d.error_regex,
                    ProfileField::ErrorRegex
                ))
                .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .into()
        } else {
            profile_input(c, "Error regex", &d.error_regex, ProfileField::ErrorRegex)
        },
        groups,
        if is_latex_profile {
            row![
                container(profile_input(
                    c,
                    "Backend bibliografico (auto/bibtex/biber/none)",
                    &d.bib_backend,
                    ProfileField::BibBackend
                ))
                .width(Length::FillPortion(1)),
                container(profile_input(
                    c,
                    "Env (NOME=valore; NOME2=valore2)",
                    &d.env,
                    ProfileField::Env
                ))
                .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .into()
        } else {
            profile_input(
                c,
                "Env (NOME=valore; NOME2=valore2)",
                &d.env,
                ProfileField::Env,
            )
        },
        row![
            container(profile_input(
                c,
                "Hook pre-build",
                &d.pre_hook,
                ProfileField::PreHook
            ))
            .width(Length::FillPortion(1)),
            container(profile_input(
                c,
                "Hook post-build",
                &d.post_hook,
                ProfileField::PostHook
            ))
            .width(Length::FillPortion(1)),
        ]
        .spacing(8),
        profile_input(
            c,
            "Pipeline (nome | comando | stop_on_error; passo2 | ...)",
            &d.pipeline,
            ProfileField::Pipeline
        ),
    ]
    .spacing(8);
    let project = ui
        .project_config
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "nessun .notepadpq-build.json nel progetto".to_string());
    details = details.push(text(project).size(10).color(c.text_dim));
    if !ui.message.is_empty() {
        details = details.push(text(ui.message.clone()).size(11).color(c.text));
    }

    let right = scrollable(details).height(Length::Fill);

    let body = row![
        left,
        container(Space::new().width(Length::Fixed(1.0)))
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.border)),
                ..Default::default()
            }),
        right,
    ]
    .spacing(14)
    .height(Length::Fill);

    let panel = container(
        column![
            row![
                text("Profili di compilazione").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ProfilesClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            body,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(980.0))
    .max_height(state.window_size.1 - 80.0)
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::ProfilesClose)
    .into()
}

/// Menu contestuale dell'editor (click destro): azioni su
/// selezione e marchi, ancorato al punto del click.
/// Menu popup contestuale generico (outline, file browser, clipboard,
/// toolbar, risultati): ancorato all'ultima posizione del mouse.
pub(crate) fn settings_overlay(state: &State) -> Element<'_, Msg> {
    let settings = &state.settings;
    let c = chrome(state);
    // Nomi e ordine di `ui/settings_dialog.py`; «AI» è un'aggiunta di
    // OxiPad e va in coda (l'indice resta quello del `match` sotto).
    let tab_names = [
        (0, "Editor"),
        (1, "Aspetto"),
        (2, "File"),
        (3, "Autocompletamento"),
        (4, "Anteprima"),
        (5, "Compilazione"),
        (6, "Function List"),
        (8, "Lingua"),
        (7, "AI"),
    ];
    // Linguette larghe quanto il testo, come QTabBar: con larghezze
    // uguali «Completamento» debordava sulla linguetta accanto.
    let mut tab_row = row![].spacing(2);
    for (index, name) in tab_names {
        let active = state.settings_tab == index;
        let bg = if active { c.panel } else { c.tab_idle };
        tab_row = tab_row.push(
            mouse_area(
                container(text(name).size(12).color(c.text))
                    .align_x(iced::Alignment::Center)
                    .padding(Padding::from([5.0, 10.0]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            color: c.border,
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
            .on_press(Msg::SettingsTab(index)),
        );
    }
    let mut body = column![].spacing(12);
    match state.settings_tab {
        0 => {
            body = body.push(settings_group(
                c,
                "Editor",
                column![
                    settings_numeric_row(
                        c,
                        "Dimensione carattere",
                        settings.font_size().to_string(),
                        Msg::SettingsFont(-1),
                        Msg::SettingsFont(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Larghezza tab",
                        settings.tab_width().to_string(),
                        Msg::SettingsTabWidth(-1),
                        Msg::SettingsTabWidth(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Larghezza pannello laterale",
                        state.panels.left_width.to_string(),
                        Msg::SettingsLeftWidth(-20),
                        Msg::SettingsLeftWidth(20),
                    ),
                    choice_row(
                        c,
                        "Famiglia carattere",
                        std::iter::once(AUTO_FONT.to_string())
                            .chain(state.mono_fonts.iter().cloned())
                            .collect(),
                        settings
                            .font_family()
                            .unwrap_or_else(|| AUTO_FONT.to_string()),
                        Msg::SettingsFontFamilyPick
                    ),
                    settings_toggle_row(
                        c,
                        "Numeri di riga",
                        settings.show_line_numbers(),
                        SettingKind::LineNumbers
                    ),
                    settings_toggle_row(
                        c,
                        "Word wrap",
                        settings.word_wrap(),
                        SettingKind::WordWrap
                    ),
                    settings_toggle_row(
                        c,
                        "Minimap",
                        settings.show_minimap(),
                        SettingKind::Minimap
                    ),
                    settings_toggle_row(
                        c,
                        "Usa tabulazioni (invece di spazi)",
                        settings.use_tabs(),
                        SettingKind::UseTabs
                    ),
                    settings_toggle_row(
                        c,
                        "Indentazione automatica",
                        settings.auto_indent(),
                        SettingKind::AutoIndent
                    ),
                    settings_toggle_row(
                        c,
                        "Abilita modalità Vim",
                        settings.vim_mode_enabled(),
                        SettingKind::VimMode
                    ),
                    settings_numeric_row(
                        c,
                        "Colonna guida (0 = spenta)",
                        settings.edge_column().to_string(),
                        Msg::SettingsEdgeColumn(-1),
                        Msg::SettingsEdgeColumn(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Zona morta dattilografo (righe)",
                        settings.typewriter_deadzone().to_string(),
                        Msg::SettingsTypewriterDeadzone(-1),
                        Msg::SettingsTypewriterDeadzone(1),
                    ),
                    settings_divider(c),
                    text("Editor tiling").size(12).color(c.text_dim),
                    settings_toggle_row(
                        c,
                        "Dividi l'editor trascinando i file sui bordi",
                        settings.tiling_enabled(),
                        SettingKind::Tiling
                    ),
                    settings_numeric_row(
                        c,
                        "Zona di split (%)",
                        settings.tiling_edge_percent().to_string(),
                        Msg::SettingsTilingEdge(-5),
                        Msg::SettingsTilingEdge(5),
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        1 => {
            body = body.push(settings_group(
                c,
                "Aspetto",
                column![
                    row![
                        text("Tema attivo")
                            .size(14)
                            .color(c.text)
                            .width(Length::Fill),
                        text(settings.theme_name()).size(12).color(c.text_dim),
                        settings_button(c, "Scegli tema…", Msg::ThemeChoose),
                        settings_button(c, "Importa…", Msg::ThemeImport),
                        settings_button(c, "Esporta…", Msg::ThemeExport),
                        settings_button(c, "Modifica tema…", Msg::ThemeEditorOpen),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    settings_toggle_row(
                        c,
                        "Segui tema di sistema",
                        settings.follow_system_theme(),
                        SettingKind::FollowSystemTheme,
                    ),
                    settings_toggle_row(c, "Toolbar", settings.toolbar(), SettingKind::Toolbar),
                    settings_toggle_row(
                        c,
                        "Statusbar",
                        settings.statusbar(),
                        SettingKind::Statusbar
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        2 => {
            body = body.push(settings_group(
                c,
                "File",
                column![
                    choice_row(
                        c,
                        "Encoding predefinito",
                        [
                            "UTF-8",
                            "UTF-8-BOM",
                            "Latin-1",
                            "CP1252",
                            "GB2312",
                            "UTF-16"
                        ]
                        .iter()
                        .map(|v| v.to_string())
                        .collect(),
                        settings.default_encoding(),
                        Msg::SettingsEncodingPick
                    ),
                    choice_row(
                        c,
                        "Line ending predefinito",
                        ["LF", "CRLF", "CR"].iter().map(|v| v.to_string()).collect(),
                        settings.default_line_ending_name().to_string(),
                        Msg::SettingsLineEndingPick
                    ),
                    settings_toggle_row(
                        c,
                        "Crea backup al salvataggio (.bak)",
                        settings.backup_on_save(),
                        SettingKind::BackupOnSave
                    ),
                    settings_toggle_row(
                        c,
                        "Rimuovi spazi in coda al salvataggio",
                        settings.trim_trailing_on_save(),
                        SettingKind::TrimTrailing
                    ),
                    settings_toggle_row(
                        c,
                        "Aggiungi nuova riga a fine file",
                        settings.add_newline_eof(),
                        SettingKind::AddNewlineEof
                    ),
                    settings_toggle_row(
                        c,
                        "Autosave alla perdita di focus",
                        settings.autosave_on_focus_loss(),
                        SettingKind::AutosaveOnFocusLoss
                    ),
                    settings_toggle_row(
                        c,
                        "Ricarica file modificati su disco",
                        settings.autoreload_on_change(),
                        SettingKind::AutoreloadOnChange
                    ),
                    settings_toggle_row(
                        c,
                        "Carica i documenti solo all'attivazione (sessione)",
                        settings.defer_session_tabs(),
                        SettingKind::DeferSessionTabs
                    ),
                    settings_numeric_row(
                        c,
                        "Differisci i tab sotto (MB, 0 = mai)",
                        settings.defer_tabs_threshold_mb().to_string(),
                        Msg::SettingsDeferThreshold(-1),
                        Msg::SettingsDeferThreshold(1),
                    ),
                    settings_numeric_row(
                        c,
                        "Numero massimo file recenti",
                        settings.recent_max().to_string(),
                        Msg::SettingsRecentMax(-5),
                        Msg::SettingsRecentMax(5),
                    ),
                    settings_toggle_row(
                        c,
                        "Autobackup periodico dei buffer modificati",
                        settings.autobackup_enabled(),
                        SettingKind::AutobackupEnabled
                    ),
                    settings_toggle_row(
                        c,
                        "Autosave nella directory di backup",
                        settings.autosave_to_backup(),
                        SettingKind::AutosaveToBackup
                    ),
                    settings_numeric_row(
                        c,
                        "Intervallo autobackup (minuti)",
                        settings.autobackup_interval_min().to_string(),
                        Msg::SettingsAutobackupInterval(-1),
                        Msg::SettingsAutobackupInterval(1),
                    ),
                    combo_row(
                        c,
                        "Directory autobackup",
                        if settings.autobackup_dir().is_empty() {
                            "accanto al file".to_string()
                        } else {
                            settings.autobackup_dir()
                        },
                        Msg::SettingsAutobackupDirPrompt
                    ),
                    settings_divider(c),
                    text("Sessione").size(12).color(c.text_dim),
                    settings_toggle_row(
                        c,
                        "Ripristina sessione",
                        settings.restore_session(),
                        SettingKind::RestoreSession
                    ),
                    settings_toggle_row(
                        c,
                        "Ripristina buffer non salvati",
                        settings.restore_unsaved_buffers(),
                        SettingKind::RestoreUnsaved
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        3 => {
            body = body.push(settings_group(
                c,
                "Autocompletamento",
                column![
                    settings_toggle_row(
                        c,
                        "Abilita autocompletamento",
                        settings.autocomplete_enabled(),
                        SettingKind::AutocompleteEnabled
                    ),
                    row![
                        dynamic_button(
                            c,
                            &format!(
                                "{} Parole da tutti i tab",
                                if settings.autocomplete_flag("cross_tab") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("cross_tab"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} Snippet",
                                if settings.autocomplete_flag("snippets") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("snippets"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} Dizionari API",
                                if settings.autocomplete_flag("api_dict") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("api_dict"),
                        ),
                        dynamic_button(
                            c,
                            &format!(
                                "{} LSP",
                                if settings.autocomplete_flag("lsp") {
                                    "●"
                                } else {
                                    "○"
                                }
                            ),
                            Msg::SettingsAutocompleteToggle("lsp"),
                        ),
                    ]
                    .spacing(8),
                    settings_numeric_row(
                        c,
                        "Attiva dopo (caratteri)",
                        settings.autocomplete_threshold().to_string(),
                        Msg::SettingsAutocompleteThreshold(-1),
                        Msg::SettingsAutocompleteThreshold(1),
                    ),
                    combo_row(
                        c,
                        "Directory CWL (latex/cwl_directories)",
                        settings.cwl_directories().join("; "),
                        Msg::SettingsCwlPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        4 => {
            body = body.push(settings_group(
                c,
                "Anteprima",
                column![
                    settings_numeric_row(
                        c,
                        "Ritardo anteprima (ms)",
                        settings.preview_delay_ms().to_string(),
                        Msg::SettingsPreviewDelay(-100),
                        Msg::SettingsPreviewDelay(100),
                    ),
                    settings_toggle_row(
                        c,
                        "Sincronizzazione cursore ↔ anteprima",
                        settings.preview_sync_cursor(),
                        SettingKind::PreviewSyncCursor
                    ),
                    settings_toggle_row(
                        c,
                        "Clic nel PDF → sorgente (SyncTeX inverso)",
                        settings.preview_sync_reverse(),
                        SettingKind::PreviewSyncReverse
                    ),
                    settings_toggle_row(
                        c,
                        "Rendering diagrammi Mermaid",
                        settings.preview_mermaid(),
                        SettingKind::PreviewMermaid
                    ),
                    combo_row(
                        c,
                        "Visualizzatore PDF esterno",
                        settings
                            .preview_external_viewer()
                            .unwrap_or_else(|| "predefinito".to_string()),
                        Msg::SettingsExternalViewerPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        5 => {
            body = body.push(settings_group(
                c,
                "Build",
                column![
                    settings_toggle_row(
                        c,
                        "Salva prima di compilare",
                        settings.save_before_build(),
                        SettingKind::SaveBeforeBuild
                    ),
                    settings_toggle_row(
                        c,
                        "Rispetta % !TEX program",
                        settings.respect_magic_program(),
                        SettingKind::RespectMagicProgram
                    ),
                    settings_toggle_row(
                        c,
                        "Tieni sempre visibile il pannello di output",
                        settings.panel_always(),
                        SettingKind::PanelAlways
                    ),
                    settings_toggle_row(
                        c,
                        "Compila automaticamente al salvataggio",
                        settings.trigger_on_save(),
                        SettingKind::TriggerOnSave
                    ),
                    settings_toggle_row(
                        c,
                        "Errori unificati (LSP + Build)",
                        settings.unified_errors(),
                        SettingKind::UnifiedErrors
                    ),
                    settings_toggle_row(
                        c,
                        "Riesegui automaticamente LaTeX se servono più passaggi",
                        settings.auto_rerun(),
                        SettingKind::AutoRerun
                    ),
                    settings_numeric_row(
                        c,
                        "Timeout compilazione (s, 0 = mai)",
                        settings.build_timeout().to_string(),
                        Msg::SettingsTimeout(-30),
                        Msg::SettingsTimeout(30),
                    ),
                    settings_numeric_row(
                        c,
                        "Max righe output",
                        settings.build_output_max_lines().to_string(),
                        Msg::SettingsOutputMax(-1000),
                        Msg::SettingsOutputMax(1000),
                    ),
                    settings_divider(c),
                    text("Terminale esterno").size(12).color(c.text_dim),
                    choice_row(
                        c,
                        "Terminale",
                        TERMINALS.iter().map(|(name, _)| name.to_string()).collect(),
                        TERMINALS
                            .iter()
                            .find(|(_, command)| *command == settings.terminal_cmd())
                            .map_or(String::new(), |(name, _)| name.to_string()),
                        Msg::SettingsTerminalPick
                    ),
                    combo_row(
                        c,
                        "Comando personalizzato ({DIR} = cartella)",
                        if settings.terminal_cmd().is_empty() {
                            "automatico (pannello interno)".to_string()
                        } else {
                            settings.terminal_cmd()
                        },
                        Msg::SettingsTerminalPrompt
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        6 => {
            body = body.push(settings_group(
                c,
                "Function List",
                column![
                    FUNCTION_LIST_KINDS
                        .iter()
                        .fold(column![].spacing(4), |rows, kind| {
                            let hidden =
                                settings.hidden_kinds().get(*kind).copied().unwrap_or(false);
                            rows.push(dynamic_button(
                                c,
                                &format!("{} Mostra {}", if hidden { "○" } else { "●" }, kind),
                                Msg::FunctionListToggleKind((*kind).to_string()),
                            ))
                        }),
                    text("Preset per linguaggio").size(12).color(c.text_dim),
                    function_presets::bundled_presets().iter().fold(
                        column![].spacing(4),
                        |rows, preset| {
                            let disabled = settings.disabled_presets().contains(&preset.language);
                            let label = if preset.display_name.is_empty() {
                                preset.language.clone()
                            } else {
                                preset.display_name.clone()
                            };
                            rows.push(dynamic_button(
                                c,
                                &format!("{} {}", if disabled { "○" } else { "●" }, label),
                                Msg::FlPresetToggle(preset.language.clone()),
                            ))
                        }
                    ),
                    settings_toggle_row(
                        c,
                        "Parser di progetto per LaTeX multi-file",
                        settings.latex_prefer_project_parser(),
                        SettingKind::LatexProjectParser
                    ),
                ]
                .spacing(12)
                .into(),
            ));
        }
        7 => {
            body = body.push(settings_group(
                c,
                "AI",
                column![
                    {
                        let endpoint = settings.ai_endpoint();
                        text(format!(
                            "Endpoint: {}",
                            if endpoint.is_empty() {
                                "(default OpenAI)"
                            } else {
                                endpoint.as_str()
                            }
                        ))
                        .size(12)
                        .color(c.text)
                    },
                    {
                        let model = settings.ai_model();
                        text(format!(
                            "Modello: {}",
                            if model.is_empty() {
                                "(default gpt-4o-mini)"
                            } else {
                                model.as_str()
                            }
                        ))
                        .size(12)
                        .color(c.text)
                    },
                    row![
                        settings_button(c, "Impostazioni AI…", Msg::AiOpen),
                        Space::new().width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    text("Le variabili d'ambiente OXIPAD_AI_* hanno precedenza sulle impostazioni salvate qui.")
                        .size(11)
                        .color(c.text_dim),
                ]
                .spacing(12)
                .into(),
            ));
        }
        _ => {
            body = body.push(settings_group(c, "Lingua", column![
            row![
                text("Interfaccia")
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill),
                text(i18n::language_display(
                    &i18n::effective_language(&state.settings)
                ))
                .size(12)
                .color(c.text_dim),
                settings_button(c, "Scegli lingua…", Msg::LanguageChoose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            text("Menu e interfaccia seguono la lingua scelta; dove una lingua non ha ancora un testo compare quello inglese.")
                .size(11)
                .color(c.text_dim),
            settings_divider(c),
            text("LanguageTool").size(12).color(c.text_dim),
            settings_toggle_row(
                c,
                "Controllo grammaticale",
                settings.languagetool_enabled(),
                SettingKind::LanguageToolEnabled
            ),
            row![
                settings_button(c, "Impostazioni LanguageTool…", Msg::LtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),

            settings_divider(c),
            text("Formatter").size(12).color(c.text_dim),
            row![
                settings_button(c, "Impostazioni formatter…", Msg::FmtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            ]
            .spacing(12).into()));
        }
    }
    let panel = container(
        column![
            row![
                text("Preferenze").size(16).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "✕", Msg::SettingsClose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            tab_row,
            // Il corpo scorre e il resto ha altezza fissa: con `Shrink`
            // un corpo più alto della finestra schiacciava a zero la riga
            // dei pulsanti (OK/Annulla/Applica senza testo a 1200×750).
            scrollable(body).height(Length::Fill),
            settings_divider(c),
            text(format!("File: {}", settings.path().display()))
                .size(11)
                .color(c.text_dim),
            row![
                settings_button(c, "Ripristina predefiniti", Msg::SettingsResetDefaults),
                Space::new().width(Length::Fill),
                settings_button(c, "OK", Msg::SettingsOk),
                settings_button(c, "Annulla", Msg::SettingsClose),
                settings_button(c, "Applica", Msg::SettingsApply),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fixed(800.0))
    // Altezza costante fra le schede, come il QDialog di upstream.
    .height(Length::Fixed(
        (state.window_size.1 - 24.0).clamp(320.0, 720.0),
    ))
    .padding(Padding::from(24))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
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
