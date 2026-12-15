//! Pannello «Controllo riferimenti LaTeX» (scheda 12): diagnostica dei
//! riferimenti LaTeX (non definiti, duplicati, inutilizzati) con salto
//! alla riga al clic. Corpo estratto dall'ex overlay `refcheck_overlay`
//! di `app/dialogs.rs`: stesso elenco e stessi messaggi, senza il
//! chrome modale (il pulsante Chiudi resta all'intestazione del dock).

use iced::widget::{column, row};

use super::*;

pub const PANEL: u8 = oxi_session::PANEL_REFCHECK;
pub const TAB: usize = 12;

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let mut list = column![].spacing(2);
    if state.refcheck_items.is_empty() {
        list = list.push(
            text("Nessun problema: riferimenti e citazioni sono definiti.")
                .size(13)
                .color(c.text),
        );
    }
    for (index, (kind, key, file, line)) in state.refcheck_items.iter().enumerate() {
        let where_text = file.as_ref().map_or_else(String::new, |path| {
            format!("{}:{}", path.display(), line + 1)
        });
        list = list.push(
            mouse_area(
                container(
                    row![
                        text(kind.clone())
                            .size(12)
                            .color(c.text_dim)
                            .width(Length::Fixed(150.0)),
                        text(key.clone())
                            .size(13)
                            .color(c.text)
                            .font(Font::MONOSPACE)
                            .width(Length::Fill),
                        text(where_text).size(11).color(c.text_dim),
                    ]
                    .spacing(8),
                )
                .padding(Padding::from([4.0, 8.0]))
                .width(Length::Fill),
            )
            .on_press(Msg::RefCheckGoto(index)),
        );
    }
    column![
        text("Controllo riferimenti LaTeX").size(18).color(c.text),
        settings_divider(c),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .padding(Padding::from(20))
    .height(Length::Fill)
    .into()
}
