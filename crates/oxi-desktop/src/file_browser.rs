//! Pannello «File browser» come `ui/file_browser.py` dell'upstream: percorso,
//! Home, scegli cartella, cartella superiore, segui il file attivo, albero
//! con i soli nomi e menu contestuale.

use std::path::{Path, PathBuf};

use iced::widget::{column, row};

use super::*;

/// Messaggio di conferma prima di buttare un elemento.
fn confirm(path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let question = if path.is_dir() {
        format!("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?")
    } else {
        format!("Spostare il file '{name}' nel cestino?")
    };
    format!("{question}\n\nPotrà essere ripristinato dal cestino.")
}

/// Chiede conferma: l'eliminazione avviene solo dalla scelta nel dialogo.
pub fn ask_delete(state: &mut State, path: &Path) {
    state.popup_menu = None;
    state.chooser = Some(Chooser {
        title: confirm(path),
        items: vec!["Sposta nel cestino".to_string()],
        kind: ChooserKind::DeleteFile,
        data: vec![path.to_string_lossy().into_owned()],
    });
    state.set_editor_keyboard(false);
}

pub fn delete(state: &mut State, path: &Path) {
    state.status = match trash::delete(path) {
        Ok(()) => format!("Spostato nel cestino: {}", path.display()),
        Err(error) => format!("Errore eliminazione: {error}"),
    };
    state.refresh_file_browser();
    state.refresh_project_includes();
}

/// Cambio di cartella voluto dall'utente: smette di seguire il file attivo.
pub fn set_root(state: &mut State, root: PathBuf) {
    state.popup_menu = None;
    state.file_browser_input.clear();
    if state.settings.follow_active_file() {
        state.settings.set_follow_active_file(false);
    }
    state.file_browser_root = root;
    state.expanded_dirs.clear();
    state.refresh_file_browser();
    state.refresh_project_includes();
    state.status = format!("Radice: {}", state.file_browser_root.display());
}

pub fn choose(state: &State) -> Task<Msg> {
    let start = state.file_browser_root.clone();
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title("Scegli cartella")
                .set_directory(start)
                .pick_folder()
                .await
                .map(|folder| folder.path().to_path_buf())
        },
        Msg::FileBrowserChosen,
    )
}

pub fn toggle_follow(state: &mut State) {
    let follow = !state.settings.follow_active_file();
    state.settings.set_follow_active_file(follow);
    if follow {
        state.sync_file_browser_root();
        state.refresh_file_browser();
    }
}

fn folder_of(state: &State, path: &Path) -> PathBuf {
    if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()
            .map_or_else(|| state.file_browser_root.clone(), Path::to_path_buf)
    }
}

/// Menu contestuale su una voce (`None`: sullo sfondo).
fn menu(state: &State, path: Option<&Path>) -> Vec<PopupItem> {
    let item = |label: &str, message: Msg| PopupItem::Item(label.to_string(), message);
    let folder = path.map_or_else(|| state.file_browser_root.clone(), |p| folder_of(state, p));
    let mut items = Vec::new();
    if let Some(path) = path.filter(|path| path.is_file()) {
        items.push(item("Apri", Msg::FileBrowserOpen(path.to_path_buf())));
        items.push(PopupItem::Sep);
    }
    items.push(item("Nuovo file…", Msg::FileBrowserNewFile(folder.clone())));
    items.push(item(
        "Nuova cartella…",
        Msg::FileBrowserNewFolder(folder.clone()),
    ));
    if let Some(path) = path {
        items.push(PopupItem::Sep);
        items.push(item(
            "Rinomina…",
            Msg::FileBrowserRename(path.to_path_buf()),
        ));
        items.push(item("Elimina", Msg::FileBrowserDelete(path.to_path_buf())));
        items.push(PopupItem::Sep);
        items.push(item(
            "Imposta come cartella radice",
            Msg::FileBrowserSetRoot(folder.clone()),
        ));
    }
    items.push(item(
        "Mostra nel file manager",
        Msg::OpenExternalUrl(format!("file://{}", folder.display())),
    ));
    items
}

fn tool<'a>(
    c: Chrome,
    label: &'static str,
    tip: &'static str,
    active: bool,
    message: Msg,
) -> Element<'a, Msg> {
    iced::widget::tooltip(
        mouse_area(
            container(text(label).size(13))
                .padding(Padding::from([3.0, 5.0]))
                .style(move |_| container::Style {
                    background: active.then_some(Background::Color(c.panel_alt)),
                    border: iced::Border {
                        color: c.border,
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                }),
        )
        .on_press(message),
        menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let active = active_path(state);
    let root = if state.file_browser_input.is_empty() {
        state.file_browser_root.display().to_string()
    } else {
        state.file_browser_input.clone()
    };
    let bar = row![
        text_input("", &root)
            .style(qt_line_edit_style(c))
            .size(11)
            .padding(Padding::from([3.0, 6.0]))
            .on_input(Msg::FileBrowserPathInput)
            .on_submit(Msg::FileBrowserPathSubmit),
        tool(c, "🏠", "Cartella home", false, Msg::FileBrowserHome),
        tool(c, "📂", "Scegli cartella", false, Msg::FileBrowserChoose),
        tool(c, "⬆", "Cartella superiore", false, Msg::FileBrowserUp),
        tool(
            c,
            "📍",
            "Segui il file attivo: imposta la radice alla cartella del documento",
            state.settings.follow_active_file(),
            Msg::FileBrowserFollow,
        ),
    ]
    .spacing(2)
    .padding(2)
    .align_y(iced::Alignment::Center);
    let header = mouse_area(
        container(
            text(if state.file_browser_descending {
                "Nome ▼"
            } else {
                "Nome ▲"
            })
            .size(11),
        )
        .width(Length::Fill)
        .padding(Padding::from([3.0, 8.0]))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.panel_alt)),
            ..Default::default()
        }),
    )
    .on_press(Msg::FileBrowserSort);

    let mut list = column![].spacing(0);
    for entry in &state.file_browser_entries {
        let expanded = entry.is_dir && state.expanded_dirs.contains(&entry.path);
        let included = entry
            .canonical
            .as_ref()
            .is_some_and(|path| state.project_includes.contains(path));
        let selected =
            state.file_browser_selected.as_ref().or(active.as_ref()) == Some(&entry.path);
        let chevron = match (entry.is_dir, expanded) {
            (true, true) => "▾",
            (true, false) => "▸",
            _ => " ",
        };
        let icon = if entry.is_dir {
            "folder-open"
        } else if included {
            "file-text"
        } else {
            "file"
        };
        let mut line = row![text(chevron).size(11).width(Length::Fixed(10.0))]
            .spacing(4)
            .align_y(iced::Alignment::Center);
        if let Some(icon) = icons::view(icon, 14.0, c.text_dim) {
            line = line.push(icon);
        }
        line = line.push(text(entry.name.clone()).size(12));
        let item = mouse_area(
            container(line)
                .width(Length::Fill)
                .padding(Padding {
                    left: 6.0 + entry.depth as f32 * 16.0,
                    ..Padding::from([3.0, 6.0])
                })
                .style(move |_| container::Style {
                    background: (selected || included).then_some(Background::Color(c.panel_alt)),
                    ..Default::default()
                }),
        )
        .on_press(if entry.is_dir {
            Msg::FileBrowserToggle(entry.path.clone())
        } else {
            Msg::FileBrowserSelect(entry.path.clone())
        })
        .on_double_click(if entry.is_dir {
            Msg::FileBrowserToggle(entry.path.clone())
        } else {
            Msg::FileBrowserOpen(entry.path.clone())
        })
        .on_right_press(Msg::PopupOpen(menu(state, Some(&entry.path))));
        list = list.push(item);
    }

    column![
        bar,
        header,
        mouse_area(scrollable(list).height(Length::Fill))
            .on_right_press(Msg::PopupOpen(menu(state, None))),
    ]
    .height(Length::Fill)
    .into()
}
