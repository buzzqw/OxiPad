//! Statistiche di colonna in tabella, come `ColumnStatsDialog` upstream.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::ColumnStats`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Copy,
    Close,
}

/// Statistiche di colonna in tabella, come `ColumnStatsDialog` upstream.
pub(crate) struct ColumnStatsState {
    pub(crate) scope: String,
    pub(crate) stats: tools::ColumnStats,
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Copy => {
            if let Some(column_stats) = &state.column_stats {
                let text = column_stats.stats.to_clipboard_text();
                state.status = "Statistiche copiate negli appunti".to_string();
                return iced::clipboard::write(text);
            }
        }
        Edit::Close => {
            state.column_stats = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

/// Overlay «Statistiche colonna» con la tabella del dialogo upstream.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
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
                settings_button(c, "Chiudi", Msg::ColumnStats(Edit::Close)),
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
                settings_button(c, "Copia tutto", Msg::ColumnStats(Edit::Copy)),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::ColumnStats(Edit::Close)),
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
    .on_press(Msg::ColumnStats(Edit::Close))
    .into()
}
