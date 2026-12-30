//! Linguaggi definiti dall'utente (punto 9): file TOML in
//! `<config>/languages/`, letti all'avvio, a ogni salvataggio di uno di
//! essi e da «Documento › Linguaggio › Ricarica linguaggi utente». Il
//! formato e la colorazione sono in `oxi_syntax::user`.

use std::fs;
use std::path::{Path, PathBuf};

use oxi_editor::user_languages::{self, TEMPLATE, UserLanguageSpec};
use oxi_editor::{Editor, HighlightMode};

use crate::{State, paths};

pub(crate) fn dir() -> PathBuf {
    paths::config_dir().join("languages")
}

/// Esito di un caricamento: linguaggi validi e file scartati con il motivo.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    pub(crate) names: Vec<String>,
    pub(crate) errors: Vec<String>,
}

/// Legge tutti i `.toml` di `folder` (in ordine di nome) e li registra.
pub(crate) fn load_from(folder: &Path) -> Loaded {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect();
    files.sort();
    let mut loaded = Loaded::default();
    let mut specs = Vec::new();
    for file in files {
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        match fs::read_to_string(&file)
            .map_err(|error| error.to_string())
            .and_then(|text| UserLanguageSpec::parse(&text))
        {
            Ok(spec) => specs.push(spec),
            Err(error) => loaded.errors.push(format!("{name}: {error}")),
        }
    }
    loaded.names = user_languages::replace_all(&specs)
        .iter()
        .map(|language| language.display.to_string())
        .collect();
    loaded
}

/// Ricarica e riapplica i colori ai documenti interessati: quelli il cui
/// linguaggio automatico ora è dell'utente, o lo era prima.
pub(crate) fn reload(state: &mut State) {
    let loaded = load_from(&dir());
    let snapshot = state.model.snapshot();
    for tab in snapshot.tabs.iter() {
        // Una scelta manuale di linguaggio non viene sovrascritta dal
        // ricaricamento dei linguaggi utente.
        if state.language_auto.get(&tab.id) == Some(&false) {
            continue;
        }
        let (Some(path), Some(editor)) = (&tab.path, state.documents.get_mut(&tab.id)) else {
            continue;
        };
        refresh_editor(editor, path);
    }
    state.status = if loaded.errors.is_empty() {
        format!("Linguaggi utente: {}", loaded.names.len())
    } else {
        format!(
            "Linguaggi utente: {}; errori: {}",
            loaded.names.len(),
            loaded.errors.join("; ")
        )
    };
}

fn is_user(mode: HighlightMode) -> bool {
    matches!(mode, HighlightMode::Code(language) if language.alias.starts_with("user-"))
}

fn refresh_editor(editor: &mut Editor, path: &Path) {
    let current = editor.highlight_mode();
    let automatic = HighlightMode::for_path(path);
    if is_user(current) || is_user(automatic) {
        // Stesso alias con regole nuove: `set_mode` ignora un modo uguale,
        // si passa da Plain per ricompilare il lexer.
        editor.set_highlight_mode(HighlightMode::Plain);
        editor.set_highlight_mode(automatic);
    }
}

/// «Definisci linguaggio utente…»: scrive il modello in un file nuovo e
/// lo apre.
pub(crate) fn create_template(state: &mut State) {
    let folder = dir();
    if let Err(error) = fs::create_dir_all(&folder) {
        state.status = format!("Impossibile creare {}: {error}", folder.display());
        return;
    }
    let path = (1..)
        .map(|n| {
            if n == 1 {
                folder.join("linguaggio.toml")
            } else {
                folder.join(format!("linguaggio-{n}.toml"))
            }
        })
        .find(|path| !path.exists())
        .expect("numerazione infinita");
    if let Err(error) = crate::write_atomic(&path, TEMPLATE.as_bytes()) {
        state.status = format!("Impossibile scrivere {}: {error}", path.display());
        return;
    }
    if state.open_path_at(path.clone(), 0, 0) {
        state.status = format!("Linguaggio utente: modifica e salva {}", path.display());
    }
}

/// Dopo un salvataggio: un file della cartella dei linguaggi li ricarica.
pub(crate) fn after_save(state: &mut State, path: &Path) {
    if path.extension().is_some_and(|ext| ext == "toml")
        && path.parent().is_some_and(|parent| same_dir(parent, &dir()))
    {
        reload(state);
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_reports_bad_files_and_keeps_good_ones() {
        let folder = std::env::temp_dir().join(format!("oxipad-udl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("a.toml"),
            TEMPLATE.replace("\"mio\"", "\"udla\""),
        )
        .unwrap();
        fs::write(folder.join("b.toml"), "name = \"Rotto\"\n").unwrap();
        fs::write(folder.join("nota.txt"), "ignorato").unwrap();
        let loaded = load_from(&folder);
        assert_eq!(loaded.names, vec!["Il mio linguaggio".to_string()]);
        assert_eq!(loaded.errors.len(), 1, "{:?}", loaded.errors);
        assert!(loaded.errors[0].starts_with("b.toml:"));
        let mode = HighlightMode::for_path("prova.udla");
        assert!(is_user(mode), "{mode:?}");
        let mut editor = Editor::from_text("se x\n");
        editor.set_highlight_mode(HighlightMode::Plain);
        refresh_editor(&mut editor, Path::new("prova.udla"));
        assert!(is_user(editor.highlight_mode()));
        let _ = fs::remove_dir_all(&folder);
        load_from(&folder);
        assert!(!is_user(HighlightMode::for_path("prova.udla")));
    }
}
