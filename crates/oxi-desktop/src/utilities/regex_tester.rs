//! Tester di espressioni regolari con anteprima live, come il dialogo
//! upstream: pattern, quattro flag, testo di prova e sostituzione.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::RegexTester`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Input(String),
    Replace(String),
    ToggleFlag(u8, bool),
    Text(iced::widget::text_editor::Action),
    Copy,
    Clear,
    Close,
}

/// Stato del tester regex con anteprima live, come il dialogo upstream:
/// pattern, quattro flag, testo di prova, sostituzione con backreference.
pub(crate) struct RegexTesterState {
    pub(crate) pattern: String,
    pub(crate) replacement: String,
    pub(crate) flags: tools::RegexTestFlags,
    pub(crate) text: iced::widget::text_editor::Content,
    pub(crate) report: tools::RegexTestReport,
}

impl RegexTesterState {
    pub(crate) fn new() -> Self {
        // Esempio già vivo all'apertura: si vede subito cosa fa il tester.
        let mut state = Self {
            pattern: r"(\w+)\s+(\d+)".to_string(),
            replacement: r"\2 \1".to_string(),
            flags: tools::RegexTestFlags::default(),
            text: iced::widget::text_editor::Content::with_text(
                "OxiPad 2026\nprova regex 42\nuna riga senza numeri\n",
            ),
            report: tools::RegexTestReport::default(),
        };
        state.refresh();
        state
    }

    pub(crate) fn refresh(&mut self) {
        self.report = tools::regex_test(
            &self.pattern,
            &self.replacement,
            &self.text.text(),
            self.flags,
        );
    }
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Input(pattern) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.pattern = pattern;
                tester.refresh();
            }
        }
        Edit::Replace(replacement) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.replacement = replacement;
                tester.refresh();
            }
        }
        Edit::ToggleFlag(index, value) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                match index {
                    0 => tester.flags.ignore_case = value,
                    1 => tester.flags.multiline = value,
                    2 => tester.flags.dot_all = value,
                    3 => tester.flags.verbose = value,
                    _ => {}
                }
                tester.refresh();
            }
        }
        Edit::Text(action) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                let edited = action.is_edit();
                tester.text.perform(action);
                if edited {
                    tester.refresh();
                }
            }
        }
        Edit::Copy => {
            if let Some(tester) = &state.regex_tester {
                return iced::clipboard::write(tester.pattern.clone());
            }
        }
        Edit::Clear => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.pattern.clear();
                tester.replacement.clear();
                tester.flags = tools::RegexTestFlags::default();
                tester.text = iced::widget::text_editor::Content::with_text("");
                tester.refresh();
            }
        }
        Edit::Close => {
            state.regex_tester = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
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
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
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
            Msg::RegexTester(Edit::ToggleFlag(0, !tester.flags.ignore_case)),
        ),
        flag(
            "Multiriga (m)",
            tester.flags.multiline,
            Msg::RegexTester(Edit::ToggleFlag(1, !tester.flags.multiline)),
        ),
        flag(
            "Punto=tutto (s)",
            tester.flags.dot_all,
            Msg::RegexTester(Edit::ToggleFlag(2, !tester.flags.dot_all)),
        ),
        flag(
            "Verbose (x)",
            tester.flags.verbose,
            Msg::RegexTester(Edit::ToggleFlag(3, !tester.flags.verbose)),
        ),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let left = column![
        text("Pattern").size(12).color(c.text_dim),
        text_input("Regex (es. (\\w+)\\s+(\\d+))", &tester.pattern)
            .style(qt_line_edit_style(c))
            .id(REGEX_TESTER_INPUT)
            .on_input(|value| Msg::RegexTester(Edit::Input(value)))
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
        .on_input(|value| Msg::RegexTester(Edit::Replace(value)))
        .padding(Padding::from([6.0, 10.0])),
        text("Testo di test").size(12).color(c.text_dim),
        iced::widget::text_editor(&tester.text)
            .placeholder("Incolla qui il testo su cui testare la regex...")
            .on_action(|value| Msg::RegexTester(Edit::Text(value)))
            .height(Length::Fixed(104.0))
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
            .height(Length::Fixed(100.0)),
        text("Risultato sostituzione:").size(12).color(c.text_dim),
        scrollable(text(replacement_text).size(11).font(Font::MONOSPACE).color(
            if replacement_is_error {
                error_color
            } else {
                c.text
            }
        ))
        .height(Length::Fixed(56.0)),
        row![
            settings_button(c, "Copia pattern", Msg::RegexTester(Edit::Copy)),
            settings_button(c, "Pulisci tutto", Msg::RegexTester(Edit::Clear)),
            Space::new().width(Length::Fill),
            settings_button(c, "Chiudi", Msg::RegexTester(Edit::Close)),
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
                settings_button(c, "Chiudi", Msg::RegexTester(Edit::Close)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            // Altezza fissa del pannello: prima il riferimento a destra
            // (scrollable Fill senza limiti) allungava il dialogo a
            // finestra intera, quasi tutto vuoto. Ora la colonna sinistra
            // scorre e il pannello resta compatto.
            row![
                container(scrollable(left).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill),
                container(reference)
                    .width(Length::Fixed(230.0))
                    .height(Length::Fill),
            ]
            .spacing(16)
            .height(Length::Fill),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(780.0))
    .height(Length::Fixed(580.0))
    .padding(Padding::from(24))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::RegexTester(Edit::Close))
    .into()
}
