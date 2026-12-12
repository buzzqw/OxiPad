//! Gestione progetti come `ui/project_manager.py` di NotePadPQ: un nome,
//! gruppi di file, salvataggio in `.npqproj` con percorsi relativi.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use iced::widget::{column, row};
use serde::{Deserialize, Serialize};

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub groups: Vec<Group>,
}

/// Voce scelta nell'albero: gruppo, ed eventualmente un suo file.
pub type Selected = (usize, Option<usize>);

#[derive(Debug, Default)]
pub struct Project {
    pub data: Data,
    /// `.npqproj` su disco.
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub selected: Option<Selected>,
    pub closed: HashSet<usize>,
    /// Azione in attesa del salvataggio delle modifiche.
    pending: Option<Next>,
}

impl Project {
    pub fn files(&self) -> Vec<PathBuf> {
        self.data
            .groups
            .iter()
            .flat_map(|group| group.files.iter().cloned())
            .collect()
    }

    /// Parte dall'elenco piatto delle versioni precedenti di OxiPad.
    pub fn from_list(files: Vec<PathBuf>) -> Self {
        let mut project = Self::default();
        if !files.is_empty() {
            project.data = Data {
                name: "Progetto".to_string(),
                groups: vec![Group {
                    name: "File".to_string(),
                    files,
                }],
            };
            project.dirty = true;
        }
        project
    }
}

/// Azione che sostituisce il progetto corrente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    New,
    Open,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Replace(Next),
    Opened(Option<PathBuf>),
    Save,
    Saved(Option<PathBuf>),
    AddFiles,
    FilesPicked(Vec<PathBuf>),
    AddGroup,
    Rename(usize),
    Remove,
    Select(Selected),
    Toggle(usize),
    OpenFile(PathBuf),
}

pub fn load(path: &Path) -> Result<Data, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !value.is_object() {
        return Err("Il progetto deve contenere un oggetto JSON".to_string());
    }
    let mut data: Data = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let base = path.parent().unwrap_or(Path::new("."));
    for group in &mut data.groups {
        group.files.retain(|file| !file.as_os_str().is_empty());
        for file in &mut group.files {
            if file.is_relative() {
                *file = base.join(&*file);
            }
        }
    }
    Ok(data)
}

pub fn save(path: &Path, data: &Data) -> Result<(), String> {
    let base = path.parent().unwrap_or(Path::new("."));
    let mut stored = data.clone();
    for group in &mut stored.groups {
        for file in &mut group.files {
            if let Ok(relative) = file.strip_prefix(base) {
                *file = relative.to_path_buf();
            }
        }
    }
    let json = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn dialog(title: &str) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter("Progetto NotePadPQ", &["npqproj"])
        .add_filter("Tutti i file", &["*"])
}

fn prompt(state: &mut State, title: &str, value: String, kind: PromptKind) -> Task<Msg> {
    state.prompt = Some(Prompt {
        title: title.to_string(),
        hint: String::new(),
        value,
        kind,
    });
    state.set_editor_keyboard(false);
    operation::focus(PROMPT_INPUT)
}

/// Esegue l'azione che sostituisce il progetto, senza altre domande.
pub fn proceed(state: &mut State, next: Next) -> Task<Msg> {
    match next {
        Next::New => prompt(
            state,
            "Nome del progetto:",
            String::new(),
            PromptKind::ProjectNew,
        ),
        Next::Open => Task::perform(
            async {
                dialog("Apri progetto")
                    .pick_file()
                    .await
                    .map(|file| file.path().to_path_buf())
            },
            |path| Msg::Project(Edit::Opened(path)),
        ),
    }
}

/// Risposta a «Il progetto ha modifiche non salvate. Salvare?».
pub fn confirm(state: &mut State, next: Next, save_first: bool) -> Task<Msg> {
    state.set_editor_keyboard(true);
    if !save_first {
        return proceed(state, next);
    }
    state.project.pending = Some(next);
    update(state, Edit::Save)
}

fn write(state: &mut State, path: PathBuf) -> Task<Msg> {
    match save(&path, &state.project.data) {
        Ok(()) => {
            state.status = format!("Progetto salvato: {}", path.display());
            state.project.path = Some(path);
            state.project.dirty = false;
            // L'elenco piatto di prima ora vive nel file di progetto.
            if !state.settings.project_files_persisted().is_empty() {
                state.settings.set_project_files_persisted(&[]);
            }
            if let Some(next) = state.project.pending.take() {
                return proceed(state, next);
            }
        }
        Err(error) => {
            state.project.pending = None;
            state.info = Some(("Errore".into(), format!("Impossibile salvare:\n{error}")));
        }
    }
    Task::none()
}

pub fn set_name(state: &mut State, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    state.project = Project {
        data: Data {
            name: name.to_string(),
            groups: Vec::new(),
        },
        dirty: true,
        ..Project::default()
    };
}

pub fn add_group(state: &mut State, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    if state.project.data.name.is_empty() {
        state.project.data.name = "Progetto".to_string();
    }
    state.project.data.groups.push(Group {
        name: name.to_string(),
        files: Vec::new(),
    });
    state.project.dirty = true;
}

/// I nomi dei gruppi restano unici.
pub fn rename_group(state: &mut State, index: usize, name: &str) {
    let name = name.trim();
    let groups = &mut state.project.data.groups;
    if name.is_empty() || groups.iter().any(|group| group.name == name) {
        return;
    }
    if let Some(group) = groups.get_mut(index) {
        group.name = name.to_string();
        state.project.dirty = true;
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    state.popup_menu = None;
    match edit {
        Edit::Replace(next) => {
            if !state.project.dirty {
                return proceed(state, next);
            }
            let tag = if next == Next::New { "new" } else { "open" };
            state.chooser = Some(Chooser {
                title: "Il progetto ha modifiche non salvate. Salvare?".to_string(),
                items: vec!["Salva".to_string(), "Non salvare".to_string()],
                kind: ChooserKind::ProjectUnsaved,
                data: vec![tag.to_string()],
            });
            state.set_editor_keyboard(false);
        }
        Edit::Opened(Some(path)) => match load(&path) {
            Ok(data) => {
                state.project = Project {
                    data,
                    path: Some(path),
                    ..Project::default()
                };
            }
            Err(error) => {
                state.info = Some((
                    "Errore".into(),
                    format!("Impossibile aprire il progetto:\n{error}"),
                ));
            }
        },
        Edit::Opened(None) => {}
        Edit::Save => {
            if let Some(path) = state.project.path.clone() {
                return write(state, path);
            }
            return Task::perform(
                async {
                    dialog("Salva progetto")
                        .save_file()
                        .await
                        .map(|file| file.path().to_path_buf())
                },
                |path| Msg::Project(Edit::Saved(path)),
            );
        }
        Edit::Saved(Some(path)) => return write(state, path.with_extension("npqproj")),
        Edit::Saved(None) => state.project.pending = None,
        Edit::AddFiles => {
            if state.project.data.groups.is_empty() {
                state.info = Some((
                    "Aggiungi file".into(),
                    "Crea prima un gruppo con il pulsante '+Gruppo'.".into(),
                ));
                return Task::none();
            }
            return Task::perform(open_dialog(), |paths| {
                Msg::Project(Edit::FilesPicked(paths))
            });
        }
        Edit::FilesPicked(paths) => {
            // Nel gruppo scelto, altrimenti nel primo.
            let index = state.project.selected.map_or(0, |(group, _)| group);
            if let Some(group) = state.project.data.groups.get_mut(index) {
                for path in paths {
                    if !group.files.contains(&path) {
                        group.files.push(path);
                        state.project.dirty = true;
                    }
                }
                state.project.closed.remove(&index);
            }
        }
        Edit::AddGroup => {
            return prompt(
                state,
                "Nome del gruppo:",
                String::new(),
                PromptKind::ProjectGroup,
            );
        }
        Edit::Rename(index) => {
            if let Some(group) = state.project.data.groups.get(index) {
                let name = group.name.clone();
                return prompt(
                    state,
                    "Rinomina gruppo",
                    name,
                    PromptKind::ProjectRename(index),
                );
            }
        }
        Edit::Remove => {
            let groups = &mut state.project.data.groups;
            match state.project.selected.take() {
                Some((group, Some(file)))
                    if groups.get(group).is_some_and(|g| file < g.files.len()) =>
                {
                    groups[group].files.remove(file);
                    state.project.dirty = true;
                }
                Some((group, None)) if group < groups.len() => {
                    groups.remove(group);
                    state.project.closed.clear();
                    state.project.dirty = true;
                }
                _ => {}
            }
        }
        Edit::Select(selected) => state.project.selected = Some(selected),
        Edit::Toggle(index) => {
            if !state.project.closed.remove(&index) {
                state.project.closed.insert(index);
            }
            state.project.selected = Some((index, None));
        }
        Edit::OpenFile(path) => state.open_project_file(path),
    }
    state.set_editor_keyboard(true);
    Task::none()
}

fn menu(selected: Option<Selected>, file: Option<&Path>) -> Vec<PopupItem> {
    let item = |label: &str, edit: Edit| PopupItem::Item(label.to_string(), Msg::Project(edit));
    let mut items = Vec::new();
    if let Some(file) = file {
        items.push(item("Apri file", Edit::OpenFile(file.to_path_buf())));
        items.push(PopupItem::Sep);
    }
    if let Some((group, file)) = selected {
        if file.is_none() {
            items.push(item("Rinomina gruppo…", Edit::Rename(group)));
        }
        items.push(item("Rimuovi", Edit::Remove));
        items.push(PopupItem::Sep);
    }
    items.push(item("Aggiungi file…", Edit::AddFiles));
    items.push(item("Aggiungi gruppo…", Edit::AddGroup));
    items
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let button = |label: &str, edit: Edit| dynamic_button(c, label, Msg::Project(edit));
    let toolbar = column![
        row![
            button("Nuovo", Edit::Replace(Next::New)),
            button("Apri", Edit::Replace(Next::Open)),
            button("Salva", Edit::Save),
        ]
        .spacing(2),
        row![
            button("+File", Edit::AddFiles),
            button("+Gruppo", Edit::AddGroup),
            button("Rimuovi", Edit::Remove),
        ]
        .spacing(2),
    ]
    .spacing(2)
    .padding(2);
    let project = &state.project;
    let name = if project.data.name.is_empty() {
        "(nessun progetto)"
    } else {
        &project.data.name
    };
    let title = container(text(name.to_string()).size(12).font(Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }))
    .center_x(Length::Fill)
    .padding(2);

    let line = |content: String,
                depth: f32,
                selected: Selected,
                press: Edit,
                double: Edit,
                file: Option<&Path>|
     -> Element<'_, Msg> {
        let active = project.selected == Some(selected);
        mouse_area(
            container(text(content).size(12))
                .width(Length::Fill)
                .padding(Padding {
                    left: 8.0 + depth,
                    ..Padding::from([3.0, 8.0])
                })
                .style(move |_| container::Style {
                    background: active.then_some(Background::Color(c.panel_alt)),
                    ..Default::default()
                }),
        )
        .on_press(Msg::Project(press))
        .on_double_click(Msg::Project(double))
        .on_right_press(Msg::PopupOpen(menu(Some(selected), file)))
        .into()
    };
    let mut list = column![].spacing(0);
    for (index, group) in project.data.groups.iter().enumerate() {
        let closed = project.closed.contains(&index);
        let chevron = if closed { "▸" } else { "▾" };
        list = list.push(line(
            format!("{chevron} {}", group.name),
            0.0,
            (index, None),
            Edit::Toggle(index),
            Edit::Rename(index),
            None,
        ));
        if closed {
            continue;
        }
        for (number, file) in group.files.iter().enumerate() {
            let name = file.file_name().map_or_else(
                || file.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            list = list.push(line(
                name,
                18.0,
                (index, Some(number)),
                Edit::Select((index, Some(number))),
                Edit::OpenFile(file.clone()),
                Some(file),
            ));
        }
    }
    column![
        toolbar,
        title,
        mouse_area(scrollable(list).height(Length::Fill))
            .on_right_press(Msg::PopupOpen(menu(None, None))),
    ]
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npqproj_stores_relative_paths_and_reads_them_back() {
        let dir = std::env::temp_dir().join(format!("oxipad-prj-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.npqproj");
        let data = Data {
            name: "Demo".into(),
            groups: vec![Group {
                name: "Sorgenti".into(),
                files: vec![dir.join("src/a.py"), PathBuf::from("/altrove/b.py")],
            }],
        };
        save(&file, &data).unwrap();
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.contains("\"src/a.py\""), "{written}");
        assert_eq!(load(&file).unwrap(), data);
        std::fs::write(&file, "[]").unwrap();
        assert!(load(&file).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
