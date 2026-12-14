//! Registro unico dei comandi (A-05, ADR 0021).
//!
//! La fonte è l'albero di `menu::commands`, già tradotto e con le
//! scorciatoie effettive (override dell'utente compresi). Il registro lo
//! indicizza per azione: etichetta, percorso, scorciatoia, icona, stato
//! abilitato. Barra principale, barra LaTeX/Markdown, menu
//! contestuali, palette e dispatcher delle scorciatoie leggono da qui,
//! così una scorciatoia cambiata o un comando disabilitato valgono
//! ovunque nello stesso momento.

use std::collections::HashMap;

use crate::customize_toolbar::{self, Choice};
use crate::icons;
use crate::menu::{Action, Entry, Menu};

/// Un comando come lo vedono tutte le superfici.
#[derive(Debug, Clone)]
pub(crate) struct Command {
    pub(crate) action: Action,
    /// Percorso nel menu (`File › Salva`), nella lingua attiva.
    pub(crate) path: String,
    pub(crate) label: String,
    /// Scorciatoia effettiva, vuota se non c'è.
    pub(crate) shortcut: String,
    pub(crate) icon: Option<&'static str>,
    pub(crate) enabled: bool,
}

/// Comandi indicizzati per azione, più il catalogo della barra principale.
#[derive(Debug, Default)]
pub(crate) struct Registry {
    commands: Vec<Command>,
    by_action: HashMap<String, usize>,
    toolbar: Vec<Choice>,
}

/// Chiave di un'azione: `Action` ha solo `PartialEq` (porta percorsi e
/// valori), e il registro si costruisce una volta per ciclo di update.
fn key(action: &Action) -> String {
    format!("{action:?}")
}

impl Registry {
    /// Indicizza i menu: per un'azione presente in più voci vale la prima
    /// in ordine di menu, cioè quella dei menu visibili. `italian` sono gli
    /// stessi menu non tradotti: le chiavi della barra salvate nelle
    /// impostazioni nascono da lì e valgono in ogni lingua.
    pub(crate) fn new(menus: &[Menu], italian: &[Menu]) -> Self {
        let mut commands = Vec::new();
        let mut by_action = HashMap::new();
        for (path, entry) in crate::menu::leaves(menus) {
            let Entry::Item {
                label,
                action,
                shortcut,
                enabled,
                ..
            } = entry
            else {
                continue;
            };
            let slot = by_action.entry(key(action));
            if let std::collections::hash_map::Entry::Vacant(slot) = slot {
                slot.insert(commands.len());
                commands.push(Command {
                    action: action.clone(),
                    path,
                    label: label.clone(),
                    shortcut: shortcut.to_string(),
                    icon: icons::for_action(action),
                    enabled: *enabled,
                });
            }
        }
        let mut registry = Self {
            commands,
            by_action,
            toolbar: Vec::new(),
        };
        let mut toolbar = customize_toolbar::catalog(italian);
        for choice in &mut toolbar {
            if let Some(command) = registry.get(&choice.action) {
                choice.label = command.label.trim_end_matches(['.', '…', ' ']).to_string();
            }
            if let Some(tip) = registry.tip(&choice.action) {
                choice.tip = tip;
            }
        }
        registry.toolbar = toolbar;
        registry
    }

    #[must_use]
    pub(crate) fn get(&self, action: &Action) -> Option<&Command> {
        self.by_action
            .get(&key(action))
            .and_then(|index| self.commands.get(*index))
    }

    /// Etichetta con la scorciatoia effettiva: «Salva (Ctrl+S)».
    #[must_use]
    pub(crate) fn tip(&self, action: &Action) -> Option<String> {
        let command = self.get(action)?;
        let label = command.label.trim_end();
        Some(if command.shortcut.is_empty() {
            label.to_string()
        } else {
            format!("{label} ({})", command.shortcut)
        })
    }

    /// Un suggerimento proprio (barra LaTeX/Markdown) con la scorciatoia
    /// effettiva del comando, se ne ha una e il testo non la porta già.
    #[must_use]
    pub(crate) fn with_shortcut(&self, tip: &str, action: &Action) -> String {
        match self.get(action) {
            Some(command) if !command.shortcut.is_empty() && !tip.contains(&command.shortcut) => {
                format!("{tip} ({})", command.shortcut)
            }
            _ => tip.to_string(),
        }
    }

    /// `false` solo per i comandi che il menu mostra disabilitati.
    #[must_use]
    pub(crate) fn enabled(&self, action: &Action) -> bool {
        self.get(action).is_none_or(|command| command.enabled)
    }

    /// Pulsanti disponibili per la barra principale, con il suggerimento
    /// preso dal registro.
    #[must_use]
    pub(crate) fn toolbar(&self) -> &[Choice] {
        &self.toolbar
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Command> {
        self.commands.iter()
    }

    /// Completa le voci di un menu a comparsa che eseguono un comando del
    /// registro: la scorciatoia è quella del menu principale.
    pub(crate) fn decorate(&self, items: &mut [Entry]) {
        for entry in items {
            match entry {
                Entry::Item {
                    action, shortcut, ..
                } => {
                    let inner: &Action = match &*action {
                        Action::Context(crate::context_menu::Cmd::Run(inner)) => inner,
                        other => other,
                    };
                    if shortcut.is_empty()
                        && let Some(command) = self.get(inner)
                        && !command.shortcut.is_empty()
                    {
                        *shortcut = command.shortcut.clone().into();
                    }
                }
                Entry::Sub { items, .. } => self.decorate(items),
                Entry::Note(_) | Entry::Sep => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::context_menu::{self, Cmd, Info};
    use crate::menu::{Action, Entry};
    use crate::menu_audit::{Doc, Env, fresh, isolate_network};
    use crate::toolbars::{self, BarState, Tool};
    use crate::{Msg, update};
    use oxi_editor::HighlightMode;

    fn walk<'a>(items: &'a [Entry], out: &mut Vec<(&'a str, &'a Action, &'a str)>) {
        for entry in items {
            match entry {
                Entry::Item {
                    label,
                    action,
                    shortcut,
                    ..
                } => out.push((label, action, shortcut)),
                Entry::Sub { items, .. } => walk(items, out),
                Entry::Note(_) | Entry::Sep => {}
            }
        }
    }

    #[test]
    fn toolbars_and_context_menus_only_use_registered_commands() {
        isolate_network();
        let env = Env::new("registro-copertura");
        let (state, _rt) = fresh(&env, 1, Doc::Tex);
        let registry = state.registry();
        let mut missing = Vec::new();
        for item in toolbars::toolbar_items() {
            if registry.get(&item.action).is_none() {
                missing.push(format!("barra principale: {}", item.label));
            }
        }
        for mode in [HighlightMode::Latex, HighlightMode::Markdown] {
            for tool in toolbars::tools(mode, &BarState::default()) {
                let (Tool::Button { tip, action, .. } | Tool::Split { tip, action, .. }) = tool
                else {
                    continue;
                };
                // I comandi propri della barra (`Action::Bar`) non stanno nei menu.
                if !matches!(action, Action::Bar(_)) && registry.get(&action).is_none() {
                    missing.push(format!("barra {mode:?}: {tip}"));
                }
            }
        }
        let info = Info {
            selection: "parola".to_string(),
            word: "parola".to_string(),
            ..Info::default()
        };
        let items = context_menu::items(&info);
        let mut flat = Vec::new();
        walk(&items, &mut flat);
        for (label, action, _) in flat {
            if let Action::Context(Cmd::Run(inner)) = action
                && !matches!(inner.as_ref(), Action::SetDictionary(_))
                && registry.get(inner).is_none()
            {
                missing.push(format!("menu contestuale: {label}"));
            }
        }
        assert!(
            missing.is_empty(),
            "comandi fuori dal registro: {missing:?}"
        );
    }

    #[test]
    fn toolbar_tooltips_follow_the_user_shortcut() {
        isolate_network();
        let env = Env::new("registro-scorciatoie");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        assert_eq!(
            state.registry().tip(&Action::Save).as_deref(),
            Some("Salva (Ctrl+S)")
        );
        let path = state.registry().get(&Action::Save).unwrap().path.clone();
        state.settings.set_shortcut_override(&path, "Ctrl+Alt+S");
        let _ = update(&mut state, Msg::Nothing);
        let registry = state.registry();
        assert_eq!(
            registry.tip(&Action::Save).as_deref(),
            Some("Salva (Ctrl+Alt+S)")
        );
        let save = registry.toolbar().iter().find(|c| c.key == "save").unwrap();
        assert_eq!(save.tip, "Salva (Ctrl+Alt+S)");
    }

    #[test]
    fn context_menus_show_the_main_menu_shortcuts() {
        isolate_network();
        let env = Env::new("registro-contestuale");
        let (state, _rt) = fresh(&env, 1, Doc::Tex);
        let registry = state.registry();
        let info = Info {
            selection: "parola".to_string(),
            ..Info::default()
        };
        let mut items = context_menu::items(&info);
        registry.decorate(&mut items);
        let mut flat = Vec::new();
        walk(&items, &mut flat);
        let cut = flat
            .iter()
            .find(|(_, action, _)| {
                matches!(action, Action::Context(Cmd::Run(inner)) if **inner == Action::Cut)
            })
            .expect("Taglia nel menu contestuale");
        assert_eq!(cut.2, registry.get(&Action::Cut).unwrap().shortcut);
        assert!(!cut.2.is_empty());
    }

    #[test]
    fn commands_without_a_document_are_disabled_everywhere() {
        isolate_network();
        let env = Env::new("registro-abilitato");
        let (state, _rt) = fresh(&env, 1, Doc::Tex);
        assert!(state.registry().enabled(&Action::Save));
        let mut context = state.menu_context();
        context.has_doc = false;
        let menus = crate::menu::commands(&context);
        let registry = super::Registry::new(&menus, &menus);
        // Le stesse voci del menu: la barra le mostra spente e non le esegue.
        assert!(!registry.enabled(&Action::Save));
        assert!(!registry.enabled(&Action::Print));
        assert!(registry.enabled(&Action::New));
    }

    #[test]
    fn toolbar_keys_do_not_depend_on_the_language() {
        isolate_network();
        let env = Env::new("registro-lingua");
        let (mut state, _rt) = fresh(&env, 1, Doc::Tex);
        let italian: Vec<String> = state
            .registry()
            .toolbar()
            .iter()
            .map(|choice| choice.key.clone())
            .collect();
        state.settings.set_language(Some("en"));
        let _ = update(&mut state, Msg::Nothing);
        let registry = state.registry();
        let english: Vec<String> = registry
            .toolbar()
            .iter()
            .map(|choice| choice.key.clone())
            .collect();
        // Le chiavi salvate nelle impostazioni valgono in ogni lingua.
        assert_eq!(italian, english);
        let save = registry.toolbar().iter().find(|c| c.key == "save").unwrap();
        assert_eq!(save.tip, "Save (Ctrl+S)");
    }
}
