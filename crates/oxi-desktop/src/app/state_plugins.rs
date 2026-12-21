//! Comandi dei plugin e appunti.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    /// Titolo e `takes_selection` del comando di un plugin.
    pub(crate) fn plugin_command_info(
        &self,
        plugin: &str,
        command: &str,
    ) -> Option<(String, bool)> {
        let manifest = self
            .plugins
            .find(plugin)
            .map(|builtin| builtin.manifest())
            .or_else(|| {
                self.external_plugins
                    .iter()
                    .find(|entry| entry.manifest.id == plugin)
                    .map(|entry| &entry.manifest)
            })?;
        manifest
            .commands
            .iter()
            .find(|entry| entry.id == command)
            .map(|entry| (entry.title.clone(), entry.takes_selection))
    }

    /// Argomenti comuni ai plugin: testo selezionato, cartella di lavoro e
    /// percorso del documento (serve ai formattatori per scegliere il parser).
    pub(crate) fn plugin_args(&self, text: &str) -> serde_json::Value {
        let document = active_path(self);
        let directory = document
            .as_ref()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.file_browser_root.clone());
        serde_json::json!({
            "text": text,
            "directory": directory.to_string_lossy(),
            "path": document.map(|path| path.to_string_lossy().into_owned()),
        })
    }

    pub(crate) fn run_plugin(
        &mut self,
        plugin: &str,
        command: &str,
        text: &str,
        params: Option<serde_json::Value>,
    ) -> Result<PluginResult, String> {
        let mut args = self.plugin_args(text);
        if let Some(params) = params
            && let Some(object) = args.as_object_mut()
        {
            object.insert("params".to_string(), params);
        }
        if plugin == "oxipad.ai" {
            // Configurazione del pannello AI (provider/modello/system/
            // segreti per-provider) sopra il fallback legacy
            // endpoint/modello/chiave singola: un solo store effettivo.
            let panel_args = ai_panel::plugin_ai_args(&self.settings);
            if let Some(object) = args.as_object_mut() {
                object.insert(
                    "ai_endpoint".to_string(),
                    serde_json::Value::String(self.settings.ai_endpoint()),
                );
                object.insert(
                    "ai_model".to_string(),
                    serde_json::Value::String(self.settings.ai_model()),
                );
                object.insert(
                    "ai_api_key".to_string(),
                    serde_json::Value::String(self.settings.ai_api_key()),
                );
                if let Some(extra) = panel_args.as_object() {
                    for (key, value) in extra {
                        object.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        // Connessione salvata nominata nel pannello del builtin:
        // campi iniettati qui, password solo dal magazzino segreti
        // (`db/passwords`), mai dai campi del pannello.
        let db_connection = args
            .get("params")
            .and_then(|params| params.get("inputs"))
            .and_then(|inputs| inputs.get("connection"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if plugin == "oxipad.encrypt"
            && let Some(object) = args.as_object_mut()
        {
            // Il menu Plugin e il dialogo password non passano dal pannello
            // dichiarativo: l'algoritmo predefinito arriva dalle impostazioni
            // (gli input del pannello, se valorizzati, hanno priorità).
            object.insert(
                "algorithm".to_string(),
                serde_json::Value::String(self.settings.encrypt_algorithm().to_string()),
            );
        }
        if plugin == "oxipad.db"
            && let Some(object) = args.as_object_mut()
        {
            let connection = &db_connection;
            if !connection.is_empty()
                && let Some(info) = crate::db_tab::saved(self)
                    .into_iter()
                    .find(|entry| entry.name == *connection)
            {
                let kind = match info.kind {
                    oxi_db::Kind::Sqlite => "sqlite",
                    oxi_db::Kind::Postgres => "postgresql",
                    oxi_db::Kind::Mysql => "mysql",
                };
                object.insert("db_kind".to_string(), serde_json::json!(kind));
                object.insert("db_name".to_string(), serde_json::json!(info.name));
                object.insert(
                    "db_sqlite_path".to_string(),
                    serde_json::json!(info.sqlite_path),
                );
                object.insert("db_host".to_string(), serde_json::json!(info.host));
                object.insert("db_port".to_string(), serde_json::json!(info.port));
                object.insert("db_database".to_string(), serde_json::json!(info.database));
                object.insert("db_username".to_string(), serde_json::json!(info.username));
                object.insert(
                    "db_sslmode".to_string(),
                    serde_json::json!(info.sslmode.as_query()),
                );
                object.insert(
                    "db_password".to_string(),
                    serde_json::json!(crate::db_tab::password(self, &info.name)),
                );
            }
        }
        // Profilo FTP salvato nominato nel pannello del builtin:
        // profilo + password (magazzino segreti `ftp/passwords`) +
        // `known_hosts` del pannello FTP, iniettati qui.
        let ftp_profile_name = args
            .get("params")
            .and_then(|params| params.get("inputs"))
            .and_then(|inputs| inputs.get("profile"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if plugin == "oxipad.ftp"
            && !ftp_profile_name.is_empty()
            && let Some(object) = args.as_object_mut()
        {
            let profiles: Vec<oxi_remote::Profile> =
                serde_json::from_str(&self.settings.get_string("ftp/profiles")).unwrap_or_default();
            if let Some(profile) = profiles
                .into_iter()
                .find(|entry| entry.name == ftp_profile_name)
            {
                let passwords: std::collections::HashMap<String, String> =
                    serde_json::from_str(&self.settings.secret("ftp/passwords"))
                        .unwrap_or_default();
                object.insert(
                    "ftp_profile".to_string(),
                    serde_json::to_value(&profile).unwrap_or(serde_json::Value::Null),
                );
                object.insert(
                    "ftp_password".to_string(),
                    serde_json::json!(passwords.get(&profile.name).cloned().unwrap_or_default()),
                );
                let known_hosts = self.settings.config_dir().map_or_else(
                    || std::path::PathBuf::from("known_hosts"),
                    |dir| dir.join("known_hosts"),
                );
                object.insert(
                    "ftp_known_hosts".to_string(),
                    serde_json::json!(known_hosts.to_string_lossy()),
                );
            }
        }
        if plugin == "oxipad.languagetool"
            && let Some(object) = args.as_object_mut()
        {
            object.insert(
                "languagetool_endpoint".to_string(),
                serde_json::Value::String(self.settings.languagetool_endpoint()),
            );
            object.insert(
                "languagetool_language".to_string(),
                serde_json::Value::String(self.settings.languagetool_language()),
            );
            object.insert(
                "languagetool_max_chars".to_string(),
                serde_json::json!(self.settings.languagetool_max_chars()),
            );
            object.insert(
                "languagetool_command".to_string(),
                serde_json::Value::String(self.settings.languagetool_command()),
            );
            object.insert(
                "languagetool_enabled".to_string(),
                serde_json::json!(self.settings.languagetool_enabled()),
            );
            object.insert(
                "languagetool_auto_start".to_string(),
                serde_json::json!(self.settings.languagetool_auto_start()),
            );
        }
        if plugin == "oxipad.websearch"
            && let Some(object) = args.as_object_mut()
        {
            // Impostazioni Ricerca Web persistite (come AI/LanguageTool):
            // motori integrati abilitati, motori personalizzati e lingua
            // dell'interfaccia, così il builtin segue le stesse scelte
            // del pannello desktop «Ricerca Web».
            object.insert(
                "websearch_enabled_engines".to_string(),
                serde_json::json!(self.settings.websearch_enabled()),
            );
            object.insert(
                "websearch_custom_engines".to_string(),
                serde_json::Value::Array(
                    self.settings
                        .websearch_custom()
                        .iter()
                        .map(|(name, url)| serde_json::json!({"name": name, "url": url}))
                        .collect(),
                ),
            );
            let language = self.settings.language().unwrap_or_default();
            object.insert(
                "websearch_language".to_string(),
                serde_json::Value::String(language.clone()),
            );
            object.insert(
                "ui_language".to_string(),
                serde_json::Value::String(language),
            );
        }
        if plugin == "oxipad.formatter"
            && let Some(object) = args.as_object_mut()
        {
            // Senza language/command il builtin rispondeva sempre
            // "comando non configurato": stessa logica del
            // format-on-save (format_saved_text).
            let mode = self
                .active_editor()
                .map_or(HighlightMode::Plain, |editor| editor.highlight_mode());
            let path = active_path(self).unwrap_or_default();
            let language = formatter_language(&mode, &path).unwrap_or_default();
            let command = if matches!(language.as_str(), "json" | "xml") {
                String::new()
            } else {
                self.fmt_saved_commands
                    .get(&language)
                    .filter(|command| !command.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| default_formatter_command(&language).to_string())
            };
            object.insert("language".to_string(), serde_json::Value::String(language));
            object.insert(
                "formatter_command".to_string(),
                serde_json::Value::String(command),
            );
        }
        let value = if let Some(builtin) = self.plugins.find(plugin) {
            builtin.call(command, &args)
        } else if let Some(external) = self
            .external_plugins
            .iter()
            .find(|entry| entry.manifest.id == plugin)
        {
            external.runtime.call(command, args).map(|call| call.result)
        } else {
            return Err(format!("plugin sconosciuto: {plugin}"));
        };
        let value = value.map_err(|error| error.to_string())?;
        plugin_result_from_value(value)
    }

    /// Applica l'esito di un comando plugin (sincrono o asincrono) allo stato.
    pub(crate) fn deliver_plugin_result(
        &mut self,
        plugin: &str,
        command: &str,
        result: Result<PluginResult, String>,
    ) {
        let title = self
            .plugin_command_info(plugin, command)
            .map_or_else(|| format!("{plugin}: {command}"), |(title, _)| title);
        match result {
            Ok(PluginResult::Replacement(replacement)) => {
                match self.replace_active_selection(&replacement) {
                    Ok(()) => {
                        self.status = format!("{title}: applicato");
                        self.plugin_output.clear();
                    }
                    Err(error) => {
                        self.plugin_output = error.clone();
                        self.status = error;
                    }
                }
            }
            Ok(PluginResult::Output(output)) => {
                self.status = format!("{title}: completato");
                self.info = Some((title, output.clone()));
                self.plugin_output = output;
            }
            Err(error) => {
                self.plugin_output = error.clone();
                self.status = error;
                if plugin == "oxipad.formatter" {
                    self.info = Some((format!("{plugin}: {command}"), self.plugin_output.clone()));
                    self.set_editor_keyboard(false);
                }
            }
        }
    }

    /// Imposta l'algoritmo predefinito di Cifra/Decifra e aggiorna il campo
    /// del pannello dichiarativo del plugin.
    pub(crate) fn set_encrypt_algorithm(&mut self, algorithm: &str) {
        self.settings.set_encrypt_algorithm(algorithm);
        let value = self.settings.encrypt_algorithm().to_string();
        self.plugin_panel_inputs.insert(
            (
                "oxipad.encrypt".to_string(),
                "encrypt".to_string(),
                "algorithm".to_string(),
            ),
            value,
        );
    }

    pub(crate) fn remember_clipboard(&mut self, text: &str) {
        clip_history::remember(self, text);
    }

    pub(crate) fn copy_selection(&mut self, cut: bool) -> Task<Msg> {
        let Some(tab) = self.active() else {
            return Task::none();
        };
        // Scheda PDF: Ctrl+C ricopia il testo selezionato col mouse.
        if let Some(pdf) = self.pdf_tabs.get(&tab) {
            let Some(selection) = &pdf.selection else {
                self.status = "Nessuna selezione".to_string();
                return Task::none();
            };
            let text = selection.text.clone();
            self.status = format!(
                "Testo copiato negli appunti ({} caratteri)",
                text.chars().count()
            );
            return iced::clipboard::write(text);
        }
        let text = self
            .documents
            .get(&tab)
            .map(|editor| editor.copy_text())
            .unwrap_or_default();
        if text.is_empty() {
            self.status = "Nessuna selezione".to_string();
            return Task::none();
        }
        self.remember_clipboard(&text);
        self.rectangle_clipboard = self
            .documents
            .get(&tab)
            .filter(|editor| editor.is_rectangular())
            .map(|_| text.clone());
        if cut
            && let Some(editor) = self.documents.get_mut(&tab)
            && !editor.is_read_only()
            && editor.delete_selected()
        {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
        iced::clipboard::write(text)
    }

    pub(crate) fn paste_clipboard(&mut self, text: &str) {
        self.remember_clipboard(text);
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return;
        };
        if editor.is_read_only() {
            self.status = "Documento in sola lettura".to_string();
            return;
        }
        // Smart-paste Markdown come upstream: URL incollato su selezione
        // diventa un link; URL immagine senza selezione diventa `![](url)`.
        let smart: Option<String> = if editor.highlight_mode() == HighlightMode::Markdown {
            let value = text.trim();
            let selected = editor.selected_text();
            if !selected.is_empty() && is_simple_url(value) {
                Some(if value.contains(')') {
                    format!("[{selected}](<{value}>)")
                } else {
                    format!("[{selected}]({value})")
                })
            } else if selected.is_empty() && is_image_url_simple(value) {
                Some(format!("![]({value})"))
            } else {
                None
            }
        } else {
            None
        };
        let block = self.rectangle_clipboard.as_deref() == Some(text);
        let inserted = if let Some(smart) = smart {
            smart
        } else if self.settings.auto_indent_paste() && text.contains('\n') {
            let caret = editor.cursor().0 as usize;
            reindent_paste(editor.text(), caret, text)
        } else {
            text.to_string()
        };
        let pasted = if block {
            editor.paste_rectangle(text)
        } else {
            editor.insert(&inserted)
        };
        if pasted {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
    }

    pub(crate) fn replace_active_selection(&mut self, replacement: &str) -> Result<(), String> {
        let Some(tab) = self.active() else {
            return Err("nessun documento attivo".to_string());
        };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return Err("nessun documento attivo".to_string());
        };
        if !editor.insert(replacement) {
            return Err("sostituzione non applicata".to_string());
        }
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        if self.outline_visible() {
            self.refresh_outline();
        }
        Ok(())
    }

    pub(crate) fn apply_plugin_command(
        &mut self,
        plugin: &str,
        command: &str,
        text: String,
        params: Option<serde_json::Value>,
    ) -> Result<(String, Option<String>), String> {
        let title = self
            .plugin_command_info(plugin, command)
            .map_or_else(|| format!("{plugin}: {command}"), |(title, _)| title);
        match self.run_plugin(plugin, command, &text, params)? {
            PluginResult::Replacement(replacement) => {
                self.replace_active_selection(&replacement)?;
                Ok((format!("{title}: applicato"), None))
            }
            PluginResult::Output(output) => {
                let summary = format!("{title}: completato");
                self.info = Some((title, output.clone()));
                Ok((summary, Some(output)))
            }
        }
    }
}

/// Converte il JSON restituito da un plugin in [`PluginResult`].
pub(crate) fn plugin_result_from_value(value: serde_json::Value) -> Result<PluginResult, String> {
    if let Some(replacement) = value.get("replacement").and_then(serde_json::Value::as_str) {
        return Ok(PluginResult::Replacement(replacement.to_string()));
    }
    value
        .get("output")
        .and_then(serde_json::Value::as_str)
        .map(|output| PluginResult::Output(output.to_string()))
        .ok_or_else(|| "il plugin non ha restituito né `replacement` né `output`".to_string())
}
