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
        Msg::Keybinding(..)
            | Msg::PositionClicked
            | Msg::ArcadeClose
            | Msg::AiClose
            | Msg::ColorPicker(..)
            | Msg::RegexTester(..)
            | Msg::NumberConverter(..)
            | Msg::Lorem(..)
            | Msg::TextConverter(..)
            | Msg::ColumnStats(..)
            | Msg::AiInput(..)
            | Msg::AiPreset(..)
            | Msg::AiFetchModels
            | Msg::AiModelsDone(..)
            | Msg::AiOpen
            | Msg::AiSave
            | Msg::Bar(..)
            | Msg::CompareClipboard(..)
            | Msg::ComparePicked(..)
            | Msg::ExportCancel
            | Msg::ExportDone(..)
            | Msg::ExportFinished(..)
            | Msg::ExportFormatPicked(..)
            | Msg::MarkdownExportPicked(..)
            | Msg::ExternalTerminalDone(..)
            | Msg::FindClose
            | Msg::FindDock(..)
            | Msg::FindInput(..)
            | Msg::FindStep(..)
            | Msg::FindToggleCase
            | Msg::FindToggleSmartCase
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
            | Msg::MarkdownPdfPicked(..)
            | Msg::LanguageChoose
            | Msg::LtClose
            | Msg::LtInput(..)
            | Msg::LtOpen
            | Msg::LtSave
            | Msg::MacroPicked(..)
            | Msg::MacroScriptPicked(..)
            | Msg::OpenPicked(..)
            | Msg::PluginPanelButton(..)
            | Msg::PluginPanelCheck(..)
            | Msg::PluginPanelFocus
            | Msg::PluginPanelInput(..)
            | Msg::QuickSearchFocus
            | Msg::QuickSearchInput(..)
            | Msg::QuickSearchStep(..)
            | Msg::QuickSearchSubmit
            | Msg::RunPlugin(..)
            | Msg::ExternalPluginDone { .. }
            | Msg::FormatterDone { .. }
            | Msg::RunAuxDone { .. }
            | Msg::ChktexSaved(..)
            | Msg::ExternalToolDone(..)
            | Msg::TaskDone(..)
            | Msg::ThemeChoose
            | Msg::ThemeEditorClose
            | Msg::ThemeEditorInput(..)
            | Msg::ThemeEditorOpen
            | Msg::ThemeEditorSave
            | Msg::ThemeSeedFg(..)
            | Msg::ThemeSeedBg(..)
            | Msg::ThemeGenerate
            | Msg::ThemeExport
            | Msg::ThemeExportPicked(..)
            | Msg::ThemeImport
            | Msg::ThemeImportPicked(..)
            | Msg::ToolbarContextMenu
            | Msg::ToolbarEdit(..)
            | Msg::WikilinkPicked(..)
            | Msg::WindowUnfocused(..)
    )
}

/// Gestisce un messaggio del gruppo (`update_tools_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_tools(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Keybinding(edit) => return keybinding_editor::update(state, edit),
        Msg::PositionClicked => arcade::position_clicked(state),
        Msg::ArcadeClose => arcade::close(state),
        Msg::FindInput(query) => {
            state.find_query = query;
            refresh_find(state);
        }
        Msg::FindStep(next) => find_step(state, next),
        Msg::FindDock(edit) => return find_dock::update(state, edit),
        Msg::FindClose => {
            find_dock::close(state);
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
        Msg::FindToggleSmartCase => {
            state.find_smart_case = !state.find_smart_case;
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
                let events = state.open_paths(paths);
                state.handle_events(events);
            }
        }
        Msg::ComparePicked(paths) => {
            if paths.is_empty() {
                state.status = "Confronto annullato".to_string();
                return Task::none();
            }
            if paths.len() >= 2 {
                let left = match compare_view::file_source(&paths[0]) {
                    Ok(source) => source,
                    Err(error) => {
                        state.status = error;
                        return Task::none();
                    }
                };
                let right = match compare_view::file_source(&paths[1]) {
                    Ok(source) => source,
                    Err(error) => {
                        state.status = error;
                        return Task::none();
                    }
                };
                state.compare = Some(compare_view::CompareUi::new(vec![left, right], 0, 1));
                state.set_editor_keyboard(false);
                state.status = "Confronto aperto".to_string();
                return Task::none();
            }
            match compare_view::file_source(&paths[0]) {
                Ok(source) => return compare_view::open(state, Some(source)),
                Err(error) => {
                    state.status = error;
                }
            }
            return Task::none();
        }
        Msg::MacroScriptPicked(path) => {
            return match path {
                Some(path) => crate::macro_script::run_file(state, &path),
                None => {
                    state.status = "Script annullato".to_string();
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
        Msg::MarkdownExportPicked(format, path) => {
            let Some(path) = path else {
                state.status = "Esportazione annullata".to_string();
                return Task::none();
            };
            return export_as::convert_native(state, format, path);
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
            finish_generated_pdf(state, &path, &bytes);
        }
        Msg::MarkdownPdfPicked(picked, source) => {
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
            let Some(text) = state
                .active_editor()
                .map(|editor| editor.text().to_string())
            else {
                state.status = "Nessun documento attivo".to_string();
                return Task::none();
            };
            let base = active_path(state).and_then(|path| path.parent().map(Path::to_path_buf));
            let bytes = match source {
                MarkdownPdfSource::Preview => {
                    markdown_pdf_for(&state.settings, &text, base.as_deref())
                }
                MarkdownPdfSource::Text => page_pdf_for(&state.settings, &text),
            };
            finish_generated_pdf(state, &path, &bytes);
        }
        Msg::RunPlugin(plugin, command) => {
            if !plugin_manager::is_enabled(state, &plugin) {
                state.status =
                    format!("Plugin disabilitato: {plugin} (Plugin › Gestione plugin...)");
                return Task::none();
            }
            return run_plugin_message(state, plugin, command, None);
        }
        Msg::ExternalPluginDone {
            plugin,
            command,
            result,
        } => {
            state.deliver_plugin_result(&plugin, &command, result);
            return Task::none();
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
            state.set_editor_keyboard(true);
            return task;
        }
        Msg::CompareClipboard(other) => {
            let Some((_command, text)) = state.pending_compare.take() else {
                return Task::none();
            };
            let Some(other) = other.filter(|text| !text.is_empty()) else {
                state.status = "Appunti vuoti: copia il testo da confrontare".to_string();
                return Task::none();
            };
            // Come gli altri rami compare in run_plugin_message: il diff
            // testuale del builtin resta per le chiamate dirette via API;
            // dal desktop i due testi aprono «Confronta e unisci» invece
            // di finire in plugin_output/info.
            state.compare = Some(compare_view::CompareUi::new(
                vec![
                    compare_view::Source {
                        name: "selezione".to_string(),
                        text,
                        origin: compare_view::Origin::Text,
                    },
                    compare_view::Source {
                        name: "[Appunti]".to_string(),
                        text: other,
                        origin: compare_view::Origin::Clipboard,
                    },
                ],
                0,
                1,
            ));
            state.set_editor_keyboard(false);
            state.plugin_output = "Confronto aperto: confronta e unisci".to_string();
            state.status = "Confronto aperto".to_string();
        }
        Msg::ExternalTerminalDone(result) => {
            if let Err(error) = result {
                state.status = format!("Terminale esterno: {error}");
            }
        }
        Msg::WindowUnfocused(_) => {
            if state.settings.autosave_on_focus_loss() {
                let skipped = save_all_documents(state);
                if skipped > 0 {
                    state.status =
                        format!("Autosave: {skipped} file cambiati anche su disco non salvati");
                } else if !toast_is_sticky(state) {
                    state.status = "Autosave alla perdita di focus".to_string();
                }
            }
        }
        Msg::ColorPicker(edit) => return color_picker::update(state, edit),
        Msg::RegexTester(edit) => return regex_tester::update(state, edit),
        Msg::NumberConverter(edit) => return number_converter::update(state, edit),
        Msg::Lorem(edit) => return lorem::update(state, edit),
        Msg::TextConverter(edit) => return text_converter::update(state, edit),
        Msg::ColumnStats(edit) => return column_stats::update(state, edit),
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
            state.ai_models.clear();
            state.ai_models_status.clear();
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
        Msg::AiPreset(name) => {
            if let Some(preset) = ai_form::preset_named(&name) {
                state.ai_endpoint = preset.endpoint.to_string();
                state.ai_model = preset.model.to_string();
                state.ai_models.clear();
                state.ai_models_status.clear();
            }
        }
        Msg::AiFetchModels => {
            let endpoint = state.ai_endpoint.clone();
            let key = if state.ai_key_draft.trim().is_empty() {
                state.settings.ai_api_key()
            } else {
                state.ai_key_draft.clone()
            };
            state.ai_models_status = "Richiesta modelli in corso…".to_string();
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || ai_form::fetch_models(&endpoint, &key))
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                },
                Msg::AiModelsDone,
            );
        }
        Msg::AiModelsDone(result) => match result {
            Ok(models) => {
                let count = models.len();
                state.ai_models_status = if count == 0 {
                    "Il server non ha restituito modelli".to_string()
                } else {
                    format!("{count} modelli disponibili: clicca per sceglierne uno")
                };
                state.ai_models = models;
            }
            Err(error) => {
                state.ai_models.clear();
                state.ai_models_status = format!("Elenco modelli non disponibile: {error}");
            }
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
            state.th_fg = def
                .ui
                .get("editor_fg")
                .cloned()
                .unwrap_or_else(|| "#e8e8e8".into());
            state.th_bg = def
                .ui
                .get("editor_bg")
                .cloned()
                .unwrap_or_else(|| "#141414".into());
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
        Msg::ThemeSeedFg(value) => state.th_fg = value,
        Msg::ThemeSeedBg(value) => state.th_bg = value,
        Msg::ThemeGenerate => {
            let name = if state.th_name.trim().is_empty() {
                "Personalizzato".to_string()
            } else {
                state.th_name.trim().to_string()
            };
            match themes::create_theme_from_colors(&name, &state.th_fg, &state.th_bg) {
                Ok(saved) => {
                    state.settings.set_theme(&saved);
                    state.apply_settings();
                    if let Some(def) = themes::theme_named(&saved) {
                        state.th_fields = themes::THEME_UI_KEYS
                            .iter()
                            .map(|key| def.ui.get(*key).cloned().unwrap_or_default())
                            .collect();
                    }
                    state.status = format!("Tema generato da due colori e attivo: {saved}");
                }
                Err(error) => state.status = format!("Generazione tema: {error}"),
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
        Msg::FunctionListToggleKind(lang, kind) => {
            let hidden = state.settings.toggle_hidden_kind_for(&lang, &kind);
            state.outline_cache.clear();
            state.status = if hidden {
                format!("Function List: {kind} nascosto")
            } else {
                format!("Function List: {kind} mostrato")
            };
        }
        Msg::FormatterDone {
            tab,
            start,
            end,
            revision,
            result,
        } => match result {
            Ok(replacement) => {
                let current = state.documents.get(&tab).map(Editor::revision);
                if current != Some(revision) {
                    state.status = "Formatter: documento cambiato, risultato scartato".to_string();
                    return Task::none();
                }
                let len = replacement.len();
                let applied = state.edit_tab(tab, |_, _| {
                    Some(textops::Edit {
                        start,
                        end,
                        text: replacement,
                        selection: (start + len, start + len),
                    })
                });
                if applied && state.status == "Nessuna modifica" {
                    state.status = "Formatter: invariato".to_string();
                } else if applied {
                    state.status = "Formatter: applicato".to_string();
                }
            }
            Err(error) => {
                state.status = format!("Formatter: {error}");
                state.plugin_output = error.clone();
                state.info = Some(("oxipad.formatter: format".to_string(), error));
                state.set_editor_keyboard(false);
            }
        },
        Msg::RunAuxDone {
            title,
            body,
            status,
        } => {
            state.info = Some((title, body));
            state.status = status;
            if !state.editor_keyboard {
                state.set_editor_keyboard(true);
            }
        }
        Msg::ChktexSaved(path, summary) => {
            state.status = format!("Salvato {} — {summary}", path.display());
        }
        Msg::ExternalToolDone(done) => external_tool_done(state, *done),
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
                filter: String::new(),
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
                filter: String::new(),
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
        // Ricerca rapida = barra incrementale: stesso stato e motore.
        // Digitando si cerca subito; Invio/pulsanti scorrono le occorrenze.
        Msg::QuickSearchInput(value) => incremental::set_query(state, value),
        Msg::QuickSearchSubmit => incremental::update(state, incremental::Edit::Next),
        Msg::QuickSearchStep(forward) => return incremental::step(state, forward),
        Msg::QuickSearchFocus => return incremental::open_for_quick_search(state),
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
