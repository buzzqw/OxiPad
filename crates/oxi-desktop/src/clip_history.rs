//! Cronologia appunti (P-04), come `plugins/clipboard_history_plugin.py`:
//! ultimi 50 testi copiati (anche da altre applicazioni), filtro,
//! anteprima della voce scelta, doppio clic per incollare, rimozione
//! singola o totale, persistenza cifrata tra le sessioni.
//!
//! Cifratura: ChaCha20-Poly1305 con una chiave casuale nel file segreti
//! (`secrets.toml`, 0600), come upstream con Fernet e la chiave nel
//! keyring. Il file `clipboard_history.enc` è scritto in modo atomico, 0600.

use iced::widget::{column, row};

use super::*;

pub const MAX_HISTORY: usize = 50;
pub const MAX_ITEM_BYTES: usize = 1024 * 1024;
const MAX_PREVIEW: usize = 120;
const SAVE_DEBOUNCE: Duration = Duration::from_millis(750);
/// Con la scheda Clip visibile si guardano gli appunti a questo ritmo.
pub const POLL: Duration = Duration::from_millis(1500);
const KEY_SECRET: &str = "plugin/clipboard_history_key";
pub const FILTER_ID: &str = "oxipad-clip-filter";

#[derive(Debug, Default)]
pub struct ClipState {
    pub filter: String,
    pub selected: Option<usize>,
    loaded: bool,
    pub dirty: bool,
    save_pending: bool,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Filter(String),
    Select(usize),
    Paste(usize),
    PasteSelected,
    Save,
    Saved(Result<(), String>),
    Poll,
}

fn history_path(state: &State) -> Option<PathBuf> {
    state
        .settings
        .path()
        .parent()
        .map(|dir| dir.join("clipboard_history.enc"))
}

/// Inserisce in cima (togliendo il doppione), al massimo 50 voci; i testi
/// oltre 1 MB non si conservano (copie accidentali enormi).
pub fn remember(state: &mut State, text: &str) {
    if text.trim().is_empty() || text.len() > MAX_ITEM_BYTES {
        return;
    }
    if state.clipboard_history.first().map(String::as_str) == Some(text) {
        return;
    }
    let selected = state
        .clip
        .selected
        .and_then(|index| state.clipboard_history.get(index).cloned());
    state.clipboard_history.retain(|entry| entry != text);
    state.clipboard_history.insert(0, text.to_string());
    state.clipboard_history.truncate(MAX_HISTORY);
    state.clip.selected =
        selected.and_then(|entry| state.clipboard_history.iter().position(|e| *e == entry));
    state.clip.dirty = true;
}

/// Carica dal disco la prima volta che serve; le voci già in memoria
/// (copiate prima del caricamento) restano in cima.
pub fn ensure_loaded(state: &mut State) {
    if state.clip.loaded {
        return;
    }
    state.clip.loaded = true;
    let Some(path) = history_path(state) else {
        return;
    };
    let Ok(envelope) = fs::read_to_string(&path) else {
        return;
    };
    let key = state.settings.secret(KEY_SECRET);
    let Ok(json) = oxi_crypto::open(&key, &envelope) else {
        state.status = "Cronologia appunti: file illeggibile (chiave cambiata?)".to_string();
        return;
    };
    let saved: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
    for entry in saved {
        if !state.clipboard_history.contains(&entry) {
            state.clipboard_history.push(entry);
        }
    }
    state.clipboard_history.truncate(MAX_HISTORY);
}

/// Dopo ogni messaggio: se la cronologia è cambiata, un salvataggio
/// raggruppato (più copie ravvicinate = una scrittura).
pub fn schedule_save(state: &mut State) -> Task<Msg> {
    if !state.clip.dirty || state.clip.save_pending {
        return Task::none();
    }
    state.clip.save_pending = true;
    Task::perform(async { tokio::time::sleep(SAVE_DEBOUNCE).await }, |()| {
        Msg::Clip(Edit::Save)
    })
}

fn save(state: &mut State) -> Task<Msg> {
    state.clip.save_pending = false;
    if !state.clip.dirty {
        return Task::none();
    }
    ensure_loaded(state);
    state.clip.dirty = false;
    let Some(path) = history_path(state) else {
        return Task::none();
    };
    let mut key = state.settings.secret(KEY_SECRET);
    if key.is_empty() {
        key = oxi_crypto::random_key();
        if !state.settings.set_secret(KEY_SECRET, &key) {
            return Task::done(Msg::Clip(Edit::Saved(Err(
                "chiave non salvata nel file segreti".to_string(),
            ))));
        }
    }
    let json = serde_json::to_string(&state.clipboard_history).unwrap_or_default();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = oxi_crypto::seal(&key, &json)
            .map_err(|error| format!("{error:?}"))
            .and_then(|sealed| write_private(&path, sealed.as_bytes()));
        let _ = sender.send(result);
    });
    Task::perform(receiver, |result| {
        Msg::Clip(Edit::Saved(
            result.unwrap_or_else(|_| Err("salvataggio interrotto".to_string())),
        ))
    })
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("percorso senza cartella")?;
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    // Nome unico per scrittura: con un nome fisso due salvataggi
    // sovrapposti (thread di `save` + uno successivo) si rubavano il file
    // temporaneo e il secondo `rename` falliva (flake del test).
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = dir.join(format!(
        ".clipboard_history.enc.{}-{serial}.tmp",
        std::process::id()
    ));
    {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        std::io::Write::write_all(&mut file, bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
    }
    fs::rename(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        error.to_string()
    })
}

/// Indici delle voci che passano il filtro (senza maiuscole).
pub fn visible(state: &State) -> Vec<usize> {
    let filter = state.clip.filter.to_lowercase();
    state
        .clipboard_history
        .iter()
        .enumerate()
        .filter(|(_, entry)| filter.is_empty() || entry.to_lowercase().contains(&filter))
        .map(|(index, _)| index)
        .collect()
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Filter(filter) => {
            state.clip.filter = filter;
            if let Some(index) = state.clip.selected
                && !visible(state).contains(&index)
            {
                state.clip.selected = None;
            }
        }
        Edit::Select(index) => state.clip.selected = Some(index),
        Edit::Paste(index) => {
            state.clip.selected = Some(index);
            if let Some(text) = state.clipboard_history.get(index).cloned() {
                state.paste_clipboard(&text);
                state.set_editor_keyboard(true);
                // Come upstream: la voce torna anche negli appunti di sistema.
                return iced::clipboard::write(text);
            }
        }
        Edit::PasteSelected => {
            if let Some(index) = state.clip.selected {
                return update(state, Edit::Paste(index));
            }
            state.status = "Cronologia appunti: nessuna voce selezionata".to_string();
        }
        Edit::Save => return save(state),
        Edit::Saved(result) => {
            if let Err(error) = result {
                state.status = format!("Cronologia appunti non salvata: {error}");
            }
        }
        Edit::Poll => return iced::clipboard::read().map(Msg::ClipboardSeed),
    }
    Task::none()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let small = |label: &str, message: Msg| -> Element<'_, Msg> {
        iced::widget::button(text(label.to_string()).size(11).color(c.text))
            .on_press(message)
            .padding(Padding::from([3.0, 8.0]))
            .style(chrome_button_style(c, 4.0))
            .into()
    };
    let top = row![
        text(format!("Ultimi {MAX_HISTORY} elementi copiati:"))
            .size(11)
            .color(c.text_dim),
        iced::widget::tooltip(
            text_input("Filtra cronologia…", &state.clip.filter)
                .id(FILTER_ID)
                .on_input(|value| Msg::Clip(Edit::Filter(value)))
                .size(11)
                .padding(Padding::from([2.0, 4.0]))
                .width(Length::Fill),
            menu_view::tooltip_box(
                "Mostra solo le voci copiate che contengono il testo digitato, senza \
                 distinguere maiuscole e minuscole; le voci nascoste restano nella \
                 cronologia e non vengono cancellate.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
        iced::widget::tooltip(
            small("Svuota", Msg::ClipboardClearHistory),
            menu_view::tooltip_box(
                "Cancella subito, senza conferma, tutte le voci della cronologia — \
                 anche quelle nascoste dal filtro — e marca la lista vuota per il \
                 salvataggio cifrato. Gli appunti di sistema non vengono toccati.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let shown = visible(state);
    let mut list = column![].spacing(0);
    for &index in &shown {
        let entry = &state.clipboard_history[index];
        let mut preview: String = entry.chars().take(MAX_PREVIEW).collect();
        if entry.chars().nth(MAX_PREVIEW).is_some() {
            preview.push('…');
        }
        let selected = state.clip.selected == Some(index);
        list = list.push(
            iced::widget::tooltip(
                mouse_area(
                    container(
                        text(preview.replace('\n', " ⏎ "))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text)
                            .wrapping(iced::widget::text::Wrapping::None)
                            .width(Length::Fill),
                    )
                    .padding(Padding::from([3.0, 8.0]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: selected.then_some(Background::Color(Color::from_rgba8(
                            0x30, 0x8c, 0xc6, 0.35,
                        ))),
                        ..Default::default()
                    }),
                )
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(Msg::Clip(Edit::Select(index)))
                .on_double_click(Msg::Clip(Edit::Paste(index)))
                .on_right_press(Msg::PopupOpen(vec![
                    PopupItem::Item(
                        "Incolla nell'editor".to_string(),
                        Msg::Clip(Edit::Paste(index)),
                    ),
                    PopupItem::Item(
                        "Copia negli appunti".to_string(),
                        Msg::CopyText(entry.clone()),
                    ),
                    PopupItem::Sep,
                    PopupItem::Item(
                        "Rimuovi dalla cronologia".to_string(),
                        Msg::ClipboardRemove(index),
                    ),
                    PopupItem::Item("Svuota cronologia".to_string(), Msg::ClipboardClearHistory),
                ])),
                menu_view::tooltip_box(
                    "Clic singolo: seleziona la voce e ne mostra l'anteprima completa qui \
                 sotto. Doppio clic: incolla il testo nell'editor attivo al cursore e \
                 lo rimette negli appunti di sistema. Clic destro: menu per incollare, \
                 copiare negli appunti, rimuovere questa voce o svuotare tutto.",
                    c.panel_alt,
                    c.border,
                    c.text,
                ),
                iced::widget::tooltip::Position::Top,
            )
            .delay(std::time::Duration::from_millis(500))
            .gap(4),
        );
    }
    if state.clipboard_history.is_empty() {
        list = list.push(
            container(
                text("La cronologia si riempie copiando testo, qui o in altre applicazioni")
                    .size(11)
                    .color(c.text_dim),
            )
            .padding(Padding::from([6.0, 8.0])),
        );
    }
    let preview: String = state
        .clip
        .selected
        .and_then(|index| state.clipboard_history.get(index))
        .map(|entry| entry.chars().take(300).collect())
        .unwrap_or_default();
    let preview = iced::widget::tooltip(
        container(
            scrollable(text(preview).size(11).font(Font::MONOSPACE).color(c.text))
                .width(Length::Fill),
        )
        .padding(Padding::from([3.0, 6.0]))
        .height(Length::Fixed(52.0))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        }),
        menu_view::tooltip_box(
            "Anteprima dei primi 300 caratteri della voce selezionata in elenco: serve \
             a riconoscere la copia giusta prima di incollarla; qui non si può modificare.",
            c.panel_alt,
            c.border,
            c.text,
        ),
        iced::widget::tooltip::Position::Top,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4);
    let count = if shown.len() == state.clipboard_history.len() {
        format!("{} elementi", shown.len())
    } else {
        format!(
            "{} di {} elementi",
            shown.len(),
            state.clipboard_history.len()
        )
    };
    let bottom = row![
        text(count).size(11).color(c.text_dim).width(Length::Fill),
        iced::widget::tooltip(
            small("Incolla selezionato", Msg::Clip(Edit::PasteSelected)),
            menu_view::tooltip_box(
                "Incolla la voce selezionata in elenco nell'editor attivo, al cursore \
                 (in Markdown un URL incollato su testo selezionato diventa un \
                 collegamento), e la rimette anche negli appunti di sistema; senza \
                 selezione, mostra un avviso nella barra di stato.",
                c.panel_alt,
                c.border,
                c.text,
            ),
            iced::widget::tooltip::Position::Top,
        )
        .delay(std::time::Duration::from_millis(500))
        .gap(4),
    ]
    .align_y(iced::Alignment::Center);
    column![top, scrollable(list).height(Length::Fill), preview, bottom]
        .spacing(4)
        .padding(4)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    #[test]
    fn history_keeps_fifty_filters_and_survives_a_restart_encrypted() {
        let env = Env::new("clip-history");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        for index in 0..60 {
            remember(&mut state, &format!("voce {index}"));
        }
        remember(&mut state, &"x".repeat(MAX_ITEM_BYTES + 1));
        remember(&mut state, "   ");
        assert_eq!(state.clipboard_history.len(), MAX_HISTORY);
        assert_eq!(state.clipboard_history[0], "voce 59");
        remember(&mut state, "voce 30");
        assert_eq!(state.clipboard_history[0], "voce 30");
        assert_eq!(state.clipboard_history.len(), MAX_HISTORY);

        let _ = update(&mut state, Edit::Filter("VOCE 3".into()));
        let shown = visible(&state);
        assert!(
            shown
                .iter()
                .all(|&i| state.clipboard_history[i].starts_with("voce 3"))
        );
        // Restano «voce 10»…«voce 59»: passano «voce 30»…«voce 39».
        assert_eq!(shown.len(), 10);

        // Salvataggio (sincrono nel test), file cifrato e 0600.
        state.clip.dirty = true;
        let path = history_path(&state).unwrap();
        let key = {
            let _ = save(&mut state);
            state.settings.secret(KEY_SECRET)
        };
        let json = serde_json::to_string(&state.clipboard_history).unwrap();
        write_private(&path, oxi_crypto::seal(&key, &json).unwrap().as_bytes()).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.starts_with("OXK1:") && !raw.contains("voce"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        // «Riavvio»: una copia nuova resta in cima, il resto torna dal disco.
        state.clipboard_history.clear();
        state.clip = ClipState::default();
        remember(&mut state, "nuova");
        ensure_loaded(&mut state);
        assert_eq!(state.clipboard_history[0], "nuova");
        assert_eq!(state.clipboard_history[1], "voce 30");
        assert_eq!(state.clipboard_history.len(), MAX_HISTORY);
    }

    #[test]
    fn double_click_pastes_into_the_editor() {
        let env = Env::new("clip-paste");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        remember(&mut state, "INCOLLATO");
        let before = state.active_editor().unwrap().text().to_string();
        let _ = update(&mut state, Edit::Paste(0));
        let after = state.active_editor().unwrap().text().to_string();
        assert_eq!(after.len(), before.len() + "INCOLLATO".len());
        assert!(after.contains("INCOLLATO"));
        let _ = update(&mut state, Edit::Filter("niente".into()));
        assert_eq!(state.clip.selected, None);
        let _ = update(&mut state, Edit::PasteSelected);
        assert!(state.status.contains("nessuna voce"), "{}", state.status);
    }
}
