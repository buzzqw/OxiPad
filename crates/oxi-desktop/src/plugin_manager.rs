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
//!
//! Scheda «Catalogo» (punto 11 di oxi-note): indice firmato
//! (`plugin/catalog_url`), installazione, aggiornamento e disinstallazione
//! dei plugin WASM; tutto il controllo è in `oxi_plugin::catalog`.

use iced::widget::{column, row};
use oxi_plugin::catalog::{self, Catalog};

use super::*;

/// Plugin che OxiPad fornisce fuori dal registro (upstream erano plugin).
pub const CLIPBOARD_ID: &str = "oxipad.clipboard_history";
pub const PDF_ID: &str = "oxipad.pdf_viewer";

#[derive(Debug, Clone, Default)]
pub struct PluginManagerUi {
    pub selected: Option<String>,
    pub filter: String,
    /// Scheda «Catalogo» invece di «Installati».
    pub catalog_view: bool,
    pub catalog: Option<Catalog>,
    pub catalog_status: String,
    pub busy: bool,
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
    ShowInstalled,
    ShowCatalog,
    CatalogRefresh,
    CatalogLoaded(Result<Catalog, String>),
    Install(String),
    Installed(String, Result<String, String>),
    Uninstall(String),
    EncryptAlgorithm(&'static str),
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
            "Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256-CBC-HMAC-SHA512, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato."
        }
        "oxipad.git" => {
            "Pannello Git con status, log, diff, branch, commit, push/pull e integrazione GitHub/GitLab."
        }
        "oxipad.hex" => {
            "Visualizza e modifica il file corrente in esadecimale: ricerca e sostituzione di byte, annulla, salvataggio sicuro."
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
        Edit::ShowInstalled | Edit::ShowCatalog => {
            let show = matches!(edit, Edit::ShowCatalog);
            let first = state
                .plugin_manager
                .as_ref()
                .is_some_and(|ui| ui.catalog.is_none() && !ui.busy);
            if let Some(ui) = &mut state.plugin_manager {
                ui.catalog_view = show;
            }
            // Prima apertura del catalogo: si scarica subito.
            if show && first {
                return update(state, Edit::CatalogRefresh);
            }
        }
        Edit::CatalogRefresh => {
            let url = state.settings.plugin_catalog_url();
            let Some(ui) = &mut state.plugin_manager else {
                return Task::none();
            };
            let verifier = match Verifier::official() {
                Ok(verifier) => verifier,
                Err(_) => {
                    ui.catalog_status = "Chiave pubblica dei plugin non configurata in questa build: il catalogo non può essere verificato".to_string();
                    return Task::none();
                }
            };
            ui.busy = true;
            ui.catalog_status = format!("Scaricamento di {url}…");
            return background(
                move || catalog::load(&url, &verifier).map_err(|error| error.to_string()),
                |result| Msg::PluginManager(Edit::CatalogLoaded(result)),
            );
        }
        Edit::CatalogLoaded(result) => {
            let Some(ui) = &mut state.plugin_manager else {
                return Task::none();
            };
            ui.busy = false;
            match result {
                Ok(loaded) => {
                    ui.catalog_status =
                        format!("Catalogo verificato: {} plugin", loaded.plugins.len());
                    ui.catalog = Some(loaded);
                }
                Err(error) => ui.catalog_status = format!("Catalogo non disponibile: {error}"),
            }
        }
        Edit::Install(id) => {
            let url = state.settings.plugin_catalog_url();
            let Some(ui) = &mut state.plugin_manager else {
                return Task::none();
            };
            let Some(entry) = ui
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.plugins.iter().find(|entry| entry.id == id))
                .cloned()
            else {
                return Task::none();
            };
            let Ok(verifier) = Verifier::official() else {
                return Task::none();
            };
            ui.busy = true;
            ui.catalog_status = format!("Installazione di {}…", entry.name);
            let dir = paths::plugins_dir();
            return background(
                move || {
                    catalog::install(&url, &entry, &dir, &verifier)
                        .map(|_| entry.version.clone())
                        .map_err(|error| error.to_string())
                },
                move |result| Msg::PluginManager(Edit::Installed(id.clone(), result)),
            );
        }
        Edit::Installed(id, result) => {
            if let Some(ui) = &mut state.plugin_manager {
                ui.busy = false;
                ui.catalog_status = match &result {
                    Ok(version) => format!("Installato {} {}", id, version),
                    Err(error) => format!("Installazione non riuscita: {error}"),
                };
            }
            if result.is_ok() {
                reload_external(state);
            }
        }
        Edit::Uninstall(id) => {
            let result = catalog::uninstall(&paths::plugins_dir(), &id);
            if let Some(ui) = &mut state.plugin_manager {
                ui.catalog_status = match &result {
                    Ok(()) => format!("Disinstallato {}", id),
                    Err(error) => format!("Disinstallazione non riuscita: {error}"),
                };
            }
            reload_external(state);
        }
        Edit::EncryptAlgorithm(algorithm) => {
            state.set_encrypt_algorithm(algorithm);
            let label =
                crate::settings::encrypt_algorithm_label(state.settings.encrypt_algorithm());
            state.status = format!("{}: {label}", i18n::tr("Algoritmo"));
        }
    }
    Task::none()
}

/// Lavoro di rete o disco fuori dal thread dell'interfaccia.
fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(T) -> Msg + Send + 'static,
) -> Task<Msg> {
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    Task::perform(receiver, move |result| match result {
        Ok(value) => done(value),
        Err(_) => Msg::PluginManager(Edit::CatalogLoaded(Err("operazione interrotta".into()))),
    })
}

/// Ricarica i plugin WASM dopo un'installazione: attivi subito.
fn reload_external(state: &mut State) {
    state.external_plugins.clear();
    state.load_external_plugins();
}

/// Stato di una voce del catalogo rispetto a quanto installato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogState {
    Missing,
    Current,
    Outdated(String),
}

pub fn catalog_state(installed: Option<&str>, offered: &str) -> CatalogState {
    match installed {
        None => CatalogState::Missing,
        Some(version) if version == offered => CatalogState::Current,
        Some(version) => CatalogState::Outdated(version.to_string()),
    }
}

fn catalog_view<'a>(state: &'a State, ui: &'a PluginManagerUi, c: Chrome) -> Element<'a, Msg> {
    let dir = paths::plugins_dir();
    let mut list = column![].spacing(2);
    if let Some(loaded) = &ui.catalog {
        for entry in &loaded.plugins {
            let installed = catalog::installed_version(&dir, &entry.id);
            let status = catalog_state(installed.as_deref(), &entry.version);
            let action: Element<'_, Msg> = match (&status, ui.busy) {
                (_, true) => text("…").size(12).color(c.text_dim).into(),
                (CatalogState::Missing, false) => settings_button(
                    c,
                    "Installa",
                    Msg::PluginManager(Edit::Install(entry.id.clone())),
                ),
                (CatalogState::Outdated(_), false) => settings_button(
                    c,
                    "Aggiorna",
                    Msg::PluginManager(Edit::Install(entry.id.clone())),
                ),
                (CatalogState::Current, false) => settings_button(
                    c,
                    "Disinstalla",
                    Msg::PluginManager(Edit::Uninstall(entry.id.clone())),
                ),
            };
            let version = match &status {
                CatalogState::Outdated(old) => format!("{old} → {}", entry.version),
                _ => entry.version.clone(),
            };
            list = list.push(
                container(
                    row![
                        column![
                            text(entry.name.clone()).size(13).color(c.text),
                            text(entry.description.clone()).size(11).color(c.text_dim),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        text(version)
                            .size(12)
                            .color(c.text)
                            .width(Length::Fixed(120.0)),
                        action,
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding(Padding::from([4.0, 6.0])),
            );
        }
    }
    let _ = state;
    column![
        row![
            text(ui.catalog_status.clone())
                .size(12)
                .color(c.text_dim)
                .width(Length::Fill),
            settings_button(
                c,
                "Aggiorna catalogo",
                Msg::PluginManager(Edit::CatalogRefresh)
            ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
        container(scrollable(list).height(Length::Fill))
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
    .into()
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
        table = table.push(list_row_button(
            c,
            row![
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
            ],
            selected,
            Some(Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35)),
            Msg::PluginManager(Edit::Select(entry.id.clone())),
        ));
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
    let button = |label: &str, message: Option<Msg>| {
        let mut button = iced::widget::button(text(label.to_string()).size(12))
            .padding(Padding::from([5.0, 12.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            button = button.on_press(message);
        }
        button
    };
    let mut right = column![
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
    ];
    if current.is_some_and(|entry| entry.id == "oxipad.encrypt") {
        let algorithm = state.settings.encrypt_algorithm();
        right = right
            .push(text("Algoritmo").size(12).color(c.text_dim))
            .push(
                row![
                    button(
                        if algorithm == "aes-gcm" {
                            "● AES-256-GCM"
                        } else {
                            "○ AES-256-GCM"
                        },
                        Some(Msg::PluginManager(Edit::EncryptAlgorithm("aes-gcm"))),
                    ),
                    button(
                        if algorithm == "chacha20" {
                            "● ChaCha20-Poly1305"
                        } else {
                            "○ ChaCha20-Poly1305"
                        },
                        Some(Msg::PluginManager(Edit::EncryptAlgorithm("chacha20"))),
                    ),
                ]
                .spacing(6),
            )
            .push(row![button(
                if algorithm == "cbc-hmac" {
                    "● AES-256-CBC-HMAC-SHA512"
                } else {
                    "○ AES-256-CBC-HMAC-SHA512"
                },
                Some(Msg::PluginManager(Edit::EncryptAlgorithm("cbc-hmac"))),
            )]);
    }
    let right = right
        .push(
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
        )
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
            row![
                text("Gestione plugin").size(20).color(c.text),
                Space::new().width(Length::Fill),
                settings_button(c, "Installati", Msg::PluginManager(Edit::ShowInstalled)),
                settings_button(c, "Catalogo", Msg::PluginManager(Edit::ShowCatalog)),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            if ui.catalog_view {
                container(catalog_view(state, ui, c)).height(Length::Fill)
            } else {
                container(row![left, right].spacing(12).height(Length::Fill))
            },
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
    fn encrypt_plugin_exposes_the_algorithm_option() {
        let env = Env::new("plugin-encrypt-algorithm");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = run_action(&mut state, Action::PluginManager);
        let _ = update(&mut state, Edit::Select("oxipad.encrypt".into()));
        let _ = update(&mut state, Edit::EncryptAlgorithm("chacha20"));
        assert_eq!(state.settings.encrypt_algorithm(), "chacha20");
        assert_eq!(state.menu_context().crypto_algorithm, "chacha20");
        assert_eq!(
            state
                .plugin_panel_inputs
                .get(&(
                    "oxipad.encrypt".to_string(),
                    "encrypt".to_string(),
                    "algorithm".to_string()
                ))
                .map(String::as_str),
            Some("chacha20")
        );
        let settings_path = state.settings.path().to_path_buf();
        assert_eq!(
            AppSettings::load_from(settings_path, None).encrypt_algorithm(),
            "chacha20"
        );
        let _ = update(&mut state, Edit::EncryptAlgorithm("cbc-hmac"));
        assert_eq!(state.settings.encrypt_algorithm(), "cbc-hmac");
        assert_eq!(state.menu_context().crypto_algorithm, "cbc-hmac");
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
