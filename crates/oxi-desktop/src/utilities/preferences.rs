//! Dialogo Preferenze: schede, righe di impostazione e OK/Applica/Annulla.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::Preferences`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Close,
    Ok,
    Apply,
    TilingEdge(i64),
    UiScale(i64),
    TerminalPick(String),
    Tab(usize),
    Font(i64),
    TabWidth(i64),
    PreviewDelay(i64),
    ResetDefaults,
    FontFamilyPick(String),
    EncodingPick(String),
    LineEndingPick(String),
    TerminalPrompt,
    ExternalViewerPrompt,
    AutobackupDirPrompt,
    CwlPrompt,
    LspCommandsPrompt,
    LspToggle(&'static str),
    RecentMax(i64),
    Timeout(i64),
    OutputMax(i64),
    EdgeColumn(i64),
    TypewriterDeadzone(i64),
    DeferThreshold(i64),
    AutobackupInterval(i64),
    AutocompleteThreshold(i64),
    AutocompleteToggle(&'static str),
    FlPresetSelect(String),
    ShortcutProfile(String),
    Filter(String),
    SearchPick(usize),
    /// Pressione sulla barra del titolo: inizia lo spostamento.
    DragStart,
}

/// Spostamento del dialogo: segue i `Msg::Pointer` globali (attivi solo
/// durante il drag, vedi `pointer_followers_active`), rilascio = fine.
pub(crate) fn remember(state: &mut State, msg: &Msg) {
    match msg {
        Msg::Pointer(at) => {
            if let Some((grab, start)) = state.prefs_drag {
                state.prefs_offset = (start.0 + at.x - grab.0, start.1 + at.y - grab.1);
            }
        }
        Msg::PointerRelease | Msg::WindowUnfocused(_) => state.prefs_drag = None,
        _ => {}
    }
}

/// Spostamento consentito: il dialogo resta dentro la finestra.
fn clamp_offset(offset: (f32, f32), window: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    let max_x = ((window.0 - size.0) / 2.0).max(0.0);
    let max_y = ((window.1 - size.1) / 2.0).max(0.0);
    (offset.0.clamp(-max_x, max_x), offset.1.clamp(-max_y, max_y))
}

/// Annulla: le modifiche sono già visibili, quindi si rimette la copia.
pub(crate) fn cancel_preferences(state: &mut State) {
    if let Some(backup) = state.settings_backup.take() {
        let (settings, width) = *backup;
        state.settings = settings;
        state.panels.left_width = width;
        if let Err(error) = state.settings.save() {
            state.status = format!("Impostazioni non salvate: {error}");
        }
        state.apply_settings();
    }
    state.settings_open = false;
    state.set_editor_keyboard(true);
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::AutocompleteToggle(key) => {
            let current = state.settings.autocomplete_flag(key);
            state.settings.set_autocomplete(key, !current);
            state.status = format!("Autocompletamento ({key}): {}", !current);
        }
        Edit::Tab(tab) => state.settings_tab = tab.min(8),
        Edit::Filter(value) => state.prefs_filter = value,
        Edit::SearchPick(tab) => {
            state.settings_tab = tab.min(8);
            state.prefs_filter.clear();
        }
        Edit::FlPresetSelect(lang) => state.fl_preset = Some(lang),
        Edit::ShortcutProfile(label) => {
            if let Some(profile) = crate::keymaps::by_label(&label)
                && state.settings.set_shortcut_profile(profile.id)
            {
                crate::keymaps::install_editor_filter(profile.id);
                state.status = format!("Scorciatoie: profilo {label}");
            }
        }
        Edit::DragStart => state.prefs_drag = Some((state.pointer_pos, state.prefs_offset)),
        Edit::Close => cancel_preferences(state),
        Edit::Ok => {
            state.settings_backup = None;
            state.settings_open = false;
            state.set_editor_keyboard(true);
        }
        Edit::Apply => {
            state.settings_backup =
                Some(Box::new((state.settings.clone(), state.panels.left_width)));
            state.status = "Preferenze applicate".to_string();
        }
        Edit::TilingEdge(delta) => {
            let value = state.settings.tiling_edge_percent() + delta;
            state.settings.set_tiling_edge_percent(value);
        }
        Edit::UiScale(delta) => {
            return state.set_ui_scale(state.settings.ui_scale_percent() + delta);
        }
        Edit::TerminalPick(label) => {
            if let Some((_, command)) = TERMINALS.iter().find(|(name, _)| *name == label) {
                state.settings.set_terminal_cmd(command);
            }
        }
        Edit::Font(delta) => {
            let size = state.settings.font_size() + delta;
            state.settings.set_font_size(size);
            state.apply_settings();
        }
        Edit::TabWidth(delta) => {
            let width = state.settings.tab_width() as i64 + delta;
            state.settings.set_tab_width(width);
            state.apply_settings();
        }
        Edit::PreviewDelay(delta) => {
            let value = state.settings.preview_delay_ms() as i64 + delta;
            state.settings.set_preview_delay_ms(value);
        }
        Edit::ResetDefaults => {
            state.settings.reset_to_defaults();
            // Anche le impostazioni del formatter (file separato) tornano
            // ai default; profili di compilazione e sessione restano.
            let defaults = FormatterSettings::default();
            let _ = save_formatter_settings(&defaults);
            state.fmt_commands = formatter_commands_aligned(&defaults);
            state.fmt_saved_commands = defaults.commands.clone();
            state.fmt_draft_on_save = defaults.format_on_save;
            state.fmt_saved_on_save = defaults.format_on_save;
            state.apply_settings();
            state.status = "Impostazioni ripristinate ai valori predefiniti".to_string();
        }
        Edit::RecentMax(delta) => {
            let value = state.settings.recent_max() as i64 + delta;
            state.settings.set_recent_max(value);
            state.status = format!("File recenti max: {}", state.settings.recent_max());
        }
        Edit::Timeout(delta) => {
            let value = state.settings.build_timeout() as i64 + delta;
            state.settings.set_build_timeout(value);
            state.status = match state.settings.build_timeout() {
                0 => "Timeout compilazione: disattivato".to_string(),
                secs => format!("Timeout compilazione: {secs} s"),
            };
        }
        Edit::OutputMax(delta) => {
            let value = state.settings.build_output_max_lines() as i64 + delta;
            state.settings.set_build_output_max_lines(value);
            state.status = format!(
                "Max righe output build: {}",
                state.settings.build_output_max_lines()
            );
        }
        Edit::EdgeColumn(delta) => {
            let value = state.settings.edge_column() as i64 + delta;
            state.settings.set_edge_column(value);
            state.apply_settings();
            let column = state.settings.edge_column();
            state.status = if column == 0 {
                "Colonna guida: disattivata".to_string()
            } else {
                format!("Colonna guida: {column}")
            };
        }
        Edit::TypewriterDeadzone(delta) => {
            let value = state.settings.typewriter_deadzone() as i64 + delta;
            state.settings.set_typewriter_deadzone(value);
            state.apply_settings();
            state.status = format!(
                "Zona morta dattilografo: {} righe",
                state.settings.typewriter_deadzone()
            );
        }
        Edit::DeferThreshold(delta) => {
            let value = state.settings.defer_tabs_threshold_mb() + delta;
            state.settings.set_defer_tabs_threshold_mb(value);
            state.status = format!(
                "Differisci tab sotto: {} MB",
                state.settings.defer_tabs_threshold_mb()
            );
        }
        Edit::AutobackupInterval(delta) => {
            let value = state.settings.autobackup_interval_min() + delta;
            state.settings.set_autobackup_interval_min(value);
            state.last_autobackup = Some(Instant::now());
            state.status = format!(
                "Intervallo autobackup: {} min",
                state.settings.autobackup_interval_min()
            );
        }
        Edit::AutocompleteThreshold(delta) => {
            let value = state.settings.autocomplete_threshold() + delta;
            state.settings.set_autocomplete_threshold(value);
            state.status = format!(
                "Autocompletamento dopo: {} caratteri",
                state.settings.autocomplete_threshold()
            );
        }
        Edit::EncodingPick(name) => {
            state.settings.set_default_encoding(&name);
            state.status = format!("Encoding predefinito: {name}");
        }
        Edit::LineEndingPick(name) => {
            state.settings.set_default_line_ending_pref(&name);
            state.apply_settings();
            state.status = format!("Line ending predefinito: {name}");
        }
        Edit::TerminalPrompt => {
            state.prompt = Some(Prompt {
                title: "Comando terminale esterno".to_string(),
                hint: "Es. gnome-terminal --working-directory={DIR} (vuoto = automatico)"
                    .to_string(),
                value: state.settings.terminal_cmd().clone(),
                kind: PromptKind::TerminalCmd,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Edit::ExternalViewerPrompt => {
            state.prompt = Some(Prompt {
                title: "Visualizzatore PDF esterno".to_string(),
                hint: "Es. zathura {PDF} (vuoto = predefinito)".to_string(),
                value: state.settings.preview_external_viewer().unwrap_or_default(),
                kind: PromptKind::ExternalViewer,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Edit::AutobackupDirPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory autobackup".to_string(),
                hint: "Cartella dei backup periodici (vuoto = accanto al file)".to_string(),
                value: state.settings.autobackup_dir().clone(),
                kind: PromptKind::AutobackupDir,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Edit::CwlPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory CWL".to_string(),
                hint: "Directory separate da ; o :".to_string(),
                value: state.settings.cwl_directories().join(";"),
                kind: PromptKind::CwlDirs,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Edit::LspCommandsPrompt => {
            state.prompt = Some(Prompt {
                title: "Comandi LSP".to_string(),
                hint: "est=comando separati da ; (es. rs=rust-analyzer; go=gopls; ts=typescript-language-server --stdio)".to_string(),
                value: state.settings.lsp_commands(),
                kind: PromptKind::LspCommands,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Edit::LspToggle(key) => {
            let value = state.settings.toggle_lsp_flag(key);
            state.status = format!(
                "LSP {}: {}",
                match key {
                    "diagnostics" => "diagnostica al salvataggio",
                    "semantic" => "semantic tokens",
                    "inlay" => "inlay hints",
                    "format" => "formattazione al salvataggio",
                    _ => key,
                },
                if value { "attivo" } else { "disattivo" }
            );
        }
        Edit::FontFamilyPick(name) => {
            let family = if name == AUTO_FONT { "" } else { name.as_str() };
            state.settings.set_font_family(Some(family));
            state.apply_settings();
        }
    }
    Task::none()
}

/// Catalogo leggero delle impostazioni per la ricerca rapida nel dialogo.
const SEARCH_INDEX: &[(&str, &str, usize)] = &[
    (
        "dimensione carattere font size editor",
        "Dimensione carattere",
        0,
    ),
    ("famiglia carattere font family", "Famiglia carattere", 0),
    ("larghezza tab tab width", "Larghezza tab", 0),
    ("a capo automatico word wrap", "A capo automatico", 0),
    ("minimappa minimap", "Minimappa", 0),
    ("numeri di riga line numbers", "Numeri di riga", 0),
    ("modalita vim vim mode", "Modalità Vim", 0),
    ("colonna guida edge column", "Colonna guida", 0),
    ("colonna guide tiling split", "Divisione editor", 0),
    ("tema theme aspetto", "Tema", 1),
    ("tema sistema follow system", "Segui tema di sistema", 1),
    ("contrasto wcag contrast", "Contrasto minimo", 1),
    ("zoom interfaccia ui scale", "Zoom interfaccia", 1),
    ("barra strumenti toolbar", "Barra degli strumenti", 1),
    ("barra stato status bar", "Barra di stato", 1),
    (
        "titolo percorso completo window title",
        "Percorso completo nel titolo",
        1,
    ),
    ("codifica encoding file", "Codifica predefinita", 2),
    ("fine riga line ending eol", "Fine riga predefinito", 2),
    ("backup salvataggio save", "Backup al salvataggio", 2),
    ("autosalvataggio autosave", "Autosalvataggio", 2),
    ("recupero crash recovery", "Recupero dopo arresto", 2),
    ("file recenti recent files", "File recenti massimi", 2),
    (
        "sessione session ripristino restore",
        "Ripristino sessione",
        2,
    ),
    ("completamento autocomplete", "Abilita completamento", 3),
    ("snippet", "Snippet", 3),
    (
        "lsp server comandi comando",
        "Comandi LSP per linguaggio",
        3,
    ),
    ("lsp diagnostica semantic inlay", "Diagnostica LSP", 3),
    (
        "formattazione salvataggio format on save",
        "Formatta al salvataggio",
        3,
    ),
    ("anteprima preview ritardo delay", "Ritardo anteprima", 4),
    (
        "sincronizzazione cursore sync",
        "Sincronizzazione cursore",
        4,
    ),
    ("synctex inverso clic pdf", "SyncTeX inverso", 4),
    ("mermaid diagrammi", "Mermaid", 4),
    ("pdftoppm poppler pdf", "Poppler (pdftoppm)", 4),
    (
        "visualizzatore pdf esterno",
        "Visualizzatore PDF esterno",
        4,
    ),
    (
        "compilazione build salva prima",
        "Salva prima di compilare",
        5,
    ),
    (
        "compilazione automatica save build",
        "Compila al salvataggio",
        5,
    ),
    ("errori unificati unified errors", "Errori unificati", 5),
    ("timeout compilazione", "Timeout compilazione", 5),
    ("terminale terminale esterno", "Terminale esterno", 5),
    (
        "lista funzioni function list preset",
        "Lista delle funzioni",
        6,
    ),
    ("lingua language interfaccia", "Lingua", 8),
    ("scorciatoie shortcut profilo", "Profilo scorciatoie", 8),
    (
        "layout latex texstudio apertura file tex",
        "Layout LaTeX all'apertura di file .tex",
        1,
    ),
    ("languagetool grammatica", "LanguageTool", 8),
    ("formatter", "Formatter", 8),
    ("ai provider modello chiave", "AI", 7),
];

/// Ricerca nel catalogo delle impostazioni: `(etichetta, scheda)`.
pub(crate) fn search_settings(query: &str) -> Vec<(&'static str, usize)> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = needle.split_whitespace().collect();
    SEARCH_INDEX
        .iter()
        .filter(|(keys, label, _)| {
            let hay = format!("{} {}", keys.to_lowercase(), label.to_lowercase());
            terms.iter().all(|term| hay.contains(term))
        })
        .map(|(_, label, tab)| (*label, *tab))
        .collect()
}

/// Menu contestuale dell'editor (click destro): azioni su
/// selezione e marchi, ancorato al punto del click.
/// Menu popup contestuale generico (outline, file browser, clipboard,
/// toolbar, risultati): ancorato all'ultima posizione del mouse.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let settings = &state.settings;
    let c = chrome(state);
    // Nomi e ordine di `ui/settings_dialog.py`; «AI» è un'aggiunta di
    // OxiPad e va in coda (l'indice resta quello del `match` sotto).
    let tab_names = [
        (0, "Editor"),
        (1, "Aspetto"),
        (2, "File"),
        (3, "Autocompletamento"),
        (4, "Anteprima"),
        (5, "Compilazione"),
        (6, "Lista delle funzioni"),
        (8, "Lingua"),
        (7, "AI"),
    ];
    // Linguette larghe quanto il testo, come QTabBar: con larghezze
    // uguali «Completamento» debordava sulla linguetta accanto.
    let mut tab_row = row![].spacing(2);
    for (index, name) in tab_names {
        let active = state.settings_tab == index;
        tab_row = tab_row.push(
            iced::widget::button(
                container(text(name).size(12).color(c.text))
                    .align_x(iced::Alignment::Center)
                    .padding(Padding::from([5.0, 10.0])),
            )
            .padding(0)
            .on_press(Msg::Preferences(Edit::Tab(index)))
            .style(move |_, status| {
                let bg = if active {
                    c.panel
                } else if matches!(status, iced::widget::button::Status::Hovered) {
                    c.panel_alt
                } else {
                    c.tab_idle
                };
                iced::widget::button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: c.text,
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: iced::border::Radius {
                            top_left: 6.0,
                            top_right: 6.0,
                            bottom_right: 0.0,
                            bottom_left: 0.0,
                        },
                    },
                    ..Default::default()
                }
            }),
        );
    }
    let filter_input = row![
        text_input("Cerca impostazioni…", &state.prefs_filter)
            .style(qt_line_edit_style(c))
            .on_input(|value| Msg::Preferences(Edit::Filter(value)))
            .size(12)
            .padding(Padding::from([4.0, 8.0]))
            .width(Length::Fill),
        if state.prefs_filter.is_empty() {
            Space::new().width(Length::Fixed(0.0)).into()
        } else {
            settings_button(c, "✕", Msg::Preferences(Edit::Filter(String::new())))
        },
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    let mut body = column![].spacing(8);
    let results = search_settings(&state.prefs_filter);
    if !state.prefs_filter.trim().is_empty() {
        if results.is_empty() {
            body = body.push(
                text("Nessuna impostazione corrisponde alla ricerca")
                    .size(12)
                    .color(c.text_dim),
            );
        } else {
            for (label, tab) in results {
                let tab_name = tab_names
                    .iter()
                    .find(|(index, _)| *index == tab)
                    .map_or("", |(_, name)| *name);
                body = body.push(list_row_button(
                    c,
                    container(
                        row![
                            text(label).size(13).color(c.text).width(Length::Fill),
                            text(tab_name).size(11).color(c.text_dim),
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                    )
                    .padding(Padding::from([6.0, 8.0]))
                    .width(Length::Fill),
                    false,
                    Some(c.tab_active),
                    Msg::Preferences(Edit::SearchPick(tab)),
                ));
            }
        }
    } else {
        match state.settings_tab {
            0 => {
                body = body.push(settings_group(
                    c,
                    "Editor",
                    column![
                        settings_numeric_row(
                            c,
                            "Dimensione carattere",
                            settings.font_size().to_string(),
                            Msg::Preferences(Edit::Font(-1)),
                            Msg::Preferences(Edit::Font(1)),
                        ),
                        settings_numeric_row(
                            c,
                            "Larghezza tab",
                            settings.tab_width().to_string(),
                            Msg::Preferences(Edit::TabWidth(-1)),
                            Msg::Preferences(Edit::TabWidth(1)),
                        ),
                        settings_numeric_row(
                            c,
                            "Larghezza pannello laterale",
                            state.panels.left_width.to_string(),
                            Msg::SettingsLeftWidth(-20),
                            Msg::SettingsLeftWidth(20),
                        ),
                        choice_row(
                            c,
                            "Famiglia carattere",
                            std::iter::once(AUTO_FONT.to_string())
                                .chain(state.mono_fonts.iter().cloned())
                                .collect(),
                            settings
                                .font_family()
                                .unwrap_or_else(|| AUTO_FONT.to_string()),
                            |value| Msg::Preferences(Edit::FontFamilyPick(value))
                        ),
                        settings_toggle_row(
                            c,
                            "Numeri di riga",
                            settings.show_line_numbers(),
                            SettingKind::LineNumbers
                        ),
                        settings_toggle_row(
                            c,
                            "Word wrap",
                            settings.word_wrap(),
                            SettingKind::WordWrap
                        ),
                        settings_toggle_row(
                            c,
                            "Minimap",
                            settings.show_minimap(),
                            SettingKind::Minimap
                        ),
                        settings_toggle_row(
                            c,
                            "Sezione corrente in alto",
                            settings.sticky_scroll(),
                            SettingKind::StickyScroll
                        ),
                        settings_toggle_row(
                            c,
                            "Usa tabulazioni (invece di spazi)",
                            settings.use_tabs(),
                            SettingKind::UseTabs
                        ),
                        settings_toggle_row(
                            c,
                            "Indentazione automatica",
                            settings.auto_indent(),
                            SettingKind::AutoIndent
                        ),
                        settings_toggle_row(
                            c,
                            "Abilita modalità Vim",
                            settings.vim_mode_enabled(),
                            SettingKind::VimMode
                        ),
                        settings_numeric_row(
                            c,
                            "Colonna guida (0 = spenta)",
                            settings.edge_column().to_string(),
                            Msg::Preferences(Edit::EdgeColumn(-1)),
                            Msg::Preferences(Edit::EdgeColumn(1)),
                        ),
                        settings_numeric_row(
                            c,
                            "Zona morta dattilografo (righe)",
                            settings.typewriter_deadzone().to_string(),
                            Msg::Preferences(Edit::TypewriterDeadzone(-1)),
                            Msg::Preferences(Edit::TypewriterDeadzone(1)),
                        ),
                        settings_divider(c),
                        text("Editor tiling").size(12).color(c.text_dim),
                        settings_toggle_row(
                            c,
                            "Dividi l'editor trascinando i file sui bordi",
                            settings.tiling_enabled(),
                            SettingKind::Tiling
                        ),
                        settings_numeric_row(
                            c,
                            "Zona di split (%)",
                            settings.tiling_edge_percent().to_string(),
                            Msg::Preferences(Edit::TilingEdge(-5)),
                            Msg::Preferences(Edit::TilingEdge(5)),
                        ),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            1 => {
                body = body.push(settings_group(
                    c,
                    "Aspetto",
                    column![
                        row![
                            text("Tema attivo")
                                .size(14)
                                .color(c.text)
                                .width(Length::Fill),
                            text(settings.theme_name()).size(12).color(c.text_dim),
                            settings_button(c, "Scegli tema…", Msg::ThemeChoose),
                            settings_button(c, "Importa…", Msg::ThemeImport),
                            settings_button(c, "Esporta…", Msg::ThemeExport),
                            settings_button(c, "Modifica tema…", Msg::ThemeEditorOpen),
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                        settings_toggle_row(
                            c,
                            "Segui tema di sistema",
                            settings.follow_system_theme(),
                            SettingKind::FollowSystemTheme,
                        ),
                        settings_toggle_row(c, "Toolbar", settings.toolbar(), SettingKind::Toolbar),
                        settings_toggle_row(
                            c,
                            "Percorso completo nella barra del titolo",
                            settings.window_title_full_path(),
                            SettingKind::WindowTitleFullPath,
                        ),
                        settings_toggle_row(
                            c,
                            "All'apertura di un file .tex attiva il layout LaTeX (stile TeXstudio)",
                            settings.latex_layout_on_open(),
                            SettingKind::LatexLayoutOnOpen,
                        ),
                        text("Apre Structure e Include a sinistra, Build in basso e Preview PDF a destra.")
                            .size(11)
                            .color(c.text_dim),
                        settings_divider(c),
                        text("Accessibilità").size(12).color(c.text_dim),
                        settings_numeric_row(
                            c,
                            "Zoom dell'interfaccia (%)",
                            settings.ui_scale_percent().to_string(),
                            Msg::Preferences(Edit::UiScale(-10)),
                            Msg::Preferences(Edit::UiScale(10)),
                        ),
                        settings_toggle_row(
                            c,
                            "Contrasto minimo WCAG AA (testo e sintassi ≥ 4,5:1)",
                            settings.min_contrast(),
                            SettingKind::MinContrast,
                        ),
                        settings_toggle_row(
                            c,
                            "Statusbar",
                            settings.statusbar(),
                            SettingKind::Statusbar
                        ),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            2 => {
                body = body.push(settings_group(
                    c,
                    "File",
                    column![
                        choice_row(
                            c,
                            "Encoding predefinito",
                            [
                                "UTF-8",
                                "UTF-8-BOM",
                                "Latin-1",
                                "CP1252",
                                "GB2312",
                                "UTF-16"
                            ]
                            .iter()
                            .map(|v| v.to_string())
                            .collect(),
                            settings.default_encoding(),
                            |value| Msg::Preferences(Edit::EncodingPick(value))
                        ),
                        choice_row(
                            c,
                            "Line ending predefinito",
                            ["LF", "CRLF", "CR"].iter().map(|v| v.to_string()).collect(),
                            settings.default_line_ending_name().to_string(),
                            |value| Msg::Preferences(Edit::LineEndingPick(value))
                        ),
                        settings_toggle_row(
                            c,
                            "Crea backup al salvataggio (.bak)",
                            settings.backup_on_save(),
                            SettingKind::BackupOnSave
                        ),
                        settings_toggle_row(
                            c,
                            "Rimuovi spazi in coda al salvataggio",
                            settings.trim_trailing_on_save(),
                            SettingKind::TrimTrailing
                        ),
                        settings_toggle_row(
                            c,
                            "Aggiungi nuova riga a fine file",
                            settings.add_newline_eof(),
                            SettingKind::AddNewlineEof
                        ),
                        settings_toggle_row(
                            c,
                            "Autosave alla perdita di focus",
                            settings.autosave_on_focus_loss(),
                            SettingKind::AutosaveOnFocusLoss
                        ),
                        settings_toggle_row(
                            c,
                            "Ricarica file modificati su disco",
                            settings.autoreload_on_change(),
                            SettingKind::AutoreloadOnChange
                        ),
                        settings_toggle_row(
                            c,
                            "Carica i documenti solo all'attivazione (sessione)",
                            settings.defer_session_tabs(),
                            SettingKind::DeferSessionTabs
                        ),
                        settings_numeric_row(
                            c,
                            "Differisci i tab sotto (MB, 0 = mai)",
                            settings.defer_tabs_threshold_mb().to_string(),
                            Msg::Preferences(Edit::DeferThreshold(-1)),
                            Msg::Preferences(Edit::DeferThreshold(1)),
                        ),
                        settings_numeric_row(
                            c,
                            "Numero massimo file recenti",
                            settings.recent_max().to_string(),
                            Msg::Preferences(Edit::RecentMax(-5)),
                            Msg::Preferences(Edit::RecentMax(5)),
                        ),
                        settings_toggle_row(
                            c,
                            "Ripristino dopo arresto anomalo (ogni 30 s)",
                            settings.crash_recovery(),
                            SettingKind::CrashRecovery
                        ),
                        settings_toggle_row(
                            c,
                            "Autobackup periodico dei buffer modificati",
                            settings.autobackup_enabled(),
                            SettingKind::AutobackupEnabled
                        ),
                        settings_toggle_row(
                            c,
                            "Autosave nella directory di backup",
                            settings.autosave_to_backup(),
                            SettingKind::AutosaveToBackup
                        ),
                        settings_numeric_row(
                            c,
                            "Intervallo autobackup (minuti)",
                            settings.autobackup_interval_min().to_string(),
                            Msg::Preferences(Edit::AutobackupInterval(-1)),
                            Msg::Preferences(Edit::AutobackupInterval(1)),
                        ),
                        combo_row(
                            c,
                            "Directory autobackup",
                            if settings.autobackup_dir().is_empty() {
                                "accanto al file".to_string()
                            } else {
                                settings.autobackup_dir()
                            },
                            Msg::Preferences(Edit::AutobackupDirPrompt)
                        ),
                        settings_divider(c),
                        text("Sessione").size(12).color(c.text_dim),
                        settings_toggle_row(
                            c,
                            "Ripristina sessione",
                            settings.restore_session(),
                            SettingKind::RestoreSession
                        ),
                        settings_toggle_row(
                            c,
                            "Ripristina buffer non salvati",
                            settings.restore_unsaved_buffers(),
                            SettingKind::RestoreUnsaved
                        ),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            3 => {
                body = body.push(settings_group(
                    c,
                    "Autocompletamento",
                    column![
                        settings_toggle_row(
                            c,
                            "Abilita autocompletamento",
                            settings.autocomplete_enabled(),
                            SettingKind::AutocompleteEnabled
                        ),
                        row![
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Parole da tutti i tab",
                                    if settings.autocomplete_flag("cross_tab") {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::AutocompleteToggle("cross_tab")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Snippet",
                                    if settings.autocomplete_flag("snippets") {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::AutocompleteToggle("snippets")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Dizionari API",
                                    if settings.autocomplete_flag("api_dict") {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::AutocompleteToggle("api_dict")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} LSP",
                                    if settings.autocomplete_flag("lsp") {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::AutocompleteToggle("lsp")),
                            ),
                        ]
                        .spacing(8),
                        settings_numeric_row(
                            c,
                            "Attiva dopo (caratteri)",
                            settings.autocomplete_threshold().to_string(),
                            Msg::Preferences(Edit::AutocompleteThreshold(-1)),
                            Msg::Preferences(Edit::AutocompleteThreshold(1)),
                        ),
                        combo_row(
                            c,
                            "Directory CWL (latex/cwl_directories)",
                            settings.cwl_directories().join("; "),
                            Msg::Preferences(Edit::CwlPrompt)
                        ),
                        combo_row(
                            c,
                            "Comandi LSP (lsp/commands)",
                            settings.lsp_commands(),
                            Msg::Preferences(Edit::LspCommandsPrompt)
                        ),
                        row![
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Diagnostica LSP al salvataggio",
                                    if settings.lsp_diagnostics_on_save() {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::LspToggle("diagnostics")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Semantic tokens LSP",
                                    if settings.lsp_semantic_tokens() {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::LspToggle("semantic")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Inlay hints LSP (fine riga)",
                                    if settings.lsp_inlay_hints() {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::LspToggle("inlay")),
                            ),
                            dynamic_button(
                                c,
                                &format!(
                                    "{} Formattazione LSP al salvataggio",
                                    if settings.lsp_format_on_save() {
                                        "●"
                                    } else {
                                        "○"
                                    }
                                ),
                                Msg::Preferences(Edit::LspToggle("format")),
                            ),
                        ]
                        .spacing(8),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            4 => {
                body = body.push(settings_group(
                    c,
                    "Anteprima",
                    column![
                        settings_numeric_row(
                            c,
                            "Ritardo anteprima (ms)",
                            settings.preview_delay_ms().to_string(),
                            Msg::Preferences(Edit::PreviewDelay(-100)),
                            Msg::Preferences(Edit::PreviewDelay(100)),
                        ),
                        settings_toggle_row(
                            c,
                            "Sincronizzazione cursore ↔ anteprima",
                            settings.preview_sync_cursor(),
                            SettingKind::PreviewSyncCursor
                        ),
                        settings_toggle_row(
                            c,
                            "Clic nel PDF → sorgente (SyncTeX inverso)",
                            settings.preview_sync_reverse(),
                            SettingKind::PreviewSyncReverse
                        ),
                        settings_toggle_row(
                            c,
                            "Rendering diagrammi Mermaid",
                            settings.preview_mermaid(),
                            SettingKind::PreviewMermaid
                        ),
                        settings_toggle_row(
                            c,
                            "Usa Poppler (pdftoppm) per l'anteprima PDF",
                            settings.preview_renderer() == "pdftoppm",
                            SettingKind::PreviewRenderer
                        ),
                        settings_toggle_row(
                            c,
                            "Comandi/ambienti definiti nel documento (LaTeX)",
                            settings.latex_user_constructs(),
                            SettingKind::LatexUserConstructs
                        ),
                        row![
                            text("Sfondo area PDF")
                                .size(13)
                                .color(c.text)
                                .width(Length::Fill),
                            settings_button(
                                c,
                                "Cambia sfondo PDF",
                                Msg::SettingToggle(SettingKind::PdfCanvasCycle)
                            ),
                        ]
                        .spacing(8)
                        .align_y(iced::Alignment::Center),
                        combo_row(
                            c,
                            "Visualizzatore PDF esterno",
                            settings
                                .preview_external_viewer()
                                .unwrap_or_else(|| "predefinito".to_string()),
                            Msg::Preferences(Edit::ExternalViewerPrompt)
                        ),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            5 => {
                body = body.push(settings_group(
                    c,
                    "Build",
                    column![
                        settings_toggle_row(
                            c,
                            "Salva prima di compilare",
                            settings.save_before_build(),
                            SettingKind::SaveBeforeBuild
                        ),
                        settings_toggle_row(
                            c,
                            "Rispetta % !TEX program",
                            settings.respect_magic_program(),
                            SettingKind::RespectMagicProgram
                        ),
                        settings_toggle_row(
                            c,
                            "Tieni sempre visibile il pannello di output",
                            settings.panel_always(),
                            SettingKind::PanelAlways
                        ),
                        settings_toggle_row(
                            c,
                            "Compila automaticamente al salvataggio",
                            settings.trigger_on_save(),
                            SettingKind::TriggerOnSave
                        ),
                        settings_toggle_row(
                            c,
                            "Errori unificati (LSP + Build)",
                            settings.unified_errors(),
                            SettingKind::UnifiedErrors
                        ),
                        settings_toggle_row(
                            c,
                            "Riesegui automaticamente LaTeX se servono più passaggi",
                            settings.auto_rerun(),
                            SettingKind::AutoRerun
                        ),
                        settings_numeric_row(
                            c,
                            "Timeout compilazione (s, 0 = mai)",
                            settings.build_timeout().to_string(),
                            Msg::Preferences(Edit::Timeout(-30)),
                            Msg::Preferences(Edit::Timeout(30)),
                        ),
                        settings_numeric_row(
                            c,
                            "Max righe output",
                            settings.build_output_max_lines().to_string(),
                            Msg::Preferences(Edit::OutputMax(-1000)),
                            Msg::Preferences(Edit::OutputMax(1000)),
                        ),
                        settings_divider(c),
                        text("Terminale esterno").size(12).color(c.text_dim),
                        choice_row(
                            c,
                            "Terminale",
                            TERMINALS.iter().map(|(name, _)| name.to_string()).collect(),
                            TERMINALS
                                .iter()
                                .find(|(_, command)| *command == settings.terminal_cmd())
                                .map_or(String::new(), |(name, _)| name.to_string()),
                            |value| Msg::Preferences(Edit::TerminalPick(value))
                        ),
                        combo_row(
                            c,
                            "Comando personalizzato ({DIR} = cartella)",
                            if settings.terminal_cmd().is_empty() {
                                "automatico (pannello interno)".to_string()
                            } else {
                                settings.terminal_cmd()
                            },
                            Msg::Preferences(Edit::TerminalPrompt)
                        ),
                    ]
                    .spacing(8)
                    .into(),
                ));
            }
            6 => {
                // Come upstream: preset selezionabili (nome, estensioni,
                // numero di pattern) e, sotto, i pattern del solo preset
                // scelto, nascosti per-linguaggio.
                let presets = function_presets::bundled_presets();
                let preset_rows = presets.iter().fold(
                    column![].spacing(2).width(Length::Fill),
                    |rows, preset| {
                        let disabled = settings.disabled_presets().contains(&preset.language);
                        let name = if preset.display_name.is_empty() {
                            preset.language.as_str()
                        } else {
                            preset.display_name.as_str()
                        };
                        let label = format!(
                            "{} ({}) — {} pattern",
                            name,
                            preset.extensions.join(", "),
                            preset.patterns.len()
                        );
                        let selected = state.fl_preset.as_deref() == Some(preset.language.as_str());
                        rows.push(
                            row![
                                dynamic_button(
                                    c,
                                    if disabled { "○" } else { "●" },
                                    Msg::FlPresetToggle(preset.language.clone()),
                                ),
                                list_row_button(
                                    c,
                                    container(text(label).size(12).color(c.text))
                                        .width(Length::Fill)
                                        .padding(Padding::from([4.0, 8.0])),
                                    selected,
                                    Some(c.tab_active),
                                    Msg::Preferences(Edit::FlPresetSelect(preset.language.clone())),
                                ),
                            ]
                            .spacing(4)
                            .align_y(iced::alignment::Vertical::Center),
                        )
                    },
                );
                let (kinds_title, kinds_rows) = match presets
                    .iter()
                    .find(|preset| state.fl_preset.as_deref() == Some(preset.language.as_str()))
                {
                    Some(preset) => {
                        let hidden = settings.hidden_kinds_for(&preset.language);
                        let mut seen: Vec<&str> = Vec::new();
                        let mut rows = column![].spacing(2).width(Length::Fill);
                        for pattern in &preset.patterns {
                            if pattern.kind.is_empty() || seen.contains(&pattern.kind.as_str()) {
                                continue;
                            }
                            seen.push(pattern.kind.as_str());
                            let is_hidden = hidden.contains(&pattern.kind);
                            let label = if pattern.icon.is_empty() {
                                crate::outline::kind_label(&pattern.kind)
                            } else {
                                format!(
                                    "{}  {}",
                                    pattern.icon,
                                    crate::outline::kind_label(&pattern.kind)
                                )
                            };
                            rows = rows.push(list_row_button(
                                c,
                                container(
                                    row![
                                        text(if is_hidden { "○" } else { "●" })
                                            .size(12)
                                            .color(c.text),
                                        text(label).size(12).color(c.text),
                                    ]
                                    .spacing(8)
                                    .align_y(iced::alignment::Vertical::Center),
                                )
                                .width(Length::Fill)
                                .padding(Padding::from([4.0, 8.0])),
                                false,
                                None,
                                Msg::FunctionListToggleKind(
                                    preset.language.clone(),
                                    pattern.kind.clone(),
                                ),
                            ));
                        }
                        let name = if preset.display_name.is_empty() {
                            preset.language.as_str()
                        } else {
                            preset.display_name.as_str()
                        };
                        (format!("Pattern visibili — {name}"), rows)
                    }
                    None => (
                        "Pattern visibili".to_string(),
                        column![
                            text("Seleziona un preset per configurare i pattern visibili.")
                                .size(12)
                                .color(c.text_dim)
                        ],
                    ),
                };
                body = body.push(settings_group(
                c,
                "Preset disponibili",
                column![
                    text("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio. Clicca su un preset per configurare quali pattern mostrare.")
                        .size(11)
                        .color(c.text_dim)
                        .width(Length::Fill),
                    scrollable(preset_rows)
                        .width(Length::Fill)
                        .height(Length::Fixed(180.0)),
                    settings_toggle_row(
                        c,
                        "Parser di progetto per LaTeX multi-file",
                        settings.latex_prefer_project_parser(),
                        SettingKind::LatexProjectParser
                    ),
                ]
                .spacing(8)
                .into(),
            ));
                body = body.push(settings_group(
                    c,
                    &kinds_title,
                    scrollable(kinds_rows)
                        .width(Length::Fill)
                        .height(Length::Fixed(220.0))
                        .into(),
                ));
            }
            7 => {
                body = body.push(settings_group(
                c,
                "AI",
                column![
                    {
                        let endpoint = settings.ai_endpoint();
                        let service = ai_form::preset_for(&endpoint)
                            .map_or(ai_form::CUSTOM, |preset| preset.name);
                        let endpoint = ai_form::effective_endpoint(&endpoint);
                        text(format!("Servizio: {service} — {endpoint}"))
                        .size(12)
                        .color(c.text)
                    },
                    {
                        let model = settings.ai_model();
                        text(format!(
                            "Modello: {}",
                            if model.is_empty() {
                                "(default gpt-4o-mini)"
                            } else {
                                model.as_str()
                            }
                        ))
                        .size(12)
                        .color(c.text)
                    },
                    {
                        let problems = ai_form::problems(
                            &settings.ai_endpoint(),
                            &settings.ai_model(),
                            !settings.ai_api_key().is_empty(),
                        );
                        row![
                            text(if problems.is_empty() { "✓" } else { "⚠" })
                                .size(12)
                                .color(c.text),
                            text(
                                problems
                                    .first()
                                    .cloned()
                                    .unwrap_or_else(|| "Configurazione completa".to_string())
                            )
                            .size(12)
                            .color(c.text),
                        ]
                        .spacing(6)
                    },
                    row![
                        settings_button(c, "Impostazioni AI…", Msg::AiOpen),
                        Space::new().width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    text("Le variabili d'ambiente OXIPAD_AI_* hanno precedenza sulle impostazioni salvate qui.")
                        .size(11)
                        .color(c.text_dim),
                ]
                .spacing(8)
                .into(),
            ));
            }
            _ => {
                body = body.push(settings_group(c, "Lingua", column![
            row![
                text("Interfaccia")
                    .size(14)
                    .color(c.text)
                    .width(Length::Fill),
                text(i18n::language_display(
                    &i18n::effective_language(&state.settings)
                ))
                .size(12)
                .color(c.text_dim),
                settings_button(c, "Scegli lingua…", Msg::LanguageChoose),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            text("Menu e interfaccia seguono la lingua scelta; dove una lingua non ha ancora un testo compare quello inglese.")
                .size(11)
                .color(c.text_dim),
            settings_divider(c),
            text("Scorciatoie e menu").size(12).color(c.text_dim),
            choice_row(
                c,
                "Profilo scorciatoie",
                crate::keymaps::PROFILES.iter().map(|p| p.label.to_string()).collect(),
                crate::keymaps::profile(&settings.shortcut_profile()).label.to_string(),
                |label| Msg::Preferences(Edit::ShortcutProfile(label)),
            ),
            text("Il profilo assegna le combinazioni di Notepad++, UltraEdit, VS Code o TeXstudio ai comandi equivalenti; le scorciatoie personalizzate restano prioritarie.")
                .size(11)
                .color(c.text_dim),
            settings_toggle_row(
                c,
                "Menu LaTeX compatto",
                settings.latex_menu_compact(),
                SettingKind::LatexMenuCompact
            ),
            text("Toglie dalla barra i sottomenu di snippet (accenti, spaziature, dimensioni, stili): restano nella palette comandi (Ctrl+Shift+P).")
                .size(11)
                .color(c.text_dim),
            settings_divider(c),
            text("LanguageTool").size(12).color(c.text_dim),
            settings_toggle_row(
                c,
                "Controllo grammaticale",
                settings.languagetool_enabled(),
                SettingKind::LanguageToolEnabled
            ),
            row![
                settings_button(c, "Impostazioni LanguageTool…", Msg::LtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),

            settings_divider(c),
            text("Formatter").size(12).color(c.text_dim),
            row![
                settings_button(c, "Impostazioni formatter…", Msg::FmtOpen),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            ]
            .spacing(8).into()));
            }
        }
    }
    let panel_height = (state.window_size.1 - 24.0).clamp(320.0, 900.0);
    let panel = container(
        column![
            row![
                // Barra del titolo: trascinandola si sposta il dialogo.
                mouse_area(
                    row![
                        text("Preferenze").size(16).color(c.text),
                        Space::new().width(Length::Fill),
                    ]
                    .width(Length::Fill),
                )
                .interaction(iced::mouse::Interaction::Grab)
                .on_press(Msg::Preferences(Edit::DragStart)),
                settings_button(c, "✕", Msg::Preferences(Edit::Close)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            settings_divider(c),
            filter_input,
            tab_row,
            // Il corpo scorre e il resto ha altezza fissa: con `Shrink`
            // un corpo più alto della finestra schiacciava a zero la riga
            // dei pulsanti (OK/Annulla/Applica senza testo a 1200×750).
            scrollable(body).height(Length::Fill),
            settings_divider(c),
            text(format!("File: {}", settings.path().display()))
                .size(11)
                .color(c.text_dim),
            row![
                settings_button(
                    c,
                    "Ripristina predefiniti",
                    Msg::Preferences(Edit::ResetDefaults)
                ),
                Space::new().width(Length::Fill),
                settings_button(c, "OK", Msg::Preferences(Edit::Ok)),
                settings_button(c, "Annulla", Msg::Preferences(Edit::Close)),
                settings_button(c, "Applica", Msg::Preferences(Edit::Apply)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fixed(PANEL_WIDTH))
    // Altezza costante fra le schede, come il QDialog di upstream; fino a
    // 900 px (prima 720: la scheda Editor richiedeva lo scroll).
    .height(Length::Fixed(panel_height))
    .padding(Padding::from(24))
    .style(move |_| container::Style {
        background: Some(Background::Color(c.panel)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });
    // Centrato con un'imbottitura asimmetrica: il centro si sposta
    // esattamente di `offset` (metà della differenza delle imbottiture).
    let (dx, dy) = clamp_offset(
        state.prefs_offset,
        state.window_size,
        (PANEL_WIDTH, panel_height),
    );
    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: (2.0 * dy).max(0.0),
            bottom: (-2.0 * dy).max(0.0),
            left: (2.0 * dx).max(0.0),
            right: (-2.0 * dx).max(0.0),
        })
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

const PANEL_WIDTH: f32 = 800.0;
