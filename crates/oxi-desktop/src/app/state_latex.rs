//! Sorgenti LaTeX del progetto e struttura.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    pub(crate) fn active_latex_sources(&self) -> Option<(Option<PathBuf>, String, Vec<PathBuf>)> {
        let tab = self.active()?;
        let editor = self.documents.get(&tab)?;
        if !matches!(editor.highlight_mode(), HighlightMode::Latex) || editor.is_piecewise() {
            // Documento enorme in modifica: nessuna copia integrale per
            // outline/indice/LSP (come per la soglia dei 64 MB).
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
        let files = latex_source_files(path.as_deref(), &text);
        Some((path, text, files))
    }

    /// Come [`Self::active_latex_sources`] senza la risoluzione dei file
    /// del progetto, che legge il disco: la fa chi riceve il testo
    /// (per esempio un thread in sottofondo) con [`latex_source_files`].
    pub(crate) fn active_latex_text(&self) -> Option<(Option<PathBuf>, String)> {
        let tab = self.active()?;
        let editor = self.documents.get(&tab)?;
        if !matches!(editor.highlight_mode(), HighlightMode::Latex) || editor.is_piecewise() {
            return None;
        }
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        Some((path, editor.text().to_string()))
    }

    pub(crate) fn refresh_project_includes(&mut self) {
        self.project_includes.clear();
        // Solo la lista dei file del progetto: la direttiva di root sta
        // nelle prime righe, quindi basta la testa del testo — mai
        // copiare l'intero documento (su un file mappato da GB sarebbe
        // una copia integrale a ogni cambio scheda).
        let files = {
            let Some(path) = active_path(self) else {
                return;
            };
            let Some(editor) = self.active_editor() else {
                return;
            };
            if !matches!(editor.highlight_mode(), HighlightMode::Latex) {
                return;
            }
            let text = editor.text();
            let mut head_len = text.len().min(64 * 1024);
            while !text.is_char_boundary(head_len) {
                head_len -= 1;
            }
            let root = resolve_project_root(&path, Some(&text[..head_len]));
            // Documento enorme: `collect_included_files` leggerebbe il
            // root integrale dal disco; si degrada al solo file attivo.
            let mut files = if text.len() > 64 * 1024 * 1024 {
                Vec::new()
            } else {
                collect_included_files(&root, 8)
            };
            if files.is_empty() {
                files.push(path);
            }
            files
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
        let (items, grouped, _) = self.preset_outline_context(tab);
        (items, grouped)
    }

    /// Come [`Self::preset_outline_items`], con anche i kind nascosti per il
    /// linguaggio (servono a filtrare i simboli LSP con la stessa regola).
    fn preset_outline_context(
        &self,
        tab: TabId,
    ) -> (Vec<OutlineItem>, bool, std::collections::HashSet<String>) {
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
        let hidden = self.settings.hidden_kinds_for(&preset.language);
        let items = function_presets::preset_symbols(editor.text(), preset)
            .into_iter()
            .filter(|symbol| !hidden.contains(&symbol.kind))
            .map(|symbol| OutlineItem {
                level: symbol.level,
                kind: symbol.kind,
                name: symbol.name,
                line: symbol.line as u64,
                file: path.clone(),
            })
            .collect();
        (items, !preset.hierarchical, hidden)
    }

    /// C'è un dialogo modale aperto (ricerca e palette non lo sono).
    pub(crate) fn dialog_open(&self) -> bool {
        Modal::ALL.iter().any(|modal| self.modal_is_open(*modal))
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
        // Documento enorme: niente scansione sincrona di tutte le righe
        // per l'outline (su 8 GB bloccherebbe l'apertura per minuti);
        // cache vuota a questa revisione, come per l'indice LaTeX.
        if self
            .documents
            .get(&tab)
            .is_some_and(|editor| editor.len_bytes() > 64 * 1024 * 1024)
        {
            self.outline_cache.insert(
                tab,
                OutlineCache {
                    revision,
                    filter_sig,
                    items: Vec::new(),
                    grouped: false,
                    structure: Vec::new(),
                },
            );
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
            let hidden = self.settings.hidden_kinds_for("latex");
            let latex_hidden = self.settings.latex_hidden_kinds();
            let fallback = active_path(self);
            let items = index
                .sections
                .iter()
                .filter(|section| {
                    !hidden.contains(&section.kind) && !latex_hidden.contains(&section.kind)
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
        // Con Autocomplete → LSP attivo si preferiscono i documentSymbol del
        // server appena disponibili, tenendo i preset come fallback immediato.
        let (mut items, mut grouped, hidden) = self.preset_outline_context(tab);
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        if let Some(path) = &path
            && lsp_auto_enabled_for(self, path)
            && self
                .documents
                .get(&tab)
                .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
            && lsp_server_for(self, path).is_some()
        {
            let cached = self.lsp_outline_cache.get(&tab).cloned();
            if cached
                .as_ref()
                .is_some_and(|(cached_revision, _)| *cached_revision == revision)
            {
                let symbols = cached.map_or_else(Vec::new, |(_, symbols)| symbols);
                if !symbols.is_empty() {
                    items = lsp_outline_items(&symbols, path, &hidden);
                    grouped = false;
                }
            } else {
                use std::collections::hash_map::Entry;
                if let Entry::Vacant(entry) = self.lsp_outline_pending.entry(tab) {
                    entry.insert(revision);
                    if let Some(task) = start_lsp_outline(self, tab, revision) {
                        self.background.push(task);
                    } else {
                        self.lsp_outline_pending.remove(&tab);
                    }
                }
            }
        }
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

/// File del progetto LaTeX del documento `path` (radice risolta e
/// inclusioni fino a 8 livelli); il documento stesso se non ne trova.
/// Legge il disco: fuori dal thread dell'interfaccia quando si può.
pub(crate) fn latex_source_files(path: Option<&std::path::Path>, text: &str) -> Vec<PathBuf> {
    let Some(path) = path else {
        return Vec::new();
    };
    let root = resolve_project_root(path, Some(text));
    let mut files = collect_included_files(&root, 8);
    if files.is_empty() {
        files.push(path.to_path_buf());
    }
    files
}
