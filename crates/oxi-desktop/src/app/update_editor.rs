//! Gestione dei messaggi: Schede, editor, tastiera, palette, ricarica.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// La scheda risulta ancora modificata nel modello (dopo un tentativo
/// di salvataggio riuscito il flag è spento da `save_tab`).
fn tab_is_modified(state: &State, tab: TabId) -> bool {
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .any(|entry| entry.id == tab && entry.modified)
}

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_editor_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::CloseMenus
            | Msg::CloseTab(..)
            | Msg::Editor(..)
            | Msg::Key(..)
            | Msg::EscapeCaptured(..)
            | Msg::MarkdownPart(..)
            | Msg::OpenExternalUrl(..)
            | Msg::OpenWikilink(..)
            | Msg::PaletteClose
            | Msg::PaletteInput(..)
            | Msg::PaletteRun(..)
            | Msg::PaletteSubmit
            | Msg::PanelEditor(..)
            | Msg::PanelsRefresh(..)
            | Msg::LatexIndexBuilt(..)
            | Msg::RefCheckGoto(..)
            | Msg::ReloadCancel
            | Msg::ReloadConfirm
            | Msg::RecoveryAccept
            | Msg::RecoveryDecline
            | Msg::ResolveClose(..)
            | Msg::SaveAsPicked(..)
            | Msg::SpellAddWord(..)
            | Msg::SpellIgnoreWord(..)
            | Msg::SpellReplace(..)
            | Msg::SpellSelect(..)
            | Msg::Tab(..)
            | Msg::TabContextMenu(..)
            | Msg::TabContextRun(..)
            | Msg::TabWordWrap(..)
    )
}

/// Struttura, anteprima e diagnostica dopo una pausa di digitazione.
fn refresh_panels(state: &mut State, generation: u64) {
    if generation == state.panel_refresh_generation {
        if state.outline_visible() {
            state.refresh_outline();
        }
        if state.panels.right_open {
            state.refresh_markdown();
        }
    }
    state.ensure_git();
    state.update_editor_diagnostics();
    debug_session::sync_editor_breakpoints(state);
}

/// Gestisce un messaggio del gruppo (`update_editor_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_editor(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::CloseMenus => {
            state.close_menus();
            state.popup_menu = None;
        }
        Msg::Tab(id) => {
            state.maybe_reload_settings();
            state.load_deferred_tab(id);
            state.model.apply(Command::ActivateTab(id));
            state.close_menus();
            state.set_editor_keyboard(true);
            state.sync_file_browser_root();
            state.refresh_file_browser();
            state.refresh_project_includes();
            if state.outline_visible() {
                state.refresh_outline();
            }
            if state.panels.right_open {
                state.refresh_markdown();
            }
            if state.panels.panel_open(15) {
                state.refresh_spreadsheet();
            }
            state.ensure_git();
            state.update_bracket_match();
            state.update_editor_diagnostics();
            debug_session::sync_editor_breakpoints(state);
            // Cerca/Sostituisci segue il documento attivo: i match della
            // scheda precedente non devono restare (offset non validi sul
            // nuovo testo).
            if state.find_open {
                recompute_find_matches(state);
            }
            // Il «Pannello caratteri» segue il cursore anche al cambio scheda.
            refresh_character_panel(state);
            return Task::batch([request_semantic_active(state), request_inlay_active(state)]);
        }
        Msg::PanelEditor(panel, action) => {
            state.focus_panel_tab(panel);
            if let EditorMsg::ContextMenu { x, y } = action {
                open_editor_context_menu(state, Some(panel), x, y);
                return Task::none();
            }
            let task = update(state, Msg::Editor(action));
            state.sync_cursor_from(panel);
            return task;
        }
        Msg::SpellReplace(start, end, replacement) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            state.edit_with(|text, _| {
                Some(textops::Edit {
                    start,
                    end: end.min(text.len()),
                    text: replacement.clone(),
                    selection: (start + replacement.len(), start + replacement.len()),
                })
            });
            state.status = "Correzione applicata".to_string();
        }
        Msg::SpellSelect(start, end) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            if let Some(editor) = state.active_editor_mut() {
                let len = editor.buffer().len_bytes() as usize;
                editor.set_selection(Selection {
                    anchor: ByteOffset(start.min(len) as u64),
                    head: ByteOffset(end.min(len) as u64),
                });
                editor.ensure_cursor_visible();
            }
        }
        Msg::SpellAddWord(word) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            if state.settings.add_spell_user_word(&word) {
                state.status = format!("«{word}» aggiunto al dizionario");
            } else {
                state.status = format!("«{word}» già nel dizionario");
            }
            let lower = word.to_lowercase();
            state.spell_words.retain(|w| w.to_lowercase() != lower);
            state.update_editor_diagnostics();
        }
        Msg::SpellIgnoreWord(word) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            let lower = word.to_lowercase();
            state.spell_ignored.insert(lower.clone());
            state.spell_words.retain(|w| w.to_lowercase() != lower);
            state.update_editor_diagnostics();
            state.status = format!("«{word}» ignorata nella sessione");
        }
        Msg::OpenWikilink(target) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            open_wikilink_target(state, &target);
        }
        Msg::OpenExternalUrl(url) => {
            state.context_menu = None;
            state.set_editor_keyboard(true);
            state.status = open_url(&url);
        }
        Msg::TabContextMenu(tab) => {
            let path = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|entry| entry.id == tab)
                .and_then(|entry| entry.path.clone());
            let wrap_on = state.tab_word_wrap.get(&tab).copied();
            let items = context_menu::tab_items(
                tab,
                path.is_some(),
                wrap_on.unwrap_or(state.settings.word_wrap()),
            );
            open_context_popup(state, items);
            state.tab_context = Some(tab);
        }
        Msg::TabWordWrap(tab) => {
            state.tab_context = None;
            let current = state
                .tab_word_wrap
                .get(&tab)
                .copied()
                .unwrap_or(state.settings.word_wrap());
            let value = !current;
            state.tab_word_wrap.insert(tab, value);
            if let Some(editor) = state.documents.get_mut(&tab) {
                editor.set_word_wrap(value);
            }
            state.status = format!(
                "A capo automatico (questo documento): {}",
                if value { "attivo" } else { "disattivo" }
            );
        }
        Msg::TabContextRun(action, tab) => {
            state.tab_context = None;
            state.set_editor_keyboard(true);
            match action {
                Action::OpenContainingFolder => {
                    match state
                        .model
                        .snapshot()
                        .tabs
                        .iter()
                        .find(|entry| entry.id == tab)
                        .and_then(|entry| entry.path.clone())
                    {
                        Some(path) => state.status = open_containing_folder(&path),
                        None => state.status = "Documento senza percorso".to_string(),
                    }
                }
                _ => {
                    let _ = update(state, Msg::Tab(tab));
                    return run_action(state, action);
                }
            }
        }
        Msg::CloseTab(id) => {
            state.close(Command::CloseTab {
                tab: id,
                unsaved: UnsavedPolicy::Ask,
            });
            state.close_menus();
        }
        Msg::MarkdownPart(delta) => {
            if let Some(tab) = state.active()
                && let Some(cache) = state.markdown_cache.get(&tab)
            {
                let part = cache.part.saturating_add_signed(delta as isize);
                state.show_markdown_part(part, true);
            }
        }
        Msg::Editor(action) => {
            if let EditorMsg::Hover { line, column } = action {
                update_latex_hover(state, line, column);
                return update_lsp_hover(state, line, column);
            }
            if let EditorMsg::ToggleBreakpoint { line } = action {
                return debug_session::toggle_breakpoint_at(state, line);
            }
            state.latex_hover = None;
            state.lsp_hover = None;
            let semantic_enabled = lsp_auto_enabled(state)
                && (state.settings.lsp_semantic_tokens() || state.settings.lsp_inlay_hints());
            let is_key = matches!(action, EditorMsg::Key(_));
            let completion_key = matches!(
                &action,
                EditorMsg::Key(input)
                    if matches!(
                        input.key,
                        oxi_editor::Key::Text(_)
                            | oxi_editor::Key::Enter
                            | oxi_editor::Key::Tab
                            | oxi_editor::Key::Backspace
                    )
            );
            // Parentesi o virgola digitate: nei file di codice si chiede la
            // firma della funzione (signature help) al server LSP.
            let signature_trigger = matches!(
                &action,
                EditorMsg::Key(input)
                    if matches!(&input.key, oxi_editor::Key::Text(text) if matches!(text.as_str(), "(" | ","))
            );
            let lsp_trigger = matches!(
                &action,
                EditorMsg::Key(input)
                    if matches!(&input.key, oxi_editor::Key::Text(text) if lsp_completion_trigger(text))
            );
            if is_key {
                oxi_editor::bench::key_begin();
            }
            if state.macro_recording
                && let EditorMsg::Key(input) = &action
            {
                crate::macros::record_key(state, input);
            }
            if let EditorMsg::ContextMenu { x, y } = action {
                open_editor_context_menu(state, None, x, y);
                return Task::none();
            }
            // Selezione primaria di X11, come QScintilla: ciò che si
            // seleziona col mouse si incolla col tasto centrale.
            if matches!(action, EditorMsg::MouseUp) {
                let selected = state
                    .active_editor()
                    .map(|editor| editor.selected_text().to_string())
                    .unwrap_or_default();
                return if selected.is_empty() {
                    Task::none()
                } else {
                    iced::clipboard::write_primary(selected)
                };
            }
            if let EditorMsg::MiddleClick { .. } = action {
                if let Some(editor) = state.active_editor_mut() {
                    editor.handle(action);
                }
                state.set_editor_keyboard(true);
                state.terminal_focused = false;
                return iced::clipboard::read_primary().map(Msg::Paste);
            }
            // Ctrl+rotella: stessa logica di ZoomIn/ZoomOut (globale o
            // per pannello in split), non le metriche standalone.
            if let EditorMsg::Zoom(delta) = action {
                for _ in 0..delta.unsigned_abs() {
                    let _ = run_action(
                        state,
                        if delta > 0 {
                            Action::ZoomIn
                        } else {
                            Action::ZoomOut
                        },
                    );
                }
                return Task::none();
            }
            if match &action {
                EditorMsg::Click { .. } => true,
                EditorMsg::Key(input) => !matches!(input.key, oxi_editor::Key::Text(_)),
                _ => false,
            } {
                state.warm_completion();
            }
            if matches!(action, EditorMsg::Click { .. } | EditorMsg::Drag { .. }) {
                state.set_editor_keyboard(true);
                state.terminal_focused = false;
                state.completion_open = false;
                state.completion_items.clear();
            }
            // Ctrl+C/X/V/S dall'editor: la subscription globale non
            // li riceve (eventi catturati dal widget focussato), li
            // gestiamo qui prima dell'editor (che li ignora).
            if let EditorMsg::Key(input) = &action
                && input.ctrl
                && let oxi_editor::Key::Text(text) = &input.key
            {
                let has_selection = state
                    .active_editor()
                    .is_some_and(|editor| !editor.selected_text().is_empty());
                let read_only = state.active_editor().is_some_and(Editor::is_read_only);
                match text.to_lowercase().as_str() {
                    "c" if has_selection => return state.copy_selection(false),
                    "x" if has_selection && !read_only => return state.copy_selection(true),
                    "v" if !read_only => return iced::clipboard::read().map(Msg::Paste),
                    "s" => return run_action(state, Action::Save),
                    _ => {}
                }
            }
            // Popup di completamento aperto: Invio/Tab accettano la
            // scelta, Su/Giù cambiano selezione. Intercettato QUI,
            // prima dell'editor: il widget pubblica comunque
            // l'evento e l'Invio inseriva un newline concorrente.
            if state.completion_open
                && let EditorMsg::Key(input) = &action
            {
                let total = if state.completion_items.is_empty() {
                    state.lsp_completions.len()
                } else {
                    state.completion_items.len()
                };
                if total > 0 {
                    match input.key {
                        oxi_editor::Key::Enter | oxi_editor::Key::Tab => {
                            let index = state.completion_selected.min(total - 1);
                            state.accept_completion(index);
                            state.set_editor_keyboard(true);
                            return Task::none();
                        }
                        oxi_editor::Key::Down => {
                            state.completion_selected = (state.completion_selected + 1) % total;
                            return Task::none();
                        }
                        oxi_editor::Key::Up => {
                            state.completion_selected =
                                (state.completion_selected + total - 1) % total;
                            return Task::none();
                        }
                        _ => {}
                    }
                }
            }
            let mut refresh_task = Task::none();
            let mut follow_sync = false;
            let mut semantic_dirty = false;
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let before = editor.revision();
                let before_len = editor.len_bytes();
                let selection_before = editor.selection();
                if editor.handle(action) {
                    let after = editor.revision();
                    state
                        .doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                    follow_sync = after != before || editor.selection() != selection_before;
                    if after != before && !state.snippet_stops.is_empty() {
                        // I tabstop snippet seguono l'edit corrente.
                        let delta = editor.len_bytes() as i64 - before_len as i64;
                        let caret_before = selection_before.head.0 as usize;
                        for stop in &mut state.snippet_stops {
                            if stop.0 > caret_before {
                                stop.0 = (stop.0 as i64 + delta).max(0) as usize;
                            } else if caret_before >= stop.0 && caret_before <= stop.0 + stop.1 {
                                stop.1 = (stop.1 as i64 + delta).max(0) as usize;
                            }
                        }
                    }
                    if after != before && semantic_enabled {
                        semantic_dirty = matches!(editor.highlight_mode(), HighlightMode::Code(_));
                    }
                    if after != before {
                        state.model.apply(Command::SetModified {
                            tab,
                            modified: true,
                        });
                        if oxi_editor::bench::panel_debounce_disabled() {
                            if state.panels.dock_open(1) {
                                state.refresh_outline();
                            }
                            if state.panels.right_open {
                                state.refresh_markdown();
                            }
                        } else {
                            refresh_task = state.schedule_panel_refresh();
                        }
                    }
                    if after != before && state.settings.trigger_on_edit() {
                        let latex = state
                            .model
                            .snapshot()
                            .tabs
                            .iter()
                            .find(|entry| entry.id == tab)
                            .and_then(|entry| entry.path.as_deref())
                            .is_some_and(|path| {
                                path.extension().and_then(OsStr::to_str) == Some("tex")
                            });
                        if latex {
                            state.build_edit_generation += 1;
                            let generation = state.build_edit_generation;
                            let delay =
                                Duration::from_millis(state.settings.trigger_on_edit_delay_ms());
                            if tokio::runtime::Handle::try_current().is_ok() {
                                return Task::perform(tokio::time::sleep(delay), move |()| {
                                    Msg::BuildEditDebounce(generation)
                                });
                            }
                        }
                    }
                }
            }
            if semantic_dirty {
                if let Some(tab) = state.active()
                    && let Some(editor) = state.documents.get_mut(&tab)
                {
                    if !editor.semantic_tokens().is_empty() {
                        editor.set_semantic_tokens(Vec::new());
                    }
                    if !editor.inlay_hints().is_empty() {
                        editor.set_inlay_hints(Vec::new());
                    }
                }
                state.lsp_semantic_generation = state.lsp_semantic_generation.wrapping_add(1);
                let generation = state.lsp_semantic_generation;
                if tokio::runtime::Handle::try_current().is_ok() {
                    refresh_task = Task::batch([
                        refresh_task,
                        Task::perform(tokio::time::sleep(Duration::from_millis(350)), move |()| {
                            Msg::LspSemanticDebounce(generation)
                        }),
                    ]);
                }
            }
            if completion_key && follow_sync {
                state.refresh_local_completion(false);
                if state.completion_open
                    && state.settings.autocomplete_enabled()
                    && lsp_auto_enabled(state)
                    && !state.lsp_running
                {
                    refresh_task = Task::batch([refresh_task, start_lsp_completion(state, false)]);
                }
            }
            if signature_trigger
                && follow_sync
                && lsp_auto_enabled(state)
                && !state.lsp_running
                && state
                    .active_editor()
                    .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
            {
                refresh_task = Task::batch([refresh_task, start_lsp_signature(state)]);
            }
            if lsp_trigger
                && follow_sync
                && state.settings.autocomplete_enabled()
                && lsp_auto_enabled(state)
                && !state.lsp_running
                && state
                    .active_editor()
                    .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
            {
                refresh_task = Task::batch([refresh_task, start_lsp_completion(state, false)]);
            }
            if follow_sync {
                state.update_calltip();
                state.update_bracket_match();
                // Il «Pannello caratteri» segue il cursore.
                refresh_character_panel(state);
            }
            if follow_sync && let Some(task) = markdown_scroll_sync_task(state) {
                refresh_task = Task::batch([refresh_task, task]);
            }
            if follow_sync && let Some(task) = maybe_schedule_sync_follow(state) {
                refresh_task = Task::batch([refresh_task, task]);
            }
            if is_key {
                oxi_editor::bench::key_update_done();
            }
            return refresh_task;
        }
        Msg::RefCheckGoto(index) => {
            if let Some((_, _, file, line)) = state.refcheck_items.get(index).cloned() {
                let line1 = line + 1;
                state.refcheck_open = false;
                state.set_editor_keyboard(true);
                if let Some(path) = file {
                    state.open_path_at(path, line1, 1);
                } else if let Some(tab) = state.active()
                    && let Some(editor) = state.documents.get_mut(&tab)
                {
                    let at = editor.offset_for(line, 0);
                    editor.set_selection(Selection::caret(at));
                }
            }
        }
        Msg::PanelsRefresh(generation) => {
            // Documento LaTeX grande: l'indice della struttura si costruisce
            // in sottofondo, i pannelli si aggiornano quando è pronto.
            if generation == state.panel_refresh_generation
                && state.outline_visible()
                && let Some(task) = state.latex_index_task(generation)
            {
                return task;
            }
            refresh_panels(state, generation);
        }
        Msg::LatexIndexBuilt(tab, revision, generation, index) => {
            if let Some(index) = index
                && state.documents.contains_key(&tab)
            {
                state.completion_latex_cache = Some((tab, revision, Instant::now(), index));
            }
            refresh_panels(state, generation);
        }
        Msg::EscapeCaptured(event) => {
            // Solo dove Esc deve chiudere qualcosa: nell'editor un widget
            // che cattura Esc (modo Vim) lo tiene per sé.
            let overlay = state.palette_open
                || state.goto_open
                || state.goto_anything_open
                || state.top_modal().is_some();
            if overlay {
                return update_editor(state, Msg::Key(event));
            }
        }
        Msg::Key(event) => {
            if let keyboard::Event::ModifiersChanged(modifiers) = &event {
                state.key_modifiers = *modifiers;
            }
            if let keyboard::Event::KeyPressed {
                key,
                modified_key,
                location,
                modifiers,
                text: typed,
                ..
            } = event
            {
                // Tastierino con Bloc Num attivo: cifre, non frecce.
                let key = oxi_editor::effective_key(&key, &modified_key, location).clone();
                if let Some(keybinding) = state.keybinding.as_mut()
                    && keybinding.capturing
                {
                    if matches!(key, keyboard::Key::Named(Named::Escape)) {
                        keybinding.capturing = false;
                        keybinding.conflict = "Cattura annullata".to_string();
                    } else if let Some(chord) = capture_chord(&key, modifiers) {
                        keybinding.draft = chord_label(&chord);
                        keybinding.capturing = false;
                        keybinding.conflict.clear();
                    }
                    return Task::none();
                }
                // Alt+lettera a menu aperto: passa a un altro menu della barra.
                if state.open_top.is_some()
                    && state.popup.is_none()
                    && modifiers.alt()
                    && !modifiers.control()
                    && let keyboard::Key::Character(letter) = &key
                    && menu_view::mnemonic(state, letter)
                {
                    return Task::none();
                }
                if (state.open_top.is_some() || state.popup.is_some())
                    && let Some(task) = menu_view::menu_key(state, &key)
                {
                    return task;
                }
                if state.top_modal() == Some(Modal::Compare)
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && let Some(task) = compare_view::key(state, &key, modifiers)
                {
                    return task;
                }
                if !state.terminal_focused
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && !state.dialog_open()
                    && let Some(task) = pdf_tab::key(state, &key, modifiers)
                {
                    return task;
                }
                if !state.terminal_focused
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && !state.dialog_open()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                    && let Some(tab) = state.active()
                    && state
                        .sheet_tabs
                        .get(&tab)
                        .is_some_and(|sheet| sheet.search_open)
                {
                    return sheet_tab::update(state, tab, sheet_tab::Edit::SearchClose);
                }
                if !state.terminal_focused
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && !state.dialog_open()
                    && state.editor_keyboard
                    && let Some(task) = sheet_tab::key(state, &key, modifiers)
                {
                    return task;
                }
                if !state.terminal_focused
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && !state.dialog_open()
                    && let Some(task) = db_tab::key(state, &key, modifiers)
                {
                    return task;
                }
                if !state.terminal_focused
                    && state.open_top.is_none()
                    && state.popup.is_none()
                    && !state.dialog_open()
                    && let Some(task) = pq_panel::key(state, &key, modifiers)
                {
                    return task;
                }
                // F10 apre la barra dei menu, tranne con una sessione di debug
                // attiva: lì è il passo (step over) del debugger.
                let debugging = state
                    .debug_session
                    .as_ref()
                    .is_some_and(|session| !session.terminated);
                if matches!(&key, keyboard::Key::Named(Named::F10))
                    && state.open_top.is_none()
                    && !state.terminal_focused
                    && !debugging
                {
                    menu_view::open_top_from_keyboard(state, 0);
                    return Task::none();
                }
                // Terminale integrato con focus: i tasti vanno grezzi
                // alla PTY (niente più riga/form di comando).
                // Esc e F10 vanno al programma (vim, less, htop): si esce
                // dal terminale cliccando nell'editor.
                if state.terminal_focused {
                    // Ctrl+Maiusc+V/C: incolla e copia (come i terminali).
                    if modifiers.control()
                        && modifiers.shift()
                        && let keyboard::Key::Character(c) = &key
                    {
                        match c.to_lowercase().as_str() {
                            "v" => return iced::clipboard::read().map(Msg::TerminalPaste),
                            "c" => return update(state, Msg::TerminalCopy),
                            _ => {}
                        }
                    }
                    let app_cursor = state
                        .terminal_emu
                        .as_ref()
                        .is_some_and(terminal_emu::Emulator::app_cursor);
                    // `key` è il tasto senza Maiusc («;» per «:», «\\» per
                    // «|»): i caratteri si prendono dal testo prodotto,
                    // che include anche accentate e tasti morti.
                    let typed = typed
                        .as_deref()
                        .filter(|typed| {
                            !typed.is_empty()
                                && !modifiers.control()
                                && !modifiers.alt()
                                && !typed.chars().any(char::is_control)
                        })
                        .map(|typed| typed.as_bytes().to_vec());
                    let pressed = if modifiers.control() {
                        &key
                    } else {
                        &modified_key
                    };
                    let bytes =
                        typed.or_else(|| terminal_emu::key_bytes(pressed, modifiers, app_cursor));
                    return match bytes {
                        Some(bytes) => {
                            if let Some(emulator) = state.terminal_emu.as_mut() {
                                emulator.scroll_to_bottom();
                            }
                            terminal_write_bytes(state, &bytes)
                        }
                        None => Task::none(),
                    };
                }
                // Con la barra aperta F3 scorre le sue occorrenze.
                if state.incremental.is_some()
                    && !state.dialog_open()
                    && matches!(key, keyboard::Key::Named(Named::F3))
                {
                    let edit = if modifiers.shift() {
                        incremental::Edit::Previous
                    } else {
                        incremental::Edit::Next
                    };
                    incremental::update(state, edit);
                    refresh_character_panel(state);
                    return Task::none();
                }
                // Tab/Shift+Tab: navigazione tra i campi quando la
                // tastiera è in un dialogo o in un pannello con campi
                // (editor disabilitato). Sulla griglia foglio il Tab
                // resta lo spostamento di cella.
                if matches!(key, keyboard::Key::Named(Named::Tab))
                    && state.open_top.is_none()
                    && (state.dialog_open() || !state.editor_keyboard)
                    && (state.dialog_open()
                        || !state
                            .active()
                            .is_some_and(|tab| state.sheet_tabs.contains_key(&tab)))
                {
                    return if modifiers.shift() {
                        operation::focus_previous()
                    } else {
                        operation::focus_next()
                    };
                }
                // Come un dialogo modale Qt: sotto non si agisce (una
                // scorciatoia apriva un secondo dialogo dietro al primo).
                if !state.dialog_open()
                    && let Some(task) = dispatch_shortcut(state, &key, modifiers)
                {
                    return task;
                }
                // Alt+lettera libera: apre il menu con quell'iniziale.
                if modifiers.alt()
                    && !modifiers.control()
                    && !modifiers.logo()
                    && !state.dialog_open()
                    && !state.terminal_focused
                    && state.open_top.is_none()
                    && let keyboard::Key::Character(letter) = &key
                    && menu_view::mnemonic(state, letter)
                {
                    return Task::none();
                }
                if state.tab_drag.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.tab_drag = None;
                    return Task::none();
                }
                if state.math_preview.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.math_preview = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.outline_drag.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.outline_drag = None;
                    return Task::none();
                }
                if state.popup_menu.is_some() && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.popup_menu = None;
                    state.close_menus();
                    return Task::none();
                }
                if state.popup.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.close_menus();
                    return Task::none();
                }
                // Invio = pulsante predefinito solo dove non distrugge nulla
                // (ripristino dopo crash, finestre informative); nei dialoghi
                // che scartano modifiche resta solo il clic esplicito.
                if matches!(key, keyboard::Key::Named(Named::Enter)) {
                    match state.top_modal() {
                        Some(Modal::Recovery) => return update(state, Msg::RecoveryAccept),
                        Some(Modal::Info) => return state.close_modal(Modal::Info),
                        // Nel dialogo F1 Invio apre la prima voce; solo Esc
                        // (o la X) lo chiude senza aprire il manuale.
                        Some(Modal::Help) => return update(state, Msg::HelpPick(0)),
                        // Il prompt di aggiornamento non ha campo: Invio
                        // vale come il pulsante «Aggiorna».
                        Some(Modal::Prompt)
                            if matches!(
                                state.prompt.as_ref().map(|prompt| prompt.kind),
                                Some(PromptKind::UpdateInstall | PromptKind::UpdateRestart)
                            ) =>
                        {
                            return update(state, Msg::PromptSubmit);
                        }
                        _ => {}
                    }
                }
                // A-03: Esc chiude solo il dialogo in cima alla pila.
                if matches!(key, keyboard::Key::Named(Named::Escape))
                    && let Some(top) = state.top_modal()
                {
                    return state.close_modal(top);
                }
                if state.goto_anything_open {
                    match &key {
                        keyboard::Key::Named(Named::Escape) => {
                            state.goto_anything_open = false;
                            state.set_editor_keyboard(true);
                            return Task::none();
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            let target = goto_anything_matches(state)
                                .get(state.goto_anything_selection)
                                .cloned();
                            if let Some(target) = target {
                                run_goto_target(state, target);
                            }
                            return Task::none();
                        }
                        keyboard::Key::Named(Named::ArrowDown) => {
                            let count = goto_anything_matches(state).len();
                            if count > 0 {
                                state.goto_anything_selection =
                                    (state.goto_anything_selection + 1) % count;
                            }
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let count = goto_anything_matches(state).len();
                            if count > 0 {
                                state.goto_anything_selection =
                                    (state.goto_anything_selection + count - 1) % count;
                            }
                        }
                        _ => {}
                    }
                }
                if state.goto_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.goto_open = false;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if matches!(key, keyboard::Key::Named(Named::Escape)) {
                    // I dialoghi modali li ha già chiusi la pila (A-03):
                    // qui restano barre e pannelli non modali.
                    let mut closed = false;
                    macro_rules! close_flag {
                        ($field:ident) => {
                            if state.$field {
                                state.$field = false;
                                closed = true;
                            }
                        };
                    }
                    macro_rules! close_opt {
                        ($field:ident) => {
                            if state.$field.is_some() {
                                state.$field = None;
                                closed = true;
                            }
                        };
                    }
                    close_flag!(search_replace_open);
                    close_flag!(palette_open);
                    close_flag!(goto_open);
                    close_flag!(goto_anything_open);
                    close_opt!(pending_compare);
                    if closed {
                        state.set_editor_keyboard(true);
                        return Task::none();
                    }
                    if state.incremental.is_some() && state.open_top.is_none() {
                        incremental::close(state);
                        return Task::none();
                    }
                }
                if matches!(key, keyboard::Key::Named(Named::Tab))
                    && !state.completion_open
                    && !state.snippet_stops.is_empty()
                {
                    state.snippet_stop_index += 1;
                    if state.snippet_stop_index >= state.snippet_stops.len() {
                        state.snippet_stops.clear();
                        state.snippet_stop_index = 0;
                        // Ultimo Tab: cade nel comportamento editor normale.
                    } else {
                        state.select_snippet_stop();
                        return Task::none();
                    }
                }
                if state.completion_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.close_local_completion(true);
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                // Esc collassa il multi-cursore, ma solo se nessun overlay
                // (trova, palette, menu) sta intercettando il tasto.
                if state.editor_keyboard
                    && state.open_top.is_none()
                    && !state.find_open
                    && !state.palette_open
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    let changed = state
                        .active_editor_mut()
                        .is_some_and(|editor| editor.clear_extra_selections());
                    if changed {
                        state.status = "Cursori extra rimossi".to_string();
                        return Task::none();
                    }
                }
                if state.find_open {
                    match key {
                        keyboard::Key::Named(Named::Escape) => {
                            find_dock::close(state);
                            state.set_editor_keyboard(true);
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            find_step(state, !modifiers.shift());
                        }
                        _ => {}
                    }
                }
                if state.palette_open {
                    match key {
                        keyboard::Key::Named(Named::Escape) => {
                            state.palette_open = false;
                            state.set_editor_keyboard(true);
                        }
                        keyboard::Key::Named(Named::Enter) => {
                            if let Some((_, action, _)) = filtered_actions(state)
                                .get(state.palette_selection)
                                .cloned()
                            {
                                state.palette_open = false;
                                state.set_editor_keyboard(true);
                                return run_action(state, action);
                            }
                        }
                        keyboard::Key::Named(Named::ArrowDown) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection = (state.palette_selection + 1) % count;
                            }
                            return palette_scroll_task(state);
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let count = filtered_actions(state).len();
                            if count > 0 {
                                state.palette_selection =
                                    (state.palette_selection + count - 1) % count;
                            }
                            return palette_scroll_task(state);
                        }
                        _ => {}
                    }
                }
                if state.focus_mode
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                    && !state.find_open
                    && !state.palette_open
                {
                    return run_action(state, Action::ToggleFocusMode);
                }
            }
        }
        Msg::PaletteInput(query) => {
            state.palette_query = query;
            state.palette_selection = 0;
            return palette_scroll_task(state);
        }
        Msg::PaletteSubmit => {
            if !state.palette_open {
                return Task::none();
            }
            if let Some((_, action, _)) = filtered_actions(state)
                .get(state.palette_selection)
                .cloned()
            {
                state.palette_open = false;
                state.set_editor_keyboard(true);
                return run_action(state, action);
            }
        }
        Msg::PaletteRun(action) => {
            state.palette_open = false;
            state.set_editor_keyboard(true);
            return run_action(state, action);
        }
        Msg::PaletteClose => {
            state.palette_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::SaveAsPicked(path) => {
            if let Some(tab) = state.pending_close_save_tab.take() {
                // «Salva» su una scheda senza percorso durante una
                // conferma di chiusura (tipico: caricamento sessione):
                // salva col nome scelto, poi fa proseguire la coda;
                // annullare il dialogo aborta tutta la chiusura.
                match path {
                    Some(path) => {
                        let events = state.model.apply(Command::ActivateTab(tab));
                        state.handle_events(events);
                        let saved = if state.sheet_tabs.contains_key(&tab) {
                            let _ = sheet_tab::update(
                                state,
                                tab,
                                sheet_tab::Edit::SaveAsPicked(Some(path.clone())),
                            );
                            !tab_is_modified(state, tab)
                        } else {
                            if let Some(editor) = state.documents.get_mut(&tab) {
                                editor.set_highlight_mode(HighlightMode::for_path(&path));
                            }
                            let ok = state.save_tab_to(tab, &path);
                            if ok {
                                state.model.apply(Command::SetPath { tab, path });
                            }
                            ok
                        };
                        if !saved || tab_is_modified(state, tab) {
                            let why = state.status.clone();
                            let events = state.model.apply(Command::ResolveClose {
                                tab,
                                reply: CloseReply::Cancel,
                            });
                            state.handle_events(events);
                            state.status = format!("{why} — chiusura annullata");
                        } else {
                            let events = state.model.apply(Command::ResolveClose {
                                tab,
                                reply: CloseReply::Discard,
                            });
                            state.handle_events(events);
                        }
                    }
                    None => {
                        let events = state.model.apply(Command::ResolveClose {
                            tab,
                            reply: CloseReply::Cancel,
                        });
                        state.handle_events(events);
                        state.status = "Salvataggio annullato: chiusura annullata".to_string();
                    }
                }
            } else if let Some(path) = path
                && let Some(tab) = state.active()
            {
                if state.sheet_tabs.contains_key(&tab) {
                    let _ =
                        sheet_tab::update(state, tab, sheet_tab::Edit::SaveAsPicked(Some(path)));
                    return Task::none();
                }
                if let Some(editor) = state.documents.get_mut(&tab) {
                    editor.set_highlight_mode(HighlightMode::for_path(&path));
                }
                // Salva prima sul nuovo percorso: il percorso della scheda
                // cambia solo a salvataggio riuscito (niente percorso
                // aggiornato con contenuto non scritto su disco).
                if state.save_tab_to(tab, &path) {
                    state.model.apply(Command::SetPath { tab, path });
                    if state.settings.trigger_on_save() {
                        return start_build(state);
                    }
                }
            }
        }
        Msg::ResolveClose(reply) => {
            if let Some(tab) = state.confirm_close.take() {
                if reply == CloseReply::Save {
                    let has_path = state
                        .model
                        .snapshot()
                        .tabs
                        .iter()
                        .find(|entry| entry.id == tab)
                        .is_some_and(|entry| entry.path.is_some());
                    if has_path {
                        // Salva, poi chiudi: se il salvataggio è
                        // rifiutato (sola lettura, sorgente ODT/CSV...)
                        // la coda si ferma e nulla va perso.
                        state.save_tab(tab);
                        if tab_is_modified(state, tab) {
                            let why = state.status.clone();
                            let events = state.model.apply(Command::ResolveClose {
                                tab,
                                reply: CloseReply::Cancel,
                            });
                            state.handle_events(events);
                            state.status = format!("{why} — chiusura annullata");
                        } else {
                            let events = state.model.apply(Command::ResolveClose {
                                tab,
                                reply: CloseReply::Discard,
                            });
                            state.handle_events(events);
                        }
                    } else {
                        // Senza percorso: «Salva con nome» sulla scheda
                        // (attivata, come si aspetta il dialogo), poi
                        // `SaveAsPicked` fa proseguire la coda.
                        let events = state.model.apply(Command::ActivateTab(tab));
                        state.handle_events(events);
                        state.pending_close_save_tab = Some(tab);
                        return save_as_task(state);
                    }
                } else {
                    let events = state.model.apply(Command::ResolveClose { tab, reply });
                    state.handle_events(events);
                }
            }
        }
        Msg::ReloadConfirm => {
            state.confirm_reload = false;
            state.set_editor_keyboard(true);
            return reload_active(state);
        }
        Msg::RecoveryAccept => {
            recovery::accept(state);
            state.set_editor_keyboard(true);
        }
        Msg::RecoveryDecline => {
            recovery::decline(state);
            state.set_editor_keyboard(true);
        }
        Msg::ReloadCancel => {
            state.confirm_reload = false;
            state.set_editor_keyboard(true);
            state.status = "Ricarica annullata".to_string();
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
