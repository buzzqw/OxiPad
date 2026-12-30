//! Suggerimenti, diagnostica, parentesi e completamento.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// Documento enorme (mappato): niente copia integrale né tokenizzazione
/// sincrona all'apertura — l'indice LaTeX è un aiuto, non il documento;
/// l'outline ripiega sui preset.
const LATEX_INDEX_MAX_BYTES: usize = 64 * 1024 * 1024;

impl State {
    /// Calltip TeXstudio-like: firma del comando LaTeX sotto il cursore
    /// (da CWL o dizionario API) nella status bar, solo quando cambia.
    pub(crate) fn update_calltip(&mut self) {
        let Some(tab) = self.active() else { return };
        let doc_path = active_path(self);
        let Some(model) = self.ensure_cwl_model(doc_path.as_deref()) else {
            return;
        };
        // Niente clone dell'intero documento a ogni movimento: solo
        // la riga corrente, con borrow scoped dell'editor.
        let command = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            if editor.highlight_mode() != HighlightMode::Latex {
                return;
            }
            let caret = (editor.selection().head.0 as usize).min(editor.len_bytes());
            let line_start = editor.line_start_at(caret);
            let line = editor.read_range(line_start, caret);
            match completion::detect_context(&line) {
                Some(detected) => match &detected.detected {
                    completion::Detected::Brace { command }
                    | completion::Detected::Options { command } => Some(format!("\\{command}")),
                    completion::Detected::Word => {
                        let prefix = &detected.prefix;
                        (prefix.starts_with('\\') && prefix.len() > 1).then(|| prefix.clone())
                    }
                    _ => None,
                },
                None => None,
            }
        };
        let Some(command) = command else {
            return;
        };
        let tip = model
            .command(&command)
            .map(|entry| {
                if entry.description.is_empty() {
                    entry.signature.clone()
                } else {
                    format!("{} — {}", entry.signature, entry.description)
                }
            })
            .or_else(|| {
                completion_data::API_TERMS
                    .iter()
                    .find(|(name, _)| *name == "latex")
                    .and_then(|(_, terms)| terms.iter().find(|term| term.starts_with(&command)))
                    .map(|term| {
                        let (_, doc) = term.split_once('\n').unwrap_or((term, ""));
                        let name = term
                            .split('\n')
                            .next()
                            .unwrap_or(term)
                            .rsplit_once('?')
                            .map_or(term.split('\n').next().unwrap_or(term), |(n, _)| n);
                        if doc.trim().is_empty() {
                            name.to_string()
                        } else {
                            format!("{name} — {}", doc.trim())
                        }
                    })
            });
        if let Some(tip) = tip
            && tip != self.calltip_text
        {
            self.calltip_text = tip.clone();
            self.status = tip;
        }
    }

    /// Diagnostiche inline per il documento attivo: riferimenti/citazioni
    /// non definiti, label duplicate (dall'indice) ed errori ortografici
    /// hunspell, come il checker di TeXstudio.
    pub(crate) fn update_editor_diagnostics(&mut self) {
        let Some(tab) = self.active() else { return };
        let active_path = active_path(self);
        // Un `canonicalize` per file distinto e uno per il documento attivo:
        // prima erano due chiamate di sistema per ogni riferimento/citazione
        // del progetto a ogni aggiornamento.
        let active_canonical = active_path
            .as_ref()
            .and_then(|path| path.canonicalize().ok());
        let canonical: std::cell::RefCell<HashMap<PathBuf, Option<PathBuf>>> =
            std::cell::RefCell::new(HashMap::new());
        let same_file = |file: &Option<PathBuf>| match (file, &active_canonical) {
            (Some(path), Some(active)) => {
                canonical
                    .borrow_mut()
                    .entry(path.clone())
                    .or_insert_with(|| path.canonicalize().ok())
                    .as_ref()
                    == Some(active)
            }
            _ => false,
        };
        let mut diags: Vec<oxi_editor::Diagnostic> = Vec::new();
        // L'ortografia vale per la prosa: nei file di codice gli
        // identificatori non devono diventare squiggle rossi.
        let code_document = self
            .documents
            .get(&tab)
            .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)));
        let spell_enabled = self.settings.spell_check() && !code_document;
        if active_path.is_some()
            && self
                .documents
                .get(&tab)
                .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex)
            && let Some(index) = self.completion_latex_index(tab)
        {
            for item in &index.undefined {
                if same_file(&item.file) {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start_byte as u64,
                        end: item.end_byte as u64,
                        kind: oxi_editor::DiagKind::Error,
                    });
                }
            }
            for item in &index.duplicates {
                if same_file(&item.file) {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start_byte as u64,
                        end: item.end_byte as u64,
                        kind: oxi_editor::DiagKind::Warning,
                    });
                }
            }
            for item in &index.citation_occurrences {
                if !index.bibtex_keys.contains(&item.key) && same_file(&item.file) {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start_byte as u64,
                        end: item.end_byte as u64,
                        kind: oxi_editor::DiagKind::Warning,
                    });
                }
            }
            for item in &index.check_diagnostics {
                if same_file(&item.file) && item.end_byte > item.start_byte {
                    diags.push(oxi_editor::Diagnostic {
                        start: item.start_byte as u64,
                        end: item.end_byte as u64,
                        kind: if item.error {
                            oxi_editor::DiagKind::Error
                        } else {
                            oxi_editor::DiagKind::Warning
                        },
                    });
                }
            }
        }
        if spell_enabled {
            // Scansione throttled (700 ms) e a passaggio singolo:
            // prima era un `find` sull'intero testo per ogni parola
            // hunspell a ogni refresh (O(parole x documento)).
            let due = self
                .spell_last_run
                .is_none_or(|last| last.elapsed() >= Duration::from_millis(700));
            if due {
                self.spell_last_run = Some(Instant::now());
                let wanted: std::collections::HashSet<&str> =
                    self.spell_words.iter().map(String::as_str).collect();
                let mut scanned: Vec<oxi_editor::Diagnostic> = Vec::new();
                if !wanted.is_empty()
                    && let Some(editor) = self.documents.get(&tab)
                {
                    // Tetto alto solo contro input patologici: un limite
                    // basso lasciava senza sottolineatura la coda dei
                    // documenti lunghi (es. manuali con molti nomi propri).
                    const MAX_SPELL_DIAGNOSTICS: usize = 20_000;
                    scanned.extend(
                        spell::words(editor.text())
                            .into_iter()
                            .filter(|word| wanted.contains(word.text.as_str()))
                            .take(MAX_SPELL_DIAGNOSTICS)
                            .map(|word| oxi_editor::Diagnostic {
                                start: word.start as u64,
                                end: word.end as u64,
                                kind: oxi_editor::DiagKind::Spell,
                            }),
                    );
                }
                self.spell_diags = scanned;
            }
            diags.extend(self.spell_diags.iter().copied());
        } else {
            self.spell_diags.clear();
        }
        // Diagnostiche build/LSP del file attivo come squiggle: ancorate
        // per (riga, colonna) e ricalcolate sul testo corrente a ogni
        // update, quindi non derivano dopo le modifiche.
        if !self.build_diagnostics.is_empty()
            && let Some(editor) = self.documents.get(&tab)
        {
            // Prima copiava l'intero testo (3 MB su OBSS) a ogni refresh,
            // anche senza diagnostiche.
            let text = editor.text();
            for diag in &self.build_diagnostics {
                let (Some(line), Some(file)) = (diag.line, &diag.file) else {
                    continue;
                };
                if !same_file(&Some(PathBuf::from(file))) {
                    continue;
                }
                let column = diag.column.unwrap_or(1);
                let start = editor
                    .offset_for_char(
                        (line.saturating_sub(1)) as u64,
                        column.saturating_sub(1) as u64,
                    )
                    .0 as usize;
                if start > text.len() || !text.is_char_boundary(start) {
                    continue;
                }
                let mut end = start;
                for ch in text[start..].chars() {
                    if ch.is_alphanumeric() || ch == '_' {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end == start {
                    end = ceil_boundary(text, start + 1);
                }
                let kind = if diag.severity.eq_ignore_ascii_case("error") {
                    oxi_editor::DiagKind::Error
                } else if diag.severity.eq_ignore_ascii_case("warning") {
                    oxi_editor::DiagKind::Warning
                } else {
                    oxi_editor::DiagKind::Info
                };
                let candidate = oxi_editor::Diagnostic {
                    start: start as u64,
                    end: end as u64,
                    kind,
                };
                if !diags.contains(&candidate) {
                    diags.push(candidate);
                }
            }
        }
        diags.extend(lt_grammar(lt_panel::current(self, tab)));
        let notes: Vec<(u64, String, oxi_editor::DiagKind)> = self
            .build_diagnostics
            .iter()
            .filter_map(|diag| {
                let line = diag.line?;
                let file = diag.file.as_ref()?;
                if !same_file(&Some(PathBuf::from(file))) {
                    return None;
                }
                let message: String = diag.message.chars().take(90).collect();
                if message.trim().is_empty() {
                    return None;
                }
                let kind = if diag.severity.eq_ignore_ascii_case("error") {
                    oxi_editor::DiagKind::Error
                } else if diag.severity.eq_ignore_ascii_case("warning") {
                    oxi_editor::DiagKind::Warning
                } else {
                    oxi_editor::DiagKind::Info
                };
                Some((line.saturating_sub(1) as u64, message, kind))
            })
            .collect();
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_diagnostics(diags);
            editor.set_diagnostic_notes(notes);
        }
    }

    /// Programma il ricontrollo ortografico dopo una modifica (debounce).
    /// La generazione invalida i timer precedenti; nessuna chiamata se la
    /// revisione non è cambiata o il controllo è disattivo.
    pub(crate) fn schedule_spell_refresh(&mut self) -> Task<Msg> {
        if !self.settings.spell_check() {
            self.spell_checked_revision = None;
            return Task::none();
        }
        let Some(tab) = self.active() else {
            return Task::none();
        };
        if self
            .documents
            .get(&tab)
            .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
        {
            self.spell_checked_revision = None;
            return Task::none();
        }
        let Some(revision) = self.documents.get(&tab).map(Editor::revision) else {
            return Task::none();
        };
        if self.spell_checked_revision == Some((tab, revision)) {
            return Task::none();
        }
        self.spell_checked_revision = Some((tab, revision));
        self.spell_edit_generation = self.spell_edit_generation.wrapping_add(1);
        let generation = self.spell_edit_generation;
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                generation
            },
            Msg::SpellRefresh,
        )
    }

    /// Evidenzia la coppia (parentesi/ambiente) sotto il cursore.
    pub(crate) fn update_bracket_match(&mut self) {
        let Some(tab) = self.active() else { return };
        let smart = self.settings.smart_highlight();
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.update_word_highlights(smart);
        }
        let ranges = {
            let Some(editor) = self.documents.get(&tab) else {
                return;
            };
            let head = editor.selection().head.0 as usize;
            // Prima basta la piccola finestra ±40 byte: `pair_window` guarda
            // solo ±32 byte attorno al cursore e se lì non c'è una parentesi
            // o un ambiente `find_matching_pair` non può trovare nulla. Solo
            // quando serve si legge la finestra da 1 MB (su un documento a
            // pezzi sono 2 MB di copia per ogni movimento del cursore).
            let (small_base, small_text) = editor.text_near(head, 40);
            let small_caret = head.saturating_sub(small_base).min(small_text.len());
            let window = pair_window(&small_text, small_caret);
            let near_pair = window
                .bytes()
                .any(|b| matches!(b, b'{' | b'}' | b'[' | b']' | b'(' | b')'))
                || window.contains("\\begin{")
                || window.contains("\\end{");
            if near_pair {
                let (base, text) = editor.text_near(head, 1024 * 1024);
                let caret = head.saturating_sub(base).min(text.len());
                oxi_editor::find_matching_pair(&text, caret)
                    .map(|pair| {
                        pair.iter()
                            .map(|(start, stop)| ((base + start) as u64, (base + stop) as u64))
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            editor.set_match_highlights(ranges);
        }
    }

    /// Popola il checker riferimenti LaTeX (non definiti, duplicati,
    /// inutilizzati) dall'indice di progetto corrente.
    pub(crate) fn open_refcheck(&mut self) {
        let mut items: Vec<(String, String, Option<PathBuf>, u64)> = Vec::new();
        if let Some(tab) = self.active()
            && let Some(index) = self.completion_latex_index(tab)
        {
            for item in &index.undefined {
                items.push((
                    "Non definito".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
            for item in &index.citation_occurrences {
                if !index.bibtex_keys.contains(&item.key) {
                    items.push((
                        "Citazione non definita".to_string(),
                        item.key.clone(),
                        item.file.clone(),
                        item.line as u64,
                    ));
                }
            }
            for item in &index.duplicates {
                items.push((
                    "Label duplicata".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
            for item in &index.unused {
                items.push((
                    "Label inutilizzata".to_string(),
                    item.key.clone(),
                    item.file.clone(),
                    item.line as u64,
                ));
            }
        }
        self.refcheck_items = items;
        self.refcheck_open = true;
        ensure_dock_layout(self);
        self.panels.activate_panel(refcheck_panel::PANEL);
        if self.panels.bottom_height < 200 {
            self.panels.bottom_height = 200;
        }
    }

    /// Registra l'uso di un candidato accettato (ranking upstream).
    pub(crate) fn track_candidate_usage(&mut self, candidate: &completion::Candidate) {
        match &self.completion_detected {
            Some(completion::Detected::Environment { .. }) => {
                self.settings.track_env_usage(&candidate.label);
            }
            Some(detected) => {
                if let Some(category) = completion::usage_category(detected) {
                    let value = if category == "cmd" {
                        completion::usage_command(&candidate.label).to_string()
                    } else {
                        candidate
                            .label
                            .split("  [")
                            .next()
                            .unwrap_or(&candidate.label)
                            .trim()
                            .to_string()
                    };
                    self.settings.track_completion_usage(category, &value);
                }
            }
            None => {}
        }
    }

    /// Attiva i tabstop di uno snippet appena inserito.
    pub(crate) fn activate_snippet_stops(
        &mut self,
        candidate: &completion::Candidate,
        insert_start: usize,
    ) {
        if candidate.tabstops.is_empty() {
            self.snippet_stops.clear();
            self.snippet_stop_index = 0;
            return;
        }
        self.snippet_stops = candidate
            .tabstops
            .iter()
            .map(|(at, len)| (insert_start + at, *len))
            .collect();
        self.snippet_stop_index = 0;
    }

    /// Seleziona il tabstop corrente (dopo Tab o all'inserimento).
    pub(crate) fn select_snippet_stop(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(&(start, len)) = self.snippet_stops.get(self.snippet_stop_index) else {
            return;
        };
        if let Some(editor) = self.documents.get_mut(&tab) {
            let total = editor.len_bytes();
            let start = start.min(total);
            let end = (start + len).min(total);
            editor.set_selection(Selection {
                anchor: ByteOffset(start as u64),
                head: ByteOffset(end as u64),
            });
        }
    }

    /// Chiude il popup di completamento locale; con `suppress` ricorda il
    /// prefisso corrente così il popup resta chiuso finché si digita lo
    /// stesso token (dismissal upstream).
    pub(crate) fn close_local_completion(&mut self, suppress: bool) {
        if suppress
            && self.completion_open
            && let Some(tab) = self.active()
            && let Some(editor) = self.documents.get(&tab)
        {
            let text = editor.text();
            let caret = (editor.selection().head.0 as usize).min(text.len());
            let line_start = text[..caret].rfind('\n').map_or(0, |nl| nl + 1);
            if let Some(detected) = completion::detect_context(&text[line_start..caret]) {
                self.completion_suppressed_prefix = detected.prefix;
            }
        }
        self.completion_open = false;
        self.completion_items.clear();
        self.completion_selected = 0;
    }

    /// Carica pigramente il modello CWL (builtin + utente + configurate +
    /// progetto) al primo contesto LaTeX, come upstream.
    pub(crate) fn ensure_cwl_model(
        &mut self,
        doc_path: Option<&Path>,
    ) -> Option<Arc<oxi_cwl::CwlModel>> {
        let root = doc_path.map(|path| {
            let meta = fs::metadata(path).ok();
            let stamp = (
                meta.as_ref().and_then(|m| m.modified().ok()),
                meta.map_or(0, |m| m.len()),
            );
            let project = match &self.project_root_cache {
                Some((cached, modified, len, root))
                    if cached == path && (*modified, *len) == stamp =>
                {
                    root.clone()
                }
                _ => {
                    let root = resolve_project_root(path, None);
                    self.project_root_cache =
                        Some((path.to_path_buf(), stamp.0, stamp.1, root.clone()));
                    root
                }
            };
            project
                .parent()
                .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
        });
        if self.cwl_model.is_some() && self.cwl_model_root == root {
            return self.cwl_model.clone();
        }
        let mut dirs: Vec<PathBuf> = vec![paths::config_dir().join("cwl")];
        dirs.extend(
            self.settings
                .cwl_directories()
                .into_iter()
                .map(PathBuf::from),
        );
        if let Some(root) = &root {
            dirs.push(root.clone());
            dirs.push(root.join(".cwl"));
            dirs.push(root.join("cwl"));
        }
        let model = Arc::new(oxi_cwl::load_model(&dirs));
        self.cwl_model = Some(model.clone());
        self.cwl_model_root = root;
        Some(model)
    }

    /// Indice LaTeX per il completamento, con cache per tab/revisione e
    /// throttle di 400 ms tra una ricostruzione e l'altra.
    pub(crate) fn completion_latex_index(&mut self, tab: TabId) -> Option<Arc<LatexIndex>> {
        self.completion_latex_index_inner(tab, false)
    }

    /// Come sopra, ma `force` ignora il gate temporale di 400 ms
    /// (l'outline è già debounced a monte dai PanelsRefresh).
    pub(crate) fn completion_latex_index_fresh(&mut self, tab: TabId) -> Option<Arc<LatexIndex>> {
        self.completion_latex_index_inner(tab, true)
    }

    pub(crate) fn completion_latex_index_inner(
        &mut self,
        tab: TabId,
        force: bool,
    ) -> Option<Arc<LatexIndex>> {
        if self
            .documents
            .get(&tab)
            .is_some_and(|editor| editor.len_bytes() > LATEX_INDEX_MAX_BYTES)
        {
            return None;
        }
        let revision = self.documents.get(&tab)?.revision();
        if let Some((job_tab, job_revision, receiver)) = &self.latex_index_job {
            match receiver.try_recv() {
                Ok((index, cost)) => {
                    let (job_tab, job_revision) = (*job_tab, *job_revision);
                    self.latex_index_job = None;
                    self.latex_index_cost = cost;
                    // La struttura può averne già costruito uno più nuovo.
                    let newer = matches!(
                        &self.completion_latex_cache,
                        Some((cached, at, ..)) if *cached == job_tab && *at > job_revision
                    );
                    if !newer {
                        self.completion_latex_cache =
                            Some((job_tab, job_revision, Instant::now(), index));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.latex_index_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((cached_tab, cached_revision, built_at, index)) = &self.completion_latex_cache
            && *cached_tab == tab
            && (*cached_revision == revision || !force)
        {
            let index = Arc::clone(index);
            // Indice vecchio mentre si scrive: si ricostruisce in
            // sottofondo al più ogni 400 ms, e meno spesso se costa molto
            // (documenti grandi, macchine lente): non oltre ~5% di un core. Prima la ricostruzione (testo
            // intero, file inclusi) fermava l'interfaccia ogni 400 ms:
            // picchi di 120 ms per tasto su OBSSv2.tex.
            if *cached_revision != revision
                && self.latex_index_job.is_none()
                && built_at.elapsed()
                    >= (self.latex_index_cost * 20)
                        .clamp(Duration::from_millis(400), Duration::from_secs(3))
                && let Some((path, text)) = self.active_latex_text()
            {
                // Anche la risoluzione dei file del progetto (letture dal
                // disco, 12-18 ms per tasto ogni 400 ms) va in sottofondo.
                let (sender, receiver) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let started = Instant::now();
                    let files = super::state_latex::latex_source_files(path.as_deref(), &text);
                    let index = Arc::new(build_latex_index(path, text, files));
                    let _ = sender.send((index, started.elapsed()));
                });
                self.latex_index_job = Some((tab, revision, receiver));
            }
            return Some(index);
        }
        let (path, text, files) = self.active_latex_sources()?;
        let index = Arc::new(build_latex_index(path, text, files));
        self.completion_latex_cache = Some((tab, revision, Instant::now(), index.clone()));
        Some(index)
    }

    /// Costruzione in sottofondo dell'indice LaTeX del documento attivo, se
    /// quello in cache è vecchio e il documento è abbastanza grande da far
    /// sentire l'attesa.
    pub(crate) fn latex_index_task(&self, generation: u64) -> Option<Task<Msg>> {
        const BACKGROUND_BYTES: usize = 256 * 1024;
        let tab = self.active()?;
        let editor = self.documents.get(&tab)?;
        let revision = editor.revision();
        let stale = matches!(
            &self.completion_latex_cache,
            Some((cached, at, ..)) if *cached == tab && *at != revision
        );
        if !stale
            || editor.highlight_mode() != HighlightMode::Latex
            || !(BACKGROUND_BYTES..=LATEX_INDEX_MAX_BYTES).contains(&editor.len_bytes())
        {
            return None;
        }
        let (path, text) = self.active_latex_text()?;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let files = super::state_latex::latex_source_files(path.as_deref(), &text);
                    Arc::new(build_latex_index(path, text, files))
                })
                .await
            },
            move |built| Msg::LatexIndexBuilt(tab, revision, generation, built.ok()),
        ))
    }

    /// Prepara in sottofondo gli indici del completamento della scheda
    /// attiva, al primo clic o spostamento del cursore: costruirli al primo
    /// tasto lo fermava 60 ms su un documento da 2,5 MB. Chi legge soltanto
    /// non li paga; chi scrive prima che siano pronti li costruisce subito.
    pub(crate) fn warm_completion(&mut self) {
        const WORTH_BYTES: usize = 256 * 1024;
        if self.word_index_job.is_some() || !self.settings.autocomplete_enabled() {
            return;
        }
        let Some(tab) = self.active() else { return };
        if self.completion_word_index.contains_key(&tab) {
            return;
        }
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        if editor.is_piecewise() || editor.is_read_only() || editor.len_bytes() < WORTH_BYTES {
            return;
        }
        let text = editor.text().to_string();
        let revision = editor.revision();
        // Gli indici delle schede chiuse non servono più.
        self.completion_word_index
            .retain(|tab, _| self.documents.contains_key(tab));
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(completion::WordIndex::detached(&text));
        });
        self.word_index_job = Some((tab, receiver));
        // L'indice LaTeX, se non c'è ancora per questa scheda.
        let cached = matches!(&self.completion_latex_cache, Some((cached, ..)) if *cached == tab);
        if !cached
            && self.latex_index_job.is_none()
            && let Some((path, text)) = self.active_latex_text()
            && text.len() <= LATEX_INDEX_MAX_BYTES
        {
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let started = Instant::now();
                let files = super::state_latex::latex_source_files(path.as_deref(), &text);
                let index = Arc::new(build_latex_index(path, text, files));
                let _ = sender.send((index, started.elapsed()));
            });
            self.latex_index_job = Some((tab, revision, receiver));
        }
    }

    /// Indice delle parole della scheda, portato alla revisione attuale.
    pub(crate) fn completion_word_index(
        &mut self,
        tab: TabId,
    ) -> Option<&mut completion::WordIndex> {
        let editor = self.documents.get(&tab)?;
        // Documento enorme letto a pezzi: niente indice delle parole
        // (sarebbe una copia e una scansione di tutto il testo).
        if editor.is_piecewise() {
            return None;
        }
        if self
            .word_index_job
            .as_ref()
            .is_some_and(|(job, _)| *job == tab)
            && let Some((_, receiver)) = self.word_index_job.take()
            && let Ok(index) = receiver.try_recv()
        {
            self.completion_word_index.entry(tab).or_insert(index);
        }
        let index = self.completion_word_index.entry(tab).or_default();
        let unchanged = index
            .revision()
            .and_then(|revision| editor.unchanged_prefix_since(revision))
            .unwrap_or(0);
        index.update_from(editor.text(), editor.revision(), unchanged);
        Some(index)
    }

    pub(crate) fn completion_document_words(&mut self, tab: TabId) -> Arc<Vec<String>> {
        self.completion_word_index(tab)
            .map_or_else(|| Arc::new(Vec::new()), completion::WordIndex::words)
    }

    pub(crate) fn completion_all_words(&mut self) -> Vec<String> {
        if !self.settings.autocomplete_flag("cross_tab") {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let tabs: Vec<TabId> = self.model.snapshot().tabs.iter().map(|t| t.id).collect();
        for tab in tabs {
            for word in self.completion_document_words(tab).iter() {
                if seen.insert(word.clone()) {
                    out.push(word.clone());
                }
            }
        }
        out
    }

    /// Ricalcola il popup locale dal contesto corrente. `force` è il
    /// Ctrl+Spazio esplicito (soglia azzerata, suppression ignorata).
    /// Argomenti già usati con `\\command{` nel documento (vedi
    /// [`completion_match::argument_history`]), con cache.
    pub(crate) fn argument_history(
        &mut self,
        tab: TabId,
        command: &str,
    ) -> Arc<completion_match::ArgumentModel> {
        let Some(editor) = self.documents.get(&tab) else {
            return Arc::default();
        };
        let revision = editor.revision();
        if let Some((cached_tab, cached_command, cached_revision, at, values)) =
            &self.argument_history_cache
            && *cached_tab == tab
            && cached_command == command
            && (*cached_revision == revision || at.elapsed() < Duration::from_millis(1_500))
        {
            return values.clone();
        }
        let values = Arc::new(completion_match::argument_model(
            editor.text(),
            command,
            300,
        ));
        self.argument_history_cache = Some((
            tab,
            command.to_string(),
            revision,
            Instant::now(),
            values.clone(),
        ));
        values
    }

    pub(crate) fn refresh_local_completion(&mut self, force: bool) {
        if !self.settings.autocomplete_enabled() {
            self.close_local_completion(false);
            return;
        }
        let Some(tab) = self.active() else {
            self.close_local_completion(false);
            return;
        };
        let (caret, mode, read_only) = {
            let Some(editor) = self.documents.get(&tab) else {
                self.close_local_completion(false);
                return;
            };
            (
                (editor.selection().head.0 as usize).min(editor.len_bytes()),
                editor.highlight_mode(),
                // Documento enorme letto a pezzi: completamento locale
                // spento come struttura e indice oltre i 64 MB.
                editor.is_read_only() || editor.is_piecewise(),
            )
        };
        if read_only {
            self.close_local_completion(false);
            return;
        }
        let is_latex = mode == HighlightMode::Latex;
        let user_constructs = is_latex && self.settings.latex_user_constructs();
        // Input indipendenti dal testo: prima (chiamate &mut self),
        // poi il borrow scoped dell'editor per i dati testuali —
        // niente clone dell'intero documento a ogni tasto.
        let doc_words = self.completion_document_words(tab);
        let all_words = self.completion_all_words();
        let latex_index = if is_latex {
            self.completion_latex_index(tab)
        } else {
            None
        };
        let packages: Vec<&str> = latex_index
            .as_ref()
            .map(|index| index.packages.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let doc_path = active_path(self);
        let cwl = if is_latex {
            self.ensure_cwl_model(doc_path.as_deref())
        } else {
            None
        };
        // Inizio del corpo del documento, per sapere se il cursore è nel
        // preambolo (vedi `document_begin_cache`).
        let document_begin = if is_latex {
            const MARK: &str = "\\begin{document}";
            let text = self.documents.get(&tab).map_or("", |editor| editor.text());
            match self.document_begin_cache {
                // Ancora lì: verifica in tempo costante.
                Some((cached_tab, Some(at), _))
                    if cached_tab == tab && text.get(at..at + MARK.len()) == Some(MARK) =>
                {
                    Some(at)
                }
                // Nessun `\\begin{document}` (capitolo incluso): si riprova
                // al più ogni 2 s.
                Some((cached_tab, None, checked))
                    if cached_tab == tab && checked.elapsed() < Duration::from_secs(2) =>
                {
                    None
                }
                _ => {
                    let found = text.find(MARK);
                    self.document_begin_cache = Some((tab, found, Instant::now()));
                    found
                }
            }
        } else {
            None
        };
        let (
            blocked,
            detected,
            file_candidates,
            option_candidates,
            open_environments,
            line_start,
            mut latex_context,
        ) = {
            let Some(editor) = self.documents.get(&tab) else {
                self.close_local_completion(false);
                return;
            };
            let text = editor.text();
            // Commento/verbatim e ambienti aperti: una sola passata,
            // ripresa dall'ultimo punto di controllo valido.
            let (blocked, open_environments) = if is_latex {
                self.prefix_scan.scan(editor, caret)
            } else {
                (false, Vec::new())
            };
            let line_start = text[..caret].rfind('\n').map_or(0, |nl| nl + 1);
            let detected = completion::detect_context(&text[line_start..caret]);
            let file_candidates = detected
                .as_ref()
                .map(|detected| completion_file_candidates(detected, doc_path.as_deref()))
                .unwrap_or_default();
            let option_candidates = detected
                .as_ref()
                .map(|detected| {
                    completion_option_candidates(
                        detected,
                        &packages,
                        cwl.as_deref(),
                        doc_path.as_deref(),
                        &text[caret..],
                    )
                })
                .unwrap_or_default();

            let mut latex_context = completion::LatexContext::default();
            if is_latex && let Some(found) = &detected {
                // Inizio del comando che si sta scrivendo (o di cui si
                // scrive l'argomento): ciò che viene prima decide.
                let replace_at = line_start + found.replace_start_in_line;
                let head = &text[line_start..replace_at];
                let command = match &found.detected {
                    completion::Detected::Brace { command } => Some(command.as_str()),
                    completion::Detected::Environment { is_end: false } => Some("begin"),
                    completion::Detected::Environment { is_end: true } => Some("end"),
                    _ => None,
                };
                let command_start = command
                    .and_then(|command| head.rfind(&format!("\\{command}")))
                    .map_or(replace_at, |at| line_start + at);
                latex_context.previous_command =
                    completion_match::command_before(text, command_start);
                if let Some(command) = command {
                    latex_context.argument_steps =
                        completion_match::steps_before(text, command_start, command);
                }
            }
            if is_latex {
                // Senza `\\begin{document}` (capitolo incluso) è corpo.
                latex_context.in_preamble = document_begin.is_some_and(|at| caret <= at);
                latex_context.in_math = completion_match::math_mode_at(text, caret);
                if let Some(completion::DetectedContext {
                    detected: completion::Detected::Brace { command },
                    replace_start_in_line,
                    ..
                }) = &detected
                {
                    let line = &text[line_start..caret];
                    if command == "label" {
                        latex_context.label_proposals = completion_match::label_proposals(
                            &text[..caret],
                            open_environments.first().map(String::as_str),
                        );
                    } else {
                        let head = &line[..*replace_start_in_line];
                        let before_command = head
                            .rfind(&format!("\\{command}"))
                            .map_or(head, |at| &head[..at]);
                        latex_context.ref_kind =
                            completion_match::wanted_label_kind(command, before_command);
                    }
                }
            }
            (
                blocked,
                detected,
                file_candidates,
                option_candidates,
                open_environments,
                line_start,
                latex_context,
            )
        };
        if let Some(completion::Detected::Brace { command }) =
            detected.as_ref().map(|detected| &detected.detected)
            && is_latex
            && completion::usage_category(&completion::Detected::Brace {
                command: command.clone(),
            }) == Some("cmd")
            && !matches!(command.as_str(), "label" | "index" | "begin" | "end")
        {
            latex_context.arguments = self.argument_history(tab, command);
        }
        // `\\begin{`/`\\end{`: ambienti per numero di usi nel documento, e
        // per `\\end{` l'ambiente aperto più interno per primo.
        let environment_end = match detected.as_ref().map(|detected| &detected.detected) {
            Some(completion::Detected::Environment { is_end }) => Some(*is_end),
            Some(completion::Detected::Brace { command }) if command == "begin" => Some(false),
            Some(completion::Detected::Brace { command }) if command == "end" => Some(true),
            _ => None,
        };
        if is_latex && let Some(is_end) = environment_end {
            latex_context.arguments = self.argument_history(tab, "begin");
            if is_end {
                latex_context.innermost_environment = open_environments.first().cloned();
            }
        }
        if let Some(completion::Detected::Brace { command }) =
            detected.as_ref().map(|detected| &detected.detected)
            && completion::usage_category(&completion::Detected::Brace {
                command: command.clone(),
            }) == Some("label")
            && let Some(index) = latex_index.as_deref()
        {
            // Righe delle etichette del file corrente: le vicine prima.
            latex_context.caret_line = self
                .documents
                .get(&tab)
                .map_or(0, |editor| editor.cursor_position().0 as usize);
            for item in &index.definitions {
                if item.kind == "label"
                    && (item.file.is_none() || item.file.as_deref() == doc_path.as_deref())
                {
                    latex_context
                        .label_lines
                        .insert(item.key.clone(), item.line);
                }
            }
        }
        if blocked {
            self.close_local_completion(false);
            return;
        }
        let Some(detected) = detected else {
            self.close_local_completion(false);
            return;
        };
        // Suppression da Esc: resta chiusa finché il prefisso continua
        // il token soppresso; un token nuovo la azzera.
        if !force && !self.completion_suppressed_prefix.is_empty() {
            if detected
                .prefix
                .starts_with(&self.completion_suppressed_prefix)
                && detected.prefix.len() >= self.completion_suppressed_prefix.len()
            {
                self.close_local_completion(false);
                return;
            }
            self.completion_suppressed_prefix.clear();
        }
        let threshold = if matches!(detected.detected, completion::Detected::Word) {
            self.settings.autocomplete_threshold().max(0) as usize
        } else {
            0
        };
        let language = completion_language_key(mode);
        let api_terms: &[&str] = completion_data::API_TERMS
            .iter()
            .chain(completion_code::API_TERMS.iter())
            .find(|(name, _)| *name == language)
            .map_or(&[], |(_, terms)| terms);
        let usage_map = self.settings.completion_usage_map();
        let env_usage_map = self.settings.env_usage_map();
        // Variabili snippet dal documento attivo (nomi classici + stile TM).
        let mut snippet_vars: std::collections::HashMap<&'static str, String> =
            std::collections::HashMap::new();
        if let Some(path) = active_path(self) {
            let filename = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let stem = path
                .file_stem()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let full = path.to_string_lossy().into_owned();
            let dir = path
                .parent()
                .map_or_else(String::new, |dir| dir.to_string_lossy().into_owned());
            let ext = path
                .extension()
                .map_or_else(String::new, |ext| ext.to_string_lossy().into_owned());
            for (key, value) in [
                ("FILENAME", &filename),
                ("TM_FILENAME", &filename),
                ("TM_FILENAME_BASE", &stem),
                ("FILEPATH", &full),
                ("TM_FILEPATH", &full),
                ("DIRNAME", &dir),
                ("TM_DIRNAME", &dir),
                ("EXT", &ext),
                ("TM_FILE_EXTENSION", &ext),
            ] {
                snippet_vars.insert(key, value.clone());
            }
        }
        let now = chrono::Local::now();
        snippet_vars.insert("DATE", now.format("%Y-%m-%d").to_string());
        snippet_vars.insert("TIME", now.format("%H:%M:%S").to_string());
        snippet_vars.insert("YEAR", now.format("%Y").to_string());
        snippet_vars.insert("MONTH", now.format("%m").to_string());
        snippet_vars.insert("DAY", now.format("%d").to_string());
        if let Some(editor) = self.active_editor() {
            let (line, column) = editor.cursor_position();
            snippet_vars.insert("LINE_NUMBER", (line + 1).to_string());
            snippet_vars.insert("COLUMN_NUMBER", (column + 1).to_string());
        }
        if let Some(clip) = self.clipboard_history.first() {
            snippet_vars.insert("CLIPBOARD", clip.clone());
        }
        let inputs = completion::Inputs {
            words: &doc_words,
            words_sorted: true,
            all_words: &all_words,
            api_terms,
            snippets_enabled: self.settings.autocomplete_flag("snippets"),
            language,
            latex_index: latex_index.as_deref(),
            user_constructs,
            cwl: cwl.as_deref(),
            packages: &packages,
            file_candidates: &file_candidates,
            option_candidates: &option_candidates,
            open_environments: &open_environments,
            usage: &usage_map,
            env_usage: &env_usage_map,
            snippet_vars: &snippet_vars,
            latex: &latex_context,
        };
        let (docfreq, docfreq_lower) = self
            .completion_word_index(tab)
            .map(|index| (index.counts(), index.lower_counts()))
            .unwrap_or_default();
        let scoring = completion::Scoring {
            docfreq,
            docfreq_lower,
            api_dict_enabled: self.settings.autocomplete_flag("api_dict"),
        };
        let items =
            completion::candidates_with_scoring(&detected, &inputs, &scoring, threshold, force);
        if items.is_empty() {
            self.close_local_completion(false);
            return;
        }
        // Valore della chiave per i candidati `language=<term>`: lo
        // start di sostituzione punta già alla parola `language`.
        self.completion_items = items;
        self.completion_selected = 0;
        self.completion_replace_start = line_start + detected.replace_start_in_line;
        self.completion_detected = Some(detected.detected.clone());
        self.completion_open = true;
    }

    /// Applica un completamento LSP con le sue `additionalTextEdits`
    /// (es. auto-import) in un'unica transazione: le coordinate sono
    /// riferite al testo originale e gli edit si applicano dal fondo.
    fn apply_completion_lsp_edits(
        &mut self,
        tab: TabId,
        candidate: &completion::Candidate,
        item: &CompletionItem,
        start: usize,
    ) -> bool {
        let Some(editor) = self.documents.get(&tab) else {
            return false;
        };
        let text = editor.text().to_string();
        let caret = (editor.selection().head.0 as usize).min(text.len());
        let from = start.min(caret);
        let to = caret;
        let insert_caret = candidate
            .caret_at
            .unwrap_or(candidate.insert.len())
            .min(candidate.insert.len());
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        let mut delta_before: i64 = 0;
        for extra in &item.additional_edits {
            let extra_start = oxi_lsp::text_offset(&text, extra.start_line, extra.start_column);
            let extra_end = oxi_lsp::text_offset(&text, extra.end_line, extra.end_column);
            if extra_start > extra_end || extra_end > text.len() {
                return false;
            }
            if extra_end <= from {
                delta_before += extra.new_text.len() as i64 - (extra_end - extra_start) as i64;
            }
            edits.push((extra_start, extra_end, extra.new_text.clone()));
        }
        edits.push((from, to, candidate.insert.clone()));
        edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        let mut previous_start = usize::MAX;
        for (edit_start, edit_end, _) in &edits {
            if *edit_start > *edit_end
                || *edit_end > text.len()
                || !text.is_char_boundary(*edit_start)
                || !text.is_char_boundary(*edit_end)
                || *edit_end > previous_start
            {
                return false;
            }
            previous_start = *edit_start;
        }
        let mut updated = text.clone();
        for (edit_start, edit_end, replacement) in &edits {
            updated.replace_range(*edit_start..*edit_end, replacement);
        }
        let new_from = (from as i64 + delta_before).max(0) as usize;
        let new_caret = (new_from + insert_caret).min(updated.len());
        let selection = (
            new_caret,
            (new_caret + candidate.select_len).min(updated.len()),
        );
        let changed = self.edit_with(|source, _| {
            (source == text).then(|| textops::Edit {
                start: 0,
                end: source.len(),
                text: updated.clone(),
                selection,
            })
        });
        if !changed {
            return false;
        }
        self.activate_snippet_stops(candidate, new_from);
        self.status = format!("Inserito {}", candidate.label);
        true
    }

    /// Accetta la voce `index` del popup locale (o LSP se locale vuoto).
    pub(crate) fn accept_completion(&mut self, index: usize) {
        let Some(tab) = self.active() else { return };
        let candidate = self.completion_items.get(index).cloned();
        if let Some(mut candidate) = candidate {
            let start = self.completion_replace_start;
            // Voce LSP con modifiche aggiuntive (auto-import, qualificatori):
            // si applicano insieme all'inserimento.
            if candidate.lsp_index.is_some()
                && let Some(item) = candidate
                    .lsp_index
                    .and_then(|index| self.lsp_completions.get(index))
                    .filter(|item| !item.additional_edits.is_empty())
                    .cloned()
                && self.apply_completion_lsp_edits(tab, &candidate, &item, start)
            {
                self.track_candidate_usage(&candidate);
                self.close_local_completion(false);
                return;
            }
            // Auto-close ambiente: accettare \begin{env<caret>} inserisce
            // anche \end{env} (TeXstudio), consumando l'eventuale `}` già
            // auto-chiusa alla digitazione di `{`.
            let env_begin = matches!(
                self.completion_detected,
                Some(completion::Detected::Environment { is_end: false })
            ) && candidate.kind == "environment";
            let mut replace_end_extra = 0usize;
            // `\\beg`/`\\en` ancora senza graffa: si riscrive il token intero.
            let partial_environment = matches!(
                self.completion_detected,
                Some(completion::Detected::Environment { .. })
            ) && candidate.kind == "environment"
                && self.documents.get(&tab).is_some_and(|editor| {
                    let caret = (editor.selection().head.0 as usize).min(editor.len_bytes());
                    editor
                        .text()
                        .get(start.min(caret)..caret)
                        .is_some_and(|typed| typed.starts_with('\\'))
                });
            if partial_environment && !env_begin {
                candidate.insert = format!("\\end{{{}}}", candidate.label);
                candidate.caret_at = None;
            }
            if env_begin {
                let name = candidate.label.clone();
                let head = if partial_environment { "\\begin{" } else { "" };
                if matches!(name.as_str(), "multicols" | "multicols*") {
                    // Argomento obbligatorio {colonne}: proposto già
                    // scritto (2 preselezionato, si sovrascrive digitando).
                    candidate.insert = format!("{head}{name}}}{{2}}\n\n\\end{{{name}}}");
                    candidate.caret_at = Some(head.len() + name.len() + 2);
                    candidate.select_len = 1;
                } else {
                    candidate.insert = format!("{head}{name}}}\n\n\\end{{{name}}}");
                    candidate.caret_at = Some(head.len() + name.len() + 1);
                    candidate.select_len = 0;
                }
                let caret_now = self.documents.get(&tab).map_or(0, |editor| {
                    (editor.selection().head.0 as usize).min(editor.len_bytes())
                });
                if self
                    .documents
                    .get(&tab)
                    .is_some_and(|editor| editor.text()[caret_now..].starts_with('}'))
                {
                    replace_end_extra = 1;
                }
            }
            if let Some(editor) = self.documents.get_mut(&tab) {
                let caret = (editor.selection().head.0 as usize).min(editor.len_bytes());
                let from = start.min(caret);
                let to = (caret + replace_end_extra).min(editor.len_bytes());
                editor.set_selection(Selection {
                    anchor: ByteOffset(from as u64),
                    head: ByteOffset(to as u64),
                });
                if editor.insert(&candidate.insert) {
                    let at = from
                        + candidate
                            .caret_at
                            .unwrap_or(candidate.insert.len())
                            .min(candidate.insert.len());
                    let len = editor.len_bytes();
                    let at = at.min(len);
                    if candidate.select_len > 0 {
                        editor.set_selection(Selection {
                            anchor: ByteOffset(at as u64),
                            head: ByteOffset((at + candidate.select_len).min(len) as u64),
                        });
                    } else {
                        editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                    }
                    self.doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                }
                self.activate_snippet_stops(&candidate, from);
            }
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
            self.track_candidate_usage(&candidate);
            self.close_local_completion(false);
            return;
        }
        // Fallback LSP grezzo.
        if let Some(item) = self.lsp_completions.get(index).cloned()
            && let Some(editor) = self.documents.get_mut(&tab)
            && editor.insert(&item.insert_text)
        {
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
            self.status = format!("Inserito {}", item.label);
        }
        self.completion_open = false;
    }
}
