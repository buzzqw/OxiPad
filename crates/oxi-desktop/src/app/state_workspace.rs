//! Sessione di lavoro: apertura, salvataggio e ripristino.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    pub(crate) fn restore_cursors(&mut self, workspace: Option<&Workspace>) {
        let Some(workspace) = workspace else { return };
        let snapshot = self.model.snapshot();
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.as_ref() else {
                continue;
            };
            let Some(entry) = workspace.tabs.iter().find(|entry| entry.path == *path) else {
                continue;
            };
            if let Some(editor) = self.documents.get_mut(&tab.id) {
                let line = u64::from(entry.line.saturating_sub(1));
                let column = u64::from(entry.col.saturating_sub(1));
                editor.set_selection(Selection::caret(editor.offset_for(line, column)));
            }
        }
    }

    pub(crate) fn has_modified_documents(&self) -> bool {
        !self.modified_documents().is_empty()
    }

    /// Schede con modifiche da salvare, con il percorso se ne hanno uno.
    pub(crate) fn modified_documents(&self) -> Vec<(TabId, Option<PathBuf>)> {
        self.model
            .snapshot()
            .tabs
            .iter()
            .filter(|tab| {
                tab.modified
                    && (self.documents.contains_key(&tab.id)
                        || self.sheet_tabs.contains_key(&tab.id)
                        || self.remote_tabs.contains_key(&tab.id))
            })
            .map(|tab| (tab.id, tab.path.clone()))
            .collect()
    }

    /// Vero se chiudendo senza salvare le modifiche tornano al prossimo
    /// avvio (sessione e buffer non salvati attivi, niente file enormi).
    pub(crate) fn session_keeps_unsaved(&self) -> bool {
        !self.no_session
            && self.settings.restore_session()
            && self.settings.restore_unsaved_buffers()
            && self.modified_documents().iter().all(|(tab, _)| {
                self.sheet_tabs.contains_key(tab)
                    || self.documents.get(tab).is_some_and(|editor| {
                        !editor.is_piecewise()
                            || editor.len_bytes() <= recovery::MAX_PIECEWISE_BYTES
                    })
            })
    }

    pub(crate) fn open_path_at(&mut self, path: PathBuf, line: u64, column: u64) -> bool {
        let existing = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|open| same_file_path(open, &path))
            })
            .map(|tab| tab.id);
        let tab = if let Some(tab) = existing {
            self.model.apply(Command::ActivateTab(tab));
            Some(tab)
        } else if path.is_file() {
            let events = self.model.apply(Command::OpenPaths(vec![path.clone()]));
            self.handle_events(events);
            self.model
                .snapshot()
                .tabs
                .iter()
                .find(|tab| {
                    tab.path
                        .as_deref()
                        .is_some_and(|open| same_file_path(open, &path))
                })
                .map(|tab| tab.id)
        } else {
            None
        };
        if let Some(tab) = tab {
            self.load_deferred_tab(tab);
        }
        if let Some(tab) = tab
            && let Some(editor) = self.documents.get_mut(&tab)
        {
            let at = editor.offset_for_char(line.saturating_sub(1), column.saturating_sub(1));
            editor.set_selection(Selection::caret(at));
            return true;
        }
        false
    }

    pub(crate) fn refresh_open_documents(&mut self) {
        let snapshot = self.model.snapshot();
        let dirty: HashSet<PathBuf> = snapshot
            .tabs
            .iter()
            .filter(|tab| tab.modified)
            .filter_map(|tab| tab.path.clone())
            .collect();
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.clone() else {
                continue;
            };
            if dirty.contains(&path)
                || self.pdf_tabs.contains_key(&tab.id)
                || self.sheet_tabs.contains_key(&tab.id)
            {
                continue;
            }
            if let Ok((mut editor, detection, read_only)) =
                crate::app::state_documents::open_file_editor(&path)
            {
                self.settings.apply(&mut editor);
                editor.set_keyboard_enabled(self.editor_keyboard);
                editor.set_read_only(read_only);
                if read_only {
                    self.readonly.insert(tab.id);
                } else {
                    self.readonly.remove(&tab.id);
                }
                self.doc_stats
                    .insert(tab.id, (editor.line_count(), editor.buffer().len_bytes()));
                self.documents.insert(tab.id, editor);
                if let Some(detection) = detection {
                    self.detections.insert(tab.id, detection);
                } else {
                    self.detections.remove(&tab.id);
                }
            }
        }
        self.refresh_file_browser();
        self.refresh_outline();
        self.refresh_markdown();
    }

    /// Apre (o attiva) il file di uno specificatore `file:riga:colonna` da
    /// riga di comando e vi piazza il cursore. Per un file inesistente
    /// `open_path_at` non apre nulla: si segue allora lo stesso flusso di
    /// `create` (`OpenPaths` + gestione eventi), che crea comunque la scheda.
    pub(crate) fn apply_goto_spec(&mut self, spec: &crate::cli::GotoSpec) {
        if self.open_path_at(spec.path.clone(), spec.line, spec.col) {
            return;
        }
        let events = self
            .model
            .apply(Command::OpenPaths(vec![spec.path.clone()]));
        self.handle_events(events);
        let tab = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|open| same_file_path(open, &spec.path))
            })
            .map(|tab| tab.id);
        let Some(tab) = tab else { return };
        self.model.apply(Command::ActivateTab(tab));
        self.load_deferred_tab(tab);
        if let Some(editor) = self.documents.get_mut(&tab) {
            let at =
                editor.offset_for_char(spec.line.saturating_sub(1), spec.col.saturating_sub(1));
            editor.set_selection(Selection::caret(at));
        }
    }

    /// Salva nelle impostazioni l'elenco dei pannelli staccati, così
    /// all'avvio successivo le finestre vengono riaperte (`boot`).
    /// Con `--no-session` non si scrive nulla, come per la sessione.
    pub(crate) fn persist_detached_panels(&mut self) {
        if self.no_session {
            return;
        }
        let mut panels: Vec<u8> = self.detached_panels.values().copied().collect();
        panels.sort_unstable();
        panels.dedup();
        let _ = self.settings.set_detached_panels(&panels);
    }

    /// Salva nelle impostazioni pannelli flottanti e posizioni
    /// (solo quelli aperti: un chiuso non deve resuscitare flottante).
    /// Con `--no-session` non si scrive nulla, come per la sessione.
    pub(crate) fn persist_floating_panels(&mut self) {
        if self.no_session {
            return;
        }
        let mut panels: Vec<(u8, (f32, f32))> = self
            .floating_panels
            .iter()
            .filter(|(panel, _)| self.panels.panel_open(**panel))
            .map(|(&panel, &pos)| (panel, pos))
            .collect();
        panels.sort_by_key(|&(panel, _)| panel);
        let _ = self.settings.set_floating_panels(&panels);
    }

    pub(crate) fn save_workspace(&self) {
        if self.no_session {
            return;
        }
        if !self.settings.restore_session() {
            // Niente sessione stantia: un file vecchio non deve risorgere
            // quando il ripristino viene riabilitato.
            let path = paths::session_path();
            let _ = fs::remove_file(&path);
            return;
        }
        let _ = self.workspace_snapshot().save(paths::session_path());
    }

    /// Sessione corrente come dato serializzabile.
    pub(crate) fn workspace_snapshot(&self) -> Workspace {
        let snapshot = self.model.snapshot();
        let mut tabs = Vec::new();
        let mut active = 0usize;
        for tab in snapshot.tabs.iter() {
            let Some(path) = tab.path.clone() else {
                continue;
            };
            if Some(tab.id) == snapshot.active {
                active = tabs.len();
            }
            let (line, column) = self
                .documents
                .get(&tab.id)
                .map_or((0, 0), Editor::cursor_position);
            tabs.push(WorkspaceTab {
                sheet: self.sheet_tabs.contains_key(&tab.id),
                path,
                line: (line + 1) as u32,
                col: (column + 1) as u32,
            });
        }
        let unsaved = self.unsaved_contents(false);
        // `&self`: la copia salvata riallinea i mirror legacy dal layout
        // (`sync_legacy` è neutro senza layout); `state.panels` resta com'è.
        let mut panels = self.panels.clone();
        panels.sync_legacy();
        Workspace {
            schema: WORKSPACE_SCHEMA,
            active,
            tabs,
            panels,
            unsaved,
        }
    }

    /// Contenuto dei buffer modificati o senza nome. `always` ignora
    /// `file/restore_unsaved` (file di ripristino). I documenti a pezzi
    /// (file enormi) non vengono copiati.
    pub(crate) fn unsaved_contents(&self, always: bool) -> Vec<UnsavedContent> {
        let snapshot = self.model.snapshot();
        let mut unsaved = Vec::new();
        if !always && !self.settings.restore_unsaved_buffers() {
            return unsaved;
        }
        for tab in snapshot.tabs.iter() {
            if !tab.modified && tab.path.is_some() {
                continue;
            }
            if let Some(sheet) = self.sheet_tabs.get(&tab.id) {
                unsaved.push(UnsavedContent {
                    content: sheet.recovery_text(),
                    path: tab.path.clone(),
                    spreadsheet_source: None,
                    odt_source: None,
                    sheet: true,
                    line: 1,
                    col: 1,
                    edits: None,
                });
                continue;
            }
            let Some(editor) = self.documents.get(&tab.id) else {
                continue;
            };
            // Un documento passa a pezzi già da 16 MiB alla prima modifica:
            // si salta solo oltre la soglia. I pezzi si leggono dal buffer,
            // senza lasciare nell'editor una copia intera del testo.
            let content = if editor.is_piecewise() {
                if editor.len_bytes() > recovery::MAX_PIECEWISE_BYTES {
                    // Troppo grande da copiare: per il ripristino bastano
                    // le differenze dal file. La sessione non le conserva
                    // (alla chiusura si chiede di salvare).
                    if always && let Some(entry) = self.file_edits(tab.id, editor) {
                        unsaved.push(entry);
                    }
                    continue;
                }
                let mut bytes = Vec::with_capacity(editor.len_bytes());
                if editor.buffer().write_to(&mut bytes).is_err() {
                    continue;
                }
                match String::from_utf8(bytes) {
                    Ok(content) => content.trim_start_matches('\u{feff}').to_string(),
                    Err(_) => continue,
                }
            } else {
                editor.text().to_string()
            };
            let (line, column) = editor.cursor_position();
            unsaved.push(UnsavedContent {
                content,
                path: tab.path.clone(),
                spreadsheet_source: self.spreadsheet_sources.get(&tab.id).cloned(),
                odt_source: self.odt_sources.get(&tab.id).cloned(),
                sheet: false,
                line: (line + 1) as u32,
                col: (column + 1) as u32,
                edits: None,
            });
        }
        unsaved
    }

    /// Modifiche di un documento enorme rispetto al suo file. `None` senza
    /// file, senza modifiche o oltre il limite di testo delle copie.
    fn file_edits(&self, tab: TabId, editor: &Editor) -> Option<UnsavedContent> {
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)?
            .path
            .clone()?;
        let (modified, size) = match self.follow_mtimes.get(&tab) {
            Some(baseline) => *baseline,
            None => recovery::file_stamp(&path)?,
        };
        let edits: Vec<(u64, u64, String)> = editor
            .buffer()
            .edits_since_saved(recovery::MAX_PIECEWISE_BYTES)?
            .into_iter()
            .map(|edit| (edit.start.0, edit.end.0, edit.text))
            .collect();
        if edits.is_empty() {
            return None;
        }
        let (line, column) = editor.cursor_position();
        Some(UnsavedContent {
            content: String::new(),
            path: Some(path),
            spreadsheet_source: None,
            odt_source: None,
            sheet: false,
            line: (line + 1) as u32,
            col: (column + 1) as u32,
            edits: Some(oxi_session::FileEdits {
                size,
                modified_ns: recovery::stamp_ns(modified),
                edits,
            }),
        })
    }

    /// Riapre un documento enorme e gli riapplica le modifiche del
    /// ripristino. `false` se il file non c'è più o è cambiato: le modifiche
    /// valgono solo per il testo da cui sono nate.
    pub(crate) fn restore_file_edits(
        &mut self,
        buffer: &UnsavedContent,
        saved: &oxi_session::FileEdits,
    ) -> bool {
        let Some(path) = buffer.path.clone() else {
            return false;
        };
        let same_file = recovery::file_stamp(&path).is_some_and(|(modified, size)| {
            size == saved.size && recovery::stamp_ns(modified) == saved.modified_ns
        });
        if !same_file || !self.open_path_at(path.clone(), 1, 1) {
            return false;
        }
        let Some(tab) = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|open| same_file_path(open, &path))
            })
            .map(|tab| tab.id)
        else {
            return false;
        };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return false;
        };
        let edits = saved
            .edits
            .iter()
            .map(|(start, end, text)| (*start as usize, *end as usize, text.clone()))
            .collect();
        if editor.is_modified() || !editor.apply_edits_as_step(edits) {
            return false;
        }
        let line = u64::from(buffer.line.saturating_sub(1));
        let column = u64::from(buffer.col.saturating_sub(1));
        editor.set_selection(Selection::caret(editor.offset_for(line, column)));
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        true
    }

    /// Sostituisce lo stato corrente con una sessione salvata.
    pub(crate) fn load_workspace(&mut self, workspace: &Workspace) {
        self.restoring_session = true;
        let tabs: Vec<TabId> = self
            .model
            .snapshot()
            .tabs
            .iter()
            .map(|tab| tab.id)
            .collect();
        for tab in tabs {
            self.model.apply(Command::CloseTab {
                tab,
                unsaved: UnsavedPolicy::Discard,
            });
        }
        self.documents.clear();
        self.doc_stats.clear();
        self.pdf_previews.clear();
        self.pdf_views.clear();
        self.pdf_scrolls.clear();
        self.outline_cache.clear();
        self.markdown_cache.clear();
        self.spreadsheet_cache.clear();
        self.spreadsheet_sources.clear();
        self.spreadsheet_imported.clear();
        self.odt_sources.clear();
        self.encodings.clear();
        self.bookmarks.clear();
        self.language_auto.clear();
        self.external_change = None;
        self.external_notices.clear();
        self.pending_session_load = None;
        self.session_load_ready = None;
        self.pending_close_save_tab = None;
        self.panels = workspace.panels.clone();
        // Come all'avvio: ordine dock e posizione anteprima stanno nelle
        // impostazioni, non nella sessione; senza layout si migra da lì.
        if !self.panels.has_dock_layout() {
            let dock_order = self.settings.dock_order();
            let preview_area = match self.settings.preview_position().as_str() {
                "left" => oxi_session::workspace::DockArea::Left,
                "bottom" => oxi_session::workspace::DockArea::Bottom,
                _ => oxi_session::workspace::DockArea::Right,
            };
            self.panels.migrate_legacy(&dock_order, preview_area);
        }
        let paths: Vec<PathBuf> = workspace.tabs.iter().map(|tab| tab.path.clone()).collect();
        self.sheet_requests.extend(
            workspace
                .tabs
                .iter()
                .filter(|tab| tab.sheet)
                .map(|tab| tab.path.clone()),
        );
        if paths.is_empty() {
            self.model.apply(Command::NewUntitled);
            self.insert_empty_tab();
        } else {
            // Nessuna domanda «Apri file CSV» per le schede della sessione.
            self.quiet_open = true;
            let events = self.model.apply(Command::OpenPaths(paths));
            self.handle_events(events);
            self.quiet_open = false;
        }
        if let Some(tab) = self
            .model
            .snapshot()
            .tabs
            .get(workspace.active)
            .map(|tab| tab.id)
        {
            self.model.apply(Command::ActivateTab(tab));
        }
        self.restore_cursors(Some(workspace));
        self.restore_unsaved(Some(workspace));
        if let Some(tab) = self
            .model
            .snapshot()
            .tabs
            .get(workspace.active)
            .map(|tab| tab.id)
        {
            self.model.apply(Command::ActivateTab(tab));
        }
        self.refresh_outline();
        self.refresh_markdown();
        self.refresh_spreadsheet();
        self.sync_file_browser_root();
        self.refresh_file_browser();
        self.refresh_project_includes();
        self.restoring_session = false;
        self.reset_latex_layout_observation();
    }
}
