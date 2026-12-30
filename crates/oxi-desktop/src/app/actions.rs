//! Esecuzione delle azioni di menu, barra e scorciatoie (`run_action`).
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// Nomi degli asset pubblicati dalle release usano il sistema operativo
/// e l'architettura: `oxipad-<tag>-linux-x86_64`,
/// `oxipad-<tag>-windows-x86_64.exe`. Il caricamento con Wine/binfmt di
/// un `.exe` può farlo partire anche su Linux: qui l'asset deve quindi
/// corrispondere al sistema operativo in esecuzione, non solo all'arch.
fn asset_matches_os(lower: &str, os: &str) -> bool {
    let known = ["linux", "windows", "macos", "darwin", "freebsd"];
    let found = known.into_iter().find(|token| {
        lower.contains(&format!("-{token}-"))
            || lower.contains(&format!("-{token}."))
            || lower.ends_with(&format!("-{token}"))
    });
    match found {
        Some(token) => {
            if os == "macos" {
                token == "macos" || token == "darwin"
            } else {
                token == os
            }
        }
        // Nomi legacy senza token di sistema: valgono, ma l'estensione
        // `.exe` resta riservata a Windows e vietata altrove.
        None => true,
    }
}

/// Asset scaricabile dalla release più recente per questa architettura
/// e sistema operativo, con gli URL di checksum e firma Ed25519.
pub(crate) fn release_asset(
    assets: &[serde_json::Value],
    arch: &str,
) -> Option<crate::ReleaseAsset> {
    release_asset_for(assets, arch, std::env::consts::OS)
}

/// Come `release_asset`, con il sistema operativo esplicito per i test.
pub(crate) fn release_asset_for(
    assets: &[serde_json::Value],
    arch: &str,
    os: &str,
) -> Option<crate::ReleaseAsset> {
    let is_windows = os == "windows";
    let found = assets.iter().find_map(|asset| {
        let name = asset.get("name")?.as_str()?;
        let lower = name.to_ascii_lowercase();
        let suffix_ok = if is_windows {
            lower.ends_with(&format!("{arch}.exe"))
        } else {
            !lower.ends_with(".exe")
                && (lower.ends_with(arch) || lower.ends_with(&format!("{arch}.bin")))
        };
        let is_binary = lower.starts_with("oxipad") && suffix_ok && asset_matches_os(&lower, os);
        if !is_binary {
            return None;
        }
        let download = asset.get("browser_download_url")?.as_str()?;
        let size = asset.get("size")?.as_u64()? as usize;
        Some((name.to_string(), download.to_string(), size))
    })?;
    let (name, url, size) = found;
    let companion = |suffix: &str| {
        assets.iter().find_map(|asset| {
            let candidate = asset.get("name")?.as_str()?;
            if candidate != format!("{name}{suffix}") {
                return None;
            }
            asset
                .get("browser_download_url")?
                .as_str()
                .map(str::to_string)
        })
    };
    let sha_url = companion(".sha256");
    let sig_url = companion(".sig");
    Some(crate::ReleaseAsset {
        name,
        url,
        size,
        sha_url,
        sig_url,
    })
}

pub(crate) fn run_action(state: &mut State, action: Action) -> Task<Msg> {
    // Macro: si registra l'azione scelta dall'utente, non quelle che
    // essa a sua volta lancia.
    if state.macro_depth == 0 {
        crate::macros::record_action(state, &action);
    }
    state.macro_depth += 1;
    let task = run_action_inner(state, action);
    state.macro_depth -= 1;
    // I gestori scrivono ancora i mirror legacy: riallinea il layout
    // anche quando si entra dalle azioni (test inclusi), non solo da
    // `update`.
    // Chiamata diretta (fuori da `update`): raccoglie anche i task in
    // background; dentro `update` lo fa l'uscita più esterna.
    let background = if state.update_depth == 0 {
        state.take_background()
    } else {
        Task::none()
    };
    let panel_task = super::update_panels::reconcile_panel_layout(state);
    state.sync_latex_layout();
    Task::batch([task, panel_task, background])
}

/// Corpo del riquadro «Pannello caratteri»: il carattere al cursore e i
/// suoi codici. La prima riga spiega che il pannello segue il cursore.
pub(crate) fn character_panel_body(state: &State) -> String {
    const INTRO: &str = "Carattere al cursore (il pannello si aggiorna mentre muovi il cursore):\n";
    let Some(editor) = state.active_editor() else {
        return format!("{INTRO}Nessun carattere al cursore.");
    };
    let (line, column) = editor.cursor_position();
    let text = editor.text();
    let at = (editor.cursor().0 as usize).min(text.len());
    let ch = text[at..]
        .chars()
        .next()
        .or_else(|| text[..at].chars().next_back());
    match ch {
        Some(c) => {
            let bytes = c.to_string().into_bytes();
            let hex = bytes
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "{INTRO}Carattere: {c:?}\nCode point: U+{:04X}\nDecimale: {}\nUTF-8: {hex}\nRiga: {}\nColonna: {}",
                u32::from(c),
                u32::from(c),
                line + 1,
                column + 1
            )
        }
        None => format!("{INTRO}Nessun carattere al cursore."),
    }
}

/// Se il riquadro «Pannello caratteri» è aperto, ricalcola il corpo sul
/// cursore corrente (chiamato dopo i movimenti del cursore, non a ogni
/// redraw).
pub(crate) fn refresh_character_panel(state: &mut State) {
    character_panel::refresh(state);
}

fn run_action_inner(state: &mut State, action: Action) -> Task<Msg> {
    // `Cmd::Popup` legge `popup_menu` e `ContextHelp` legge il menu/vocе
    // sotto il puntatore (che `close_menus` azzera come igiene):
    // chiuderli prima perderebbe la voce scelta. HelpOpen chiude poi lui
    // i menu dopo aver calcolato la query.
    if !matches!(
        action,
        Action::Context(context_menu::Cmd::Popup(_)) | Action::ContextHelp
    ) {
        state.close_menus();
    }
    if matches!(
        action,
        Action::New
            | Action::NewFromTemplate(_)
            | Action::Open
            | Action::OpenRecent(_)
            | Action::OpenSelectedFile
    ) {
        state.welcome = false;
    }
    match action {
        Action::New => {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            state.status = "Nuovo documento".to_string();
        }
        Action::NewFromTemplate(template) => {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let probe = PathBuf::from(format!("modello.{}", template.extension()));
                editor.set_highlight_mode(HighlightMode::for_path(&probe));
                // Il modello sceglie il linguaggio: non è più Auto.
                state.language_auto.insert(tab, false);
                editor.insert(template.body());
                editor.set_selection(Selection::caret(ByteOffset(0)));
                state
                    .doc_stats
                    .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                state.model.apply(Command::SetModified {
                    tab,
                    modified: true,
                });
            }
            state.refresh_outline();
            state.status = "Nuovo documento da modello".to_string();
        }
        Action::Open => {
            state.status = "Scegli i file da aprire...".to_string();
            return Task::perform(open_dialog(), Msg::OpenPicked);
        }
        Action::OpenSelectedFile => return open_selected_file(state),
        Action::OpenRecent(path) => {
            if path.is_file() {
                let events = state.open_paths(vec![path]);
                state.handle_events(events);
            } else {
                state.status = format!("{}: file non trovato, rimosso dai recenti", path.display());
                state.settings.remove_recent(&path);
            }
        }
        Action::ClearRecent => {
            state.settings.clear_recent();
            state.status = "Elenco dei file recenti svuotato".to_string();
        }
        Action::Save => {
            if let Some(tab) = state.active()
                && state.remote_tabs.contains_key(&tab)
            {
                return ftp_panel::upload(state, tab);
            }
            if let Some(tab) = state.active()
                && state.sheet_tabs.contains_key(&tab)
            {
                return sheet_tab::update(state, tab, sheet_tab::Edit::Save);
            }
            if active_path(state).is_none() {
                return save_as_task(state);
            }
            state.save_active();
            if state.settings.trigger_on_save() {
                return start_build(state);
            }
        }
        Action::SaveAs => {
            if let Some(tab) = state.active() {
                if state.odt_sources.contains_key(&tab) {
                    state.pending_odt_save = Some(tab);
                    return Task::none();
                }
                if state.spreadsheet_sources.contains_key(&tab) {
                    state.pending_spreadsheet_save = Some(tab);
                    return Task::none();
                }
            }
            return save_as_task(state);
        }
        Action::SaveAll => {
            let tabs: Vec<TabId> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .filter(|tab| tab.modified && tab.path.is_some())
                .map(|tab| tab.id)
                .collect();
            let mut saved = 0usize;
            let mut failed = 0usize;
            let mut first_error = None;
            let mut uploads = Vec::new();
            for tab in &tabs {
                if state.remote_tabs.contains_key(tab) {
                    uploads.push(*tab);
                    continue;
                }
                if state.save_tab(*tab) {
                    saved += 1;
                } else {
                    failed += 1;
                    if first_error.is_none() && !state.status.is_empty() {
                        first_error = Some(state.status.clone());
                    }
                }
            }
            let untitled: Vec<TabId> = state
                .model
                .snapshot()
                .tabs
                .iter()
                .filter(|tab| tab.modified && tab.path.is_none())
                .map(|tab| tab.id)
                .collect();
            if let Some(first) = untitled.first().copied() {
                // Come upstream: la prima scheda senza nome va salvata con
                // nome (le altre seguono a un successivo Salva tutto).
                state.status = format!(
                    "Salvati {} documenti; {} senza nome: salvo il primo con nome",
                    saved,
                    untitled.len()
                );
                let _ = update(state, Msg::Tab(first));
                return save_as_task(state);
            }
            let mut tasks: Vec<Task<Msg>> = Vec::new();
            for tab in uploads {
                tasks.push(ftp_panel::upload(state, tab));
            }
            if failed > 0 {
                state.status = format!(
                    "Salvati {saved} documenti; {failed} non salvati{}",
                    first_error
                        .map(|error| format!(": {error}"))
                        .unwrap_or_default()
                );
            } else {
                state.status = format!("Salvati {saved} documenti");
            }
            if state.settings.trigger_on_save() {
                tasks.push(start_build(state));
            }
            if !tasks.is_empty() {
                return Task::batch(tasks);
            }
        }
        Action::Reload => {
            let modified = state.active().is_some_and(|id| {
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .any(|tab| tab.id == id && tab.modified)
            });
            if modified {
                state.confirm_reload = true;
                state.set_editor_keyboard(false);
                return Task::none();
            }
            return reload_active(state);
        }
        Action::DiffSaved => {
            if let Some(path) = active_path(state) {
                return match compare_view::file_source(&path) {
                    Ok(source) => compare_view::open(state, Some(source)),
                    Err(error) => {
                        state.status = error;
                        Task::none()
                    }
                };
            } else {
                state.status = "Il documento non ha un percorso".to_string();
            }
        }
        Action::FileProperties => file_properties(state),
        Action::CloneDocument => clone_document(state),
        Action::Close => {
            if let Some(tab) = state.active() {
                state.close(Command::CloseTab {
                    tab,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
        }
        Action::CloseOthers => {
            if let Some(keep) = state.active() {
                state.close(Command::CloseOthers {
                    keep,
                    unsaved: UnsavedPolicy::Ask,
                });
            }
        }
        Action::CloseAll => state.close(Command::CloseAll {
            unsaved: UnsavedPolicy::Ask,
        }),
        Action::Quit => {
            if state.has_modified_documents() {
                state.pending_quit = true;
                state.pending_window_close = None;
            } else {
                state.save_workspace();
                recovery::clear();
                state.settings.flush_usage_counts();
                return iced::exit();
            }
        }
        Action::Undo => state.undo_active(false),
        Action::Redo => state.undo_active(true),
        Action::Cut => return state.copy_selection(true),
        Action::Copy => return state.copy_selection(false),
        Action::Paste => {
            // Smart-paste LaTeX upstream: con un'immagine negli appunti si
            // apre la procedura guidata (nome file + \includegraphics).
            let is_latex = state
                .active_editor()
                .is_some_and(|e| e.highlight_mode() == HighlightMode::Latex);
            // OXIPAD_NO_CLIPBOARD_IMAGE (collaudo): niente lettura della
            // vera clipboard di sistema, che renderebbe il test dipendente
            // da ciò che l'utente ha copiato.
            let no_image_probe = std::env::var_os("OXIPAD_NO_CLIPBOARD_IMAGE").is_some();
            if is_latex && !no_image_probe {
                return Task::perform(
                    async {
                        arboard::Clipboard::new()
                            .ok()
                            .and_then(|mut cb| cb.get_image().ok())
                            .map(|img| {
                                (img.width as u32, img.height as u32, img.bytes.into_owned())
                            })
                    },
                    Msg::PasteImage,
                );
            }
            return iced::clipboard::read().map(Msg::Paste);
        }
        Action::SelectAll => {
            if let Some(editor) = state.active_editor_mut() {
                let len = editor.buffer().len_bytes();
                editor.set_selection(Selection {
                    anchor: ByteOffset(0),
                    head: ByteOffset(len),
                });
            }
        }
        Action::SelectNextOccurrence => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.select_next_occurrence());
            if !changed {
                state.status = "Nessuna occorrenza successiva".to_string();
            }
        }
        Action::SelectAllOccurrences => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.select_all_occurrences());
            if !changed {
                state.status = "Nessuna occorrenza da selezionare".to_string();
            }
        }
        Action::AddCursorAbove => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.add_cursor_above());
            if !changed {
                state.status = "Nessuna riga sopra per un cursore".to_string();
            }
        }
        Action::AddCursorBelow => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.add_cursor_below());
            if !changed {
                state.status = "Nessuna riga sotto per un cursore".to_string();
            }
        }
        Action::InsertIncrementalNumbers => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let mut stats = None;
            {
                let Some(editor) = state.documents.get_mut(&tab) else {
                    return Task::none();
                };
                if !editor.is_read_only() && editor.insert_incremental_numbers() {
                    stats = Some((editor.line_count(), editor.buffer().len_bytes()));
                }
            }
            if let Some(stats) = stats {
                state.doc_stats.insert(tab, stats);
                state.model.apply(Command::SetModified {
                    tab,
                    modified: true,
                });
                state.status = "Numeri incrementali inseriti".to_string();
                if state.panels.dock_open(1) {
                    state.refresh_outline();
                }
                if state.panels.right_open {
                    state.refresh_markdown();
                }
            } else {
                state.status = "Servono almeno due cursori".to_string();
            }
        }
        Action::RemoveExtraCursors => {
            let changed = state
                .active_editor_mut()
                .is_some_and(|editor| editor.clear_extra_selections());
            if changed {
                state.status = "Cursori extra rimossi".to_string();
            }
        }
        Action::DeleteSelection => {
            state.edit_with(textops::delete_forward);
        }
        Action::Lines(op) => {
            let tab_width = state.active_tab_width();
            state.edit_with(|text, sel| textops::line_op(text, sel, op, tab_width));
        }
        Action::SortLinesDialog => {
            state.sort_dialog = true;
            state.sort_choice = SortChoice::default();
            state.set_editor_keyboard(false);
        }
        Action::RemoveEveryNthDialog => {
            state.prompt = Some(Prompt {
                title: "Rimuovi ogni N-esima riga".to_string(),
                hint: "N (2–100): toglie la N-esima, 2N-esima, … riga".to_string(),
                value: "2".to_string(),
                kind: PromptKind::RemoveEveryNth,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::Case(case) => {
            state.edit_with(|text, sel| textops::change_case(text, sel, case));
        }
        Action::Markup(style) => {
            let mode = state
                .active_editor()
                .map_or(HighlightMode::Plain, Editor::highlight_mode);
            match style.delimiters(mode) {
                Some((before, after)) => {
                    state.edit_with(|text, sel| Some(textops::wrap(text, sel, before, after)));
                }
                None => {
                    state.status =
                        "Grassetto/corsivo/barrato: disponibile in Markdown e LaTeX".to_string();
                }
            }
        }
        Action::AlignTable => {
            apply_text_transform(state, "Tabella allineata", tools::align_table);
        }
        Action::ConvertTableMarkdown => {
            apply_text_transform(
                state,
                "Tabella convertita in Markdown",
                tools::table_to_markdown,
            );
        }
        Action::ConvertTableLatex => {
            apply_text_transform(state, "Tabella convertita in LaTeX", tools::table_to_latex);
        }
        Action::ColumnEditor => {
            state.column_dialog = Some(column_dialog::Dialog::default());
            state.set_editor_keyboard(false);
        }
        Action::WrapLines => {
            state.prompt = Some(Prompt {
                title: "A capo righe/blocco".to_string(),
                hint: "Larghezza colonne (20–500)".to_string(),
                value: "80".to_string(),
                kind: PromptKind::WrapLines,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::SmartIndent => {
            let unit = if state.active_use_tabs() {
                "\t".to_string()
            } else {
                " ".repeat(state.active_tab_width())
            };
            let mut changed = false;
            state.edit_with(|text, sel| {
                let edit = textops::smart_indent(text, sel, &unit);
                changed = edit.is_some();
                edit
            });
            state.status = if changed {
                "Rientro intelligente applicato".to_string()
            } else {
                "Rientro intelligente: nessuna modifica".to_string()
            };
        }
        Action::FormatExternal => return run_formatter(state, true),
        Action::FormatSelection => return run_formatter(state, false),
        Action::FormatterPreferences => return update(state, Msg::FmtOpen),
        Action::ContextHelp => return update(state, Msg::HelpOpen),
        Action::PdfViewerOpen => return update(state, Msg::PdfViewerOpen),
        Action::PluginManager => {
            return plugin_manager::update(state, plugin_manager::Edit::Open);
        }
        Action::WebSearch => {
            if state.panels.dock_open(web_search::DOCK) {
                state.panels.set_dock(web_search::DOCK, false);
                return Task::none();
            }
            let query = web_search::query_at_cursor(state);
            if query.is_empty() {
                return Task::batch([
                    open_dock(state, web_search::DOCK),
                    operation::focus(web_search::INPUT_ID),
                ]);
            }
            return web_search::search_wikipedia(state, &query);
        }
        Action::CompareMerge => return compare_view::open(state, None),
        Action::AiAssistant => return ai_panel::toggle(state),
        Action::FtpBrowser => return ftp_panel::toggle(state),
        Action::RestClient => return rest_panel::toggle(state),
        Action::CercaPq => return pq_panel::toggle(state),
        Action::BibEditor => return bib_editor::start(state),
        Action::DbNewConnection => return db_tab::dialog_update(state, db_tab::ConnEdit::New),
        Action::DbSavedConnections => {
            return db_tab::dialog_update(state, db_tab::ConnEdit::Saved);
        }
        Action::DbDrivers => return db_tab::dialog_update(state, db_tab::ConnEdit::Drivers),
        Action::WebSearchSettings => {
            return web_search::update(state, web_search::Edit::SettingsOpen);
        }
        Action::LtToggle => {
            let task = update(state, Msg::SettingToggle(SettingKind::LanguageToolEnabled));
            // Come il dock di upstream: compare all'attivazione.
            if state.settings.languagetool_enabled() {
                lt_panel::show(state);
            }
            return task;
        }
        Action::LtCheck => return lt_panel::check_now(state),
        Action::LtSettings => return update(state, Msg::LtOpen),
        Action::SpreadsheetOpen => {
            state.status = "Apri foglio: scegli il file…".to_string();
            return Task::perform(open_sheet_dialog(), Msg::SheetPicked);
        }
        Action::SpreadsheetNew => {
            let events = state.model.apply(Command::NewUntitled);
            state.handle_events(events);
            let Some(tab) = state.active() else {
                return Task::none();
            };
            state.documents.remove(&tab);
            let sheet = sheet_tab::SheetTab::blank();
            state.doc_stats.insert(tab, (sheet.rows.len() as u64, 0));
            state.sheet_tabs.insert(tab, sheet);
            state.model.apply(Command::SetModified {
                tab,
                modified: false,
            });
            state.status = "Nuovo foglio".to_string();
        }
        Action::EncryptText => return update(state, Msg::Crypto(crypto_dialog::Edit::Open(false))),
        Action::DecryptText => return update(state, Msg::Crypto(crypto_dialog::Edit::Open(true))),
        Action::FormatDocument => {
            let detected = state
                .active_editor()
                .map(|editor| textops::detect_document_format(editor.text()));
            match detected {
                Some(Some(_)) => {
                    // JSON/XML: formattazione interna come upstream.
                    let mut message = String::new();
                    state.edit_with(|text, _| match textops::format_document(text) {
                        Ok(edit) => Some(edit),
                        Err(error) => {
                            message = error;
                            None
                        }
                    });
                    state.status = if message.is_empty() {
                        "Documento formattato".to_string()
                    } else {
                        message
                    };
                }
                Some(None) => {
                    // Altri linguaggi: formatter configurato dal plugin,
                    // sempre sull'intero documento (non solo la selezione).
                    return run_formatter(state, true);
                }
                None => state.status = "Nessun documento attivo".to_string(),
            }
        }
        Action::WrapEnvironment => {
            state.prompt = Some(Prompt {
                title: "Avvolgi in ambiente".to_string(),
                hint: "Nome ambiente (es. itemize, center, div)".to_string(),
                value: "itemize".to_string(),
                kind: PromptKind::WrapEnvironment,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::InsertLineBreak => {
            // Rispetta il fine riga del documento (anche CR o default
            // CRLF dei file nuovi), come Invio nell'editor.
            let eol =
                state
                    .active_editor()
                    .map_or("\n", |editor| match editor.line_ending_label() {
                        "CRLF" => "\r\n",
                        "CR" => "\r",
                        _ => "\n",
                    });
            state.edit_with(|text, sel| Some(textops::insert(text, sel, eol, None)));
        }
        Action::CommentLines | Action::UncommentLines => {
            let prefix = state
                .active_editor()
                .and_then(|editor| menu::comment_prefix(editor.highlight_mode()));
            match prefix {
                Some(prefix) => {
                    let uncomment = matches!(action, Action::UncommentLines);
                    state.edit_with(|text, sel| {
                        textops::comment_lines(text, sel, prefix, uncomment)
                    });
                }
                None => state.status = "Nessun commento di riga per questo linguaggio".to_string(),
            }
        }
        Action::ToggleComment => {
            let prefix = state
                .active_editor()
                .and_then(|editor| menu::comment_prefix(editor.highlight_mode()));
            match prefix {
                Some(prefix) => {
                    state.edit_with(|text, sel| textops::toggle_comment(text, sel, prefix));
                }
                None => state.status = "Nessun commento di riga per questo linguaggio".to_string(),
            }
        }
        Action::InsertDateTime => {
            // Stesso default dell'upstream (`action_insert_date`): secondi
            // inclusi e cursore subito dopo il testo inserito.
            let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            state.edit_with(|text, sel| Some(textops::insert(text, sel, &now, None)));
        }
        Action::Bar(command) => return bar_dialogs::run(state, command),
        Action::Wrap(before, after) => {
            state.edit_with(|text, sel| Some(textops::wrap(text, sel, before, after)));
        }
        Action::Insert(inserted) => {
            state.edit_with(|text, sel| Some(textops::insert(text, sel, inserted, None)));
        }
        Action::InsertCaret(inserted, at) => {
            state.edit_with(|text, sel| Some(textops::insert(text, sel, inserted, Some(at))));
        }
        Action::Env(name, options) => {
            state.edit_with(|text, sel| Some(textops::insert_env(text, sel, name, options)));
        }
        Action::MagicComment(line) => {
            state.edit_with(|text, sel| textops::insert_magic_comment(text, sel, line));
        }
        Action::SurroundEnv(name) => {
            // upstream `surround_selection`: senza selezione, la riga corrente.
            state.edit_with(|text, sel| {
                let (mut a, mut b) = (sel.0.min(sel.1), sel.0.max(sel.1));
                if a == b {
                    a = text[..a].rfind('\n').map_or(0, |i| i + 1);
                    b = text[a..].find('\n').map_or(text.len(), |i| a + i);
                }
                let wrapped = oxi_latex::structure::wrap_with_environment(&text[a..b], name, "");
                let end = a + wrapped.len();
                Some(textops::Edit {
                    start: a,
                    end: b,
                    text: wrapped,
                    selection: (end, end),
                })
            });
        }
        Action::ToggleMath => {
            let mut found = true;
            state.edit_with(|text, sel| {
                let (line, column) = textops::byte_to_char_position(text, sel.1);
                let Some(edit) = oxi_latex::structure::toggle_math_delimiters(text, line, column)
                else {
                    found = false;
                    return None;
                };
                let start =
                    textops::char_position_to_byte(text, edit.start_line, edit.start_column);
                let end = textops::char_position_to_byte(text, edit.end_line, edit.end_column);
                let caret = (start + edit.replacement.len()).min(start + edit.replacement.len());
                Some(textops::Edit {
                    start,
                    end,
                    text: edit.replacement,
                    selection: (caret, caret),
                })
            });
            if !found {
                state.status = "Nessun delimitatore matematico sotto il cursore.".to_string();
            }
        }
        Action::PromoteSection | Action::DemoteSection => {
            let delta = if action == Action::PromoteSection {
                -1
            } else {
                1
            };
            let mut possible = true;
            state.edit_with(|text, sel| {
                let (line, _) = textops::byte_to_char_position(text, sel.1);
                let edits = oxi_latex::structure::section_shift_edits(text, line, delta);
                if edits.is_empty() {
                    possible = false;
                    return None;
                }
                // Tutte le modifiche in un solo passo di annullamento.
                let spans: Vec<(usize, usize, String)> = edits
                    .iter()
                    .map(|e| {
                        (
                            textops::char_position_to_byte(text, e.line, e.start_column),
                            textops::char_position_to_byte(text, e.line, e.end_column),
                            e.replacement.clone(),
                        )
                    })
                    .collect();
                let first = spans.iter().map(|s| s.0).min()?;
                let last = spans.iter().map(|s| s.1).max()?;
                let mut sorted = spans.clone();
                sorted.sort_by_key(|s| s.0);
                let mut out = String::new();
                let mut cursor = first;
                let mut caret = first;
                let last_edit = edits.last().map(|e| (e.line, e.start_column));
                for (start, end, replacement) in &sorted {
                    out.push_str(&text[cursor..*start]);
                    if last_edit.map(|(l, c)| textops::char_position_to_byte(text, l, c))
                        == Some(*start)
                    {
                        caret = first + out.len();
                    }
                    out.push_str(replacement);
                    cursor = *end;
                }
                out.push_str(&text[cursor..last]);
                Some(textops::Edit {
                    start: first,
                    end: last,
                    text: out,
                    selection: (caret, caret),
                })
            });
            if !possible {
                state.status = "Impossibile spostare la sezione.".to_string();
            }
        }
        Action::RefLabel(next) => {
            let mut any = true;
            state.edit_with(|text, sel| {
                let edit = textops::ref_to_label(text, sel, next);
                any = edit.is_some();
                edit
            });
            if !any {
                state.status = "Nessuna \\label nel documento".to_string();
            }
        }
        Action::LocalHistory => return local_history::update(state, local_history::Edit::Open),
        Action::InsertImage => {
            // Come upstream (`_open_image_dialog`): lo stesso dialogo della
            // barra LaTeX, con larghezza, didascalia, etichetta e
            // `\usepackage{graphicx}`; prima una figura fissa.
            return bar_dialogs::run(state, langbar::BarCmd::AskLatexImage);
        }
        Action::BibFormat | Action::BibSort(_) => {
            let is_bib = state
                .active()
                .and_then(|tab| active_tab_path(state, tab))
                .and_then(|path| path.extension().map(|ext| ext.to_ascii_lowercase()))
                .is_some_and(|ext| ext == "bib");
            if !is_bib {
                state.status =
                    crate::i18n::tr("Apri un file .bib per usare questo comando.").into_owned();
                return Task::none();
            }
            let mut changed = true;
            state.edit_with(|text, _| {
                let result = match action {
                    Action::BibSort(by) => oxi_bibtex::format::sort_bibtex(text, by),
                    _ => oxi_bibtex::format::format_bibtex(text, "  ", true, true),
                };
                changed = result != text;
                changed.then_some(textops::Edit {
                    start: 0,
                    end: text.len(),
                    text: result,
                    selection: (0, 0),
                })
            });
            state.status = match (action, changed) {
                (_, false) => "Il file BibTeX non necessita di modifiche.".to_string(),
                (Action::BibSort(_), true) => "File BibTeX ordinato.".to_string(),
                _ => "File BibTeX formattato.".to_string(),
            };
        }
        Action::BibDuplicates => {
            let is_bib = state
                .active()
                .and_then(|tab| active_tab_path(state, tab))
                .and_then(|path| path.extension().map(|ext| ext.to_ascii_lowercase()))
                .is_some_and(|ext| ext == "bib");
            if !is_bib {
                state.status =
                    crate::i18n::tr("Apri un file .bib per usare questo comando.").into_owned();
                return Task::none();
            }
            if let Some(editor) = state.active_editor() {
                let duplicates = oxi_bibtex::format::find_duplicate_keys(editor.text());
                state.info = Some((
                    "Chiavi BibTeX duplicate".to_string(),
                    if duplicates.is_empty() {
                        "Nessuna chiave duplicata.".to_string()
                    } else {
                        duplicates
                            .iter()
                            .map(|(key, count)| format!("{key}: {count} volte"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    },
                ));
            }
        }
        Action::ChooseCitation => choose_citation(state),
        Action::BibWizard => {
            let items = latex_tools::BIB_TYPES
                .iter()
                .map(|entry| format!("@{} — {}", entry.kind, entry.label))
                .collect();
            state.chooser = Some(Chooser {
                title: "BibTeX Wizard".to_string(),
                items,
                kind: ChooserKind::BibWizard,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::BibImport => {
            state.status = "Scegli il file BibTeX da importare...".to_string();
            return Task::perform(open_dialog(), |paths| {
                Msg::BibImportPicked(paths.into_iter().next())
            });
        }
        Action::Table(op) => {
            if op == latex_tools::TableOp::Dialog {
                return open_table_dialog(state);
            }
            let mut error = None;
            let mut applied = false;
            state.edit_with(|text, sel| match latex_tools::table_edit(text, sel.1, op) {
                Ok(edit) => {
                    applied = true;
                    Some(textops::Edit {
                        start: edit.start,
                        end: edit.end,
                        text: edit.text,
                        selection: edit.selection,
                    })
                }
                Err(message) => {
                    error = Some(message);
                    None
                }
            });
            state.status = error.unwrap_or_else(|| {
                if applied {
                    format!("Tabella: {}", op.label())
                } else {
                    "Modifica non applicata".to_string()
                }
            });
        }
        Action::LatexWizard => {
            let items = latex_tools::WIZARD_TEMPLATES
                .iter()
                .map(|(label, _, _)| (*label).to_string())
                .collect();
            state.chooser = Some(Chooser {
                title: "Assistente LaTeX".to_string(),
                items,
                kind: ChooserKind::LatexWizard,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::SymbolPalette => {
            let items = latex_tools::SYMBOLS
                .iter()
                .map(|(category, command)| format!("{category:<12} {command}"))
                .collect();
            state.chooser = Some(Chooser {
                title: "Palette simboli LaTeX".to_string(),
                items,
                kind: ChooserKind::Symbols,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ProjectDashboard => return project_dashboard(state),
        Action::BuildRecipes => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let project = project_profiles(&path);
            let names: Vec<String> = state
                .profile_store
                .entries(&project)
                .iter()
                .map(|entry| entry.profile.name.clone())
                .collect();
            if names.is_empty() {
                state.status = "Nessun profilo disponibile per questo documento".to_string();
                return Task::none();
            }
            state.chooser = Some(Chooser {
                title: "Ricette di compilazione".to_string(),
                items: names,
                kind: ChooserKind::Recipe,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::Toolchain => {
            // Una dozzina di `--version` (latexindent è Perl): fuori dal
            // thread della UI, che resta reattiva mentre si interroga.
            state.status = "Verifica toolchain LaTeX…".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(latex_tools::toolchain_report)
                        .await
                        .unwrap_or_default()
                },
                Msg::ToolchainReady,
            );
        }
        Action::ExternalTools => {
            if !latex_tools::any_external_tool() {
                state.status = "Nessuno strumento LaTeX esterno installato".to_string();
                state.info = Some((
                    "Strumenti LaTeX esterni".to_string(),
                    "Nessuno tra chktex, lacheck, latexindent e tex-fmt è installato.\n\
                     Installa TeX Live (o il pacchetto che li contiene) e riprova."
                        .to_string(),
                ));
                return Task::none();
            }
            let items = latex_tools::EXTERNAL_TOOLS
                .iter()
                .map(|(tool, description)| {
                    // Ricerca nel PATH: nessun processo nel thread della UI
                    // (latexindent --version da solo è un avvio di Perl).
                    let available = latex_tools::resolve_in_path(tool).is_some();
                    let state = if available { "installato" } else { "mancante" };
                    format!("{description}  [{state}]")
                })
                .collect();
            state.chooser = Some(Chooser {
                title: "Strumenti LaTeX esterni".to_string(),
                items,
                kind: ChooserKind::ExternalTools,
                filter: String::new(),
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToggleChktexOnSave => {
            let enabled = state.settings.toggle_chktex_on_save();
            state.status = format!(
                "ChkTeX automatico al salvataggio: {}",
                if enabled { "attivo" } else { "disattivo" }
            );
        }
        Action::RunAux(tool) => return run_auxiliary_tool(state, tool),
        Action::CopyPath | Action::CopyName => {
            if let Some(path) = active_path(state) {
                let value = if action == Action::CopyPath {
                    path.display().to_string()
                } else {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default()
                };
                state.remember_clipboard(&value);
                state.status = format!("Copiato: {value}");
                return iced::clipboard::write(value);
            }
        }
        Action::ClipboardHistory => {
            clip_history::ensure_loaded(state);
            // Attiva il pannello 14 dove si trova: se è stato spostato
            // in un'altra area/gruppo resta lì (come `DockActivate`);
            // senza layout ad aree vale il comportamento storico.
            if state.panels.has_dock_layout() {
                state.panels.activate_panel(14);
            } else {
                state.panels.bottom_open = true;
                state.panels.bottom_tab = 3;
            }
            // Semina anche da ciò che è stato copiato fuori dall'app
            // (la cronologia interna da sola sembrava "non fare nulla").
            return iced::clipboard::read().map(Msg::ClipboardSeed);
        }
        Action::Preferences => open_preferences(state),
        Action::OpenSettingsFile => {
            let path = state.settings.path().to_path_buf();
            if state.open_path_at(path.clone(), 1, 1) {
                state.status = format!("Impostazioni: {}", path.display());
            } else {
                state.status = format!("Impossibile aprire {}", path.display());
            }
        }
        Action::ToolsMacroRecord => {
            state.macro_recording = true;
            state.macro_steps.clear();
            state.macro_unrecorded = 0;
            state.status = "Registrazione macro avviata".to_string();
        }
        Action::ToolsMacroStop => {
            state.macro_recording = false;
            let count = state.macro_steps.len();
            state.status = match state.macro_unrecorded {
                0 => format!("Registrazione fermata: {count} passi"),
                skipped => format!(
                    "Registrazione fermata: {count} passi ({skipped} comandi senza voce di menu non registrati)"
                ),
            };
        }
        Action::ToolsMacroPlay => {
            let steps = state.macro_steps.clone();
            return crate::macros::replay(state, &steps, crate::macros::Repeat::Times(1));
        }
        Action::ToolsMacroPlayToEnd => {
            let steps = state.macro_steps.clone();
            return crate::macros::replay(state, &steps, crate::macros::Repeat::ToEnd);
        }
        Action::ToolsMacroScript => return pick_macro_script(),
        Action::UserLanguageNew => user_languages::create_template(state),
        Action::UserLanguageReload => user_languages::reload(state),
        Action::ToolsMacroRun(path) => return crate::macros::run_saved(state, &path),
        Action::ToolsMacroPlayN => {
            state.prompt = Some(Prompt {
                title: "Esegui macro N volte".to_string(),
                hint: "Numero di ripetizioni (1–100)".to_string(),
                value: "2".to_string(),
                kind: PromptKind::PlayMacroN,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToolsMacroSave => {
            if state.macro_steps.is_empty() {
                state.status = "Nessuna macro da salvare".to_string();
            } else {
                state.prompt = Some(Prompt {
                    title: "Salva macro".to_string(),
                    hint: "Nome della macro (cartella macros/)".to_string(),
                    value: "macro".to_string(),
                    kind: PromptKind::MacroSave,
                });
                state.set_editor_keyboard(false);
                return operation::focus(PROMPT_INPUT);
            }
        }
        Action::ToolsMacroLoad => return load_macro(state),
        Action::ToolsSessionManager => {
            return sessions_dialog::update(state, sessions_dialog::Edit::Open);
        }
        Action::ToolsCompareFiles => {
            state.status = "Scegli il file da confrontare...".to_string();
            return Task::perform(open_dialog(), Msg::ComparePicked);
        }
        Action::ToolsColorPicker => {
            state.color_picker = Some(ColorPickerState {
                input: "#308CC6".to_string(),
                rgb: (0x30, 0x8C, 0xC6),
                picking: false,
                note: String::new(),
            });
            state.set_editor_keyboard(false);
            return operation::focus(COLOR_INPUT);
        }
        Action::ToolsRegexTester => {
            state.regex_tester = Some(RegexTesterState::new());
            state.set_editor_keyboard(false);
            return operation::focus(REGEX_TESTER_INPUT);
        }
        Action::ToolsNumberConverter => {
            let (text, selected) = current_text_or_selection(state);
            let initial = if selected {
                text.trim().to_string()
            } else {
                String::new()
            };
            state.number_converter = Some(NumberConverterState::from_text(&initial));
            state.set_editor_keyboard(false);
        }
        Action::ToolsColumnStats => {
            let (sample, selected) = current_text_or_selection(state);
            let scope = if selected { "selezione" } else { "documento" };
            state.column_stats = Some(ColumnStatsState {
                scope: scope.to_string(),
                stats: tools::column_stats(&sample),
            });
            state.set_editor_keyboard(false);
        }
        Action::ToolsLoremIpsum => {
            state.lorem = Some(LoremState::new());
            state.set_editor_keyboard(false);
        }
        Action::ToolsTextConverter => {
            let (text, selected) = current_text_or_selection(state);
            let initial = if selected { text } else { String::new() };
            state.text_converter = Some(TextConverterState::new(&initial));
            state.set_editor_keyboard(false);
        }
        Action::ToolsShortcutEditor => {
            state.keybinding = Some(KeybindingState::new(state));
            state.set_editor_keyboard(false);
        }
        Action::ToolsReloadConfig => {
            let path = state.settings.path().to_path_buf();
            let existed = path.exists();
            state.settings = AppSettings::load_from(path.clone(), paths::legacy_settings_path());
            state.apply_settings();
            state.status = if let Some(note) = state.settings.note.clone() {
                format!("Configurazione ricaricata da {}: {note}", path.display())
            } else if !existed {
                format!(
                    "Configurazione non trovata in {}: usati i valori predefiniti",
                    path.display()
                )
            } else {
                format!("Configurazione ricaricata da {}", path.display())
            };
        }
        Action::ToolsOpenTerminal => {
            let external = state.settings.terminal_cmd();
            if !external.is_empty()
                && let Some(dir) = active_path(state)
                    .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
            {
                let dir_text = dir.display().to_string();
                let Some(mut parts) = oxi_build::profiles::split_tokens(&external) else {
                    state.status =
                        "Terminale esterno: comando non valido (virgolette aperte)".to_string();
                    return Task::none();
                };
                parts = parts
                    .into_iter()
                    .map(|part| part.replace("{DIR}", &dir_text))
                    .collect();
                if parts.is_empty() {
                    return Task::none();
                }
                let command = parts.join(" ");
                state.terminal_dir = Some(dir.clone());
                state.status = format!("Terminale esterno: {command}");
                return Task::perform(
                    async move {
                        let program = parts[0].clone();
                        let args = parts[1..].to_vec();
                        std::process::Command::new(&program)
                            .args(&args)
                            .current_dir(&dir)
                            .spawn()
                            .map_err(|error| error.to_string())
                            .map(|_| ())
                    },
                    Msg::ExternalTerminalDone,
                );
            }
            state.terminal_dir =
                active_path(state).and_then(|path| path.parent().map(std::path::Path::to_path_buf));
            state.panels.bottom_open = true;
            state.panels.bottom_tab = 1;
            state.set_editor_keyboard(true);
            state.status = active_path(state)
                .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                .map_or_else(
                    || "Terminale aperto".to_string(),
                    |dir| format!("Terminale in {}", dir.display()),
                );
        }
        Action::Find | Action::Replace => {
            if let Some(tab) = state.active()
                && state.sheet_tabs.contains_key(&tab)
            {
                return sheet_tab::open_search(state, tab);
            }
            let selected = state
                .active_editor()
                .map(|editor| editor.selected_text().to_string())
                .filter(|text| !text.is_empty() && !text.contains('\n'));
            find_dock::open(state, usize::from(action == Action::Replace));
            if let Some(selected) = selected {
                state.find_query = selected;
            }
            refresh_find(state);
            state.set_editor_keyboard(false);
            return operation::focus(FIND_INPUT);
        }
        Action::FindNext | Action::FindPrevious => {
            if let Some(tab) = state.active()
                && state.sheet_tabs.contains_key(&tab)
            {
                let search_empty = state
                    .sheet_tabs
                    .get(&tab)
                    .is_some_and(|sheet| sheet.search_text.trim().is_empty());
                if search_empty {
                    return sheet_tab::open_search(state, tab);
                }
                let edit = if action == Action::FindNext {
                    sheet_tab::Edit::SearchNext
                } else {
                    sheet_tab::Edit::SearchPrevious
                };
                return sheet_tab::update(state, tab, edit);
            }
            // Barra incrementale aperta (anche via Ctrl+F): F3 scorre le
            // sue occorrenze, non quelle del pannello «Trova».
            if state.incremental.is_some() {
                incremental::update(
                    state,
                    if action == Action::FindNext {
                        incremental::Edit::Next
                    } else {
                        incremental::Edit::Previous
                    },
                );
                return Task::none();
            }
            if state.find_query.is_empty() {
                return run_action(state, Action::Find);
            }
            if state.find_matches.is_empty() || !find_matches_are_current(state) {
                refresh_find_from_cursor(state, action == Action::FindNext);
            }
            if let Some(error) = state.find_error.clone() {
                state.status = error;
            } else if state.find_matches.is_empty() {
                state.status = format!("«{}» non trovato", state.find_query);
            } else {
                find_step(state, action == Action::FindNext);
            }
        }
        Action::FindInFiles | Action::ReplaceInFiles => {
            find_dock::open(state, 2);
            state.search_replace_open = action == Action::ReplaceInFiles;
            state.set_editor_keyboard(false);
            return operation::focus(SEARCH_INPUT);
        }
        Action::GotoAnything => {
            state.goto_anything_open = true;
            state.goto_anything_query.clear();
            state.goto_anything_selection = 0;
            let targets = goto_targets(state);
            state.goto_anything_all = targets;
            state.goto_cache_generation = state.goto_cache_generation.wrapping_add(1);
            state.set_editor_keyboard(false);
            return operation::focus(GOTO_ANYTHING_INPUT);
        }
        Action::GotoLine => {
            state.goto_open = true;
            state.goto_query.clear();
            state.set_editor_keyboard(false);
            return operation::focus(GOTO_INPUT);
        }
        Action::ToggleBookmark => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(line) = state
                .active_editor()
                .map(|editor| editor.cursor_position().0)
            else {
                return Task::none();
            };
            let marks = state.bookmarks.entry(tab).or_default();
            if !marks.remove(&line) {
                marks.insert(line);
            }
            let added = marks.contains(&line);
            // Il segnalibro deve vedersi: lo stesso insieme va all'editor,
            // che lo disegna nel gutter (prima restava solo navigabile).
            let visible = marks.clone();
            if let Some(editor) = state.documents.get_mut(&tab) {
                editor.set_bookmarks(visible);
            }
            state.status = format!(
                "Segnalibro riga {}: {}",
                line + 1,
                if added { "aggiunto" } else { "rimosso" }
            );
        }
        Action::NextBookmark => {
            goto_bookmark(state, true);
        }
        Action::PreviousBookmark => {
            goto_bookmark(state, false);
        }
        Action::ClearBookmarks => {
            if let Some(tab) = state.active() {
                state.bookmarks.remove(&tab);
                if let Some(editor) = state.documents.get_mut(&tab) {
                    editor.set_bookmarks(std::collections::BTreeSet::new());
                }
                state.status = "Segnalibri rimossi".to_string();
            }
        }
        Action::MarkWithColor(color) => {
            let Some(editor) = state.active_editor_mut() else {
                return Task::none();
            };
            if editor.selection().is_empty() {
                let count = editor.mark_word_at_cursor(color);
                state.status = format!("Colore {color}: {count} occorrenze evidenziate");
            } else if editor.mark_selection(color) {
                state.status = format!("Marcato con colore {color}");
            } else {
                state.status = format!("Marchio colore {color} rimosso");
            }
        }
        Action::ClearMarks => {
            if let Some(editor) = state.active_editor_mut() {
                editor.clear_marks();
            }
            state.status = "Marchi rimossi".to_string();
        }
        Action::OpenContainingFolder => match active_path(state) {
            Some(path) => state.status = open_containing_folder(&path),
            None => state.status = "Nessun documento attivo".to_string(),
        },
        Action::Palette => {
            state.palette_open = true;
            state.palette_query.clear();
            state.palette_selection = 0;
            state.set_editor_keyboard(false);
            return Task::batch([
                operation::focus(PALETTE_INPUT),
                operation::scroll_to(
                    PALETTE_LIST,
                    iced::widget::scrollable::AbsoluteOffset {
                        x: Some(0.0),
                        y: Some(0.0),
                    },
                ),
            ]);
        }
        Action::ToggleToolbar => return update(state, Msg::SettingToggle(SettingKind::Toolbar)),
        Action::CustomizeToolbar => {
            state.toolbar_dialog = Some(customize_toolbar::Dialog::new(
                state.settings.toolbar_items(),
            ));
            state.set_editor_keyboard(false);
        }
        Action::QuickSearch => {
            if let Some(tab) = state.active()
                && state.sheet_tabs.contains_key(&tab)
            {
                return sheet_tab::open_search(state, tab);
            }
            // Una sola barra di ricerca (quella rapida nella toolbar):
            // Ctrl+F la mostra se nascosta e le dà il fuoco.
            if !state.settings.toolbar() {
                state.settings.toggle_toolbar();
            }
            if !state.settings.quick_search() {
                state.settings.toggle_quick_search();
            }
            return incremental::open_for_quick_search(state);
        }
        Action::ToggleQuickSearch => {
            state.settings.toggle_quick_search();
            state.status = on_off("Barra di ricerca rapida", state.settings.quick_search());
            if state.settings.quick_search() && state.settings.toolbar() {
                // Il campo di ricerca rapida prende il fuoco: senza questo
                // anche l'editor riceveva i tasti digitati e li inseriva nel
                // documento. Un clic nell'editor riattiva la tastiera.
                state.set_editor_keyboard(false);
                return if state.incremental.is_some() {
                    incremental::open_for_quick_search(state)
                } else {
                    operation::focus(QUICK_SEARCH_INPUT)
                };
            }
            if !state.settings.quick_search() {
                if state.incremental.is_some() {
                    incremental::close(state);
                } else {
                    state.set_editor_keyboard(true);
                }
            }
        }
        Action::ToggleLangToolbar => {
            state.settings.toggle_lang_toolbar();
            state.status = on_off("Barra LaTeX/Markdown", state.settings.lang_toolbar());
        }
        Action::ToggleStatusbar => {
            return update(state, Msg::SettingToggle(SettingKind::Statusbar));
        }
        Action::ToggleLineNumbers => {
            return update(state, Msg::SettingToggle(SettingKind::LineNumbers));
        }
        Action::ToggleBreadcrumbs => {
            let value = state.settings.toggle_breadcrumbs();
            state.status = on_off("Barra di navigazione", value);
        }
        Action::ToggleStickyScroll => {
            return update(state, Msg::SettingToggle(SettingKind::StickyScroll));
        }
        Action::TogglePanelZoom => {
            state.panel_zoom = !state.panel_zoom;
            state.settings.set_panel_zoom(state.panel_zoom);
            state.status = on_off("Pannello ingrandito", state.panel_zoom);
        }
        Action::ToggleFoldMargin => {
            state.settings.toggle_fold_margin();
            state.apply_settings();
            state.status = on_off("Margine di piegatura", state.settings.show_fold_margin());
        }
        Action::ToggleWordWrap => return update(state, Msg::SettingToggle(SettingKind::WordWrap)),
        Action::ToggleMinimap => return update(state, Msg::SettingToggle(SettingKind::Minimap)),
        Action::ToggleMinimapHover => {
            let enabled = state.settings.toggle_minimap_hover_preview();
            // L'anteprima hover ha senso solo con la minimappa accesa:
            // attivandola si accende anche quella, se era spenta.
            if enabled && !state.settings.show_minimap() {
                state.settings.toggle_minimap();
            }
            state.status = on_off(
                "Anteprima minimappa",
                state.settings.minimap_hover_preview(),
            );
        }
        Action::ToggleShowWhitespace => {
            state.settings.toggle_show_whitespace();
            state.apply_settings();
            state.status = on_off(
                "Spazi e tabulazioni visibili",
                state.settings.show_whitespace(),
            );
        }
        Action::ToggleShowEol => {
            state.settings.toggle_show_eol();
            state.apply_settings();
            state.status = on_off("Fine riga visibile", state.settings.show_eol());
        }
        Action::ToggleTypewriterMode => {
            state.settings.toggle_typewriter_mode();
            state.apply_settings();
            state.status = on_off(
                "Modalità macchina da scrivere",
                state.settings.typewriter_mode(),
            );
        }
        Action::ToggleFocusMode => {
            state.focus_mode = !state.focus_mode;
            state.settings.set_focus_mode(state.focus_mode);
            state.status = on_off("Modalità senza distrazioni", state.focus_mode);
            // Uscendo dalla focus mode il pannello anteprima viene
            // rimontato da zero: ripristina lo scroll continuo salvato.
            if !state.focus_mode
                && state.panels.right_open
                && let Some(task) = pdf_scroll_restore_active_task(state)
            {
                return task;
            }
        }
        Action::ToggleGitGutter => {
            state.settings.toggle_git_gutter();
            state.apply_settings();
            state.git_cache.clear();
            state.ensure_git();
            state.status = on_off("Variazioni Git nel margine", state.settings.git_gutter());
            // Accendere la vista senza mostrare lo stato del repository
            // sembrava "non succedere nulla": apri il resoconto porcelain.
            if state.settings.git_gutter()
                && let Some(path) = active_path(state)
            {
                state.info = Some(("Stato Git".to_string(), gitview::status_report(&path)));
            }
        }
        Action::ToggleGitBlame => {
            state.settings.toggle_git_blame_inline();
            state.apply_settings();
            state.git_cache.clear();
            state.ensure_git();
            state.status = on_off("Git Blame per riga", state.settings.git_blame_inline());
            if state.settings.git_blame_inline()
                && let Some(path) = active_path(state)
            {
                state.info = Some(("Stato Git".to_string(), gitview::status_report(&path)));
            }
        }
        Action::ToggleTheme => return update(state, Msg::SettingToggle(SettingKind::Theme)),
        Action::ZoomIn | Action::ZoomOut | Action::ZoomReset => {
            if let Some(split) = &mut state.split {
                let panel = split.active_panel;
                let size = split.zoom[panel];
                split.zoom[panel] = match action {
                    Action::ZoomIn => (size + 1).min(48),
                    Action::ZoomOut => (size - 1).max(8),
                    _ => 11,
                };
                if split.sync_zoom {
                    let zoom = split.zoom[panel];
                    split.zoom[1 - panel] = zoom;
                }
                state.apply_split_zoom(0);
                state.apply_split_zoom(1);
                let size = state.split.as_ref().map_or(size, |split| split.zoom[panel]);
                state.status = format!("Dimensione carattere pannello: {size}");
                return Task::none();
            }
            let size = state.settings.font_size();
            match action {
                Action::ZoomIn => state.settings.set_font_size(size + 1),
                Action::ZoomOut => state.settings.set_font_size(size - 1),
                _ => state.settings.reset_font_size(),
            };
            state.apply_settings();
            state.status = format!("Dimensione carattere: {}", state.settings.font_size());
        }
        Action::SplitSideBySide => {
            state.open_split(SplitOrientation::SideBySide);
        }
        Action::SplitTopBottom => {
            state.open_split(SplitOrientation::TopBottom);
        }
        Action::RotateSplit => {
            state.rotate_split();
        }
        Action::MoveTabToOtherPanel => {
            state.move_tab_to_other_panel();
        }
        Action::ToggleSyncCursor => state.toggle_split_cursor_sync(),
        Action::ToggleSyncZoom => state.toggle_split_zoom_sync(),
        Action::CloseSplitView => {
            state.close_split_view();
        }
        Action::ClosePanel => {
            state.close_active_panel();
        }
        Action::ToggleLeftPanel => return update(state, Msg::ToggleLeftPanel),
        Action::LeftPanel(index) => {
            let label = menu::LEFT_TABS[index];
            if state.panels.dock_open(index) {
                state.panels.set_dock(index, false);
                state.status = format!("Pannello nascosto: {label}");
            } else {
                state.status = format!("Pannello: {label}");
                return open_dock(state, index);
            }
        }
        Action::ToggleLeftPanelSide => {
            let right = !state.settings.left_panel_on_right();
            state.settings.set_left_panel_side(right);
            state.status = if right {
                "Pannello laterale a destra".to_string()
            } else {
                "Pannello laterale a sinistra".to_string()
            };
        }
        Action::SetPreviewPosition(position) => {
            state.settings.set_preview_position(position.key());
            state.status = format!("Anteprima: {}", position.label().to_lowercase());
            // Il rendering ad aree legge la posizione dal layout: sposta
            // anche il pannello anteprima (la setting resta per la
            // migrazione delle vecchie sessioni).
            if state.panels.has_dock_layout() {
                let area = match position {
                    menu::PreviewPosition::Left => DockArea::Left,
                    menu::PreviewPosition::Bottom => DockArea::Bottom,
                    menu::PreviewPosition::Right => DockArea::Right,
                };
                state
                    .panels
                    .move_panel(oxi_session::PANEL_PREVIEW, area, None, usize::MAX);
                state.save_workspace();
            }
        }
        Action::ToggleBottomPanel => return update(state, Msg::ToggleBottomPanel),
        Action::BottomPanel(index) => return update(state, Msg::BottomTab(index)),
        Action::ToggleRightPanel => return update(state, Msg::ToggleRightPanel),
        Action::ToggleProjectManager => {
            if state.panels.dock_open(4) {
                state.panels.set_dock(4, false);
                state.status = "Project Manager nascosto".to_string();
            } else {
                state.settings.set_focus_mode(false);
                state.status = format!("Project Manager: {} file", state.project.files().len());
                return open_dock(state, 4);
            }
        }
        Action::FindOpenDocuments => {
            find_dock::open(state, 3);
            if state.find.all_query.is_empty() {
                state.find.all_query = state.find_query.clone();
            }
            state.set_editor_keyboard(false);
        }
        Action::GotoMatch => goto_matching(state),
        Action::Context(cmd) => return context_menu::run(state, cmd),
        Action::TogglePlainTextMode => {
            let path = active_path(state);
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let was_plain = editor.highlight_mode() == HighlightMode::Plain;
                let mode = if was_plain {
                    path.map_or(HighlightMode::Latex, |path| HighlightMode::for_path(&path))
                } else {
                    HighlightMode::Plain
                };
                editor.set_highlight_mode(mode);
                // Verso il tipo da estensione = Auto; verso Plain = scelta.
                state.language_auto.insert(tab, was_plain);
                state.status = format!("Linguaggio: {}", menu::language_label(mode));
            }
        }
        Action::CharacterPanel => {
            // Checkable upstream: un secondo click chiude il pannello.
            character_panel::toggle(state);
        }
        Action::GlobalLatexReferences => latex_global_references(state),
        Action::LatexRefCheck => {
            // Pannello (non più modale): la tastiera resta all'editor.
            state.open_refcheck();
            return Task::none();
        }
        Action::SetLanguage(mode) => {
            if let Some(tab) = state.active() {
                state.language_auto.insert(tab, false);
            }
            if let Some(editor) = state.active_editor_mut() {
                editor.set_highlight_mode(mode);
                state.status = format!("Linguaggio: {}", menu::language_label(mode));
                state.refresh_outline();
            }
        }
        Action::SetLanguageAuto => {
            if let Some(tab) = state.active() {
                state.language_auto.insert(tab, true);
            }
            let mode = active_path(state)
                .map_or(HighlightMode::Plain, |path| HighlightMode::for_path(&path));
            if let Some(editor) = state.active_editor_mut() {
                editor.set_highlight_mode(mode);
                state.status = format!("Linguaggio: {} (automatico)", menu::language_label(mode));
                state.refresh_outline();
            }
        }
        Action::NextLanguage => cycle_highlight(state),
        Action::ToggleReadOnly => {
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let value = !editor.is_read_only();
                editor.set_read_only(value);
                if value {
                    state.readonly.insert(tab);
                } else {
                    state.readonly.remove(&tab);
                }
                state.status = if value {
                    "Documento in sola lettura".to_string()
                } else {
                    "Documento modificabile".to_string()
                };
            }
        }
        Action::ToggleAutoIndent => {
            let value = state.settings.toggle_auto_indent();
            state.apply_settings();
            state.status = format!(
                "Rientro automatico: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::ToggleAutoIndentPaste => {
            let value = state.settings.toggle_auto_indent_paste();
            state.status = format!(
                "Auto-indenta su incolla: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::ToggleAutoClose => {
            let value = state.settings.toggle_auto_close();
            state.apply_settings();
            state.status = format!(
                "Chiusura automatica parentesi: {}",
                if value { "attiva" } else { "disattiva" }
            );
        }
        Action::ToggleSmartTypography => {
            let value = state.settings.toggle_smart_typography();
            state.apply_settings();
            state.status = format!(
                "Tipografia intelligente: {}",
                if value { "attiva" } else { "disattiva" }
            );
        }
        Action::ToggleParagraphFocus => {
            let value = state.settings.toggle_paragraph_focus();
            state.apply_settings();
            state.status = format!(
                "Focus paragrafo: {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Action::IncrementalSearch => {
            if state.incremental.is_some() {
                incremental::close(state);
            } else {
                if !state.settings.toolbar() {
                    state.settings.toggle_toolbar();
                }
                if !state.settings.quick_search() {
                    state.settings.toggle_quick_search();
                }
                return incremental::open(state);
            }
        }
        Action::ToggleSmartHighlight => {
            let enabled = !state.settings.smart_highlight();
            state.settings.set_smart_highlight(enabled);
            for editor in state.documents.values_mut() {
                editor.update_word_highlights(enabled);
            }
            state.status = format!(
                "Evidenziazione automatica parola: {}",
                if enabled { "attiva" } else { "disattivata" }
            );
        }
        Action::ToggleFollowFile => {
            let value = state.settings.toggle_follow_file();
            state.follow_mtimes.clear();
            if value {
                if let Some(tab) = state.active()
                    && let Some(path) = active_path(state)
                    && let Ok(meta) = fs::metadata(&path)
                {
                    let stamp = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    state.follow_mtimes.insert(tab, (stamp, meta.len()));
                }
                state.status = "Segui file attivo: ricarica quando il file cambia".to_string();
            } else {
                state.status = "Segui file disattivato".to_string();
            }
        }
        Action::FoldAll => {
            let count = state.active_editor_mut().map_or(0, Editor::fold_all);
            state.status = format!("Piegati {count} blocchi");
        }
        Action::UnfoldAll => {
            if let Some(editor) = state.active_editor_mut() {
                editor.unfold_all();
            }
            state.status = "Blocchi espansi".to_string();
        }
        Action::SetEncoding(choice) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            state.encodings.insert(tab, choice);
            let bom = match choice {
                menu::EncodingChoice::Utf8Bom => Some(oxi_encoding::Bom::Utf8),
                menu::EncodingChoice::Utf16Le => Some(oxi_encoding::Bom::Utf16Le),
                menu::EncodingChoice::Utf16Be => Some(oxi_encoding::Bom::Utf16Be),
                _ => None,
            };
            let label = choice.detection_label();
            let line_ending = state
                .active_editor()
                .map_or(oxi_encoding::LineEnding::Lf, |editor| {
                    oxi_encoding::detect_line_ending(editor.text())
                });
            if let Some(detection) = state.detections.get_mut(&tab) {
                detection.label = label;
                detection.bom = bom;
                detection.line_ending = line_ending;
            } else {
                state.detections.insert(
                    tab,
                    oxi_encoding::Detection {
                        label,
                        bom,
                        confidence: Some(1.0),
                        method: oxi_encoding::Method::Guess,
                        needs_review: false,
                        line_ending,
                    },
                );
            }
            state.status = format!("Codifica al salvataggio: {}", choice.label());
        }
        Action::SetIndentTabs(use_tabs) => {
            state.settings.set_use_tabs(use_tabs);
            state.apply_settings();
            state.status = if use_tabs {
                "Rientro con tabulazioni".to_string()
            } else {
                "Rientro con spazi".to_string()
            };
        }
        Action::IndentWidth => {
            state.prompt = Some(Prompt {
                title: "Larghezza rientro".to_string(),
                hint: "Colonne per livello di rientro (1–16)".to_string(),
                value: state.settings.tab_width().to_string(),
                kind: PromptKind::IndentWidth,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToggleSpellCheck => {
            let enabled = state.settings.toggle_spell_check();
            state.status = if enabled {
                "Controllo ortografico attivo".to_string()
            } else {
                state.spell_words.clear();
                state.update_editor_diagnostics();
                "Controllo ortografico disattivo".to_string()
            };
            if enabled {
                return spell_task(state);
            }
        }
        Action::SpellReview => return spell::open(state),
        Action::SetDictionary(code) => {
            state.settings.set_dictionary_language(code);
            state.status = format!("Lingua dizionario: {code}");
            if state.settings.spell_check() {
                return spell_task(state);
            }
        }
        Action::SetLineEnding(choice) => {
            let sequence = choice.sequence();
            let position = state
                .active()
                .and_then(|tab| state.documents.get(&tab))
                .map(Editor::cursor_position);
            let tab = state.active();
            let applied = state.edit_with(|text, _| {
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                let converted = if sequence == "\n" {
                    normalized
                } else {
                    normalized.replace('\n', sequence)
                };
                (converted != text).then_some(textops::Edit {
                    start: 0,
                    end: text.len(),
                    text: converted,
                    selection: (0, 0),
                })
            });
            if applied {
                if let Some(tab) = tab {
                    if let Some((line, column)) = position
                        && let Some(editor) = state.documents.get_mut(&tab)
                    {
                        let at = editor.offset_for(line, column);
                        editor.set_selection(Selection::caret(at));
                    }
                    let line_ending = match choice {
                        menu::LineEndingChoice::Lf => oxi_encoding::LineEnding::Lf,
                        menu::LineEndingChoice::Crlf => oxi_encoding::LineEnding::CrLf,
                        menu::LineEndingChoice::Cr => oxi_encoding::LineEnding::Cr,
                    };
                    if let Some(detection) = state.detections.get_mut(&tab) {
                        detection.line_ending = line_ending;
                    }
                }
                state.status = format!("Fine riga: {}", choice.label());
            }
        }
        Action::ToggleBom => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let mut detection =
                state
                    .detections
                    .get(&tab)
                    .cloned()
                    .unwrap_or(oxi_encoding::Detection {
                        label: "UTF-8",
                        bom: None,
                        confidence: Some(1.0),
                        method: oxi_encoding::Method::Utf8Strict,
                        needs_review: false,
                        line_ending: state
                            .active_editor()
                            .map_or(oxi_encoding::LineEnding::Lf, |editor| {
                                oxi_encoding::detect_line_ending(editor.text())
                            }),
                    });
            let enabled = detection.bom.is_none();
            if enabled {
                // La BOM segue la codifica corrente: UTF-16/32 conservano
                // il loro byte order, le altre commutano a UTF-8 BOM.
                let choice = state.encodings.get(&tab).copied();
                match choice {
                    Some(menu::EncodingChoice::Utf16Le | menu::EncodingChoice::Utf16LeNoBom) => {
                        detection.bom = Some(oxi_encoding::Bom::Utf16Le);
                        detection.label = "UTF-16LE";
                        state.encodings.insert(tab, menu::EncodingChoice::Utf16Le);
                    }
                    Some(menu::EncodingChoice::Utf16Be | menu::EncodingChoice::Utf16BeNoBom) => {
                        detection.bom = Some(oxi_encoding::Bom::Utf16Be);
                        detection.label = "UTF-16BE";
                        state.encodings.insert(tab, menu::EncodingChoice::Utf16Be);
                    }
                    _ => {
                        detection.bom = Some(oxi_encoding::Bom::Utf8);
                        detection.label = "UTF-8";
                        state.encodings.insert(tab, menu::EncodingChoice::Utf8Bom);
                    }
                }
            } else {
                detection.bom = None;
                let next = match state.encodings.get(&tab).copied() {
                    Some(menu::EncodingChoice::Utf8Bom) => Some(menu::EncodingChoice::Utf8),
                    Some(menu::EncodingChoice::Utf16Le) => Some(menu::EncodingChoice::Utf16LeNoBom),
                    Some(menu::EncodingChoice::Utf16Be) => Some(menu::EncodingChoice::Utf16BeNoBom),
                    _ => None,
                };
                if let Some(next) = next {
                    state.encodings.insert(tab, next);
                }
            }
            state.detections.insert(tab, detection);
            state.status = format!(
                "BOM Unicode: {}",
                if enabled {
                    "scritto al salvataggio"
                } else {
                    "rimosso"
                }
            );
        }
        Action::WordCount => {
            if let Some(editor) = state.active_editor() {
                let selected = editor.selected_text();
                let (scope, source) = if selected.is_empty() {
                    ("Documento", editor.text())
                } else {
                    ("Selezione", selected)
                };
                let (words, chars, lines) = textops::word_count(source);
                let no_spaces = source.chars().filter(|c| !c.is_whitespace()).count();
                state.info = Some((
                    "Conteggio parole".to_string(),
                    format!(
                        "{scope}\n\nParole: {words}\nCaratteri: {chars}\nCaratteri (senza spazi): {no_spaces}\nRighe: {lines}"
                    ),
                ));
            }
        }
        Action::WordFrequency => word_freq_panel::toggle(state),
        Action::WritingGoal => {
            state.prompt = Some(Prompt {
                title: "Obiettivo di scrittura".to_string(),
                hint: "Parole da raggiungere (0 per rimuovere)".to_string(),
                value: state.writing_goal.to_string(),
                kind: PromptKind::WritingGoal,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Action::ToggleTask => {
            let changed = {
                let mut edit = None;
                state.edit_with(|text, sel| {
                    edit = textops::toggle_checklist(text, sel);
                    edit.clone()
                });
                edit.is_some()
            };
            if !changed {
                state.status = "La riga non è un'attività Markdown (- [ ] / - [x])".to_string();
            }
        }
        Action::MarkdownToc => {
            let mut applied = false;
            state.edit_with(|text, sel| {
                let at = sel.0.min(text.len());
                let edit = tools::markdown_toc(text, at);
                applied = true;
                Some(edit)
            });
            if applied {
                state.status = "Indice Markdown inserito/aggiornato".to_string();
            }
        }
        Action::MarkdownWikilink => {
            state.status = "Scegli il documento da collegare...".to_string();
            return Task::perform(open_dialog(), |paths| {
                Msg::WikilinkPicked(paths.into_iter().next())
            });
        }
        Action::MarkdownBacklinks => markdown_backlinks(state),
        Action::RemoveMarkers => {
            state.find_matches.clear();
            state.find_index = 0;
            if let Some(editor) = state.active_editor_mut() {
                editor.set_find_highlights(Vec::new());
            }
            state.status = "Marcatori rimossi".to_string();
        }
        Action::RemoveErrors => {
            state.build_diagnostics.clear();
            state.build_output.clear();
            state.build_output_lines = 0;
            state.update_editor_diagnostics();
            state.status = "Indicatori di errore rimossi".to_string();
        }
        Action::PageSetup => print::open_setup(state),
        Action::Print => print::open(state, print::Goal::Print),
        Action::RestoreRecentPick => {
            let mut paths = state.settings.pinned_paths();
            for path in state.settings.recent_files() {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
            let items: Vec<String> = paths
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            if items.is_empty() {
                state.status = "Nessun file recente".to_string();
            } else {
                state.chooser = Some(Chooser {
                    title: "Ripristina file recente".to_string(),
                    data: items.clone(),
                    items,
                    kind: ChooserKind::Recents,
                    filter: String::new(),
                });
                state.set_editor_keyboard(false);
            }
        }
        Action::PrintPreview => print::open(state, print::Goal::Preview),
        Action::GeneratePdf => {
            if is_markdown_document(state) {
                ask_markdown_pdf_source(state);
                return Task::none();
            }
            let name = active_name_pdf(state);
            state.status = "Scegli dove generare il PDF...".to_string();
            return Task::perform(save_as_dialog(name), Msg::GeneratePdfPicked);
        }
        Action::ExportAs => {
            let formats = export_as::formats_for(state);
            if formats.is_empty() {
                state.status = "Nessun documento da esportare".to_string();
            } else {
                state.chooser = Some(Chooser {
                    title: "Esporta come".to_string(),
                    items: formats.iter().map(|f| f.label().to_string()).collect(),
                    kind: ChooserKind::ExportFormat,
                    filter: String::new(),
                    data: formats.iter().map(|f| f.extension().to_string()).collect(),
                });
                state.set_editor_keyboard(false);
            }
        }
        Action::MarkdownExportDocx => {
            return export_as::pick_native(state, ExportFormat::Docx);
        }
        Action::MarkdownExportLatex => {
            return export_as::pick_native(state, ExportFormat::Tex);
        }
        Action::Build => return start_build(state),
        Action::Run => return start_build_mode(state, BuildMode::Run),
        Action::BuildOnly => return start_build_mode(state, BuildMode::Build),
        Action::BuildAndView => {
            // Bit prima del mirror: `start_build` attiva il pannello
            // Build e `sync_legacy` ricalcola `right_open` dal bit 12;
            // senza bit, la preview appena chiesta si richiuderebbe.
            if state.panels.has_dock_layout() {
                state.panels.activate_panel(oxi_session::PANEL_PREVIEW);
            }
            state.panels.right_open = true;
            return start_build_mode(state, BuildMode::Build);
        }
        Action::StopBuild => {
            if state.build_running {
                state.build_cancel.cancel();
                state.status = "Build annullata".to_string();
            } else {
                state.status = "Nessuna build in corso".to_string();
            }
        }
        Action::BuildProfiles => {
            profiles_open(state);
            state.status = "Profili di compilazione".to_string();
        }
        Action::RunTestAtCursor => return test_runner::run_at_cursor(state),
        Action::RunAllTests => return test_runner::run_all(state),
        Action::DebugStart => return debug_session::start(state),
        Action::DebugContinue => return debug_session::continue_(state),
        Action::DebugStop => return debug_session::stop(state),
        Action::DebugStepOver => return debug_session::step(state, "next"),
        Action::DebugStepInto => return debug_session::step(state, "stepIn"),
        Action::DebugStepOut => return debug_session::step(state, "stepOut"),
        Action::DebugToggleBreakpoint => return debug_session::toggle_breakpoint(state),
        Action::DebugClearBreakpoints => return debug_session::clear_breakpoints(state),
        Action::DebugConditionalBreakpoint => {
            return debug_session::edit_breakpoint_condition(state, false);
        }
        Action::DebugLogpoint => return debug_session::edit_breakpoint_condition(state, true),
        Action::ProjectTasks => {
            let dir = active_path(state)
                .map(|path| project_directory(&path))
                .unwrap_or_else(|| state.file_browser_root.clone());
            // tasks.json utente (formato Zed, interop inclusa) risolti sul
            // documento attivo, poi le attività scoperte per progetto.
            let ctx = task_context_for(state, &dir);
            let templates = oxi_build::zed_tasks::load_tasks(&[dir.clone(), paths::config_dir()]);
            let mut names: Vec<String> = Vec::new();
            let mut commands: Vec<String> = Vec::new();
            for task in oxi_build::zed_tasks::resolve_tasks(&templates, &ctx) {
                names.push(task.label.clone());
                commands.push(task_shell_command(&task));
            }
            for task in oxi_build::tasks::discover_tasks(&dir) {
                names.push(task.name);
                commands.push(task.cmd);
            }
            if names.is_empty() {
                state.status = format!("Nessuna attività di progetto in {}", dir.display());
                return Task::none();
            }
            state.chooser = Some(Chooser {
                title: format!("Attività di progetto — {}", dir.display()),
                items: names,
                kind: ChooserKind::ProjectTask,
                filter: String::new(),
                data: commands,
            });
            state.set_editor_keyboard(false);
        }
        Action::NextError => return goto_diagnostic(state, true),
        Action::PreviousError => return goto_diagnostic(state, false),
        Action::CleanAuxNow => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            // Gli ausiliari stanno accanto alla radice del progetto
            // (la stessa risoluzione di `RunAux`), non al file attivo:
            // senza un «magic comment» la radice è il file stesso.
            let root = resolve_project_root(&path, state.active_editor().map(Editor::text));
            let base = aux::auxiliary_base(&root);
            let keep_synctex = state.settings.keep_synctex();
            let removed = aux::clean_aux_files(&base, keep_synctex);
            let mut status = if removed.is_empty() {
                "Nessun file ausiliario da rimuovere".to_string()
            } else {
                format!(
                    "Rimossi {} file ausiliari: {}",
                    removed.len(),
                    removed.join(", ")
                )
            };
            if !keep_synctex && removed.iter().any(|name| name.ends_with(".synctex.gz")) {
                status.push_str(" (SyncTeX non disponibile finché non ricompili con .synctex.gz)");
            }
            state.status = status;
        }
        Action::ToggleCleanAuxBefore => {
            state.settings.toggle_clean_aux_before();
            state.status = on_off(
                "Pulisci ausiliari prima di compilare",
                state.settings.clean_aux_before(),
            );
        }
        Action::ToggleCleanAuxAfter => {
            state.settings.toggle_clean_aux_after();
            state.status = on_off(
                "Pulisci ausiliari dopo la compilazione",
                state.settings.clean_aux_after(),
            );
        }
        Action::ToggleKeepSynctex => {
            state.settings.toggle_keep_synctex();
            state.status = on_off("Conserva .synctex.gz", state.settings.keep_synctex());
        }
        Action::ToggleDraftMode => {
            state.settings.toggle_draft_mode();
            state.status = on_off("Modalità bozza (senza PDF)", state.settings.draft_mode());
        }
        Action::ToggleAuxiliaryAuto => {
            state.settings.toggle_latex_auxiliary_auto();
            state.status = on_off(
                "Strumenti ausiliari automatici",
                state.settings.latex_auxiliary_auto(),
            );
        }
        Action::ToggleAutoCleanRetry => {
            state.settings.toggle_latex_auto_clean_retry();
            state.status = on_off(
                "Auto-pulizia ausiliari obsoleti",
                state.settings.latex_auto_clean_retry(),
            );
        }
        Action::ToggleBuildOnSave => {
            state.settings.toggle_trigger_on_save();
            state.status = on_off("Compila al salvataggio", state.settings.trigger_on_save());
        }
        Action::ToggleBuildOnEdit => {
            state.settings.toggle_trigger_on_edit();
            state.status = on_off(
                "Compila durante la modifica",
                state.settings.trigger_on_edit(),
            );
        }
        Action::ToggleBuildOnFileChange => {
            state.settings.toggle_trigger_on_file_change();
            state.status = on_off(
                "Compila al cambio dei file di progetto",
                state.settings.trigger_on_file_change(),
            );
        }
        Action::ToggleUnifiedErrors => {
            state.settings.toggle_unified_errors();
            state.status = on_off(
                "Errori unificati LSP + Build",
                state.settings.unified_errors(),
            );
        }
        Action::BuildProfile(profile) => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let extension = profile_extension(&path);
            let project = project_profiles(&path);
            if state.profile_store.get(&profile).is_none() && !project.contains_key(&profile) {
                state.status = format!("Profilo sconosciuto: {profile}");
                return Task::none();
            }
            match state
                .profile_store
                .set_profile_override(&extension, &profile)
            {
                Ok(()) => {
                    if let Some(selected) = state.profile_store.get(&profile) {
                        let lower = profile.to_lowercase();
                        let engine = if lower.contains("xelatex") {
                            Some("xelatex")
                        } else if lower.contains("lualatex") {
                            Some("lualatex")
                        } else if lower.contains("tectonic") {
                            Some("tectonic")
                        } else if lower.contains("pdflatex") {
                            Some("pdflatex")
                        } else {
                            None
                        };
                        if let Some(engine) = engine
                            && selected
                                .normalized_extensions()
                                .iter()
                                .any(|ext| matches!(ext.as_str(), ".tex" | ".ltx" | ".latex"))
                        {
                            state.settings.set_build_engine(engine);
                        }
                    }
                    state.status = format!("Profilo {extension}: {profile}");
                }
                Err(error) => state.status = format!("Profili non salvati: {error}"),
            }
        }
        Action::BuildProfileAuto => {
            let Some(path) = active_path(state) else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let extension = profile_extension(&path);
            match state.profile_store.clear_profile_override(&extension) {
                Ok(()) => {
                    // Default di schema per build/engine (oxi-config).
                    if matches!(extension.as_str(), ".tex" | ".ltx" | ".latex") {
                        state.settings.set_build_engine("latexmk");
                    }
                    let active = active_profile_name(state).unwrap_or_else(|| "nessuno".into());
                    state.status = format!("Profilo {extension}: automatico ({active})");
                }
                Err(error) => state.status = format!("Profili non salvati: {error}"),
            }
        }
        Action::Preview => {
            if state.panels.right_open {
                state.panels.right_open = false;
                state.status = "Anteprima chiusa".to_string();
                return Task::none();
            }
            state.panels.right_open = true;
            state.refresh_markdown();
            state.refresh_outline();
            let request = request_pdf_preview(state);
            // Il pannello rimontato riparte da scroll 0: torna all'offset
            // continuo salvato per la scheda attiva.
            return match pdf_scroll_restore_active_task(state) {
                Some(scroll) => Task::batch([request, scroll]),
                None => request,
            };
        }
        Action::MathPreview => return math_preview_action(state),
        Action::SyncTexForward => return sync_tex_forward(state),
        Action::LspDiagnostics => return start_lsp(state),
        Action::LspComplete => {
            state.refresh_local_completion(true);
            // Ctrl+Spazio richiede sempre il completamento LSP quando esiste
            // un server per il documento (anche se l'auto-completamento LSP
            // è spento nelle Preferenze); il popup locale resta disponibile
            // come fallback se non c'è server.
            if lsp_context(state).is_some() {
                return start_lsp_completion(state, true);
            }
            if state.completion_open {
                state.status = format!(
                    "Completamento: {} suggerimenti",
                    state.completion_items.len()
                );
            }
            return Task::none();
        }
        Action::LspHover => return start_lsp_hover(state),
        Action::LspDefinition => return start_lsp_definition(state),
        Action::LspCodeActions => return start_lsp_code_actions(state),
        Action::LspReferences => return start_lsp_references(state),
        Action::LspCallHierarchy => return start_lsp_call_hierarchy(state),
        Action::LspTypeDefinition => return start_lsp_type_definition(state),
        Action::LspImplementation => return start_lsp_implementation(state),
        Action::LspRename => {
            let selected = state
                .active_editor()
                .map(|editor| editor.selected_text().to_string())
                .unwrap_or_default();
            state.prompt = Some(Prompt {
                title: "Rinomina simbolo".to_string(),
                hint: "Nuovo nome".to_string(),
                value: selected,
                kind: PromptKind::LspRename,
            });
            state.set_editor_keyboard(false);
            state.status = "Rinomina simbolo: inserisci il nuovo nome".to_string();
            return operation::focus(PROMPT_INPUT);
        }
        Action::LspFormat => return start_lsp_format(state),
        Action::Plugin(plugin, command) => return update(state, Msg::RunPlugin(plugin, command)),
        Action::ActivateTab(tab) => return update(state, Msg::Tab(tab)),
        Action::NextTab => {
            state.model.apply(Command::ActivateMru(1));
            if let Some(tab) = state.active() {
                return update(state, Msg::Tab(tab));
            }
        }
        Action::Shortcuts => {
            let menus = state.commands();
            let mut body = String::new();
            for (path, entry) in menu::leaves(&menus) {
                if let Entry::Item { shortcut, .. } = entry
                    && !shortcut.is_empty()
                {
                    body.push_str(&format!("{shortcut:<18} {path}\n"));
                }
            }
            body.push_str("\nCon un menu aperto: ↑ ↓ per scegliere, → ← per sottomenu e menu vicini, Invio per eseguire, Esc per chiudere. F10 apre la barra dei menu.");
            state.info = Some(("Scorciatoie da tastiera".to_string(), body));
        }
        Action::Manual => open_manual(state),
        Action::CheckUpdates => {
            // Solo su richiesta esplicita: nessun controllo automatico
            // all'avvio. Nei test `OXIPAD_NO_UPDATE_CHECK` evita la rete.
            if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                state.info = Some((
                    "Controlla aggiornamenti".to_string(),
                    format!(
                        "OxiPad {versione} (commit {hash})\n\nPagina delle release:\n{URL}\n\nNessuna connessione è stata aperta nei test: apri il collegamento nel browser.",
                        versione = env!("OXIPAD_VERSION"),
                        hash = GIT_HASH,
                        URL = OXI_RELEASES_URL,
                    ),
                ));
                return Task::none();
            }
            state.status = "Controllo aggiornamenti…".to_string();
            return Task::perform(
                async {
                    let agent = ureq::AgentBuilder::new()
                        .timeout(std::time::Duration::from_secs(8))
                        .build();
                    let response = agent
                        .get("https://api.github.com/repos/buzzqw/OxiPad/releases/latest")
                        .set("User-Agent", "oxipad")
                        .call()
                        .map_err(|error| match error {
                            ureq::Error::Status(404, _) => UpdateCheckError::NoRelease,
                            other => UpdateCheckError::Failed(other.to_string()),
                        })?;
                    let body: serde_json::Value = response
                        .into_json()
                        .map_err(|error| UpdateCheckError::Failed(error.to_string()))?;
                    let tag = body
                        .get("tag_name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("?")
                        .to_string();
                    let url = body
                        .get("html_url")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(OXI_RELEASES_URL)
                        .to_string();
                    let asset = body
                        .get("assets")
                        .and_then(serde_json::Value::as_array)
                        .and_then(|assets| release_asset(assets, std::env::consts::ARCH));
                    let notes = body
                        .get("body")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    Ok::<ReleaseInfo, UpdateCheckError>(ReleaseInfo {
                        tag,
                        url,
                        asset,
                        notes,
                    })
                },
                Msg::UpdateCheckDone,
            );
        }
        Action::OpenProjectGitHub => {
            let status = open_url(OXI_GITHUB_URL);
            state.status = status;
        }
        Action::SupportProject => {
            let status = open_url(PAYPAL_URL);
            state.status = status;
        }
        Action::About => {
            state.info = Some((
                "Informazioni su OxiPad".to_string(),
                format!(
                    "OxiPad {} (commit {})\n\nEditor di testo e LaTeX scritto in Rust (iced).\nLicenza Apache-2.0.",
                    env!("OXIPAD_VERSION"),
                    GIT_HASH
                ),
            ));
        }
    }
    Task::none()
}

/// Percorso della scheda indicata, se presente.
fn active_tab_path(state: &State, tab: TabId) -> Option<PathBuf> {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone())
}
