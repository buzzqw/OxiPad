//! Menu contestuali dell'editor e delle schede: stesse voci e sottomenu di
//! NotePadPQ (`editor_widget.contextMenuEvent`, `tab_manager`, plugin).

use crate::menu::{Action, Entry};
use crate::{Msg, PopupItem, State};
use iced::Task;
use oxi_ui_model::TabId;
use regex::Regex;
use std::sync::LazyLock;

/// Ciò che si trova nel punto del clic.
#[derive(Debug, Clone, Default)]
pub(crate) struct Info {
    pub selection: String,
    pub read_only: bool,
    /// Parola sotto il cursore.
    pub word: String,
    /// Controllo ortografico attivo: codice della lingua del dizionario.
    pub spell_language: Option<String>,
    /// Parola errata al clic: intervallo, parola e suggerimenti.
    pub misspelled: Option<(usize, usize, String, Vec<String>)>,
    pub line: String,
    /// Colonna del clic nella riga, in byte.
    pub column: usize,
    pub latex: bool,
    pub markdown: bool,
    pub wikilink: Option<String>,
    /// Segnalazioni LanguageTool al cursore.
    pub language_tool: Vec<(usize, usize, String, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cmd {
    Run(Box<Action>),
    Tab(Box<Action>, TabId),
    SpellReplace(usize, usize, String),
    SpellAdd(String),
    SpellIgnore(String),
    SpellSelect(usize, usize),
    Convert {
        header: bool,
        latex: bool,
    },
    Wikilink(String),
    Semantic {
        key: String,
        cite: bool,
    },
    Texdoc(String),
    Ctan(String),
    Search {
        engine: &'static str,
        query: String,
    },
    Ai(AiAsk),
    /// Voce di un menu a comparsa: indice nell'elenco aperto.
    Popup(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AiAsk {
    File,
    Selection,
    /// Indice in [`AI_ACTIONS`].
    Do(usize),
}

/// Le prime cinque azioni AI di NotePadPQ: etichetta e richiesta.
pub(crate) const AI_ACTIONS: [(&str, &str); 5] = [
    (
        "Spiega",
        "Spiega questo codice in modo chiaro e conciso, riga per riga se necessario.",
    ),
    (
        "Refactoring",
        "Refactorizza questo codice migliorando leggibilità, struttura e manutenibilità senza cambiare il comportamento esterno.",
    ),
    (
        "Docstring",
        "Scrivi una docstring completa e professionale per questa funzione/classe, con parametri, return e esempi.",
    ),
    (
        "Correggi bug",
        "Analizza questo codice, identifica i bug e proponi la versione corretta con spiegazione.",
    ),
    (
        "Ottimizza",
        "Ottimizza questo codice per performance e memoria, spiegando le modifiche.",
    ),
];

const DICTIONARIES: [(&str, &str); 6] = [
    ("it", "Italiano"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("pl", "Polski"),
];

/// Motori di ricerca di serie: chiave, nome e indirizzo (vuoto = pannello
/// Wikipedia del plugin).
pub(crate) const ENGINES: [(&str, &str); 6] = [
    ("Wikipedia", ""),
    ("Google", "https://www.google.com/search?q={query}"),
    (
        "StackOverflow",
        "https://stackoverflow.com/search?q={query}",
    ),
    ("Reddit", "https://www.reddit.com/search/?q={query}"),
    ("DuckDuckGo", "https://duckduckgo.com/?q={query}"),
    ("GitHub", "https://github.com/search?q={query}"),
];

fn item(label: impl Into<String>, cmd: Cmd) -> Entry {
    Entry::Item {
        label: label.into(),
        action: Action::Context(cmd),
        shortcut: "".into(),
        check: None,
        radio: false,
        enabled: true,
    }
}

fn std_item(label: &str, action: Action, on: bool) -> Entry {
    let mut entry = item(label, Cmd::Run(Box::new(action)));
    if let Entry::Item { enabled, .. } = &mut entry {
        *enabled = on;
    }
    entry
}

fn sub(label: impl Into<String>, items: Vec<Entry>) -> Entry {
    Entry::Sub {
        label: label.into(),
        items,
    }
}

static SEMANTIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\\(label|ref|eqref|pageref|autoref|cref|Cref|[a-zA-Z]*cite[a-zA-Z]*\*?)(?:\[[^\]]*\])*\{([^}]*)\}",
    )
    .expect("regex")
});
static PACKAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\\(?:usepackage|RequirePackage|documentclass)(?:\[[^\]]*\])?\{([^}]+)\}")
        .expect("regex")
});
static COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([A-Za-z@]+)").expect("regex"));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^,\s]+").expect("regex"));

/// «Vai alla definizione…» per l'etichetta, il riferimento o la citazione
/// sotto il clic.
fn semantic(line: &str, column: usize) -> Option<Entry> {
    let found = SEMANTIC.captures_iter(line).find(|c| {
        c.get(0)
            .is_some_and(|m| m.start() <= column && column < m.end())
    })?;
    let command = found.get(1)?.as_str();
    let cite = command.contains("cite");
    let keys = found.get(2)?;
    // Con più chiavi vale quella sotto il clic, altrimenti la prima.
    let mut start = keys.start();
    let mut chosen = None;
    for part in keys.as_str().split(',') {
        let end = start + part.len();
        let key = part.trim();
        if !key.is_empty() && (chosen.is_none() || (start..=end).contains(&column)) {
            chosen = Some(key.to_string());
        }
        start = end + 1;
    }
    let key = chosen?;
    let text = if cite {
        "Apri la voce BibTeX"
    } else if command == "label" {
        "Vai alla definizione dell'etichetta"
    } else {
        "Vai alla definizione del riferimento"
    };
    Some(item(format!("{text}: {key}"), Cmd::Semantic { key, cite }))
}

/// Comando o pacchetto sotto il clic, per la documentazione.
fn documentation(line: &str, column: usize) -> Option<(String, Option<String>)> {
    let within = |start: usize, end: usize| (start..=end).contains(&column);
    for found in PACKAGE.captures_iter(line) {
        let names = found.get(1)?;
        if within(names.start(), names.end()) {
            let under = NAME
                .find_iter(names.as_str())
                .find(|n| within(names.start() + n.start(), names.start() + n.end()))
                .map(|n| n.as_str());
            let package = under
                .unwrap_or_else(|| names.as_str().split(',').next().unwrap_or("").trim())
                .to_string();
            return Some((package.clone(), Some(package)));
        }
    }
    COMMAND.captures_iter(line).find_map(|found| {
        let all = found.get(0)?;
        within(all.start(), all.end()).then(|| (found[1].to_string(), None))
    })
}

/// Voci del menu contestuale dell'editor, nell'ordine di NotePadPQ.
pub(crate) fn items(info: &Info) -> Vec<Entry> {
    let mut out = Vec::new();
    if let Some((start, end, word, suggestions)) = &info.misspelled {
        if suggestions.is_empty() {
            out.push(Entry::Note("(nessun suggerimento)".into()));
        }
        out.extend(
            suggestions
                .iter()
                .take(8)
                .map(|s| item(s.clone(), Cmd::SpellReplace(*start, *end, s.clone()))),
        );
        out.push(Entry::Sep);
        out.push(item("Aggiungi al dizionario", Cmd::SpellAdd(word.clone())));
        out.push(item("Ignora tutto", Cmd::SpellIgnore(word.clone())));
        out.push(Entry::Sep);
    }
    if crate::tabular_text::parse(&info.selection).is_some() {
        let formats = [("Markdown", false), ("LaTeX tabularx", true)].map(|(name, latex)| {
            let rows = [
                ("Prima riga come intestazione", true),
                ("Tutte le righe come dati", false),
            ]
            .map(|(label, header)| item(label, Cmd::Convert { header, latex }));
            sub(name, rows.into())
        });
        out.push(sub("Converti in tabella", formats.into()));
        out.push(Entry::Sep);
    }
    if let Some(current) = &info.spell_language {
        if !matches!(out.last(), None | Some(Entry::Sep)) {
            out.push(Entry::Sep);
        }
        let languages = DICTIONARIES
            .iter()
            .map(|&(code, name)| {
                let mut entry = std_item(name, Action::SetDictionary(code), true);
                if let Entry::Item { check, radio, .. } = &mut entry {
                    *check = Some(code == current);
                    *radio = true;
                }
                entry
            })
            .collect();
        out.push(sub("Lingua dizionario", languages));
        out.push(Entry::Sep);
    }
    let selected = !info.selection.is_empty();
    out.push(std_item("Taglia", Action::Cut, selected && !info.read_only));
    out.push(std_item("Copia", Action::Copy, selected));
    out.push(std_item("Incolla", Action::Paste, !info.read_only));
    out.push(Entry::Sep);
    if !info.line.is_empty() {
        out.push(std_item(
            "Vai alla corrispondenza (parentesi/ambiente)",
            Action::GotoMatch,
            true,
        ));
        out.push(Entry::Sep);
        if info.markdown
            && let Some(target) = &info.wikilink
        {
            out.push(item(
                format!("Apri wikilink: [[{target}]]"),
                Cmd::Wikilink(target.clone()),
            ));
            out.push(Entry::Sep);
        }
        if info.latex {
            if let Some(entry) = semantic(&info.line, info.column) {
                out.push(entry);
                out.push(Entry::Sep);
            }
            if let Some((target, package)) = documentation(&info.line, info.column) {
                out.push(item(
                    format!("Apri texdoc: {target}"),
                    Cmd::Texdoc(target.clone()),
                ));
                let package = package.unwrap_or(target);
                out.push(item(
                    format!("Apri documentazione CTAN: {package}"),
                    Cmd::Ctan(package),
                ));
                out.push(Entry::Sep);
            }
        }
    }
    out.push(std_item("Seleziona tutto", Action::SelectAll, true));

    let mut ai = vec![
        item("Chiedi sul file corrente", Cmd::Ai(AiAsk::File)),
        item("Chiedi sulla selezione", Cmd::Ai(AiAsk::Selection)),
        Entry::Sep,
    ];
    ai.extend(
        AI_ACTIONS
            .iter()
            .enumerate()
            .map(|(i, (label, _))| item(*label, Cmd::Ai(AiAsk::Do(i)))),
    );
    out.push(sub("Chiedi all'AI", ai));
    if !info.language_tool.is_empty() {
        let mut found = Vec::new();
        for (start, end, message, suggestions) in &info.language_tool {
            found.push(Entry::Note(message.clone()));
            if !suggestions.is_empty() {
                found.push(Entry::Sep);
            }
            found.extend(suggestions.iter().map(|s| {
                item(
                    format!("Sostituisci con: {s}"),
                    Cmd::SpellReplace(*start, *end, s.clone()),
                )
            }));
            found.push(item(
                "Seleziona nel documento",
                Cmd::SpellSelect(*start, *end),
            ));
        }
        out.push(sub("LanguageTool", found));
    }
    let query = if info.selection.trim().is_empty() {
        info.word.trim()
    } else {
        info.selection.trim()
    };
    if !query.is_empty() {
        let mut shown: String = query.split_whitespace().collect::<Vec<_>>().join(" ");
        if shown.chars().count() > 30 {
            shown = shown.chars().take(30).collect();
            shown.push('…');
        }
        let engines = ENGINES
            .iter()
            .map(|&(engine, _)| {
                item(
                    engine,
                    Cmd::Search {
                        engine,
                        query: query.to_string(),
                    },
                )
            })
            .collect();
        out.push(sub(format!("Cerca su… \"{shown}\""), engines));
    }

    // Aggiunte di OxiPad.
    out.push(Entry::Sep);
    let colors = (1..=5u8)
        .map(|color| {
            std_item(
                &format!("Colore {color}"),
                Action::MarkWithColor(color),
                true,
            )
        })
        .collect();
    out.push(sub("Segna con colore", colors));
    out.push(std_item("Rimuovi tutti i mark", Action::ClearMarks, true));
    out
}

/// Voci di menu per un elenco di comandi a comparsa.
pub(crate) fn popup_items(items: &[PopupItem]) -> Vec<Entry> {
    items
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            PopupItem::Item(label, _) => item(label.clone(), Cmd::Popup(index)),
            PopupItem::Sep => Entry::Sep,
        })
        .collect()
}

/// Voci del menu di una scheda, nell'ordine di NotePadPQ.
pub(crate) fn tab_items(tab: TabId, has_path: bool, pinned: bool) -> Vec<Entry> {
    let entry = |label: &str, action: Action, on: bool| {
        let mut entry = item(label, Cmd::Tab(Box::new(action), tab));
        if let Entry::Item { enabled, .. } = &mut entry {
            *enabled = on;
        }
        entry
    };
    vec![
        entry("Chiudi", Action::Close, true),
        entry("Chiudi gli altri", Action::CloseOthers, true),
        entry("Chiudi tutti", Action::CloseAll, true),
        Entry::Sep,
        entry("Copia percorso del file", Action::CopyPath, has_path),
        entry(
            "Apri cartella contenente",
            Action::OpenContainingFolder,
            has_path,
        ),
        entry("Apri terminale qui", Action::ToolsOpenTerminal, has_path),
        Entry::Sep,
        entry("Clona documento", Action::CloneDocument, true),
        entry(
            if pinned {
                "Rimuovi dai fissati"
            } else {
                "Fissa nei recenti"
            },
            Action::PinRecentToggle,
            has_path,
        ),
    ]
}

/// Testo passato all'AI: la richiesta seguita dal codice recintato.
fn fenced(state: &State, selection_only: bool, limit: usize) -> Option<String> {
    let editor = state.active_editor()?;
    let selected = editor.selected_text();
    let code = if selection_only && !selected.trim().is_empty() {
        selected
    } else {
        editor.text()
    };
    if code.trim().is_empty() {
        return None;
    }
    let language = crate::active_path(state)
        .and_then(|path| path.extension().map(|e| e.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let code: String = code.chars().take(limit).collect();
    Some(format!("```{language}\n{code}\n```"))
}

/// Esegue un comando plugin senza toccare la selezione del documento.
fn send(state: &mut State, plugin: &str, command: &str, text: String, params: serde_json::Value) {
    match state.apply_plugin_command(plugin, command, text, Some(params)) {
        Ok((message, body)) => {
            state.plugin_output = body.unwrap_or_else(|| message.clone());
            state.status = message;
        }
        Err(error) => {
            state.plugin_output.clone_from(&error);
            state.status = error;
        }
    }
}

fn ai(state: &mut State, ask: AiAsk) -> Task<Msg> {
    let (plugin, panel) = ("oxipad.ai".to_string(), "ai".to_string());
    let body = match ask {
        AiAsk::File => fenced(state, false, 10_000).map(|code| {
            let name = crate::active_path(state)
                .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| "file".to_string());
            format!("File: {name}\n\n{code}\n\n")
        }),
        AiAsk::Selection => fenced(state, true, 8_000).map(|code| format!("{code}\n\n")),
        AiAsk::Do(i) => fenced(state, true, 8_000)
            .and_then(|code| AI_ACTIONS.get(i).map(|(_, ask)| format!("{ask}\n\n{code}"))),
    };
    let Some(prompt) = body else {
        state.status = "Niente da chiedere: il documento è vuoto".to_string();
        return Task::none();
    };
    state.plugin_panel_inputs.insert(
        (plugin.clone(), panel, "prompt".to_string()),
        prompt.clone(),
    );
    if matches!(ask, AiAsk::Do(_)) {
        let params = serde_json::json!({"inputs": {"prompt": prompt}, "checks": {}});
        send(state, &plugin, "chat", prompt, params);
        return Task::none();
    }
    // La richiesta resta da completare nel pannello.
    crate::update(state, Msg::LeftTab(2))
}

fn search(state: &mut State, engine: &str, query: &str) -> Task<Msg> {
    let Some(&(_, url)) = ENGINES.iter().find(|(name, _)| *name == engine) else {
        return Task::none();
    };
    if url.is_empty() {
        let params = serde_json::json!({"inputs": {"query": query}, "checks": {}});
        send(
            state,
            "oxipad.websearch",
            "wikipedia",
            query.to_string(),
            params,
        );
        return Task::none();
    }
    state.status = crate::open_url(&url.replace("{query}", &quote_plus(query)));
    Task::none()
}

/// Codifica di una query nell'indirizzo, come `urllib.parse.quote_plus`.
fn quote_plus(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Esegue una voce di menu contestuale.
pub(crate) fn run(state: &mut State, cmd: Cmd) -> Task<Msg> {
    state.set_editor_keyboard(true);
    let msg = match cmd {
        Cmd::Run(action) => return crate::run_action(state, *action),
        Cmd::Tab(action, tab) => Msg::TabContextRun(*action, tab),
        Cmd::SpellReplace(start, end, text) => Msg::SpellReplace(start, end, text),
        Cmd::SpellAdd(word) => Msg::SpellAddWord(word),
        Cmd::SpellIgnore(word) => Msg::SpellIgnoreWord(word),
        Cmd::SpellSelect(start, end) => Msg::SpellSelect(start, end),
        Cmd::Wikilink(target) => Msg::OpenWikilink(target),
        Cmd::Semantic { key, cite } => {
            crate::semantic_jump_to(state, &key, cite);
            return Task::none();
        }
        Cmd::Texdoc(target) => {
            // `texdoc` di sistema; senza, la ricerca su CTAN.
            if std::process::Command::new("texdoc")
                .arg(&target)
                .spawn()
                .is_ok()
            {
                state.status = format!("texdoc {target}");
                return Task::none();
            }
            Msg::OpenExternalUrl(format!(
                "https://ctan.org/search?phrase={}",
                quote_plus(&target)
            ))
        }
        Cmd::Ctan(package) => {
            let safe: String = package
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "_.+-".contains(*c))
                .collect();
            Msg::OpenExternalUrl(if safe.is_empty() {
                "https://ctan.org/".to_string()
            } else {
                format!("https://ctan.org/pkg/{safe}")
            })
        }
        Cmd::Convert { header, latex } => {
            crate::apply_text_transform(
                state,
                if latex {
                    "Tabella convertita in LaTeX"
                } else {
                    "Tabella convertita in Markdown"
                },
                |text| {
                    crate::tabular_text::parse(text)
                        .map(|rows| crate::tabular_text::build(&rows, header, latex))
                },
            );
            return Task::none();
        }
        Cmd::Search { engine, query } => return search(state, engine, &query),
        Cmd::Ai(ask) => return ai(state, ask),
        Cmd::Popup(index) => {
            let picked = state
                .popup_menu
                .take()
                .and_then(|menu| menu.items.into_iter().nth(index));
            match picked {
                Some(PopupItem::Item(_, message)) => message,
                _ => return Task::none(),
            }
        }
    };
    crate::update(state, msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &[Entry]) -> Vec<String> {
        items
            .iter()
            .map(|entry| match entry {
                Entry::Item { label, enabled, .. } => {
                    format!("{}{label}", if *enabled { "" } else { "~" })
                }
                Entry::Sub { label, .. } => format!("{label} ▸"),
                Entry::Note(text) => format!("~{text}"),
                Entry::Sep => "—".to_string(),
            })
            .collect()
    }

    fn sub<'a>(items: &'a [Entry], name: &str) -> &'a [Entry] {
        items
            .iter()
            .find_map(|entry| match entry {
                Entry::Sub { label, items } if label.starts_with(name) => Some(items.as_slice()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("manca il sottomenu {name}"))
    }

    const OWN: [&str; 2] = ["Segna con colore ▸", "Rimuovi tutti i mark"];

    #[test]
    fn plain_click_has_the_upstream_entries_in_order() {
        let info = Info {
            word: "ciao".into(),
            line: "ciao mondo".into(),
            column: 2,
            ..Info::default()
        };
        let items = items(&info);
        let mut expected = vec![
            "~Taglia",
            "~Copia",
            "Incolla",
            "—",
            "Vai alla corrispondenza (parentesi/ambiente)",
            "—",
            "Seleziona tutto",
            "Chiedi all'AI ▸",
            "Cerca su… \"ciao\" ▸",
            "—",
        ];
        expected.extend(OWN);
        assert_eq!(labels(&items), expected);
        assert_eq!(
            labels(sub(&items, "Cerca su")),
            [
                "Wikipedia",
                "Google",
                "StackOverflow",
                "Reddit",
                "DuckDuckGo",
                "GitHub"
            ]
        );
        assert_eq!(
            labels(sub(&items, "Chiedi all'AI")),
            [
                "Chiedi sul file corrente",
                "Chiedi sulla selezione",
                "—",
                "Spiega",
                "Refactoring",
                "Docstring",
                "Correggi bug",
                "Ottimizza"
            ]
        );
    }

    #[test]
    fn tabular_selection_offers_both_formats_with_header_choice() {
        let info = Info {
            selection: "a,b\n1,2".into(),
            ..Info::default()
        };
        let items = items(&info);
        assert_eq!(labels(&items)[0], "Converti in tabella ▸");
        let convert = sub(&items, "Converti");
        assert_eq!(labels(convert), ["Markdown ▸", "LaTeX tabularx ▸"]);
        assert_eq!(
            labels(sub(convert, "LaTeX")),
            ["Prima riga come intestazione", "Tutte le righe come dati"]
        );
        assert!(labels(&items).contains(&"Taglia".to_string()));
        assert!(labels(&items).contains(&"Cerca su… \"a,b 1,2\" ▸".to_string()));
    }

    #[test]
    fn spelling_comes_first_and_the_language_is_a_radio_submenu() {
        let info = Info {
            spell_language: Some("de".into()),
            misspelled: Some((0, 4, "cioa".into(), vec!["ciao".into()])),
            ..Info::default()
        };
        let items = items(&info);
        assert_eq!(
            labels(&items)[..4],
            ["ciao", "—", "Aggiungi al dizionario", "Ignora tutto"]
        );
        let languages = sub(&items, "Lingua dizionario");
        assert_eq!(languages.len(), 6);
        assert!(languages.iter().all(|entry| matches!(
            entry,
            Entry::Item { check: Some(on), radio: true, label, .. }
                if *on == (label == "Deutsch")
        )));
        let none = Info {
            misspelled: Some((0, 4, "xqzt".into(), Vec::new())),
            ..Info::default()
        };
        assert_eq!(labels(&super::items(&none))[0], "~(nessun suggerimento)");
    }

    #[test]
    fn latex_click_offers_definition_and_documentation() {
        let at = |line: &str, needle: &str| {
            labels(&items(&Info {
                latex: true,
                line: line.into(),
                column: line.find(needle).unwrap(),
                ..Info::default()
            }))
        };
        let got = at("see \\ref{fig:a} now", "fig");
        assert!(got.contains(&"Vai alla definizione del riferimento: fig:a".to_string()));
        assert!(!got.iter().any(|l| l.contains("texdoc")), "{got:?}");
        let got = at("\\cite[p.~1]{a,b}", "b}");
        assert!(
            got.contains(&"Apri la voce BibTeX: b".to_string()),
            "{got:?}"
        );
        let got = at("\\label{x}", "x");
        assert!(got.contains(&"Vai alla definizione dell'etichetta: x".to_string()));
        let got = at("\\usepackage{tikz,amsmath}", "amsmath");
        assert!(got.contains(&"Apri texdoc: amsmath".to_string()));
        assert!(got.contains(&"Apri documentazione CTAN: amsmath".to_string()));
        let got = at("\\section{Titolo}", "\\section");
        assert!(got.contains(&"Apri texdoc: section".to_string()));
        assert!(
            !at("testo semplice", "semplice")
                .iter()
                .any(|l| l.contains("texdoc"))
        );
    }
}
