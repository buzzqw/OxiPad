//! Costruzione dello stato, ripristino delle schede e caricamento dei plugin.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    pub(crate) fn new() -> (Self, Task<Msg>) {
        // Primo avvio vero: nessun file impostazioni, nessun legacy 2.x
        // importabile, nessuna sessione salvata → pagina di benvenuto.
        let first_run = !paths::settings_path().is_file()
            && paths::legacy_settings_path().is_none_or(|p| !p.is_file())
            && !paths::session_path().is_file();
        let settings = AppSettings::load();
        crate::i18n::set_language(&crate::i18n::effective_language(&settings));
        let cli = crate::cli_args();
        let workspace = if !cli.no_session && settings.restore_session() {
            Workspace::load_or_default(paths::session_path()).ok()
        } else {
            None
        };
        let paths: Vec<PathBuf> = cli.paths.clone();
        // Prima di aprire i documenti: il loro linguaggio automatico può
        // essere uno dell'utente.
        let languages = user_languages::load_from(&user_languages::dir());
        let (mut state, task) = Self::create(
            settings,
            workspace,
            paths,
            !cli.no_plugins,
            &cli.gotos,
            cli.no_session,
        );
        if !languages.errors.is_empty() {
            state.status = format!(
                "Linguaggi utente con errori: {}",
                languages.errors.join("; ")
            );
        }
        // Solo nel processo vero (non in `create`, usato dai test): un
        // `recovery.json` rimasto vuol dire che l'ultima uscita non è stata
        // regolare.
        if !cli.no_session && state.settings.crash_recovery() {
            state.offer_recovery(recovery::pending());
        }
        if first_run && !cli.any_token && state.recovery_offer.is_none() {
            state.welcome = true;
        }
        // `--diff A B`: solo nel processo vero (lo stash CLI non esiste nei
        // test di `create`). Dopo i `goto` applicati in `create`: A diventa
        // la scheda attiva e `compare_view::open` la usa come sorgente A,
        // con B letta da file; il task di ritorno (scroll) è scartato perché
        // il widget non esiste ancora al primo disegno.
        if let Some((a, b)) = &cli.diff {
            state.apply_goto_spec(&crate::cli::GotoSpec {
                path: a.clone(),
                line: 1,
                col: 1,
            });
            match compare_view::file_source(b) {
                Ok(src) => {
                    let _task = compare_view::open(&mut state, Some(src));
                }
                Err(e) => state.status = e,
            }
        }
        // Il campione dell'avvio è preso prima di aprire i documenti e
        // disegnare la finestra (25 MB contro 82 reali su OBSS); con un
        // documento grande il tick successivo arriva dopo un minuto. Si
        // ricampiona appena l'avvio è finito.
        // Il timer nasce quando il task parte (dentro il runtime).
        let resample = Task::perform(
            async { tokio::time::sleep(Duration::from_secs(2)).await },
            |()| Msg::UsageRefresh,
        );
        (state, Task::batch([task, resample]))
    }

    /// Stato iniziale da impostazioni, sessione e file passati; separato da
    /// [`State::new`] perché i test non leggano argomenti e sessione reali.
    pub(crate) fn create(
        settings: AppSettings,
        workspace: Option<Workspace>,
        paths: Vec<PathBuf>,
        external_plugins: bool,
        gotos: &[crate::cli::GotoSpec],
        no_session: bool,
    ) -> (Self, Task<Msg>) {
        // `--no-session`: la sessione passata non si ripristina (né con i
        // cursori/buffer non salvati, né con il differimento dei tab) e il
        // suo salvataggio all'uscita è disattivato (vedi `save_workspace`).
        let workspace = if no_session { None } else { workspace };
        let initial_note = settings.note.clone();
        let focus_mode = settings.focus_mode();
        let panel_zoom = settings.panel_zoom();
        let search_history = settings.string_list("search/history");
        let find_history = settings.string_list("find/find_history");
        let replace_history = settings.string_list("find/replace_history");
        // Migrazione una tantum del vecchio `build/engine` verso un override
        // del profilo LaTeX: chi aveva scelto un motore continua a usarlo.
        let mut profile_store = ProfileStore::load(paths::config_dir().join("build_profiles.json"));
        migrate_build_engine(&mut profile_store, &settings);
        let mut panels = workspace
            .as_ref()
            .map_or_else(Panels::default, |w| w.panels.clone());
        // La scheda 2 era «Anteprima» nel pannello inferiore: ora il pannello
        // è a destra, quindi una sessione vecchia torna alla scheda Build.
        if panels.bottom_tab == 2 {
            panels.bottom_tab = 0;
        }
        // L'ordine dei dock e la posizione dell'anteprima vivono nelle
        // impostazioni (`view/dock_order`, `view/preview_position`), non
        // in `session.json`: una sessione senza layout ad aree (vecchia o
        // di default) va migrata da qui, altrimenti resterebbe senza
        // layout finché il primo salvataggio non lo costruisce.
        if !panels.has_dock_layout() {
            let preview_area = match settings.preview_position().as_str() {
                "left" => oxi_session::workspace::DockArea::Left,
                "bottom" => oxi_session::workspace::DockArea::Bottom,
                _ => oxi_session::workspace::DockArea::Right,
            };
            panels.migrate_legacy(&settings.dock_order(), preview_area);
        }
        let formatter_settings = load_formatter_settings();
        let saved_project = project::Project::from_list(settings.project_files_persisted());
        let initial_usage = usage::sample(None);
        let floating_panels: HashMap<u8, (f32, f32)> =
            settings.floating_panels().into_iter().collect();
        let mut state = Self {
            open_top: None,
            open_path: Vec::new(),
            menu_hover: None,
            bar_hover: None,
            menu_scroll: HashMap::new(),
            menu_generation: 0,
            menu_hover_switch: false,
            tool_hover: None,
            popup: None,
            clock: usage::clock_text(chrono::Local::now()),
            // RAM e CPU visibili da subito, come upstream (prima comparivano
            // solo al primo tick, 20 s dopo l'avvio).
            usage: initial_usage.0,
            cpu_sample: initial_usage.1,
            goto_open: false,
            goto_query: String::new(),
            goto_anything_open: false,
            goto_anything_query: String::new(),
            goto_anything_selection: 0,
            goto_anything_all: Vec::new(),
            goto_cache: RefCell::new(None),
            goto_cache_generation: 0,
            sort_dialog: false,
            arcade: None,
            arcade_open: false,
            sort_choice: SortChoice::default(),
            prompt: None,
            crypto: None,
            help: None,
            pdf_tabs: HashMap::new(),
            pdf_last_active: None,
            inline_math: None,
            inline_math_generation: 0,
            inline_math_cache: HashMap::new(),
            inline_math_caret: None,
            column_dialog: None,
            chooser: None,
            citation_keys: Vec::new(),
            bib_wizard: None,
            bib_editor: None,
            lt: lt_panel::Lt::default(),
            macro_recording: false,
            macro_steps: Vec::new(),
            macro_depth: 0,
            macro_unrecorded: 0,
            macro_clipboard: None,
            macro_library: macros::library(),
            follow_mtimes: HashMap::new(),
            external_change: None,
            external_notices: HashMap::new(),
            pending_session_load: None,
            session_load_ready: None,
            pending_close_save_tab: None,
            deferred_tabs: HashMap::new(),
            last_autobackup: Some(Instant::now()),
            recovery_offer: None,
            startup_untitled: Vec::new(),
            last_recovery_write: None,
            recovery_fingerprint: None,
            writing_goal: settings.writing_goal(),
            replace_open: false,
            replace_text: String::new(),
            info: None,
            info_editor: iced::widget::text_editor::Content::new(),
            info_editor_source: String::new(),
            character_text: String::new(),
            status: String::new(),
            status_since: Instant::now(),
            model: Model::new(Options::default()),
            documents: HashMap::new(),
            doc_stats: HashMap::new(),
            palette_open: false,
            palette_query: String::new(),
            palette_cache: RefCell::new(None),
            palette_selection: 0,
            confirm_close: None,
            confirm_reload: false,
            find_open: false,
            find: find_dock::Dock {
                find_history,
                replace_history,
                ..find_dock::Dock::default()
            },
            find_query: String::new(),
            find_matches: Vec::new(),
            find_index: 0,
            find_regex: false,
            find_case_sensitive: false,
            find_smart_case: false,
            find_whole_word: false,
            find_wrap: true,
            find_in_selection: false,
            find_error: None,
            readonly: HashSet::new(),
            detections: HashMap::new(),
            encodings: HashMap::new(),
            bookmarks: HashMap::new(),
            language_auto: HashMap::new(),
            settings,
            settings_open: false,
            prefs_offset: (0.0, 0.0),
            prefs_drag: None,
            settings_tab: 0,
            prefs_filter: String::new(),
            tab_word_wrap: HashMap::new(),
            latex_layout_tab: None,
            latex_layout_auto_panels: Vec::new(),
            latex_layout_last_tab: None,
            latex_layout_last_is_latex: false,
            restoring_session: false,
            fl_preset: None,
            toolbar_dialog: None,
            focus_mode,
            git_cache: HashMap::new(),
            git_last_run: None,
            git_request: None,
            git_inflight: None,
            git_sync: cfg!(test),
            background: Vec::new(),
            update_depth: 0,
            docks_last: 0,
            panels,
            split: None,
            panel_of: HashMap::new(),
            file_browser_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            file_browser_input: String::new(),
            file_browser_entries: Vec::new(),
            expanded_dirs: HashSet::new(),
            outline_filter: String::new(),
            include_filter: String::new(),
            rectangle_clipboard: None,
            export_cancel: None,
            history: None,
            json_xml: None,
            hex_view: hex_view::HexView::default(),
            clip: clip_history::ClipState::default(),
            plugin_manager: None,
            sessions_dialog: None,
            web_search: web_search::WebSearch::default(),
            web_search_settings: None,
            ai: ai_panel::Ai::default(),
            ai_settings: None,
            ftp: ftp_panel::Ftp::default(),
            ftp_profile: None,
            db_tabs: HashMap::new(),
            db_dialog: None,
            rest: rest_panel::Rest::default(),
            pq: pq_panel::Pq::default(),
            global_refs: global_refs_panel::GlobalRefs::default(),
            word_freq: word_freq_panel::WordFreq::default(),
            remote_tabs: HashMap::new(),
            sheet_tabs: HashMap::new(),
            sheet_requests: HashSet::new(),
            key_modifiers: keyboard::Modifiers::default(),
            quiet_open: false,
            csv_ask: None,
            json_view: Default::default(),
            project: saved_project,
            file_browser_selected: None,
            file_browser_descending: false,
            env_watch: None,
            include_scan: None,
            outline_sorted: false,
            outline_cache: HashMap::new(),
            outline_drag: None,
            tab_drag: None,
            dock_drag: None,
            tab_reorder: None,
            table_dialog: None,
            math_preview: None,
            math_cache: HashMap::new(),
            project_includes: HashSet::new(),
            markdown_cache: HashMap::new(),
            mermaid_cache: HashMap::new(),
            spreadsheet_cache: HashMap::new(),
            spreadsheet_imported: HashSet::new(),
            spreadsheet_sources: HashMap::new(),
            odt_sources: HashMap::new(),
            pending_odt_save: None,
            pending_spreadsheet_save: None,
            spreadsheet_selection: None,
            spreadsheet_cell: String::new(),
            pdf_previews: HashMap::new(),
            pdf_pending: HashSet::new(),
            pdf_window_generation: 0,
            pdf_scroll_guard: None,
            pdf_anchor_pending: None,
            pdf_page_text: "1".to_string(),
            pdf_views: HashMap::new(),
            pdf_scrolls: HashMap::new(),
            search_query: String::new(),
            search_generation: 0,
            search_regex: false,
            search_whole_word: false,
            search_history,
            search_filter: "*.py;*.txt;*.md;*.tex".to_string(),
            search_exclude: String::new(),
            search_case: false,
            search_results: Vec::new(),
            search_running: false,
            search_note: String::new(),
            clipboard_history: Vec::new(),
            search_replace: String::new(),
            search_replace_open: false,
            confirm_replace: false,
            p2_bench: None,
            build_output: String::new(),
            build_filter: String::new(),
            build_output_lines: 0,
            build_log_follow: true,
            menus_generation: 0,
            menus_gen_cache: RefCell::new(None),
            commands_gen_cache: RefCell::new(None),
            context_cache: RefCell::new(None),
            profile_name_memo: RefCell::new(None),
            menus_cache: RefCell::new(None),
            commands_cache: RefCell::new(None),
            registry_cache: RefCell::new(None),
            status_counts: RefCell::new(None),
            pdf_root_cache: RefCell::new(None),
            build_profile_cache: RefCell::new(None),
            quickfix_cache: RefCell::new(std::collections::HashMap::new()),
            build_diagnostics: Vec::new(),
            build_tab: 0,
            build_tasks: Vec::new(),
            build_status: build_panel::Status::Ready,
            build_terminal: false,
            build_task: build_panel::Tasks::default(),
            test_explorer: test_runner::TestExplorerState::default(),
            debug_session: None,
            debug_breakpoints: std::collections::BTreeMap::new(),
            debug_breakpoint_conditions: std::collections::BTreeMap::new(),
            debug_breakpoint_logs: std::collections::BTreeMap::new(),
            debug_breakpoints_root: None,
            debug_breakpoint_prompt: None,
            debug_after_build: false,
            debug_watch: String::new(),
            debug_repl: String::new(),
            build_ai: None,
            build_running: false,
            build_profile_used: None,
            build_command_line: String::new(),
            build_log_path: None,
            build_reruns: 0,
            settings_backup: None,
            mono_fonts: Vec::new(),
            profile_store,
            profiles_ui: None,
            build_cancel: process::CancelHandle::new(),
            build_edit_generation: 0,
            preview_sync_generation: 0,
            project_watch: HashMap::new(),
            lsp_running: false,
            lsp_quiet_diagnostics: false,
            lsp_completions: Vec::new(),
            completion_open: false,
            completion_items: Vec::new(),
            completion_selected: 0,
            completion_replace_start: 0,
            completion_detected: None,
            snippet_stops: Vec::new(),
            snippet_stop_index: 0,
            calltip_text: String::new(),
            lsp_hover: None,
            lsp_hover_generation: 0,
            lsp_hover_cell: None,
            spell_words: Vec::new(),
            spell_checked_revision: None,
            spell_edit_generation: 0,
            spell_review: None,
            incremental: None,
            print: None,
            spell_ignored: std::collections::HashSet::new(),
            pointer_pos: (0.0, 0.0),
            bar_section: langbar::DEFAULT_SECTION,
            bar_size: langbar::DEFAULT_SIZE,
            bar_env: "center".to_string(),
            bar_dialog: None,
            popup_menu: None,
            modal_order: Vec::new(),
            file_op_target: None,
            pending_clipboard_image: None,
            lsp_code_actions: Vec::new(),
            lsp_outline_cache: HashMap::new(),
            lsp_outline_pending: HashMap::new(),
            lsp_semantic_cache: HashMap::new(),
            lsp_semantic_pending: HashMap::new(),
            lsp_semantic_generation: 0,
            lsp_inlay_cache: HashMap::new(),
            lsp_inlay_pending: HashMap::new(),
            goto_lsp_symbols: Vec::new(),
            goto_lsp_generation: 0,
            settings_mtime: None,
            git_tab_snapshot: None,
            git_panel: git_panel::Panel::default(),
            git_commit: None,
            git_conflict: None,
            git_credentials: None,
            git_discard: None,
            panel_zoom,
            toast: None,
            welcome: false,
            no_session,
            external_plugins_enabled: external_plugins,
            spell_diags: Vec::new(),
            spell_last_run: None,
            pending_update: None,
            update_installed: None,
            editorconfig_cache: std::collections::HashMap::new(),
            refcheck_open: false,
            refcheck_items: Vec::new(),
            completion_suppressed_prefix: String::new(),
            cwl_model: None,
            cwl_model_root: None,
            project_root_cache: None,
            argument_history_cache: None,
            document_begin_cache: None,
            prefix_scan: Default::default(),
            structure_scroll: (0.0, 0.0),
            completion_latex_cache: None,
            latex_index_job: None,
            word_index_job: None,
            latex_index_cost: Duration::ZERO,
            completion_word_index: HashMap::new(),
            terminal_input: String::new(),
            terminal_dir: None,
            context_menu: None,
            latex_hover: None,
            latex_hover_option: None,
            latex_custom_defs: None,
            tab_context: None,
            color_picker: None,
            number_converter: None,
            lorem: None,
            text_converter: None,
            column_stats: None,
            compare: None,
            keybinding: None,
            regex_tester: None,
            lt_open: false,
            ai_open: false,
            ai_endpoint: String::new(),
            ai_model: String::new(),
            ai_key_draft: String::new(),
            ai_models: Vec::new(),
            ai_models_status: String::new(),
            th_editor_open: false,
            th_name: String::new(),
            th_fields: vec![String::new(); 6],
            th_fg: "#e8e8e8".into(),
            th_bg: "#141414".into(),
            lt_endpoint: String::new(),
            lt_command: String::new(),
            lt_language: String::new(),
            lt_max_chars: String::new(),
            fmt_open: false,
            fmt_commands: formatter_commands_aligned(&formatter_settings),
            fmt_draft_on_save: formatter_settings.format_on_save,
            fmt_saved_on_save: formatter_settings.format_on_save,
            fmt_saved_commands: formatter_settings.commands.clone(),
            terminal_output: String::new(),
            terminal_output_revision: 0,
            terminal_plain_cache: std::sync::Mutex::new((u64::MAX, 0, Vec::new())),
            terminal_running: false,
            terminal_focused: false,
            terminal_session: None,
            terminal_emu: None,
            terminal_area: None,
            terminal_pty_active: false,
            plugins: BuiltinRegistry::new(),
            external_plugins: Vec::new(),
            plugin_note: String::new(),
            plugin_output: String::new(),
            plugin_panel_inputs: HashMap::new(),
            plugin_panel_checks: HashMap::new(),
            pending_compare: None,
            editor_keyboard: true,
            resizing: None,
            window_size: INITIAL_WINDOW,
            main_window: None,
            detached_panels: std::collections::HashMap::new(),
            focused_window: None,
            floating_panels,
            floating_drag: None,
            floating_snap: None,
            main_closed: false,
            pending_window_close: None,
            pending_quit: false,
            panel_refresh_generation: 0,
        };
        // Le directory tra gli argomenti posizionali non sono documenti:
        // la prima diventa la radice del file browser (sotto), le altre
        // si ignorano; il resto va ad `OpenPaths` come prima.
        let mut first_dir: Option<PathBuf> = None;
        let mut open_paths: Vec<PathBuf> = Vec::new();
        for path in paths {
            if path.is_dir() {
                if first_dir.is_none() {
                    first_dir = Some(path);
                }
            } else {
                open_paths.push(path);
            }
        }
        let from_cli_paths = !open_paths.is_empty();
        // Con un file da «Apri con OxiPad» la sessione si ripristina comunque:
        // il file richiesto si aggiunge dopo le schede salvate e diventa
        // attivo. Così non si perde il lavoro già aperto.
        let mut restored = false;
        state.restoring_session = true;
        if let Some(workspace) = &workspace
            && !workspace.tabs.is_empty()
        {
            let files: Vec<PathBuf> = workspace
                .tabs
                .iter()
                .map(|tab| tab.path.clone())
                .filter(|path| path.is_file())
                .collect();
            if !files.is_empty() {
                let events = state.model.apply(Command::OpenPaths(files));
                state.handle_events(events);
                let snapshot = state.model.snapshot();
                if let Some(tab) = snapshot.tabs.get(workspace.active) {
                    state.model.apply(Command::ActivateTab(tab.id));
                }
                state.status = "Sessione OxiPad ripristinata".to_string();
                restored = true;
            }
        }
        if !restored && !no_session {
            let session = load_default_session();
            if let Some(session) = &session {
                let files: Vec<PathBuf> = session
                    .tabs
                    .iter()
                    .map(|tab| tab.path.clone())
                    .filter(|path| path.is_file())
                    .collect();
                if !files.is_empty() {
                    let events = state.model.apply(Command::OpenPaths(files));
                    state.handle_events(events);
                    let snapshot = state.model.snapshot();
                    if let Some(tab) = snapshot.tabs.get(session.current_index as usize) {
                        state.model.apply(Command::ActivateTab(tab.id));
                    }
                    state.status = "Sessione 2.3.0 importata".to_string();
                }
            }
        }
        state.restoring_session = false;
        state.reset_latex_layout_observation();
        // Il file esplicito arriva dopo il ripristino e diventa la scheda
        // attiva (`OpenPaths` attiva l'ultimo percorso).
        if from_cli_paths {
            let events = state.open_paths(open_paths);
            state.handle_events(events);
        }
        if state.documents.is_empty() && state.sheet_tabs.is_empty() && state.pdf_tabs.is_empty() {
            state.model.apply(Command::NewUntitled);
            state.insert_empty_tab();
        }
        // Il differimento non tocca la scheda attiva (il file da CLI) e vale
        // solo per i tab ripristinati dalla sessione.
        if workspace.as_ref().is_some_and(|w| !w.tabs.is_empty()) {
            state.defer_restored_tabs();
        }
        let active_before_unsaved = state.active();
        state.restore_cursors(workspace.as_ref());
        state.restore_unsaved(workspace.as_ref());
        // I buffer senza nome ripristinati possono aver attivato un nuovo
        // tab: riporta il focus sulla scheda attiva della sessione.
        if let Some(tab) = active_before_unsaved
            && state
                .model
                .snapshot()
                .tabs
                .iter()
                .any(|entry| entry.id == tab)
        {
            state.model.apply(Command::ActivateTab(tab));
        }
        // Gli specificatori `file:riga:colonna` arrivano per ultimi: il
        // cursore richiesto vince su quello ripristinato dalla sessione.
        for spec in gotos {
            state.apply_goto_spec(spec);
        }
        if state.panels.split_open && state.split.is_none() {
            let orientation = if state.panels.split_top_bottom {
                SplitOrientation::TopBottom
            } else {
                SplitOrientation::SideBySide
            };
            if !state.open_split(orientation) {
                state.panels.split_open = false;
            }
        }
        ai_panel::ensure_loaded(&mut state);
        state.sync_file_browser_root();
        if let Some(dir) = first_dir {
            state.file_browser_root = dir;
            state.expanded_dirs.clear();
        }
        state.refresh_file_browser();
        state.refresh_outline();
        state.refresh_markdown();
        state.refresh_spreadsheet();
        if external_plugins {
            state.load_external_plugins();
        }
        if let Some(note) = initial_note {
            state.status = note;
        }
        if std::env::var_os("OXIPAD_P2_BENCH").is_some() {
            state.p2_bench = Some(P2Bench::new(300));
            let mut editor = p2_bench_editor();
            state.settings.apply(&mut editor);
            editor.set_keyboard_enabled(true);
            state.model.apply(Command::NewUntitled);
            let Some(tab) = state.model.snapshot().tabs.last().map(|tab| tab.id) else {
                state.status = "P2 benchmark: impossibile creare il tab".to_string();
                return (state, Task::none());
            };
            state
                .doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            state.documents.insert(tab, editor);
            state.model.apply(Command::ActivateTab(tab));
            state.panels.docks_open = 0;
            state.panels.bottom_open = false;
            state.status = "P2 benchmark: attendere...".to_string();
            return (
                state,
                Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(16)).await;
                    },
                    |_| Msg::BenchTick,
                ),
            );
        }
        (state, Task::none())
    }

    /// Differisce i tab ripristinati dalla sessione: rimuove i documenti
    /// già letti (eccetto quello attivo) così la memoria si libera finché
    /// il tab non viene attivato (`file/defer_session_tabs`, soglia
    /// `file/defer_tabs_threshold_mb`; 0 = differimento disattivo).
    pub(crate) fn defer_restored_tabs(&mut self) {
        if !self.settings.defer_session_tabs() {
            return;
        }
        let threshold = self.settings.defer_tabs_threshold_mb();
        if threshold <= 0 {
            return;
        }
        let limit = (threshold as u64).saturating_mul(1024 * 1024);
        let active = self.active();
        let snapshot = self.model.snapshot();
        for tab in snapshot.tabs.iter() {
            if Some(tab.id) == active {
                continue;
            }
            let Some(path) = &tab.path else { continue };
            let size = fs::metadata(path).map_or(0, |meta| meta.len());
            // Solo i file sopra la soglia si differiscono: quelli piccoli
            // restano caricati (ricaricarli costerebbe più del risparmio).
            if size >= limit {
                self.deferred_tabs.insert(tab.id, path.clone());
                self.documents.remove(&tab.id);
                self.doc_stats.remove(&tab.id);
            }
        }
    }

    /// Carica il documento di un tab differito, se presente.
    pub(crate) fn load_deferred_tab(&mut self, tab: TabId) {
        let Some(path) = self.deferred_tabs.remove(&tab) else {
            return;
        };
        if let Ok(mut editor) = Editor::open(&path) {
            self.settings.apply(&mut editor);
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.documents.insert(tab, editor);
            self.follow_mtimes.remove(&tab);
        }
    }

    pub(crate) fn offer_recovery(&mut self, buffers: Option<Vec<UnsavedContent>>) {
        self.recovery_offer = buffers;
        if self.recovery_offer.is_some() {
            self.set_editor_keyboard(false);
        }
    }

    pub(crate) fn restore_unsaved(&mut self, workspace: Option<&Workspace>) {
        if !self.settings.restore_unsaved_buffers() {
            return;
        }
        let Some(workspace) = workspace else { return };
        self.startup_untitled = self.restore_buffers(&workspace.unsaved);
    }

    /// Apre i buffer salvati (sessione o ripristino): un buffer con
    /// percorso sostituisce il contenuto del tab già aperto su quel file.
    /// Restituisce i tab senza nome creati.
    pub(crate) fn restore_buffers(&mut self, buffers: &[UnsavedContent]) -> Vec<TabId> {
        let mut created = Vec::new();
        for buffer in buffers {
            if let Some(edits) = &buffer.edits {
                if !self.restore_file_edits(buffer, edits) {
                    let path = buffer.path.clone().unwrap_or_default();
                    let message = format!(
                        "{}: file cambiato, modifiche non ripristinate (restano in recovery.prev.json)",
                        path.display()
                    );
                    show_toast(self, message, None);
                }
                continue;
            }
            let target = buffer.path.as_ref().and_then(|path| {
                self.model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|tab| tab.path.as_ref() == Some(path))
                    .map(|tab| tab.id)
            });
            let tab = if let Some(tab) = target {
                tab
            } else {
                self.model.apply(Command::NewUntitled);
                let Some(tab) = self.model.snapshot().tabs.last().map(|tab| tab.id) else {
                    continue;
                };
                if buffer.path.is_none() {
                    created.push(tab);
                }
                tab
            };
            if buffer.sheet {
                let path = buffer.path.clone().unwrap_or_default();
                if let Ok(sheet) = sheet_tab::SheetTab::from_csv(path, buffer.content.clone()) {
                    self.doc_stats.insert(tab, (sheet.rows.len() as u64, 0));
                    self.sheet_tabs.insert(tab, sheet);
                    self.model.apply(Command::SetModified {
                        tab,
                        modified: true,
                    });
                    self.deferred_tabs.remove(&tab);
                    continue;
                }
            }
            let mut editor = Editor::from_text(&buffer.content);
            if let Some(path) = &buffer.path {
                editor.set_highlight_mode(HighlightMode::for_path(path));
            }
            self.settings.apply(&mut editor);
            editor.set_keyboard_enabled(self.editor_keyboard);
            let line = u64::from(buffer.line.saturating_sub(1));
            let column = u64::from(buffer.col.saturating_sub(1));
            editor.set_selection(Selection::caret(editor.offset_for(line, column)));
            self.doc_stats
                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
            self.documents.insert(tab, editor);
            if let Some(source) = &buffer.spreadsheet_source {
                self.spreadsheet_sources.insert(tab, source.clone());
                self.spreadsheet_imported.insert(tab);
            }
            if let Some(source) = &buffer.odt_source {
                self.odt_sources.insert(tab, source.clone());
            }
            self.model.apply(Command::SetModified {
                tab,
                modified: true,
            });
            // Un tab differito non deve rileggere il file sopra il buffer.
            self.deferred_tabs.remove(&tab);
        }
        created
    }

    pub(crate) fn sync_file_browser_root(&mut self) {
        if !self.settings.follow_active_file() {
            return;
        }
        self.file_browser_selected = None;
        if let Some(path) = active_path(self) {
            self.file_browser_root = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
        }
    }

    pub(crate) fn refresh_file_browser(&mut self) {
        let mut entries = Vec::new();
        collect_browser_entries(
            &self.file_browser_root,
            0,
            &self.expanded_dirs,
            self.file_browser_descending,
            &mut entries,
        );
        self.file_browser_entries = entries;
    }

    /// Come [`Self::refresh_file_browser`], ma la lettura del disco
    /// avviene su un worker; l'esito arriva con `Msg::FileBrowserScanned`.
    pub(crate) fn scan_file_browser(&self) -> Task<Msg> {
        let root = self.file_browser_root.clone();
        let expanded = self.expanded_dirs.clone();
        let descending = self.file_browser_descending;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut entries = Vec::new();
                    collect_browser_entries(&root, 0, &expanded, descending, &mut entries);
                    FileBrowserScan {
                        root,
                        expanded,
                        descending,
                        entries,
                    }
                })
                .await
                .ok()
            },
            |scan| match scan {
                Some(scan) => Msg::FileBrowserScanned(Box::new(scan)),
                None => Msg::Nothing,
            },
        )
    }

    pub(crate) fn load_external_plugins(&mut self) {
        if !self.external_plugins_enabled {
            return;
        }
        let dir = paths::plugins_dir();
        let Ok(verifier) = Verifier::official() else {
            self.plugin_note = "Plugin esterni: chiave pubblica non configurata".to_string();
            return;
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            self.plugin_note = format!("Plugin esterni: {} non accessibile", dir.display());
            return;
        };
        let mut loaded = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match PluginBundle::load(&path, &verifier).and_then(|bundle| {
                // ABI 2: sandbox = directory corrente all'avvio;
                // rete spenta di default (http_get richiede opt-in host).
                // ABI 3: template AI dell'host (stessa config del
                // pannello AI); la chiave resta solo qui.
                let limits = oxi_plugin::HostLimits {
                    sandbox_root: std::env::current_dir().ok(),
                    allow_network: false,
                    ai: ai_panel::plugin_ai_template(&self.settings),
                    ..Default::default()
                };
                Ok((
                    bundle.manifest.clone(),
                    PluginRuntime::with_limits(bundle.manifest.clone(), &bundle.wasm, limits)?,
                ))
            }) {
                Ok((manifest, runtime)) => {
                    loaded += 1;
                    self.external_plugins
                        .push(ExternalPlugin { manifest, runtime });
                }
                Err(error) => {
                    self.plugin_output = format!("{}: {error}", path.display());
                }
            }
        }
        self.plugin_note = format!("Plugin esterni firmati: {loaded} in {}", dir.display());
    }
}
