//! Cronologia locale come `ui/local_history_dialog.py` e gli snapshot di
//! upstream: una copia datata a ogni salvataggio (se l'autobackup è
//! attivo), elenco con anteprima e ripristino. Nomi dei file identici a
//! upstream, quindi la cartella è condivisibile.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iced::widget::{column, row};
use sha2::Digest;

use super::*;

const PREVIEW_MAX_CHARS: usize = 200_000;

#[derive(Debug)]
pub struct History {
    tab: TabId,
    source: PathBuf,
    /// Più recenti prima.
    snapshots: Vec<(PathBuf, String, u64)>,
    selected: usize,
    preview: String,
    /// Si aspetta il «sì» al ripristino.
    confirm: bool,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Select(usize),
    Restore,
    Confirm,
    Cancel,
    Close,
}

pub fn directory(state: &State) -> PathBuf {
    let configured = state.settings.autobackup_dir();
    if configured.is_empty() {
        paths::data_dir().join("autobackup")
    } else {
        PathBuf::from(configured)
    }
}

/// Il percorso intero: nomi uguali in cartelle diverse restano distinti.
fn source_id(path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let digest = sha2::Sha256::digest(full.to_string_lossy().as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// Snapshot di un sorgente, più recenti prima.
fn list(directory: &Path, id: &str) -> Vec<PathBuf> {
    let marker = format!(".{id}.");
    all(directory)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains(&marker))
        })
        .collect()
}

fn all(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.contains(".autobackup") && name.ends_with(".bak")
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    // A parità di orario decide il nome, che contiene i microsecondi.
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, path)| path).collect()
}

/// Scrive una copia datata e sfoltisce. Uguale all'ultima: non si ripete.
pub fn write(
    directory: &Path,
    source: &Path,
    bytes: &[u8],
    per_file: usize,
    total: usize,
) -> std::io::Result<()> {
    let id = source_id(source);
    if list(directory, &id)
        .first()
        .is_some_and(|last| std::fs::read(last).is_ok_and(|old| old == bytes))
    {
        return Ok(());
    }
    std::fs::create_dir_all(directory)?;
    let stem = source
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let suffix = source
        .extension()
        .map_or_else(String::new, |s| format!(".{}", s.to_string_lossy()));
    let now = chrono::Local::now();
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let name = format!(
        "{stem}.{id}.{}.{unique:x}.autobackup{suffix}.bak",
        now.format("%Y%m%d_%H%M%S_%6f")
    );
    let target = directory.join(&name);
    let temp = directory.join(format!("{name}.tmp"));
    {
        use std::io::Write as _;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        if let Err(error) = file.write_all(bytes) {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
    }
    if let Err(error) = std::fs::rename(&temp, &target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    let per_file = per_file.max(1);
    for stale in list(directory, &id).iter().skip(per_file) {
        let _ = std::fs::remove_file(stale);
    }
    for stale in all(directory).iter().skip(total.max(per_file)) {
        let _ = std::fs::remove_file(stale);
    }
    Ok(())
}

/// Data e ora dal nome, altrimenti il nome.
fn label(path: &Path) -> String {
    static STAMP: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(\d{4})(\d\d)(\d\d)_(\d\d)(\d\d)(\d\d)_\d+").expect("pattern fisso")
    });
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    match STAMP.captures(&name) {
        Some(c) => format!(
            "{}-{}-{} {}:{}:{}",
            &c[1], &c[2], &c[3], &c[4], &c[5], &c[6]
        ),
        None => name,
    }
}

/// Copia dopo un salvataggio o dal battito dell'autobackup.
pub fn snapshot(state: &mut State, source: &Path, bytes: &[u8]) {
    if !state.settings.autobackup_enabled() {
        return;
    }
    let written = write(
        &directory(state),
        source,
        bytes,
        state.settings.autobackup_max_per_file(),
        state.settings.autobackup_max_total(),
    );
    if let Err(error) = written {
        state.status = format!("Backup automatico di {}: {error}", source.display());
    }
}

fn preview(path: &Path) -> String {
    let read = std::fs::File::open(path).and_then(|file| {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        file.take((PREVIEW_MAX_CHARS as u64).saturating_mul(4))
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    match read {
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .chars()
            .take(PREVIEW_MAX_CHARS)
            .collect(),
        Err(error) => error.to_string(),
    }
}

fn open(state: &mut State) {
    let (Some(tab), Some(source)) = (state.active(), active_path(state)) else {
        state.status = "Nessun file di cui mostrare la cronologia.".to_string();
        return;
    };
    let snapshots: Vec<(PathBuf, String, u64)> = list(&directory(state), &source_id(&source))
        .into_iter()
        .map(|path| {
            let kb = std::fs::metadata(&path).map_or(0, |m| (m.len() / 1024).max(1));
            let label = label(&path);
            (path, label, kb)
        })
        .collect();
    let preview = snapshots.first().map_or_else(
        || {
            "Nessuno snapshot ancora. Abilita il backup automatico (Impostazioni → File) — \
             ogni salvataggio ne crea uno."
                .to_string()
        },
        |(path, _, _)| preview(path),
    );
    state.history = Some(History {
        tab,
        source,
        snapshots,
        selected: 0,
        preview,
        confirm: false,
    });
    state.set_editor_keyboard(false);
}

fn restore(state: &mut State) {
    let Some(history) = state.history.take() else {
        return;
    };
    state.set_editor_keyboard(true);
    let Some((snapshot, when, _)) = history.snapshots.get(history.selected) else {
        return;
    };
    let restored = std::fs::read(snapshot).and_then(|bytes| {
        // Il contenuto di adesso resta, come promette la conferma.
        let current = std::fs::read(&history.source)?;
        write(
            &directory(state),
            &history.source,
            &current,
            state.settings.autobackup_max_per_file(),
            state.settings.autobackup_max_total(),
        )?;
        crate::write_atomic(&history.source, &bytes)
    });
    match restored {
        Ok(()) => {
            state.reload_tab(history.tab, &history.source);
            state.status = format!("Ripristinato lo snapshot del {when}");
        }
        Err(error) => state.info = Some(("Ripristina snapshot".into(), error.to_string())),
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open => open(state),
        Edit::Select(index) => {
            if let Some(history) = &mut state.history
                && let Some((path, _, _)) = history.snapshots.get(index)
            {
                history.preview = preview(path);
                history.selected = index;
                history.confirm = false;
            }
        }
        Edit::Restore => {
            if let Some(history) = &mut state.history {
                history.confirm = !history.snapshots.is_empty();
            }
        }
        Edit::Confirm => restore(state),
        Edit::Cancel => {
            if let Some(history) = &mut state.history {
                history.confirm = false;
            }
        }
        Edit::Close => {
            state.history = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(history) = &state.history else {
        return Space::new().into();
    };
    let send = Msg::History;
    let name = history
        .source
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut list = column![];
    for (index, (_, when, kb)) in history.snapshots.iter().enumerate() {
        let selected = index == history.selected;
        list = list.push(
            mouse_area(
                container(text(format!("{when}  ({kb} KB)")).size(12).color(c.text))
                    .width(Length::Fill)
                    .padding(Padding::from([3.0, 8.0]))
                    .style(move |_| container::Style {
                        background: selected.then_some(Background::Color(c.panel_alt)),
                        ..Default::default()
                    }),
            )
            .on_press(send(Edit::Select(index))),
        );
    }
    let body = row![
        scrollable(list)
            .width(Length::FillPortion(1))
            .height(Length::Fill),
        scrollable(
            text(history.preview.clone())
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text)
        )
        .width(Length::FillPortion(2))
        .height(Length::Fill),
    ]
    .spacing(8);
    let buttons = if history.confirm {
        let when = history
            .snapshots
            .get(history.selected)
            .map_or("", |(_, when, _)| when.as_str());
        row![
            text(format!(
                "Sostituire {name} con lo snapshot del {when}? \
                 Il contenuto corrente sarà conservato come nuovo snapshot."
            ))
            .size(12)
            .color(c.text)
            .width(Length::Fill),
            settings_button(c, "Sì", send(Edit::Confirm)),
            settings_button(c, "No", send(Edit::Cancel)),
        ]
    } else {
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "Ripristina questo snapshot", send(Edit::Restore)),
            settings_button(c, "Chiudi", send(Edit::Close)),
        ]
    }
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let panel = container(
        column![
            text("Cronologia locale").size(14).color(c.text),
            text(format!("Snapshot di: {name}")).size(12).color(c.text),
            body,
            buttons,
        ]
        .spacing(8),
    )
    .width(Length::Fixed(820.0))
    .height(Length::Fixed(520.0))
    .padding(16)
    .style(move |_| overlay_style(c, dark));
    container(panel)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_are_dated_deduplicated_and_pruned() {
        let dir = std::env::temp_dir().join(format!("oxipad-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let source = dir.join("a.txt");
        let other = dir.join("b.txt");
        for text in ["1", "1", "2", "3"] {
            write(&dir.join("h"), &source, text.as_bytes(), 2, 10).unwrap();
        }
        write(&dir.join("h"), &other, b"x", 2, 10).unwrap();
        let kept = list(&dir.join("h"), &source_id(&source));
        let texts: Vec<_> = kept
            .iter()
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect();
        assert_eq!(texts, ["3", "2"]);
        assert_eq!(label(&kept[0]).len(), "2026-01-01 00:00:00".len());
        assert_eq!(all(&dir.join("h")).len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
