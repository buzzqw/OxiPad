//! Sorgenti LaTeX del progetto e struttura.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    pub(crate) fn active_latex_sources(&self) -> Option<(Option<PathBuf>, String, Vec<PathBuf>)> {
        let tab = self.active()?;
        let editor = self.documents.get(&tab)?;
        if !matches!(editor.highlight_mode(), HighlightMode::Latex) {
            return None;
        }
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        let text = editor.text().to_string();
        let files = if let Some(path) = &path {
            let root = resolve_project_root(path, Some(&text));
            let mut files = collect_included_files(&root, 8);
            if files.is_empty() {
                files.push(path.clone());
            }
            files
        } else {
            Vec::new()
        };
        Some((path, text, files))
    }

    pub(crate) fn refresh_project_includes(&mut self) {
        self.project_includes.clear();
        let Some((_, _, files)) = self.active_latex_sources() else {
            return;
        };
        for file in files {
            if let Ok(canonical) = file.canonicalize() {
                self.project_includes.insert(canonical);
            }
        }
    }

    /// Programma il ricalcolo di outline e anteprima dopo una pausa di
    /// digitazione. Ogni chiamata invalida il timer precedente tramite la
    /// generazione; i percorsi non di digitazione continuano a usare i
    /// `refresh_*` immediati.
    pub(crate) fn schedule_panel_refresh(&mut self) -> Task<Msg> {
        let outline = self.panels.dock_open(1);
        if !outline && !self.panels.right_open {
            return Task::none();
        }
        self.panel_refresh_generation = self.panel_refresh_generation.wrapping_add(1);
        let generation = self.panel_refresh_generation;
        let delay = Duration::from_millis(self.settings.preview_delay_ms());
        Task::perform(
            async move {
                tokio::time::sleep(delay).await;
                generation
            },
            Msg::PanelsRefresh,
        )
    }

    /// Simboli dell'outline per un file non-LaTeX, dai preset
    /// Function List (utente in `config/function_list/`, inclusi
    /// come fallback). Lista vuota se nessun preset copre il file.
    pub(crate) fn preset_outline_items(&self, tab: TabId) -> (Vec<OutlineItem>, bool) {
        let Some(path) = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone())
        else {
            return Default::default();
        };
        let Some(editor) = self.documents.get(&tab) else {
            return Default::default();
        };
        let extension = path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        let presets = function_presets::all_presets(&paths::config_dir().join("function_list"));
        let Some(preset) = function_presets::preset_for_extension(
            &presets,
            extension,
            &self.settings.disabled_presets(),
        ) else {
            return Default::default();
        };
        let hidden = self.settings.hidden_kinds();
        let items = function_presets::preset_symbols(editor.text(), preset)
            .into_iter()
            .filter(|symbol| !hidden.get(&symbol.kind).copied().unwrap_or(false))
            .map(|symbol| OutlineItem {
                level: symbol.level,
                kind: symbol.kind,
                name: symbol.name,
                line: symbol.line as u64,
                file: path.clone(),
            })
            .collect();
        (items, !preset.hierarchical)
    }

    /// C'è un dialogo modale aperto (ricerca e palette non lo sono).
    pub(crate) fn dialog_open(&self) -> bool {
        self.print.is_some()
            || self.bar_dialog.is_some()
            || self.history.is_some()
            || self.settings_open
            || self.column_dialog.is_some()
            || self.spell_review.is_some()
            || self.sort_dialog
            || self.refcheck_open
            || self.ai_open
            || self.lt_open
            || self.fmt_open
            || self.th_editor_open
            || self.toolbar_dialog.is_some()
            || self.confirm_replace
            || self.confirm_reload
            || self.pending_quit
            || self.prompt.is_some()
            || self.crypto.is_some()
            || self.help.is_some()
            || self.info.is_some()
            || self.chooser.is_some()
            || self.bib_wizard.is_some()
            || self.color_picker.is_some()
            || self.regex_tester.is_some()
            || self.number_converter.is_some()
            || self.lorem.is_some()
            || self.text_converter.is_some()
            || self.column_stats.is_some()
            || self.compare.is_some()
            || self.keybinding.is_some()
            || self.profiles_ui.is_some()
            || self.table_dialog.is_some()
            || self.git_commit.is_some()
            || self.build_ai.is_some()
            || self.git_credentials.is_some()
            || self.git_discard.is_some()
            || self.pending_plugin.is_some()
            || self.pending_odt_save.is_some()
            || self.pending_spreadsheet_save.is_some()
            || self.pending_window_close.is_some()
            || self.confirm_close.is_some()
            || self.plugin_manager.is_some()
            || self.web_search_settings.is_some()
            || self.ai_settings.is_some()
            || self.ftp_profile.is_some()
            || self.db_dialog.is_some()
            || self.rest.dialog.is_some()
            || self.bib_editor.is_some()
            || self.csv_ask.is_some()
    }

    /// La struttura è a video: scheda laterale, o anteprima di un `.tex`
    /// (che senza PDF la mostra al suo posto).
    pub(crate) fn outline_visible(&self) -> bool {
        self.panels.dock_open(1)
            || (self.panels.right_open
                && self
                    .active_editor()
                    .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex))
    }

    pub(crate) fn refresh_outline(&mut self) {
        let Some(tab) = self.active() else { return };
        let revision = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            editor.revision()
        };
        let filter_sig = function_list_filter_sig(&self.settings);
        if self
            .outline_cache
            .get(&tab)
            .is_some_and(|cache| cache.revision == revision && cache.filter_sig == filter_sig)
        {
            return;
        }
        oxi_editor::bench::outline_refreshed();
        if let Some(index) = self.completion_latex_index_fresh(tab) {
            // Stesso indice cachato di completion/diagnostica: niente
            // rebuild + riletture da disco a ogni tasto (gate 400 ms).
            self.project_includes.clear();
            for source in &index.sources {
                if let Some(path) = &source.path
                    && let Ok(canonical) = path.canonicalize()
                {
                    self.project_includes.insert(canonical);
                }
            }
            let hidden = self.settings.hidden_kinds();
            let latex_hidden = self.settings.latex_hidden_kinds();
            let fallback = active_path(self);
            let items = index
                .sections
                .iter()
                .filter(|section| {
                    !hidden.get(&section.kind).copied().unwrap_or(false)
                        && !latex_hidden.contains(&section.kind)
                })
                .map(|section| OutlineItem {
                    level: section.level,
                    kind: section.kind.clone(),
                    name: format!("{} {}", section.icon, section.name),
                    line: section.line as u64,
                    file: section
                        .file
                        .clone()
                        .or_else(|| fallback.clone())
                        .unwrap_or_default(),
                })
                .collect();
            let structure = latex_structure::rows(&index, fallback.as_deref());
            self.outline_cache.insert(
                tab,
                OutlineCache {
                    revision,
                    filter_sig,
                    items,
                    grouped: false,
                    structure,
                },
            );
            return;
        }
        self.project_includes.clear();
        // File non-LaTeX: simboli via preset Function List
        // per-linguaggio (inclusi + utente in config/function_list).
        let (items, grouped) = self.preset_outline_items(tab);
        self.outline_cache.insert(
            tab,
            OutlineCache {
                revision,
                filter_sig,
                items,
                grouped,
                structure: Vec::new(),
            },
        );
    }
}
