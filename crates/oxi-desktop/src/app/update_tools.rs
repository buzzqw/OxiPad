//! Gestione dei messaggi: Trova, selettori di file, plugin, campi delle Preferenze, dialoghi degli strumenti, temi.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_tools_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::AiClose
            | Msg::AiInput(..)
            | Msg::AiOpen
            | Msg::AiSave
            | Msg::Bar(..)
            | Msg::ColorClose
            | Msg::ColorCopy(..)
            | Msg::ColorInput(..)
            | Msg::ColorInsert(..)
            | Msg::ColumnStatsClose
            | Msg::ColumnStatsCopy
            | Msg::CompareClipboard(..)
            | Msg::ComparePicked(..)
            | Msg::ExportCancel
            | Msg::ExportDone(..)
            | Msg::ExportFinished(..)
            | Msg::ExportFormatPicked(..)
            | Msg::ExternalTerminalDone(..)
            | Msg::FindClose
            | Msg::FindDock(..)
            | Msg::FindInput(..)
            | Msg::FindStep(..)
            | Msg::FindToggleCase
            | Msg::FindToggleInSelection
            | Msg::FindToggleRegex
            | Msg::FindToggleWhole
            | Msg::FindToggleWrap
            | Msg::FlPresetToggle(..)
            | Msg::FmtClose
            | Msg::FmtInput(..)
            | Msg::FmtOpen
            | Msg::FmtSave
            | Msg::FmtToggleOnSave
            | Msg::FunctionListToggleKind(..)
            | Msg::GeneratePdfPicked(..)
            | Msg::KeybindingAssign
            | Msg::KeybindingCancel
            | Msg::KeybindingCapture
            | Msg::KeybindingDraft(..)
            | Msg::KeybindingFilter(..)
            | Msg::KeybindingOk
            | Msg::KeybindingRemove
            | Msg::KeybindingResetAll
            | Msg::KeybindingResetOne
            | Msg::KeybindingSelect(..)
            | Msg::LanguageChoose
            | Msg::LoremAdjust(..)
            | Msg::LoremClassic(..)
            | Msg::LoremClose
            | Msg::LoremGenerate
            | Msg::LoremInsert
            | Msg::LoremSeparator(..)
            | Msg::LtClose
            | Msg::LtInput(..)
            | Msg::LtOpen
            | Msg::LtSave
            | Msg::MacroPicked(..)
            | Msg::NumberConverterClear
            | Msg::NumberConverterClose
            | Msg::NumberConverterInput(..)
            | Msg::OpenPicked(..)
            | Msg::PluginPanelButton(..)
            | Msg::PluginPanelCheck(..)
            | Msg::PluginPanelFocus
            | Msg::PluginPanelInput(..)
            | Msg::PluginPassword(..)
            | Msg::PluginPasswordCancel
            | Msg::PluginPasswordSubmit
            | Msg::QuickSearchFocus
            | Msg::QuickSearchInput(..)
            | Msg::QuickSearchStep(..)
            | Msg::QuickSearchSubmit
            | Msg::RegexTesterClear
            | Msg::RegexTesterClose
            | Msg::RegexTesterCopy
            | Msg::RegexTesterInput(..)
            | Msg::RegexTesterReplace(..)
            | Msg::RegexTesterText(..)
            | Msg::RegexTesterToggleFlag(..)
            | Msg::RunPlugin(..)
            | Msg::SettingsApply
            | Msg::SettingsAutobackupDirPrompt
            | Msg::SettingsAutobackupInterval(..)
            | Msg::SettingsAutocompleteThreshold(..)
            | Msg::SettingsClose
            | Msg::SettingsCwlPrompt
            | Msg::SettingsDeferThreshold(..)
            | Msg::SettingsEdgeColumn(..)
            | Msg::SettingsEncodingPick(..)
            | Msg::SettingsExternalViewerPrompt
            | Msg::SettingsFont(..)
            | Msg::SettingsFontFamilyPick(..)
            | Msg::SettingsLineEndingPick(..)
            | Msg::SettingsOk
            | Msg::SettingsOutputMax(..)
            | Msg::SettingsPreviewDelay(..)
            | Msg::SettingsRecentMax(..)
            | Msg::SettingsResetDefaults
            | Msg::SettingsTab(..)
            | Msg::SettingsTabWidth(..)
            | Msg::SettingsTerminalPick(..)
            | Msg::SettingsTerminalPrompt
            | Msg::SettingsTilingEdge(..)
            | Msg::SettingsTimeout(..)
            | Msg::SettingsTypewriterDeadzone(..)
            | Msg::TaskDone(..)
            | Msg::TextConverterClose
            | Msg::TextConverterCopy
            | Msg::TextConverterKind(..)
            | Msg::TextConverterRun(..)
            | Msg::TextConverterSwap
            | Msg::TextConverterText(..)
            | Msg::ThemeChoose
            | Msg::ThemeEditorClose
            | Msg::ThemeEditorInput(..)
            | Msg::ThemeEditorOpen
            | Msg::ThemeEditorSave
            | Msg::ThemeExport
            | Msg::ThemeExportPicked(..)
            | Msg::ThemeImport
            | Msg::ThemeImportPicked(..)
            | Msg::ToolbarContextMenu
            | Msg::ToolbarEdit(..)
            | Msg::WikilinkPicked(..)
            | Msg::WindowUnfocused
    )
}

/// Gestisce un messaggio del gruppo (`update_tools_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_tools(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::FindInput(query) => {
            state.find_query = query;
            refresh_find(state);
        }
        Msg::FindStep(next) => find_step(state, next),
        Msg::FindDock(edit) => return find_dock::update(state, edit),
        Msg::FindClose => {
            state.find_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FindToggleRegex => {
            state.find_regex = !state.find_regex;
            refresh_find(state);
        }
        Msg::FindToggleCase => {
            state.find_case_sensitive = !state.find_case_sensitive;
            refresh_find(state);
        }
        Msg::FindToggleWhole => {
            state.find_whole_word = !state.find_whole_word;
            refresh_find(state);
        }
        Msg::FindToggleWrap => {
            state.find_wrap = !state.find_wrap;
        }
        Msg::FindToggleInSelection => {
            state.find_in_selection = !state.find_in_selection;
            refresh_find(state);
        }
        Msg::OpenPicked(paths) => {
            if !paths.is_empty() {
                let events = state.model.apply(Command::OpenPaths(paths));
                state.handle_events(events);
            }
        }
        Msg::ComparePicked(path) => {
            let Some(path) = path else {
                state.status = "Confronto annullato".to_string();
                return Task::none();
            };
            return match compare_view::file_source(&path) {
                Ok(source) => compare_view::open(state, Some(source)),
                Err(error) => {
                    state.status = error;
                    Task::none()
                }
            };
        }
        Msg::MacroPicked(path) => {
            match path {
                Some(path) => load_macro_path(state, &path),
                None => state.status = "Caricamento macro annullato".to_string(),
            }
            return Task::none();
        }
        Msg::WikilinkPicked(path) => {
            let Some(path) = path else {
                state.status = "Wikilink annullato".to_string();
                return Task::none();
            };
            insert_wikilink(state, &path);
        }
        Msg::Bar(message) => return bar_dialogs::update(state, message),
        Msg::ExportFormatPicked(format, path) => {
            let Some(path) = path else {
                state.status = "Esportazione annullata".to_string();
                return Task::none();
            };
            return start_export(state, format, path);
        }
        Msg::ExportDone(path, result) => export_as::done(state, path, result),
        Msg::ExportCancel => export_as::cancel(state),
        Msg::ExportFinished(message) => {
            state.status = message;
        }
        Msg::GeneratePdfPicked(picked) => {
            let Some(mut path) = picked else {
                state.status = "Generazione PDF annullata".to_string();
                return Task::none();
            };
            let is_pdf = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
            if !is_pdf {
                path.set_extension("pdf");
            }
            let Some(editor) = state.active_editor() else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let bytes = page_pdf_for(&state.settings, editor.text());
            match fs::write(&path, bytes) {
                Ok(()) => {
                    open_url(&path.to_string_lossy());
                    state.status = format!("PDF generato in {}", path.display());
                }
                Err(error) => state.status = format!("Generazione PDF non riuscita: {error}"),
            }
        }
        Msg::RunPlugin(plugin, command) => {
            if !plugin_manager::is_enabled(state, &plugin) {
                state.status =
                    format!("Plugin disabilitato: {plugin} (Plugin › Gestione plugin...)");
                return Task::none();
            }
            return run_plugin_message(state, plugin, command, None);
        }
        Msg::ToolbarEdit(edit) => customize_toolbar::update(state, edit),
        Msg::ToolbarContextMenu => {
            let entry = |label: &str, action: Action, check: Option<bool>| menu::Entry::Item {
                label: label.to_string(),
                action: Action::Context(context_menu::Cmd::Run(Box::new(action))),
                shortcut: "".into(),
                check,
                radio: false,
                enabled: true,
            };
            let items = vec![
                entry(
                    "Personalizza barra degli strumenti…",
                    Action::CustomizeToolbar,
                    None,
                ),
                entry(
                    "Barra di ricerca rapida",
                    Action::ToggleQuickSearch,
                    Some(state.settings.quick_search()),
                ),
            ];
            open_context_popup(state, items);
        }
        Msg::PluginPanelFocus => {
            state.set_editor_keyboard(false);
        }
        Msg::PluginPanelInput(plugin, panel, widget, value) => {
            state
                .plugin_panel_inputs
                .insert((plugin, panel, widget), value);
        }
        Msg::PluginPanelCheck(plugin, panel, widget, value) => {
            state
                .plugin_panel_checks
                .insert((plugin, panel, widget), value);
        }
        Msg::PluginPanelButton(plugin, panel, command) => {
            // Il percorso digitato nel pannello Database diventa l'impostazione
            // persistente (la prossima volta parte già compilato).
            if plugin == "oxipad.db"
                && let Some(path) = state.plugin_panel_inputs.get(&(
                    plugin.clone(),
                    panel.clone(),
                    "database".to_string(),
                ))
                && !path.trim().is_empty()
            {
                state.settings.set_database_path(path);
            }
            let params = plugin_panel_params(state, &plugin, &panel);
            let task = run_plugin_message(state, plugin, command, Some(params));
            if state.pending_plugin.is_none() {
                state.set_editor_keyboard(true);
            }
            return task;
        }
        Msg::CompareClipboard(other) => {
            let Some((command, text)) = state.pending_compare.take() else {
                return Task::none();
            };
            let Some(other) = other else {
                state.status = "Appunti vuoti: copia il testo da confrontare".to_string();
                return Task::none();
            };
            let result = state.plugins.run(
                "oxipad.compare",
                &command,
                &serde_json::json!({"text": text, "other": other}),
            );
            match result {
                Ok(value) => {
                    let output = value
                        .get("output")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    state.plugin_output = output.clone();
                    state.info = Some(("Confronto con gli appunti".to_string(), output));
                    state.status = "Diff calcolato".to_string();
                }
                Err(error) => {
                    state.plugin_output = error.to_string();
                    state.status = error.to_string();
                }
            }
        }
        Msg::PluginPassword(value) => state.plugin_password = value,
        Msg::PluginPasswordCancel => {
            state.pending_plugin = None;
            state.plugin_password.clear();
            state.set_editor_keyboard(true);
        }
        Msg::PluginPasswordSubmit => {
            let Some(pending) = state.pending_plugin.take() else {
                return Task::none();
            };
            let password = std::mem::take(&mut state.plugin_password);
            let args_text = pending.text;
            let mut password_args = serde_json::json!({
                "text": args_text,
                "password": password,
            });
            if let Some(params) = pending.params.clone()
                && let Some(object) = password_args.as_object_mut()
            {
                object.insert("params".to_string(), params);
            }
            let result = state
                .plugins
                .run(&pending.plugin, &pending.command, &password_args);
            match result {
                Ok(value) => {
                    let replacement = value
                        .get("replacement")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    match state.replace_active_selection(&replacement) {
                        Ok(()) => {
                            let message =
                                format!("{}: {} applicato", pending.plugin, pending.command);
                            state.plugin_output = message.clone();
                            state.status = message;
                        }
                        Err(error) => {
                            state.plugin_output = error.clone();
                            state.status = error;
                        }
                    }
                }
                Err(error) => {
                    state.plugin_output = error.to_string();
                    state.status = error.to_string();
                }
            }
        }
        Msg::SettingsTab(tab) => state.settings_tab = tab.min(8),
        Msg::SettingsClose => cancel_preferences(state),
        Msg::SettingsOk => {
            state.settings_backup = None;
            state.settings_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::SettingsApply => {
            state.settings_backup =
                Some(Box::new((state.settings.clone(), state.panels.left_width)));
            state.status = "Preferenze applicate".to_string();
        }
        Msg::SettingsTilingEdge(delta) => {
            let value = state.settings.tiling_edge_percent() + delta;
            state.settings.set_tiling_edge_percent(value);
        }
        Msg::SettingsTerminalPick(label) => {
            if let Some((_, command)) = TERMINALS.iter().find(|(name, _)| *name == label) {
                state.settings.set_terminal_cmd(command);
            }
        }
        Msg::SettingsFont(delta) => {
            let size = state.settings.font_size() + delta;
            state.settings.set_font_size(size);
            state.apply_settings();
        }
        Msg::SettingsTabWidth(delta) => {
            let width = state.settings.tab_width() as i64 + delta;
            state.settings.set_tab_width(width);
            state.apply_settings();
        }
        Msg::SettingsPreviewDelay(delta) => {
            let value = state.settings.preview_delay_ms() as i64 + delta;
            state.settings.set_preview_delay_ms(value);
        }
        Msg::SettingsResetDefaults => {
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
        Msg::SettingsRecentMax(delta) => {
            let value = state.settings.recent_max() as i64 + delta;
            state.settings.set_recent_max(value);
            state.status = format!("File recenti max: {}", state.settings.recent_max());
        }
        Msg::SettingsTimeout(delta) => {
            let value = state.settings.build_timeout() as i64 + delta;
            state.settings.set_build_timeout(value);
            state.status = match state.settings.build_timeout() {
                0 => "Timeout compilazione: disattivato".to_string(),
                secs => format!("Timeout compilazione: {secs} s"),
            };
        }
        Msg::SettingsOutputMax(delta) => {
            let value = state.settings.build_output_max_lines() as i64 + delta;
            state.settings.set_build_output_max_lines(value);
            state.status = format!(
                "Max righe output build: {}",
                state.settings.build_output_max_lines()
            );
        }
        Msg::SettingsEdgeColumn(delta) => {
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
        Msg::SettingsTypewriterDeadzone(delta) => {
            let value = state.settings.typewriter_deadzone() as i64 + delta;
            state.settings.set_typewriter_deadzone(value);
            state.apply_settings();
            state.status = format!(
                "Zona morta dattilografo: {} righe",
                state.settings.typewriter_deadzone()
            );
        }
        Msg::SettingsDeferThreshold(delta) => {
            let value = state.settings.defer_tabs_threshold_mb() + delta;
            state.settings.set_defer_tabs_threshold_mb(value);
            state.status = format!(
                "Differisci tab sotto: {} MB",
                state.settings.defer_tabs_threshold_mb()
            );
        }
        Msg::SettingsAutobackupInterval(delta) => {
            let value = state.settings.autobackup_interval_min() + delta;
            state.settings.set_autobackup_interval_min(value);
            state.last_autobackup = Some(Instant::now());
            state.status = format!(
                "Intervallo autobackup: {} min",
                state.settings.autobackup_interval_min()
            );
        }
        Msg::SettingsAutocompleteThreshold(delta) => {
            let value = state.settings.autocomplete_threshold() + delta;
            state.settings.set_autocomplete_threshold(value);
            state.status = format!(
                "Autocompletamento dopo: {} caratteri",
                state.settings.autocomplete_threshold()
            );
        }
        Msg::SettingsEncodingPick(name) => {
            state.settings.set_default_encoding(&name);
            state.status = format!("Encoding predefinito: {name}");
        }
        Msg::SettingsLineEndingPick(name) => {
            state.settings.set_default_line_ending_pref(&name);
            state.apply_settings();
            state.status = format!("Line ending predefinito: {name}");
        }
        Msg::SettingsTerminalPrompt => {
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
        Msg::SettingsExternalViewerPrompt => {
            state.prompt = Some(Prompt {
                title: "Visualizzatore PDF esterno".to_string(),
                hint: "Es. zathura {PDF} (vuoto = predefinito)".to_string(),
                value: state.settings.preview_external_viewer().unwrap_or_default(),
                kind: PromptKind::ExternalViewer,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::SettingsAutobackupDirPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory autobackup".to_string(),
                hint: "Cartella dei backup periodici (vuoto = accanto al file)".to_string(),
                value: state.settings.autobackup_dir().clone(),
                kind: PromptKind::AutobackupDir,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::SettingsCwlPrompt => {
            state.prompt = Some(Prompt {
                title: "Directory CWL".to_string(),
                hint: "Directory separate da ; o :".to_string(),
                value: state.settings.cwl_directories().join(";"),
                kind: PromptKind::CwlDirs,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::ExternalTerminalDone(result) => {
            if let Err(error) = result {
                state.status = format!("Terminale esterno: {error}");
            }
        }
        Msg::WindowUnfocused => {
            if state.settings.autosave_on_focus_loss() {
                save_all_documents(state);
                state.status = "Autosave alla perdita di focus".to_string();
            }
        }
        Msg::SettingsFontFamilyPick(name) => {
            let family = if name == AUTO_FONT { "" } else { name.as_str() };
            state.settings.set_font_family(Some(family));
            state.apply_settings();
        }
        Msg::ColorInput(value) => {
            if let Some(picker) = state.color_picker.as_mut() {
                picker.input = value;
            }
        }
        Msg::ColorInsert(text) => {
            state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
            state.status = format!("Inserito: {text}");
        }
        Msg::ColorCopy(text) => {
            return iced::clipboard::write(text);
        }
        Msg::ColorClose => {
            state.color_picker = None;
            state.set_editor_keyboard(true);
        }
        Msg::RegexTesterInput(pattern) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.pattern = pattern;
                tester.refresh();
            }
        }
        Msg::RegexTesterReplace(replacement) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.replacement = replacement;
                tester.refresh();
            }
        }
        Msg::RegexTesterToggleFlag(index, value) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                match index {
                    0 => tester.flags.ignore_case = value,
                    1 => tester.flags.multiline = value,
                    2 => tester.flags.dot_all = value,
                    3 => tester.flags.verbose = value,
                    _ => {}
                }
                tester.refresh();
            }
        }
        Msg::RegexTesterText(action) => {
            if let Some(tester) = state.regex_tester.as_mut() {
                let edited = action.is_edit();
                tester.text.perform(action);
                if edited {
                    tester.refresh();
                }
            }
        }
        Msg::RegexTesterCopy => {
            if let Some(tester) = &state.regex_tester {
                return iced::clipboard::write(tester.pattern.clone());
            }
        }
        Msg::RegexTesterClear => {
            if let Some(tester) = state.regex_tester.as_mut() {
                tester.pattern.clear();
                tester.replacement.clear();
                tester.flags = tools::RegexTestFlags::default();
                tester.text = iced::widget::text_editor::Content::with_text("");
                tester.refresh();
            }
        }
        Msg::RegexTesterClose => {
            state.regex_tester = None;
            state.set_editor_keyboard(true);
        }
        Msg::NumberConverterInput(index, text) => {
            if let Some(converter) = state.number_converter.as_mut() {
                converter.set_field(index as usize, text);
            }
        }
        Msg::NumberConverterClear => {
            if let Some(converter) = state.number_converter.as_mut() {
                converter.clear();
            }
        }
        Msg::NumberConverterClose => {
            state.number_converter = None;
            state.set_editor_keyboard(true);
        }
        Msg::LoremAdjust(which, delta) => {
            if let Some(lorem) = state.lorem.as_mut() {
                if which == 0 {
                    lorem.paragraphs =
                        (lorem.paragraphs as i64 + i64::from(delta)).clamp(1, 20) as usize;
                } else {
                    lorem.sentences =
                        (lorem.sentences as i64 + i64::from(delta)).clamp(1, 12) as usize;
                }
                lorem.generate();
            }
        }
        Msg::LoremSeparator(separator) => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.separator = separator as usize;
                lorem.generate();
            }
        }
        Msg::LoremClassic(value) => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.classic_first = value;
                lorem.generate();
            }
        }
        Msg::LoremGenerate => {
            if let Some(lorem) = state.lorem.as_mut() {
                lorem.seed = lorem.seed.wrapping_add(1);
                lorem.generate();
            }
        }
        Msg::LoremInsert => {
            if let Some(lorem) = state.lorem.as_mut() {
                let text = lorem.preview.clone();
                state.edit_with(|source, sel| Some(textops::insert(source, sel, &text, None)));
                state.lorem = None;
                state.set_editor_keyboard(true);
                state.status = "Inserito testo segnaposto".to_string();
            }
        }
        Msg::LoremClose => {
            state.lorem = None;
            state.set_editor_keyboard(true);
        }
        Msg::TextConverterKind(kind) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.kind = (kind as usize).min(4);
                converter.status.clear();
            }
        }
        Msg::TextConverterText(action) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.input.perform(action);
            }
        }
        Msg::TextConverterRun(encode) => {
            if let Some(converter) = state.text_converter.as_mut() {
                converter.apply(encode);
            }
        }
        Msg::TextConverterSwap => {
            if let Some(converter) = state.text_converter.as_mut() {
                let input = converter.input.text();
                let output = converter.output.clone();
                converter.input = iced::widget::text_editor::Content::with_text(&output);
                converter.output = input;
                converter.status.clear();
            }
        }
        Msg::TextConverterCopy => {
            if let Some(converter) = &state.text_converter {
                return iced::clipboard::write(converter.output.clone());
            }
        }
        Msg::TextConverterClose => {
            state.text_converter = None;
            state.set_editor_keyboard(true);
        }
        Msg::ColumnStatsCopy => {
            if let Some(column_stats) = &state.column_stats {
                let text = column_stats.stats.to_clipboard_text();
                state.status = "Statistiche copiate negli appunti".to_string();
                return iced::clipboard::write(text);
            }
        }
        Msg::ColumnStatsClose => {
            state.column_stats = None;
            state.set_editor_keyboard(true);
        }
        Msg::KeybindingFilter(filter) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.filter = filter;
                keybinding.refilter();
            }
        }
        Msg::KeybindingSelect(index) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.select(index);
            }
        }
        Msg::KeybindingDraft(draft) => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.draft = draft;
                keybinding.conflict.clear();
            }
        }
        Msg::KeybindingCapture => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.capturing = true;
                keybinding.conflict = "Premi la combinazione (Esc annulla la cattura)".to_string();
            }
        }
        Msg::KeybindingAssign => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.assign(&mut state.settings);
            }
        }
        Msg::KeybindingRemove => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.remove(&mut state.settings);
            }
        }
        Msg::KeybindingResetOne => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.reset_one(&mut state.settings);
            }
        }
        Msg::KeybindingResetAll => {
            if let Some(keybinding) = state.keybinding.as_mut() {
                keybinding.reset_all(&mut state.settings);
            }
        }
        Msg::KeybindingOk => {
            state.keybinding = None;
            state.set_editor_keyboard(true);
        }
        Msg::KeybindingCancel => {
            if let Some(keybinding) = state.keybinding.take() {
                keybinding.restore(&mut state.settings);
            }
            state.set_editor_keyboard(true);
        }
        Msg::LtOpen => {
            state.lt_endpoint = state.settings.languagetool_endpoint();
            state.lt_command = state.settings.languagetool_command();
            state.lt_language = state.settings.languagetool_language();
            state.lt_max_chars = state.settings.languagetool_max_chars().to_string();
            state.lt_open = true;
            state.set_editor_keyboard(false);
            return operation::focus(LT_ENDPOINT_INPUT);
        }
        Msg::LtClose => {
            state.lt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::LtInput(field, value) => match field {
            0 => state.lt_endpoint = value,
            1 => state.lt_command = value,
            2 => state.lt_language = value,
            _ => state.lt_max_chars = value,
        },
        Msg::LtSave => {
            let max_chars: i64 = state
                .lt_max_chars
                .trim()
                .parse()
                .unwrap_or_else(|_| state.settings.languagetool_max_chars());
            state.settings.set_languagetool(
                state.lt_endpoint.trim(),
                state.lt_command.trim(),
                state.lt_language.trim(),
                max_chars,
            );
            state.lt_open = false;
            state.set_editor_keyboard(true);
            state.status = "Impostazioni LanguageTool salvate".to_string();
            lt_panel::settings_changed(state);
        }
        Msg::AiOpen => {
            state.ai_endpoint = state.settings.ai_endpoint();
            state.ai_model = state.settings.ai_model();
            state.ai_key_draft.clear();
            state.ai_open = true;
            state.set_editor_keyboard(false);
            return operation::focus(AI_ENDPOINT_INPUT);
        }
        Msg::AiClose => {
            state.ai_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::AiInput(field, value) => match field {
            0 => state.ai_endpoint = value,
            1 => state.ai_model = value,
            _ => state.ai_key_draft = value,
        },
        Msg::AiSave => {
            state.settings.set_ai(&state.ai_endpoint, &state.ai_model);
            if !state.ai_key_draft.trim().is_empty() {
                state.settings.set_ai_api_key(&state.ai_key_draft);
            }
            state.ai_key_draft.clear();
            state.ai_open = false;
            state.set_editor_keyboard(true);
            state.status = "Impostazioni AI salvate".to_string();
        }
        Msg::ThemeEditorOpen => {
            let def = themes::theme_named(&state.settings.theme_name())
                .unwrap_or_else(|| themes::theme_named("Dark").expect("tema Dark built-in"));
            state.th_name = format!("{} (copia)", def.name);
            state.th_fields = themes::THEME_UI_KEYS
                .iter()
                .map(|key| def.ui.get(*key).cloned().unwrap_or_default())
                .collect();
            state.th_editor_open = true;
            state.set_editor_keyboard(false);
        }
        Msg::ThemeEditorClose => {
            state.th_editor_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::ThemeEditorInput(field, value) => {
            if field as usize == themes::THEME_UI_KEYS.len() {
                state.th_name = value;
            } else if let Some(slot) = state.th_fields.get_mut(field as usize) {
                *slot = value;
            }
        }
        Msg::ThemeEditorSave => {
            let name = state.th_name.trim().to_string();
            let base = themes::theme_named(&state.settings.theme_name())
                .unwrap_or_else(|| themes::theme_named("Dark").expect("tema Dark built-in"));
            let mut raw = base.raw.clone();
            let mut valid = !name.is_empty();
            if valid && let Some(object) = raw.as_object_mut() {
                object
                    .entry("meta")
                    .or_insert_with(|| serde_json::json!({}))
                    .as_object_mut()
                    .map(|meta| meta.insert("name".to_string(), serde_json::json!(name)));
                let ui = object.entry("ui").or_insert_with(|| serde_json::json!({}));
                valid = false;
                if let Some(ui_object) = ui.as_object_mut() {
                    valid = true;
                    for (index, key) in themes::THEME_UI_KEYS.iter().enumerate() {
                        let value = state
                            .th_fields
                            .get(index)
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default();
                        if value.is_empty() {
                            continue;
                        }
                        if themes::parse_hex_color(&value).is_none() {
                            valid = false;
                            break;
                        }
                        ui_object.insert((*key).to_string(), serde_json::json!(value));
                    }
                }
            }
            if !valid {
                state.status =
                    "Tema non salvato: nome vuoto o colore non valido (#rrggbb)".to_string();
                return Task::none();
            }
            match themes::import_theme_json(&raw.to_string()) {
                Ok(saved) => {
                    state.settings.set_theme(&saved);
                    state.apply_settings();
                    state.th_editor_open = false;
                    state.set_editor_keyboard(true);
                    state.status = format!("Tema salvato e attivo: {saved}");
                }
                Err(error) => state.status = format!("Salvataggio tema non riuscito: {error}"),
            }
        }
        Msg::FmtOpen => {
            let loaded = load_formatter_settings();
            state.fmt_commands = formatter_commands_aligned(&loaded);
            state.fmt_draft_on_save = loaded.format_on_save;
            state.fmt_open = true;
            state.set_editor_keyboard(false);
        }
        Msg::FmtClose => {
            state.fmt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FmtInput(index, value) => {
            if let Some(slot) = state.fmt_commands.get_mut(index as usize) {
                *slot = value;
            }
        }
        Msg::FmtToggleOnSave => {
            state.fmt_draft_on_save = !state.fmt_draft_on_save;
        }
        Msg::FmtSave => {
            let mut commands = std::collections::HashMap::new();
            for ((lang, _), value) in FORMATTER_LANGS.iter().zip(state.fmt_commands.iter()) {
                if !value.trim().is_empty() {
                    commands.insert((*lang).to_string(), value.trim().to_string());
                }
            }
            let settings = FormatterSettings {
                commands: commands.clone(),
                format_on_save: state.fmt_draft_on_save,
            };
            match save_formatter_settings(&settings) {
                Ok(()) => {
                    state.fmt_saved_commands = commands;
                    state.fmt_saved_on_save = state.fmt_draft_on_save;
                    state.status = "Impostazioni formatter salvate".to_string();
                }
                Err(error) => state.status = format!("Formatter non salvato: {error}"),
            }
            state.fmt_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::FlPresetToggle(language) => {
            let disabled = state.settings.toggle_disabled_preset(&language);
            state.outline_cache.clear();
            state.status = if disabled {
                format!("Function List: preset {language} disabilitato")
            } else {
                format!("Function List: preset {language} abilitato")
            };
        }
        Msg::FunctionListToggleKind(kind) => {
            let hidden = state.settings.toggle_hidden_kind(&kind);
            state.outline_cache.clear();
            state.status = if hidden {
                format!("Function List: {kind} nascosto")
            } else {
                format!("Function List: {kind} mostrato")
            };
        }
        Msg::TaskDone(message) => {
            state.build_output.push_str(&message);
            if !message.ends_with('\n') {
                state.build_output.push('\n');
            }
            state.status = "Attività di progetto completata".to_string();
        }
        Msg::ThemeChoose => {
            state.chooser = Some(Chooser {
                title: "Tema attivo".to_string(),
                items: themes::theme_names(),
                kind: ChooserKind::Theme,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Msg::LanguageChoose => {
            state.chooser = Some(Chooser {
                title: "Lingua interfaccia".to_string(),
                items: vec![
                    "Automatico".to_string(),
                    "Italiano".to_string(),
                    "English".to_string(),
                    "Deutsch".to_string(),
                    "Español".to_string(),
                    "Français".to_string(),
                    "Polski".to_string(),
                    "Русский".to_string(),
                    "中文".to_string(),
                    "हिन्दी".to_string(),
                ],
                kind: ChooserKind::Language,
                data: Vec::new(),
            });
            state.set_editor_keyboard(false);
        }
        Msg::ThemeImport => {
            return Task::perform(open_dialog(), |paths| {
                Msg::ThemeImportPicked(paths.into_iter().next())
            });
        }
        Msg::ThemeExport => {
            let name = format!("{}.json", state.settings.theme_name());
            return Task::perform(save_as_dialog(name), Msg::ThemeExportPicked);
        }
        Msg::ThemeImportPicked(picked) => {
            let Some(path) = picked else {
                state.status = "Importazione tema annullata".to_string();
                return Task::none();
            };
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| themes::import_theme_json(&text))
            {
                Ok(name) => state.status = format!("Tema importato: {name}"),
                Err(error) => state.status = format!("Importazione tema non riuscita: {error}"),
            }
        }
        Msg::ThemeExportPicked(picked) => {
            let Some(mut path) = picked else {
                state.status = "Esportazione tema annullata".to_string();
                return Task::none();
            };
            let is_json = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            if !is_json {
                path.set_extension("json");
            }
            match themes::export_theme_json(&state.settings.theme_name()) {
                Some(text) => match fs::write(&path, text) {
                    Ok(()) => state.status = format!("Tema esportato in {}", path.display()),
                    Err(error) => state.status = format!("Esportazione tema non riuscita: {error}"),
                },
                None => state.status = "Tema attivo sconosciuto".to_string(),
            }
        }
        Msg::QuickSearchInput(value) => {
            // Il campo ha il fuoco: evita che gli stessi tasti arrivino
            // anche all'editor (venivano inseriti nel documento).
            state.set_editor_keyboard(false);
            state.quick_search_query = value;
        }
        Msg::QuickSearchSubmit => quick_search_run(state, true),
        Msg::QuickSearchStep(forward) => quick_search_run(state, forward),
        Msg::QuickSearchFocus => {
            state.set_editor_keyboard(false);
            return operation::focus(QUICK_SEARCH_INPUT);
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
