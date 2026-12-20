//! Dialogo Preferenze e Profili di compilazione, con le righe di impostazione.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;
use iced::widget::column;

pub(crate) fn setting_button(label: &'static str, message: Msg) -> Element<'static, Msg> {
    iced::widget::button(text(label).size(13).font(iced::Font {
        weight: iced::font::Weight::Medium,
        ..Default::default()
    }))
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
                    Color::from_rgb8(0x00, 0x00, 0x00),
                    Color::from_rgb8(0x76, 0x76, 0x76),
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
    iced::widget::button(
        text(label)
            .size(13)
            .font(iced::Font {
                weight: iced::font::Weight::Medium,
                ..Default::default()
            })
            .color(c.text),
    )
    .on_press(message)
    .padding(Padding::from([7.0, 16.0]))
    .style(chrome_button_style(c, 5.0))
    .into()
}

pub(crate) fn dynamic_button<'a>(c: Chrome, label: &str, message: Msg) -> Element<'a, Msg> {
    iced::widget::button(
        text(label.to_string())
            .size(12)
            .font(iced::Font {
                weight: iced::font::Weight::Medium,
                ..Default::default()
            })
            .color(c.text),
    )
    .on_press(message)
    .padding(Padding::from([5.0, 10.0]))
    .style(chrome_button_style(c, 4.0))
    .into()
}

/// Come [`dynamic_button`], ma disabilitato (dimmed e non cliccabile)
/// quando `enabled` è falso: durante le operazioni Git in corso.
pub(crate) fn dynamic_button_enabled<'a>(
    c: Chrome,
    label: &str,
    enabled: bool,
    message: Msg,
) -> Element<'a, Msg> {
    iced::widget::button(
        text(label.to_string())
            .size(12)
            .font(iced::Font {
                weight: iced::font::Weight::Medium,
                ..Default::default()
            })
            .color(if enabled { c.text } else { c.text_dim }),
    )
    .on_press_maybe(enabled.then_some(message))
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
