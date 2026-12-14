//! Generatore di testo segnaposto con le opzioni del dialogo upstream.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::Lorem`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Adjust(u8, i8),
    Separator(u8),
    Classic(bool),
    Generate,
    Insert,
    Close,
}

/// Generatore di testo segnaposto con le opzioni del dialogo upstream:
/// paragrafi, frasi, separatore, primo paragrafo classico e anteprima.
pub(crate) struct LoremState {
    pub(crate) paragraphs: usize,
    pub(crate) sentences: usize,
    /// 0 = riga vuota, 1 = a capo singolo, 2 = nessuno.
    pub(crate) separator: usize,
    pub(crate) classic_first: bool,
    pub(crate) preview: String,
    pub(crate) seed: u64,
}

impl LoremState {
    pub(crate) fn new() -> Self {
        let mut state = Self {
            paragraphs: 3,
            sentences: 4,
            separator: 0,
            classic_first: true,
            preview: String::new(),
            seed: 1,
        };
        state.generate();
        state
    }

    pub(crate) fn separator_text(&self) -> &'static str {
        match self.separator {
            0 => "\n\n",
            1 => "\n",
            _ => "",
        }
    }

    pub(crate) fn generate(&mut self) {
        self.preview = tools::lorem_with(
            self.paragraphs,
            self.sentences,
            self.classic_first,
            self.separator_text(),
            self.seed,
        );
    }
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Adjust(which, delta) => {
            if let Some(lorem) = state.lorem.as_mut() {
                if which == 0 {
                    lorem.paragraphs =
                        (lorem.paragraphs as i64 + i64::from(delta)).clamp(1, 20) as usize;
                } else {
                    lorem.sentences =
                        (lorem.sentences as i64 + i64::from(delta)).clamp(1, 12) as usize;
                }
                lorem.generate();
            }
        }
        Edit::Separator(separator) => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.separator = separator as usize;
                lorem.generate();
            }
        }
        Edit::Classic(value) => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.classic_first = value;
                lorem.generate();
            }
        }
        Edit::Generate => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.seed = lorem.seed.wrapping_add(1);
                lorem.generate();
            }
        }
        Edit::Insert => {
            if let Some(lorem) = state.lorem.as_mut() {
                let text = lorem.preview.clone();
                state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
                state.lorem = None;
                state.set_editor_keyboard(true);
                state.status = "Inserito testo segnaposto".to_string();
            }
        }
        Edit::Close => {
            state.lorem = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Genera testo segnaposto» con le opzioni del dialogo upstream.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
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
            settings_button(c, "−", Msg::Lorem(Edit::Adjust(which, -1))),
            text(value.to_string())
                .size(14)
                .color(c.text)
                .width(Length::Fixed(34.0)),
            settings_button(c, "+", Msg::Lorem(Edit::Adjust(which, 1))),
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
            Msg::Lorem(Edit::Separator(index)),
        )
    };
    let panel = container(
        column![
            row![
                text("Genera testo segnaposto").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::Lorem(Edit::Close)),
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
                Msg::Lorem(Edit::Classic(!lorem.classic_first)),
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
                settings_button(c, "Genera", Msg::Lorem(Edit::Generate)),
                Space::new().width(Length::Fill),
                settings_button(c, "Inserisci", Msg::Lorem(Edit::Insert)),
                settings_button(c, "Chiudi", Msg::Lorem(Edit::Close)),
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
    .on_press(Msg::Lorem(Edit::Close))
    .into()
}
