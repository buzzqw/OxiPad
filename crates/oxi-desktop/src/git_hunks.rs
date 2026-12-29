//! Singoli blocchi di modifiche Git dal menu contestuale dell'editor; le
//! operazioni sono in [`oxi_git::hunks`].

use std::path::Path;

use iced::Task;
pub(crate) use oxi_git::hunks::Op;
use oxi_git::hunks::{diff, discard_edit, index_op, locate};

use crate::{Msg, State, active_path, textops};

/// Cosa si può fare con il blocco sotto il clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    /// Il testo non salvato non corrisponde alle righe viste da Git.
    SaveFirst,
    Ops {
        unstaged: bool,
        staged: bool,
    },
}

/// Voci da offrire per la riga `line` (da 0): solo dove il margine segna
/// una modifica, così gli altri clic non aspettano Git.
pub(crate) fn offer(state: &State, line: u64) -> Option<Offer> {
    let editor = state.active_editor()?;
    editor.git_marks().kind(line)?;
    let path = active_path(state)?;
    if editor.is_modified() {
        return Some(Offer::SaveFirst);
    }
    let (unstaged, staged, index_line) = locate(&path, line + 1).ok()?;
    let unstaged = unstaged.at(line + 1).is_some();
    let staged = staged.at(index_line).is_some();
    (unstaged || staged).then_some(Offer::Ops { unstaged, staged })
}

/// Esegue `op` sul blocco alla riga `line` (da 0). I blocchi si rileggono
/// qui: fra l'apertura del menu e la scelta il file può essere cambiato.
pub(crate) fn run(state: &mut State, op: Op, line: u64) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        return Task::none();
    };
    if state
        .active_editor()
        .is_none_or(oxi_editor::Editor::is_modified)
    {
        state.status = "Blocco Git: salva prima il file".to_string();
        return Task::none();
    }
    let result = if op == Op::Discard {
        discard(state, &path, line)
    } else {
        index_op(&path, line + 1, op)
    };
    if let Err(error) = result {
        state.status = format!("Git: {error}");
        return Task::none();
    }
    let done = match op {
        Op::Stage => "Blocco aggiunto allo stage",
        Op::Unstage => "Blocco tolto dallo stage",
        Op::Discard => "Modifiche del blocco annullate: salva per confermare",
    };
    state.git_cache.clear();
    state.ensure_git();
    let task = if op != Op::Discard && state.panels.dock_open(6) {
        crate::update(state, Msg::GitRefresh)
    } else {
        Task::none()
    };
    state.status = done.to_string();
    task
}

/// Nell'editor e non su disco: Ctrl+Z riporta indietro le modifiche.
fn discard(state: &mut State, path: &Path, line: u64) -> Result<(), String> {
    let unstaged = diff(path, false)?;
    let hunk = unstaged
        .at(line + 1)
        .ok_or("nessun blocco su questa riga")?;
    let (start, end, text) = discard_edit(state.active_editor().map_or("", |e| e.text()), hunk)?;
    let edit = textops::Edit {
        start,
        end,
        text,
        selection: (start, start),
    };
    if state.edit_with(|_, _| Some(edit)) {
        Ok(())
    } else {
        Err(state.status.clone())
    }
}
