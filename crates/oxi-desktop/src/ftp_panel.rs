//! Navigatore FTP/SFTP/SMB (P-07), come `plugins/ftp_browser_plugin.py`:
//! dock con i profili (＋ ✎ ✕), «Connetti» / «Disconnetti», percorso con
//! «↑» e «⟳», elenco Nome / Dimensione / Data; doppio clic entra nella
//! cartella o apre il file in una scheda, e Ctrl+S su quella scheda lo
//! ricarica sul server; tasto destro: Apri, Rinomina, Elimina, Nuovo file,
//! Nuova cartella. Il FTP semplice va consentito nel profilo (credenziali
//! in chiaro). SMB monta la share e la apre nel pannello File.
//!
//! Meglio di upstream: SFTP in Rust puro con controllo della chiave del
//! server (TOFU: se cambia la connessione è rifiutata; upstream accettava
//! qualunque chiave), FTPS verificato con le radici web, MLSD quando c'è;
//! SMB con `gio mount` (GVFS, senza sudo né password sulla riga di
//! comando come `mount.cifs`); la password si può ricordare nel file
//! segreti (0600) invece di richiederla a ogni connessione; ogni
//! operazione gira in un thread e i download si possono annullare.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use iced::widget::{column, row};
use oxi_remote::{Connection, Entry, Profile, Protocol};

use super::*;

pub const DOCK: usize = 11;
pub const DOCK_WIDTH: u16 = 360;
const NAME_INPUT: &str = "oxipad-ftp-name";
/// Primo campo del dialogo profilo: riceve il focus all'apertura.
const PROFILE_NAME_INPUT: &str = "oxipad-ftp-profile-name";

/// File remoto aperto in una scheda.
#[derive(Debug, Clone)]
pub struct RemoteFile {
    pub profile: Profile,
    pub path: String,
}

impl RemoteFile {
    pub fn name(&self) -> String {
        self.path
            .rsplit('/')
            .next()
            .unwrap_or(&self.path)
            .to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    Rename,
    NewFile,
    NewFolder,
}

#[derive(Debug, Default)]
pub struct Ftp {
    pub profiles: Vec<Profile>,
    pub selected: Option<usize>,
    pub password: String,
    pub remember: bool,
    conn: Arc<Mutex<Option<Connection>>>,
    pub connected: Option<Profile>,
    pub dir: String,
    pub entries: Vec<Entry>,
    pub selected_entry: Option<usize>,
    pub busy: bool,
    cancel: Arc<AtomicBool>,
    pub status: String,
    pub naming: Option<(Naming, String)>,
    pub confirm_delete: Option<usize>,
    loaded: bool,
}

#[derive(Debug, Clone)]
pub struct ProfileUi {
    pub index: Option<usize>,
    pub profile: Profile,
    pub port: String,
    pub password: String,
    pub error: String,
}

#[derive(Debug, Clone)]
pub enum Done {
    Connected(Result<String, String>),
    Listed(String, Result<Vec<Entry>, String>),
    Downloaded(String, Result<Vec<u8>, String>),
    Uploaded(TabId, String, Result<(), String>),
    Changed(String, Result<(), String>),
    Mounted(Result<PathBuf, String>),
}

#[derive(Debug, Clone)]
pub enum Edit {
    Pick(ProfileChoice),
    Password(String),
    Remember(bool),
    Connect,
    Disconnect,
    Up,
    Refresh,
    Select(usize),
    Open(usize),
    Menu(usize),
    StartNaming(Naming),
    NameInput(String),
    NameSubmit,
    NameCancel,
    AskDelete(usize),
    Delete,
    DeleteCancel,
    Cancel,
    Done(Done),
    ProfileNew,
    ProfileChange,
    ProfileDelete,
    Field(u8, String),
    Protocol(Protocol),
    Insecure(bool),
    ProfileOk,
    ProfileCancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileChoice(pub usize, pub String);

impl std::fmt::Display for ProfileChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

fn known_hosts(state: &State) -> PathBuf {
    state.settings.config_dir().map_or_else(
        || PathBuf::from("known_hosts"),
        |dir| dir.join("known_hosts"),
    )
}

fn ensure_loaded(state: &mut State) {
    if state.ftp.loaded {
        return;
    }
    state.ftp.loaded = true;
    let text = state.settings.get_string("ftp/profiles");
    state.ftp.profiles = serde_json::from_str(&text).unwrap_or_default();
    if !state.ftp.profiles.is_empty() {
        state.ftp.selected = Some(0);
        load_password(state);
    }
    if state.ftp.status.is_empty() {
        state.ftp.status = "Non connesso".into();
    }
}

fn save_profiles(state: &mut State) {
    let text = serde_json::to_string(&state.ftp.profiles).unwrap_or_else(|_| "[]".into());
    state.settings.set_string("ftp/profiles", &text);
}

fn passwords(state: &State) -> HashMap<String, String> {
    serde_json::from_str(&state.settings.secret("ftp/passwords")).unwrap_or_default()
}

fn store_password(state: &State, name: &str, password: Option<&str>) {
    let mut map = passwords(state);
    match password {
        Some(password) => map.insert(name.to_string(), password.to_string()),
        None => map.remove(name),
    };
    state.settings.set_secret(
        "ftp/passwords",
        &serde_json::to_string(&map).unwrap_or_default(),
    );
}

fn load_password(state: &mut State) {
    let Some(profile) = state.ftp.selected.and_then(|i| state.ftp.profiles.get(i)) else {
        return;
    };
    let saved = passwords(state).get(&profile.name).cloned();
    state.ftp.remember = saved.is_some();
    state.ftp.password = saved.unwrap_or_default();
}

pub fn toggle(state: &mut State) -> Task<Msg> {
    if state.panels.dock_open(DOCK) {
        state.panels.set_dock(DOCK, false);
        return Task::none();
    }
    ensure_loaded(state);
    open_dock(state, DOCK)
}

/// Lancia un'operazione sulla connessione in un thread.
fn work<T: Send + 'static>(
    state: &mut State,
    status: String,
    job: impl FnOnce(&mut Connection, &AtomicBool) -> T + Send + 'static,
    done: impl Fn(T) -> Done + Send + 'static,
) -> Task<Msg> {
    if state.ftp.busy {
        state.ftp.status = "Operazione FTP già in corso…".into();
        return Task::none();
    }
    state.ftp.busy = true;
    state.ftp.status = status;
    state.ftp.cancel.store(false, Ordering::Relaxed);
    let conn = state.ftp.conn.clone();
    let cancel = state.ftp.cancel.clone();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        // La connessione si prende dalla mutex e si rilascia subito: tenere
        // il lock durante la rete bloccava la UI (Disconnect) e non
        // permetteva di annullare l'operazione.
        let mut taken = conn.lock().ok().and_then(|mut slot| slot.take());
        let result = taken.as_mut().map(|connection| job(connection, &cancel));
        if let Some(connection) = taken {
            let mut connection = Some(connection);
            let restored = match conn.lock() {
                Ok(mut slot) if !cancel.load(Ordering::Relaxed) && slot.is_none() => {
                    *slot = connection.take();
                    true
                }
                _ => false,
            };
            if !restored && let Some(connection) = connection {
                connection.close();
            }
        }
        let _ = sender.send(result);
    });
    Task::perform(receiver, move |result| match result {
        Ok(Some(value)) => Msg::Ftp(Edit::Done(done(value))),
        _ => Msg::Ftp(Edit::Done(Done::Changed(
            String::new(),
            Err("Non connesso.".into()),
        ))),
    })
}

fn list(state: &mut State, path: String) -> Task<Msg> {
    let shown = path.clone();
    work(
        state,
        format!("Elenco {shown}…"),
        move |conn, _| (path.clone(), conn.list(&path)),
        |(path, result)| Done::Listed(path, result),
    )
}

fn human_size(size: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Data in ora locale, come il resto dell'interfaccia.
fn date(time: Option<std::time::SystemTime>) -> String {
    time.map(|time| {
        chrono::DateTime::<chrono::Local>::from(time)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    })
    .unwrap_or_default()
}

/// Ctrl+S su una scheda remota: ricarica il file sul server.
pub fn upload(state: &mut State, tab: TabId) -> Task<Msg> {
    let Some(remote) = state.remote_tabs.get(&tab).cloned() else {
        return Task::none();
    };
    if state.ftp.connected.as_ref() != Some(&remote.profile) {
        state.status = "Nessuna connessione FTP attiva.".into();
        return Task::none();
    }
    let Some(text) = state.documents.get(&tab).map(|e| e.text().to_string()) else {
        return Task::none();
    };
    let path = remote.path.clone();
    work(
        state,
        format!("Upload {path}…"),
        move |conn, _| (path.clone(), conn.write(&path, text.as_bytes())),
        move |(path, result)| Done::Uploaded(tab, path, result),
    )
}

fn open_remote(state: &mut State, path: String, bytes: Vec<u8>) {
    let Some(profile) = state.ftp.connected.clone() else {
        return;
    };
    // Una scheda già aperta per lo stesso file viene riattivata (solo se
    // esiste ancora: dopo la chiusura il file si riapre in una scheda nuova).
    let snapshot = state.model.snapshot();
    let existing = state.remote_tabs.iter().find_map(|(tab, r)| {
        (r.path == path && r.profile == profile && snapshot.tabs.iter().any(|open| open.id == *tab))
            .then_some(*tab)
    });
    if let Some(tab) = existing {
        state.model.apply(Command::ActivateTab(tab));
        return;
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
    };
    state.model.apply(Command::NewUntitled);
    state.insert_empty_tab();
    let Some(tab) = state.active() else {
        return;
    };
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    if let Some(editor) = state.documents.get_mut(&tab) {
        editor.insert(&text);
        editor.set_selection(Selection::caret(oxi_editor::ByteOffset(0)));
        editor.set_highlight_mode(HighlightMode::for_path(Path::new(&name)));
    }
    state.model.apply(Command::SetModified {
        tab,
        modified: false,
    });
    state.remote_tabs.insert(
        tab,
        RemoteFile {
            profile,
            path: path.clone(),
        },
    );
    state.ftp.status = format!("✓ Aperto: {path}");
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    ensure_loaded(state);
    match edit {
        Edit::Pick(ProfileChoice(index, _)) => {
            state.ftp.selected = Some(index);
            load_password(state);
        }
        Edit::Password(value) => state.ftp.password = value,
        Edit::Remember(on) => state.ftp.remember = on,
        Edit::Connect => {
            let Some(profile) = state
                .ftp
                .selected
                .and_then(|i| state.ftp.profiles.get(i))
                .cloned()
            else {
                state.ftp.status = "Seleziona un profilo.".into();
                return Task::none();
            };
            if state.ftp.busy {
                return Task::none();
            }
            let password = state.ftp.password.clone();
            store_password(
                state,
                &profile.name,
                state.ftp.remember.then_some(password.as_str()),
            );
            state.ftp.busy = true;
            state.ftp.status = format!("Connessione a {}…", profile.host);
            if profile.protocol == Protocol::Smb {
                let (sender, receiver) = futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = sender.send(oxi_remote::smb_mount(&profile, &password));
                });
                return Task::perform(receiver, |result| {
                    Msg::Ftp(Edit::Done(Done::Mounted(
                        result.unwrap_or_else(|_| Err("interrotto".into())),
                    )))
                });
            }
            let known = known_hosts(state);
            let conn = state.ftp.conn.clone();
            let cancel = state.ftp.cancel.clone();
            cancel.store(false, Ordering::Relaxed);
            if let Some(old) = conn.lock().expect("connessione").take() {
                old.close();
            }
            state.ftp.connected = Some(profile.clone());
            let (sender, receiver) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = Connection::connect(&profile, &password, &known).and_then(|c| {
                    let start = if profile.remote_dir.trim().is_empty() {
                        c.home.clone()
                    } else {
                        profile.remote_dir.trim().to_string()
                    };
                    let mut slot = conn.lock().map_err(|_| "connessione".to_string())?;
                    if cancel.load(Ordering::Relaxed) {
                        drop(slot);
                        c.close();
                        return Err("connessione annullata".to_string());
                    }
                    *slot = Some(c);
                    Ok(start)
                });
                let _ = sender.send(result);
            });
            return Task::perform(receiver, |result| {
                Msg::Ftp(Edit::Done(Done::Connected(
                    result.unwrap_or_else(|_| Err("interrotto".into())),
                )))
            });
        }
        Edit::Disconnect => {
            state.ftp.cancel.store(true, Ordering::Relaxed);
            let taken = state.ftp.conn.lock().expect("connessione").take();
            let ftp = &mut state.ftp;
            ftp.connected = None;
            ftp.entries.clear();
            ftp.dir.clear();
            ftp.busy = false;
            ftp.status = "Disconnesso".into();
            if let Some(conn) = taken {
                conn.close();
            }
        }
        Edit::Up => {
            if state.ftp.connected.is_some() {
                let parent = oxi_remote::parent(&state.ftp.dir);
                return list(state, parent);
            }
        }
        Edit::Refresh => {
            if state.ftp.connected.is_some() {
                let dir = state.ftp.dir.clone();
                return list(state, dir);
            }
        }
        Edit::Select(index) => state.ftp.selected_entry = Some(index),
        Edit::Open(index) => {
            let Some(entry) = state.ftp.entries.get(index).cloned() else {
                return Task::none();
            };
            let path = oxi_remote::join(&state.ftp.dir, &entry.name);
            if entry.is_dir {
                return list(state, path);
            }
            return work(
                state,
                format!("Download {path}…"),
                move |conn, cancel| (path.clone(), conn.read(&path, cancel)),
                |(path, result)| Done::Downloaded(path, result),
            );
        }
        Edit::Menu(index) => {
            state.ftp.selected_entry = Some(index);
            let mut items = vec![
                PopupItem::Item("Apri".into(), Msg::Ftp(Edit::Open(index))),
                PopupItem::Item(
                    "Rinomina".into(),
                    Msg::Ftp(Edit::StartNaming(Naming::Rename)),
                ),
                PopupItem::Item("Elimina".into(), Msg::Ftp(Edit::AskDelete(index))),
                PopupItem::Sep,
            ];
            items.push(PopupItem::Item(
                "Nuovo file".into(),
                Msg::Ftp(Edit::StartNaming(Naming::NewFile)),
            ));
            items.push(PopupItem::Item(
                "Nuova cartella".into(),
                Msg::Ftp(Edit::StartNaming(Naming::NewFolder)),
            ));
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::StartNaming(kind) => {
            if state.ftp.connected.is_none() {
                state.ftp.status = "Non connesso.".into();
                return Task::none();
            }
            let initial = match kind {
                Naming::Rename => state
                    .ftp
                    .selected_entry
                    .and_then(|i| state.ftp.entries.get(i))
                    .map(|e| e.name.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            state.ftp.naming = Some((kind, initial));
            state.set_editor_keyboard(false);
            return operation::focus(NAME_INPUT);
        }
        Edit::NameInput(value) => {
            if let Some((_, name)) = &mut state.ftp.naming {
                *name = value;
            }
        }
        Edit::NameCancel => {
            state.ftp.naming = None;
            state.set_editor_keyboard(true);
        }
        Edit::NameSubmit => {
            let Some((kind, name)) = state.ftp.naming.take() else {
                return Task::none();
            };
            state.set_editor_keyboard(true);
            let name = name.trim().to_string();
            if name.is_empty() || name.contains('/') {
                return Task::none();
            }
            let dir = state.ftp.dir.clone();
            let target = oxi_remote::join(&dir, &name);
            match kind {
                Naming::Rename => {
                    let Some(old) = state
                        .ftp
                        .selected_entry
                        .and_then(|i| state.ftp.entries.get(i))
                        .map(|e| oxi_remote::join(&dir, &e.name))
                    else {
                        return Task::none();
                    };
                    return work(
                        state,
                        format!("Rinomina {old}…"),
                        move |conn, _| conn.rename(&old, &target),
                        move |result| {
                            Done::Changed(
                                dir.clone(),
                                result.map_err(|e| format!("Rinomina fallita: {e}")),
                            )
                        },
                    );
                }
                Naming::NewFolder => {
                    return work(
                        state,
                        format!("Creazione {target}…"),
                        move |conn, _| conn.mkdir(&target),
                        move |result| {
                            Done::Changed(
                                dir.clone(),
                                result.map_err(|e| format!("Creazione fallita: {e}")),
                            )
                        },
                    );
                }
                Naming::NewFile => {
                    let path = target.clone();
                    return work(
                        state,
                        format!("Creazione {target}…"),
                        move |conn, _| (path.clone(), conn.write(&path, b"")),
                        |(path, result)| match result {
                            Ok(()) => Done::Downloaded(path, Ok(Vec::new())),
                            Err(e) => Done::Changed(
                                String::new(),
                                Err(format!("Creazione file fallita: {e}")),
                            ),
                        },
                    );
                }
            }
        }
        Edit::AskDelete(index) => state.ftp.confirm_delete = Some(index),
        Edit::DeleteCancel => state.ftp.confirm_delete = None,
        Edit::Delete => {
            let Some(entry) = state
                .ftp
                .confirm_delete
                .take()
                .and_then(|i| state.ftp.entries.get(i))
                .cloned()
            else {
                return Task::none();
            };
            let dir = state.ftp.dir.clone();
            let path = oxi_remote::join(&dir, &entry.name);
            return work(
                state,
                format!("Eliminazione {path}…"),
                move |conn, _| conn.remove(&path, entry.is_dir),
                move |result| {
                    Done::Changed(
                        dir.clone(),
                        result.map_err(|e| format!("Eliminazione fallita: {e}")),
                    )
                },
            );
        }
        Edit::Cancel => state.ftp.cancel.store(true, Ordering::Relaxed),
        Edit::Done(done) => return finished(state, done),
        Edit::ProfileNew => {
            state.ftp_profile = Some(ProfileUi {
                index: None,
                profile: Profile::default(),
                port: "21".into(),
                password: String::new(),
                error: String::new(),
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROFILE_NAME_INPUT);
        }
        Edit::ProfileChange => {
            let Some(index) = state.ftp.selected else {
                return Task::none();
            };
            let profile = state.ftp.profiles[index].clone();
            state.ftp_profile = Some(ProfileUi {
                index: Some(index),
                port: profile.port.to_string(),
                password: passwords(state)
                    .get(&profile.name)
                    .cloned()
                    .unwrap_or_default(),
                profile,
                error: String::new(),
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROFILE_NAME_INPUT);
        }
        Edit::ProfileDelete => {
            if let Some(index) = state.ftp.selected {
                let name = state.ftp.profiles.remove(index).name;
                store_password(state, &name, None);
                save_profiles(state);
                state.ftp.selected = (!state.ftp.profiles.is_empty()).then_some(0);
                load_password(state);
            }
        }
        Edit::Field(field, value) => {
            if let Some(ui) = &mut state.ftp_profile {
                let p = &mut ui.profile;
                match field {
                    0 => p.name = value,
                    1 => p.host = value,
                    2 => ui.port = value.chars().filter(char::is_ascii_digit).take(5).collect(),
                    3 => p.user = value,
                    4 => ui.password = value,
                    5 => p.remote_dir = value,
                    6 => p.domain = value,
                    _ => p.smb_share = value,
                }
            }
        }
        Edit::Protocol(protocol) => {
            if let Some(ui) = &mut state.ftp_profile {
                // La porta segue il protocollo se era quella predefinita.
                if ["21", "22", "445", ""].contains(&ui.port.as_str()) {
                    ui.port = protocol.default_port().to_string();
                }
                ui.profile.protocol = protocol;
            }
        }
        Edit::Insecure(on) => {
            if let Some(ui) = &mut state.ftp_profile {
                ui.profile.allow_insecure_ftp = on;
            }
        }
        Edit::ProfileOk => {
            let Some(ui) = &mut state.ftp_profile else {
                return Task::none();
            };
            if ui.profile.host.trim().is_empty() {
                ui.error = "Inserire l'host.".into();
                return Task::none();
            }
            if ui.profile.protocol == Protocol::Smb && ui.profile.smb_share.trim().is_empty() {
                ui.error = "Inserire il nome della share SMB.".into();
                return Task::none();
            }
            let mut ui = state.ftp_profile.take().expect("appena controllato");
            ui.profile.port = ui
                .port
                .parse()
                .unwrap_or(ui.profile.protocol.default_port());
            if ui.profile.name.trim().is_empty() {
                ui.profile.name = format!("{}@{}", ui.profile.user, ui.profile.host);
            }
            if let Some(old) = ui
                .index
                .and_then(|i| state.ftp.profiles.get(i))
                .map(|p| p.name.clone())
            {
                store_password(state, &old, None);
            }
            let index = match ui.index {
                Some(index) => {
                    state.ftp.profiles[index] = ui.profile.clone();
                    index
                }
                None => {
                    state.ftp.profiles.push(ui.profile.clone());
                    state.ftp.profiles.len() - 1
                }
            };
            if !ui.password.is_empty() {
                store_password(state, &ui.profile.name, Some(&ui.password));
            }
            save_profiles(state);
            state.ftp.selected = Some(index);
            load_password(state);
            state.set_editor_keyboard(true);
        }
        Edit::ProfileCancel => {
            state.ftp_profile = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

fn finished(state: &mut State, done: Done) -> Task<Msg> {
    state.ftp.busy = false;
    match done {
        Done::Connected(Ok(start)) => {
            let Some(profile) = state.ftp.connected.clone() else {
                state.ftp.status = "Connessione annullata".into();
                return Task::none();
            };
            state.ftp.status = format!(
                "✓ Connesso a {}@{}:{}",
                profile.user, profile.host, profile.port
            );
            return list(state, start);
        }
        Done::Connected(Err(error)) => {
            state.ftp.connected = None;
            state.ftp.status = format!("Errore connessione: {error}");
        }
        Done::Listed(path, Ok(entries)) => {
            state.ftp.status = format!("{} elementi in {path}", entries.len());
            state.ftp.dir = path;
            state.ftp.entries = entries;
            state.ftp.selected_entry = None;
        }
        Done::Listed(_, Err(error)) => {
            state.ftp.status = format!("Errore lettura directory: {error}")
        }
        Done::Downloaded(path, Ok(bytes)) => {
            open_remote(state, path, bytes);
            if state.ftp.entries.iter().all(|e| {
                oxi_remote::join(&state.ftp.dir, &e.name)
                    != state.ftp.status.trim_start_matches("✓ Aperto: ")
            }) {
                let dir = state.ftp.dir.clone();
                return list(state, dir);
            }
        }
        Done::Downloaded(_, Err(error)) => state.ftp.status = format!("Download fallito: {error}"),
        Done::Uploaded(tab, path, Ok(())) => {
            state.model.apply(Command::SetModified {
                tab,
                modified: false,
            });
            state.ftp.status = format!("✓ Caricato: {path}");
            state.status = format!("✓ Caricato: {path}");
            let dir = state.ftp.dir.clone();
            return list(state, dir);
        }
        Done::Uploaded(_, _, Err(error)) => {
            state.ftp.status = format!("Upload fallito: {error}");
            state.status.clone_from(&state.ftp.status);
        }
        Done::Changed(dir, Ok(())) => return list(state, dir),
        Done::Changed(_, Err(error)) => state.ftp.status = error,
        Done::Mounted(Ok(path)) => {
            state.ftp.status = format!("✓ Montata: {}", path.display());
            crate::file_browser::set_root(state, path);
            return open_dock(state, 0);
        }
        Done::Mounted(Err(error)) => {
            state.ftp.status = format!("Impossibile montare la share: {error}");
        }
    }
    Task::none()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let ftp = &state.ftp;
    let c = chrome(state);
    let small = |label: &str, message: Option<Msg>| -> Element<'_, Msg> {
        let mut b = iced::widget::button(text(label.to_string()).size(11))
            .padding(Padding::from([3.0, 7.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            b = b.on_press(message);
        }
        b.into()
    };
    let choices: Vec<ProfileChoice> = ftp
        .profiles
        .iter()
        .enumerate()
        .map(|(i, p)| ProfileChoice(i, format!("{} ({})", p.name, p.protocol)))
        .collect();
    let selected = ftp.selected.and_then(|i| choices.get(i).cloned());
    let connected = ftp.connected.is_some();
    let has_profile = selected.is_some();
    let top = row![
        iced::widget::pick_list(choices, selected, |p| Msg::Ftp(Edit::Pick(p)))
            .placeholder("— Nessun profilo —")
            .text_size(11)
            .width(Length::Fill),
        small("＋", Some(Msg::Ftp(Edit::ProfileNew))),
        small("✎", has_profile.then_some(Msg::Ftp(Edit::ProfileChange))),
        small(
            "✕",
            (has_profile && !connected).then_some(Msg::Ftp(Edit::ProfileDelete))
        ),
    ]
    .spacing(3)
    .align_y(iced::Alignment::Center);
    let connect = if connected {
        small("Disconnetti", Some(Msg::Ftp(Edit::Disconnect)))
    } else {
        small(
            "Connetti",
            (has_profile && !ftp.busy).then_some(Msg::Ftp(Edit::Connect)),
        )
    };
    let login = row![
        text_input("Password", &ftp.password)
            .secure(true)
            .on_input(|v| Msg::Ftp(Edit::Password(v)))
            .on_submit(Msg::Ftp(Edit::Connect))
            .size(11)
            .style(qt_line_edit_style(c)),
        iced::widget::checkbox(ftp.remember)
            .label(crate::i18n::tr("Ricorda"))
            .on_toggle(|on| Msg::Ftp(Edit::Remember(on)))
            .size(13)
            .text_size(11),
        connect,
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let path_row = row![
        text(if ftp.dir.is_empty() {
            "/".to_string()
        } else {
            ftp.dir.clone()
        })
        .size(11)
        .color(c.text)
        .width(Length::Fill),
        small("↑", connected.then_some(Msg::Ftp(Edit::Up))),
        small("⟳", connected.then_some(Msg::Ftp(Edit::Refresh))),
    ]
    .spacing(3)
    .align_y(iced::Alignment::Center);
    let header = row![
        text("Nome")
            .size(11)
            .color(c.text_dim)
            .width(Length::FillPortion(5)),
        text("Dimensione")
            .size(11)
            .color(c.text_dim)
            .width(Length::FillPortion(2)),
        text("Data")
            .size(11)
            .color(c.text_dim)
            .width(Length::FillPortion(3)),
    ]
    .padding(Padding::from([0.0, 4.0]));
    let mut rows = column![].spacing(0);
    for (index, entry) in ftp.entries.iter().enumerate() {
        let selected = ftp.selected_entry == Some(index);
        let name = if entry.is_dir {
            format!("▸ {}", entry.name)
        } else {
            entry.name.clone()
        };
        let line = container(
            row![
                text(name)
                    .size(12)
                    .color(c.text)
                    .width(Length::FillPortion(5)),
                text(if entry.is_dir {
                    String::new()
                } else {
                    human_size(entry.size)
                })
                .size(11)
                .color(c.text_dim)
                .width(Length::FillPortion(2)),
                text(date(entry.modified))
                    .size(11)
                    .color(c.text_dim)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(4),
        )
        .padding(Padding::from([2.0, 4.0]))
        .width(Length::Fill);
        let row = list_row_button_double(
            c,
            line,
            selected,
            Some(Color::from_rgba8(0x30, 0x8c, 0xc6, 0.3)),
            Msg::Ftp(Edit::Select(index)),
            Msg::Ftp(Edit::Open(index)),
        );
        rows = rows.push(mouse_area(row).on_right_press(Msg::Ftp(Edit::Menu(index))));
    }
    let list_area = mouse_area(
        container(scrollable(rows).height(Length::Fill))
            .height(Length::Fill)
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    )
    .on_right_press(Msg::PopupOpen(vec![
        PopupItem::Item(
            "Nuovo file".into(),
            Msg::Ftp(Edit::StartNaming(Naming::NewFile)),
        ),
        PopupItem::Item(
            "Nuova cartella".into(),
            Msg::Ftp(Edit::StartNaming(Naming::NewFolder)),
        ),
    ]));
    let mut body = column![top, login, path_row, header, list_area].spacing(5);
    if let Some((kind, name)) = &ftp.naming {
        let label = match kind {
            Naming::Rename => "Nuovo nome:",
            Naming::NewFile => "Nome file:",
            Naming::NewFolder => "Nome:",
        };
        body = body.push(
            row![
                text(label).size(11).color(c.text),
                text_input("", name)
                    .id(NAME_INPUT)
                    .on_input(|v| Msg::Ftp(Edit::NameInput(v)))
                    .on_submit(Msg::Ftp(Edit::NameSubmit))
                    .size(11)
                    .style(qt_line_edit_style(c)),
                small("OK", Some(Msg::Ftp(Edit::NameSubmit))),
                small("Annulla", Some(Msg::Ftp(Edit::NameCancel))),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
    }
    if let Some(entry) = ftp.confirm_delete.and_then(|i| ftp.entries.get(i)) {
        body = body.push(
            row![
                text(format!("Eliminare «{}» dal server?", entry.name))
                    .size(11)
                    .color(c.text)
                    .width(Length::Fill),
                small("Elimina", Some(Msg::Ftp(Edit::Delete))),
                small("Annulla", Some(Msg::Ftp(Edit::DeleteCancel))),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
    }
    let mut status = row![
        text(ftp.status.clone())
            .size(11)
            .color(c.text_dim)
            .width(Length::Fill)
    ];
    if ftp.busy {
        status = status.push(small("Annulla", Some(Msg::Ftp(Edit::Cancel))));
    }
    body = body.push(status);
    container(body).padding(6).height(Length::Fill).into()
}

pub fn profile_overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.ftp_profile else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let field = |label: &'static str, value: &str, index: u8, placeholder: &'static str| {
        let mut input = text_input(placeholder, value)
            .on_input(move |v| Msg::Ftp(Edit::Field(index, v)))
            .secure(index == 4)
            .size(12)
            .style(qt_line_edit_style(c));
        if index == 0 {
            input = input.id(PROFILE_NAME_INPUT);
        }
        row![
            text(label)
                .size(12)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            input,
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center)
    };
    let p = &ui.profile;
    let mut form = column![
        text("Profilo connessione").size(18).color(c.text),
        field("Nome profilo:", &p.name, 0, ""),
        field("Host:", &p.host, 1, "server.example.org"),
        field("Porta:", &ui.port, 2, ""),
        field("Utente:", &p.user, 3, ""),
        field(
            "Password:",
            &ui.password,
            4,
            "facoltativa: salvata nel file segreti"
        ),
        row![
            text("Protocollo:")
                .size(12)
                .color(c.text)
                .width(Length::Fixed(150.0)),
            iced::widget::pick_list(Protocol::ALL, Some(p.protocol), |v| Msg::Ftp(
                Edit::Protocol(v)
            ))
            .text_size(12),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        field("Directory remota:", &p.remote_dir, 5, "/"),
    ]
    .spacing(8);
    if p.protocol == Protocol::Smb {
        form = form
            .push(field(
                "Dominio/Workgroup:",
                &p.domain,
                6,
                "WORKGROUP  oppure  DOMINIO.LOCAL",
            ))
            .push(field(
                "Share SMB:",
                &p.smb_share,
                7,
                "es. documents  oppure  homes",
            ));
    }
    if p.protocol == Protocol::Ftp {
        form = form.push(
            iced::widget::checkbox(p.allow_insecure_ftp)
                .label(crate::i18n::tr(
                    "Consenti FTP non sicuro (credenziali e file in chiaro)",
                ))
                .on_toggle(|on| Msg::Ftp(Edit::Insecure(on)))
                .size(14)
                .text_size(12),
        );
    }
    if !ui.error.is_empty() {
        form = form.push(
            text(ui.error.clone())
                .size(12)
                .color(Color::from_rgb8(0xe0, 0x50, 0x50)),
        );
    }
    form = form.push(settings_divider(c)).push(
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "OK", Msg::Ftp(Edit::ProfileOk)),
            settings_button(c, "Annulla", Msg::Ftp(Edit::ProfileCancel)),
        ]
        .spacing(8),
    );
    let panel = container(form)
        .width(Length::Fixed(520.0))
        .padding(Padding::from(18))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .center(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.35))),
                ..Default::default()
            }),
    )
    .on_press(Msg::Ftp(Edit::ProfileCancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_dates_are_readable() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(date(None), "");
        assert_eq!(date(Some(std::time::UNIX_EPOCH)).len(), 16);
    }

    #[test]
    fn profiles_are_saved_with_passwords_apart_and_plain_ftp_is_refused() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("ftp-panel");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = crate::run_action(&mut state, Action::FtpBrowser);
        assert!(state.panels.dock_open(DOCK));
        let _ = update(&mut state, Edit::ProfileNew);
        let _ = update(&mut state, Edit::Protocol(Protocol::Ftp));
        let _ = update(&mut state, Edit::ProfileOk);
        assert_eq!(
            state.ftp_profile.as_ref().unwrap().error,
            "Inserire l'host.",
            "l'host è obbligatorio"
        );
        let _ = update(&mut state, Edit::Field(0, "Prova".into()));
        let _ = update(&mut state, Edit::Field(1, "127.0.0.1".into()));
        let _ = update(&mut state, Edit::Field(4, "segreta".into()));
        let _ = update(&mut state, Edit::ProfileOk);
        assert!(state.ftp_profile.is_none());
        assert_eq!(state.ftp.profiles[0].port, 21);
        assert_eq!(state.ftp.password, "segreta", "password ricordata");
        let saved = state.settings.get_string("ftp/profiles");
        assert!(
            saved.contains("127.0.0.1") && !saved.contains("segreta"),
            "{saved}"
        );
        assert!(state.settings.secret("ftp/passwords").contains("segreta"));
        // FTP semplice senza consenso: rifiutato prima di aprire la rete.
        let _ = update(&mut state, Edit::Connect);
        let task_done = Connection::connect(&state.ftp.profiles[0], "", Path::new("/x"));
        assert!(task_done.unwrap_err().contains("disabilitato"));
        let _ = update(
            &mut state,
            Edit::Done(Done::Connected(
                Err("Il FTP semplice è disabilitato".into()),
            )),
        );
        assert!(state.ftp.connected.is_none());
        assert!(state.ftp.status.starts_with("Errore connessione"));
        // Un file remoto aperto in scheda: titolo e salvataggio vanno al server.
        state.ftp.connected = Some(state.ftp.profiles[0].clone());
        open_remote(
            &mut state,
            "/www/index.html".into(),
            b"<p>ciao</p>".to_vec(),
        );
        let tab = state.active().unwrap();
        assert_eq!(state.documents[&tab].text(), "<p>ciao</p>");
        assert_eq!(crate::tab_title(&state, tab), "index.html");
        let _ = update(
            &mut state,
            Edit::Done(Done::Uploaded(tab, "/www/index.html".into(), Ok(()))),
        );
        assert!(state.status.contains("Caricato"));
        // Chiuso il tab, il file remoto si riapre in una scheda nuova.
        let events = state.model.apply(Command::CloseTab {
            tab,
            unsaved: UnsavedPolicy::Discard,
        });
        state.handle_events(events);
        assert!(!state.remote_tabs.contains_key(&tab));
        open_remote(
            &mut state,
            "/www/index.html".into(),
            b"<p>riaperto</p>".to_vec(),
        );
        let reopened = state.active().unwrap();
        assert_ne!(reopened, tab);
        assert_eq!(state.documents[&reopened].text(), "<p>riaperto</p>");
    }

    #[test]
    fn tab_moves_focus_between_profile_fields() {
        use crate::menu_audit::{Doc, Env, drive, fresh};
        let env = Env::new("ftp-tab");
        let (mut state, mut rt) = fresh(&env, 1, Doc::Md);
        let _ = crate::run_action(&mut state, Action::FtpBrowser);
        // Apertura profilo: il primo campo riceve focus.
        let task = update(&mut state, Edit::ProfileNew);
        let before = rt.focus_ops;
        drive(&mut state, task, &mut rt);
        assert!(rt.focus_ops > before, "focus iniziale sul nome assente");

        // Tab nel dialogo: operazione di focus successivo.
        let press = |state: &mut State, shift: bool| {
            let key = keyboard::Key::Named(keyboard::key::Named::Tab);
            let event = keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: if shift {
                    keyboard::Modifiers::SHIFT
                } else {
                    keyboard::Modifiers::empty()
                },
                text: None,
                repeat: false,
            };
            crate::update(state, Msg::Key(event))
        };
        let before = rt.focus_ops;
        let task = press(&mut state, false);
        drive(&mut state, task, &mut rt);
        assert!(rt.focus_ops > before, "Tab non sposta il focus");
        let before = rt.focus_ops;
        let task = press(&mut state, true);
        drive(&mut state, task, &mut rt);
        assert!(rt.focus_ops > before, "Shift+Tab non sposta il focus");
    }
}
