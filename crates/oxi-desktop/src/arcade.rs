//! I giochi nascosti (`oxi-arcade`): Ctrl+Maiusc+clic sulla posizione del
//! cursore nella barra di stato. Coprono la finestra; chiusi, la partita
//! resta in pausa in memoria e si riprende allo stesso modo.

use crate::*;

fn translate(text: &'static str) -> String {
    crate::i18n::tr(text).into_owned()
}

/// Un clic semplice non fa nulla: il segreto resta tale.
pub(crate) fn position_clicked(state: &mut State) {
    let keys = state.key_modifiers;
    if !(keys.control() && keys.shift()) || state.arcade_open {
        return;
    }
    match &mut state.arcade {
        Some(arcade) => arcade.resume(),
        None => {
            let records = paths::data_dir().join("arcade.json");
            state.arcade = Some(oxi_arcade::Arcade::new(records, translate));
        }
    }
    state.arcade_open = true;
    state.set_editor_keyboard(false);
}

/// Esc: vero se è servito al gioco.
pub(crate) fn escape(state: &mut State) -> bool {
    state
        .arcade
        .as_mut()
        .is_some_and(oxi_arcade::Arcade::escape)
}

pub(crate) fn close(state: &mut State) {
    if let Some(arcade) = &mut state.arcade {
        arcade.suspend();
    }
    state.arcade_open = false;
    state.set_editor_keyboard(true);
    // Il clic nella barra di stato aveva tolto il fuoco al testo.
    if let Some(editor) = state.active_editor_mut() {
        editor.request_focus();
    }
}

pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    match &state.arcade {
        Some(arcade) => arcade.view(Msg::ArcadeClose, state.top_modal() == Some(Modal::Arcade)),
        None => Space::new().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, ensure_key, fresh};

    #[test]
    fn only_ctrl_shift_click_opens_the_games_and_escape_goes_back() {
        let env = Env::new("giochi");
        let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
        let read = |state: &State| state.active_editor().map(|e| e.text().to_string());
        let text = read(&state);
        let _ = update(&mut state, Msg::PositionClicked);
        assert!(state.top_modal().is_none(), "aperto con un clic semplice");
        state.key_modifiers = keyboard::Modifiers::CTRL;
        let _ = update(&mut state, Msg::PositionClicked);
        assert!(state.top_modal().is_none(), "aperto solo con Ctrl");
        state.key_modifiers = keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT;
        let _ = update(&mut state, Msg::PositionClicked);
        assert_eq!(state.top_modal(), Some(Modal::Arcade));
        assert!(!state.editor_keyboard, "i tasti andrebbero al testo");
        // Dal menu dei giochi Esc torna subito al testo.
        ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
        assert!(state.top_modal().is_none());
        assert!(state.editor_keyboard);
        assert!(state.arcade.is_some(), "la partita in pausa si conserva");
        assert_eq!(text, read(&state), "il testo è cambiato");
    }
}
