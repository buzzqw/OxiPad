//! Pannello «Struttura JSON/XML» come `ui/json_xml_panel.py` dell'upstream:
//! albero chiave/valore con filtro, formattazione, modifica dei valori e
//! sincronia con il cursore.

use std::ops::Range;

use iced::widget::{column, row};

use super::*;
use ordered_json::Json;

/// Oltre, l'albero si aggiorna solo a richiesta.
const AUTO_MAX_BYTES: usize = 1_000_000;
const MAX_NODES: usize = 20_000;
/// Profondità massima dell'albero XML reso (evita stack overflow su input annidati).
const MAX_XML_DEPTH: usize = 256;
const ROW: f32 = 20.0;
const SCROLL_ID: &str = "json-xml-tree";
const FIELD: &str = "json-xml-value";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Json,
    Xml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    Kind,
    Str,
    Num,
    Bool,
    Null,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Percorso di uno scalare JSON.
    Path(Vec<Step>),
    /// Byte da sostituire nel testo XML.
    Bytes(Range<usize>),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub depth: usize,
    pub key: String,
    pub value: String,
    pub colour: Colour,
    pub attribute: bool,
    pub target: Option<Target>,
    /// XML: tutto il nodo, per il salto e per seguire il cursore.
    pub range: Option<Range<usize>>,
    /// Nome con cui cercare la riga nel testo.
    name: String,
}

#[derive(Debug)]
pub struct Panel {
    key: (TabId, u64),
    pub lang: Option<Lang>,
    pub items: Vec<Item>,
    pub expanded: Vec<bool>,
    pub status: String,
    pub selected: Option<usize>,
}

#[derive(Debug, Default)]
pub struct View {
    pub filter: String,
    pub editing: Option<(usize, String)>,
    scroll: f32,
    height: f32,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Refresh,
    Expand,
    Collapse,
    Format,
    Filter(String),
    Toggle(usize),
    Click(usize),
    Modify(usize),
    Input(String),
    Submit,
    Scrolled(f32, f32),
}

pub fn lang_of(extension: &str, text: &str) -> Option<Lang> {
    let extension = extension.to_lowercase();
    if extension.contains("json") {
        return Some(Lang::Json);
    }
    if ["xml", "svg", "xsl", "xslt", "xsd"].contains(&extension.as_str()) {
        return Some(Lang::Xml);
    }
    match text.trim_start().chars().next() {
        Some('{' | '[') => Some(Lang::Json),
        Some('<') => Some(Lang::Xml),
        _ => None,
    }
}

fn scalar(value: &Json) -> (String, Colour) {
    match value {
        Json::Null => ("null".into(), Colour::Null),
        Json::Bool(value) => (value.to_string(), Colour::Bool),
        Json::Number(value) => (value.to_string(), Colour::Num),
        Json::String(text) => {
            let shown = if text.chars().count() <= 120 {
                format!("\"{text}\"")
            } else {
                format!("\"{}…\"", text.chars().take(117).collect::<String>())
            };
            (shown, Colour::Str)
        }
        _ => (String::new(), Colour::Kind),
    }
}

/// Testo digitato → tipo JSON più adatto.
fn coerce(text: &str) -> Json {
    let trimmed = text.trim();
    match trimmed {
        "null" => return Json::Null,
        "true" => return Json::Bool(true),
        "false" => return Json::Bool(false),
        _ => {}
    }
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return Json::String(inner.to_string());
    }
    if let Ok(number) = trimmed.parse::<i64>() {
        return Json::Number(number.into());
    }
    if trimmed.contains(['.', 'e', 'E'])
        && let Ok(number) = trimmed.parse::<f64>()
        && let Some(number) = serde_json::Number::from_f64(number)
    {
        return Json::Number(number);
    }
    Json::String(text.to_string())
}

fn json_items(value: &Json, key: Option<&Step>, path: &mut Vec<Step>, out: &mut Vec<Item>) {
    if out.len() >= MAX_NODES {
        return;
    }
    let depth = path.len();
    let (label, name) = match key {
        None => match value {
            Json::Object(_) => ("{  }".to_string(), String::new()),
            Json::Array(_) => ("[  ]".to_string(), String::new()),
            _ => ("Valore".to_string(), String::new()),
        },
        Some(Step::Key(key)) => (key.clone(), key.clone()),
        Some(Step::Index(index)) => (format!("[{index}]"), String::new()),
    };
    let (shown, colour, target) = match value {
        Json::Object(entries) => (
            format!("Oggetto ({} chiavi)", entries.len()),
            Colour::Kind,
            None,
        ),
        Json::Array(values) => (
            format!("Array ({} elementi)", values.len()),
            Colour::Kind,
            None,
        ),
        _ => {
            let (shown, colour) = scalar(value);
            (shown, colour, Some(Target::Path(path.clone())))
        }
    };
    out.push(Item {
        depth,
        key: label,
        value: shown,
        colour,
        attribute: false,
        target,
        range: None,
        name,
    });
    let mut child = |step: Step, value: &Json, out: &mut Vec<Item>| {
        path.push(step.clone());
        json_items(value, Some(&step), path, out);
        path.pop();
    };
    match value {
        Json::Object(entries) => {
            for (key, value) in entries {
                child(Step::Key(key.clone()), value, out);
            }
        }
        Json::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                child(Step::Index(index), value, out);
            }
        }
        _ => {}
    }
}

/// Il nome qualificato come è scritto, subito dopo `<`.
fn tag_name(source: &str, start: usize) -> &str {
    let rest = &source[start + 1..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(rest.len());
    &rest[..end]
}

fn xml_items(source: &str, node: roxmltree::Node, depth: usize, out: &mut Vec<Item>) {
    if out.len() >= MAX_NODES || depth > MAX_XML_DEPTH {
        return;
    }
    let range = node.range();
    let tag = tag_name(source, range.start).to_string();
    let leaf = !node.children().any(|child| child.is_element());
    let text = node
        .first_child()
        .filter(|child| child.is_text())
        .and_then(|child| {
            let raw = &source[child.range()];
            let trimmed = raw.trim();
            let shown = child.text()?.trim().to_string();
            let start = child.range().start + (raw.len() - raw.trim_start().len());
            (!shown.is_empty()).then_some((shown, start..start + trimmed.len()))
        });
    out.push(Item {
        depth,
        key: format!("<{tag}>"),
        value: text
            .as_ref()
            .map(|(shown, _)| shown.chars().take(100).collect())
            .unwrap_or_default(),
        colour: Colour::Str,
        attribute: false,
        target: text.filter(|_| leaf).map(|(_, range)| Target::Bytes(range)),
        range: Some(range),
        name: tag,
    });
    for attribute in node.attributes() {
        let name = source[attribute.range_qname()].to_string();
        out.push(Item {
            depth: depth + 1,
            key: format!("@{name}"),
            value: attribute.value().to_string(),
            colour: Colour::Str,
            attribute: true,
            target: Some(Target::Bytes(attribute.range_value())),
            range: Some(attribute.range()),
            name,
        });
    }
    for child in node.children().filter(roxmltree::Node::is_element) {
        xml_items(source, child, depth + 1, out);
    }
}

/// Voci dell'albero, o il messaggio di errore.
pub fn parse(lang: Lang, source: &str) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    match lang {
        Lang::Json => {
            let value: Json = serde_json::from_str(source)
                .map_err(|error| format!("JSON non valido (riga {}): {error}", error.line()))?;
            json_items(&value, None, &mut Vec::new(), &mut items);
        }
        Lang::Xml => {
            let options = roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            };
            let document = roxmltree::Document::parse_with_options(source, options)
                .map_err(|error| format!("XML non valido: {error}"))?;
            xml_items(source, document.root_element(), 0, &mut items);
        }
    }
    Ok(items)
}

/// Il testo con il valore sostituito.
pub fn apply(source: &str, target: &Target, typed: &str) -> Result<String, String> {
    match target {
        Target::Path(path) => {
            let mut root: Json = serde_json::from_str(source).map_err(|error| error.to_string())?;
            let mut node = &mut root;
            for step in path {
                node = match (node, step) {
                    (Json::Object(entries), Step::Key(key)) => entries
                        .iter_mut()
                        .find(|(name, _)| name == key)
                        .map(|(_, value)| value),
                    (Json::Array(values), Step::Index(index)) => values.get_mut(*index),
                    _ => None,
                }
                .ok_or("nodo non più presente")?;
            }
            *node = coerce(typed);
            let mut text = root.pretty().map_err(|error| error.to_string())?;
            text.push('\n');
            Ok(text)
        }
        Target::Bytes(range) => {
            // Solo il valore toccato: commenti e impaginazione restano.
            if source.get(range.clone()).is_none() {
                return Err("nodo non più presente".to_string());
            }
            let escaped = typed
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;");
            let mut text = source.to_string();
            text.replace_range(range.clone(), &escaped);
            Ok(text)
        }
    }
}

/// Indici visibili: rami aperti, oppure ciò che il filtro trova con i padri.
pub fn visible_rows(items: &[Item], expanded: &[bool], filter: &str) -> Vec<usize> {
    if !filter.is_empty() {
        let needle = filter.to_lowercase();
        let mut keep = vec![false; items.len()];
        let mut parents: Vec<usize> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            parents.truncate(item.depth);
            if item.key.to_lowercase().contains(&needle) {
                keep[index] = true;
                for &parent in &parents {
                    keep[parent] = true;
                }
            }
            parents.push(index);
        }
        return (0..items.len()).filter(|&index| keep[index]).collect();
    }
    let mut rows = Vec::new();
    let mut hidden_below: Option<usize> = None;
    for (index, item) in items.iter().enumerate() {
        if hidden_below.is_some_and(|depth| item.depth > depth) {
            continue;
        }
        hidden_below = (!expanded[index]).then_some(item.depth);
        rows.push(index);
    }
    rows
}

fn open_to_depth(items: &[Item], depth: usize) -> Vec<bool> {
    items.iter().map(|item| item.depth <= depth).collect()
}

fn open_ancestors(panel: &mut Panel, index: usize) {
    let mut depth = panel.items[index].depth;
    for above in (0..index).rev() {
        if panel.items[above].depth < depth {
            depth = panel.items[above].depth;
            panel.expanded[above] = true;
        }
    }
}

/// Rianalizza il documento attivo se è cambiato (o `force`).
pub fn refresh(state: &mut State, force: bool) {
    let Some(tab) = state.active() else {
        state.json_xml = None;
        return;
    };
    let Some(editor) = state.documents.get(&tab) else {
        return;
    };
    let key = (tab, editor.revision());
    if !force
        && state
            .json_xml
            .as_ref()
            .is_some_and(|panel| panel.key == key)
    {
        return;
    }
    let source = editor.text();
    let extension = active_path(state)
        .and_then(|path| path.extension().map(|e| e.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let lang = lang_of(&extension, source);
    let mut items = Vec::new();
    let status = match lang {
        _ if !force && source.len() > AUTO_MAX_BYTES => {
            "Documento grande: aggiornamento automatico sospeso. Usa Aggiorna per analizzarlo."
                .to_string()
        }
        None => "Non è un documento JSON o XML".to_string(),
        _ if source.trim().is_empty() => "Documento vuoto".to_string(),
        Some(lang) => match parse(lang, source) {
            Ok(found) => {
                items = found;
                match lang {
                    Lang::Json => format!(
                        "JSON valido — {} elementi",
                        items.iter().filter(|item| item.depth == 1).count()
                    ),
                    Lang::Xml => "XML valido".to_string(),
                }
            }
            Err(error) => error,
        },
    };
    let same_tab = state.json_xml.as_ref().is_some_and(|p| p.key.0 == tab);
    // Dopo una modifica i rami restano come li ha lasciati l'utente.
    let expanded = match &state.json_xml {
        Some(panel) if same_tab && panel.expanded.len() == items.len() => panel.expanded.clone(),
        _ => open_to_depth(&items, 1),
    };
    state.json_view.editing = None;
    state.json_xml = Some(Panel {
        key,
        lang,
        items,
        expanded,
        status,
        selected: None,
    });
}

/// Seleziona la voce che corrisponde al cursore e la porta in vista.
pub fn follow_cursor(state: &mut State) -> Option<Task<Msg>> {
    static KEY: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#""([^"\\]+)"\s*:"#).expect("pattern fisso")
    });
    let editor = state.active_editor()?;
    let cursor = editor.cursor().0 as usize;
    let line = editor.line_text(editor.cursor_position().0).to_string();
    let panel = state.json_xml.as_mut()?;
    let found = match panel.lang? {
        // Il nodo più interno che contiene il cursore.
        Lang::Xml => panel
            .items
            .iter()
            .rposition(|item| item.range.as_ref().is_some_and(|r| r.contains(&cursor))),
        Lang::Json => {
            let name = KEY.captures(&line)?[1].to_string();
            panel.items.iter().position(|item| item.name == name)
        }
    }?;
    if panel.selected == Some(found) {
        return None;
    }
    panel.selected = Some(found);
    open_ancestors(panel, found);
    let rows = visible_rows(&panel.items, &panel.expanded, &state.json_view.filter);
    let row = rows.iter().position(|&index| index == found)?;
    let y = (row as f32 * ROW - state.json_view.height / 2.0).max(0.0);
    state.json_view.scroll = y;
    Some(operation::scroll_to(
        iced::widget::Id::new(SCROLL_ID),
        operation::AbsoluteOffset { x: 0.0, y },
    ))
}

fn jump(state: &mut State, index: usize) {
    let Some(panel) = state.json_xml.as_mut() else {
        return;
    };
    panel.selected = Some(index);
    let item = panel.items[index].clone();
    let Some(editor) = state.active_editor_mut() else {
        return;
    };
    let found = match &item.range {
        Some(range) if item.attribute => Some(range.clone()),
        Some(range) => Some(range.start..range.start + item.name.len() + 1),
        None => {
            // La chiave più vicina salendo, se la voce è un elemento di lista.
            let term = format!("\"{}\"", item.name);
            (!item.name.is_empty())
                .then(|| editor.text().find(&term).map(|at| at..at + term.len()))
                .flatten()
        }
    };
    if let Some(found) = found {
        editor.set_selection(Selection {
            anchor: ByteOffset(found.start as u64),
            head: ByteOffset(found.end as u64),
        });
        editor.ensure_cursor_visible();
    }
}

fn replace_all(state: &mut State, text: String) {
    state.edit_with(|source, sel| {
        let mut caret = sel.1.min(text.len());
        while !text.is_char_boundary(caret) {
            caret -= 1;
        }
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text,
            selection: (caret, caret),
        })
    });
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Refresh => refresh(state, true),
        Edit::Expand => {
            if let Some(panel) = &mut state.json_xml {
                panel.expanded.fill(true);
            }
        }
        Edit::Collapse => {
            if let Some(panel) = &mut state.json_xml {
                panel.expanded = open_to_depth(&panel.items, 0);
            }
        }
        Edit::Format => {
            let Some(source) = state.active_editor().map(|e| e.text().to_string()) else {
                return Task::none();
            };
            refresh(state, true);
            let formatted = match state.json_xml.as_ref().and_then(|panel| panel.lang) {
                Some(Lang::Json) => textops::format_json(&source),
                Some(Lang::Xml) => textops::format_xml(&source),
                None => Err("Tipo di documento non riconosciuto".to_string()),
            };
            match formatted {
                Ok(text) if text == source => set_status(state, "Già formattato"),
                Ok(text) => {
                    replace_all(state, text);
                    refresh(state, true);
                }
                Err(error) => set_status(state, &error),
            }
        }
        Edit::Filter(filter) => {
            state.json_view.filter = filter;
            state.set_editor_keyboard(false);
            return Task::none();
        }
        Edit::Toggle(index) => {
            if let Some(panel) = &mut state.json_xml
                && let Some(open) = panel.expanded.get_mut(index)
            {
                *open = !*open;
            }
        }
        Edit::Click(index) => jump(state, index),
        Edit::Modify(index) => {
            let typed = state.json_xml.as_ref().and_then(|panel| {
                let item = panel.items.get(index)?;
                item.target.as_ref()?;
                Some(item.value.clone())
            });
            if let Some(typed) = typed {
                state.json_view.editing = Some((index, typed));
                state.set_editor_keyboard(false);
                return operation::focus(iced::widget::Id::new(FIELD));
            }
        }
        Edit::Input(typed) => {
            if let Some((_, value)) = &mut state.json_view.editing {
                *value = typed;
            }
            return Task::none();
        }
        Edit::Submit => {
            let Some((index, typed)) = state.json_view.editing.take() else {
                return Task::none();
            };
            let target = state
                .json_xml
                .as_ref()
                .and_then(|panel| panel.items.get(index)?.target.clone());
            let source = state.active_editor().map(|e| e.text().to_string());
            if let (Some(target), Some(source)) = (target, source) {
                match apply(&source, &target, &typed) {
                    Ok(text) => {
                        replace_all(state, text);
                        refresh(state, true);
                        set_status(state, "Documento aggiornato");
                    }
                    Err(error) => set_status(state, &format!("Errore di aggiornamento: {error}")),
                }
            }
        }
        Edit::Scrolled(y, height) => {
            state.json_view.scroll = y;
            state.json_view.height = height;
            return Task::none();
        }
    }
    state.set_editor_keyboard(true);
    Task::none()
}

fn set_status(state: &mut State, status: &str) {
    if let Some(panel) = &mut state.json_xml {
        panel.status = status.to_string();
    }
}

fn tint(c: Chrome, colour: Colour) -> Color {
    match colour {
        Colour::Kind => c.text_dim,
        Colour::Str => Color::from_rgb8(0x6a, 0xab, 0x73),
        Colour::Num => Color::from_rgb8(0xb5, 0xce, 0xa8),
        Colour::Bool => Color::from_rgb8(0xcc, 0x88, 0x00),
        Colour::Null => Color::from_rgb8(0x88, 0x88, 0x88),
    }
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let send = Msg::JsonXml;
    let toolbar = column![
        row![
            dynamic_button(c, "↻", send(Edit::Refresh)),
            dynamic_button(c, "⊞", send(Edit::Expand)),
            dynamic_button(c, "⊟", send(Edit::Collapse)),
            dynamic_button(c, "⎁  Formatta", send(Edit::Format)),
        ]
        .spacing(2),
        text_input("Filtra chiavi…", &state.json_view.filter)
            .on_input(|filter| Msg::JsonXml(Edit::Filter(filter)))
            .style(qt_line_edit_style(c))
            .size(12)
            .padding(Padding::from([3.0, 8.0])),
    ]
    .spacing(3)
    .padding(4);
    let header = container(
        row![
            text("Chiave / Tag").size(11).width(Length::FillPortion(1)),
            text("Valore").size(11).width(Length::FillPortion(1)),
        ]
        .padding(Padding::from([2.0, 8.0])),
    )
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel_alt)),
        ..Default::default()
    });

    let mut list = column![];
    let mut status = "";
    if let Some(panel) = &state.json_xml {
        status = &panel.status;
        let rows = visible_rows(&panel.items, &panel.expanded, &state.json_view.filter);
        // Solo le righe in vista: l'albero può averne migliaia.
        let shown = if state.json_view.height > 0.0 {
            (state.json_view.height / ROW) as usize + 4
        } else {
            80
        };
        let first = ((state.json_view.scroll / ROW) as usize).min(rows.len());
        let last = (first + shown).min(rows.len());
        list = list.push(Space::new().height(Length::Fixed(first as f32 * ROW)));
        for &index in &rows[first..last] {
            let item = &panel.items[index];
            let parent = panel
                .items
                .get(index + 1)
                .is_some_and(|next| next.depth > item.depth);
            let chevron = match (parent, panel.expanded[index]) {
                (true, true) => "▾",
                (true, false) => "▸",
                _ => " ",
            };
            let key_colour = if item.attribute {
                Color::from_rgb8(0x9c, 0xdc, 0xfe)
            } else if panel.lang == Some(Lang::Xml) {
                Color::from_rgb8(0x4e, 0xc9, 0xb0)
            } else {
                Color::from_rgb8(0x56, 0x9c, 0xd6)
            };
            let mark: Element<'_, Msg> = if parent {
                iced::widget::button(container(text(chevron).size(11)).width(Length::Fixed(12.0)))
                    .on_press(send(Edit::Toggle(index)))
                    .padding(0)
                    .style(list_row_style(c, false, None))
                    .into()
            } else {
                container(text(chevron).size(11))
                    .width(Length::Fixed(12.0))
                    .into()
            };
            let value: Element<'_, Msg> = match &state.json_view.editing {
                Some((editing, typed)) if *editing == index => text_input("", typed)
                    .id(iced::widget::Id::new(FIELD))
                    .on_input(|typed| Msg::JsonXml(Edit::Input(typed)))
                    .on_submit(send(Edit::Submit))
                    .style(qt_line_edit_style(c))
                    .size(12)
                    .padding(Padding::from([0.0, 4.0]))
                    .width(Length::FillPortion(1))
                    .into(),
                _ => mouse_area(
                    iced::widget::button(
                        container(
                            text(item.value.clone())
                                .size(12)
                                .color(tint(c, item.colour))
                                .wrapping(iced::widget::text::Wrapping::None),
                        )
                        .width(Length::Fill)
                        .clip(true),
                    )
                    .on_press(send(Edit::Click(index)))
                    .padding(0)
                    .width(Length::FillPortion(1))
                    .style(list_row_style(c, false, None)),
                )
                .on_double_click(send(Edit::Modify(index)))
                .into(),
            };
            let key = iced::widget::button(
                container(
                    text(item.key.clone())
                        .size(12)
                        .color(key_colour)
                        .wrapping(iced::widget::text::Wrapping::None),
                )
                .width(Length::Fill)
                .clip(true),
            )
            .on_press(send(Edit::Click(index)))
            .padding(0)
            .width(Length::Fill)
            .style(list_row_style(c, false, None));
            let selected = panel.selected == Some(index);
            list = list.push(
                container(
                    row![
                        row![
                            Space::new().width(Length::Fixed(item.depth as f32 * 14.0)),
                            mark,
                            key
                        ]
                        .width(Length::FillPortion(1)),
                        value
                    ]
                    .spacing(4),
                )
                .height(Length::Fixed(ROW))
                .padding(Padding::from([0.0, 6.0]))
                .style(move |_| container::Style {
                    background: selected.then_some(Background::Color(c.panel_alt)),
                    ..Default::default()
                }),
            );
        }
        list = list.push(Space::new().height(Length::Fixed((rows.len() - last) as f32 * ROW)));
    }
    let tree = scrollable(list)
        .id(iced::widget::Id::new(SCROLL_ID))
        .on_scroll(|viewport| {
            Msg::JsonXml(Edit::Scrolled(
                viewport.absolute_offset().y,
                viewport.bounds().height,
            ))
        })
        .height(Length::Fill);
    column![
        toolbar,
        header,
        tree,
        container(
            text("Modifica un valore nell'albero per aggiornare il documento.")
                .size(10)
                .color(c.text_dim)
        )
        .padding(Padding::from([1.0, 6.0])),
        container(text(status).size(10).color(c.text_dim)).padding(Padding::from([1.0, 6.0])),
    ]
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(items: &[Item], rows: &[usize]) -> Vec<String> {
        rows.iter()
            .map(|&i| {
                format!(
                    "{}{}={}",
                    "·".repeat(items[i].depth),
                    items[i].key,
                    items[i].value
                )
            })
            .collect()
    }

    #[test]
    fn json_tree_filter_and_edit() {
        let source = r#"{"z": {"nome": "Ada", "anni": 36}, "a": [true]}"#;
        let items = parse(Lang::Json, source).unwrap();
        let shallow = open_to_depth(&items, 0);
        assert_eq!(
            keys(&items, &visible_rows(&items, &shallow, "")),
            [
                "{  }=Oggetto (2 chiavi)",
                "·z=Oggetto (2 chiavi)",
                "·a=Array (1 elementi)"
            ]
        );
        assert_eq!(
            keys(&items, &visible_rows(&items, &shallow, "ANNI")),
            [
                "{  }=Oggetto (2 chiavi)",
                "·z=Oggetto (2 chiavi)",
                "··anni=36"
            ]
        );
        let target = items[3].target.clone().unwrap();
        assert_eq!(
            apply(source, &target, "37").unwrap(),
            "{\n  \"z\": {\n    \"nome\": \"Ada\",\n    \"anni\": 37\n  },\n  \"a\": [\n    true\n  ]\n}\n"
        );
        assert!(parse(Lang::Json, "{,}").unwrap_err().contains("riga 1"));
    }

    #[test]
    fn xml_edits_touch_only_the_value() {
        let source = "<!-- c -->\n<a:r xmlns:a=\"u\">\n  <b id=\"1\"> ciao </b>\n</a:r>\n";
        let items = parse(Lang::Xml, source).unwrap();
        let all = vec![true; items.len()];
        assert_eq!(
            keys(&items, &visible_rows(&items, &all, "")),
            ["<a:r>=", "·<b>=ciao", "··@id=1"]
        );
        let text = apply(source, &items[1].target.clone().unwrap(), "a<b").unwrap();
        assert_eq!(text, source.replace("ciao", "a&lt;b"));
        let text = apply(source, &items[2].target.clone().unwrap(), "2").unwrap();
        assert_eq!(text, source.replace("id=\"1\"", "id=\"2\""));
    }
}
