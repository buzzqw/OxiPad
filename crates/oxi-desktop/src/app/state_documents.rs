//! Impostazioni, git, eventi, schede, vista divisa e salvataggio.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// Apre un file di testo per una scheda: usa il percorso UTF-8 veloce
/// (mmap, BOM saltato da `oxi-text`) e ricade sulla decodifica completa
/// per i file non UTF-8. Restituisce anche il rilevamento da registrare
/// (None per UTF-8 senza BOM) e se il documento va aperto in sola lettura.
pub(crate) fn open_file_editor(
    path: &Path,
) -> Result<(Editor, Option<oxi_encoding::Detection>, bool), String> {
    let utf8_bom = {
        use std::io::Read as _;
        let mut head = [0u8; 3];
        std::fs::File::open(path)
            .and_then(|mut file| file.read_exact(&mut head))
            .is_ok_and(|()| head == [0xEF, 0xBB, 0xBF])
    };
    match Editor::open(path) {
        Ok(mut editor) => {
            let detection = if utf8_bom {
                Some(oxi_encoding::Detection {
                    label: "UTF-8",
                    bom: Some(oxi_encoding::Bom::Utf8),
                    confidence: Some(1.0),
                    method: oxi_encoding::Method::Bom,
                    needs_review: false,
                    line_ending: oxi_encoding::detect_line_ending(editor.text()),
                })
            } else {
                None
            };
            let _ = &mut editor;
            Ok((editor, detection, false))
        }
        Err(error) => match std::fs::read(path) {
            Ok(bytes) => {
                let decoded = oxi_encoding::decode_bytes(&bytes);
                let mut editor = Editor::from_string(decoded.text);
                editor.set_highlight_mode(HighlightMode::for_path(path));
                let read_only = decoded.detection.read_only();
                editor.set_read_only(read_only);
                Ok((editor, Some(decoded.detection), read_only))
            }
            Err(_) => Err(error.to_string()),
        },
    }
}

/// File su cui scrivere davvero quando si salva `path`: per un link
/// simbolico è la sua destinazione. La rinomina atomica sul link lo
/// sostituirebbe con un file normale, lasciando vecchio l'originale.
pub(crate) fn save_target(path: &Path) -> PathBuf {
    let mut target = path.to_path_buf();
    // Limite come quello del kernel: un anello di link non deve girare
    // all'infinito (il salvataggio fallirà con l'errore del sistema).
    for _ in 0..40 {
        let Ok(next) = fs::read_link(&target) else {
            break;
        };
        // Un link relativo parte dalla cartella del link; `join` con un
        // percorso assoluto lo sostituisce per intero.
        target = match target.parent() {
            Some(parent) => parent.join(next),
            None => next,
        };
    }
    target
}

/// Tratto cambiato fra due testi, senza prefisso e suffisso comuni:
/// `(inizio, fine nel vecchio, fine nel nuovo)`, su confini di carattere.
fn changed_span(old: &str, new: &str) -> (usize, usize, usize) {
    let mut start = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(start) && new.is_char_boundary(start)) {
        start -= 1;
    }
    let mut tail = old.as_bytes()[start..]
        .iter()
        .rev()
        .zip(new.as_bytes()[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !(old.is_char_boundary(old.len() - tail) && new.is_char_boundary(new.len() - tail)) {
        tail -= 1;
    }
    (start, old.len() - tail, new.len() - tail)
}

/// Crea il temporaneo di salvataggio accanto al documento: nome unico,
/// creazione esclusiva (niente link simbolici) e permessi del file target
/// applicati già alla creazione. Un file nuovo segue la umask, come con
/// qualunque altro programma: 0600 fisso lo rendeva illeggibile agli altri.
fn create_save_temp(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("oxi-save-{}-{serial}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mode = std::fs::metadata(path)
            .ok()
            .map(|m| {
                use std::os::unix::fs::PermissionsExt;
                m.permissions().mode() & 0o777
            })
            .unwrap_or(0o666);
        options.mode(mode);
    }
    let file = options.open(&temp)?;
    Ok((temp, file))
}

impl State {
    pub(crate) fn apply_settings(&mut self) {
        let settings = self.settings.clone();
        for (tab, editor) in self.documents.iter_mut() {
            settings.apply(editor);
            if let Some(wrap) = self.tab_word_wrap.get(tab) {
                editor.set_word_wrap(*wrap);
            }
        }
        crate::keymaps::install_editor_filter(&settings.shortcut_profile());
    }

    /// Zoom dell'interfaccia: lo applica `scale_factor` al prossimo frame.
    /// iced non manda un Resized per il cambio di scala, quindi la misura
    /// logica della finestra (menu, terminale) si ricalcola qui; la
    /// dimensione minima segue lo zoom perché la barra dei menu entri.
    pub(crate) fn set_ui_scale(&mut self, percent: i64) -> Task<Msg> {
        let before = self.settings.ui_scale();
        self.settings.set_ui_scale_percent(percent);
        let after = self.settings.ui_scale();
        if (before - after).abs() < f32::EPSILON {
            return Task::none();
        }
        let ratio = before / after;
        self.window_size = (self.window_size.0 * ratio, self.window_size.1 * ratio);
        self.status = crate::i18n::tr("Zoom dell'interfaccia: {}%")
            .replace("{}", &self.settings.ui_scale_percent().to_string());
        self.status_since = std::time::Instant::now();
        let minimum = crate::min_window_size(after);
        iced::window::latest().then(move |id| match id {
            Some(id) => iced::window::set_min_size(id, Some(minimum)),
            None => Task::none(),
        })
    }

    /// Aggiorna marcatori git e blame del documento attivo, riusando
    /// l'ultimo esito finché la revisione dell'editor non cambia.
    /// (mtime documento, mtime indice Git) per invalidare la cache
    /// dei marcatori quando disco o indice cambiano.
    pub(crate) fn git_stamp(path: &Path) -> (u128, u128) {
        fn mtime_nanos(path: &Path) -> u128 {
            path.metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |dur| dur.as_nanos())
        }
        let mut dir = path.parent();
        let mut index_mtime = 0;
        while let Some(parent) = dir {
            let dot_git = parent.join(".git");
            if dot_git.is_dir() {
                index_mtime = mtime_nanos(&dot_git.join("index"));
                break;
            }
            if dot_git.is_file()
                && let Ok(text) = std::fs::read_to_string(&dot_git)
                && let Some(gitdir) = text.trim().strip_prefix("gitdir:")
            {
                index_mtime = mtime_nanos(&Path::new(gitdir.trim()).join("index"));
                break;
            }
            dir = parent.parent();
        }
        (mtime_nanos(path), index_mtime)
    }

    pub(crate) fn ensure_git(&mut self) {
        let gutter = self.settings.git_gutter();
        let blame = self.settings.git_blame_inline();
        let Some(tab) = self.active() else { return };
        if !gutter && !blame {
            if let Some(editor) = self.documents.get_mut(&tab) {
                editor.set_git_marks(oxi_editor::GitMarks::default());
                editor.set_git_blame(std::collections::BTreeMap::new());
            }
            return;
        }
        let Some(path) = active_path(self) else {
            if let Some(editor) = self.documents.get_mut(&tab) {
                editor.set_git_marks(oxi_editor::GitMarks::default());
                editor.set_git_blame(std::collections::BTreeMap::new());
            }
            return;
        };
        let revision = self
            .documents
            .get(&tab)
            .map_or(0, oxi_editor::Editor::revision);
        let stamp = Self::git_stamp(&path);
        let cached = self.git_cache.get(&tab).is_some_and(|cache| {
            cache.revision == revision && cache.with_blame == blame && cache.stamp == stamp
        });
        if !cached {
            // Git non deve partire a ogni tasto: al massimo ogni 700 ms,
            // ma sempre quando manca del tutto un risultato per il tab
            // o quando disco/indice sono cambiati (commit esterno,
            // salvataggio): in quei casi i marcatori stantii mentono.
            let stamp_changed = self
                .git_cache
                .get(&tab)
                .is_some_and(|cache| cache.stamp != stamp);
            let throttled = !stamp_changed
                && self.git_cache.contains_key(&tab)
                && self
                    .git_last_run
                    .is_some_and(|last| last.elapsed() < Duration::from_millis(700));
            if !throttled {
                self.git_last_run = Some(Instant::now());
                let request = GitRequest {
                    tab,
                    path,
                    revision,
                    with_blame: blame,
                    stamp,
                };
                if self.git_sync {
                    let snapshot = gitview::inspect(&request.path, blame);
                    self.store_git(GitInspection { request, snapshot });
                } else {
                    // Il worker parte da `dispatch_git` (wrapper di
                    // `update`); fino ad allora resta il risultato
                    // precedente, come durante il throttle.
                    self.git_request = Some(request);
                }
            }
        }
        let Some(cache) = self.git_cache.get(&tab).cloned() else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_git_marks(cache.snapshot.marks);
            editor.set_git_blame(if blame {
                cache.snapshot.blame
            } else {
                std::collections::BTreeMap::new()
            });
        }
    }

    fn store_git(&mut self, result: GitInspection) {
        let GitInspection { request, snapshot } = result;
        if !self.documents.contains_key(&request.tab) {
            return;
        }
        self.git_cache.insert(
            request.tab,
            GitCache {
                revision: request.revision,
                with_blame: request.with_blame,
                stamp: request.stamp,
                snapshot,
            },
        );
    }

    /// Avvia su un thread bloccante l'ultima richiesta Git in coda, se
    /// nessun'altra è in corso (le richieste intermedie si fondono).
    pub(crate) fn dispatch_git(&mut self) -> Option<Task<Msg>> {
        // Un task scartato senza essere eseguito (chiamante che ignora il
        // `Task`) non deve bloccare il margine: oltre il timeout dei
        // comandi git la richiesta in corso si considera persa.
        if self
            .git_inflight
            .is_some_and(|since| since.elapsed() < Duration::from_secs(70))
        {
            return None;
        }
        let request = self.git_request.take()?;
        self.git_inflight = Some(Instant::now());
        Some(Task::perform(
            async move {
                let (path, blame) = (request.path.clone(), request.with_blame);
                let snapshot = tokio::task::spawn_blocking(move || gitview::inspect(&path, blame))
                    .await
                    .unwrap_or_default();
                Box::new(GitInspection { request, snapshot })
            },
            Msg::GitInspected,
        ))
    }

    /// Task accodati fuori da `update` (Git, ChkTeX, strumenti esterni).
    pub(crate) fn take_background(&mut self) -> Task<Msg> {
        let mut tasks = std::mem::take(&mut self.background);
        tasks.extend(self.dispatch_git());
        Task::batch(tasks)
    }

    /// Esito del worker: entra in cache e si riapplica con le
    /// impostazioni correnti (gutter/blame spenti nel frattempo, tab
    /// cambiato o revisione avanzata vengono gestiti da `ensure_git`).
    pub(crate) fn git_inspected(&mut self, result: GitInspection) {
        self.git_inflight = None;
        self.store_git(result);
        self.ensure_git();
    }

    /// Apre il file scelto nel Project Manager.
    pub(crate) fn open_project_file(&mut self, path: PathBuf) {
        if !path.is_file() {
            self.status = format!("{}: file non trovato", path.display());
            return;
        }
        let events = self.open_paths(vec![path]);
        self.handle_events(events);
    }

    /// `OpenPaths` che riconosce un file già aperto anche se raggiunto da
    /// un link simbolico o da un percorso relativo: due schede sullo
    /// stesso file si sovrascriverebbero a vicenda. Il modello confronta
    /// solo i percorsi scritti uguali, perché non fa I/O.
    pub(crate) fn open_paths(&mut self, paths: Vec<PathBuf>) -> Vec<Event> {
        let snapshot = self.model.snapshot();
        let open: Vec<&PathBuf> = snapshot
            .tabs
            .iter()
            .filter_map(|tab| tab.path.as_ref())
            .collect();
        let paths = paths
            .into_iter()
            .map(|path| {
                if open.contains(&&path) {
                    return path;
                }
                let Ok(canonical) = path.canonicalize() else {
                    return path;
                };
                open.iter()
                    .find(|other| other.canonicalize().is_ok_and(|other| other == canonical))
                    .map_or(path, |other| (*other).clone())
            })
            .collect();
        self.model.apply(Command::OpenPaths(paths))
    }

    pub(crate) fn set_editor_keyboard(&mut self, enabled: bool) {
        self.editor_keyboard = enabled;
        for editor in self.documents.values_mut() {
            editor.set_keyboard_enabled(enabled);
        }
    }

    /// Registra lo stamp disco del file appena caricato: è la baseline
    /// per rilevare le modifiche esterne (follow file e conflitti).
    pub(crate) fn note_external_baseline(&mut self, tab: TabId, path: &Path) {
        if let Ok(meta) = fs::metadata(path) {
            self.follow_mtimes.insert(
                tab,
                (
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    meta.len(),
                ),
            );
        }
    }

    pub(crate) fn handle_events(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::LoadRequested { tab, path } => {
                    if path.is_file() {
                        self.settings.push_recent(&path);
                    }
                    let extension = path
                        .extension()
                        .and_then(OsStr::to_str)
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    if sheet_tab::load(self, tab, &path) {
                        continue;
                    }
                    if extension == "pdf" {
                        self.doc_stats.insert(tab, (0, 0));
                        self.pdf_tabs
                            .insert(tab, pdf_tab::PdfTab::open(path.clone()));
                        continue;
                    }
                    if extension == "odt" {
                        match oxi_odf::read_odt(&path) {
                            Ok(text) => {
                                let mut editor = Editor::from_text(&text);
                                editor.set_highlight_mode(HighlightMode::Markdown);
                                self.settings.apply(&mut editor);
                                editor.set_keyboard_enabled(self.editor_keyboard);
                                self.doc_stats.insert(
                                    tab,
                                    (editor.line_count(), editor.buffer().len_bytes()),
                                );
                                self.documents.insert(tab, editor);
                                self.odt_sources.insert(tab, path.clone());
                                self.model.apply(Command::SetModified {
                                    tab,
                                    modified: true,
                                });
                                self.status = format!(
                                    "{}: ODT importato come Markdown; salvataggio solo .md",
                                    path.display()
                                );
                            }
                            Err(error) => {
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents.insert(tab, Editor::from_text(""));
                                self.status = format!("{}: {error}", path.display());
                            }
                        }
                        continue;
                    }
                    if matches!(extension.as_str(), "xlsx" | "xls" | "ods" | "xlsb") {
                        match oxi_spreadsheet::parse_workbook(&path) {
                            Ok(table) => {
                                let text = table.to_delimited();
                                let mut editor = Editor::from_text(&text);
                                self.settings.apply(&mut editor);
                                editor.set_keyboard_enabled(self.editor_keyboard);
                                self.doc_stats.insert(
                                    tab,
                                    (editor.line_count(), editor.buffer().len_bytes()),
                                );
                                self.documents.insert(tab, editor);
                                self.spreadsheet_imported.insert(tab);
                                self.spreadsheet_sources.insert(tab, path.clone());
                                self.spreadsheet_cache.insert(tab, (0, table));
                                self.model.apply(Command::SetModified {
                                    tab,
                                    modified: true,
                                });
                                self.status = format!(
                                    "{}: valori importati; salvataggio solo CSV",
                                    path.display()
                                );
                            }
                            Err(error) => {
                                self.doc_stats.insert(tab, (0, 0));
                                self.documents.insert(tab, Editor::from_text(""));
                                self.status = format!("{}: {error}", path.display());
                            }
                        }
                        continue;
                    }
                    match open_file_editor(&path) {
                        Ok((mut editor, detection, read_only)) => {
                            self.settings.apply(&mut editor);
                            editor.set_keyboard_enabled(self.editor_keyboard);
                            editor.set_read_only(read_only);
                            if read_only {
                                self.readonly.insert(tab);
                            } else {
                                self.readonly.remove(&tab);
                            }
                            let non_utf8 = detection
                                .as_ref()
                                .is_some_and(|detection| detection.label != "UTF-8");
                            let label = detection.as_ref().map(|detection| detection.label);
                            if let Some(detection) = detection {
                                if let Some(choice) = menu::EncodingChoice::from_detection(
                                    detection.label,
                                    detection.bom.is_some(),
                                ) {
                                    self.encodings.insert(tab, choice);
                                } else {
                                    self.encodings.remove(&tab);
                                }
                                self.detections.insert(tab, detection);
                            } else {
                                self.encodings.remove(&tab);
                                self.detections.remove(&tab);
                            }
                            if editor.highlight_mode() == HighlightMode::Plain {
                                editor.set_highlight_mode(HighlightMode::for_path(&path));
                            }
                            self.doc_stats
                                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                            self.documents.insert(tab, editor);
                            self.note_external_baseline(tab, &path);
                            self.refresh_file_browser();
                            if non_utf8 {
                                self.status = format!(
                                    "{}: {} (encoding non UTF-8)",
                                    path.display(),
                                    label.unwrap_or("UTF-8")
                                );
                            }
                        }
                        Err(error) => {
                            self.readonly.insert(tab);
                            self.doc_stats.insert(tab, (0, 0));
                            self.documents.insert(tab, Editor::from_text(""));
                            self.status = format!("{}: {error}", path.display());
                        }
                    }
                }
                Event::TabClosed { tab } => {
                    self.remote_tabs.remove(&tab);
                    self.pdf_tabs.remove(&tab);
                    self.sheet_tabs.remove(&tab);
                    self.db_tabs.remove(&tab);
                    self.documents.remove(&tab);
                    self.doc_stats.remove(&tab);
                    self.readonly.remove(&tab);
                    self.detections.remove(&tab);
                    self.encodings.remove(&tab);
                    self.bookmarks.remove(&tab);
                    self.language_auto.remove(&tab);
                    self.tab_word_wrap.remove(&tab);
                    self.external_notices.remove(&tab);
                    if self
                        .external_change
                        .is_some_and(|(seen_tab, _, _)| seen_tab == tab)
                    {
                        self.external_change = None;
                    }
                    self.outline_cache.remove(&tab);
                    self.markdown_cache.remove(&tab);
                    self.spreadsheet_cache.remove(&tab);
                    self.spreadsheet_imported.remove(&tab);
                    self.spreadsheet_sources.remove(&tab);
                    self.odt_sources.remove(&tab);
                    self.pdf_previews.remove(&tab);
                    self.pdf_views.remove(&tab);
                    self.pdf_scrolls.remove(&tab);
                }
                Event::ConfirmClose { tab } => {
                    self.confirm_close = Some(tab);
                }
                Event::CloseFinished { completed } => {
                    self.confirm_close = None;
                    // Fine della coda di chiusura avviata per caricare
                    // una sessione: pronta per il wrapper di update
                    // (mai caricare dentro handle_events: rientro).
                    if completed {
                        if let Some(path) = self.pending_session_load.take() {
                            self.session_load_ready = Some(path);
                        }
                    } else if self.pending_session_load.take().is_some() {
                        self.status =
                            "Caricamento sessione annullato: modifiche conservate".to_string();
                    }
                    self.pending_close_save_tab = None;
                }
            }
        }
        self.refresh_outline();
        self.refresh_markdown();
        // Anche apertura da riga di comando, file browser e recenti passano
        // da qui: senza questo, gutter e blame restavano vuoti fino al primo
        // cambio di tab.
        self.ensure_git();
        self.sync_latex_layout();
    }

    /// Default dei documenti nuovi (upstream `file/default_encoding`
    /// e `file/default_line_ending`): impostazioni applicate
    /// all'editor e codifica di salvataggio registrata per il tab.
    pub(crate) fn apply_new_document_defaults(&mut self, tab: TabId, editor: &mut Editor) {
        // Documento nuovo: tipo in Auto (dall'estensione al salvataggio).
        self.language_auto.insert(tab, true);
        self.settings.apply(editor);
        if let Some(choice) =
            menu::EncodingChoice::from_default_name(&self.settings.default_encoding())
        {
            self.encodings.insert(tab, choice);
        }
    }

    pub(crate) fn insert_empty_tab(&mut self) {
        if let Some(tab) = self.model.snapshot().tabs.last() {
            let mut editor = Editor::from_text("");
            self.apply_new_document_defaults(tab.id, &mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            self.documents.insert(tab.id, editor);
        }
    }

    pub(crate) fn active(&self) -> Option<TabId> {
        self.model.snapshot().active
    }

    pub(crate) fn close(&mut self, command: Command) {
        let events = self.model.apply(command);
        self.handle_events(events);
        // `keep_empty_tab` crea un tab nuovo quando l'ultimo viene chiuso.
        if let Some(tab) = self.model.snapshot().tabs.last()
            && !self.documents.contains_key(&tab.id)
        {
            let mut editor = Editor::from_text("");
            self.apply_new_document_defaults(tab.id, &mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            self.documents.insert(tab.id, editor);
        }
    }

    /// Proprietà `.editorconfig` della scheda (cache per percorso): vuote
    /// se il file non ha percorso o non esiste alcuna regola applicabile.
    pub(crate) fn editorconfig_props(
        &mut self,
        tab: TabId,
    ) -> oxi_config::editorconfig::Properties {
        let path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.clone());
        let Some(path) = path else {
            return oxi_config::editorconfig::Properties::default();
        };
        if let Some((cached_path, props)) = self.editorconfig_cache.get(&tab)
            && *cached_path == path
        {
            return props.clone();
        }
        let props = oxi_config::editorconfig::EditorConfig::for_file(&path).properties;
        self.editorconfig_cache.insert(tab, (path, props.clone()));
        props
    }

    /// Larghezza indentazione effettiva: `.editorconfig` della scheda,
    /// altrimenti l'impostazione globale.
    pub(crate) fn tab_width_for(&mut self, tab: TabId) -> usize {
        let props = self.editorconfig_props(tab);
        props
            .effective_indent_size()
            .map_or_else(|| self.settings.tab_width(), |n| n as usize)
    }

    /// Come [`Self::tab_width_for`] per lo stile (tab/spazi).
    pub(crate) fn use_tabs_for(&mut self, tab: TabId) -> bool {
        let props = self.editorconfig_props(tab);
        match props.indent_style {
            Some(oxi_config::editorconfig::IndentStyle::Tab) => true,
            Some(oxi_config::editorconfig::IndentStyle::Space) => false,
            None => self.settings.use_tabs(),
        }
    }

    /// Larghezza indentazione della scheda attiva (fallback: globale).
    pub(crate) fn active_tab_width(&mut self) -> usize {
        match self.active() {
            Some(tab) => self.tab_width_for(tab),
            None => self.settings.tab_width(),
        }
    }

    /// Stile indentazione della scheda attiva (fallback: globale).
    pub(crate) fn active_use_tabs(&mut self) -> bool {
        match self.active() {
            Some(tab) => self.use_tabs_for(tab),
            None => self.settings.use_tabs(),
        }
    }

    /// Ricarica `settings.toml` se è cambiato su disco dall'ultimo
    /// caricamento (es. modificato dall'editor): prima chiamata = baseline.
    pub(crate) fn maybe_reload_settings(&mut self) {
        let path = self.settings.path().to_path_buf();
        let mtime = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
        match self.settings_mtime {
            None => {
                self.settings_mtime = mtime;
            }
            Some(previous) if Some(previous) != mtime => {
                self.settings_mtime = mtime;
                let mut fresh = AppSettings::load_from(path, paths::legacy_settings_path());
                std::mem::swap(&mut fresh, &mut self.settings);
                self.apply_settings();
                self.status = "Impostazioni ricaricate dal file".to_string();
            }
            _ => {}
        }
    }

    pub(crate) fn save_active(&mut self) {
        if let Some(tab) = self.active() {
            self.save_tab(tab);
        }
    }

    /// Stato corrente come visto dal menu.
    pub(crate) fn menu_context(&self) -> menu::Context {
        let snapshot = self.model.snapshot();
        let editor = self.active_editor();
        let active_sheet = snapshot
            .active
            .is_some_and(|tab| self.sheet_tabs.contains_key(&tab));
        let tabs = snapshot
            .tabs
            .iter()
            .map(|tab| {
                let title = match &tab.title {
                    TabTitle::Untitled => "Senza nome".to_string(),
                    TabTitle::Name(name) => name.clone(),
                };
                (tab.id, title, snapshot.active == Some(tab.id), tab.modified)
            })
            .collect();
        let mut recent = self.settings.pinned_paths();
        for path in self.settings.recent_files() {
            if !recent.contains(&path) {
                recent.push(path);
            }
        }
        let disabled_plugins = self.settings.disabled_plugins();
        let mut plugins: Vec<menu::PluginMenu> = self
            .plugins
            .plugins()
            .filter(|plugin| !disabled_plugins.contains(&plugin.manifest().id))
            .map(|plugin| {
                let manifest = plugin.manifest();
                menu::PluginMenu {
                    name: manifest.name.clone(),
                    commands: manifest
                        .commands
                        .iter()
                        .map(|c| (manifest.id.clone(), c.id.clone(), c.title.clone()))
                        .collect(),
                }
            })
            .collect();
        plugins.extend(
            self.external_plugins
                .iter()
                .filter(|plugin| !disabled_plugins.contains(&plugin.manifest.id))
                .map(|plugin| menu::PluginMenu {
                    name: format!("{} (WASM)", plugin.manifest.name),
                    commands: plugin
                        .manifest
                        .commands
                        .iter()
                        .map(|c| (plugin.manifest.id.clone(), c.id.clone(), c.title.clone()))
                        .collect(),
                }),
        );
        let (eol, bom) = editor.map_or(("LF", false), |editor| {
            let eol = editor.line_ending_label();
            let bom = self
                .active()
                .and_then(|tab| self.detections.get(&tab))
                .is_some_and(|detection| detection.bom.is_some());
            (eol, bom)
        });
        let encoding = self
            .active()
            .and_then(|tab| {
                self.encodings
                    .get(&tab)
                    .map(|choice| choice.label())
                    .or_else(|| self.detections.get(&tab).map(|detection| detection.label))
            })
            .unwrap_or("UTF-8");
        menu::Context {
            has_doc: editor.is_some(),
            sheet: active_sheet,
            has_path: active_path(self).is_some(),
            has_selection: editor.is_some_and(|e| !e.selection().is_empty()),
            read_only: editor.is_some_and(Editor::is_read_only),
            mode: editor.map_or(HighlightMode::Plain, Editor::highlight_mode),
            toolbar: self.settings.toolbar(),
            quick_search: self.settings.quick_search(),
            lang_toolbar: self.settings.lang_toolbar(),
            statusbar: self.settings.statusbar(),
            line_numbers: self.settings.show_line_numbers(),
            breadcrumbs: self.settings.breadcrumbs_enabled(),
            sticky_scroll: self.settings.sticky_scroll(),
            panel_zoom: self.panel_zoom,
            fold_margin: self.settings.show_fold_margin(),
            word_wrap: self.settings.word_wrap(),
            minimap: self.settings.show_minimap(),
            minimap_hover: self.settings.minimap_hover_preview(),
            show_whitespace: self.settings.show_whitespace(),
            show_eol: self.settings.show_eol(),
            focus_mode: self.focus_mode,
            typewriter_mode: self.settings.typewriter_mode(),
            git_gutter: self.settings.git_gutter(),
            git_blame: self.settings.git_blame_inline(),
            bibtex: active_path(self)
                .and_then(|path| path.extension().map(|ext| ext.to_ascii_lowercase()))
                .is_some_and(|ext| ext == "bib"),
            character_panel: self.panels.panel_open(oxi_session::PANEL_CHARACTER),
            global_refs: self.global_refs.loaded
                && self.panels.panel_open(global_refs_panel::PANEL),
            word_freq: self.word_freq.loaded && self.panels.panel_open(word_freq_panel::PANEL),
            dark: self.settings.is_dark(),
            docks: if self.focus_mode {
                0
            } else {
                self.panels.docks_open
            },
            bottom_open: self.panels.bottom_open && !self.focus_mode,
            // Il terminale vive nel pannello Build: «Visualizza › Terminale»
            // risulta spuntato quando la shell sostituisce il log.
            bottom_tab: if self.build_terminal && self.panels.bottom_tab == 0 {
                1
            } else {
                self.panels.bottom_tab
            },
            right_open: self.panels.right_open && !self.focus_mode,
            split_open: self.split.is_some(),
            split_sync_cursor: self.split.as_ref().is_some_and(|split| split.sync_cursor),
            split_sync_zoom: self.split.as_ref().is_some_and(|split| split.sync_zoom),
            auto_indent: self.settings.auto_indent(),
            auto_indent_paste: self.settings.auto_indent_paste(),
            auto_close: self.settings.auto_close(),
            smart_typography: self.settings.smart_typography(),
            paragraph_focus: self.settings.paragraph_focus(),
            follow_file: self.settings.follow_file(),
            smart_highlight: self.settings.smart_highlight(),
            incremental: self.incremental.is_some(),
            eol,
            bom,
            encoding,
            use_tabs: self.settings.use_tabs(),
            spell_check: self.settings.spell_check(),
            languagetool: self.settings.languagetool_enabled(),
            chktex_on_save: self.settings.chktex_on_save(),
            dictionary: self.settings.dictionary_language(),
            language_auto: self
                .active()
                .and_then(|tab| self.language_auto.get(&tab).copied())
                .unwrap_or(false),
            build_profiles: self
                .profile_store
                .entries(
                    &active_path(self).map_or_else(std::collections::BTreeMap::new, |path| {
                        project_profiles(&path)
                    }),
                )
                .into_iter()
                .map(|entry| entry.profile.name)
                .collect(),
            active_profile: active_profile_name(self).unwrap_or_default(),
            build_running: self.build_running,
            build_diagnostics: self.build_diagnostics.len(),
            clean_aux_before: self.settings.clean_aux_before(),
            clean_aux_after: self.settings.clean_aux_after(),
            keep_synctex: self.settings.keep_synctex(),
            draft_mode: self.settings.draft_mode(),
            auxiliary_auto: self.settings.latex_auxiliary_auto(),
            auto_clean_retry: self.settings.latex_auto_clean_retry(),
            build_on_save: self.settings.trigger_on_save(),
            build_on_edit: self.settings.trigger_on_edit(),
            build_on_file_change: self.settings.trigger_on_file_change(),
            unified_errors: self.settings.unified_errors(),
            recent,
            macros: self.macro_library.clone(),
            shortcut_overrides: self.settings.shortcut_overrides(),
            shortcut_profile: self.settings.shortcut_profile(),
            latex_compact: self.settings.latex_menu_compact(),
            tabs,
            plugins,
            disabled_plugins,
            left_on_right: self.settings.left_panel_on_right(),
            preview_position: menu::PreviewPosition::from_key(&self.settings.preview_position()),
        }
    }

    /// Contesto dei menu memoizzato per ciclo di update: `menus_generation`
    /// cresce a ogni messaggio non-flood, e i flood (mouse, tick) non
    /// cambiano il contesto. Senza questa cache il contesto — con le letture
    /// dei profili di progetto — veniva ricostruito più volte a ogni frame.
    pub(crate) fn menu_context_cached(&self) -> menu::Context {
        let generation = self.menus_generation;
        if let Some((cached_generation, context)) = self.context_cache.borrow().as_ref()
            && *cached_generation == generation
        {
            return context.clone();
        }
        let context = self.menu_context();
        *self.context_cache.borrow_mut() = Some((generation, context.clone()));
        context
    }

    /// Menu e comandi nascosti, tradotti: per palette, scorciatoie e
    /// catalogo della barra degli strumenti.
    pub(crate) fn commands(&self) -> Arc<Vec<menu::Menu>> {
        // Ricostruiti solo quando cambia il contesto dei menu o la lingua
        // (A-05). Prima una volta per ciclo di update, cioè quasi a ogni
        // ridisegno: in iced ogni messaggio, anche il passaggio del mouse,
        // porta un `view`.
        let lang = i18n::effective_language(&self.settings);
        if let Some((generation, cached_lang, menus)) = self.commands_gen_cache.borrow().as_ref()
            && *generation == self.menus_generation
            && *cached_lang == lang
        {
            return menus.clone();
        }
        let context = self.menu_context_cached();
        if let Some((cached_context, cached_lang, menus)) = self.commands_cache.borrow().as_ref()
            && *cached_context == context
            && *cached_lang == lang
        {
            *self.commands_gen_cache.borrow_mut() =
                Some((self.menus_generation, lang, Arc::clone(menus)));
            return menus.clone();
        }
        let mut menus = menu::commands(&context);
        if lang != "it" {
            i18n::translate_menus(&mut menus, &lang);
        }
        let menus = Arc::new(menus);
        *self.commands_gen_cache.borrow_mut() =
            Some((self.menus_generation, lang.clone(), Arc::clone(&menus)));
        *self.commands_cache.borrow_mut() = Some((context, lang, Arc::clone(&menus)));
        menus
    }

    /// Registro unico dei comandi (A-05): etichette, scorciatoie
    /// effettive, icone e stato per barra, menu a comparsa e palette.
    pub(crate) fn registry(&self) -> Arc<registry::Registry> {
        let commands = self.commands();
        if let Some((cached_commands, registry)) = self.registry_cache.borrow().as_ref()
            && Arc::ptr_eq(cached_commands, &commands)
        {
            return registry.clone();
        }
        let lang = i18n::effective_language(&self.settings);
        let registry = if lang == "it" {
            registry::Registry::new(&commands, &commands)
        } else {
            registry::Registry::new(&commands, &menu::commands(&self.menu_context_cached()))
        };
        let registry = Arc::new(registry);
        *self.registry_cache.borrow_mut() = Some((commands, Arc::clone(&registry)));
        registry
    }

    pub(crate) fn menus(&self) -> Arc<Vec<menu::Menu>> {
        // Ricostruiti solo quando cambia il contesto o la lingua. Un click
        // su un altro menu di primo livello (`ToggleTop`) non tocca il
        // contesto: le ~600 voci restano in cache invece di essere
        // ricostruite e ritradotte a ogni apertura.
        let lang = i18n::effective_language(&self.settings);
        if let Some((generation, cached_lang, menus)) = self.menus_gen_cache.borrow().as_ref()
            && *generation == self.menus_generation
            && *cached_lang == lang
        {
            return menus.clone();
        }
        let context = self.menu_context_cached();
        if let Some((cached_context, cached_lang, menus)) = self.menus_cache.borrow().as_ref()
            && *cached_context == context
            && *cached_lang == lang
        {
            *self.menus_gen_cache.borrow_mut() =
                Some((self.menus_generation, lang, Arc::clone(menus)));
            return menus.clone();
        }
        let started = oxi_editor::bench::menus_begin();
        let mut menus = menu::build(&context);
        if lang != "it" {
            i18n::translate_menus(&mut menus, &lang);
        }
        oxi_editor::bench::menus_built(started);
        let menus = Arc::new(menus);
        *self.menus_gen_cache.borrow_mut() =
            Some((self.menus_generation, lang.clone(), Arc::clone(&menus)));
        *self.menus_cache.borrow_mut() = Some((context, lang, Arc::clone(&menus)));
        menus
    }

    /// Scorciatoie predefinite per percorso di menu, senza override utente.
    /// I percorsi sono quelli non tradotti, la stessa chiave usata in
    /// `settings.shortcut_overrides`.
    pub(crate) fn default_shortcuts(&self) -> HashMap<String, String> {
        let mut ctx = self.menu_context();
        ctx.shortcut_overrides.clear();
        let menus = menu::commands(&ctx);
        menu::leaves(&menus)
            .into_iter()
            .filter_map(|(path, entry)| match entry {
                menu::Entry::Item { shortcut, .. } if !shortcut.is_empty() => {
                    Some((path, shortcut.to_string()))
                }
                _ => None,
            })
            .collect()
    }

    pub(crate) fn active_editor(&self) -> Option<&Editor> {
        self.active().and_then(|tab| self.documents.get(&tab))
    }

    pub(crate) fn active_editor_mut(&mut self) -> Option<&mut Editor> {
        let tab = self.active()?;
        self.documents.get_mut(&tab)
    }

    /// Tab attivo del pannello della vista divisa.
    pub(crate) fn split_panel_tab(&self, panel: usize) -> Option<TabId> {
        self.split
            .as_ref()
            .and_then(|split| split.panel_tabs.get(panel).copied().flatten())
    }

    /// Tab che appartengono a un pannello, nell'ordine dei tab.
    pub(crate) fn split_panel_tabs(&self, panel: usize) -> Vec<TabId> {
        let snapshot = self.model.snapshot();
        snapshot
            .tabs
            .iter()
            .filter(|tab| self.panel_of.get(&tab.id).copied().unwrap_or(0) == panel)
            .map(|tab| tab.id)
            .collect()
    }

    /// Apre la vista divisa clonando il documento attivo nel secondo pannello.
    pub(crate) fn open_split(&mut self, orientation: SplitOrientation) -> bool {
        let font = self.settings.font_size();
        if let Some(split) = &mut self.split {
            split.orientation = orientation;
            self.panels.split_top_bottom = orientation.top_bottom();
            self.status = "Vista divisa già aperta: orientamento aggiornato".to_string();
            return true;
        }
        let Some(source_tab) = self.active() else {
            self.status = "Nessun documento da dividere".to_string();
            return false;
        };
        self.load_deferred_tab(source_tab);
        let Some(source) = self.documents.get(&source_tab) else {
            self.status = "Nessun documento da dividere".to_string();
            return false;
        };
        let body = source.text().to_string();
        let selection = source.selection();
        let mode = source.highlight_mode();
        let read_only = source.is_read_only();
        let stats = (source.line_count(), source.buffer().len_bytes());
        let source_path = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|tab| tab.id == source_tab)
            .and_then(|tab| tab.path.clone());
        let detection = self.detections.get(&source_tab).cloned();
        let encoding = self.encodings.get(&source_tab).copied();
        // I tab già aperti restano nel pannello principale; il clone va a destra.
        for tab in self.model.snapshot().tabs.iter() {
            self.panel_of.entry(tab.id).or_insert(0);
        }

        let events = self.model.apply(Command::NewUntitled);
        self.handle_events(events);
        let Some(new_tab) = self.active() else {
            return false;
        };
        let mut editor = Editor::from_text(&body);
        self.settings.apply(&mut editor);
        editor.set_highlight_mode(mode);
        editor.set_read_only(read_only);
        editor.set_selection(selection);
        editor.ensure_cursor_visible();
        self.doc_stats.insert(new_tab, stats);
        self.documents.insert(new_tab, editor);
        if read_only {
            self.readonly.insert(new_tab);
        }
        if let Some(detection) = detection {
            self.detections.insert(new_tab, detection);
        }
        if let Some(encoding) = encoding {
            self.encodings.insert(new_tab, encoding);
        }
        if let Some(path) = source_path {
            self.model.apply(Command::SetPath { tab: new_tab, path });
        }
        self.panel_of.insert(source_tab, 0);
        self.panel_of.insert(new_tab, 1);
        let mut split = SplitView::new(orientation, source_tab, new_tab, font);
        split.ratio = self.panels.split_ratio.clamp(20, 80);
        split.sync_zoom = self.settings.split_sync_zoom();
        split.sync_cursor = self.settings.split_sync_cursor();
        self.split = Some(split);
        self.panels.split_open = true;
        self.panels.split_top_bottom = orientation.top_bottom();
        self.apply_split_zoom(0);
        self.apply_split_zoom(1);
        self.status = "Vista divisa aperta".to_string();
        true
    }

    /// Chiude la vista divisa e torna a un solo pannello.
    pub(crate) fn close_split_view(&mut self) -> bool {
        let Some(split) = self.split.take() else {
            // Lo stato salvato poteva dire «aperta» senza split: allinealo,
            // altrimenti la sessione la riapre al prossimo avvio.
            self.panels.split_open = false;
            self.status = "Nessuna vista divisa".to_string();
            return false;
        };
        let survivor = split.other_panel();
        let tab = split.panel_tabs[survivor];
        self.panel_of.clear();
        if let Some(tab) = tab.or_else(|| self.active()) {
            self.panel_of.insert(tab, 0);
            self.model.apply(Command::ActivateTab(tab));
        }
        self.panels.split_open = false;
        self.status = "Vista divisa chiusa".to_string();
        true
    }

    /// Chiude il pannello attivo: i suoi tab restano aperti nell'altro.
    pub(crate) fn close_active_panel(&mut self) -> bool {
        if self.split.is_none() {
            self.status = "Nessun pannello da chiudere".to_string();
            return false;
        }
        self.close_split_view()
    }

    /// Ruota la vista divisa o la apre nell'orientamento dominante.
    pub(crate) fn rotate_split(&mut self) -> bool {
        if let Some(split) = &mut self.split {
            split.orientation = if split.orientation.top_bottom() {
                SplitOrientation::SideBySide
            } else {
                SplitOrientation::TopBottom
            };
            self.panels.split_top_bottom = split.orientation.top_bottom();
            self.status = "Vista divisa ruotata".to_string();
            return true;
        }
        let orientation = if self.window_size.0 >= self.window_size.1 {
            SplitOrientation::SideBySide
        } else {
            SplitOrientation::TopBottom
        };
        self.open_split(orientation)
    }

    /// Sposta il tab attivo nel pannello opposto, creando un tab vuoto se il
    /// pannello di partenza resterebbe senza documenti.
    pub(crate) fn move_tab_to_other_panel(&mut self) -> bool {
        if self.split.is_none() {
            if !self.open_split(SplitOrientation::SideBySide) {
                return false;
            }
            // Appena aperta, la vista divisa ha il clone attivo: sposta il
            // documento originale dal primo pannello al secondo.
            if let Some(split) = &mut self.split {
                split.active_panel = 0;
            }
        }
        let Some(split) = self.split.clone() else {
            return false;
        };
        let source_panel = split.active_panel;
        let other_panel = 1 - source_panel;
        let Some(tab) = split.panel_tabs[source_panel] else {
            self.status = "Nessun tab da spostare".to_string();
            return false;
        };
        let replacement = self
            .split_panel_tabs(source_panel)
            .into_iter()
            .find(|candidate| *candidate != tab);
        let replacement = if let Some(replacement) = replacement {
            replacement
        } else {
            let events = self.model.apply(Command::NewUntitled);
            self.handle_events(events);
            let Some(new_tab) = self.active() else {
                return false;
            };
            let mut editor = Editor::from_text("");
            self.settings.apply(&mut editor);
            self.doc_stats.insert(new_tab, (1, 0));
            self.documents.insert(new_tab, editor);
            self.panel_of.insert(new_tab, source_panel);
            new_tab
        };
        let mut split = self.split.take().expect("vista divisa");
        split.panel_tabs[source_panel] = Some(replacement);
        split.panel_tabs[other_panel] = Some(tab);
        split.active_panel = other_panel;
        self.panel_of.insert(replacement, source_panel);
        self.panel_of.insert(tab, other_panel);
        self.split = Some(split);
        self.model.apply(Command::ActivateTab(tab));
        self.status = "Tab spostato nell'altro pannello".to_string();
        true
    }

    /// Attiva un pannello e il suo tab nel modello globale.
    pub(crate) fn focus_panel_tab(&mut self, panel: usize) {
        if let Some(split) = &mut self.split {
            split.active_panel = panel;
        }
        if let Some(tab) = self.split_panel_tab(panel) {
            self.model.apply(Command::ActivateTab(tab));
        }
    }

    pub(crate) fn toggle_split_cursor_sync(&mut self) {
        let Some(split) = self.split.as_mut() else {
            self.status = "La sincronizzazione richiede la vista divisa".to_string();
            return;
        };
        split.sync_cursor = !split.sync_cursor;
        let enabled = split.sync_cursor;
        self.settings.set_split_sync_cursor(enabled);
        if enabled {
            let panel = split.active_panel;
            self.sync_cursor_from(panel);
        }
        self.status = format!(
            "Sincronizzazione cursore: {}",
            if enabled { "attiva" } else { "disattiva" }
        );
    }

    pub(crate) fn toggle_split_zoom_sync(&mut self) {
        let Some(split) = self.split.as_mut() else {
            self.status = "La sincronizzazione richiede la vista divisa".to_string();
            return;
        };
        split.sync_zoom = !split.sync_zoom;
        let enabled = split.sync_zoom;
        self.settings.set_split_sync_zoom(enabled);
        if enabled {
            let panel = split.active_panel;
            let zoom = split.zoom[panel];
            split.zoom[1 - panel] = zoom;
        }
        self.apply_split_zoom(0);
        self.apply_split_zoom(1);
        self.status = format!(
            "Sincronizzazione zoom: {}",
            if enabled { "attiva" } else { "disattiva" }
        );
    }

    /// Copia il cursore del pannello `panel` nell'altro pannello.
    pub(crate) fn sync_cursor_from(&mut self, panel: usize) {
        let Some(split) = self.split.as_ref() else {
            return;
        };
        if !split.sync_cursor {
            return;
        }
        let other = 1 - panel;
        let Some(source_tab) = split.panel_tabs[panel] else {
            return;
        };
        let Some(target_tab) = split.panel_tabs[other] else {
            return;
        };
        let Some((line, column)) = self.documents.get(&source_tab).map(Editor::cursor_position)
        else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&target_tab) {
            let line = line.min(editor.line_count().saturating_sub(1));
            let offset = editor.offset_for(line, column);
            editor.set_selection(Selection::caret(offset));
            editor.ensure_cursor_visible();
        }
    }

    /// Applica lo zoom del pannello al suo editor.
    pub(crate) fn apply_split_zoom(&mut self, panel: usize) {
        let Some(size) = self
            .split
            .as_ref()
            .and_then(|split| split.zoom.get(panel))
            .copied()
        else {
            return;
        };
        let Some(tab) = self.split_panel_tab(panel) else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            let mut metrics = editor.metrics().clone();
            metrics.set_point_size(size as f32);
            editor.set_metrics(metrics);
        }
    }

    /// Riallinea lo stato della vista divisa con il tab attivo del modello.
    pub(crate) fn reconcile_split(&mut self) {
        let Some(mut split) = self.split.clone() else {
            if let Some(tab) = self.active() {
                self.panel_of.insert(tab, 0);
            }
            return;
        };
        let snapshot = self.model.snapshot();
        if let Some(active) = snapshot.active {
            if let Some(panel) = self.panel_of.get(&active).copied()
                && panel < 2
            {
                split.active_panel = panel;
            } else {
                self.panel_of.insert(active, split.active_panel);
            }
            split.panel_tabs[split.active_panel] = Some(active);
        }
        let ids: HashSet<TabId> = snapshot.tabs.iter().map(|tab| tab.id).collect();
        for (panel, panel_tab) in split.panel_tabs.iter_mut().enumerate() {
            *panel_tab = panel_tab.filter(|tab| ids.contains(tab)).or_else(|| {
                snapshot
                    .tabs
                    .iter()
                    .find(|tab| self.panel_of.get(&tab.id).copied() == Some(panel))
                    .map(|tab| tab.id)
            });
        }
        self.panel_of.retain(|tab, _| ids.contains(tab));
        if split.panel_tabs[0].is_none() || split.panel_tabs[1].is_none() {
            let survivor = if split.panel_tabs[0].is_some() { 0 } else { 1 };
            let tab = split.panel_tabs[survivor];
            self.panel_of.clear();
            self.split = None;
            self.panels.split_open = false;
            if let Some(tab) = tab {
                self.model.apply(Command::ActivateTab(tab));
            }
            return;
        }
        self.split = Some(split);
    }

    /// Applica un [`textops::Edit`] calcolato sul documento attivo.
    /// Restituisce `true` se la modifica è stata applicata.
    pub(crate) fn edit_with(
        &mut self,
        op: impl FnOnce(&str, (usize, usize)) -> Option<textops::Edit>,
    ) -> bool {
        let Some(tab) = self.active() else {
            return false;
        };
        self.edit_tab(tab, op)
    }

    pub(crate) fn edit_tab(
        &mut self,
        tab: TabId,
        op: impl FnOnce(&str, (usize, usize)) -> Option<textops::Edit>,
    ) -> bool {
        let Some(editor) = self.documents.get_mut(&tab) else {
            return false;
        };
        if editor.is_read_only() {
            self.status = "Documento in sola lettura".to_string();
            return false;
        }
        let selection = editor.selection();
        let sel = (selection.anchor.0 as usize, selection.head.0 as usize);
        let Some(edit) = op(editor.text(), sel) else {
            self.status = "Nessuna modifica".to_string();
            return false;
        };
        // I comandi da menu sono passi undo distinti: non si fondono con
        // la digitazione precedente (finestra di 300 ms del buffer).
        editor.break_undo_group();
        editor.set_selection(Selection {
            anchor: ByteOffset(edit.start as u64),
            head: ByteOffset(edit.end as u64),
        });
        if !editor.insert(&edit.text) {
            self.status = "Modifica non applicata".to_string();
            return false;
        }
        editor.set_selection(Selection {
            anchor: ByteOffset(edit.selection.0 as u64),
            head: ByteOffset(edit.selection.1 as u64),
        });
        editor.ensure_cursor_visible();
        let modified = editor.is_modified();
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.model.apply(Command::SetModified { tab, modified });
        if self.outline_visible() {
            self.refresh_outline();
        }
        if self.panels.right_open {
            self.refresh_markdown();
        }
        // Le modifiche via edit_with/find-sostituisci contano come
        // digitazione per la rinomina sincronizzata degli ambienti.
        env_sync::follow(self);
        true
    }

    /// Registra il rilevamento/encoding dopo un'apertura o ricarica dal
    /// disco: BOM UTF-8 presente nel file, altrimenti UTF-8 semplice.
    fn replace_encoding_for_file(
        &mut self,
        tab: TabId,
        detection: Option<oxi_encoding::Detection>,
    ) {
        self.encodings.remove(&tab);
        self.detections.remove(&tab);
        if let Some(detection) = detection {
            if let Some(choice) =
                menu::EncodingChoice::from_detection(detection.label, detection.bom.is_some())
            {
                self.encodings.insert(tab, choice);
            }
            self.detections.insert(tab, detection);
        }
    }

    /// Rilegge da disco il documento della scheda.
    pub(crate) fn reload_tab(&mut self, tab: TabId, path: &Path) {
        if self.sheet_tabs.contains_key(&tab) {
            match sheet_tab::SheetTab::open(path.to_path_buf()) {
                Ok(sheet) => {
                    self.doc_stats.insert(tab, (sheet.rows.len() as u64, 0));
                    self.sheet_tabs.insert(tab, sheet);
                    self.model.apply(Command::SetModified {
                        tab,
                        modified: false,
                    });
                    self.note_external_baseline(tab, path);
                    self.status = format!("Ricaricato {}", path.display());
                }
                Err(error) => self.status = format!("{}: {error}", path.display()),
            }
            return;
        }
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.pdf_tabs.entry(tab) {
            entry.insert(pdf_tab::PdfTab::open(path.to_path_buf()));
            self.note_external_baseline(tab, path);
            self.status = format!("Ricaricato {}", path.display());
            return;
        }
        match open_file_editor(path) {
            Ok((mut editor, detection, read_only)) => {
                self.settings.apply(&mut editor);
                editor.set_keyboard_enabled(self.editor_keyboard);
                editor.set_read_only(read_only);
                if read_only {
                    self.readonly.insert(tab);
                } else {
                    self.readonly.remove(&tab);
                }
                self.replace_encoding_for_file(tab, detection);
                self.doc_stats
                    .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                self.documents.insert(tab, editor);
                self.model.apply(Command::SetModified {
                    tab,
                    modified: false,
                });
                let _ = self.follow_mtimes.remove(&tab);
                if let Ok(meta) = fs::metadata(path) {
                    self.follow_mtimes.insert(
                        tab,
                        (
                            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                            meta.len(),
                        ),
                    );
                }
                self.git_cache.remove(&tab);
                self.refresh_outline();
                self.refresh_markdown();
                self.status = format!("Ricaricato {}", path.display());
            }
            Err(error) => self.status = format!("{}: {error}", path.display()),
        }
    }

    /// Ricarica la scheda mantenendo la selezione (follow file).
    pub(crate) fn reload_tab_preserving(&mut self, tab: TabId, path: &Path) {
        let selection = self.documents.get(&tab).map(Editor::selection);
        self.reload_tab(tab, path);
        if let Some(selection) = selection
            && let Some(editor) = self.documents.get_mut(&tab)
        {
            editor.set_selection(selection);
        }
    }

    /// Il testo della scheda nella codifica con cui va scritto.
    pub(crate) fn encoded(&self, tab: TabId) -> Result<Vec<u8>, String> {
        let text = self
            .documents
            .get(&tab)
            .ok_or_else(|| "scheda chiusa".to_string())?
            .text();
        if let Some(choice) = self.encodings.get(&tab) {
            choice.encode(text).map_err(|error| error.to_string())
        } else if let Some(detection) = self.detections.get(&tab) {
            oxi_encoding::encode_text(text, detection).map_err(|error| error.to_string())
        } else {
            Ok(text.as_bytes().to_vec())
        }
    }

    /// Salvataggio di un documento a pezzi: i pezzi vanno sul disco uno
    /// dopo l'altro (file temporaneo e rinomina atomica, come sempre; la
    /// mappa del file originale resta valida perché il vecchio file non
    /// viene mai riscritto sul posto). Niente formattazione al salvataggio
    /// né cronologia locale: entrambe richiederebbero una copia di gigabyte.
    fn save_piecewise(&mut self, tab: TabId, path: &Path, override_path: Option<&Path>) {
        use std::io::Write;
        let target = save_target(path);
        if self.settings.backup_on_save() && path.exists() {
            let mut backup_os = path.to_path_buf().into_os_string();
            backup_os.push(".bak");
            let backup_path = PathBuf::from(backup_os);
            if let Err(error) = fs::copy(path, &backup_path) {
                let message = format!("Backup non riuscito {}: {error}", backup_path.display());
                self.save_failed(tab, override_path, message);
                return;
            }
        }
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        let permissions = std::fs::metadata(&target)
            .ok()
            .map(|metadata| metadata.permissions());
        let (temp, file) = match create_save_temp(&target) {
            Ok(created) => created,
            Err(error) => {
                let message = format!("Errore salvando {}: {error}", path.display());
                self.save_failed(tab, override_path, message);
                return;
            }
        };
        let result = (|| {
            let mut out = std::io::BufWriter::with_capacity(1024 * 1024, file);
            editor.buffer().write_to(&mut out)?;
            out.flush()?;
            out.into_inner()
                .map_err(std::io::IntoInnerError::into_error)?
                .sync_all()
        })()
        .and_then(|()| match &permissions {
            Some(permissions) => std::fs::set_permissions(&temp, permissions.clone()),
            None => Ok(()),
        })
        .and_then(|()| std::fs::rename(&temp, &target))
        .inspect(|()| oxi_build::temp::sync_parent_dir(&target));
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp);
            let message = format!("Errore salvando {}: {error}", path.display());
            self.save_failed(tab, override_path, message);
            return;
        }
        self.clear_save_failure(tab);
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.mark_saved();
        }
        self.model.apply(Command::SetModified {
            tab,
            modified: false,
        });
        self.note_external_baseline(tab, path);
        self.git_cache.remove(&tab);
        if self.active() == Some(tab) {
            self.ensure_git();
        }
        self.status = format!("Salvato {}", path.display());
        self.settings.push_recent(path);
    }

    /// Salvataggio non riuscito: oltre alla barra di stato (che si svuota
    /// dopo pochi secondi) un avviso che resta finché non si riprova.
    pub(crate) fn save_failed(&mut self, tab: TabId, path: Option<&Path>, message: String) {
        self.status.clone_from(&message);
        let retry = Msg::SaveRetry(tab, path.map(Path::to_path_buf));
        // Nuovo tentativo sulla stessa scheda: l'azione va aggiornata anche
        // a testo uguale (`show_toast` terrebbe quella vecchia).
        self.toast = None;
        show_toast(self, message, Some(retry));
    }

    /// Toglie l'avviso di salvataggio fallito della scheda, ora salvata.
    pub(crate) fn clear_save_failure(&mut self, tab: TabId) {
        if matches!(
            &self.toast,
            Some((_, _, Some(action))) if matches!(**action, Msg::SaveRetry(failed, _) if failed == tab)
        ) {
            self.toast = None;
        }
    }

    pub(crate) fn save_tab(&mut self, tab: TabId) -> bool {
        self.save_tab_impl(tab, None)
    }

    /// Salva la scheda su un percorso esplicito (SaveAs): il modello
    /// aggiorna il percorso solo se il salvataggio è riuscito.
    pub(crate) fn save_tab_to(&mut self, tab: TabId, path: &Path) -> bool {
        self.save_tab_impl(tab, Some(path))
    }

    fn save_tab_impl(&mut self, tab: TabId, override_path: Option<&Path>) -> bool {
        if self.sheet_tabs.contains_key(&tab) {
            let _ = sheet_tab::update(self, tab, sheet_tab::Edit::Save);
            let saved = self
                .sheet_tabs
                .get(&tab)
                .is_some_and(|sheet| !sheet.modified);
            if saved && let Some(path) = self.sheet_tabs.get(&tab).map(|sheet| sheet.path.clone()) {
                self.note_external_baseline(tab, &path);
            }
            return saved;
        }
        if self.pdf_tabs.contains_key(&tab) {
            self.status = "PDF: il visualizzatore è in sola lettura".to_string();
            return false;
        }
        if self.readonly.contains(&tab) {
            self.status = "File in sola lettura: salvataggio rifiutato".to_string();
            return false;
        }
        if let Some(source) = self.odt_sources.get(&tab) {
            self.pending_odt_save = Some(tab);
            self.status = format!(
                "{}: salvataggio consentito solo in Markdown",
                source.display()
            );
            return false;
        }
        if let Some(source) = self.spreadsheet_sources.get(&tab) {
            self.pending_spreadsheet_save = Some(tab);
            self.status = format!("{}: salvataggio consentito solo in CSV", source.display());
            return false;
        }
        let path = match override_path {
            Some(path) => path.to_path_buf(),
            None => {
                let snapshot = self.model.snapshot();
                let Some(path) = snapshot
                    .tabs
                    .iter()
                    .find(|entry| entry.id == tab)
                    .and_then(|entry| entry.path.clone())
                else {
                    self.close_menus();
                    self.status = "Save As non ancora collegato in U3".to_string();
                    return false;
                };
                path
            }
        };
        let ec_props = self.editorconfig_props(tab);
        let Some(editor) = self.documents.get(&tab) else {
            return false;
        };
        // Documento enorme letto a pezzi, UTF-8 senza BOM: scrittura diretta
        // dei pezzi, senza copie del testo in memoria.
        if editor.is_piecewise()
            && !self.encodings.contains_key(&tab)
            && self
                .detections
                .get(&tab)
                .is_none_or(|detection| detection.label == "UTF-8" && detection.bom.is_none())
        {
            self.save_piecewise(tab, &path, override_path);
            return self
                .documents
                .get(&tab)
                .is_some_and(|editor| !editor.is_modified());
        }
        // Formattazione al salvataggio (come `apply_save_formatting`
        // upstream): trim degli spazi finali e newline a fine file,
        // applicate al buffer così disco e documento restano coerenti.
        let formatted = {
            let mut formatted = editor.text().to_string();
            if self.settings.trim_trailing_on_save()
                || ec_props.trim_trailing_whitespace == Some(true)
            {
                let trimmed: Vec<&str> = formatted
                    .split('\n')
                    .map(|line| line.trim_end_matches([' ', '\t']))
                    .collect();
                formatted = trimmed.join("\n");
            }
            if (self.settings.add_newline_eof() || ec_props.insert_final_newline == Some(true))
                && !formatted.is_empty()
                && !formatted.ends_with('\n')
            {
                formatted.push('\n');
            }
            formatted
        };
        let mut fmt_error = None;
        let formatted = if self.fmt_saved_on_save {
            match formatter_language(&editor.highlight_mode(), &path) {
                Some(language) => {
                    let (text, error) = format_saved_text(
                        &self.plugins,
                        &self.fmt_saved_commands,
                        &language,
                        formatted,
                        &path,
                    );
                    fmt_error = error;
                    text
                }
                None => formatted,
            }
        } else {
            formatted
        };
        if formatted != editor.text() {
            // Solo il tratto cambiato, come passo annullabile: ricreare
            // l'editor buttava cronologia undo, piegature e scorrimento.
            let (line, column) = editor.cursor_position();
            let (start, old_end, new_end) = changed_span(editor.text(), &formatted);
            if let Some(editor) = self.documents.get_mut(&tab) {
                editor.replace_as_step(start, old_end, &formatted[start..new_end]);
                let caret = editor.offset_for(line, column);
                editor.set_selection(Selection::caret(caret));
                self.doc_stats
                    .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            }
            // Se la scrittura fallisce il documento è diverso dal disco.
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
        }
        let bytes = match self.encoded(tab) {
            Ok(bytes) => bytes,
            Err(error) => {
                let message = format!("Errore salvando {}: {error}", path.display());
                self.save_failed(tab, override_path, message);
                return false;
            }
        };
        if self.settings.backup_on_save() && path.exists() {
            let mut backup_os = path.clone().into_os_string();
            backup_os.push(".bak");
            let backup_path = PathBuf::from(backup_os);
            if let Err(error) = fs::copy(&path, &backup_path) {
                let message = format!("Backup non riuscito {}: {error}", backup_path.display());
                self.save_failed(tab, override_path, message);
                return false;
            }
        }
        let target = save_target(&path);
        let permissions = std::fs::metadata(&target)
            .ok()
            .map(|metadata| metadata.permissions());
        let result = (|| {
            use std::io::Write as _;
            let (temp, mut file) = create_save_temp(&target)?;
            let written = file
                .write_all(&bytes)
                .and_then(|()| file.sync_all())
                .and_then(|()| match &permissions {
                    // Il rename atomico creerebbe un file con i permessi di
                    // default: conserva quelli del file che sta sostituendo.
                    Some(permissions) => std::fs::set_permissions(&temp, permissions.clone()),
                    None => Ok(()),
                })
                .and_then(|()| std::fs::rename(&temp, &target))
                .inspect(|()| oxi_build::temp::sync_parent_dir(&target));
            if written.is_err() {
                let _ = std::fs::remove_file(&temp);
            }
            written
        })();
        if let Err(error) = result {
            let message = format!("Errore salvando {}: {error}", path.display());
            self.save_failed(tab, override_path, message);
            return false;
        }
        self.clear_save_failure(tab);
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.mark_saved();
        }
        self.model.apply(Command::SetModified {
            tab,
            modified: false,
        });
        self.note_external_baseline(tab, &path);
        // Il diff Git legge il file su disco: dopo il salvataggio la cache
        // della revisione non è più valida.
        self.git_cache.remove(&tab);
        if self.active() == Some(tab) {
            self.ensure_git();
        }
        self.status = if let Some(error) = fmt_error {
            format!("Salvato {} (formatter: {error})", path.display())
        } else {
            format!("Salvato {}", path.display())
        };
        self.settings.push_recent(&path);
        local_history::snapshot(self, &path, &bytes);
        chktex_after_save(self, &path);
        lsp_after_save(self, &path);
        if !self.fmt_saved_on_save
            && self.settings.lsp_format_on_save()
            && active_path(self).is_some_and(|active| same_file_path(&active, &path))
            && lsp_auto_enabled_for(self, &path)
            && lsp_server_for(self, &path).is_some()
            && !self.lsp_running
        {
            let task = start_lsp_format(self);
            self.background.push(task);
        }
        user_languages::after_save(self, &path);
        true
    }

    pub(crate) fn undo_active(&mut self, redo: bool) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get_mut(&tab) else {
            return;
        };
        let changed = if redo { editor.redo() } else { editor.undo() };
        if changed {
            // Tornare (o rifare) fino allo stato salvato toglie il
            // modificato: niente più stellina a contenuto salvato.
            let modified = editor.is_modified();
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified { tab, modified });
        } else {
            self.status = if redo {
                "Niente da ripristinare".to_string()
            } else {
                "Niente da annullare".to_string()
            };
        }
        self.close_menus();
    }

    pub(crate) fn close_menus(&mut self) {
        if self.open_top.is_some() || self.popup.is_some() {
            self.set_editor_keyboard(true);
        }
        self.popup = None;
        self.popup_menu = None;
        self.context_menu = None;
        self.tab_context = None;
        self.bar_hover = None;
        self.open_top = None;
        self.open_path.clear();
        self.menu_hover = None;
        self.menu_scroll.clear();
        self.menu_hover_switch = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_span_is_minimal_and_on_char_boundaries() {
        assert_eq!(changed_span("abc", "abc\n"), (3, 3, 4));
        assert_eq!(changed_span("a  \nb", "a\nb"), (1, 3, 1));
        assert_eq!(changed_span("aaa", "aa"), (2, 3, 2));
        assert_eq!(changed_span("", "x"), (0, 0, 1));
        // «è» (C3 A8) e «é» (C3 A9) condividono il primo byte; «è» e «Ψ»
        // (CE A8) l'ultimo.
        assert_eq!(changed_span("xèy", "xéy"), (1, 3, 3));
        assert_eq!(changed_span("xèy", "xΨy"), (1, 3, 3));
    }
}
