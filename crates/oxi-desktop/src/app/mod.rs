//! Parti di `main.rs` spostate per funzione (ADR 0018): ogni file
//! vede gli elementi della radice con `use crate::*` e la radice
//! le riprende con `use app::*`, così i punti di chiamata non cambiano.

mod actions;
mod build_run;
mod canvas_widgets;
mod dialogs;
pub(crate) mod layout;
mod lsp;
mod modals;
mod panels;
mod preview;
mod settings_dialog;
mod state_completion;
pub(crate) mod state_documents;
mod state_init;
pub(crate) mod state_latex;
pub(crate) mod state_plugins;
mod state_previews;
mod state_workspace;
mod status;
mod style;
mod tabs_view;
mod terminal;
mod tool_dialogs;
mod update_build_pdf;
mod update_editor;
mod update_menus;
pub(crate) mod update_panels;
mod update_search_lsp;
mod update_tools;

pub(crate) use actions::*;
pub(crate) use build_run::*;
pub(crate) use canvas_widgets::*;
pub(crate) use dialogs::*;
pub(crate) use layout::*;
pub(crate) use lsp::*;
pub(crate) use modals::*;
pub(crate) use panels::*;
pub(crate) use preview::*;
pub(crate) use settings_dialog::*;
pub(crate) use state_documents::save_target;
pub(crate) use status::*;
pub(crate) use style::*;
pub(crate) use tabs_view::*;
pub(crate) use terminal::*;
pub(crate) use tool_dialogs::*;
pub(crate) use update_build_pdf::*;
pub(crate) use update_editor::*;
pub(crate) use update_menus::*;
pub(crate) use update_panels::*;
pub(crate) use update_search_lsp::*;
pub(crate) use update_tools::*;

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    /// Varianti nominate nei rami `        Msg::X…` (indentazione del
    /// `match` di primo livello) del corpo della funzione `func`.
    fn arm_variants(source: &str, func: &str) -> BTreeSet<String> {
        let start = source
            .find(&format!("fn {func}("))
            .unwrap_or_else(|| panic!("{func} non trovata"));
        let body = &source[start..];
        let end = body.find("\n}\n").unwrap_or(body.len());
        let mut names = BTreeSet::new();
        let mut in_pattern = false;
        for line in body[..end].lines() {
            if line.starts_with("        Msg::") {
                in_pattern = true;
            }
            if in_pattern {
                let pattern = line.split("=>").next().unwrap_or_default();
                for piece in pattern.split("Msg::").skip(1) {
                    let name: String = piece
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    names.insert(name);
                }
                if line.contains("=>") {
                    in_pattern = false;
                }
            }
        }
        names
    }

    fn handled_variants(source: &str, group: &str) -> BTreeSet<String> {
        let start = source
            .find(&format!("fn {group}_handles("))
            .expect("funzione _handles");
        let body = &source[start..];
        let end = body.find("\n}\n").expect("fine di _handles");
        body[..end]
            .split("Msg::")
            .skip(1)
            .map(|piece| {
                piece
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect()
            })
            .collect()
    }

    /// ADR 0018: ogni gruppo di `update_inner` dichiara in `_handles`
    /// esattamente le varianti dei suoi rami e i gruppi non si
    /// sovrappongono tra loro né con i rami rimasti in `main.rs`;
    /// altrimenti un messaggio finirebbe in `unreachable!`.
    #[test]
    fn update_groups_declare_exactly_their_messages() {
        let groups: [(&str, &str); 6] = [
            ("update_menus", include_str!("update_menus.rs")),
            ("update_editor", include_str!("update_editor.rs")),
            ("update_tools", include_str!("update_tools.rs")),
            ("update_panels", include_str!("update_panels.rs")),
            ("update_build_pdf", include_str!("update_build_pdf.rs")),
            ("update_search_lsp", include_str!("update_search_lsp.rs")),
        ];
        let mut owner: HashMap<String, &str> = HashMap::new();
        for (group, source) in groups {
            let arms = arm_variants(source, group);
            assert!(!arms.is_empty(), "{group}: nessun ramo letto");
            assert_eq!(
                arms,
                handled_variants(source, group),
                "{group}: rami e `_handles` non coincidono"
            );
            for name in arms {
                if let Some(other) = owner.insert(name.clone(), group) {
                    panic!("Msg::{name} è sia in {other} sia in {group}");
                }
            }
        }
        let main = include_str!("../lib.rs");
        for name in arm_variants(main, "update_inner") {
            assert!(
                !owner.contains_key(&name),
                "Msg::{name} è in update_inner e in {}",
                owner[&name]
            );
        }
    }
}
