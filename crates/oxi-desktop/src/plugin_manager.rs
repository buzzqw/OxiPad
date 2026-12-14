//! Gestione plugin (P-00), come `PluginManagerDialog` di
//! `plugins/plugin_manager.py`: tabella Nome / Versione / Abilitato,
//! dettagli del plugin scelto, «Abilita», «Disabilita», «Apri directory
//! plugin», «Chiudi». Un plugin disabilitato sparisce dal menu Plugin e
//! dal dock, i suoi comandi non partono; la scelta resta tra le sessioni
//! (`plugin/disabled`).
//!
//! In più rispetto a upstream: tipo (integrato o WASM firmato), permessi
//! richiesti (file, rete, processi) e numero di comandi nei dettagli,
//! filtro per nome.

use iced::widget::{column, row};

use super::*;

/// Plugin che OxiPad fornisce fuori dal registro (upstream erano plugin).
pub const CLIPBOARD_ID: &str = "oxipad.clipboard_history";
pub const PDF_ID: &str = "oxipad.pdf_viewer";

#[derive(Debug, Clone, Default)]
pub struct PluginManagerUi {
    pub selected: Option<String>,
    pub filter: String,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Open,
    Close,
    Select(String),
    Filter(String),
    Enable,
    Disable,
    OpenDir,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub kind: &'static str,
    pub capabilities: Vec<&'static str>,
    pub commands: usize,
}

/// Descrizioni dei plugin integrati (da `DESCRIPTION` di upstream,
/// adattate a ciò che fa OxiPad).
fn builtin_description(id: &str) -> &'static str {
    match id {
        "oxipad.text" => {
            "Trasformazioni del testo selezionato: maiuscole, minuscole, ordinamento, Base64…"
        }
        "oxipad.encrypt" => {
            "Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato."
        }
        "oxipad.git" => {
            "Pannello Git con status, log, diff, branch, commit, push/pull e integrazione GitHub/GitLab."
        }
        "oxipad.hex" => {
            "Visualizza il file corrente in formato esadecimale (sola lettura), con ricerca di byte."
        }
        "oxipad.compare" => {
            "Confronta due testi con evidenziazione delle differenze e unione interattiva."
        }
        "oxipad.formatter" => {
            "Formatta il documento corrente con black/prettier/clang-format/rustfmt/gofmt."
        }
        "oxipad.rest" => "Client HTTP/REST integrato con collection e variabili d'ambiente.",
        "oxipad.websearch" => {
            "Cerca parola/selezione su Wikipedia, Google, SO, Reddit e motori personalizzati."
        }
        "oxipad.languagetool" => "Controllo grammaticale locale con LanguageTool Standalone.",
        "oxipad.spreadsheet" => {
            "Apre CSV, XLSX, XLS, ODS come foglio di calcolo con modifica e ordinamento."
        }
        "oxipad.ai" => {
            "Assistente AI su endpoint compatibili OpenAI, Anthropic, Ollama o LlamaCPP."
        }
        "oxipad.db" => {
            "Database SQLite, PostgreSQL e MySQL/MariaDB: connessioni salvate, schema, editor SQL, risultati modificabili ed esportazione."
        }
        "oxipad.ftp" => "Navigazione e trasferimento file FTP.",
        "oxipad.richtext" => "Editor di documenti rich text (ODT/HTML).",
        "oxipad.search" => {
            "Ricerca nei file con risultati raggruppati e anteprima (ricerca avanzata)."
        }
        CLIPBOARD_ID => {
            "Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor."
        }
        PDF_ID => {
            "Apre file .pdf in una scheda di sola lettura (motore hayro, senza dipendenze esterne)."
        }
        _ => "",
    }
}

/// Tutti i plugin noti: integrati, quelli fuori registro e i WASM firmati.
pub fn rows(state: &State) -> Vec<Row> {
    let version = env!("OXIPAD_VERSION").to_string();
    let mut rows = vec![
        Row {
            id: CLIPBOARD_ID.into(),
            name: "Cronologia appunti".into(),
            version: version.clone(),
            author: "OxiPad".into(),
            description: builtin_description(CLIPBOARD_ID).into(),
            kind: "integrato",
            capabilities: Vec::new(),
            commands: 1,
        },
        Row {
            id: PDF_ID.into(),
            name: "Visualizzatore PDF".into(),
            version: version.clone(),
            author: "OxiPad".into(),
            description: builtin_description(PDF_ID).into(),
            kind: "integrato",
            capabilities: vec!["fs"],
            commands: 1,
        },
    ];
    for plugin in state.plugins.plugins() {
        let manifest = plugin.manifest();
        rows.push(Row {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            author: "OxiPad".into(),
            description: builtin_description(&manifest.id).into(),
            kind: "integrato",
            capabilities: manifest.capabilities.iter().map(|c| c.as_str()).collect(),
            commands: manifest.commands.len(),
        });
    }
    for plugin in &state.external_plugins {
        let manifest = &plugin.manifest;
        rows.push(Row {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            author: if manifest.author.is_empty() {
                "—".into()
            } else {
                manifest.author.clone()
            },
            description: manifest.description.clone(),
            kind: "WASM firmato",
            capabilities: manifest.capabilities.iter().map(|c| c.as_str()).collect(),
            commands: manifest.commands.len(),
        });
    }
    rows.sort_by_key(|row| row.name.to_lowercase());
    rows
}

pub fn is_enabled(state: &State, id: &str) -> bool {
    !state
        .settings
        .disabled_plugins()
        .iter()
        .any(|entry| entry == id)
}

fn set_enabled(state: &mut State, id: &str, enabled: bool) {
    let mut disabled = state.settings.disabled_plugins();
    disabled.retain(|entry| entry != id);
    if !enabled {
        disabled.push(id.to_string());
    }
    disabled.sort();
    state.settings.set_disabled_plugins(&disabled);
    // Un pannello del plugin aperto si chiude con lui.
    if !enabled {
        match id {
            "oxipad.hex" => state.panels.set_dock(8, false),
            "oxipad.git" => state.panels.set_dock(6, false),
            CLIPBOARD_ID if state.panels.bottom_tab == 3 => state.panels.bottom_tab = 0,
            _ => {}
        }
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open => {
            state.plugin_manager = Some(PluginManagerUi::default());
            state.set_editor_keyboard(false);
        }
        Edit::Close => {
            state.plugin_manager = None;
            state.set_editor_keyboard(true);
        }
        Edit::Select(id) => {
            if let Some(ui) = &mut state.plugin_manager {
                ui.selected = Some(id);
            }
        }
        Edit::Filter(filter) => {
            if let Some(ui) = &mut state.plugin_manager {
                ui.filter = filter;
            }
        }
        Edit::Enable | Edit::Disable => {
            let enable = matches!(edit, Edit::Enable);
            let Some(id) = state
                .plugin_manager
                .as_ref()
                .and_then(|ui| ui.selected.clone())
            else {
                return Task::none();
            };
            set_enabled(state, &id, enable);
            let name = rows(state)
                .into_iter()
                .find(|row| row.id == id)
                .map_or(id, |row| row.name);
            state.status = format!(
                "Plugin {}: {name}",
                if enable { "abilitato" } else { "disabilitato" }
            );
        }
        Edit::OpenDir => {
            let dir = paths::plugins_dir();
            let _ = fs::create_dir_all(&dir);
            let _ = open_url(&dir.to_string_lossy());
            state.status = format!("Directory plugin: {}", dir.display());
        }
    }
    Task::none()
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.plugin_manager else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let all = rows(state);
    let filter = ui.filter.to_lowercase();
    let shown: Vec<&Row> = all
        .iter()
        .filter(|row| filter.is_empty() || row.name.to_lowercase().contains(&filter))
        .collect();
    let header = |label: &'static str, width: Length| {
        container(text(label).size(12).color(c.text_dim))
            .width(width)
            .padding(Padding::from([4.0, 6.0]))
    };
    let mut table = column![row![
        header("Nome", Length::Fill),
        header("Versione", Length::Fixed(80.0)),
        header("Abilitato", Length::Fixed(80.0)),
    ]]
    .spacing(0);
    for entry in &shown {
        let selected = ui.selected.as_deref() == Some(entry.id.as_str());
        let enabled = is_enabled(state, &entry.id);
        let cell = |value: String, width: Length| {
            container(
                text(value)
                    .size(12)
                    .color(if enabled { c.text } else { c.text_dim }),
            )
            .width(width)
            .padding(Padding::from([4.0, 6.0]))
        };
        table = table.push(
            mouse_area(
                container(row![
                    cell(entry.name.clone(), Length::Fill),
                    cell(entry.version.clone(), Length::Fixed(80.0)),
                    container(
                        text(if enabled { "✓" } else { "✗" })
                            .size(12)
                            .color(if enabled {
                                Color::from_rgb8(0x4c, 0xaf, 0x50)
                            } else {
                                Color::from_rgb8(0xe0, 0x5a, 0x4f)
                            })
                    )
                    .width(Length::Fixed(80.0))
                    .center_x(Length::Fixed(80.0))
                    .padding(Padding::from([4.0, 6.0])),
                ])
                .style(move |_| container::Style {
                    background: selected
                        .then_some(Background::Color(Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35))),
                    ..Default::default()
                }),
            )
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Msg::PluginManager(Edit::Select(entry.id.clone()))),
        );
    }
    let current = ui
        .selected
        .as_ref()
        .and_then(|id| all.iter().find(|row| &row.id == id));
    let detail = match current {
        Some(entry) => {
            let enabled = is_enabled(state, &entry.id);
            let permissions = if entry.capabilities.is_empty() {
                "nessuno".to_string()
            } else {
                entry
                    .capabilities
                    .iter()
                    .map(|capability| match *capability {
                        "fs" => "file",
                        "net" => "rete",
                        "process" => "processi esterni",
                        other => other,
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            format!(
                "Nome: {}\nVersione: {}\nAutore: {}\nStato: {}\nTipo: {}\nPermessi: {}\nComandi: {}\nId: {}\n\n{}",
                entry.name,
                entry.version,
                entry.author,
                if enabled { "Abilitato" } else { "Disabilitato" },
                entry.kind,
                permissions,
                entry.commands,
                entry.id,
                entry.description
            )
        }
        None => String::new(),
    };
    let enabled = current.map(|entry| is_enabled(state, &entry.id));
    let button = |label: &'static str, message: Option<Msg>| {
        let mut button = iced::widget::button(text(label).size(12))
            .padding(Padding::from([5.0, 12.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            button = button.on_press(message);
        }
        button
    };
    let right = column![
        text("Dettagli:").size(12).color(c.text_dim),
        container(scrollable(text(detail).size(12).color(c.text)).height(Length::Fill))
            .padding(8)
            .height(Length::Fill)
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
        row![
            button(
                "Abilita",
                (enabled == Some(false)).then_some(Msg::PluginManager(Edit::Enable))
            ),
            button(
                "Disabilita",
                (enabled == Some(true)).then_some(Msg::PluginManager(Edit::Disable))
            ),
            button(
                "Apri directory plugin",
                Some(Msg::PluginManager(Edit::OpenDir))
            ),
        ]
        .spacing(6),
    ]
    .spacing(6)
    .width(Length::FillPortion(3));
    let left = column![
        text_input("Filtra plugin…", &ui.filter)
            .style(qt_line_edit_style(c))
            .on_input(|value| Msg::PluginManager(Edit::Filter(value)))
            .size(12)
            .padding(Padding::from([4.0, 6.0])),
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
    ]
    .spacing(6)
    .width(Length::FillPortion(4));
    let panel = container(
        column![
            text("Gestione plugin").size(20).color(c.text),
            settings_divider(c),
            row![left, right].spacing(12).height(Length::Fill),
            row![
                text(format!(
                    "{} plugin, {} disabilitati",
                    all.len(),
                    all.iter().filter(|row| !is_enabled(state, &row.id)).count()
                ))
                .size(11)
                .color(c.text_dim),
                Space::new().width(Length::Fill),
                settings_button(c, "Chiudi", Msg::PluginManager(Edit::Close)),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(840.0))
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
    .on_press(Msg::PluginManager(Edit::Close))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    fn plugin_labels(state: &State) -> Vec<String> {
        let ctx = state.menu_context();
        menu::build(&ctx)
            .into_iter()
            .find(|menu| menu.title == "Plugin")
            .map(|menu| {
                menu.items
                    .iter()
                    .filter_map(|entry| match entry {
                        menu::Entry::Item { label, .. } | menu::Entry::Sub { label, .. } => {
                            Some(label.clone())
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn disabling_a_plugin_hides_it_and_survives_a_restart() {
        let env = Env::new("plugin-manager");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = run_action(&mut state, Action::PluginManager);
        assert!(state.plugin_manager.is_some() && state.dialog_open());
        let all = rows(&state);
        assert!(all.iter().any(|row| row.id == CLIPBOARD_ID));
        assert!(all.iter().any(|row| row.id == "oxipad.hex"));
        assert!(plugin_labels(&state).contains(&"Visualizzatore Hex".to_string()));

        for id in ["oxipad.hex", CLIPBOARD_ID] {
            let _ = update(&mut state, Edit::Select(id.into()));
            let _ = update(&mut state, Edit::Disable);
            assert!(!is_enabled(&state, id));
        }
        let labels = plugin_labels(&state);
        assert!(
            !labels.contains(&"Visualizzatore Hex".to_string()),
            "{labels:?}"
        );
        assert!(
            !labels.contains(&"Cronologia appunti".to_string()),
            "{labels:?}"
        );
        assert!(labels.contains(&"Database".to_string()), "{labels:?}");
        // I comandi di un plugin disabilitato non partono.
        let _ = super::super::update(
            &mut state,
            Msg::RunPlugin("oxipad.hex".into(), "hex_dump".into()),
        );
        assert!(state.status.contains("disabilitato"), "{}", state.status);

        // Persistenza: un nuovo stato con le stesse impostazioni.
        let settings_path = state.settings.path().to_path_buf();
        let reloaded = AppSettings::load_from(settings_path, None);
        assert!(
            reloaded
                .disabled_plugins()
                .contains(&"oxipad.hex".to_string())
        );

        let _ = update(&mut state, Edit::Select("oxipad.hex".into()));
        let _ = update(&mut state, Edit::Enable);
        assert!(plugin_labels(&state).contains(&"Visualizzatore Hex".to_string()));
        let _ = update(&mut state, Edit::Close);
        assert!(state.plugin_manager.is_none());
    }
}
