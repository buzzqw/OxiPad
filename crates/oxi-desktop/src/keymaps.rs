//! Profili di scorciatoie: Notepad++, UltraEdit, VS Code, TeXstudio.
//!
//! Un profilo è uno strato sopra le scorciatoie di OxiPad: assegna un tasto
//! a una voce (percorso di menu italiano, la chiave delle scorciatoie
//! personalizzate) e lo toglie alle altre voci che lo usavano, perché il
//! primo in ordine di menu vincerebbe. Le scorciatoie personalizzate
//! dell'utente si applicano dopo e restano prioritarie.
//!
//! Solo le combinazioni predefinite dei tre editor di cui esiste una voce
//! equivalente in OxiPad; le sequenze a due tasti di VS Code (Ctrl+K
//! Ctrl+…) non sono supportate e sono escluse.

/// Profilo selezionabile in Preferenze e nella pagina di benvenuto.
pub(crate) struct Profile {
    pub id: &'static str,
    pub label: &'static str,
    /// `(percorso di menu, combinazione)`.
    pub keys: &'static [(&'static str, &'static str)],
}

pub(crate) const DEFAULT: &str = "oxipad";

pub(crate) const PROFILES: &[Profile] = &[
    Profile {
        id: DEFAULT,
        label: "OxiPad",
        keys: &[],
    },
    Profile {
        id: "notepadpp",
        label: "Notepad++",
        keys: &[
            ("Modifica › Duplica riga", "Ctrl+D"),
            ("Modifica › Sposta riga su", "Ctrl+Shift+Up"),
            ("Modifica › Sposta riga giù", "Ctrl+Shift+Down"),
            ("Modifica › Elimina riga", "Ctrl+L"),
            ("Testo › Unisci righe", "Ctrl+J"),
            ("Testo › Commenta/Decommenta riga", "Ctrl+Q"),
            ("Testo › Commenta riga(e)", "Ctrl+K"),
            ("Testo › Decommenta riga(e)", "Ctrl+Shift+K"),
            ("Testo › minuscolo", "Ctrl+U"),
            ("Testo › MAIUSCOLO", "Ctrl+Shift+U"),
            ("Cerca › Cerca...", "Ctrl+F"),
            (
                "Cerca › Cerca e Sostituisci nella directory...",
                "Ctrl+Shift+F",
            ),
            (
                "Cerca › Vai alla corrispondenza (parentesi/ambiente)",
                "Ctrl+B",
            ),
        ],
    },
    Profile {
        id: "ultraedit",
        label: "UltraEdit",
        keys: &[
            ("Cerca › Cerca...", "Ctrl+F"),
            ("Cerca › Sostituisci...", "Ctrl+R"),
            ("Cerca › Cerca precedente", "Ctrl+F3"),
            (
                "Cerca › Vai alla corrispondenza (parentesi/ambiente)",
                "Ctrl+B",
            ),
            ("Modifica › Elimina riga", "Ctrl+E"),
            ("Modifica › Duplica riga", "Alt+Shift+D"),
            ("Testo › Inserisci data/ora", "F7"),
            ("Strumenti › Registra macro", "Ctrl+Shift+R"),
            ("Strumenti › Esegui macro", "Ctrl+M"),
        ],
    },
    Profile {
        id: "texstudio",
        label: "TeXstudio",
        keys: &[("Compila/Esegui › Compila e mostra", "F5")],
    },
    Profile {
        id: "vscode",
        label: "VS Code",
        keys: &[
            ("Modifica › Sposta riga su", "Alt+Up"),
            ("Modifica › Sposta riga giù", "Alt+Down"),
            ("Modifica › Duplica riga", "Shift+Alt+Down"),
            ("Testo › Commenta/Decommenta riga", "Ctrl+/"),
            (
                "Modifica › 🖊  Multi-cursore › Seleziona tutte le occorrenze",
                "Ctrl+Shift+L",
            ),
            ("Cerca › Vai a... (file, riga, simbolo)", "Ctrl+P"),
            ("Cerca › Cerca...", "Ctrl+F"),
            (
                "Cerca › Cerca e Sostituisci nella directory...",
                "Ctrl+Shift+F",
            ),
            ("Testo › Aumenta indentazione", "Ctrl+]"),
            ("Testo › Diminuisci indentazione", "Ctrl+["),
            (
                "Visualizza › Vista divisa › Dividi vista (sinistra/destra)",
                "Ctrl+\\",
            ),
            ("Compila/Esegui › Vai alla definizione", "F12"),
            ("Compila/Esegui › Rinomina simbolo", "F2"),
            ("Strumenti › Preferenze...", "Ctrl+,"),
        ],
    },
];

/// Profilo con quell'id; un id sconosciuto vale OxiPad.
pub(crate) fn profile(id: &str) -> &'static Profile {
    PROFILES
        .iter()
        .find(|profile| profile.id == id)
        .unwrap_or(&PROFILES[0])
}

/// Profilo con quell'etichetta (scelta da menu a tendina).
pub(crate) fn by_label(label: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.label == label)
}

/// Combinazioni del profilo, già lette.
pub(crate) fn chords(id: &str) -> Vec<crate::menu::Chord> {
    profile(id)
        .keys
        .iter()
        .filter_map(|(_, chord)| crate::menu::Chord::parse(chord))
        .collect()
}

/// Filtro dei tasti per l'editor: con un profilo attivo le sue
/// combinazioni arrivano all'applicazione anche se l'editor le userebbe
/// (Ctrl+Shift+↑ di Notepad++). Con OxiPad nessun filtro: comportamento
/// invariato.
pub(crate) fn install_editor_filter(id: &str) {
    let chords = chords(id);
    if chords.is_empty() {
        oxi_editor::set_app_keys(None);
        return;
    }
    oxi_editor::set_app_keys(Some(std::rc::Rc::new(move |key, modifiers| {
        crate::pressed_chord(key, modifiers)
            .is_some_and(|pressed| chords.iter().any(|chord| chord.matches(&pressed)))
    })));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{self, Chord, Entry};
    use crate::menu_audit::{Doc, Env, fresh, isolate_network};
    use crate::{Msg, update};

    fn shortcuts(menus: &[menu::Menu]) -> Vec<(String, String)> {
        menu::leaves(menus)
            .into_iter()
            .filter_map(|(path, entry)| match entry {
                Entry::Item { shortcut, .. } => Some((path, shortcut.to_string())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_profile_path_exists_and_wins_its_chord() {
        isolate_network();
        let env = Env::new("keymaps-paths");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        for profile in PROFILES {
            state.settings.set_shortcut_profile(profile.id);
            let menus = menu::commands(&state.menu_context());
            let all = shortcuts(&menus);
            for (path, chord) in profile.keys {
                let found = all.iter().find(|(p, _)| p == path);
                assert_eq!(
                    found.map(|(_, s)| s.as_str()),
                    Some(*chord),
                    "{}: {path}",
                    profile.label
                );
                // Nessun'altra voce tiene la stessa combinazione.
                let parsed = Chord::parse(chord).unwrap();
                let owners: Vec<_> = all
                    .iter()
                    .filter(|(_, s)| Chord::parse(s).as_ref() == Some(&parsed))
                    .map(|(p, _)| p.as_str())
                    .collect();
                assert_eq!(owners, vec![*path], "{}: {chord}", profile.label);
                let pressed = parsed.clone();
                let action = menu::action_for(&menus, &pressed).expect(chord);
                let expected = menu::leaves(&menus)
                    .into_iter()
                    .find_map(|(p, e)| match e {
                        Entry::Item { action, .. } if p == *path => Some(action.clone()),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(format!("{action:?}"), format!("{expected:?}"), "{chord}");
            }
        }
    }

    #[test]
    fn default_profile_changes_nothing_and_overrides_still_win() {
        isolate_network();
        let env = Env::new("keymaps-default");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        let before = shortcuts(&menu::commands(&state.menu_context()));
        state.settings.set_shortcut_profile(DEFAULT);
        assert_eq!(before, shortcuts(&menu::commands(&state.menu_context())));
        state.settings.set_shortcut_profile("notepadpp");
        state
            .settings
            .set_shortcut_override("Modifica › Duplica riga", "Ctrl+Alt+D");
        let after = shortcuts(&menu::commands(&state.menu_context()));
        assert!(after.contains(&("Modifica › Duplica riga".into(), "Ctrl+Alt+D".into())));
    }

    #[test]
    fn preferences_choice_persists_and_filters_editor_keys() {
        isolate_network();
        let env = Env::new("keymaps-prefs");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        let up = iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp);
        let ctrl_shift = iced::keyboard::Modifiers::CTRL | iced::keyboard::Modifiers::SHIFT;
        let _ = update(
            &mut state,
            Msg::Preferences(crate::utilities::preferences::Edit::ShortcutProfile(
                "Notepad++".into(),
            )),
        );
        assert_eq!(state.settings.shortcut_profile(), "notepadpp");
        assert!(oxi_editor::is_app_key(&up, ctrl_shift));
        assert!(!oxi_editor::is_app_key(
            &up,
            iced::keyboard::Modifiers::SHIFT
        ));
        let _ = update(
            &mut state,
            Msg::Preferences(crate::utilities::preferences::Edit::ShortcutProfile(
                "OxiPad".into(),
            )),
        );
        assert!(!oxi_editor::is_app_key(&up, ctrl_shift));
    }

    #[test]
    fn compact_latex_menu_hides_snippets_but_keeps_them_in_the_palette() {
        isolate_network();
        let env = Env::new("keymaps-compact");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        let titles = |menus: &[menu::Menu]| -> Vec<String> {
            menu::leaves(menus).into_iter().map(|(p, _)| p).collect()
        };
        let full = titles(&menu::build(&state.menu_context()));
        state.settings.toggle_latex_menu_compact();
        let ctx = state.menu_context();
        let compact = titles(&menu::build(&ctx));
        let palette = titles(&menu::commands(&ctx));
        for sub in menu::LATEX_COMPACT {
            let prefix = format!("{sub} › ");
            assert!(full.iter().any(|p| p.starts_with(&prefix)), "{sub}");
            assert!(!compact.iter().any(|p| p.starts_with(&prefix)), "{sub}");
            assert!(palette.iter().any(|p| p.starts_with(&prefix)), "{sub}");
        }
        assert!(
            compact.len() + 60 < full.len(),
            "{} vs {}",
            compact.len(),
            full.len()
        );
    }
}
