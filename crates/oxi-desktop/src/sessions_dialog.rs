//! «Gestisci sessioni…»: sessioni nominate salvate, sul modello del
//! `plugin_manager`. Elenco con nome, data di modifica, numero di
//! documenti e dimensione del file; filtro testuale; salvataggio con
//! conferma esplicita di sovrascrittura; eliminazione a due passi;
//! caricamento della riga selezionata (o doppio click). Con documenti
//! modificati il caricamento passa dalla conferma di chiusura
//! scheda per scheda (Salva / Scarta / Annulla, come upstream): la
//! sessione si applica solo a chiusura completata, e annullare in un
//! qualsiasi punto conserva tutto.

use super::*;
use iced::widget::{column, row};
use std::time::SystemTime;

pub const FILTER_ID: &str = "oxi-sessions-filter-input";
pub const NAME_ID: &str = "oxi-sessions-name-input";

/// File di sessione oltre questa soglia: niente parse per il conteggio
/// dei documenti (data e dimensione restano sempre leggibili).
const MAX_PARSE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct SessionsUi {
    /// Filtro testuale sull'elenco (nome, senza distinzione di caso).
    pub filter: String,
    /// Nome proposto per il salvataggio: l'ultima sessione salvata
    /// (la più recente su disco) o «sessione» se non ce ne sono.
    pub name: String,
    /// Sessioni salvate, lette all'apertura e dopo ogni crea/elimina.
    pub rows: Vec<Row>,
    /// Riga selezionata, identificata per percorso (niente indici).
    pub selected: Option<PathBuf>,
    /// Eliminazione armata a due passi: percorso da eliminare col
    /// secondo click su «Elimina».
    pub confirm_delete: Option<PathBuf>,
    /// Sovrascrittura armata: nome sanitizzato per cui il secondo
    /// «Salva» sostituisce davvero il file esistente.
    pub overwrite_for: Option<String>,
    /// Avviso inline (conferme, rifiuti, errori).
    pub warning: String,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Close,
    Filter(String),
    Name(String),
    Select(PathBuf),
    /// Carica la sessione selezionata.
    Load,
    /// Doppio click su una riga: seleziona e carica.
    Activate(PathBuf),
    Save,
    Delete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub modified: Option<SystemTime>,
    pub size: u64,
    /// Documenti della sessione (tab + buffer non salvati), se il JSON
    /// è leggibile con un parse leggero; `None` altrimenti.
    pub documents: Option<usize>,
}

/// Conteggio tollerante dei documenti in una sessione: parse JSON
/// leggero (saltato sui file enormi), nessun effetto collaterale.
fn document_count(path: &Path, size: u64) -> Option<usize> {
    if size > MAX_PARSE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let tabs = value.get("tabs")?.as_array()?.len();
    let unsaved = value
        .get("unsaved")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len);
    Some(tabs + unsaved)
}

/// Tutte le sessioni salvate, con metadati da filesystem e JSON.
pub fn collect_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = session_files()
        .into_iter()
        .map(|path| {
            let metadata = fs::metadata(&path).ok();
            let size = metadata.as_ref().map_or(0, fs::Metadata::len);
            Row {
                name: session_name(&path),
                modified: metadata.and_then(|meta| meta.modified().ok()),
                documents: document_count(&path, size),
                size,
                path,
            }
        })
        .collect();
    rows.sort_by_key(|row| row.name.to_lowercase());
    rows
}

/// Nome precompilato per il salvataggio: sessione più recente, o
/// «sessione» quando non ce n'è nessuna.
fn prefill_name(rows: &[Row]) -> String {
    rows.iter()
        .max_by_key(|row| row.modified)
        .map_or_else(|| "sessione".to_string(), |row| row.name.clone())
}

/// Righe visibili col filtro corrente.
pub fn visible_rows(ui: &SessionsUi) -> Vec<Row> {
    let needle = ui.filter.trim().to_lowercase();
    ui.rows
        .iter()
        .filter(|row| needle.is_empty() || row.name.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

fn session_path_for(name: &str) -> PathBuf {
    sessions_dir().join(format!("{}.json", sanitize_session_name(name)))
}

fn set_warning(state: &mut State, warning: String) {
    if let Some(ui) = &mut state.sessions_dialog {
        ui.warning = warning;
    }
}

/// Carica `path`. Con documenti modificati avvia la coda di chiusura
/// con conferma (Salva/Scarta/Annulla per scheda): il caricamento
/// avviene nel wrapper di `main::update` solo a coda completata;
/// annullare conserva le modifiche. Senza modifiche carica subito.
fn load_path(state: &mut State, path: PathBuf) -> Task<Msg> {
    if let Some(ui) = &mut state.sessions_dialog {
        ui.selected = Some(path.clone());
        ui.confirm_delete = None;
    }
    if state.has_modified_documents() {
        state.pending_session_load = Some(path);
        state.sessions_dialog = None;
        state.close(Command::CloseAll {
            unsaved: UnsavedPolicy::Ask,
        });
        state.status =
            "Caricamento sessione: conferma la chiusura dei documenti modificati".to_string();
        return Task::none();
    }
    if load_named_session(state, &path) {
        state.sessions_dialog = None;
        state.set_editor_keyboard(true);
    } else if let Some(ui) = &mut state.sessions_dialog {
        ui.warning = state.status.clone();
    }
    Task::none()
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open => {
            let rows = collect_rows();
            let selected = rows.first().map(|row| row.path.clone());
            state.sessions_dialog = Some(SessionsUi {
                name: prefill_name(&rows),
                rows,
                selected,
                ..SessionsUi::default()
            });
            state.set_editor_keyboard(false);
            return operation::focus(FILTER_ID);
        }
        Edit::Close => {
            state.sessions_dialog = None;
            state.set_editor_keyboard(true);
        }
        Edit::Filter(filter) => {
            if let Some(ui) = &mut state.sessions_dialog {
                ui.filter = filter;
                // Un'eliminazione armata su una riga ormai nascosta
                // non deve restare pronta a partire.
                ui.confirm_delete = None;
            }
        }
        Edit::Name(name) => {
            if let Some(ui) = &mut state.sessions_dialog {
                ui.name = name.clone();
                if ui
                    .overwrite_for
                    .as_deref()
                    .is_some_and(|armed| armed != sanitize_session_name(&name))
                {
                    ui.overwrite_for = None;
                    ui.warning.clear();
                }
            }
        }
        Edit::Select(path) => {
            if let Some(ui) = &mut state.sessions_dialog {
                ui.selected = Some(path);
                ui.confirm_delete = None;
            }
        }
        Edit::Load => {
            let Some(path) = state
                .sessions_dialog
                .as_ref()
                .and_then(|ui| ui.selected.clone())
            else {
                set_warning(state, "Seleziona una sessione da caricare.".to_string());
                return Task::none();
            };
            return load_path(state, path);
        }
        Edit::Activate(path) => return load_path(state, path),
        Edit::Save => {
            let (name, armed) = match &state.sessions_dialog {
                Some(ui) => (sanitize_session_name(&ui.name), ui.overwrite_for.clone()),
                None => return Task::none(),
            };
            let path = session_path_for(&name);
            if path.is_file() && armed.as_deref() != Some(name.as_str()) {
                if let Some(ui) = &mut state.sessions_dialog {
                    ui.overwrite_for = Some(name.clone());
                    ui.warning = format!(
                        "«{name}» esiste già: premi ancora «Sovrascrivi?» per sostituirla."
                    );
                }
                return Task::none();
            }
            let saved = save_named_session(state, &name);
            if let Some(ui) = &mut state.sessions_dialog {
                ui.warning = state.status.clone();
                if saved {
                    ui.rows = collect_rows();
                    ui.selected = Some(path);
                    ui.overwrite_for = None;
                }
            }
        }
        Edit::Delete => {
            let (selected, armed) = match &state.sessions_dialog {
                Some(ui) => (ui.selected.clone(), ui.confirm_delete.clone()),
                None => return Task::none(),
            };
            let Some(path) = selected else {
                set_warning(state, "Seleziona una sessione da eliminare.".to_string());
                return Task::none();
            };
            if armed.as_ref() != Some(&path) {
                if let Some(ui) = &mut state.sessions_dialog {
                    ui.confirm_delete = Some(path.clone());
                    ui.warning = format!(
                        "Eliminare «{}»? Premi di nuovo «Conferma eliminazione» per cancellarla.",
                        session_name(&path)
                    );
                }
                return Task::none();
            }
            let name = session_name(&path);
            match fs::remove_file(&path) {
                Ok(()) => {
                    state.status = format!("Sessione eliminata: {name}");
                    if let Some(ui) = &mut state.sessions_dialog {
                        ui.rows = collect_rows();
                        ui.selected = None;
                        ui.confirm_delete = None;
                        ui.warning = format!("Sessione eliminata: {name}");
                    }
                }
                Err(error) => {
                    set_warning(state, format!("Sessione non eliminata: {error}"));
                }
            }
        }
    }
    Task::none()
}

/// Tooltip informativo (pattern di `toolbars`/`menu_view`): Bottom,
/// ritardo 500 ms, box da `menu_view::tooltip_box`.
fn tip_wrap<'a>(c: Chrome, elem: Element<'a, Msg>, tip: &str) -> Element<'a, Msg> {
    iced::widget::tooltip(
        elem,
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

fn date(time: Option<SystemTime>) -> String {
    time.map_or_else(
        || "—".to_string(),
        |time| {
            chrono::DateTime::<chrono::Local>::from(time)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        },
    )
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.sessions_dialog else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let shown = visible_rows(ui);
    let sanitized = sanitize_session_name(&ui.name);
    let overwrite_armed = ui.overwrite_for.as_deref() == Some(sanitized.as_str());
    let name_taken = session_path_for(&sanitized).is_file();
    let delete_armed = ui.selected.is_some() && ui.confirm_delete == ui.selected;

    let header = |label: &'static str, width: Length| {
        container(text(label).size(12).color(c.text_dim))
            .width(width)
            .padding(Padding::from([4.0, 6.0]))
    };
    let mut table = column![row![
        header("Nome", Length::Fill),
        header("Modificata", Length::Fixed(130.0)),
        header("Documenti", Length::Fixed(90.0)),
        header("Dimensione", Length::Fixed(100.0)),
    ]]
    .spacing(0);
    if shown.is_empty() {
        let message = if ui.rows.is_empty() {
            "Nessuna sessione salvata."
        } else {
            "Nessuna sessione corrisponde al filtro."
        };
        table = table.push(
            container(text(message).size(12).color(c.text_dim)).padding(Padding::from([8.0, 6.0])),
        );
    }
    for entry in &shown {
        let selected = ui.selected.as_ref() == Some(&entry.path);
        let cell = |value: String, width: Length| {
            container(text(value).size(12).color(c.text))
                .width(width)
                .padding(Padding::from([4.0, 6.0]))
        };
        let row_tip = format!(
            "Sessione «{}»: un clic la seleziona per «Carica»/«Elimina», il doppio clic la carica subito. Se ci sono documenti modificati, il caricamento viene rifiutato senza scartare nulla.",
            entry.name
        );
        table = table.push(tip_wrap(
            c,
            mouse_area(
                container(row![
                    cell(entry.name.clone(), Length::Fill),
                    cell(date(entry.modified), Length::Fixed(130.0)),
                    cell(
                        entry
                            .documents
                            .map_or_else(|| "—".to_string(), |count| count.to_string()),
                        Length::Fixed(90.0),
                    ),
                    cell(size(entry.size), Length::Fixed(100.0)),
                ])
                .style(move |_| container::Style {
                    background: selected
                        .then_some(Background::Color(Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35))),
                    ..Default::default()
                }),
            )
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Msg::Sessions(Edit::Select(entry.path.clone())))
            .on_double_click(Msg::Sessions(Edit::Activate(entry.path.clone())))
            .into(),
            &row_tip,
        ));
    }

    let save_label = if overwrite_armed {
        "Sovrascrivi?"
    } else {
        "Salva sessione"
    };
    let delete_label = if delete_armed {
        "Conferma eliminazione"
    } else {
        "Elimina"
    };
    let save_tip = if overwrite_armed {
        format!(
            "Conferma la sovrascrittura di «{sanitized}»: sostituisce davvero il file già salvato, senza passare dal cestino. Per ripensarci cambia nome nel campo qui accanto (disarma) o chiudi il dialogo."
        )
    } else if name_taken {
        format!(
            "Esiste già una sessione «{sanitized}»: il primo clic non sovrascrive nulla, arma solo la conferma («Sovrascrivi?»). Un secondo clic sostituisce il file; cambiare nome disarma."
        )
    } else {
        "Salva l'insieme corrente dei documenti (tab e buffer non salvati) come sessione con il nome nel campo a sinistra, nel profilo utente. Se il nome esiste già, chiede conferma prima di sovrascrivere. Invio nel campo nome ha lo stesso effetto."
            .to_string()
    };
    let delete_tip = if delete_armed {
        "Conferma l'eliminazione definitiva del file della sessione selezionata: non passa dal cestino e da qui non si può annullare. Per rinunciare seleziona un'altra riga (disarma) o chiudi il dialogo."
            .to_string()
    } else {
        "Primo passo dell'eliminazione: arma la conferma sulla sessione selezionata senza cancellare ancora nulla. Serve un secondo clic su «Conferma eliminazione»; selezionare un'altra riga disarma."
            .to_string()
    };
    let mut body = column![
        row![
            text("Gestisci sessioni").size(20).color(c.text),
            Space::new().width(Length::Fill),
            tip_wrap(
                c,
                settings_button(c, "✕", Msg::Sessions(Edit::Close)),
                "Chiude il dialogo senza salvare, caricare né eliminare nulla: le sessioni già su disco restano invariate, anche un'eliminazione solo armata viene disarmata.",
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        settings_divider(c),
        tip_wrap(
            c,
            text_input("Filtra sessioni…", &ui.filter)
                .id(FILTER_ID)
                .style(qt_line_edit_style(c))
                .on_input(|value| Msg::Sessions(Edit::Filter(value)))
                .size(12)
                .padding(Padding::from([4.0, 6.0]))
                .into(),
            "Restringe l'elenco per nome (senza distinzione di caso), senza toccare i file su disco. Cambiando filtro si disarma un'eliminazione eventualmente preparata su una riga ora nascosta.",
        ),
        container(scrollable(table).height(Length::Fill))
            .height(Length::Fill)
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
        row![
            text("Nome sessione:").size(12).color(c.text),
            tip_wrap(
                c,
                text_input("sessione", &ui.name)
                    .id(NAME_ID)
                    .style(qt_line_edit_style(c))
                    .on_input(|value| Msg::Sessions(Edit::Name(value)))
                    .on_submit(Msg::Sessions(Edit::Save))
                    .size(12)
                    .padding(Padding::from([4.0, 6.0]))
                    .width(Length::Fill)
                    .into(),
                "Nome con cui salvare la sessione corrente: viene ripulito dai caratteri non validi per un nome file. Invio conferma come il pulsante «Salva sessione»; cambiare nome disarma una sovrascrittura già preparata.",
            ),
            tip_wrap(c, dynamic_button(c, save_label, Msg::Sessions(Edit::Save)), &save_tip),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(8);
    if name_taken && !overwrite_armed {
        body = body.push(
            text(format!(
                "«{sanitized}» esiste già: il salvataggio chiederà conferma."
            ))
            .size(11)
            .color(c.text_dim),
        );
    }
    if !ui.warning.is_empty() {
        body = body.push(
            text(ui.warning.clone())
                .size(12)
                .color(Color::from_rgb8(0xe0, 0x5a, 0x4f)),
        );
    }
    body = body.push(
        row![
            text(format!("{} di {} sessioni", shown.len(), ui.rows.len()))
                .size(11)
                .color(c.text_dim),
            Space::new().width(Length::Fill),
            tip_wrap(
                c,
                dynamic_button(c, "Carica", Msg::Sessions(Edit::Load)),
                "Carica la sessione selezionata in tabella (come il doppio clic sulla riga), sostituendo i documenti aperti. Se ci sono modifiche non salvate, il caricamento viene rifiutato e il motivo resta nel dialogo: nulla viene scartato.",
            ),
            tip_wrap(
                c,
                dynamic_button(c, delete_label, Msg::Sessions(Edit::Delete)),
                &delete_tip,
            ),
            tip_wrap(
                c,
                settings_button(c, "Chiudi", Msg::Sessions(Edit::Close)),
                "Chiude il dialogo senza salvare, caricare né eliminare nulla: le sessioni già su disco restano invariate, anche un'eliminazione solo armata viene disarmata.",
            ),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    );
    let panel = container(body)
        .width(Length::Fixed(720.0))
        .height(Length::Fixed(470.0))
        .padding(Padding::from(20))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(Msg::Sessions(Edit::Close))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh, set_text, text};

    fn open(state: &mut State) {
        let _ = update(state, Edit::Open);
        assert!(state.sessions_dialog.is_some());
    }

    #[test]
    fn rows_carry_metadata_and_filter_by_name() {
        let env = Env::new("sessions-dialog-meta");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let suffix = std::process::id();
        save_named_session(&mut state, &format!("sdalpha{suffix}"));
        save_named_session(&mut state, &format!("sdbeta{suffix}"));
        open(&mut state);
        let ui = state.sessions_dialog.as_ref().unwrap();
        let alpha = ui
            .rows
            .iter()
            .find(|row| row.name == format!("sdalpha{suffix}"))
            .expect("sessione alpha salvata");
        assert!(alpha.modified.is_some(), "data di modifica mancante");
        assert!(alpha.size > 0, "dimensione mancante");
        assert!(
            alpha.documents.is_some_and(|count| count >= 1),
            "conteggio documenti: {:?}",
            alpha.documents
        );
        // Prefill: la sessione più recente.
        assert!(ui.name.starts_with("sd"), "prefill inatteso: {}", ui.name);

        let _ = update(&mut state, Edit::Filter(format!("alpha{suffix}")));
        let shown = visible_rows(state.sessions_dialog.as_ref().unwrap());
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].name, format!("sdalpha{suffix}"));

        let _ = update(&mut state, Edit::Close);
        assert!(state.sessions_dialog.is_none());
        let _ = fs::remove_file(sessions_dir().join(format!("sdalpha{suffix}.json")));
        let _ = fs::remove_file(sessions_dir().join(format!("sdbeta{suffix}.json")));
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn overwrite_needs_an_explicit_second_click() {
        let env = Env::new("sessions-dialog-overwrite");
        let (mut state, _) = fresh(&env, 2, Doc::Md);
        let name = format!("sdup{}", std::process::id());
        let path = sessions_dir().join(format!("{name}.json"));
        open(&mut state);
        let _ = update(&mut state, Edit::Name(name.clone()));
        let _ = update(&mut state, Edit::Save);
        assert!(path.is_file(), "prima sessione non salvata");
        let before = fs::read(&path).unwrap();

        set_text(&mut state, "contenuto cambiato per la sovrascrittura\n");
        // Stesso nome: primo click arma soltanto, file intatto.
        let _ = update(&mut state, Edit::Save);
        let ui = state.sessions_dialog.as_ref().unwrap();
        assert_eq!(ui.overwrite_for.as_deref(), Some(name.as_str()));
        assert!(ui.warning.contains("esiste già"), "{}", ui.warning);
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "sovrascrittura silenziosa"
        );

        // Cambiare nome disarma.
        let _ = update(&mut state, Edit::Name("altro".to_string()));
        assert!(
            state
                .sessions_dialog
                .as_ref()
                .unwrap()
                .overwrite_for
                .is_none()
        );
        let _ = update(&mut state, Edit::Name(name.clone()));
        let _ = update(&mut state, Edit::Save);
        assert!(
            state
                .sessions_dialog
                .as_ref()
                .unwrap()
                .overwrite_for
                .is_some()
        );
        // Secondo click confermato: ora sovrascrive.
        let _ = update(&mut state, Edit::Save);
        assert_ne!(
            fs::read(&path).unwrap(),
            before,
            "conferma non sovrascritta"
        );
        assert!(
            state
                .sessions_dialog
                .as_ref()
                .unwrap()
                .overwrite_for
                .is_none()
        );

        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn delete_is_a_two_step_confirmation() {
        let env = Env::new("sessions-dialog-delete");
        let (mut state, _) = fresh(&env, 3, Doc::Md);
        let name = format!("sddel{}", std::process::id());
        let path = sessions_dir().join(format!("{name}.json"));
        open(&mut state);
        let _ = update(&mut state, Edit::Name(name.clone()));
        let _ = update(&mut state, Edit::Save);
        assert!(path.is_file());

        let _ = update(&mut state, Edit::Select(path.clone()));
        let _ = update(&mut state, Edit::Delete);
        let ui = state.sessions_dialog.as_ref().unwrap();
        assert_eq!(
            ui.confirm_delete.as_ref(),
            Some(&path),
            "primo click deve armare"
        );
        assert!(ui.warning.contains("Eliminare"), "{}", ui.warning);
        assert!(path.is_file(), "eliminata al primo click");

        let _ = update(&mut state, Edit::Delete);
        assert!(!path.is_file(), "secondo click deve eliminare");
        assert!(
            state
                .status
                .contains(&format!("Sessione eliminata: {name}"))
        );
        let ui = state.sessions_dialog.as_ref().unwrap();
        assert!(ui.confirm_delete.is_none());
        assert!(ui.rows.iter().all(|row| row.path != path));

        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn load_with_modified_documents_asks_save_discard_cancel() {
        let env = Env::new("sessions-dialog-load");
        let (mut state, _) = fresh(&env, 4, Doc::Md);
        let name = format!("sdload{}", std::process::id());
        let path = sessions_dir().join(format!("{name}.json"));
        open(&mut state);
        let _ = update(&mut state, Edit::Name(name.clone()));
        let _ = update(&mut state, Edit::Save);
        assert!(path.is_file());

        let body = "modifica da salvare prima del caricamento\n";
        set_text(&mut state, body);
        let _ = update(&mut state, Edit::Select(path.clone()));
        let _ = update(&mut state, Edit::Load);
        // Coda di conferma partita: modifiche intatte, niente è chiuso.
        assert!(
            state.confirm_close.is_some(),
            "manca la conferma di chiusura per scheda"
        );
        assert!(state.pending_session_load.is_some());
        assert_eq!(text(&state), body, "le modifiche sono state perse");

        // Annulla: la sessione NON si carica e le modifiche restano.
        let _ = crate::update(
            &mut state,
            Msg::ResolveClose(oxi_ui_model::CloseReply::Cancel),
        );
        assert!(state.confirm_close.is_none());
        assert!(state.pending_session_load.is_none());
        assert!(
            state.status.contains("annullato"),
            "status: {}",
            state.status
        );
        assert_eq!(text(&state), body, "annullare ha perso le modifiche");

        // Riprova e rispondi Salva: il file su disco riceve il testo e
        // la sessione si carica a coda completata.
        open(&mut state);
        let _ = update(&mut state, Edit::Select(path.clone()));
        let _ = update(&mut state, Edit::Load);
        assert_eq!(text(&state), body);
        let _ = crate::update(
            &mut state,
            Msg::ResolveClose(oxi_ui_model::CloseReply::Save),
        );
        let on_disk = fs::read_to_string(env.file("note.md")).unwrap_or_default();
        assert_eq!(on_disk, body, "il documento non è stato salvato");
        assert!(
            state.status.contains("Sessione caricata"),
            "status: {}",
            state.status
        );
        assert!(state.sessions_dialog.is_none());
        assert_ne!(text(&state), body, "la sessione non è stata applicata");

        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&env.root);
    }

    #[test]
    fn load_with_untitled_modified_asks_save_as_then_loads() {
        let env = Env::new("sessions-dialog-load-untitled");
        let (mut state, _) = fresh(&env, 5, Doc::Md);
        let name = format!("sdunt{}", std::process::id());
        let path = sessions_dir().join(format!("{name}.json"));
        open(&mut state);
        let _ = update(&mut state, Edit::Name(name.clone()));
        let _ = update(&mut state, Edit::Save);
        assert!(path.is_file());

        // Documento senza nome, modificato.
        state.model.apply(Command::NewUntitled);
        state.insert_empty_tab();
        let body = "testo senza nome da salvare con nome\n";
        set_text(&mut state, body);

        open(&mut state);
        let _ = update(&mut state, Edit::Select(path.clone()));
        let _ = update(&mut state, Edit::Load);
        assert!(state.confirm_close.is_some());
        assert_eq!(text(&state), body);

        // «Salva» senza percorso: parte «Salva con nome», la coda resta
        // in attesa della scelta del nome.
        let _ = crate::update(
            &mut state,
            Msg::ResolveClose(oxi_ui_model::CloseReply::Save),
        );
        assert!(state.pending_close_save_tab.is_some());
        assert_eq!(text(&state), body, "le modifiche sono state perse");

        let target = env.root.join("senza-nome.md");
        let _ = crate::update(&mut state, Msg::SaveAsPicked(Some(target.clone())));
        assert_eq!(
            fs::read_to_string(&target).unwrap_or_default(),
            body,
            "il documento non è stato salvato col nome scelto"
        );
        assert!(
            state.status.contains("Sessione caricata"),
            "status: {}",
            state.status
        );
        assert!(state.pending_close_save_tab.is_none());
        assert_ne!(text(&state), body, "la sessione non è stata applicata");

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&target);
        let _ = fs::remove_dir_all(&env.root);
    }
}
