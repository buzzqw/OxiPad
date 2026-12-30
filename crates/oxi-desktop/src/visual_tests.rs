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

/// ADR 0019: con la lingua inglese le Preferenze sono disegnate in
/// inglese (etichette, caselle, pulsanti, scelte) e nessuna etichetta
/// italiana resta visibile.
#[test]
fn preferences_are_drawn_in_english() {
    isolate_network();
    let env = Env::new("vista-inglese");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    state.settings.set_language(Some("en"));
    let task = update(&mut state, Msg::Nothing);
    crate::menu_audit::drive(&mut state, task, &mut rt);
    let _ = run_action(&mut state, Action::Preferences);
    // Le scelte delle `pick_list` non sono widget `text`: il simulatore
    // non le trova (verificate a vista: «Automatic»).
    for label in [
        "Font size",
        "Line numbers",
        "Enable Vim mode",
        "Cancel",
        "Apply",
    ] {
        assert!(visible(&state, label).is_some(), "«{label}» non visibile");
    }
    for label in [
        "Dimensione carattere",
        "Numeri di riga",
        "Annulla",
        "Applica",
    ] {
        assert_eq!(visible(&state, label), None, "«{label}» ancora in italiano");
    }
    crate::i18n::set_language("it");
}

/// A-03: Esc chiude solo il dialogo in cima; l'ordine è quello di
/// apertura, non quello fisso di disegno (Ordina era sotto Stampa).
#[test]
fn escape_closes_only_the_top_dialog() {
    isolate_network();
    let env = Env::new("vista-pila");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    // Come dal menu: il messaggio passa da `update`, che registra l'ordine.
    let task = update(&mut state, Msg::Activate(Action::Print));
    crate::menu_audit::drive(&mut state, task, &mut rt);
    state.sort_dialog = true;
    let _ = update(&mut state, Msg::Nothing);
    assert_eq!(state.open_modals(), vec![Modal::Print, Modal::Sort]);
    assert_eq!(state.top_modal(), Some(Modal::Sort));
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(!state.sort_dialog, "Esc non chiude il dialogo in cima");
    assert!(state.print.is_some(), "Esc ha chiuso anche Stampa, sotto");
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.print.is_none());
    assert!(state.open_modals().is_empty());
    // Prima Esc non chiudeva i dialoghi di Git.
    state.git_discard = Some("a.txt".into());
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(
        state.git_discard.is_none(),
        "Esc non chiude Scarta modifiche"
    );
}

#[test]
fn every_modal_is_listed_once() {
    let mut seen = std::collections::HashSet::new();
    for modal in Modal::ALL {
        assert!(seen.insert(modal), "{modal:?} due volte");
    }
}

#[test]
fn escape_closes_print_and_page_setup() {
    isolate_network();
    let env = Env::new("vista-stampa");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::Print);
    assert!(state.print.is_some());
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.print.is_none(), "Esc non chiude Stampa");
    let _ = run_action(&mut state, Action::PageSetup);
    assert!(state.print.is_some());
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.print.is_none(), "Esc non chiude Imposta pagina");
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
    assert!(state.print.is_some());
}

fn ctrl(c: char) -> keyboard::Event {
    chord(c, keyboard::Modifiers::CTRL)
}

fn chord(c: char, modifiers: keyboard::Modifiers) -> keyboard::Event {
    let key = keyboard::Key::Character(c.to_string().into());
    keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    }
}

/// Ctrl+0 è doppia nell'upstream (zoom e marchi): con marchi presenti li
/// toglie, altrimenti riporta lo zoom predefinito.
#[test]
fn ctrl_zero_clears_marks_or_resets_zoom() {
    isolate_network();
    let env = Env::new("vista-ctrl0");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let default_size = state.settings.font_size();
    state.settings.set_font_size(default_size + 3);
    crate::menu_audit::select(&mut state, 55, 58);
    let _ = run_action(&mut state, Action::MarkWithColor(1));
    assert!(!state.active_editor().unwrap().marks().is_empty());
    let _ = update(&mut state, Msg::Key(ctrl('0')));
    assert!(
        state.active_editor().unwrap().marks().is_empty(),
        "marchi rimasti"
    );
    assert_eq!(state.settings.font_size(), default_size + 3, "zoom toccato");
    let _ = update(&mut state, Msg::Key(ctrl('0')));
    assert_eq!(
        state.settings.font_size(),
        default_size,
        "zoom non azzerato"
    );
}

/// Ctrl+Alt+R in un documento LaTeX inserisce il riferimento all'etichetta
/// successiva (upstream la scorciatoia è ambigua e non fa nulla); altrove
/// resta «Ruota split view».
#[test]
fn ctrl_alt_r_inserts_the_next_reference_in_latex() {
    isolate_network();
    let env = Env::new("vista-ctrlaltr");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    crate::menu_audit::select(&mut state, 0, 0);
    let _ = update(
        &mut state,
        Msg::Key(chord(
            'r',
            keyboard::Modifiers::CTRL | keyboard::Modifiers::ALT,
        )),
    );
    let text = state.active_editor().unwrap().text().to_string();
    assert!(text.starts_with("\\ref{sec:uno}"), "{text}");
    let (mut state, _) = fresh(&env, 2, Doc::Md);
    let before = state.active_editor().unwrap().text().to_string();
    let _ = update(
        &mut state,
        Msg::Key(chord(
            'r',
            keyboard::Modifiers::CTRL | keyboard::Modifiers::ALT,
        )),
    );
    assert_eq!(state.active_editor().unwrap().text(), before);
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
    // Albero di `latex_structure` (come `_populate_structure_tree`).
    let rows = &state.outline_cache[&tab].structure;
    let section = rows
        .iter()
        .find(|row| row.kind == crate::latex_structure::Kind::Section)
        .map(|row| row.text.clone())
        .expect("una sezione");
    assert!(section.ends_with("Uno"), "{section}");
    assert!(visible(&state, &section).is_some(), "struttura assente");
    assert_eq!(
        visible(&state, "Filtra funzioni…"),
        None,
        "non è l'elenco dei simboli"
    );
}

/// La sincronizzazione PDF↔sorgente passa dai toggle «Sync» (il cursore
/// seguito nella preview) e «Inverso» (clic nel PDF → sorgente): i pulsanti
/// espliciti TeX→PDF/PDF→TeX non devono tornare sulla barra.
#[test]
fn pdf_preview_toolbar_keeps_sync_toggles_without_synctex_buttons() {
    isolate_network();
    let env = Env::new("vista-sync");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    fs::write(env.file("doc.pdf"), oxi_pdf::text_pdf("pagina di prova")).unwrap();
    let tab = state.active().unwrap();
    state.pdf_previews.insert(
        tab,
        PdfPreview {
            stamp: (0, 0, 0),
            page: 0,
            pages: 1,
            zoom: 1.0,
            handles: vec![None],
            page_size: (595.0, 842.0),
            sync_marker: None,
            continuous: false,
            crop: (0.0, 0.0, 0.0, 0.0),
            crop_requested: (0.0, 0.0, 0.0, 0.0),
            crops: Vec::new(),
            links: vec![Vec::new()],
        },
    );
    state.panels.right_open = true;
    let _ = update(&mut state, Msg::Nothing);
    assert!(
        visible(&state, "● Sync").is_some(),
        "il toggle «Sync» (cursore seguito nel PDF) non è visibile"
    );
    assert!(
        visible(&state, "● Inverso").is_some(),
        "il toggle «Inverso» (clic nel PDF → sorgente) non è visibile"
    );
    for label in ["TeX→PDF", "PDF→TeX"] {
        assert_eq!(
            visible(&state, label),
            None,
            "il pulsante «{label}» ridondante è tornato sulla barra"
        );
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// Riferimento esportato dal upstream vivo (`tools/npq_export.py`).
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

/// Voci dell'editor di riferimento non ancora realizzate:
/// l'elenco può solo accorciarsi.
const NOT_YET: &[&str] = &[
    // Rich Text è fuori ambito per decisione del 2026-12-12.
    "Plugin › Editor Rich Text",
    // Non applicabile.
    "Aiuto › Informazioni su Qt",
];

/// Ogni voce che nell'upstream ha un'icona la ha anche qui, ed è la stessa.
#[test]
fn menu_icons_match_upstream() {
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
        let mut label = norm(path.rsplit(" › ").next().unwrap()).replace("notepadpq", "oxipad");
        // Voce upstream rinominata in OxiPad (niente «PQ» nell'interfaccia).
        if label == "cerca pq" {
            label = "ricerca avanzata".to_string();
        }
        // Le voci del formatter in Strumenti sono in italiano in OxiPad.
        if label == "format document" {
            label = "formatta documento".to_string();
        } else if label == "format selection" {
            label = "formatta selezione".to_string();
        }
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
        "{} voci senza l'icona dell'upstream:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Scorciatoia confrontabile: modificatori in ordine fisso, minuscole.
fn norm_shortcut(shortcut: &str) -> String {
    let mut mods = Vec::new();
    let mut key = String::new();
    for part in shortcut.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => mods.push(0),
            "alt" => mods.push(1),
            "shift" => mods.push(2),
            "meta" | "super" => mods.push(3),
            other => key = other.to_string(),
        }
    }
    mods.sort_unstable();
    let names = ["ctrl", "alt", "shift", "meta"];
    let mut out: Vec<String> = mods.iter().map(|m| names[*m].to_string()).collect();
    if !key.is_empty() {
        out.push(key);
    }
    out.join("+")
}

type Containers = std::collections::BTreeMap<String, Vec<(String, String)>>;

/// Contenitore (menu o sottomenu, per percorso) → voci in ordine con la
/// scorciatoia normalizzata.
fn oxi_containers(state: &State) -> Containers {
    fn walk(path: &str, items: &[Entry], out: &mut Containers) {
        for entry in items {
            let (label, shortcut) = match entry {
                Entry::Item {
                    label, shortcut, ..
                } => (label, norm_shortcut(shortcut)),
                Entry::Sub { label, .. } => (label, String::new()),
                _ => continue,
            };
            out.entry(path.to_string())
                .or_default()
                .push((norm(label), shortcut));
            walk(&format!("{path} › {}", norm(label)), entry.children(), out);
        }
    }
    let mut out = Containers::new();
    for menu in state.menus().iter() {
        walk(&norm(&menu.title), &menu.items, &mut out);
    }
    out
}

fn npq_containers() -> Containers {
    let mut out = Containers::new();
    for row in NPQ_MENU.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = row.split('\t').collect();
        let parts: Vec<String> = cells[0]
            .split(" › ")
            .map(norm)
            .map(|part| {
                // Voce upstream rinominata in OxiPad (niente «PQ»;
                // le voci formatter in Strumenti sono in italiano).
                match part.as_str() {
                    "cerca pq" => "ricerca avanzata".to_string(),
                    "format document" => "formatta documento".to_string(),
                    "format selection" => "formatta selezione".to_string(),
                    _ => part,
                }
            })
            .collect();
        let (label, parent) = parts.split_last().unwrap();
        let shortcut = cells.get(3).map_or_else(String::new, |s| norm_shortcut(s));
        out.entry(parent.join(" › "))
            .or_default()
            .push((label.replace("notepadpq", "oxipad"), shortcut));
    }
    out
}

/// Voci di upstream non ancora pari, ognuna con il suo punto aperto noto.
/// L'elenco può solo accorciarsi: una voce sistemata
/// ma ancora qui fa fallire il test.
const KNOWN_GAPS: &[(&str, &str)] = &[
    (
        "latex › strumenti progetto › ✓ acceleratore c++ latex attivo",
        "non applicabile: lexer nativo",
    ),
    (
        "visualizza › lista degli include",
        "DEC-4: Ctrl+Shift+I resta «Aumenta indentazione»",
    ),
];

/// Contenitori il cui contenuto è dinamico (elenchi di file/finestre e
/// i dizionari hunspell installati sotto «Lingua dizionario»).
const DYNAMIC: &[&str] = &[
    "file › file recenti",
    "finestre",
    "documento › lingua dizionario",
];

/// Scorciatoie diverse da upstream per scelta registrata (DEC-4):
/// `percorso → scorciatoia di OxiPad`.
const SHORTCUT_DEVIATIONS: &[(&str, &str)] = &[];

/// Ogni menu e sottomenu ha le voci dell'editor di riferimento nello stesso ordine e
/// con le stesse scorciatoie; le voci in più di OxiPad stanno in coda.
#[test]
fn menubar_order_and_shortcuts_match_the_live_reference() {
    isolate_network();
    let env = Env::new("vista-ordine");
    let (state, _) = fresh(&env, 1, Doc::Tex);
    let have = oxi_containers(&state);
    let want = npq_containers();
    let mut wrong = Vec::new();
    for (path, upstream) in &want {
        if DYNAMIC.iter().any(|d| path == d) {
            continue;
        }
        let skipped = |label: &str| {
            let full = if path.is_empty() {
                label.to_string()
            } else {
                format!("{path} › {label}")
            };
            NOT_YET.iter().any(|p| full.starts_with(&norm(p)))
        };
        let Some(ours) = have.get(path) else {
            if !upstream.iter().all(|(l, _)| skipped(l)) {
                wrong.push(format!("{path}: contenitore assente"));
            }
            continue;
        };
        let our_labels: Vec<&str> = ours.iter().map(|(l, _)| l.as_str()).collect();
        let mut last = 0usize;
        for (label, shortcut) in upstream {
            if skipped(label) {
                continue;
            }
            match our_labels.iter().position(|l| l == label) {
                None => wrong.push(format!("{path} › {label}: voce assente")),
                Some(at) => {
                    if at < last {
                        wrong.push(format!("{path} › {label}: fuori ordine"));
                    }
                    last = last.max(at);
                    let full = format!("{path} › {label}");
                    let ours = &ours[at].1;
                    let allowed = SHORTCUT_DEVIATIONS
                        .iter()
                        .any(|(p, s)| norm(p) == full && norm_shortcut(s) == *ours);
                    if ours != shortcut && !allowed {
                        wrong.push(format!(
                            "{full}: scorciatoia «{ours}», upstream «{shortcut}»"
                        ));
                    }
                }
            }
        }
        // Le aggiunte di OxiPad solo in coda.
        let known: std::collections::HashSet<&str> =
            upstream.iter().map(|(l, _)| l.as_str()).collect();
        if let Some(first_extra) = our_labels.iter().position(|l| !known.contains(l))
            && our_labels[first_extra..].iter().any(|l| known.contains(l))
        {
            wrong.push(format!(
                "{path}: voce in più «{}» prima di voci dell'editor di riferimento",
                our_labels[first_extra]
            ));
        }
    }
    let mut stale = Vec::new();
    for (gap, reason) in KNOWN_GAPS {
        let before = wrong.len();
        wrong.retain(|line| !line.starts_with(&format!("{gap}:")));
        if wrong.len() == before {
            stale.push(format!(
                "{gap} ({reason}): ora è pari, toglila da KNOWN_GAPS"
            ));
        }
    }
    wrong.extend(stale);
    assert!(
        wrong.is_empty(),
        "{} scostamenti:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

// ── Riferimento vivo di barre e contestuali (A-01) ───────────────────────

const NPQ_TOOLBARS: &str = include_str!("../../../fixtures/ui/npq_toolbars.tsv");
const NPQ_CONTEXT: &str = include_str!("../../../fixtures/ui/npq_context.tsv");

fn fixture_rows(text: &'static str) -> Vec<Vec<&'static str>> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
        .collect()
}

/// Icona o etichetta come la vede upstream: `file-plus` oppure `"Testo"`.
fn fixture_face(icon: &str, text: &str) -> String {
    if icon.is_empty() {
        format!("\"{text}\"")
    } else {
        icon.trim_end_matches(".svg").to_string()
    }
}

fn upstream_bar(name: &str) -> Vec<(bool, String)> {
    fixture_rows(NPQ_TOOLBARS)
        .into_iter()
        .filter(|cells| cells[0] == name && cells[2] != "menu-item")
        .map(|cells| match cells[2] {
            "sep" => (false, "|".to_string()),
            "split" => (true, fixture_face(cells[3], cells[4])),
            _ => (false, fixture_face(cells[3], cells[4])),
        })
        .collect()
}

fn oxi_face(face: &Face) -> String {
    match face {
        Face::Icon(name) => name.to_string(),
        Face::Text(label) => format!("\"{label}\""),
    }
}

fn oxi_language_bar(mode: HighlightMode) -> Vec<(bool, String)> {
    toolbars::tools(mode, &BarState::default())
        .into_iter()
        .map(|tool| match tool {
            Tool::Sep => (false, "|".to_string()),
            Tool::Button { face, .. } => (false, oxi_face(&face)),
            Tool::Split { face, .. } => (true, oxi_face(&face)),
        })
        .collect()
}

fn oxi_main_bar() -> Vec<(bool, String)> {
    let catalog = toolbars::toolbar_items();
    toolbars::default_toolbar_items()
        .into_iter()
        .map(|key| {
            if key == "|" {
                return (false, "|".to_string());
            }
            let item = catalog
                .iter()
                .find(|item| item.key == key)
                .unwrap_or_else(|| panic!("manca «{key}» dal catalogo"));
            let face = crate::icons::for_action(&item.action)
                .map(str::to_string)
                .unwrap_or_else(|| format!("\"{}\"", item.label));
            (false, face)
        })
        .collect()
}

/// Ogni pulsante delle tre barre, nell'ordine e con l'icona del riferimento.
#[test]
fn toolbars_match_the_live_reference() {
    assert_eq!(
        oxi_main_bar(),
        upstream_bar("principale"),
        "barra principale"
    );
    assert_eq!(
        oxi_language_bar(HighlightMode::Markdown),
        upstream_bar("markdown"),
        "barra Markdown"
    );
    assert_eq!(
        oxi_language_bar(HighlightMode::Latex),
        upstream_bar("latex"),
        "barra LaTeX"
    );
    for mode in [HighlightMode::Markdown, HighlightMode::Latex] {
        for (_, face) in oxi_language_bar(mode) {
            let icon = face.trim_matches('"');
            if face.starts_with('"') || icon == "|" {
                continue;
            }
            assert!(crate::icons::handle(icon).is_some(), "manca {icon}");
        }
    }
}

/// Le voci di un menu contestuale, in forma piatta come la fixture.
fn flat_context(prefix: &str, items: &[menu::Entry], out: &mut Vec<String>) {
    for entry in items {
        match entry {
            menu::Entry::Sep => out.push(format!("{}|sep", prefix.trim_end_matches(" › "))),
            menu::Entry::Note(text) => out.push(format!("{prefix}{text}")),
            menu::Entry::Item { label, .. } => {
                out.push(format!("{prefix}{}", norm_ctx_path(label)));
            }
            menu::Entry::Sub { label, items } => {
                let path = format!("{prefix}{}", norm_ctx_path(label));
                out.push(path.clone());
                flat_context(&format!("{path} › "), items, out);
            }
        }
    }
}

/// «Cerca su… "testo"» cambia col testo: il confronto guarda la voce.
fn norm_ctx_path(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("Cerca su…") {
        return match rest.split_once(" › ") {
            Some((_, tail)) => format!("Cerca su… › {tail}"),
            None => "Cerca su…".to_string(),
        };
    }
    path.to_string()
}

fn upstream_context(name: &str) -> Vec<String> {
    fixture_rows(NPQ_CONTEXT)
        .into_iter()
        .filter(|cells| cells[0] == name)
        .map(|cells| norm_ctx_path(cells[1]))
        .collect()
}

fn oxi_context(info: context_menu::Info) -> Vec<String> {
    let mut flat = Vec::new();
    flat_context("", &context_menu::items(&info), &mut flat);
    flat
}

/// Menu contestuali di editor (LaTeX, tabella, Markdown) e scheda.
#[test]
fn context_menus_match_the_live_reference() {
    let tex = oxi_context(context_menu::Info {
        line: "\\documentclass{article}".into(),
        column: 8,
        latex: true,
        word: "documentclass".into(),
        ..context_menu::Info::default()
    });
    assert_eq!(tex, upstream_context("editor-tex"), "editor LaTeX");

    let table = "nome\tvalore\nalpha\t1\nbeta\t2\n";
    let tabular = oxi_context(context_menu::Info {
        selection: table.into(),
        line: table.lines().next().unwrap_or("").into(),
        column: 8,
        ..context_menu::Info::default()
    });
    assert_eq!(
        tabular,
        upstream_context("editor-tabella"),
        "editor tabella"
    );

    let md = "# Titolo\n\nTesto con [[destinazione]] e `codice`.\n";
    let line = md.lines().nth(2).unwrap_or("");
    let markdown = oxi_context(context_menu::Info {
        selection: md.into(),
        line: line.into(),
        column: line.find("[[destinazione]]").unwrap_or(0) + 3,
        markdown: true,
        wikilink: Some("destinazione".into()),
        ..context_menu::Info::default()
    });
    assert_eq!(
        markdown,
        upstream_context("editor-markdown"),
        "editor Markdown"
    );

    let mut tab = Vec::new();
    flat_context(
        "",
        &context_menu::tab_items(TabId(0), true, false),
        &mut tab,
    );
    // Le aggiunte di OxiPad solo in coda, come nella barra dei menu.
    let upstream = upstream_context("scheda");
    let (same, extra) = tab.split_at(upstream.len().min(tab.len()));
    assert_eq!(same, upstream, "menu della scheda");
    assert_eq!(
        extra,
        ["|sep", "A capo automatico (questo documento)"],
        "aggiunte al menu della scheda"
    );
}

// ── Barre LaTeX e Markdown (G-05, G-06) ──────────────────────────────────

use crate::bar_dialogs::{BarDialog, BarMsg, Field, Pick};
use crate::langbar::{BarCmd, Snippet, TableOp};
use crate::toolbars::{self, BarState, Face, Tool};

fn bar(state: &mut State, command: BarCmd) {
    let _ = update(state, Msg::Activate(Action::Bar(command)));
}

fn send(state: &mut State, message: BarMsg) {
    let _ = update(state, Msg::Bar(message));
}

fn document(state: &State) -> String {
    state.active_editor().unwrap().text().to_string()
}

fn replace_all(state: &mut State, content: &str, caret: usize) {
    state.edit_with(|text, _| {
        Some(textops::Edit {
            start: 0,
            end: text.len(),
            text: content.to_string(),
            selection: (caret, caret),
        })
    });
}

#[test]
fn latex_bar_dialogs_write_into_the_document() {
    isolate_network();
    let env = Env::new("vista-barra-tex");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let head = "\\documentclass{a}\n\\begin{document}\n";
    replace_all(&mut state, head, head.len());

    bar(&mut state, BarCmd::Do(Snippet::Section(3)));
    assert!(document(&state).ends_with("\\subsection{}"));
    assert_eq!(state.bar_section, 3, "il pulsante non ricorda la sezione");

    replace_all(&mut state, head, head.len());
    bar(&mut state, BarCmd::AskLabel);
    let _ = update(&mut state, Msg::PromptInput("eq:x".into()));
    let _ = update(&mut state, Msg::PromptSubmit);
    assert!(document(&state).ends_with("\\label{eq:x}"));

    replace_all(&mut state, head, head.len());
    bar(&mut state, BarCmd::AskLatexImage);
    send(&mut state, BarMsg::Text(Field::File, "a.png".into()));
    assert!(visible(&state, "Inserisci immagine").is_some());
    assert!(visible(&state, "OK").is_some(), "OK fuori dalla finestra");
    send(&mut state, BarMsg::Submit);
    assert!(state.bar_dialog.is_none());
    let text = document(&state);
    assert!(
        text.contains("\\usepackage{graphicx}\n\\begin{document}"),
        "{text}"
    );
    assert!(text.contains("\\includegraphics[width=0.8\\linewidth]{a.png}"));

    replace_all(&mut state, "", 0);
    bar(&mut state, BarCmd::TableRapid);
    send(&mut state, BarMsg::Pick(Pick::Columns, 3));
    assert!(visible(&state, "Tabella rapida").is_some());
    assert!(visible(&state, "OK").is_some(), "OK fuori dalla finestra");
    send(&mut state, BarMsg::Submit);
    assert!(document(&state).contains("Col 1 & Col 2 & Col 3 \\\\"));

    let at = document(&state).find("Col 1").unwrap();
    let table = document(&state);
    replace_all(&mut state, &table, at);
    bar(&mut state, BarCmd::Table(TableOp::ColumnRight));
    assert!(
        document(&state).contains("{|c|cc|c|}"),
        "{}",
        document(&state)
    );

    bar(&mut state, BarCmd::AskLatexImage);
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.bar_dialog.is_none(), "Esc non chiude il dialogo");
}

#[test]
fn markdown_bar_dialogs_write_into_the_document() {
    isolate_network();
    let env = Env::new("vista-barra-md");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    replace_all(&mut state, "", 0);

    // Ctrl+Shift+K apre il link sui documenti Markdown con la barra accesa.
    if !state.settings.lang_toolbar() {
        state.settings.toggle_lang_toolbar();
    }
    let key = keyboard::Key::Character("k".into());
    let _ = update(
        &mut state,
        Msg::Key(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyK),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT,
            text: None,
            repeat: false,
        }),
    );
    assert!(matches!(state.bar_dialog, Some(BarDialog::Link { .. })));
    send(&mut state, BarMsg::Text(Field::Url, "https://a.it".into()));
    send(&mut state, BarMsg::Submit);
    assert_eq!(document(&state), "[link](https://a.it)");

    replace_all(&mut state, "", 0);
    bar(&mut state, BarCmd::TableGrid);
    send(&mut state, BarMsg::GridHover(2, 2));
    assert!(visible(&state, "2 colonne × 2 righe").is_some());
    send(&mut state, BarMsg::GridPick(2, 2));
    assert!(document(&state).starts_with("| Col 1 | Col 2 |\n| ----- |"));

    bar(&mut state, BarCmd::MermaidValidate);
    assert!(visible(&state, "Validazione completata: 0 blocchi Mermaid validi.").is_some());
    send(&mut state, BarMsg::Cancel);
    assert!(state.bar_dialog.is_none());
}

/// Il menu contestuale è un menu vero (stessa resa dei menu della barra) e
/// il sottomenu «Converti in tabella» agisce sulla selezione.
#[test]
fn editor_context_menu_is_a_menu_and_converts_tables() {
    isolate_network();
    let env = Env::new("vista-contesto");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    replace_all(&mut state, "a,b\n1,2", 0);
    let _ = run_action(&mut state, Action::SelectAll);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::ContextMenu { x: 20.0, y: 8.0 }),
    );
    for label in [
        "Converti in tabella",
        "Taglia",
        "Seleziona tutto",
        "Chiedi all'AI",
        "Cerca su… \"a,b 1,2\"",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let convert = context_menu::Cmd::Convert {
        header: true,
        latex: false,
    };
    let _ = update(&mut state, Msg::Activate(Action::Context(convert)));
    assert_eq!(
        state.active_editor().unwrap().text(),
        "| a   | b   |\n|-----|-----|\n| 1   | 2   |"
    );
    assert!(state.popup.is_none() && state.context_menu.is_none());
}

/// Passando col mouse su una voce con sottomenu, anche nei menu contestuali
/// il sottomenu si apre.
#[test]
fn context_submenus_open_on_hover() {
    isolate_network();
    let env = Env::new("vista-sottomenu");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::ContextMenu { x: 20.0, y: 8.0 }),
    );
    let index = state
        .popup
        .as_ref()
        .unwrap()
        .items
        .iter()
        .position(
            |entry| matches!(entry, menu::Entry::Sub { label, .. } if label == "Chiedi all'AI"),
        )
        .unwrap();
    assert!(visible(&state, "Spiega").is_none());
    let _ = update(
        &mut state,
        Msg::HoverItem {
            path: vec![index],
            has_sub: true,
        },
    );
    assert!(visible(&state, "Spiega").is_some(), "sottomenu chiuso");
}

/// I menu contestuali si usano anche da tastiera, come quelli di Qt.
#[test]
fn context_menu_answers_to_the_keyboard() {
    isolate_network();
    let env = Env::new("vista-contesto-tasti");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::ContextMenu { x: 20.0, y: 8.0 }),
    );
    ensure_key(&mut state, &mut rt, keyboard::key::Named::ArrowDown);
    // La prima voce attiva: «Taglia» e «Copia» sono spente senza selezione.
    let hovered = state.menu_hover.clone().expect("nessuna voce scelta");
    assert!(matches!(
        &state.popup.as_ref().unwrap().items[hovered[0]],
        menu::Entry::Item { label, .. } if label == "Incolla"
    ));
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.popup.is_none() && state.context_menu.is_none());
}

/// La barra di stato ha i campi dell'upstream e segue il documento.
#[test]
fn status_bar_shows_the_upstream_fields() {
    isolate_network();
    let env = Env::new("vista-stato");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    replace_all(&mut state, "uno due\ntre", 0);
    let _ = run_action(&mut state, Action::SelectAll);
    for label in [
        "INS",
        "LF",
        "UTF-8",
        "Markdown",
        "(selezione: 11 caratteri, 2 righe)",
        "Riga 2, Col 4",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    // I messaggi spariscono dopo qualche secondo.
    state.status = "Fatto".to_string();
    assert!(visible(&state, "Fatto").is_some());
    state.status_since -= Duration::from_secs(5);
    assert!(visible(&state, "Fatto").is_none());
}

/// Anche i menu a comparsa di pannelli e Git sono menu veri, e le voci
/// eseguono il loro comando.
#[test]
fn panel_popups_are_menus() {
    isolate_network();
    let env = Env::new("vista-comparsa");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = update(
        &mut state,
        Msg::PopupOpen(vec![
            PopupItem::Item("Copia nome".into(), Msg::CopyText("x".into())),
            PopupItem::Sep,
        ]),
    );
    assert_eq!(state.popup.as_ref().map(|p| p.items.len()), Some(2));
    assert!(visible(&state, "Copia nome").is_some());
    let _ = update(
        &mut state,
        Msg::Activate(Action::Context(context_menu::Cmd::Popup(0))),
    );
    assert_eq!(state.status, "Copiato negli appunti");
    assert!(state.popup.is_none() && state.popup_menu.is_none());
}

/// «Personalizza barra degli strumenti» ha i due elenchi dell'upstream.
#[test]
fn customize_toolbar_has_the_two_lists() {
    isolate_network();
    let env = Env::new("vista-barra");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::CustomizeToolbar);
    for label in [
        "Azioni disponibili",
        "Toolbar corrente",
        "→",
        "←",
        "Su",
        "Giù",
        "+ Separatore",
        "Rimuovi",
        "Ripristina default",
        "OK",
        "Annulla",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
}

/// «Cerca» apre il pannello a quattro schede dell'upstream, con l'elenco
/// delle occorrenze.
#[test]
fn find_dock_has_the_four_tabs_and_lists_matches() {
    isolate_network();
    let env = Env::new("vista-cerca");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    replace_all(&mut state, "uno due\nuno\n", 0);
    let _ = run_action(&mut state, Action::Find);
    let _ = update(&mut state, Msg::FindInput("uno".into()));
    for label in find_dock::TABS {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    for label in ["Segna tutto", "Trova successivo", "Riga 2", "1 di 2"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    // Un clic sulla riga dell'elenco seleziona quell'occorrenza.
    let _ = update(&mut state, Msg::FindDock(find_dock::Edit::Goto(1)));
    assert_eq!(state.active_editor().unwrap().cursor().0, 11);
    let _ = update(&mut state, Msg::FindDock(find_dock::Edit::Tab(1)));
    for label in ["Sostituisci con:", "Sostituisci tutto", "Riga 2"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let _ = update(&mut state, Msg::ReplaceInput("tre".into()));
    let _ = update(&mut state, Msg::FindDock(find_dock::Edit::ReplaceAt(1)));
    assert_eq!(state.active_editor().unwrap().text(), "uno due\ntre\n");
}

/// Senza «Maiuscole/minuscole» la ricerca nella directory ignora il caso, e
/// il testo semplice non è un'espressione regolare nemmeno sostituendo.
#[test]
fn directory_search_is_literal_and_case_insensitive_by_default() {
    isolate_network();
    let env = Env::new("vista-cartella");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let dir = env.file("cerca");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "A.B aXb a.b\n").unwrap();
    let _ = run_action(&mut state, Action::ReplaceInFiles);
    let _ = update(
        &mut state,
        Msg::FindDock(find_dock::Edit::Dir(dir.display().to_string())),
    );
    let _ = update(&mut state, Msg::SearchInput("a.b".into()));
    let _ = update(&mut state, Msg::SearchReplaceInput(r"\x".into()));
    let task = update(&mut state, Msg::SearchRun);
    crate::menu_audit::drive(&mut state, task, &mut rt);
    assert_eq!(state.search_results.len(), 1, "{}", state.search_note);
    let task = update(&mut state, Msg::SearchReplaceConfirm);
    crate::menu_audit::drive(&mut state, task, &mut rt);
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "\\x aXb \\x\n"
    );
}

/// Le schede si riordinano trascinandole, come nell'upstream.
#[test]
fn dragging_a_tab_over_another_reorders_them() {
    isolate_network();
    let env = Env::new("vista-riordino");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let order = |state: &State| -> Vec<TabId> {
        state.model.snapshot().tabs.iter().map(|t| t.id).collect()
    };
    let before = order(&state);
    assert!(before.len() > 1);
    let (first, last) = (before[0], before[before.len() - 1]);
    state.pointer_pos = (200.0, 100.0);
    let _ = update(&mut state, Msg::TabDragStart(first));
    let _ = update(&mut state, Msg::Pointer(iced::Point::new(260.0, 140.0)));
    assert!(
        state.tab_drag.as_ref().is_some_and(|drag| drag.moved),
        "il trascinamento non ha superato la soglia"
    );
    let _ = update(&mut state, Msg::TabHover(last));
    assert_eq!(order(&state).last(), Some(&first));
    let _ = update(&mut state, Msg::PointerRelease);
    let _ = update(&mut state, Msg::TabHover(before[1]));
    assert_eq!(
        order(&state).last(),
        Some(&first),
        "rilasciato: non si muove"
    );
}

/// I prompt dei menu devono stare al centro della finestra e mostrare il
/// titolo: prima erano riquadri anonimi dentro l'area sbagliata.
#[test]
fn prompt_dialog_is_centered_in_the_window() {
    isolate_network();
    let env = Env::new("vista-prompt");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    state.prompt = Some(Prompt {
        title: "Rimuovi ogni N-esima riga".into(),
        hint: "N".into(),
        value: "2".into(),
        kind: PromptKind::RemoveEveryNth,
    });
    let bounds =
        visible(&state, "Rimuovi ogni N-esima riga").expect("il titolo del prompt non è visibile");
    // Il titolo sta a 16 px dal bordo del pannello; il pannello è largo
    // PROMPT_W e deve essere centrato nella finestra.
    let panel_left = bounds.x - 16.0;
    let expected = (WINDOW.0 - PROMPT_W) / 2.0;
    assert!(
        (panel_left - expected).abs() <= 2.0,
        "prompt non centrato: pannello a {panel_left}, atteso {expected}"
    );
}

/// Il prompt di aggiornamento mostra il messaggio per intero (a capo,
/// non troncato in un campo) e il pulsante «Aggiorna», non «OK».
#[test]
fn update_prompt_shows_aggiorna_button_and_wrapped_hint() {
    isolate_network();
    let env = Env::new("vista-aggiorna");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let hint = "OxiPad 1.0.0: scarica il nuovo binario e sostituisci quello in \
                esecuzione. Al termine riavvia l'app."
        .to_string();
    state.pending_update = Some(crate::PendingUpdate {
        tag: "v9.9.9".to_string(),
        asset: crate::ReleaseAsset {
            name: "oxipad-v9.9.9-linux-x86_64".to_string(),
            url: "https://example.test/oxipad".to_string(),
            size: 1,
            sha_url: None,
            sig_url: None,
        },
    });
    state.prompt = Some(Prompt {
        title: "Aggiornamento v9.9.9 disponibile".into(),
        hint: hint.clone(),
        value: String::new(),
        kind: PromptKind::UpdateInstall,
    });
    let _ = update(&mut state, Msg::Nothing);
    assert!(
        visible(&state, "Aggiorna").is_some(),
        "il pulsante «Aggiorna» non è visibile"
    );
    assert_eq!(
        visible(&state, "OK"),
        None,
        "il prompt di aggiornamento non deve chiedere testo"
    );
    let bounds = visible(&state, &hint).expect("il messaggio di aggiornamento non è visibile");
    assert!(
        bounds.height > 30.0,
        "messaggio troncato su una riga sola: {bounds:?}"
    );
    assert!(
        bounds.width <= PROMPT_W,
        "messaggio fuori dal pannello: {bounds:?}"
    );
    let _ = fs::remove_dir_all(&env.root);
}

/// Le zone di drop della vista divisa partono sotto la striscia delle
/// schede: coperte, ogni trascinamento di tab apriva lo split.
#[test]
fn split_drop_zones_start_below_the_tab_strip() {
    isolate_network();
    let env = Env::new("vista-drop");
    let (state, _) = fresh(&env, 1, Doc::Tex);
    let above_tabs = MENU_TOP + 1.0 + toolbars::TOOLBAR_H + 1.0 + 34.0;
    assert!(toolbars::editor_top(&state) >= above_tabs);
    if toolbars::lang_toolbar_view(&state).is_some() {
        assert!(
            toolbars::editor_top(&state) >= above_tabs + toolbars::LANG_TOOLBAR_H + 1.0,
            "la barra del linguaggio non è esclusa dalle zone di drop"
        );
    }
}

/// Un clic su una scheda non deve aprire la vista divisa: le strisce dei
/// bordi compaiono solo dopo un vero trascinamento.
#[test]
fn clicking_a_tab_does_not_open_the_split_view() {
    isolate_network();
    let env = Env::new("vista-clic-scheda");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    assert!(state.split.is_none());
    let first = state.model.snapshot().tabs[0].id;
    state.pointer_pos = (300.0, 20.0);
    let _ = update(&mut state, Msg::TabDragStart(first));
    // Il puntatore resta fermo: la striscia del bordo superiore è sotto di
    // lui, ma non è un trascinamento.
    let _ = update(&mut state, Msg::TabDragEdge(TabDragTarget::EdgeTop));
    let _ = update(&mut state, Msg::PointerRelease);
    assert!(state.split.is_none(), "un clic ha aperto la vista divisa");
    assert!(!state.panels.split_open);
    assert_eq!(state.model.snapshot().tabs[0].id, first);
}

/// Preferenze come nell'upstream: OK, Annulla (rimette com'era) e Applica.
#[test]
fn preferences_cancel_restores_and_apply_keeps() {
    isolate_network();
    let env = Env::new("vista-preferenze");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::Preferences);
    for label in ["OK", "Annulla", "Applica"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let size = state.settings.font_size();
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Font(2)));
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(!state.settings_open);
    assert_eq!(state.settings.font_size(), size, "Annulla non ripristina");
    let points = state.active_editor().unwrap().metrics().font_size;
    assert_eq!(points, size as f32, "l'editor non è tornato indietro");

    let _ = run_action(&mut state, Action::Preferences);
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Font(2)));
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Apply));
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Close));
    assert_eq!(state.settings.font_size(), size + 2);

    let _ = run_action(&mut state, Action::Preferences);
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Font(1)));
    let _ = update(&mut state, Msg::Preferences(preferences::Edit::Ok));
    assert!(!state.settings_open);
    assert_eq!(state.settings.font_size(), size + 3);
}

/// LaTeX a passaggio singolo si ripete quando il log lo chiede; gli
/// strumenti che si gestiscono da soli no.
#[test]
fn latex_reruns_only_when_asked_and_needed() {
    let log = "LaTeX Warning: Label(s) may have changed. Rerun to get cross-references right.";
    assert!(needs_rerun("pdflatex -synctex=1 doc.tex", log));
    assert!(needs_rerun("lualatex doc.tex", "Please (re)run LaTeX"));
    assert!(!needs_rerun("latexmk -pdf doc.tex", log));
    assert!(!needs_rerun(
        "pdflatex doc.tex",
        "Output written on doc.pdf"
    ));
    assert!(!needs_rerun("python3 doc.py", log));
    // Primo passaggio senza .aux: nessun «Rerun», ma riferimenti indefiniti.
    let first = "LaTeX Warning: There were undefined references.";
    assert!(!needs_rerun("pdflatex doc.tex", first));
    assert!(undefined_refs_on_first_pass("pdflatex doc.tex", first));
    assert!(!undefined_refs_on_first_pass("latexmk -pdf doc.tex", first));
    assert!(!undefined_refs_on_first_pass(
        "pdflatex doc.tex",
        "all good"
    ));
    // biblatex chiede BibTeX/Biber, non un altro passaggio del motore: non
    // deve innescare riesecuzioni inutili.
    let biblatex_bibtex = "LaTeX Warning: There were undefined references.\n\
Package biblatex Warning: Please (re)run BibTeX on the file(s):\n\
(biblatex)                \"doc\"\n\
(biblatex)                and rerun LaTeX afterwards.";
    assert!(!needs_rerun("xelatex doc.tex", biblatex_bibtex));
    assert!(!undefined_refs_on_first_pass(
        "xelatex doc.tex",
        biblatex_bibtex
    ));
    let biblatex_biber = "Package biblatex Warning: Please (re)run Biber on the file(s):\n\
(biblatex)                and rerun LaTeX afterwards.";
    assert!(!needs_rerun("pdflatex doc.tex", biblatex_biber));
}

#[test]
fn bibliography_tools_search_the_document_directory() {
    let env = vec![
        ("BIBINPUTS".to_string(), "/extra".to_string()),
        ("KEEP".to_string(), "1".to_string()),
    ];
    let result = environment_with_bibliography_paths(&env, Path::new("/docs"));
    let separator = if cfg!(windows) { ';' } else { ':' };
    let value = |key: &str| {
        result
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .unwrap()
    };
    assert_eq!(
        value("BIBINPUTS"),
        format!("/docs{separator}/extra{separator}")
    );
    let bst = value("BSTINPUTS");
    assert!(bst.starts_with(&format!("/docs{separator}")), "{bst}");
    assert!(bst.ends_with(separator), "{bst}");
    assert_eq!(value("KEEP"), "1");
    assert_eq!(
        result
            .iter()
            .filter(|(name, _)| name == "BIBINPUTS")
            .count(),
        1
    );
}

/// Editor a colonne col dialogo dell'upstream, anteprima compresa.
#[test]
fn column_editor_dialog_shows_every_control() {
    isolate_network();
    let env = Env::new("vista-colonne");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::ColumnEditor);
    for label in [
        "Valore iniziale:",
        "Incremento:",
        "Formato:",
        "Padding (cifre):",
        "Prefisso:",
        "Suffisso:",
        "Anteprima:",
        "OK",
        "Annulla",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
}

/// Revisione ortografica col dialogo dell'upstream.
#[test]
fn spell_review_dialog_shows_every_control() {
    isolate_network();
    let env = Env::new("vista-ortografia");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let _ = run_action(&mut state, Action::SpellReview);
    state.edit_with(|source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: "Una paroola qui".into(),
            selection: (0, 0),
        })
    });
    let answers = spell::parse_pipe("# paroola 4\n");
    let _ = update(&mut state, Msg::Spell(spell::Edit::Checked(Ok(answers))));
    for label in [
        "Lingua del dizionario:",
        "Parola non trovata nel dizionario",
        "Contesto",
        "Sostituisci con",
        "Suggerimenti",
        "Ignora",
        "Ignora tutto",
        "Sostituisci",
        "Sostituisci tutto",
        "Aggiungi al dizionario",
        "Chiudi",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
}

/// Impostazioni pagina, opzioni di stampa e stampante.
#[test]
fn print_dialogs_show_every_control() {
    isolate_network();
    let env = Env::new("vista-opzioni-stampa");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let shown = |state: &State, labels: &[&str]| {
        for label in labels {
            assert!(visible(state, label).is_some(), "manca «{label}»");
        }
    };
    let _ = run_action(&mut state, Action::PageSetup);
    shown(
        &state,
        &[
            "Formato carta",
            "Orientamento:",
            "Unità:",
            "Margini",
            "Pagine per foglio:",
            "Ordine delle pagine:",
            "OK",
            "Annulla",
        ],
    );
    let _ = update(&mut state, Msg::Print(print::Edit::Cancel));
    let _ = run_action(&mut state, Action::Print);
    shown(
        &state,
        &[
            "Preset:",
            "Intestazione (header)",
            "Piè di pagina (footer)",
            "Carattere:",
            "Dimensione:",
            "OK",
        ],
    );
    let _ = update(&mut state, Msg::Print(print::Edit::Accept));
    shown(
        &state,
        &["Stampante:", "Copie:", "Pagine:", "Stampa", "Annulla"],
    );
}

/// Ricerca incrementale: la barra cerca mentre si scrive e F3 scorre.
#[test]
fn incremental_search_bar_finds_while_typing() {
    isolate_network();
    let env = Env::new("vista-incrementale");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    state.edit_with(|source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: "rosa rosa rosa".into(),
            selection: (0, 0),
        })
    });
    let _ = run_action(&mut state, Action::IncrementalSearch);
    let _ = update(&mut state, Msg::QuickSearchInput("rosa".into()));
    let selection = |state: &State| {
        let editor = state.active_editor().unwrap();
        (editor.selection().anchor.0, editor.selection().head.0)
    };
    assert_eq!(selection(&state), (0, 4));
    assert!(visible(&state, "1 / 3").is_some(), "conteggio assente");
    assert!(visible(&state, "☐ Aa").is_some(), "opzione Case assente");
    assert!(visible(&state, "☐ .*").is_some(), "opzione Regex assente");
    assert!(visible(&state, "☐ \\b").is_some(), "opzione Word assente");
    let _ = update(&mut state, Msg::Incremental(incremental::Edit::Case));
    assert!(visible(&state, "☑ Aa").is_some(), "opzione Case non attiva");
    ensure_key(&mut state, &mut rt, keyboard::key::Named::F3);
    assert_eq!(selection(&state), (5, 9));
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(state.incremental.is_none(), "Esc non chiude la barra");
    assert!(state.active_editor().unwrap().find_highlights().is_empty());
}

/// Lista delle funzioni: filtro, ordinamento, aggiorna, numeri di riga e
/// gruppi per i linguaggi senza gerarchia, coi preset dell'upstream.
#[test]
fn function_list_has_filter_sort_and_line_numbers() {
    isolate_network();
    let env = Env::new("vista-funzioni");
    let (mut state, _) = fresh(&env, 1, Doc::Rs);
    let _ = run_action(&mut state, Action::LeftPanel(1));
    state.refresh_outline();
    for label in ["A↓", "↻", "— FUNZIONE —"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let _ = update(&mut state, Msg::OutlineFilter("zzz".into()));
    assert!(
        visible(&state, "— FUNZIONE —").is_none(),
        "il filtro non agisce"
    );
}

/// Include: stato dei file, gruppi, cartella di confronto e inserimento.
#[test]
fn include_list_shows_state_and_offers_the_unused_files() {
    isolate_network();
    let env = Env::new("vista-include");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    state.edit_with(|source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: "\\input{manca}\n".to_string(),
            selection: (0, 0),
        })
    });
    let other = env.file("avanzo.tex");
    std::fs::write(&other, "x").unwrap();
    let folder = other.parent().unwrap().to_path_buf();
    let _ = run_action(&mut state, Action::LeftPanel(5));
    let _ = update(
        &mut state,
        Msg::Include(include_list::Edit::FolderPicked(Some(folder))),
    );
    for label in ["\\input  (1)  ⚠1", "⚠  manca  (riga 1)", "📄  avanzo.tex"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let _ = update(
        &mut state,
        Msg::Include(include_list::Edit::Insert("input", other)),
    );
    let text = state.active_editor().unwrap().text().to_string();
    assert!(text.contains("\\input{avanzo}"), "{text}");
}

/// Rinominando `\begin{…}` e lasciando il nome, `\end{…}` segue.
#[test]
fn renaming_an_environment_updates_its_other_end() {
    isolate_network();
    let env = Env::new("vista-ambiente");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let set = |state: &mut State, text: &str, at: usize| {
        state.edit_with(|source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: text.to_string(),
                selection: (at, at),
            })
        });
        env_sync::follow(state);
    };
    // Il cursore entra nel nome, lo cambia e poi esce.
    set(&mut state, "\\begin{center}\nx\n\\end{center}\n", 8);
    set(&mut state, "\\begin{quote}\nx\n\\end{center}\n", 9);
    set(&mut state, "\\begin{quote}\nx\n\\end{center}\n", 14);
    assert_eq!(
        state.active_editor().unwrap().text(),
        "\\begin{quote}\nx\n\\end{quote}\n"
    );
    assert_eq!(state.active_editor().unwrap().cursor().0, 14);
}

/// Digitare `x` in `\begin{tabular}` (percorso tastiera reale) deve
/// rinominare anche `\end{tabular}` in `\end{tabularx}` all'uscita.
#[test]
fn typing_in_a_begin_environment_renames_its_end() {
    isolate_network();
    let env = Env::new("vista-ambiente-x");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    state.edit_with(|source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: "\\begin{tabular}{cc}\na & b \\\\\n\\end{tabular}\n".to_string(),
            selection: (14, 14),
        })
    });
    // Cursore in fondo al nome: digita `x`, poi esce dal token (freccia dx).
    let type_key = |state: &mut State, input: oxi_editor::KeyInput| {
        let _ = update(state, Msg::Editor(EditorMsg::Key(input)));
    };
    type_key(&mut state, oxi_editor::KeyInput::text("x".to_string()));
    assert!(
        state
            .active_editor()
            .unwrap()
            .text()
            .contains("\\begin{tabularx}"),
        "begin non modificato: {}",
        state.active_editor().unwrap().text()
    );
    type_key(
        &mut state,
        oxi_editor::KeyInput::new(oxi_editor::Key::Right),
    );
    assert_eq!(
        state.active_editor().unwrap().text(),
        "\\begin{tabularx}{cc}\na & b \\\\\n\\end{tabularx}\n"
    );
}

/// Un'immagine trascinata apre l'assistente in LaTeX e viene copiata in
/// `assets` in Markdown; gli altri file si aprono.
#[test]
fn dropped_images_are_inserted_not_opened() {
    isolate_network();
    let env = Env::new("vista-trascina");
    let image = env.file("foto.png");
    std::fs::write(&image, "x").unwrap();
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let tabs = state.model.snapshot().tabs.len();
    let _ = update(&mut state, Msg::FileDropped(image.clone()));
    assert!(state.bar_dialog.is_some(), "assistente figura non aperto");
    assert_eq!(state.model.snapshot().tabs.len(), tabs);

    let (mut state, _) = fresh(&env, 1, Doc::Md);
    let _ = update(&mut state, Msg::FileDropped(image));
    let text = state.active_editor().unwrap().text().to_string();
    assert!(text.contains("![foto](assets/foto-"), "{text}");
    let copies = std::fs::read_dir(env.file("assets")).unwrap().count();
    assert_eq!(copies, 1);
}

/// File browser: barra con percorso, Home, cartella, su e segui; eliminare
/// chiede conferma e annullando il file resta.
#[test]
fn chooser_options_are_visible_button_rows() {
    isolate_network();
    let env = Env::new("vista-chooser-bottoni");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    let _ = run_action(&mut state, Action::ExportAs);
    assert!(state.chooser.is_some(), "selettore Esporta come non aperto");
    for label in [
        "Esporta come",
        "Word DOCX",
        "Documento Word",
        ".docx",
        "›",
        "Annulla",
    ] {
        assert!(
            visible(&state, label).is_some(),
            "manca «{label}» nel selettore"
        );
    }
    // Anche l'elenco dell'aiuto contestuale usa righe-bottone visibili.
    let _ = run_action(&mut state, Action::ContextHelp);
    assert!(state.help.is_some(), "aiuto contestuale non aperto");
    let _ = fs::remove_dir_all(&env.root);
}

/// chiede conferma e annullando il file resta.
#[test]
fn file_browser_asks_before_deleting() {
    isolate_network();
    let env = Env::new("vista-browser");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    let _ = run_action(&mut state, Action::LeftPanel(0));
    for label in ["🏠", "📂", "⬆", "📍", "Nome ▲", "note.md"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let file = env.file("note.md");
    let _ = update(&mut state, Msg::FileBrowserDelete(file.clone()));
    assert!(visible(&state, "Sposta nel cestino").is_some());
    assert!(file.exists(), "eliminato senza conferma");
    let _ = update(&mut state, Msg::ChooserClose);
    assert!(state.chooser.is_none() && file.exists());

    let _ = update(&mut state, Msg::FileBrowserUp);
    assert!(!state.settings.follow_active_file(), "segui resta acceso");
}

/// Gestione progetti: nuovo, gruppo, file, salvataggio `.npqproj` e
/// riapertura; le modifiche non salvate chiedono conferma.
#[test]
fn project_manager_groups_files_and_saves_them() {
    use project::{Edit, Next};
    isolate_network();
    let env = Env::new("vista-progetto");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    let _ = run_action(&mut state, Action::LeftPanel(4));
    for label in ["Nuovo", "+Gruppo", "Rimuovi", "(nessun progetto)"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let send = |state: &mut State, edit| {
        let _ = update(state, Msg::Project(edit));
    };
    project::set_name(&mut state, "Demo");
    project::add_group(&mut state, "Testi");
    let note = env.file("note.md");
    send(
        &mut state,
        Edit::FilesPicked(vec![note.clone(), note.clone()]),
    );
    for label in ["Demo", "▾ Testi", "note.md"] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    assert_eq!(state.project.files(), std::slice::from_ref(&note));
    send(&mut state, Edit::Replace(Next::New));
    assert!(visible(&state, "Non salvare").is_some(), "nessuna conferma");
    let _ = update(&mut state, Msg::ChooserClose);

    let file = env.file("demo.npqproj");
    send(&mut state, Edit::Saved(Some(file.clone())));
    assert!(!state.project.dirty);
    send(&mut state, Edit::Select((0, Some(0))));
    send(&mut state, Edit::Remove);
    assert!(state.project.files().is_empty());
    send(&mut state, Edit::Opened(Some(file)));
    assert_eq!(state.project.files(), [note]);
}

/// Struttura JSON: albero, filtro, modifica di un valore nel documento e
/// voce di menu con la sua scorciatoia.
#[test]
fn json_panel_edits_the_document() {
    use json_xml::Edit;
    isolate_network();
    let env = Env::new("vista-json");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    state.edit_with(|source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: "{\"z\": 1, \"a\": \"x\"}".to_string(),
            selection: (0, 0),
        })
    });
    let _ = run_action(&mut state, Action::LeftPanel(7));
    let send = |state: &mut State, edit| {
        let _ = update(state, Msg::JsonXml(edit));
    };
    send(&mut state, Edit::Refresh);
    for label in [
        "⎁  Formatta",
        "Chiave / Tag",
        "z",
        "Oggetto (2 chiavi)",
        "\"x\"",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    send(&mut state, Edit::Modify(1));
    send(&mut state, Edit::Input("7".into()));
    send(&mut state, Edit::Submit);
    assert_eq!(
        state.active_editor().unwrap().text(),
        "{\n  \"z\": 7,\n  \"a\": \"x\"\n}\n"
    );
}

/// Cronologia locale: ogni salvataggio lascia uno snapshot, il ripristino
/// chiede conferma e rimette quel contenuto.
#[test]
fn local_history_lists_and_restores_saved_versions() {
    use local_history::Edit;
    isolate_network();
    let env = Env::new("vista-cronologia");
    let (mut state, _) = fresh(&env, 1, Doc::Md);
    state.settings.toggle_autobackup_enabled();
    let save = |state: &mut State, text: &str| {
        state.edit_with(|source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: text.to_string(),
                selection: (0, 0),
            })
        });
        let tab = state.active().unwrap();
        state.save_tab(tab);
    };
    save(&mut state, "prima\n");
    save(&mut state, "seconda\n");
    let _ = run_action(&mut state, Action::LocalHistory);
    for label in [
        "Ripristina questo snapshot",
        "Chiudi",
        "Snapshot di: note.md",
    ] {
        assert!(visible(&state, label).is_some(), "manca «{label}»");
    }
    let send = |state: &mut State, edit| {
        let _ = update(state, Msg::History(edit));
    };
    send(&mut state, Edit::Select(1));
    send(&mut state, Edit::Restore);
    assert!(visible(&state, "Sì").is_some(), "nessuna conferma");
    send(&mut state, Edit::Confirm);
    assert_eq!(state.active_editor().unwrap().text(), "prima\n");
    assert_eq!(
        std::fs::read_to_string(env.file("note.md")).unwrap(),
        "prima\n"
    );
}

/// Pannello Git come tool window: schede sopra il contenuto, sezioni con
/// badge, registro comprimibile e layout stretto con nomi lunghi.
#[test]
fn git_panel_is_a_tool_window_with_tabs_above_the_body() {
    isolate_network();
    let env = Env::new("vista-git-tool");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    state.git_tab_snapshot = Some((
        env.root.join("docs"),
        vec![
            gitview::RepoEntry {
                path: "src/modulo_lungo_con_nome.spec.rs".into(),
                orig_path: None,
                staged: 'M',
                unstaged: ' ',
            },
            gitview::RepoEntry {
                path: "docs/nota.md".into(),
                orig_path: None,
                staged: ' ',
                unstaged: 'M',
            },
            gitview::RepoEntry {
                path: "nuovo.txt".into(),
                orig_path: None,
                staged: '?',
                unstaged: '?',
            },
        ],
        Some("feature/una-branca-lunga-per-prova".into()),
    ));
    state.git_panel.tab = git_panel::Tab::Status;
    git_panel::log_line(&mut state, Some(true), "Commit di 2 file");
    assert!(
        state.git_panel.ops_view.text().contains("Commit di 2 file"),
        "il registro selezionabile non contiene la riga"
    );
    let size = iced::Size::new(260.0, 620.0);
    {
        let mut sim =
            Simulator::with_size(iced::Settings::default(), size, git_panel::view(&state));
        let bounds = |sim: &mut Simulator<'_, Msg>, label: &str| {
            sim.find(label)
                .ok()
                .and_then(|text| text.visible_bounds())
                .unwrap_or_else(|| panic!("«{label}» non visibile nel pannello Git"))
        };
        let tab = bounds(&mut sim, "Status");
        let body = bounds(&mut sim, "Modifiche in stage");
        assert!(
            tab.y + tab.height <= body.y + 1.0,
            "schede sotto il contenuto: tab={tab:?} corpo={body:?}"
        );
        for label in ["Modifiche in stage", "Modifiche", "Non tracciati", "▾ Log"] {
            let bounds = bounds(&mut sim, label);
            assert!(bounds.height >= 8.0, "«{label}» schiacciato: {bounds:?}");
        }
    }
    // Compresso: il pulsante cambia e la riga del registro sparisce.
    state.git_panel.ops_collapsed = true;
    {
        let mut sim =
            Simulator::with_size(iced::Settings::default(), size, git_panel::view(&state));
        assert!(
            sim.find("▸ Log").is_ok(),
            "pulsante registro compresso assente"
        );
        assert!(
            sim.find("Commit di 2 file").is_err(),
            "registro ancora visibile da compresso"
        );
    }
    // Vista Branch con nome lungo nel pannello stretto: resta disegnata.
    state.git_panel.tab = git_panel::Tab::Branch;
    state.git_panel.branches = vec![gitview::BranchInfo {
        name: "feature/una-branca-lunga-per-prova".into(),
        remote: false,
        current: true,
        upstream: "origin/feature/una-branca-lunga-per-prova".into(),
        ahead: 2,
        behind: 1,
        gone: false,
        subject: "Messaggio di commit lungo per verificare il ritaglio".into(),
        date: "2026-12-20".into(),
    }];
    let mut sim = Simulator::with_size(iced::Settings::default(), size, git_panel::view(&state));
    let branch = sim
        .find("feature/una-branca-lunga-per-prova")
        .ok()
        .and_then(|text| text.visible_bounds())
        .expect("branca lunga non disegnata");
    assert!(branch.height >= 10.0, "branca lunga tagliata: {branch:?}");
}

/// Alla misura predefinita (1200×750) ogni scheda delle Preferenze mostra
/// i pulsanti in fondo con il loro testo: con il corpo a `Shrink` la
/// scheda Editor schiacciava a zero OK/Annulla/Applica.
#[test]
fn preferences_buttons_are_visible_on_every_tab_at_the_default_size() {
    isolate_network();
    let env = Env::new("vista-preferenze-pulsanti");
    let (mut state, _) = fresh(&env, 1, Doc::Tex);
    let size = iced::Size::new(1200.0, 750.0);
    let _ = update(
        &mut state,
        Msg::WindowResized(iced::window::Id::unique(), size),
    );
    let _ = update(&mut state, Msg::Activate(Action::Preferences));
    for tab in 0..=8 {
        let _ = update(&mut state, Msg::Preferences(preferences::Edit::Tab(tab)));
        let mut sim = Simulator::with_size(iced::Settings::default(), size, view(&state));
        for label in [
            "OK",
            "Annulla",
            "Applica",
            "Autocompletamento",
            "Compilazione",
        ] {
            let bounds = sim
                .find(label)
                .ok()
                .and_then(|text| text.visible_bounds())
                .unwrap_or_else(|| panic!("scheda {tab}: «{label}» non visibile"));
            assert!(
                bounds.height >= 12.0 && bounds.y + bounds.height <= size.height,
                "scheda {tab}: «{label}» schiacciato o fuori: {bounds:?}"
            );
        }
    }
}

#[test]
fn escape_closes_the_command_palette() {
    isolate_network();
    let env = Env::new("vista-palette");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let task = update(&mut state, Msg::Activate(Action::Palette));
    crate::menu_audit::drive(&mut state, task, &mut rt);
    assert!(state.palette_open);
    let entries = filtered_actions(&state);
    let enabled = state
        .registry()
        .iter()
        .filter(|command| command.enabled)
        .count();
    assert_eq!(entries.len(), enabled, "palette non mostra tutti i comandi");
    assert!(
        entries.len() > 60,
        "palette ancora limitata: {}",
        entries.len()
    );
    ensure_key(&mut state, &mut rt, keyboard::key::Named::Escape);
    assert!(!state.palette_open, "Esc non chiude la palette");
    // Con il fuoco nel campo il widget cattura Esc: arriva come
    // `EscapeCaptured`, e basta lo stesso un tasto solo.
    let task = update(&mut state, Msg::Activate(Action::Palette));
    crate::menu_audit::drive(&mut state, task, &mut rt);
    let key = keyboard::Key::Named(keyboard::key::Named::Escape);
    let event = keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    };
    let _ = update(&mut state, Msg::EscapeCaptured(event.clone()));
    assert!(!state.palette_open, "Esc catturato non chiude la palette");
    // Senza niente da chiudere l'Esc catturato non tocca l'editor.
    let _ = update(&mut state, Msg::EscapeCaptured(event));
}

/// Stress: raffica deterministica (LCG) di toggle contraddittori,
/// cambio tema su tutti i temi, ciclo dei modi di evidenziazione e
/// apertura/chiusura dialoghi. A ogni passo la scheda attiva deve
/// sopravvivere; ogni 50 passi la finestra viene disposta davvero.
#[test]
fn raffica_toggle_contrastanti_non_crolla() {
    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state >> 33
    }

    isolate_network();
    let env = Env::new("vista-raffica");
    let (mut state, mut rt) = fresh(&env, 1, Doc::Tex);
    let toggles = [
        Action::ToggleWordWrap,
        Action::ToggleMinimap,
        Action::ToggleMinimapHover,
        Action::ToggleLineNumbers,
        Action::ToggleToolbar,
        Action::ToggleLangToolbar,
        Action::ToggleStatusbar,
        Action::ToggleBreadcrumbs,
        Action::ToggleStickyScroll,
        Action::ToggleFoldMargin,
        Action::ToggleShowWhitespace,
        Action::ToggleShowEol,
        Action::ToggleAutoIndent,
        Action::ToggleAutoClose,
        Action::ToggleSmartTypography,
        Action::ToggleParagraphFocus,
        Action::ToggleReadOnly,
        Action::ToggleFocusMode,
        Action::ToggleTypewriterMode,
        Action::TogglePlainTextMode,
        Action::ToggleSmartHighlight,
        Action::ToggleGitGutter,
        Action::ToggleLeftPanel,
        Action::ToggleRightPanel,
        Action::ToggleBottomPanel,
        Action::ToggleTheme,
    ];
    let themes = crate::themes::theme_names();
    let modes = crate::menu::languages();
    assert!(themes.len() >= 10 && modes.len() >= 10);

    let mut rng = 0x2545_f491_4f6c_dd1d_u64;
    for step in 0..400 {
        match (lcg(&mut rng) as usize) % 5 {
            0 => {
                let action = toggles[(lcg(&mut rng) as usize) % toggles.len()].clone();
                let task = run_action(&mut state, action);
                crate::menu_audit::drive(&mut state, task, &mut rt);
            }
            1 => {
                let name = &themes[(lcg(&mut rng) as usize) % themes.len()];
                state.settings.set_theme(name);
            }
            2 => {
                let mode = modes[(lcg(&mut rng) as usize) % modes.len()];
                if let Some(editor) = state.active_editor_mut() {
                    editor.set_highlight_mode(mode);
                }
                // Le combinazioni assurde (focus+typewriter+wrap spento…)
                // passano anche dal rendering completo.
                let task = update(&mut state, Msg::Nothing);
                crate::menu_audit::drive(&mut state, task, &mut rt);
            }
            3 => {
                let task = run_action(&mut state, Action::Preferences);
                crate::menu_audit::drive(&mut state, task, &mut rt);
            }
            _ => {
                let task = update(&mut state, Msg::Nothing);
                crate::menu_audit::drive(&mut state, task, &mut rt);
            }
        }
        assert!(
            state.active().is_some(),
            "scheda attiva persa al passo {step}"
        );
        if step % 50 == 49 {
            let _sim = Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(WINDOW.0, WINDOW.1),
                view(&state),
            );
        }
    }
    // Stato finale sano: un tema valido è attivo e la vista dispone.
    assert!(themes.iter().any(|t| t == &state.settings.theme_name()));
    let _sim = Simulator::with_size(
        iced::Settings::default(),
        iced::Size::new(WINDOW.0, WINDOW.1),
        view(&state),
    );
}

/// Punto 9: i comandi di modifica del dock esadecimale si vedono interi.
#[test]
fn hex_dock_edit_controls_are_visible() {
    isolate_network();
    let env = Env::new("vista-hex");
    let (mut state, _) = fresh(&env, 1, Doc::Rs);
    let path = env.root.join("vista.bin");
    fs::write(&path, b"0123456789abcdef0123456789").unwrap();
    assert!(state.open_path_at(path, 0, 0));
    state.panels.set_dock(8, true);
    let _ = update(&mut state, Msg::Hex(hex_view::Edit::Load));
    let _ = update(&mut state, Msg::Hex(hex_view::Edit::ByteInput("FF".into())));
    let _ = update(&mut state, Msg::Hex(hex_view::Edit::Overwrite));
    for label in [
        "Sovrascrivi",
        "Inserisci",
        "Elimina",
        "Sostituisci tutto",
        "Salva",
        "Annulla",
    ] {
        let bounds = visible(&state, label)
            .unwrap_or_else(|| panic!("«{label}» non visibile nel dock esadecimale"));
        assert!(
            bounds.height > 8.0 && bounds.width > 10.0,
            "«{label}» tagliato: {bounds:?}"
        );
    }
}

/// Punto 11: scheda «Catalogo» del Plugin Manager; senza chiave pubblica
/// nella build lo dice invece di installare senza verifica.
#[test]
fn plugin_catalog_tab_is_visible_and_refuses_without_a_key() {
    isolate_network();
    let env = Env::new("vista-catalogo");
    let (mut state, _) = fresh(&env, 1, Doc::Rs);
    let _ = update(&mut state, Msg::PluginManager(plugin_manager::Edit::Open));
    let _ = update(
        &mut state,
        Msg::PluginManager(plugin_manager::Edit::ShowCatalog),
    );
    for label in ["Installati", "Catalogo", "Aggiorna catalogo"] {
        let bounds = visible(&state, label)
            .unwrap_or_else(|| panic!("«{label}» non visibile nel Plugin Manager"));
        assert!(bounds.height > 8.0, "«{label}» tagliato: {bounds:?}");
    }
    if oxi_plugin::Verifier::official().is_err() {
        let status = &state.plugin_manager.as_ref().unwrap().catalog_status;
        assert!(status.contains("Chiave pubblica"), "{status}");
    }
    use plugin_manager::{CatalogState, catalog_state};
    assert_eq!(catalog_state(None, "1.0"), CatalogState::Missing);
    assert_eq!(catalog_state(Some("1.0"), "1.0"), CatalogState::Current);
    assert_eq!(
        catalog_state(Some("0.9"), "1.0"),
        CatalogState::Outdated("0.9".into())
    );
}

/// Punto 12 / oxi-note 4.5: un file aperto a pezzi lo dice nella barra.
#[test]
fn huge_file_mode_is_announced_in_the_status_bar() {
    isolate_network();
    let env = Env::new("vista-enorme");
    let (mut state, _) = fresh(&env, 1, Doc::Rs);
    let path = env.root.join("enorme-vista.txt");
    {
        use std::io::Write;
        let block = "riga di prova per il file enorme 0123456789\n".repeat(16 * 1024);
        let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
        let mut written = 0usize;
        while written <= oxi_editor::MAPPED_SNAPSHOT_MIN_BYTES {
            file.write_all(block.as_bytes()).unwrap();
            written += block.len();
        }
    }
    assert!(state.open_path_at(path.clone(), 0, 0));
    // Prima modifica: il documento passa a pezzi.
    let _ = update(
        &mut state,
        Msg::Editor(EditorMsg::Key(oxi_editor::KeyInput::text("x"))),
    );
    assert!(state.active_editor().unwrap().is_piecewise());
    assert!(
        visible(&state, "⚠ File enorme").is_some(),
        "indicatore assente"
    );
    let _ = fs::remove_file(path);
}
