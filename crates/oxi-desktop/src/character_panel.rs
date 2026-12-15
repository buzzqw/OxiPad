//! Pannello inferiore «Pannello caratteri» (scheda 11): il carattere
//! al cursore e i suoi codici, aggiornato a ogni movimento del cursore
//! (come il vecchio info dialog «Pannello caratteri», ma senza
//! intrappolare l'ispettore in una modale). Il corpo testuale vive in
//! `State::character_text`, ricalcolato all'apertura e da
//! [`refresh`] quando il pannello è aperto; la vista lo mostra in
//! monospace e, se ancora vuoto (pannello aperto dalla scheda dock
//! senza passare dal toggle), ricade sul corpo al cursore corrente.

use iced::widget::column;

use super::*;

pub const PANEL: u8 = oxi_session::PANEL_CHARACTER;
pub const TAB: usize = 11;
const MIN_HEIGHT: u16 = 200;

/// Azione di menu: apre (ricalcolando il corpo sul cursore) o chiude
/// il pannello. Checkable come l'info dialog di prima: il secondo
/// click lo chiude.
pub fn toggle(state: &mut State) {
    if state.panels.panel_open(PANEL) {
        state.panels.set_panel(PANEL, false);
        if !state.panels.has_dock_layout() && state.panels.bottom_tab == TAB {
            state.panels.bottom_open = false;
        }
        return;
    }
    state.character_text = character_panel_body(state);
    ensure_dock_layout(state);
    state.panels.activate_panel(PANEL);
    state.panels.bottom_height = state.panels.bottom_height.max(MIN_HEIGHT);
}

/// Se il pannello è aperto, ricalcola il corpo sul cursore corrente
/// (chiamato dopo i movimenti del cursore, non a ogni redraw).
pub fn refresh(state: &mut State) {
    if state.panels.panel_open(PANEL) {
        state.character_text = character_panel_body(state);
    }
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let body = if state.character_text.is_empty() {
        character_panel_body(state)
    } else {
        state.character_text.clone()
    };
    container(
        scrollable(
            column![
                text(body)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .color(c.text)
                    .width(Length::Fill)
            ]
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::from([6.0, 8.0]))
    .into()
}
