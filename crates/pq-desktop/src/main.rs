//! MIRAGGIO desktop, U3: guscio iced con la menubar della 2.3.0.
//!
//! La menubar non è trascritta a mano: `fixtures/ui/menubar.json` è esportato
//! dalla `QMenuBar` reale da `tools/oracle/export_menubar.py`. Il guscio rende
//! quel dato (ordine, etichette, scorciatoie, separatori, sottomenu) e collega
//! un sottoinsieme di comandi a `pq-ui-model`.
//!
//! Fuori da U3: rendering dell'editor, pannelli, dialoghi e azioni reali.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::PathBuf;

use iced::keyboard;
use iced::keyboard::key::Named;
use iced::widget::{
    Space, column, container, image, mouse_area, operation, row, stack, text, text_editor,
    text_input,
};
use iced::{Background, Border, Color, Element, Font, Length, Padding, Task, Theme};
use pq_editor_view::{EditorView, Message as EditorMsg};
use pq_ui_model::{CloseReply, Command, Event, Model, Options, TabId, TabTitle, UnsavedPolicy};
use serde::Deserialize;

mod icons;
use ::image as image_crate;

const TITLE: &str = "NotePadPQ — MIRAGGIO";
const MENU_W: f32 = 84.0;
const MENU_TOP: f32 = 28.0;
const COL_W: f32 = 340.0;
const ITEM_H: f32 = 24.0;
const SEP_H: f32 = 9.0;
const MENUBAR: &str = include_str!("../../../fixtures/ui/menubar.json");
const ACTIONS: &str = include_str!("../../../fixtures/ui/actions.json");
const PALETTE_INPUT: &str = "pq-command-palette";

#[derive(Debug, Clone, Deserialize)]
struct Node {
    #[serde(default)]
    text: String,
    #[serde(default)]
    shortcut: String,
    #[serde(default)]
    separator: bool,
    #[serde(default)]
    checkable: bool,
    #[serde(default)]
    checked: bool,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default = "yes")]
    visible: bool,
    #[serde(default)]
    items: Vec<Node>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct Menubar {
    menus: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize)]
struct ActionItem {
    #[serde(default)]
    text: String,
    #[serde(default)]
    palette_label: String,
    #[serde(default)]
    shortcut: String,
}

#[derive(Debug, Deserialize)]
struct ActionFile {
    actions: Vec<ActionItem>,
}

#[derive(Debug, Clone)]
enum Msg {
    ToggleTop(usize),
    HoverTop(usize),
    OpenSub(Vec<usize>),
    HoverItem { path: Vec<usize>, has_sub: bool },
    Activate(String),
    CloseMenus,
    Tab(TabId),
    CloseTab(TabId),
    Editor(text_editor::Action),
    EditorView(EditorMsg),
    Key(keyboard::Event),
    PaletteInput(String),
    PaletteSubmit,
    PaletteRun(String),
    PaletteClose,
    OpenPicked(Vec<PathBuf>),
    SaveAsPicked(Option<PathBuf>),
    ResolveClose(CloseReply),
    Nothing,
}

/// Sotto questa soglia il testo sta in RAM e si può editare; sopra si usa il
/// viewport mmap in sola lettura.
const LARGE_FILE_BYTES: u64 = 2 * 1024 * 1024;

enum Doc {
    Text(text_editor::Content),
    Large(Box<EditorView>),
}

struct State {
    menus: Vec<Node>,
    open_top: Option<usize>,
    open_path: Vec<usize>,
    status: String,
    model: Model,
    documents: HashMap<TabId, Doc>,
    doc_stats: HashMap<TabId, (u64, u64)>,
    icon_handles: HashMap<String, image::Handle>,
    actions: Vec<ActionItem>,
    palette_open: bool,
    palette_query: String,
    palette_selection: usize,
    confirm_close: Option<TabId>,
    readonly: HashSet<TabId>,
    undo: HashMap<TabId, Vec<String>>,
    redo: HashMap<TabId, Vec<String>>,
}

fn load_default_session() -> Option<pq_session::Session> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    pq_session::Session::load(base.join("NotePadPQ").join("session.json")).ok()
}

fn light_icon(bytes: &[u8]) -> Option<image::Handle> {
    let image = image_crate::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    let mut pixels = image.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        if pixel[3] > 0 {
            pixel[0] = 0xd0;
            pixel[1] = 0xd4;
            pixel[2] = 0xdc;
        }
    }
    Some(image::Handle::from_rgba(width, height, pixels))
}

impl State {
    fn new() -> Self {
        let menubar: Menubar = serde_json::from_str(MENUBAR).expect("menubar fixture");
        let mut state = Self {
            menus: menubar.menus,
            open_top: None,
            open_path: Vec::new(),
            status: "Ready".to_string(),
            model: Model::new(Options::default()),
            documents: HashMap::new(),
            doc_stats: HashMap::new(),
            actions: serde_json::from_str::<ActionFile>(ACTIONS)
                .expect("actions fixture")
                .actions,
            palette_open: false,
            palette_query: String::new(),
            palette_selection: 0,
            confirm_close: None,
            readonly: HashSet::new(),
            undo: HashMap::new(),
            redo: HashMap::new(),
            icon_handles: icons::ENTRIES
                .iter()
                .filter_map(|(key, index)| {
                    light_icon(icons::FILES[*index]).map(|handle| ((*key).to_string(), handle))
                })
                .collect(),
        };
        let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        if paths.is_empty() {
            let session = load_default_session();
            if let Some(session) = &session {
                let files: Vec<PathBuf> = session
                    .tabs
                    .iter()
                    .map(|tab| tab.path.clone())
                    .filter(|path| path.is_file())
                    .collect();
                if !files.is_empty() {
                    let events = state.model.apply(Command::OpenPaths(files));
                    state.handle_events(events);
                    let snapshot = state.model.snapshot();
                    if let Some(tab) = snapshot.tabs.get(session.current_index as usize) {
                        state.model.apply(Command::ActivateTab(tab.id));
                    }
                    state.status = "Sessione 2.3.0 ripristinata".to_string();
                }
            }
            if state.documents.is_empty() {
                state.model.apply(Command::NewUntitled);
                state.insert_empty_tab();
            }
        } else {
            let events = state.model.apply(Command::OpenPaths(paths));
            state.handle_events(events);
        }
        state
    }

    fn handle_events(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::LoadRequested { tab, path } => {
                    let large = std::fs::metadata(&path)
                        .map(|meta| meta.len() > LARGE_FILE_BYTES)
                        .unwrap_or(false);
                    if large {
                        match EditorView::open(&path) {
                            Ok(view) => {
                                let lines = view.file().line_count();
                                let bytes = view.file().byte_len();
                                self.doc_stats.insert(tab, (lines, bytes));
                                self.documents.insert(tab, Doc::Large(Box::new(view)));
                            }
                            Err(error) => {
                                self.status = format!("Errore aprendo {}: {error}", path.display());
                                self.documents
                                    .insert(tab, Doc::Text(text_editor::Content::new()));
                            }
                        }
                    } else {
                        match std::fs::read(&path)
                            .ok()
                            .and_then(|bytes| String::from_utf8(bytes).ok())
                        {
                            Some(text) => {
                                self.doc_stats
                                    .insert(tab, (text.lines().count() as u64, text.len() as u64));
                                self.documents
                                    .insert(tab, Doc::Text(text_editor::Content::with_text(&text)));
                            }
                            None => {
                                self.readonly.insert(tab);
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents
                                    .insert(tab, Doc::Text(text_editor::Content::new()));
                                self.status = format!(
                                    "{}: solo UTF-8 in U3, apertura rifiutata",
                                    path.display()
                                );
                            }
                        }
                    }
                }
                Event::TabClosed { tab } => {
                    self.documents.remove(&tab);
                    self.doc_stats.remove(&tab);
                    self.readonly.remove(&tab);
                    self.undo.remove(&tab);
                    self.redo.remove(&tab);
                }
                Event::ConfirmClose { tab } => {
                    self.confirm_close = Some(tab);
                }
                Event::CloseFinished { .. } => {
                    self.confirm_close = None;
                }
            }
        }
    }

    fn insert_empty_tab(&mut self) {
        if let Some(tab) = self.model.snapshot().tabs.last() {
            self.documents
                .insert(tab.id, Doc::Text(text_editor::Content::new()));
        }
    }

    fn active(&self) -> Option<TabId> {
        self.model.snapshot().active
    }

    fn close(&mut self, command: Command) {
        let events = self.model.apply(command);
        self.handle_events(events);
        // `keep_empty_tab` crea un tab nuovo quando l'ultimo viene chiuso.
        if let Some(tab) = self.model.snapshot().tabs.last()
            && !self.documents.contains_key(&tab.id)
        {
            self.documents
                .insert(tab.id, Doc::Text(text_editor::Content::new()));
        }
    }

    fn save_active(&mut self) {
        let Some(tab) = self.active() else { return };
        if self.readonly.contains(&tab) {
            self.status = "File in sola lettura: salvataggio rifiutato".to_string();
            return;
        }
        let snapshot = self.model.snapshot();
        let Some(path) = snapshot
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone())
        else {
            self.close_menus();
            self.status = "Save As non ancora collegato in U3".to_string();
            return;
        };
        let Some(Doc::Text(content)) = self.documents.get(&tab) else {
            self.status = "Viewport in sola lettura: salvataggio non disponibile".to_string();
            return;
        };
        let text = content.text();
        let temp = path.with_extension(format!("pq-save-{}", std::process::id()));
        let result =
            std::fs::write(&temp, text.as_bytes()).and_then(|()| std::fs::rename(&temp, &path));
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp);
            self.status = format!("Errore salvando {}: {error}", path.display());
            return;
        }
        self.model.apply(Command::SetModified {
            tab,
            modified: false,
        });
        self.status = format!("Salvato {}", path.display());
        self.close_menus();
    }

    fn undo_active(&mut self, redo: bool) {
        let Some(tab) = self.active() else { return };
        let stack = if redo {
            self.redo.get_mut(&tab)
        } else {
            self.undo.get_mut(&tab)
        };
        let Some(previous) = stack.and_then(Vec::pop) else {
            self.status = if redo {
                "Niente da ripristinare".to_string()
            } else {
                "Niente da annullare".to_string()
            };
            return;
        };
        let Some(Doc::Text(content)) = self.documents.get(&tab) else {
            return;
        };
        let current = content.text();
        let other = if redo {
            self.undo.entry(tab).or_default()
        } else {
            self.redo.entry(tab).or_default()
        };
        other.push(current);
        let stats = (previous.lines().count() as u64, previous.len() as u64);
        self.documents
            .insert(tab, Doc::Text(text_editor::Content::with_text(&previous)));
        self.doc_stats.insert(tab, stats);
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        self.close_menus();
    }

    fn close_menus(&mut self) {
        self.open_top = None;
        self.open_path.clear();
    }
}

fn main() -> iced::Result {
    iced::application(State::new, update, view)
        .title(window_title)
        .theme(theme)
        .window_size((1200.0, 800.0))
        .subscription(|_| keyboard::listen().map(Msg::Key))
        .run()
}

fn theme(_: &State) -> Theme {
    Theme::Dark
}

fn window_title(state: &State) -> String {
    let snapshot = state.model.snapshot();
    let active = snapshot
        .active
        .and_then(|id| snapshot.tabs.iter().find(|tab| tab.id == id));
    match active {
        Some(tab) => {
            let name = match &tab.title {
                TabTitle::Untitled => "Untitled".to_string(),
                TabTitle::Name(name) => name.clone(),
            };
            let star = if tab.modified { " *" } else { "" };
            format!("{name}{star} — NotePadPQ")
        }
        None => TITLE.to_string(),
    }
}

fn update(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::ToggleTop(index) => {
            if state.open_top == Some(index) {
                state.close_menus();
            } else {
                state.open_top = Some(index);
                state.open_path.clear();
            }
        }
        Msg::HoverTop(index) => {
            if state.open_top.is_some() && state.open_top != Some(index) {
                state.open_top = Some(index);
                state.open_path.clear();
            }
        }
        Msg::OpenSub(path) => {
            state.open_path = path;
        }
        Msg::HoverItem { path, has_sub } => {
            if state.open_top.is_some() {
                if has_sub {
                    state.open_path = path;
                } else {
                    state.open_path.clear();
                }
            }
        }
        Msg::Activate(label) => return run_action(state, &label),
        Msg::CloseMenus => state.close_menus(),
        Msg::Tab(id) => {
            state.model.apply(Command::ActivateTab(id));
            state.close_menus();
        }
        Msg::CloseTab(id) => {
            state.close(Command::CloseTab {
                tab: id,
                unsaved: UnsavedPolicy::Ask,
            });
            state.close_menus();
        }
        Msg::Editor(action) => {
            if let Some(tab) = state.active()
                && let Some(Doc::Text(content)) = state.documents.get_mut(&tab)
            {
                if action.is_edit()
                    && state
                        .doc_stats
                        .get(&tab)
                        .is_some_and(|(_, bytes)| *bytes <= 512_000)
                {
                    let stack = state.undo.entry(tab).or_default();
                    stack.push(content.text());
                    if stack.len() > 100 {
                        stack.remove(0);
                    }
                    state.redo.remove(&tab);
                }
                content.perform(action);
                let text = content.text();
                state
                    .doc_stats
                    .insert(tab, (text.lines().count() as u64, text.len() as u64));
                state.model.apply(Command::SetModified {
                    tab,
                    modified: true,
                });
            }
        }
        Msg::Key(event) => {
            if let keyboard::Event::KeyPressed { key, modifiers, .. } = event {
                let is_p =
                    matches!(&key, keyboard::Key::Character(c) if c.eq_ignore_ascii_case("p"));
                if modifiers.control() && !modifiers.shift() {
                    match &key {
                        keyboard::Key::Named(Named::Tab) => {
                            state.model.apply(Command::ActivateMru(1));
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("n") => {
                            let _ = run_action(state, "New");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("w") => {
                            let _ = run_action(state, "Close");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("q") => {
                            let _ = run_action(state, "Quit");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("s") => {
                            let _ = run_action(state, "Save");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("z") => {
                            let _ = run_action(state, "Undo");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("y") => {
                            let _ = run_action(state, "Redo");
                            return Task::none();
                        }
                        keyboard::Key::Character(c) if c.eq_ignore_ascii_case("o") => {
                            return run_action(state, "Open...");
                        }
                        _ => {}
                    }
                }
                if modifiers.control() && modifiers.shift() && is_p {
                    state.close_menus();
                    state.palette_open = true;
                    state.palette_query.clear();
                    state.palette_selection = 0;
                    return operation::focus(PALETTE_INPUT);
                }
                if state.palette_open {
                    match key {
                        keyboard::Key::Named(Named::Escape) => state.palette_open = false,
                        keyboard::Key::Named(Named::Enter) => {
                            if let Some(action) =
                                filtered_actions(state).get(state.palette_selection)
                            {
                                let text = action.text.clone();
                                state.palette_open = false;
                                let _ = run_action(state, &text);
                            }
                        }
                        keyboard::Key::Named(Named::ArrowDown) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection = (state.palette_selection + 1) % count;
                            }
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection =
                                    (state.palette_selection + count - 1) % count;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Msg::PaletteInput(query) => {
            state.palette_query = query;
            state.palette_selection = 0;
        }
        Msg::PaletteSubmit => {
            if !state.palette_open {
                return Task::none();
            }
            if let Some(action) = filtered_actions(state).get(state.palette_selection) {
                let label = action.text.clone();
                state.palette_open = false;
                return run_action(state, &label);
            }
        }
        Msg::PaletteRun(label) => {
            state.palette_open = false;
            return run_action(state, &label);
        }
        Msg::PaletteClose => state.palette_open = false,
        Msg::EditorView(message) => {
            if let Some(tab) = state.active()
                && let Some(Doc::Large(view)) = state.documents.get_mut(&tab)
            {
                return view.update(message).map(Msg::EditorView);
            }
        }
        Msg::SaveAsPicked(path) => {
            if let Some(path) = path
                && let Some(tab) = state.active()
            {
                state.model.apply(Command::SetPath { tab, path });
                state.save_active();
            }
        }
        Msg::ResolveClose(reply) => {
            if let Some(tab) = state.confirm_close.take() {
                let events = state.model.apply(Command::ResolveClose { tab, reply });
                state.handle_events(events);
            }
        }
        Msg::OpenPicked(paths) => {
            if !paths.is_empty() {
                let events = state.model.apply(Command::OpenPaths(paths));
                state.handle_events(events);
            }
        }
        Msg::Nothing => {}
    }
    Task::none()
}

fn view(state: &State) -> Element<'_, Msg> {
    let base = column![
        menubar_view(state),
        toolbar_view(state),
        tabs_view(state),
        editor_view(state),
        status_view(state),
    ]
    .height(Length::Fill);

    let mut root = stack![base];
    if state.open_top.is_some() {
        root = root.push(menu_overlay(state));
    }
    if state.palette_open {
        root = root.push(palette_overlay(state));
    }
    if state.confirm_close.is_some() {
        root = root.push(confirm_overlay());
    }
    root.into()
}

fn menubar_view(state: &State) -> Element<'_, Msg> {
    let tex = state.model.snapshot().tabs.iter().any(|tab| {
        tab.path
            .as_ref()
            .is_some_and(|path| path.extension() == Some(OsStr::new("tex")))
    });
    let mut bar = row![].spacing(0).height(Length::Fixed(MENU_TOP));
    for (index, menu) in state.menus.iter().enumerate() {
        if !menu.visible && !(menu.text == "LaTeX" && tex) {
            continue;
        }
        let active = state.open_top == Some(index);
        let background = if active {
            Background::Color(Color::from_rgb(0.16, 0.20, 0.27))
        } else {
            Background::Color(Color::from_rgb(0.10, 0.12, 0.15))
        };
        let item = container(text(menu.text.clone()).size(13))
            .width(Length::Fixed(MENU_W))
            .padding(Padding::from([4.0, 8.0]))
            .style(move |_| container::Style {
                background: Some(background),
                ..Default::default()
            });
        bar = bar.push(
            mouse_area(item)
                .on_press(Msg::ToggleTop(index))
                .on_enter(Msg::HoverTop(index)),
        );
    }
    container(bar)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.10, 0.12, 0.15))),
            ..Default::default()
        })
        .into()
}

fn toolbar_view(state: &State) -> Element<'_, Msg> {
    let mut bar = row![].spacing(2).height(Length::Fixed(38.0));
    for (menu, item, action) in [
        ("File", "New", "New"),
        ("File", "Open...", "Open..."),
        ("File", "Save", "Save"),
        ("Edit", "Undo", "Undo"),
        ("Edit", "Redo", "Redo"),
        ("Search", "Find...", "Find..."),
    ] {
        let key = format!("{menu}\x1f{item}");
        let content: Element<'_, Msg> = if let Some(handle) = state.icon_handles.get(&key) {
            image(handle.clone())
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0))
                .into()
        } else {
            text(item).size(12).into()
        };
        let button = container(content)
            .padding(Padding::from([6.0, 8.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.12, 0.14, 0.18))),
                ..Default::default()
            });
        bar = bar.push(mouse_area(button).on_press(Msg::Activate(action.to_string())));
    }
    container(bar)
        .width(Length::Fill)
        .padding(Padding::from([2.0, 6.0]))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.10, 0.12, 0.15))),
            ..Default::default()
        })
        .into()
}

fn tabs_view(state: &State) -> Element<'_, Msg> {
    let snapshot = state.model.snapshot();
    let mut tabs = row![].spacing(1).height(Length::Fixed(34.0));
    for tab in snapshot.tabs.iter() {
        let title = match &tab.title {
            TabTitle::Untitled => "Untitled".to_string(),
            TabTitle::Name(name) => name.clone(),
        };
        let active = snapshot.active == Some(tab.id);
        let label = if tab.modified {
            format!("* {title}")
        } else {
            title
        };
        let background = if active {
            Background::Color(Color::from_rgb(0.16, 0.20, 0.27))
        } else {
            Background::Color(Color::from_rgb(0.12, 0.14, 0.18))
        };
        let item = container(text(label).size(13))
            .padding(Padding::from([6.0, 14.0]))
            .style(move |_| container::Style {
                background: Some(background),
                ..Default::default()
            });
        tabs = tabs.push(mouse_area(item).on_press(Msg::Tab(tab.id)));
        tabs = tabs.push(
            mouse_area(container(text("×").size(13)).padding(Padding::from([4.0, 6.0])))
                .on_press(Msg::CloseTab(tab.id)),
        );
    }
    container(tabs)
        .width(Length::Fill)
        .padding(Padding::from([0.0, 0.0]))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.10, 0.12, 0.15))),
            ..Default::default()
        })
        .into()
}

fn active_path(state: &State) -> Option<PathBuf> {
    let snapshot = state.model.snapshot();
    snapshot
        .active
        .and_then(|id| snapshot.tabs.iter().find(|tab| tab.id == id))
        .and_then(|tab| tab.path.clone())
}

fn active_name(state: &State) -> String {
    active_path(state)
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "senza-nome.txt".to_string())
}

async fn save_as_dialog(name: String) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn save_as_task(state: &State) -> Task<Msg> {
    Task::perform(save_as_dialog(active_name(state)), Msg::SaveAsPicked)
}

fn run_action(state: &mut State, label: &str) -> Task<Msg> {
    match label {
        "New" => {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            state.close_menus();
            state.status = "Nuovo documento".to_string();
        }
        "Open..." => {
            state.close_menus();
            state.status = "Scegli i file da aprire...".to_string();
            return Task::perform(open_dialog(), Msg::OpenPicked);
        }
        "Save" => {
            if active_path(state).is_none() {
                state.close_menus();
                return save_as_task(state);
            }
            state.save_active();
        }
        "Save As..." => {
            state.close_menus();
            return save_as_task(state);
        }
        "Undo" => {
            state.undo_active(false);
        }
        "Redo" => {
            state.undo_active(true);
        }
        "Close" => {
            if let Some(tab) = state.active() {
                state.close(Command::CloseTab {
                    tab,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
            state.close_menus();
        }
        "Close Others" => {
            if let Some(keep) = state.active() {
                state.close(Command::CloseOthers {
                    keep,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
            state.close_menus();
        }
        "Close All" => {
            state.close(Command::CloseAll {
                unsaved: UnsavedPolicy::Ask,
            });
            state.close_menus();
        }
        "Quit" => std::process::exit(0),
        _ => {
            state.close_menus();
            state.status = format!("Azione non ancora collegata: {label}");
        }
    }
    Task::none()
}

async fn open_dialog() -> Vec<PathBuf> {
    rfd::AsyncFileDialog::new()
        .pick_files()
        .await
        .map(|handles| {
            handles
                .into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect()
        })
        .unwrap_or_default()
}

fn confirm_overlay() -> Element<'static, Msg> {
    let discard = mouse_area(
        container(text("Discard").size(13))
            .padding(Padding::from([6.0, 16.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.45, 0.20, 0.20))),
                border: Border {
                    color: Color::from_rgb(0.60, 0.28, 0.28),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Discard));
    let cancel = mouse_area(
        container(text("Cancel").size(13))
            .padding(Padding::from([6.0, 16.0]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.18, 0.20, 0.24))),
                border: Border {
                    color: Color::from_rgb(0.30, 0.32, 0.36),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_press(Msg::ResolveClose(CloseReply::Cancel));
    let panel = container(
        column![
            text("Chiudere il documento senza salvare?").size(15),
            row![discard, cancel].spacing(8),
        ]
        .spacing(14),
    )
    .width(Length::Fixed(380.0))
    .padding(Padding::from(16))
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.14, 0.16, 0.20))),
        border: Border {
            color: Color::from_rgb(0.30, 0.32, 0.36),
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    });
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn filtered_actions(state: &State) -> Vec<&ActionItem> {
    let query = state.palette_query.to_lowercase();
    state
        .actions
        .iter()
        .filter(|action| query.is_empty() || action.palette_label.to_lowercase().contains(&query))
        .take(40)
        .collect()
}

fn palette_overlay(state: &State) -> Element<'_, Msg> {
    let mut list = column![].spacing(1);
    for (index, action) in filtered_actions(state).iter().take(12).enumerate() {
        let selected = index == state.palette_selection;
        let background = if selected {
            Color::from_rgb(0.20, 0.32, 0.48)
        } else {
            Color::from_rgb(0.14, 0.16, 0.20)
        };
        let row = row![
            text(action.text.clone()).size(13),
            Space::new().width(Length::Fill),
            text(action.shortcut.clone()).size(11),
        ]
        .align_y(iced::alignment::Vertical::Center);
        let item = container(row)
            .width(Length::Fill)
            .padding(Padding::from([5.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(background)),
                ..Default::default()
            });
        list = list.push(mouse_area(item).on_press(Msg::PaletteRun(action.text.clone())));
    }
    let input = text_input("Cerca un comando...", &state.palette_query)
        .id(PALETTE_INPUT)
        .on_input(Msg::PaletteInput)
        .on_submit(Msg::PaletteSubmit)
        .padding(Padding::from([6.0, 10.0]));
    let panel = container(column![input, list].spacing(6))
        .width(Length::Fixed(620.0))
        .padding(Padding::from(10))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.10, 0.12, 0.15))),
            border: Border {
                color: Color::from_rgb(0.30, 0.32, 0.36),
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        });
    mouse_area(
        container(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Top)
            .padding(Padding::from([80.0, 0.0])),
    )
    .on_press(Msg::PaletteClose)
    .into()
}

fn editor_view(state: &State) -> Element<'_, Msg> {
    let tab = state.active();
    let readonly = tab.is_some_and(|tab| state.readonly.contains(&tab));
    let active = tab.and_then(|tab| state.documents.get(&tab));
    let body: Element<'_, Msg> = if readonly {
        text("File non UTF-8: la modifica arriva con D-15")
            .size(14)
            .into()
    } else {
        match active {
            Some(Doc::Text(content)) => text_editor(content)
                .font(Font::MONOSPACE)
                .size(14)
                .padding(Padding::from([12.0, 16.0]))
                .on_action(Msg::Editor)
                .into(),
            Some(Doc::Large(view)) => view.view().map(Msg::EditorView),
            None => text("Nessun documento").size(14).into(),
        }
    };
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.12, 0.14, 0.18))),
            ..Default::default()
        })
        .into()
}

fn status_view(state: &State) -> Element<'_, Msg> {
    let (lines, bytes) = state
        .active()
        .and_then(|tab| state.doc_stats.get(&tab).copied())
        .unwrap_or((0, 0));
    let details = format!("{lines} righe  ·  {bytes} byte  ·  UTF-8  ·  LF  ·  Ln 1, Col 1");
    container(
        row![
            text(&state.status).size(12),
            Space::new().width(Length::Fill),
            text(details).size(12),
        ]
        .padding(Padding::from([4.0, 12.0])),
    )
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.10, 0.12, 0.15))),
        ..Default::default()
    })
    .into()
}

fn menu_overlay(state: &State) -> Element<'_, Msg> {
    let top = state.open_top.unwrap_or(0);
    let x = top as f32 * MENU_W;
    let mut layers = stack![];

    if let Some(menu) = state.menus.get(top) {
        layers = layers.push(positioned(
            menu_column(
                &menu.items,
                &[],
                std::slice::from_ref(&menu.text),
                &state.icon_handles,
            ),
            x,
            MENU_TOP,
        ));
        for (depth, &selected) in state.open_path.iter().enumerate() {
            let nodes = nodes_at(&menu.items, &state.open_path[..depth]);
            let Some(node) = nodes.get(selected) else {
                break;
            };
            let y = MENU_TOP + item_offset(nodes, selected);
            let mut labels = vec![menu.text.clone()];
            let mut nodes = &menu.items;
            for &index in &state.open_path[..=depth] {
                if let Some(child) = nodes.get(index) {
                    labels.push(child.text.clone());
                    nodes = &child.items;
                }
            }
            layers = layers.push(positioned(
                menu_column(
                    &node.items,
                    &state.open_path[..=depth],
                    &labels,
                    &state.icon_handles,
                ),
                x + COL_W * (depth as f32 + 1.0),
                y,
            ));
        }
    }

    mouse_area(
        container(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Left)
            .align_y(iced::alignment::Vertical::Top),
    )
    .on_press(Msg::CloseMenus)
    .into()
}

fn nodes_at<'a>(menu: &'a [Node], path: &[usize]) -> &'a [Node] {
    let mut nodes = menu;
    for &index in path {
        match nodes.get(index) {
            Some(node) => nodes = &node.items,
            None => return &[],
        }
    }
    nodes
}

fn item_offset(nodes: &[Node], index: usize) -> f32 {
    nodes
        .iter()
        .take(index)
        .map(|node| if node.separator { SEP_H } else { ITEM_H })
        .sum()
}

fn positioned<'a>(content: Element<'a, Msg>, x: f32, y: f32) -> Element<'a, Msg> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Top)
        .padding(Padding::default().top(y).left(x))
        .into()
}

fn menu_column<'a>(
    nodes: &[Node],
    prefix: &[usize],
    labels: &[String],
    icons: &HashMap<String, image::Handle>,
) -> Element<'a, Msg> {
    let mut col = column![].spacing(0);
    for (index, node) in nodes.iter().enumerate() {
        if !node.visible {
            continue;
        }
        if node.separator {
            let line = container(Space::new().height(Length::Fixed(1.0)))
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.30, 0.32, 0.36))),
                    ..Default::default()
                });
            col = col.push(
                container(line)
                    .width(Length::Fill)
                    .padding(Padding::from([4.0, 8.0])),
            );
            continue;
        }
        let mut path = prefix.to_vec();
        path.push(index);
        let has_sub = !node.items.is_empty();
        let text_label = node.text.replace("🖊  ", "").replace("🖊", "");
        let label = if node.checkable && node.checked {
            format!("✓ {text_label}")
        } else if node.checkable {
            format!("   {text_label}")
        } else {
            text_label
        };
        let key = if labels.is_empty() {
            node.text.clone()
        } else {
            format!("{}\x1f{}", labels.join("\x1f"), node.text)
        };
        let mut entries = row![]
            .width(Length::Fill)
            .spacing(7)
            .align_y(iced::alignment::Vertical::Center);
        if let Some(handle) = icons.get(&key) {
            entries = entries.push(
                image(handle.clone())
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0)),
            );
        } else {
            entries = entries.push(Space::new().width(Length::Fixed(16.0)));
        }
        entries = entries.push(text(label).size(13));
        entries = entries.push(Space::new().width(Length::Fill));
        entries = entries.push(text(node.shortcut.clone()).size(11));
        if has_sub {
            entries = entries.push(text("  ▸").size(11));
        }
        let color = if node.enabled {
            Color::from_rgb(0.86, 0.88, 0.92)
        } else {
            Color::from_rgb(0.45, 0.47, 0.50)
        };
        let item = container(entries)
            .width(Length::Fill)
            .padding(Padding::from([4.0, 10.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.14, 0.16, 0.20))),
                text_color: Some(color),
                border: Border::default(),
                ..Default::default()
            });
        let area = mouse_area(item).on_enter(Msg::HoverItem {
            path: path.clone(),
            has_sub,
        });
        let area = if node.enabled {
            if has_sub {
                area.on_press(Msg::OpenSub(path))
            } else {
                area.on_press(Msg::Activate(node.text.clone()))
            }
        } else {
            area.on_press(Msg::Nothing)
        };
        col = col.push(area);
    }
    container(col)
        .width(Length::Fixed(COL_W))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.14, 0.16, 0.20))),
            border: Border {
                color: Color::from_rgb(0.30, 0.32, 0.36),
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        })
        .into()
}
