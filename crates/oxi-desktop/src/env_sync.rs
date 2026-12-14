//! Rinomina sincronizzata di `\begin{…}`/`\end{…}`: quando il cursore
//! lascia il nome modificato, l'altro capo della coppia lo segue
//! (`_on_cursor_env_rename` dell'upstream).

use oxi_latex::env_rename::{EnvToken, env_token_at, structural_match};

use super::*;

/// Il nome sotto il cursore, com'era quando ci è entrato.
#[derive(Debug)]
pub struct Watch {
    tab: TabId,
    line: usize,
    token: EnvToken,
}

pub fn follow(state: &mut State) {
    let Some(tab) = state.active() else { return };
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    if editor.highlight_mode() != HighlightMode::Latex {
        state.env_watch = None;
        return;
    }
    let line = editor.cursor_position().0;
    let line_start = editor.offset_for(line, 0).0;
    let column = editor.cursor().0.saturating_sub(line_start) as usize;
    let line = line as usize;
    let token = env_token_at(editor.line_text(line as u64), column);
    if let (Some(watch), Some(token)) = (&state.env_watch, &token)
        && watch.tab == tab
        && watch.line == line
        && watch.token.start == token.start
    {
        return;
    }
    let left = state.env_watch.take();
    state.env_watch = token
        .filter(|token| !token.name.trim().is_empty())
        .map(|token| Watch { tab, line, token });
    if let Some(watch) = left.filter(|watch| watch.tab == tab) {
        commit(state, &watch);
    }
}

fn commit(state: &mut State, watch: &Watch) {
    let Some(editor) = state.documents.get(&watch.tab) else {
        return;
    };
    let Some(current) = env_token_at(editor.line_text(watch.line as u64), watch.token.name_start)
        .filter(|token| token.start == watch.token.start)
    else {
        return;
    };
    let (old, new) = (&watch.token.name, current.name);
    if new.trim().is_empty() || new == *old {
        return;
    }
    let Some((line, from, to)) = structural_match(editor.text(), watch.line, watch.token.start)
    else {
        return;
    };
    let base = editor.offset_for(line as u64, 0).0 as usize;
    let (from, to) = (base + from, base + to);
    if editor.text().get(from..to) != Some(old.as_str()) {
        return;
    }
    // Il cursore resta dov'è, spostato se la sostituzione lo precede.
    let shift = |offset: u64| {
        let offset = offset as usize;
        if offset >= to {
            offset + new.len() - (to - from)
        } else {
            offset
        }
    };
    let selection = editor.selection();
    let selection = (shift(selection.anchor.0), shift(selection.head.0));
    state.edit_tab(watch.tab, |_, _| {
        Some(textops::Edit {
            start: from,
            end: to,
            text: new,
            selection,
        })
    });
}
