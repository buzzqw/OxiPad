//! Gestione dei messaggi: Interruttori delle impostazioni, pannelli, file, git, tabelle, trascinamenti.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_panels_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Preferences(..)
            | Msg::Ai(..)
            | Msg::BibEditor(..)
            | Msg::BottomTab(..)
            | Msg::BuildMoreMenu
            | Msg::BuildPanel(..)
            | Msg::BuildTab(..)
            | Msg::Clip(..)
            | Msg::ClipboardClearHistory
            | Msg::ClipboardRemove(..)
            | Msg::CloseDock(..)
            | Msg::DockMove(..)
            | Msg::DockDragStart(..)
            | Msg::Compare(..)
            | Msg::CopyText(..)
            | Msg::CsvOpen(..)
            | Msg::CsvRemember(..)
            | Msg::Db(..)
            | Msg::DbConn(..)
            | Msg::DockSide(..)
            | Msg::FileBrowserChoose
            | Msg::FileBrowserChosen(..)
            | Msg::FileBrowserDelete(..)
            | Msg::FileBrowserFollow
            | Msg::FileBrowserHome
            | Msg::FileBrowserNewFile(..)
            | Msg::FileBrowserNewFolder(..)
            | Msg::FileBrowserOpen(..)
            | Msg::FileBrowserRename(..)
            | Msg::FileBrowserSelect(..)
            | Msg::FileBrowserSetRoot(..)
            | Msg::FileBrowserSort
            | Msg::FileBrowserToggle(..)
            | Msg::FileBrowserUp
            | Msg::Forwarded(..)
            | Msg::Ftp(..)
            | Msg::Git(..)
            | Msg::GitActionsMenu
            | Msg::GitBranchMenu
            | Msg::GitBranchesDone(..)
            | Msg::GitCheckout(..)
            | Msg::GitCommandDone(..)
            | Msg::GitFetch
            | Msg::GitNewBranchPrompt
            | Msg::GitOpDone(..)
            | Msg::GitPull
            | Msg::GitPush
            | Msg::GitRefresh
            | Msg::GitSnapshotDone(..)
            | Msg::GitStageAll
            | Msg::GitStash
            | Msg::GitStashPop
            | Msg::Hex(..)
            | Msg::History(..)
            | Msg::Include(..)
            | Msg::InlineMathCheck(..)
            | Msg::InlineMathHide(..)
            | Msg::InlineMathRendered(..)
            | Msg::JsonXml(..)
            | Msg::Lt(..)
            | Msg::OutlineDragHover(..)
            | Msg::OutlineDragStart(..)
            | Msg::OutlineFilter(..)
            | Msg::OutlineGoto(..)
            | Msg::OutlineJumpTo(..)
            | Msg::OutlineRefresh
            | Msg::OutlineSort
            | Msg::PdfTab(..)
            | Msg::PluginManager(..)
            | Msg::PopupOpen(..)
            | Msg::Pq(..)
            | Msg::Project(..)
            | Msg::ProjectOpen(..)
            | Msg::ResetPanelSize(..)
            | Msg::Rest(..)
            | Msg::SettingToggle(..)
            | Msg::Sheet(..)
            | Msg::SheetPicked(..)
            | Msg::TabDragEdge(..)
            | Msg::TabDragStart(..)
            | Msg::TabHover(..)
            | Msg::TableAlign(..)
            | Msg::TableCellInput(..)
            | Msg::TableColDelete
            | Msg::TableColInsert
            | Msg::TableDialogApply
            | Msg::TableDialogClose
            | Msg::TableRowDelete
            | Msg::TableRowInsert
            | Msg::TableSpecInput(..)
            | Msg::ToggleBottomPanel
            | Msg::ToggleLeftPanel
            | Msg::ToggleRightPanel
            | Msg::WebSearch(..)
            | Msg::WindowFocused
    )
}

/// Gestisce un messaggio del gruppo (`update_panels_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_panels(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Preferences(edit) => return preferences::update(state, edit),
        Msg::SettingToggle(kind) => {
            match kind {
                SettingKind::Theme => {
                    state.settings.toggle_theme();
                }
                SettingKind::LineNumbers => {
                    state.settings.toggle_line_numbers();
                    state.apply_settings();
                }
                SettingKind::Toolbar => {
                    state.settings.toggle_toolbar();
                }
                SettingKind::Statusbar => {
                    state.settings.toggle_statusbar();
                }
                SettingKind::RestoreSession => {
                    state.settings.toggle_restore_session();
                }
                SettingKind::RestoreUnsaved => {
                    state.settings.toggle_restore_unsaved();
                }
                SettingKind::SaveBeforeBuild => {
                    state.settings.toggle_save_before_build();
                }
                SettingKind::RespectMagicProgram => {
                    state.settings.toggle_respect_magic_program();
                }
                SettingKind::LanguageToolEnabled => {
                    state.settings.toggle_languagetool_enabled();
                }
                SettingKind::FollowSystemTheme => {
                    state.settings.toggle_follow_system_theme();
                }
                SettingKind::LanguageToolAutoStart => {
                    state.settings.toggle_languagetool_auto_start();
                }
                SettingKind::WordWrap => {
                    state.settings.toggle_word_wrap();
                }
                SettingKind::Minimap => {
                    state.settings.toggle_minimap();
                }
                SettingKind::UseTabs => {
                    state.settings.toggle_use_tabs();
                }
                SettingKind::BackupOnSave => {
                    state.settings.toggle_backup_on_save();
                }
                SettingKind::TrimTrailing => {
                    state.settings.toggle_trim_trailing();
                }
                SettingKind::AddNewlineEof => {
                    state.settings.toggle_add_newline_eof();
                }
                SettingKind::AutosaveOnFocusLoss => {
                    state.settings.toggle_autosave_on_focus_loss();
                }
                SettingKind::AutoreloadOnChange => {
                    state.settings.toggle_autoreload_on_change();
                }
                SettingKind::DeferSessionTabs => {
                    state.settings.toggle_defer_session_tabs();
                }
                SettingKind::AutobackupEnabled => {
                    state.settings.toggle_autobackup_enabled();
                    state.last_autobackup = Some(Instant::now());
                }
                SettingKind::AutosaveToBackup => {
                    state.settings.toggle_autosave_to_backup();
                }
                SettingKind::PanelAlways => {
                    state.settings.toggle_panel_always();
                }
                SettingKind::TriggerOnSave => {
                    state.settings.toggle_trigger_on_save();
                }
                SettingKind::UnifiedErrors => {
                    state.settings.toggle_unified_errors();
                }
                SettingKind::PreviewSyncCursor => {
                    let value = !state.settings.preview_sync_cursor();
                    state.settings.set_preview_sync_cursor(value);
                }
                SettingKind::PreviewMermaid => {
                    state.settings.toggle_preview_mermaid();
                }
                SettingKind::VimMode => {
                    state.settings.toggle_vim_mode_enabled();
                }
                SettingKind::LatexProjectParser => {
                    state.settings.toggle_latex_prefer_project_parser();
                    state.refresh_outline();
                }
                SettingKind::AutoIndent => {
                    state.settings.toggle_auto_indent();
                }
                SettingKind::Tiling => {
                    state.settings.toggle_tiling();
                }
                SettingKind::AutoRerun => {
                    state.settings.toggle_auto_rerun();
                }
                SettingKind::PreviewSyncReverse => {
                    state.settings.toggle_preview_sync_reverse();
                }
                SettingKind::AutocompleteEnabled => {
                    let value = !state.settings.autocomplete_enabled();
                    state.settings.set_autocomplete("enabled", value);
                }
            }
            state.apply_settings();
            state.status = match kind {
                SettingKind::Tiling => on_off(
                    "Divisione col trascinamento",
                    state.settings.tiling_enabled(),
                ),
                SettingKind::AutoRerun => {
                    on_off("Riesecuzione automatica", state.settings.auto_rerun())
                }
                SettingKind::PreviewSyncReverse => on_off(
                    "Clic nel PDF → sorgente",
                    state.settings.preview_sync_reverse(),
                ),
                SettingKind::Theme => format!("Tema: {}", state.settings.theme_name()),
                SettingKind::LineNumbers => {
                    on_off("Numeri di riga", state.settings.show_line_numbers())
                }
                SettingKind::Toolbar => on_off("Barra degli strumenti", state.settings.toolbar()),
                SettingKind::Statusbar => on_off("Barra di stato", state.settings.statusbar()),
                SettingKind::RestoreSession => {
                    on_off("Ripristino sessione", state.settings.restore_session())
                }
                SettingKind::RestoreUnsaved => on_off(
                    "Buffer non salvati in sessione",
                    state.settings.restore_unsaved_buffers(),
                ),
                SettingKind::SaveBeforeBuild => on_off(
                    "Salva prima di compilare",
                    state.settings.save_before_build(),
                ),
                SettingKind::RespectMagicProgram => on_off(
                    "Rispetta % !TEX program",
                    state.settings.respect_magic_program(),
                ),
                SettingKind::LanguageToolEnabled => on_off(
                    "Controllo grammaticale (LanguageTool)",
                    state.settings.languagetool_enabled(),
                ),
                SettingKind::FollowSystemTheme => on_off(
                    "Segui tema di sistema",
                    state.settings.follow_system_theme(),
                ),
                SettingKind::LanguageToolAutoStart => on_off(
                    "Avvio automatico LanguageTool",
                    state.settings.languagetool_auto_start(),
                ),
                SettingKind::WordWrap => on_off("A capo automatico", state.settings.word_wrap()),
                SettingKind::Minimap => on_off("Minimappa", state.settings.show_minimap()),
                SettingKind::UseTabs => on_off("Usa tabulazioni", state.settings.use_tabs()),
                SettingKind::BackupOnSave => {
                    on_off("Backup al salvataggio", state.settings.backup_on_save())
                }
                SettingKind::TrimTrailing => on_off(
                    "Rimuovi spazi in coda al salvataggio",
                    state.settings.trim_trailing_on_save(),
                ),
                SettingKind::AddNewlineEof => {
                    on_off("Nuova riga a fine file", state.settings.add_newline_eof())
                }
                SettingKind::AutosaveOnFocusLoss => on_off(
                    "Autosave alla perdita di focus",
                    state.settings.autosave_on_focus_loss(),
                ),
                SettingKind::AutoreloadOnChange => on_off(
                    "Ricarica file modificati su disco",
                    state.settings.autoreload_on_change(),
                ),
                SettingKind::DeferSessionTabs => on_off(
                    "Carica i tab di sessione all'attivazione",
                    state.settings.defer_session_tabs(),
                ),
                SettingKind::AutobackupEnabled => {
                    on_off("Autobackup periodico", state.settings.autobackup_enabled())
                }
                SettingKind::AutosaveToBackup => on_off(
                    "Autosave nella directory di backup",
                    state.settings.autosave_to_backup(),
                ),
                SettingKind::PanelAlways => on_off(
                    "Pannello build sempre visibile",
                    state.settings.panel_always(),
                ),
                SettingKind::TriggerOnSave => {
                    on_off("Compila al salvataggio", state.settings.trigger_on_save())
                }
                SettingKind::UnifiedErrors => on_off(
                    "Errori unificati LSP + Build",
                    state.settings.unified_errors(),
                ),
                SettingKind::PreviewSyncCursor => on_off(
                    "Sincronizzazione cursore ↔ anteprima",
                    state.settings.preview_sync_cursor(),
                ),
                SettingKind::PreviewMermaid => on_off(
                    "Rendering diagrammi Mermaid",
                    state.settings.preview_mermaid(),
                ),
                SettingKind::VimMode => on_off("Modalità Vim", state.settings.vim_mode_enabled()),
                SettingKind::LatexProjectParser => on_off(
                    "Parser di progetto LaTeX (Function List)",
                    state.settings.latex_prefer_project_parser(),
                ),
                SettingKind::AutoIndent => {
                    on_off("Indentazione automatica", state.settings.auto_indent())
                }
                SettingKind::AutocompleteEnabled => {
                    on_off("Autocompletamento", state.settings.autocomplete_enabled())
                }
            };
        }
        Msg::ToggleLeftPanel => {
            // Chiude tutti i dock; li riapre com'erano (o il file browser).
            if state.panels.docks_open == 0 {
                state.panels.docks_open = state.docks_last.max(1);
                if state.panels.dock_open(1) {
                    state.refresh_outline();
                }
            } else {
                state.docks_last = state.panels.docks_open;
                state.panels.docks_open = 0;
                state.set_editor_keyboard(true);
            }
        }
        Msg::ToggleBottomPanel => {
            state.panels.bottom_open = !state.panels.bottom_open;
        }
        Msg::ToggleRightPanel => {
            state.panels.right_open = !state.panels.right_open;
            if state.panels.right_open {
                state.refresh_markdown();
                return request_pdf_preview(state);
            }
        }
        Msg::CloseDock(index) => {
            state.panels.set_dock(index, false);
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::DockSide(index, right) => {
            state.panels.set_dock_side(index, right);
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::DockMove(index, delta) => {
            if super::layout::move_dock(state, index, delta) {
                state.popup_menu = None;
                state.set_editor_keyboard(true);
            }
        }
        Msg::DockDragStart(index) => {
            state.dock_drag = Some(DockDrag {
                dock: index,
                origin: state.pointer_pos,
            });
            state.popup_menu = None;
        }
        Msg::BottomTab(index) => {
            // Terminale unificato (upstream 2.3.1): la shell prende il
            // posto del log nel pannello Build.
            if index == 1 {
                state.panels.bottom_tab = 0;
                state.panels.bottom_open = true;
                state.build_tab = 0;
                state.build_terminal = true;
                resize_terminal_pty(state);
                return update(state, Msg::TerminalFocus);
            }
            state.panels.bottom_tab = if index == 2 {
                0
            } else {
                index.min(lt_panel::TAB)
            };
            state.panels.bottom_open = true;
            resize_terminal_pty(state);
            state.terminal_focused = false;
            state.set_editor_keyboard(true);
            if state.panels.bottom_tab == 4 {
                state.refresh_spreadsheet();
            }
            if state.panels.bottom_tab == rest_panel::TAB {
                return update(state, Msg::Rest(rest_panel::Edit::Open));
            }
            if state.panels.bottom_tab == pq_panel::TAB {
                return update(state, Msg::Pq(pq_panel::Edit::Open));
            }
        }
        Msg::FileBrowserUp => {
            if let Some(parent) = state.file_browser_root.parent() {
                let parent = parent.to_path_buf();
                file_browser::set_root(state, parent);
            }
        }
        Msg::FileBrowserHome => {
            if let Some(home) = std::env::var_os("HOME") {
                file_browser::set_root(state, PathBuf::from(home));
            }
        }
        Msg::FileBrowserChoose => return file_browser::choose(state),
        Msg::FileBrowserChosen(folder) => {
            if let Some(folder) = folder {
                file_browser::set_root(state, folder);
            }
        }
        Msg::FileBrowserFollow => file_browser::toggle_follow(state),
        Msg::FileBrowserSelect(path) => state.file_browser_selected = Some(path),
        Msg::FileBrowserSort => {
            state.file_browser_descending = !state.file_browser_descending;
            state.refresh_file_browser();
        }
        Msg::FileBrowserOpen(path) => {
            if path.is_dir() {
                state.file_browser_root = path;
                state.expanded_dirs.clear();
                state.refresh_file_browser();
            } else {
                let events = state.model.apply(Command::OpenPaths(vec![path]));
                state.handle_events(events);
            }
        }
        Msg::FileBrowserToggle(path) => {
            if !state.expanded_dirs.remove(&path) {
                state.expanded_dirs.insert(path);
            }
            state.refresh_file_browser();
        }
        Msg::PopupOpen(items) => show_popup(state, items),
        Msg::CopyText(text) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.status = "Copiato negli appunti".to_string();
            return iced::clipboard::write(text);
        }
        Msg::ClipboardRemove(index) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            clip_history::ensure_loaded(state);
            if index < state.clipboard_history.len() {
                let _ = state.clipboard_history.remove(index);
                state.clip.selected = None;
                state.clip.dirty = true;
                state.status = "Voce rimossa dalla cronologia appunti".to_string();
            }
        }
        Msg::ClipboardClearHistory => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            clip_history::ensure_loaded(state);
            state.clipboard_history.clear();
            state.clip.selected = None;
            state.clip.dirty = true;
            state.status = "Cronologia appunti svuotata".to_string();
        }
        Msg::OutlineFilter(filter) => {
            state.outline_filter = filter;
            state.set_editor_keyboard(false);
        }
        Msg::OutlineSort => state.outline_sorted = !state.outline_sorted,
        Msg::OutlineRefresh => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.refresh_outline();
            state.status = "Struttura aggiornata".to_string();
        }
        Msg::OutlineJumpTo(index) => {
            state.popup_menu = None;
            if let Some(item) = state
                .active()
                .and_then(|tab| state.outline_cache.get(&tab))
                .and_then(|cache| cache.items.get(index))
                .cloned()
            {
                let same_file = active_path(state).is_some_and(|path| path == item.file);
                if same_file || item.file.as_os_str().is_empty() {
                    if let Some(editor) = state.active_editor_mut() {
                        let at = editor.offset_for(item.line, 0);
                        editor.set_selection(Selection::caret(at));
                        editor.ensure_cursor_visible();
                    }
                } else {
                    state.open_path_at(item.file.clone(), item.line + 1, 1);
                }
                state.set_editor_keyboard(true);
            }
        }
        Msg::ResetPanelSize(kind) => match kind {
            ResizeKind::Left => state.panels.left_width = 240,
            ResizeKind::Docks => state.panels.docks_right_width = 240,
            ResizeKind::Find => state.panels.find_height = 360,
            ResizeKind::Bottom => state.panels.bottom_height = 180,
            ResizeKind::Right | ResizeKind::PreviewLeft => state.panels.right_width = 480,
            ResizeKind::PreviewBottom => {
                state.settings.set_preview_height_in_memory(280);
            }
            ResizeKind::Split => state.panels.split_ratio = 50,
        },
        Msg::FileBrowserNewFile(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuovo file".to_string(),
                hint: "Nome del file (es. note.txt)".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFile,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserNewFolder(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuova cartella".to_string(),
                hint: "Nome della cartella".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFolder,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserRename(path) => {
            state.popup_menu = None;
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            state.file_op_target = Some(path);
            state.prompt = Some(Prompt {
                title: "Rinomina".to_string(),
                hint: "Nuovo nome".to_string(),
                value: name,
                kind: PromptKind::FileRename,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserDelete(path) => file_browser::ask_delete(state, &path),
        Msg::FileBrowserSetRoot(path) => {
            state.set_editor_keyboard(true);
            file_browser::set_root(state, path);
        }
        Msg::ProjectOpen(path) => {
            state.open_project_file(path);
        }
        Msg::Project(edit) => return project::update(state, edit),
        Msg::Include(edit) => return include_list::update(state, edit),
        Msg::Forwarded(paths) => return single_instance::open(state, paths),
        Msg::JsonXml(edit) => return json_xml::update(state, edit),
        Msg::Hex(edit) => return hex_view::update(state, edit),
        Msg::Clip(edit) => return clip_history::update(state, edit),
        Msg::PluginManager(edit) => return plugin_manager::update(state, edit),
        Msg::WebSearch(edit) => return web_search::update(state, edit),
        Msg::Ai(edit) => return ai_panel::update(state, edit),
        Msg::Ftp(edit) => return ftp_panel::update(state, edit),
        Msg::Db(tab, edit) => return db_tab::update(state, tab, edit),
        Msg::DbConn(edit) => return db_tab::dialog_update(state, edit),
        Msg::Rest(edit) => return rest_panel::update(state, edit),
        Msg::Pq(edit) => return pq_panel::update(state, edit),
        Msg::BibEditor(edit) => return bib_editor::update(state, edit),
        Msg::Lt(edit) => return lt_panel::update(state, edit),
        Msg::Sheet(tab, edit) => return sheet_tab::update(state, tab, edit),
        Msg::CsvOpen(choice) => return sheet_tab::csv_answer(state, choice),
        Msg::CsvRemember(on) => {
            if let Some((_, _, remember)) = &mut state.csv_ask {
                *remember = on;
            }
        }
        Msg::SheetPicked(path) => {
            if let Some(path) = path {
                sheet_tab::open_path(state, path);
            }
        }
        Msg::Compare(edit) => return compare_view::update(state, edit),
        // Ciò che è stato copiato in altre applicazioni mentre si era via.
        Msg::WindowFocused => return iced::clipboard::read().map(Msg::ClipboardSeed),
        Msg::History(edit) => return local_history::update(state, edit),
        Msg::GitRefresh => {
            let dir = git_panel::search_dir(state);
            return Task::perform(
                async move {
                    let root = gitview::repo_root(&dir)?;
                    let entries = gitview::repo_entries(&root)?;
                    let branch = gitview::current_branch(&root);
                    Some((root, entries, branch))
                },
                Msg::GitSnapshotDone,
            );
        }
        Msg::GitSnapshotDone(snapshot) => {
            state.git_tab_snapshot = snapshot;
            return git_panel::refresh_tab(state);
        }
        Msg::BuildTab(index) => {
            state.build_tab = index.min(3);
            if state.build_tab == 3 {
                state.build_tasks = collect_project_tasks(state);
                if state.build_tasks.is_empty() {
                    state.status = "Nessuna attività di progetto".to_string();
                }
            }
        }
        Msg::BuildPanel(edit) => return build_panel::update(state, edit),
        Msg::PdfTab(tab, edit) => return pdf_tab::update(state, tab, edit),
        Msg::InlineMathCheck(generation) => return inline_math::check(state, generation),
        Msg::InlineMathRendered(formula, result) => inline_math::rendered(state, formula, result),
        Msg::InlineMathHide(generation) => inline_math::hide(state, generation),
        Msg::BuildMoreMenu => {
            show_popup(
                state,
                vec![
                    PopupItem::Item("Copia log".to_string(), Msg::CopyBuildLog),
                    PopupItem::Item("Profili…".to_string(), Msg::Activate(Action::BuildProfiles)),
                    PopupItem::Item(
                        "Pulisci ausiliari".to_string(),
                        Msg::Activate(Action::CleanAuxNow),
                    ),
                    PopupItem::Sep,
                    PopupItem::Item("Avvia LSP".to_string(), Msg::LspStart),
                ],
            );
        }
        Msg::GitActionsMenu => {
            if state.git_tab_snapshot.is_none() {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            }
            show_popup(
                state,
                vec![
                    PopupItem::Item("Prepara tutte le modifiche".to_string(), Msg::GitStageAll),
                    PopupItem::Item("Commit…".to_string(), Msg::Git(git_panel::Edit::Commit)),
                    PopupItem::Sep,
                    PopupItem::Item("Push".to_string(), Msg::GitPush),
                    PopupItem::Item("Pull".to_string(), Msg::GitPull),
                    PopupItem::Item("Fetch".to_string(), Msg::GitFetch),
                    PopupItem::Sep,
                    PopupItem::Item("Stash".to_string(), Msg::GitStash),
                    PopupItem::Item("Ripristina stash".to_string(), Msg::GitStashPop),
                ],
            );
        }
        Msg::Git(edit) => return git_panel::update(state, edit),
        Msg::GitStageAll => return run_git_menu_command(state, gitview::stage_all),
        Msg::GitPush => return run_git_menu_command(state, gitview::push),
        Msg::GitPull => return run_git_menu_command(state, gitview::pull),
        Msg::GitFetch => return run_git_menu_command(state, gitview::fetch),
        Msg::GitStash => return run_git_menu_command(state, gitview::stash),
        Msg::GitStashPop => return run_git_menu_command(state, gitview::stash_pop),
        Msg::GitCommandDone(result) => {
            match result {
                Ok(output) => {
                    let last = output.lines().last().unwrap_or("completato").to_string();
                    git_panel::log_line(state, Some(true), last);
                }
                Err(error) => git_panel::log_line(state, Some(false), error),
            }
            return update(state, Msg::GitRefresh);
        }
        Msg::GitCheckout(branch) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                return Task::none();
            };
            return Task::perform(
                async move { gitview::checkout_branch(&root, &branch) },
                Msg::GitOpDone,
            );
        }
        Msg::GitBranchMenu => {
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            };
            return Task::perform(
                async move { gitview::local_branches(&root) },
                Msg::GitBranchesDone,
            );
        }
        Msg::GitBranchesDone(branches) => {
            let current = state
                .git_tab_snapshot
                .as_ref()
                .and_then(|(_, _, branch)| branch.clone())
                .unwrap_or_default();
            let mut items: Vec<PopupItem> = branches
                .iter()
                .map(|name| {
                    let mark = if *name == current { "✓ " } else { "" };
                    PopupItem::Item(format!("{mark}{name}"), Msg::GitCheckout(name.clone()))
                })
                .collect();
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item(
                "Nuova branca…".to_string(),
                Msg::GitNewBranchPrompt,
            ));
            show_popup(state, items);
        }
        Msg::GitNewBranchPrompt => {
            state.popup_menu = None;
            state.prompt = Some(Prompt {
                title: "Nuova branca Git".to_string(),
                hint: "Nome della branca (checkout -b)".to_string(),
                value: String::new(),
                kind: PromptKind::GitNewBranch,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::GitOpDone(result) => match result {
            Ok(()) => {
                git_panel::log_line(state, Some(true), "Operazione completata");
                show_toast(state, "Git: operazione completata".to_string(), None);
                return update(state, Msg::GitRefresh);
            }
            Err(error) => git_panel::log_line(state, Some(false), error),
        },
        Msg::TableDialogClose => {
            state.table_dialog = None;
            state.set_editor_keyboard(true);
        }
        Msg::TableDialogApply => return apply_table_dialog(state),
        Msg::TableCellInput(row, col, value) => {
            if let Some(dlg) = &mut state.table_dialog
                && let Some(latex_tools::TableRow::Data { cells, .. }) = dlg.model.rows.get_mut(row)
            {
                if col >= cells.len() {
                    cells.resize(col + 1, String::new());
                }
                cells[col] = value;
                let data_index = dlg
                    .model
                    .data_row_indices()
                    .iter()
                    .position(|&r| r == row)
                    .unwrap_or(0);
                dlg.selected = (data_index, col);
            }
        }
        Msg::TableSpecInput(value) => {
            if let Some(dlg) = &mut state.table_dialog {
                dlg.model.spec = value;
            }
        }
        Msg::TableAlign(col, align) => {
            if let Some(dlg) = &mut state.table_dialog
                && !dlg.model.set_alignment(col, align)
            {
                state.status =
                    "Allineamento non applicabile: colonna non semplice (p{}, X, modificatori)"
                        .to_string();
            }
        }
        Msg::TableRowInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                dlg.model.insert_row(row);
            }
        }
        Msg::TableRowDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                if dlg.model.delete_row(row) {
                    let count = dlg.model.data_row_indices().len();
                    dlg.selected.0 = dlg.selected.0.min(count.saturating_sub(1));
                }
            }
        }
        Msg::TableColInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.insert_column(col + 1) {
                    dlg.selected.1 = col + 1;
                }
            }
        }
        Msg::TableColDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.delete_column(col) {
                    let cols = dlg.model.col_count();
                    dlg.selected.1 = dlg.selected.1.min(cols.saturating_sub(1));
                }
            }
        }
        Msg::TabHover(over) => {
            // Un clic non è un trascinamento: niente riordino né cambio
            // pannello finché il puntatore non si è mosso davvero.
            if !state.tab_drag.as_ref().is_some_and(|drag| drag.moved) {
                return Task::none();
            }
            let panel = state.panel_of.get(&over).copied().unwrap_or(0);
            if let Some(drag) = &mut state.tab_drag {
                drag.target = Some(TabDragTarget::Panel(panel));
            }
            if let Some(dragged) = state.tab_reorder
                && dragged != over
                && state.panel_of.get(&dragged).copied().unwrap_or(0) == panel
                && let Some(index) = state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .position(|tab| tab.id == over)
            {
                state.model.apply(Command::MoveTab {
                    tab: dragged,
                    index,
                });
            }
        }
        Msg::TabDragStart(tab) => {
            state.tab_reorder = Some(tab);
            if let Some(split) = &mut state.split {
                let panel = state.panel_of.get(&tab).copied().unwrap_or(0);
                split.active_panel = panel;
            }
            let task = update(state, Msg::Tab(tab));
            if state.settings.tiling_enabled() {
                state.tab_drag = Some(TabDrag {
                    tab,
                    target: None,
                    origin: state.pointer_pos,
                    moved: false,
                });
            }
            return task;
        }
        Msg::TabDragEdge(edge) => {
            if let Some(drag) = &mut state.tab_drag
                && drag.moved
            {
                drag.target = Some(edge);
            }
        }
        Msg::OutlineDragStart(index) => {
            if let Some(tab) = state.active()
                && let Some(item) = state
                    .outline_cache
                    .get(&tab)
                    .and_then(|cache| cache.items.get(index))
            {
                state.outline_drag = Some(OutlineDrag {
                    src: index,
                    target: Some(index),
                    file: item.file.clone(),
                    from_line: item.line,
                    name: item.name.clone(),
                });
            }
        }
        Msg::OutlineDragHover(index) => {
            if let Some(drag) = &mut state.outline_drag {
                drag.target = Some(index);
            }
        }
        Msg::OutlineGoto(path, line) => {
            let target = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|tab| tab.path.as_ref() == Some(&path))
                .map(|tab| tab.id);
            let tab = if let Some(tab) = target {
                state.model.apply(Command::ActivateTab(tab));
                Some(tab)
            } else if path.is_file() {
                let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
                state.handle_events(events);
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|tab| tab.path.as_ref() == Some(&path))
                    .map(|tab| tab.id)
            } else {
                None
            };
            if let Some(tab) = tab
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let at = editor.offset_for(line, 0);
                editor.set_selection(Selection::caret(at));
                editor.ensure_cursor_visible();
                // Come upstream: dopo il salto si scrive nell'editor.
                editor.request_focus();
                state.set_editor_keyboard(true);
            }
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
