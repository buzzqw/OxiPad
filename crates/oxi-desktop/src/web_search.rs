//! Ricerca Web (P-16), come `plugins/websearch_plugin.py`:
//! «Plugin › Ricerca Web › Web Search» apre il dock «Ricerca Web» con la
//! voce di Wikipedia; «Impostazioni Ricerca Web…» sceglie i motori
//! integrati e quelli personalizzati (`{query}` nell'URL); il menu
//! contestuale «Cerca su… "parola"» elenca i motori abilitati.
//!
//! Upstream mostrava la versione mobile di Wikipedia in un QWebEngineView
//! (Chromium, centinaia di MB). Qui la voce arriva dall'API MediaWiki come
//! testo, con titolo, sezioni e gli altri risultati cliccabili: niente
//! motore web, richieste in un thread, «Apri nel browser» per la pagina
//! completa. I motori esterni hanno un pulsante anche nel dock.

use iced::widget::{column, row};
use serde_json::Value;

use super::*;

/// `(id, nome, url)`: url vuoto = Wikipedia nel dock.
pub const BUILTIN: [(&str, &str, &str); 6] = [
    ("wiki", "Wikipedia", ""),
    (
        "google",
        "Google",
        "https://www.google.com/search?q={query}",
    ),
    (
        "so",
        "StackOverflow",
        "https://stackoverflow.com/search?q={query}",
    ),
    (
        "reddit",
        "Reddit",
        "https://www.reddit.com/search/?q={query}",
    ),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q={query}"),
    ("github", "GitHub", "https://github.com/search?q={query}"),
];
pub const DOCK: usize = 9;
pub const DOCK_WIDTH: u16 = 420;
pub const INPUT_ID: &str = "oxipad-websearch-input";
const MAX_TEXT: usize = 60_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    pub title: String,
    pub url: String,
    /// `(titolo della sezione, livello, testo)`; la prima senza titolo.
    pub sections: Vec<(Option<String>, usize, String)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub results: Vec<(String, String)>,
    pub article: Option<Article>,
}

#[derive(Debug, Default)]
pub struct WebSearch {
    pub query: String,
    pub loading: bool,
    pub found: Found,
    pub message: String,
    generation: u64,
}

#[derive(Debug, Clone)]
pub struct SettingsUi {
    pub enabled: Vec<bool>,
    pub custom: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Query(String),
    Search,
    Open(String),
    Done(u64, Result<Found, String>),
    OpenBrowser,
    Engine(String),
    SettingsOpen,
    Toggle(usize),
    CustomName(usize, String),
    CustomUrl(usize, String),
    CustomAdd,
    CustomRemove(usize),
    SettingsOk,
    SettingsCancel,
}

/// Motori abilitati (integrati e personalizzati), nell'ordine del menu.
pub fn engines(settings: &AppSettings) -> Vec<(String, String)> {
    let enabled = settings.websearch_enabled();
    let mut out: Vec<(String, String)> = BUILTIN
        .iter()
        .filter(|(id, _, _)| enabled.iter().any(|entry| entry == id))
        .map(|(_, name, url)| (name.to_string(), url.to_string()))
        .collect();
    out.extend(
        settings
            .websearch_custom()
            .into_iter()
            .filter(|(name, url)| !name.trim().is_empty() && url.contains("://")),
    );
    out
}

/// Indirizzo del motore per la query, come `quote_plus` di upstream.
pub fn engine_url(template: &str, query: &str) -> String {
    let encoded: String = oxi_http::encode_query(query).replace("%20", "+");
    if template.contains("{query}") {
        template.replace("{query}", &encoded)
    } else {
        format!("{template}{encoded}")
    }
}

fn endpoint(settings: &AppSettings) -> String {
    let lang = settings
        .language()
        .filter(|code| code.len() <= 3 && code.chars().all(|c| c.is_ascii_alphabetic()))
        .unwrap_or_else(|| "it".to_string());
    std::env::var("OXIPAD_WIKIPEDIA_API")
        .unwrap_or_else(|_| format!("https://{lang}.wikipedia.org/w/api.php"))
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Risultati di `list=search`: `(titolo, estratto)`.
pub fn parse_search(body: &str) -> Result<Vec<(String, String)>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| format!("risposta non valida: {error}"))?;
    Ok(value
        .pointer("/query/search")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let title = item.get("title")?.as_str()?.to_string();
                    let snippet = item
                        .get("snippet")
                        .and_then(Value::as_str)
                        .map(strip_html)
                        .unwrap_or_default();
                    Some((title, snippet))
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Voce da `prop=extracts` in testo semplice, divisa nelle sue sezioni
/// (`== Titolo ==`).
pub fn parse_article(body: &str) -> Result<Option<Article>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| format!("risposta non valida: {error}"))?;
    let Some(page) = value
        .pointer("/query/pages")
        .and_then(Value::as_object)
        .and_then(|pages| pages.values().next())
    else {
        return Ok(None);
    };
    if page.get("missing").is_some() {
        return Ok(None);
    }
    let title = page
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let url = page
        .get("fullurl")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut extract = page
        .get("extract")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if extract.len() > MAX_TEXT {
        let mut cut = MAX_TEXT;
        while !extract.is_char_boundary(cut) {
            cut -= 1;
        }
        extract.truncate(cut);
        extract.push_str("\n…");
    }
    let mut sections: Vec<(Option<String>, usize, String)> = vec![(None, 0, String::new())];
    for line in extract.lines() {
        let trimmed = line.trim();
        let level = trimmed.chars().take_while(|c| *c == '=').count();
        if level >= 2 && trimmed.ends_with(&"=".repeat(level)) && trimmed.len() > level * 2 {
            let heading = trimmed[level..trimmed.len() - level].trim().to_string();
            sections.push((Some(heading), level, String::new()));
        } else if let Some((_, _, text)) = sections.last_mut()
            && (!text.is_empty() || !trimmed.is_empty())
        {
            text.push_str(trimmed);
            text.push('\n');
        }
    }
    // Le sezioni vuote (spesso «Note», «Collegamenti esterni») non servono.
    sections.retain(|(heading, _, text)| heading.is_none() || !text.trim().is_empty());
    for (_, _, text) in &mut sections {
        *text = text.trim_end().to_string();
    }
    Ok(Some(Article {
        title,
        url,
        sections,
    }))
}

fn fetch_article(api: &str, title: &str) -> Result<Option<Article>, String> {
    let url = format!(
        "{api}?action=query&prop=extracts|info&inprop=url&explaintext=1&exsectionformat=wiki&redirects=1&format=json&utf8=1&titles={}",
        oxi_http::encode_query(title)
    );
    let response =
        oxi_http::get(&url, Duration::from_secs(20)).map_err(|error| error.to_string())?;
    parse_article(&response.body)
}

/// Cerca e carica la prima voce (thread di lavoro).
fn fetch(api: &str, query: &str, exact: bool) -> Result<Found, String> {
    if exact {
        return Ok(Found {
            results: Vec::new(),
            article: fetch_article(api, query)?,
        });
    }
    let url = format!(
        "{api}?action=query&list=search&srlimit=8&format=json&utf8=1&srsearch={}",
        oxi_http::encode_query(query)
    );
    let response =
        oxi_http::get(&url, Duration::from_secs(20)).map_err(|error| error.to_string())?;
    let results = parse_search(&response.body)?;
    let article = match results.first() {
        Some((title, _)) => fetch_article(api, title)?,
        None => None,
    };
    Ok(Found { results, article })
}

fn start(state: &mut State, query: String, exact: bool) -> Task<Msg> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Task::none();
    }
    let search = &mut state.web_search;
    search.query.clone_from(&query);
    search.loading = true;
    search.message = "Caricamento…".to_string();
    search.generation = search.generation.wrapping_add(1);
    let generation = search.generation;
    let api = endpoint(&state.settings);
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(fetch(&api, &query, exact));
    });
    Task::perform(receiver, move |result| {
        Msg::WebSearch(Edit::Done(
            generation,
            result.unwrap_or_else(|_| Err("ricerca interrotta".to_string())),
        ))
    })
}

/// Apre il dock (se chiuso) e cerca `query` su Wikipedia.
pub fn search_wikipedia(state: &mut State, query: &str) -> Task<Msg> {
    let open = if state.panels.dock_open(DOCK) {
        Task::none()
    } else {
        open_dock(state, DOCK)
    };
    Task::batch([open, start(state, query.to_string(), false)])
}

/// Testo da cercare: selezione, altrimenti la parola al cursore.
pub fn query_at_cursor(state: &State) -> String {
    let Some(editor) = state.active_editor() else {
        return String::new();
    };
    let selected = editor.selected_text().trim().to_string();
    if !selected.is_empty() {
        return selected.chars().take(200).collect();
    }
    word_at(editor.text(), editor.cursor().0 as usize)
        .map(|(_, _, word)| word)
        .unwrap_or_default()
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Query(query) => state.web_search.query = query,
        Edit::Search => {
            let query = state.web_search.query.clone();
            return start(state, query, false);
        }
        Edit::Open(title) => return start(state, title, true),
        Edit::Done(generation, result) => {
            let search = &mut state.web_search;
            if generation != search.generation {
                return Task::none();
            }
            search.loading = false;
            match result {
                Ok(found) => {
                    search.message = if found.article.is_none() {
                        "Pagina non trovata su Wikipedia".to_string()
                    } else {
                        String::new()
                    };
                    // Aprendo un altro risultato restano quelli della ricerca.
                    if found.results.is_empty() {
                        search.found.article = found.article;
                    } else {
                        search.found = found;
                    }
                }
                Err(error) => search.message = format!("Errore: {error}"),
            }
        }
        Edit::OpenBrowser => {
            if let Some(article) = &state.web_search.found.article {
                let url = if article.url.is_empty() {
                    endpoint(&state.settings).replace(
                        "/w/api.php",
                        &format!("/wiki/{}", article.title.replace(' ', "_")),
                    )
                } else {
                    article.url.clone()
                };
                state.status = open_url(&url);
            }
        }
        Edit::Engine(template) => {
            let query = state.web_search.query.trim().to_string();
            if !query.is_empty() {
                state.status = open_url(&engine_url(&template, &query));
            }
        }
        Edit::SettingsOpen => {
            let enabled = state.settings.websearch_enabled();
            state.web_search_settings = Some(SettingsUi {
                enabled: BUILTIN
                    .iter()
                    .map(|(id, _, _)| enabled.iter().any(|entry| entry == id))
                    .collect(),
                custom: state.settings.websearch_custom(),
            });
            state.set_editor_keyboard(false);
        }
        Edit::Toggle(index) => {
            if let Some(ui) = &mut state.web_search_settings
                && let Some(flag) = ui.enabled.get_mut(index)
            {
                *flag = !*flag;
            }
        }
        Edit::CustomName(index, value) => {
            if let Some(ui) = &mut state.web_search_settings
                && let Some(row) = ui.custom.get_mut(index)
            {
                row.0 = value;
            }
        }
        Edit::CustomUrl(index, value) => {
            if let Some(ui) = &mut state.web_search_settings
                && let Some(row) = ui.custom.get_mut(index)
            {
                row.1 = value;
            }
        }
        Edit::CustomAdd => {
            if let Some(ui) = &mut state.web_search_settings {
                ui.custom.push((String::new(), String::new()));
            }
        }
        Edit::CustomRemove(index) => {
            if let Some(ui) = &mut state.web_search_settings
                && index < ui.custom.len()
            {
                ui.custom.remove(index);
            }
        }
        Edit::SettingsOk => {
            if let Some(ui) = state.web_search_settings.take() {
                let enabled: Vec<String> = BUILTIN
                    .iter()
                    .zip(&ui.enabled)
                    .filter(|(_, on)| **on)
                    .map(|((id, _, _), _)| id.to_string())
                    .collect();
                let custom: Vec<(String, String)> = ui
                    .custom
                    .into_iter()
                    .map(|(name, url)| (name.trim().to_string(), url.trim().to_string()))
                    .filter(|(name, url)| !name.is_empty() && !url.is_empty())
                    .collect();
                state.settings.set_websearch(&enabled, &custom);
                state.status = format!("Ricerca Web: {} motori", engines(&state.settings).len());
            }
            state.set_editor_keyboard(true);
        }
        Edit::SettingsCancel => {
            state.web_search_settings = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let search = &state.web_search;
    let small = |label: String, message: Option<Msg>| -> Element<'_, Msg> {
        let mut button = iced::widget::button(text(label).size(11).color(c.text))
            .padding(Padding::from([3.0, 7.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            button = button.on_press(message);
        }
        button.into()
    };
    let bar = row![
        text_input("Cerca su Wikipedia…", &search.query)
            .id(INPUT_ID)
            .style(qt_line_edit_style(c))
            .on_input(|value| Msg::WebSearch(Edit::Query(value)))
            .on_submit(Msg::WebSearch(Edit::Search))
            .size(12)
            .padding(Padding::from([4.0, 6.0]))
            .width(Length::Fill),
        small("Cerca".into(), Some(Msg::WebSearch(Edit::Search))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let has_query = !search.query.trim().is_empty();
    let mut external = row![].spacing(3);
    for (name, url) in engines(&state.settings) {
        if !url.is_empty() {
            external = external.push(small(
                name,
                has_query.then(|| Msg::WebSearch(Edit::Engine(url.clone()))),
            ));
        }
    }
    let actions = row![
        scrollable(external)
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new()
                    .width(3.0)
                    .scroller_width(3.0),
            ))
            .width(Length::Fill),
        small(
            "Apri nel browser".into(),
            search
                .found
                .article
                .is_some()
                .then_some(Msg::WebSearch(Edit::OpenBrowser)),
        ),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let mut body = column![].spacing(6).padding(Padding {
        top: 4.0,
        right: 16.0,
        bottom: 4.0,
        left: 8.0,
    });
    if !search.message.is_empty() {
        body = body.push(text(search.message.clone()).size(12).color(c.text_dim));
    }
    if let Some(article) = &search.found.article {
        body = body.push(text(article.title.clone()).size(18).color(c.text));
        for (heading, level, content) in &article.sections {
            if let Some(heading) = heading {
                body = body.push(
                    text(heading.clone())
                        .size(if *level <= 2 { 15.0 } else { 13.0 })
                        .font(Font {
                            weight: iced::font::Weight::Bold,
                            ..Font::DEFAULT
                        })
                        .color(c.text),
                );
            }
            if !content.is_empty() {
                body = body.push(text(content.clone()).size(12).color(c.text));
            }
        }
    }
    let others: Vec<&(String, String)> = search
        .found
        .results
        .iter()
        .filter(|(title, _)| {
            search
                .found
                .article
                .as_ref()
                .is_none_or(|article| &article.title != title)
        })
        .collect();
    if !others.is_empty() {
        body = body.push(text("Altri risultati:").size(12).color(c.text_dim));
        for (title, snippet) in others {
            body = body.push(
                mouse_area(column![
                    text(title.clone())
                        .size(12)
                        .color(Color::from_rgb8(0x4a, 0x9e, 0xe0)),
                    text(snippet.clone()).size(11).color(c.text_dim),
                ])
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(Msg::WebSearch(Edit::Open(title.clone()))),
            );
        }
    }
    if search.found.article.is_none() && search.found.results.is_empty() && !search.loading {
        body = body.push(
            text("Cerca una voce, oppure tasto destro su una parola › Cerca su… › Wikipedia")
                .size(11)
                .color(c.text_dim),
        );
    }
    column![bar, actions, scrollable(body).height(Length::Fill)]
        .spacing(4)
        .padding(4)
        .height(Length::Fill)
        .into()
}

pub fn settings_overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.web_search_settings else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut builtin = column![text("Motori integrati").size(13).color(c.text)].spacing(4);
    for (index, (_, name, _)) in BUILTIN.iter().enumerate() {
        builtin = builtin.push(
            iced::widget::checkbox(ui.enabled[index])
                .label(crate::i18n::tr(*name))
                .on_toggle(move |_| Msg::WebSearch(Edit::Toggle(index)))
                .size(14)
                .text_size(12),
        );
    }
    let mut custom = column![
        text("Motori personalizzati").size(13).color(c.text),
        text("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.\nEsempio: https://example.com/search?q={query}")
            .size(11)
            .color(c.text_dim),
        row![
            text("Nome").size(11).color(c.text_dim).width(Length::Fixed(150.0)),
            text("URL ({query})").size(11).color(c.text_dim),
        ]
        .spacing(6),
    ]
    .spacing(4);
    for (index, (name, url)) in ui.custom.iter().enumerate() {
        custom = custom.push(
            row![
                text_input("Nome", name)
                    .style(qt_line_edit_style(c))
                    .on_input(move |value| Msg::WebSearch(Edit::CustomName(index, value)))
                    .size(12)
                    .padding(Padding::from([3.0, 5.0]))
                    .width(Length::Fixed(150.0)),
                text_input("https://…{query}", url)
                    .style(qt_line_edit_style(c))
                    .on_input(move |value| Msg::WebSearch(Edit::CustomUrl(index, value)))
                    .size(12)
                    .padding(Padding::from([3.0, 5.0]))
                    .width(Length::Fill),
                settings_button(c, "Rimuovi", Msg::WebSearch(Edit::CustomRemove(index))),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }
    custom = custom.push(settings_button(
        c,
        "Aggiungi",
        Msg::WebSearch(Edit::CustomAdd),
    ));
    let panel = container(
        column![
            text("Impostazioni Ricerca Web").size(20).color(c.text),
            settings_divider(c),
            builtin,
            settings_divider(c),
            scrollable(custom).height(Length::Shrink),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "OK", Msg::WebSearch(Edit::SettingsOk)),
                settings_button(c, "Annulla", Msg::WebSearch(Edit::SettingsCancel)),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(560.0))
    .max_height(620.0)
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::WebSearch(Edit::SettingsCancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    #[test]
    fn parses_search_results_and_splits_the_article_into_sections() {
        let search = r#"{"query":{"search":[
            {"title":"Rust (linguaggio)","snippet":"<span class=\"searchmatch\">Rust</span> è un linguaggio &quot;sicuro&quot;"},
            {"title":"Ruggine","snippet":"ossido"}]}}"#;
        let results = parse_search(search).unwrap();
        assert_eq!(results[0].0, "Rust (linguaggio)");
        assert_eq!(results[0].1, "Rust è un linguaggio \"sicuro\"");
        let article = r#"{"query":{"pages":{"1":{"title":"Rust (linguaggio)","fullurl":"https://it.wikipedia.org/wiki/Rust_(linguaggio)",
            "extract":"Rust è un linguaggio.\n\n== Storia ==\nNato nel 2006.\n\n=== Versioni ===\n1.0 nel 2015.\n\n== Note ==\n\n"}}}}"#;
        let article = parse_article(article).unwrap().unwrap();
        assert_eq!(
            article.url,
            "https://it.wikipedia.org/wiki/Rust_(linguaggio)"
        );
        assert_eq!(
            article.sections,
            vec![
                (None, 0, "Rust è un linguaggio.".to_string()),
                (Some("Storia".into()), 2, "Nato nel 2006.".to_string()),
                (Some("Versioni".into()), 3, "1.0 nel 2015.".to_string()),
            ]
        );
        let missing = r#"{"query":{"pages":{"-1":{"title":"Xyz","missing":""}}}}"#;
        assert_eq!(parse_article(missing).unwrap(), None);
    }

    #[test]
    fn engines_follow_the_settings_and_custom_urls_get_the_query() {
        assert_eq!(
            engine_url("https://duckduckgo.com/?q={query}", "c++ & rust"),
            "https://duckduckgo.com/?q=c%2B%2B+%26+rust"
        );
        let env = Env::new("websearch");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        assert_eq!(engines(&state.settings).len(), 6);
        let _ = update(&mut state, Edit::SettingsOpen);
        let _ = update(&mut state, Edit::Toggle(1)); // Google
        let _ = update(&mut state, Edit::CustomAdd);
        let _ = update(&mut state, Edit::CustomName(0, "CTAN".into()));
        let _ = update(
            &mut state,
            Edit::CustomUrl(0, "https://ctan.org/search?phrase={query}".into()),
        );
        let _ = update(&mut state, Edit::CustomAdd); // vuoto: scartato
        let _ = update(&mut state, Edit::SettingsOk);
        let names: Vec<String> = engines(&state.settings)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(
            names,
            [
                "Wikipedia",
                "StackOverflow",
                "Reddit",
                "DuckDuckGo",
                "GitHub",
                "CTAN"
            ]
        );
        // Il menu contestuale segue le impostazioni.
        let info = context_menu::Info {
            word: "tikz".into(),
            line: "tikz".into(),
            engines: Some(engines(&state.settings)),
            ..Default::default()
        };
        let items = context_menu::items(&info);
        let search = items
            .iter()
            .find_map(|entry| match entry {
                menu::Entry::Sub { label, items } if label.starts_with("Cerca su") => Some(items),
                _ => None,
            })
            .expect("Cerca su…");
        let labels: Vec<String> = search
            .iter()
            .filter_map(|entry| match entry {
                menu::Entry::Item { label, .. } => Some(label.clone()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"CTAN".to_string()) && !labels.contains(&"Google".to_string()));
    }

    #[test]
    fn a_result_arriving_late_is_ignored_and_errors_are_shown() {
        let env = Env::new("websearch-done");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = update(&mut state, Edit::Query("Rust".into()));
        let _ = update(&mut state, Edit::Search);
        assert!(state.web_search.loading);
        let current = state.web_search.generation;
        let _ = update(
            &mut state,
            Edit::Done(current.wrapping_sub(1), Ok(Found::default())),
        );
        assert!(state.web_search.loading, "risposta vecchia ignorata");
        let _ = update(&mut state, Edit::Done(current, Err("rete assente".into())));
        assert!(!state.web_search.loading);
        assert_eq!(state.web_search.message, "Errore: rete assente");
    }
}
