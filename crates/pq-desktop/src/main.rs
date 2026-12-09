//! MIRAGGIO desktop, unità U3: spike "hello window" su iced 0.14.
//!
//! Solo finestra, tema e un testo: nessuna logica di editing, nessun legame
//! con i crate di dominio. Il collegamento a `pq-ui-model` arriva con U4+.

use iced::widget::{center, column, text};
use iced::{Element, Theme};

const TITLE: &str = "NotePadPQ — MIRAGGIO";

#[derive(Debug, Clone, Copy, Default)]
struct Hello;

fn main() -> iced::Result {
    iced::application(|| Hello, update, view)
        .title(TITLE)
        .theme(theme)
        .window_size((800.0, 500.0))
        .run()
}

fn theme(_state: &Hello) -> Theme {
    Theme::Dark
}

fn update(_state: &mut Hello, _message: ()) {}

fn view(_state: &Hello) -> Element<'_, ()> {
    center(
        column![
            text("MIRAGGIO").size(32),
            text("pq-desktop — spike U3 (iced 0.14)"),
        ]
        .spacing(8),
    )
    .into()
}
