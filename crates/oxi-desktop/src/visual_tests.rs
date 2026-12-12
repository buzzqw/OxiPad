//! Collaudo a vista: la finestra viene disposta davvero (simulatore headless
//! di iced) e si controlla che cosa resta visibile. Copre i difetti che i
//! test sulle sole azioni non possono vedere.

use iced_test::Simulator;

use super::*;
use crate::menu_audit::{Doc, Env, ensure_key, fresh, isolate_network};

const WINDOW: (f32, f32) = (1400.0, 900.0);

/// Rettangolo visibile del testo `label`, se è disegnato nella finestra.
fn visible(state: &State, label: &str) -> Option<iced::Rectangle> {
    let mut sim = Simulator::with_size(
        iced::Settings::default(),
        iced::Size::new(WINDOW.0, WINDOW.1),
        view(state),
    );
    sim.find(label).ok().and_then(|text| text.visible_bounds())
}

#[test]
fn menubar_tooltip_is_suppressed_while_a_menu_is_open() {
    let lang = "it";
    assert!(menu_view::bar_tooltip(lang, "File", false).is_some());
    assert_eq!(menu_view::bar_tooltip(lang, "File", true), None);
}

#[test]
fn tab_context_menu_is_fully_visible() {
    isolate_network();
    let env = Env::new("vista-scheda");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let tab = state.active().unwrap();
    let _ = update(&mut state, Msg::TabContextMenu(tab));
    for label in ["Chiudi gli altri", "Clona documento"] {
        let bounds = visible(&state, label)
            .unwrap_or_else(|| panic!("«{label}» non visibile nel menu della scheda"));
        assert!(bounds.height > 10.0, "«{label}» tagliato: {bounds:?}");
    }
}

#[test]
fn escape_closes_print_and_page_setup() {
    isolate_network();
    let env = Env::new("vista-stampa");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::Print);
    assert!(state.print_open);
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(!state.print_open, "Esc non chiude Stampa");
    let _ = run_action(&mut state, Action::PageSetup);
    assert!(state.page_setup_open);
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(!state.page_setup_open, "Esc non chiude Imposta pagina");
}

/// Con un dialogo modale aperto le scorciatoie dell'applicazione non
/// devono agire: aprivano un secondo dialogo sotto al primo.
#[test]
fn shortcuts_are_blocked_while_a_dialog_is_open() {
    isolate_network();
    let env = Env::new("vista-modale");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::Print);
    let tabs = state.model.snapshot().tabs.len();
    let _ = update(&mut state, Msg::Key(ctrl('n')));
    assert_eq!(
        state.model.snapshot().tabs.len(),
        tabs,
        "Ctrl+N passa sotto il dialogo"
    );
    assert!(state.print_open);
}

fn ctrl(c: char) -> keyboard::Event {
    let key = keyboard::Key::Character(c.to_string().into());
    keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::CTRL,
        text: None,
        repeat: false,
    }
}

/// Un `.tex` senza PDF non deve mostrare un segnaposto nell'anteprima.
#[test]
fn latex_preview_without_pdf_shows_the_structure() {
    isolate_network();
    let env = Env::new("vista-anteprima");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let _ = std::fs::remove_file(env.file("doc.pdf"));
    let task = run_action(&mut state, Action::Preview);
    crate::menu_audit::drive(&mut state, task, &mut rt);
    assert_eq!(
        visible(&state, "Preview testo (Markdown/PDF renderer in arrivo)"),
        None
    );
    let tab = state.active().unwrap();
    let section = state.outline_cache[&tab].items[0].name.clone();
    assert!(section.ends_with("Uno"), "{section}");
    assert!(visible(&state, &section).is_some(), "struttura assente");
}

/// Riferimento esportato dal NotePadPQ vivo (`tools/npq_export.py`).
const NPQ_MENU: &str = include_str!("../../../fixtures/ui/npq_menu.tsv");

/// Etichetta confrontabile: senza puntini, maiuscole e spazi doppi.
fn norm(label: &str) -> String {
    label
        .replace('…', "")
        .replace("...", "")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `(menu, etichetta) → icona` di tutte le voci della menubar.
fn oxi_icons(
    state: &State,
    out: &mut std::collections::HashMap<(String, String), Option<&'static str>>,
) {
    fn walk(
        menu: &str,
        items: &[Entry],
        out: &mut std::collections::HashMap<(String, String), Option<&'static str>>,
    ) {
        for entry in items {
            let label = match entry {
                Entry::Item { label, .. } | Entry::Sub { label, .. } => label,
                _ => continue,
            };
            out.entry((menu.to_string(), norm(label)))
                .or_insert_with(|| menu_view::entry_icon(entry));
            walk(menu, entry.children(), out);
        }
    }
    for menu in state.menus().iter() {
        walk(&norm(&menu.title), &menu.items, out);
    }
}

/// Voci di NotePadPQ non ancora realizzate (vedi `claude-oxipad.md`):
/// l'elenco può solo accorciarsi.
const NOT_YET: &[&str] = &[
    "Strumenti › Format Document",
    "Strumenti › Format Selection",
    "Strumenti › Preferenze Formatter",
    "Strumenti › Cifra/Decifra",
    "Plugin › AI Assistant",
    "Plugin › Cronologia appunti",
    "Plugin › Confronta e unisci",
    "Plugin › Navigatore FTP",
    "Plugin › Visualizzatore Hex",
    "Plugin › Visualizzatore PDF",
    // Rich Text è fuori ambito per decisione del 2026-12-12.
    "Plugin › Editor Rich Text",
    "Plugin › Cerca PQ",
    "Plugin › Foglio di calcolo",
    "Aiuto › Aiuto contestuale",
    // Non applicabile.
    "Aiuto › Informazioni su Qt",
];

/// Ogni voce che in NotePadPQ ha un'icona la ha anche qui, ed è la stessa.
#[test]
fn menu_icons_match_notepadpq() {
    isolate_network();
    let env = Env::new("vista-icone");
    let mut have = std::collections::HashMap::new();
    for doc in [Doc::Tex, Doc::Md] {
        let (state, _) = fresh(&env, 1, doc);
        oxi_icons(&state, &mut have);
    }
    let mut wrong = Vec::new();
    for row in NPQ_MENU.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = row.split('\t').collect();
        let (path, icon) = (cells[0], cells[2].trim_end_matches(".svg"));
        if icon.is_empty() {
            continue;
        }
        let mut parts = path.split(" › ");
        let menu = norm(parts.next().unwrap());
        let label = norm(path.rsplit(" › ").next().unwrap()).replace("notepadpq", "oxipad");
        let found = have.get(&(menu, label));
        if NOT_YET.iter().any(|prefix| path.starts_with(prefix)) {
            if found.is_some_and(|found| *found == Some(icon)) {
                wrong.push(format!("{path}: ora c'è, toglila da NOT_YET"));
            }
            continue;
        }
        match found {
            Some(Some(found)) if *found == icon => {}
            Some(found) => wrong.push(format!("{path}: attesa {icon}, c'è {found:?}")),
            None => wrong.push(format!("{path}: voce assente")),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} voci senza l'icona di NotePadPQ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
