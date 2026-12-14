//! Gestione dei messaggi: Schede, editor, tastiera, palette, ricarica.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_editor_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::CloseMenus
            | Msg::CloseTab(..)
            | Msg::Editor(..)
            | Msg::Key(..)
            | Msg::MarkdownPart(..)
            | Msg::OpenExternalUrl(..)
            | Msg::OpenWikilink(..)
            | Msg::PaletteClose
            | Msg::PaletteInput(..)
            | Msg::PaletteRun(..)
            | Msg::PaletteSubmit
            | Msg::PanelEditor(..)
            | Msg::PanelsRefresh(..)
            | Msg::RefCheckClose
            | Msg::RefCheckGoto(..)
            | Msg::ReloadCancel
            | Msg::ReloadConfirm
            | Msg::ResolveClose(..)
            | Msg::SaveAsPicked(..)
            | Msg::SpellAddWord(..)
            | Msg::SpellIgnoreWord(..)
            | Msg::SpellReplace(..)
            | Msg::SpellSelect(..)
            | Msg::Tab(..)
            | Msg::TabContextMenu(..)
            | Msg::TabContextRun(..)
    )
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
            if state.panels.bottom_open && state.panels.bottom_tab == 4 {
                state.refresh_spreadsheet();
            }
            state.ensure_git();
            state.update_bracket_match();
            state.update_editor_diagnostics();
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
            let items = context_menu::tab_items(tab, path.is_some());
            open_context_popup(state, items);
            state.tab_context = Some(tab);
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
                return Task::none();
            }
            state.latex_hover = None;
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
            if is_key {
                oxi_editor::bench::key_begin();
            }
            if state.macro_recording
                && let EditorMsg::Key(input) = &action
            {
                state.macro_steps.push(macro_step_of(input));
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
                match text.to_lowercase().as_str() {
                    "c" if has_selection => return state.copy_selection(false),
                    "x" if has_selection => return state.copy_selection(true),
                    "v" => return iced::clipboard::read().map(Msg::Paste),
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
            if let Some(tab) = state.active()
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let before = editor.revision();
                let before_len = editor.text().len();
                let selection_before = editor.selection();
                if editor.handle(action) {
                    let after = editor.revision();
                    state
                        .doc_stats
                        .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                    follow_sync = after != before || editor.selection() != selection_before;
                    if after != before && !state.snippet_stops.is_empty() {
                        // I tabstop snippet seguono l'edit corrente.
                        let delta = editor.text().len() as i64 - before_len as i64;
                        let caret_before = selection_before.head.0 as usize;
                        for stop in &mut state.snippet_stops {
                            if stop.0 > caret_before {
                                stop.0 = (stop.0 as i64 + delta).max(0) as usize;
                            } else if caret_before >= stop.0 && caret_before <= stop.0 + stop.1 {
                                stop.1 = (stop.1 as i64 + delta).max(0) as usize;
                            }
                        }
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
            if completion_key && follow_sync {
                state.refresh_local_completion(false);
            }
            if follow_sync {
                state.update_calltip();
                state.update_bracket_match();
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
        Msg::RefCheckClose => {
            state.refcheck_open = false;
            state.set_editor_keyboard(true);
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
        }
        Msg::Key(event) => {
            if let keyboard::Event::ModifiersChanged(modifiers) = &event {
                state.key_modifiers = *modifiers;
            }
            if let keyboard::Event::KeyPressed {
                key,
                modified_key,
                modifiers,
                text: typed,
                ..
            } = event
            {
                if let Some(keybinding) = state.keybinding.as_mut() {
                    if keybinding.capturing {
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
                    if matches!(key, keyboard::Key::Named(Named::Escape)) {
                        let keybinding = state.keybinding.take().expect("keybinding presente");
                        keybinding.restore(&mut state.settings);
                        state.set_editor_keyboard(true);
                        return Task::none();
                    }
                }
                if (state.open_top.is_some() || state.popup.is_some())
                    && let Some(task) = menu_view::menu_key(state, &key)
                {
                    return task;
                }
                if state.compare.is_some()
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
                if matches!(&key, keyboard::Key::Named(Named::F10))
                    && state.open_top.is_none()
                    && !state.terminal_focused
                {
                    let first = state.menus()[0].items.iter().position(Entry::is_selectable);
                    state.open_top = Some(0);
                    state.open_path.clear();
                    state.menu_hover = first.map(|i| vec![i]);
                    state.menu_scroll.clear();
                    state.menu_generation = state.menu_generation.wrapping_add(1);
                    state.menu_hover_switch = false;
                    state.set_editor_keyboard(false);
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
                    return Task::none();
                }
                // Come un dialogo modale Qt: sotto non si agisce (una
                // scorciatoia apriva un secondo dialogo dietro al primo).
                if !state.dialog_open()
                    && let Some(task) = dispatch_shortcut(state, &key, modifiers)
                {
                    return task;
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
                if state.table_dialog.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.table_dialog = None;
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
                if state.info.is_some() && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.info = None;
                    return Task::none();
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
                if state.settings_open && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    cancel_preferences(state);
                    return Task::none();
                }
                if state.toolbar_dialog.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.toolbar_dialog = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if matches!(key, keyboard::Key::Named(Named::Escape)) {
                    // Chiudi qualsiasi dialogo modale aperto e restituisci
                    // la tastiera all'editor (pattern esistente per gli
                    // altri overlay; senza, l'editor restava muto).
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
                    close_opt!(print);
                    close_opt!(bar_dialog);
                    close_opt!(confirm_close);
                    close_flag!(sort_dialog);
                    close_flag!(th_editor_open);
                    close_flag!(lt_open);
                    close_flag!(ai_open);
                    close_flag!(fmt_open);
                    close_flag!(refcheck_open);
                    close_flag!(search_replace_open);
                    close_flag!(settings_open);
                    close_opt!(column_dialog);
                    close_opt!(history);
                    close_opt!(spell_review);
                    close_flag!(palette_open);
                    close_flag!(goto_open);
                    close_flag!(goto_anything_open);
                    close_opt!(prompt);
                    close_opt!(crypto);
                    close_opt!(help);
                    close_opt!(chooser);
                    close_opt!(bib_wizard);
                    close_opt!(color_picker);
                    close_opt!(regex_tester);
                    close_opt!(number_converter);
                    close_opt!(plugin_manager);
                    close_opt!(web_search_settings);
                    close_opt!(ai_settings);
                    close_opt!(ftp_profile);
                    close_opt!(db_dialog);
                    if state.rest.dialog.is_some() {
                        let _ = rest_panel::update(state, rest_panel::Edit::Close);
                        closed = true;
                    }
                    if let Some(bib) = &state.bib_editor {
                        let answer = if bib.confirm_close {
                            bib_editor::Edit::CloseAnswer(2)
                        } else {
                            bib_editor::Edit::Close
                        };
                        let _ = bib_editor::update(state, answer);
                        closed = true;
                    }
                    close_opt!(csv_ask);
                    close_opt!(lorem);
                    close_opt!(text_converter);
                    close_opt!(column_stats);
                    close_opt!(compare);
                    close_opt!(profiles_ui);
                    close_opt!(pending_compare);
                    close_opt!(info);
                    if closed {
                        state.set_editor_keyboard(true);
                        return Task::none();
                    }
                    if state.incremental.is_some() && state.open_top.is_none() {
                        incremental::close(state);
                        return Task::none();
                    }
                }
                if state.pending_plugin.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_plugin = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.pending_odt_save.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_odt_save = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if state.pending_spreadsheet_save.is_some()
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_spreadsheet_save = None;
                    state.set_editor_keyboard(true);
                    return Task::none();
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
                if state.confirm_replace && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.confirm_replace = false;
                    return Task::none();
                }
                if state.confirm_reload && matches!(key, keyboard::Key::Named(Named::Escape)) {
                    state.confirm_reload = false;
                    state.set_editor_keyboard(true);
                    return Task::none();
                }
                if (state.pending_quit || state.pending_window_close.is_some())
                    && matches!(key, keyboard::Key::Named(Named::Escape))
                {
                    state.pending_window_close = None;
                    state.pending_quit = false;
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
                            state.find_open = false;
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
            if let Some(path) = path
                && let Some(tab) = state.active()
            {
                if let Some(editor) = state.documents.get_mut(&tab) {
                    editor.set_highlight_mode(HighlightMode::for_path(&path));
                }
                state.model.apply(Command::SetPath { tab, path });
                state.save_active();
                if state.settings.trigger_on_save() {
                    return start_build(state);
                }
            }
        }
        Msg::ResolveClose(reply) => {
            if let Some(tab) = state.confirm_close.take() {
                let events = state.model.apply(Command::ResolveClose { tab, reply });
                state.handle_events(events);
            }
        }
        Msg::ReloadConfirm => {
            state.confirm_reload = false;
            state.set_editor_keyboard(true);
            return reload_active(state);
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
