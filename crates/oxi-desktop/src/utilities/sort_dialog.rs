//! Dialogo «Ordina righe»: cinque criteri come upstream.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::Sort`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Pick(SortChoice),
    Submit,
    Close,
}

/// Criterio del dialogo «Ordina righe…» (NotePadPQ `action_sort_lines_dialog`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SortChoice {
    #[default]
    Asc,
    Desc,
    LengthAsc,
    LengthDesc,
    Random,
}

impl SortChoice {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Asc => "Alfabetico crescente (A→Z)",
            Self::Desc => "Alfabetico decrescente (Z→A)",
            Self::LengthAsc => "Per lunghezza crescente",
            Self::LengthDesc => "Per lunghezza decrescente",
            Self::Random => "Casuale",
        }
    }

    pub(crate) fn op(self) -> LineOp {
        match self {
            Self::Asc => LineOp::SortAsc,
            Self::Desc => LineOp::SortDesc,
            Self::LengthAsc => LineOp::SortLengthAsc,
            Self::LengthDesc => LineOp::SortLengthDesc,
            Self::Random => LineOp::SortRandom,
        }
    }
}

pub(crate) const SORT_CHOICES: [SortChoice; 5] = [
    SortChoice::Asc,
    SortChoice::Desc,
    SortChoice::LengthAsc,
    SortChoice::LengthDesc,
    SortChoice::Random,
];

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Pick(choice) => state.sort_choice = choice,
        Edit::Submit => {
            state.sort_dialog = false;
            let tab_width = state.active_tab_width();
            let op = state.sort_choice.op();
            state.edit_with(|text, sel| textops::line_op(text, sel, op, tab_width));
            state.set_editor_keyboard(true);
        }
        Edit::Close => {
            state.sort_dialog = false;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut choices = column![
        text("Ordina righe").size(13).color(c.text),
        text("Criterio").size(11).color(c.text_dim),
    ]
    .spacing(6);
    for choice in SORT_CHOICES {
        choices = choices.push(
            iced::widget::Radio::new(choice.label(), choice, Some(state.sort_choice), |picked| {
                Msg::Sort(Edit::Pick(picked))
            })
            .text_size(12.0)
            .width(Length::Fill)
            .style(move |_, _status| iced::widget::radio::Style {
                background: Background::Color(c.panel),
                dot_color: c.text,
                border_width: 1.0,
                border_color: c.border,
                text_color: Some(c.text),
            }),
        );
    }
    let panel = container(
        column![
            choices,
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Annulla", Msg::Sort(Edit::Close)),
                settings_button(c, "OK", Msg::Sort(Edit::Submit)),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(420.0))
    .padding(Padding::from(16))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::Sort(Edit::Close))
    .into()
}
