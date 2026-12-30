//! Gestione dei messaggi: Cerca nei file, diagnostica, incolla, LSP, aggiornamenti, ortografia, fogli.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_search_lsp_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::BuildEditDebounce(..)
            | Msg::SpellRefresh(..)
            | Msg::ClipboardSeed(..)
            | Msg::CompletionPick(..)
            | Msg::DiagnosticFix(..)
            | Msg::DiagnosticOpen(..)
            | Msg::GotoLspDebounce(..)
            | Msg::Incremental(..)
            | Msg::LspApplyCodeAction(..)
            | Msg::LspCallHierarchyDone(..)
            | Msg::LspCodeActionsDone(..)
            | Msg::LspCommandDone(..)
            | Msg::LspCompletionDone(..)
            | Msg::LspDefinitionDone(..)
            | Msg::LspDone(..)
            | Msg::LspFormatDone(..)
            | Msg::LspHoverAutoDebounce(..)
            | Msg::LspHoverAutoDone(..)
            | Msg::LspHoverDone(..)
            | Msg::LspOutlineDone(..)
            | Msg::LspInlayDone(..)
            | Msg::LspSemanticDebounce(..)
            | Msg::LspSemanticDone(..)
            | Msg::LspSignatureDone(..)
            | Msg::LspReferencesDone(..)
            | Msg::LspRenameDone(..)
            | Msg::LspStart
            | Msg::OpenLocation(..)
            | Msg::Paste(..)
            | Msg::PasteImage(..)
            | Msg::SaveOdtCancel
            | Msg::SaveOdtConfirm
            | Msg::SaveOdtPicked(..)
            | Msg::SaveSpreadsheetCancel
            | Msg::SaveSpreadsheetConfirm
            | Msg::SaveSpreadsheetPicked(..)
            | Msg::SearchDebounce(..)
            | Msg::SearchDone(..)
            | Msg::SearchExcludeInput(..)
            | Msg::SearchFilterInput(..)
            | Msg::SearchInput(..)
            | Msg::SearchOpen(..)
            | Msg::SearchReplaceAsk
            | Msg::SearchReplaceCancel
            | Msg::SearchReplaceConfirm
            | Msg::SearchReplaceDone(..)
            | Msg::SearchReplaceHit(..)
            | Msg::SearchReplaceInput(..)
            | Msg::SearchReplaceToggle
            | Msg::SearchRun
            | Msg::SearchToggleCase
            | Msg::SearchToggleRegex
            | Msg::SearchToggleWholeWord
            | Msg::Spell(..)
            | Msg::SpellDone(..)
            | Msg::SpreadsheetAddColumn
            | Msg::SpreadsheetAddRow
            | Msg::SpreadsheetCommit
            | Msg::SpreadsheetDeleteColumn
            | Msg::SpreadsheetDeleteRow
            | Msg::SpreadsheetDelimiter(..)
            | Msg::SpreadsheetImport
            | Msg::SpreadsheetImported(..)
            | Msg::SpreadsheetInput(..)
            | Msg::SpreadsheetSave
            | Msg::SpreadsheetSaveAs
            | Msg::SpreadsheetSaveAsPicked(..)
            | Msg::SpreadsheetSelect(..)
            | Msg::UpdateCheckDone(..)
            | Msg::UpdateDownloadStream(..)
            | Msg::WorkspaceSymbolsDone(..)
    )
}

/// Gestisce un messaggio del gruppo (`update_search_lsp_handles` vero).
#[allow(clippy::too_many_lines)]
/// Trova la prima occorrenza senza maiuscole e restituisce gli offset
/// **originali** di byte: cercare nella stringa minuscola e usare i suoi
/// offset sul testo originale sbaglia quando il folding cambia longitudine
/// (Î -> i + combining, ẞ -> ß).
fn find_case_insensitive(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    let folded_needle: String = needle.chars().flat_map(char::to_lowercase).collect();
    if folded_needle.is_empty() {
        return Some((0, 0));
    }
    let mut folded = String::with_capacity(haystack.len());
    let mut owners: Vec<(usize, usize)> = Vec::with_capacity(haystack.len());
    for (start, ch) in haystack.char_indices() {
        let end = start + ch.len_utf8();
        for lower in ch.to_lowercase() {
            folded.push(lower);
            for _ in 0..lower.len_utf8() {
                owners.push((start, end));
            }
        }
    }
    let at = folded.find(&folded_needle)?;
    let first = owners.get(at).copied()?;
    let last = owners.get(at + folded_needle.len() - 1).copied()?;
    Some((first.0, last.1))
}

pub(crate) fn update_search_lsp(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::SearchInput(value) => {
            state.search_query = value;
            if state.settings.search_auto_refresh() && state.search_query.trim().len() >= 2 {
                state.search_generation += 1;
                let generation = state.search_generation;
                // Senza runtime tokio (test sincroni) niente debounce:
                // la ricerca parte dai comandi espliciti come prima.
                if tokio::runtime::Handle::try_current().is_ok() {
                    return Task::perform(
                        tokio::time::sleep(Duration::from_millis(250)),
                        move |()| Msg::SearchDebounce(generation),
                    );
                }
            }
        }
        Msg::SearchDebounce(generation) => {
            if generation == state.search_generation && state.settings.search_auto_refresh() {
                return start_search(state);
            }
        }
        Msg::SearchReplaceHit(path, line) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let needle = state.search_query.trim().to_string();
            let replacement = state.search_replace.clone();
            if needle.is_empty() {
                state.status = "Prima scrivi il testo da cercare".to_string();
                return Task::none();
            }
            let case_sensitive = state.search_case;
            let pattern =
                build_search_pattern(&needle, state.search_regex, state.search_whole_word);
            let flags = oxi_regex::python_compat::Flags {
                case_insensitive: !case_sensitive,
                multiline: false,
                dot_all: false,
                verbose: false,
            };
            if state.search_regex
                && let Err(error) = oxi_regex::python_compat::CompiledRegex::new(&pattern, flags)
            {
                state.status = format!("Espressione regolare non valida: {error}");
                return Task::none();
            }
            let regex_mode = state.search_regex;
            let find = |haystack: &str| -> Option<(usize, usize, String)> {
                if regex_mode {
                    let matches =
                        oxi_regex::python_compat::find_all(&pattern, haystack, flags).ok()?;
                    let found = matches.first()?;
                    let text = oxi_regex::python_compat::expand_template(
                        &pattern,
                        &replacement,
                        &found.groups,
                        flags,
                    )
                    .unwrap_or_else(|error| format!("[sostituzione non valida: {error}]"));
                    Some((found.start, found.end, text))
                } else if case_sensitive {
                    haystack
                        .find(&needle)
                        .map(|at| (at, at + needle.len(), replacement.clone()))
                } else {
                    find_case_insensitive(haystack, &needle)
                        .map(|(at, end)| (at, end, replacement.clone()))
                }
            };
            let done = if let Some(tab) = tab_for_path(state, &path)
                && let Some(editor) = state.documents.get(&tab)
            {
                let text = editor.text().to_string();
                let line_start = text
                    .match_indices('\n')
                    .nth((line.saturating_sub(1)) as usize)
                    .map_or(0, |(at, _)| at + 1);
                let line_end = text[line_start..]
                    .find('\n')
                    .map_or(text.len(), |rel| line_start + rel);
                match find(&text[line_start..line_end]) {
                    Some((rel_start, rel_end, expanded)) => {
                        let start = line_start + rel_start;
                        let end = line_start + rel_end;
                        apply_edit_to_tab(state, tab, start, end, &expanded, start + expanded.len())
                    }
                    None => false,
                }
            } else {
                match fs::read_to_string(&path) {
                    Ok(content) => {
                        let line_start = content
                            .match_indices('\n')
                            .nth((line.saturating_sub(1)) as usize)
                            .map_or(0, |(at, _)| at + 1);
                        let line_end = content[line_start..]
                            .find('\n')
                            .map_or(content.len(), |rel| line_start + rel);
                        match find(&content[line_start..line_end]) {
                            Some((rel_start, rel_end, expanded)) => {
                                let mut updated = content.clone();
                                updated.replace_range(
                                    line_start + rel_start..line_start + rel_end,
                                    &expanded,
                                );
                                crate::write_atomic(&path, updated.as_bytes()).is_ok()
                            }
                            None => false,
                        }
                    }
                    Err(_) => false,
                }
            };
            if done {
                state.status = format!("Sostituito in {}:{line}", path.display());
                state.refresh_open_documents();
                return start_search(state);
            }
            state.status = format!("Nessuna occorrenza sostituita in {}:{line}", path.display());
        }
        Msg::SearchFilterInput(value) => state.search_filter = value,
        Msg::SearchExcludeInput(value) => state.search_exclude = value,
        Msg::SearchToggleCase => state.search_case = !state.search_case,
        Msg::SearchToggleRegex => state.search_regex = !state.search_regex,
        Msg::SearchToggleWholeWord => state.search_whole_word = !state.search_whole_word,
        Msg::SearchRun => return start_search(state),
        Msg::SearchDone(result) => {
            state.search_running = false;
            match result {
                Ok(results) => {
                    state.search_note = format!("{} risultati", results.len());
                    state.search_results = results;
                }
                Err(error) => {
                    state.search_note = error.clone();
                    state.search_results.clear();
                    state.status = error;
                }
            }
        }
        Msg::SearchOpen(path, line) => {
            if !state.open_path_at(path.clone(), line, 1) {
                state.status = format!("Impossibile aprire {}", path.display());
            }
            state.close_menus();
        }
        Msg::DiagnosticOpen(path, line, column) => {
            if !state.open_path_at(path, line, column) {
                state.status = "File della diagnostica non disponibile".to_string();
            }
        }
        Msg::DiagnosticFix(index) => {
            let Some(diagnostic) = state.build_diagnostics.get(index).cloned() else {
                return Task::none();
            };
            let Some(path) = diagnostic_path(state, &diagnostic) else {
                return Task::none();
            };
            let line1 = diagnostic.line.unwrap_or(1);
            state.open_path_at(
                path.clone(),
                line1 as u64,
                diagnostic.column.unwrap_or(1) as u64,
            );
            let Some(line_text) = diagnostic_line_text(state, &path, line1) else {
                return Task::none();
            };
            let Some(fix) = oxi_latex::quickfix::quick_fix_for(
                &diagnostic.source,
                diagnostic.code.as_deref().unwrap_or_default(),
                &line_text,
                diagnostic.column,
            ) else {
                return Task::none();
            };
            let fixed = fix.apply(&line_text);
            let line_index = line1.saturating_sub(1);
            state.edit_with(move |source, _sel| {
                let mut start = 0usize;
                let mut end = source.len();
                for (i, part) in source.split_inclusive('\n').enumerate() {
                    let line_end = start + part.len();
                    if i == line_index {
                        end = line_end - if part.ends_with('\n') { 1 } else { 0 };
                        break;
                    }
                    start = line_end;
                }
                Some(textops::Edit {
                    start,
                    end,
                    text: fixed.clone(),
                    selection: (start, start),
                })
            });
            state.status = fix.title.to_string();
            if index < state.build_diagnostics.len() {
                state.build_diagnostics.remove(index);
            }
        }
        Msg::SearchReplaceInput(value) => state.search_replace = value,
        Msg::SearchReplaceToggle => state.search_replace_open = !state.search_replace_open,
        Msg::SearchReplaceAsk => {
            if state.search_query.trim().is_empty() {
                state.status = "Inserisci un pattern da sostituire".to_string();
            } else {
                state.confirm_replace = true;
            }
        }
        Msg::SearchReplaceCancel => state.confirm_replace = false,
        Msg::SearchReplaceConfirm => {
            state.confirm_replace = false;
            return start_replace(state);
        }
        Msg::SearchReplaceDone(result) => match result {
            Ok((files, replacements, skipped)) => {
                state.search_note =
                    format!("{replacements} sostituzioni in {files} file ({skipped} saltati)");
                state.status = state.search_note.clone();
                state.refresh_open_documents();
            }
            Err(error) => {
                state.search_note = error.clone();
                state.status = error;
            }
        },
        Msg::Paste(text) => {
            if let Some(text) = text {
                state.paste_clipboard(&text);
            }
        }
        Msg::PasteImage(image) => match image {
            Some((width, height, bytes)) => {
                state.pending_clipboard_image = Some((width, height, bytes));
                state.prompt = Some(Prompt {
                    title: "Incolla immagine".to_string(),
                    hint: "Nome del file immagine da salvare accanto al documento".to_string(),
                    value: "immagine.png".to_string(),
                    kind: PromptKind::PasteImageName,
                });
                state.set_editor_keyboard(false);
                return operation::focus(PROMPT_INPUT);
            }
            None => return iced::clipboard::read().map(Msg::Paste),
        },
        Msg::ClipboardSeed(text) => {
            if let Some(text) = text.filter(|text| !text.is_empty()) {
                state.remember_clipboard(&text);
            }
        }
        Msg::LspStart => return start_lsp(state),
        Msg::LspDone(result) => {
            state.lsp_running = false;
            let quiet = state.lsp_quiet_diagnostics;
            state.lsp_quiet_diagnostics = false;
            match result {
                Ok(diagnostics) => {
                    let count = diagnostics.len();
                    let lsp: Vec<Diagnostic> = diagnostics
                        .into_iter()
                        .map(|diagnostic| Diagnostic {
                            file: Some(diagnostic.file.to_string_lossy().into_owned()),
                            line: Some(diagnostic.line as usize),
                            column: Some(diagnostic.column as usize),
                            message: diagnostic.message,
                            severity: diagnostic.severity,
                            source: diagnostic.source,
                            code: diagnostic.code,
                        })
                        .collect();
                    state.build_diagnostics = if state.settings.unified_errors() {
                        merge_diagnostics(&state.build_diagnostics, &lsp)
                    } else {
                        lsp
                    };
                    state.update_editor_diagnostics();
                    if quiet {
                        // Diagnostica automatica al salvataggio: aggiorna
                        // errori e sottolineature senza sovrascrivere lo
                        // stato del salvataggio (es. messaggi ChkTeX).
                    } else {
                        state.status = format!("LSP: {count} diagnostiche");
                        if count > 0 {
                            show_toast(
                                state,
                                format!("LSP: {count} diagnostiche"),
                                Some(Msg::BottomTab(0)),
                            );
                        }
                    }
                }
                Err(error) => {
                    state.status = format!("LSP: {}", lsp_error_hint(&error));
                }
            }
        }
        Msg::LspCompletionDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(items) if !items.is_empty() => {
                    state.status = format!("LSP: {} completamenti", items.len());
                    let lsp_first = state.active_editor().is_some_and(|editor| {
                        matches!(editor.highlight_mode(), HighlightMode::Code(_))
                    });
                    // Popup solo LSP (nessun candidato locale): il prefisso da
                    // sostituire è la parola sotto il cursore.
                    if state.completion_items.is_empty() {
                        if let Some(editor) = state.active_editor() {
                            let text = editor.text();
                            let caret = (editor.selection().head.0 as usize).min(text.len());
                            state.completion_replace_start =
                                word_at(text, caret).map_or(caret, |(start, _, _)| start);
                        }
                        state.completion_detected = None;
                    }
                    let lsp_candidates: Vec<completion::Candidate> = items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| {
                            let (insert, caret_at, select_len, tabstops) =
                                if item.insert_text_format == 2 {
                                    let (text, caret, select, stops) =
                                        completion::expand_lsp_snippet(&item.insert_text);
                                    (text, Some(caret), select, stops)
                                } else {
                                    (item.insert_text.clone(), None, 0, Vec::new())
                                };
                            completion::Candidate {
                                label: item.label.clone(),
                                insert,
                                detail: item.detail.clone().unwrap_or_default(),
                                caret_at,
                                select_len,
                                tabstops,
                                kind: lsp_completion_kind(item.kind),
                                lsp_index: Some(index),
                            }
                        })
                        .collect();
                    // Nel codice i suggerimenti del server vengono prima
                    // (import/auto-completamento sono più pertinenti delle
                    // parole del documento); nel LaTeX la priorità resta al
                    // motore locale. Le etichette duplicate si scartano.
                    let local = std::mem::take(&mut state.completion_items);
                    let order: Vec<completion::Candidate> = if lsp_first {
                        lsp_candidates.into_iter().chain(local).collect()
                    } else {
                        local.into_iter().chain(lsp_candidates).collect()
                    };
                    let mut seen: HashSet<String> = HashSet::new();
                    state.completion_items = order
                        .into_iter()
                        .filter(|candidate| seen.insert(candidate.label.to_lowercase()))
                        .collect();
                    state.lsp_completions = items;
                    state.completion_selected = 0;
                    state.completion_open = true;
                }
                Ok(_) => state.status = "LSP: nessun completamento".to_string(),
                Err(error) => state.status = format!("LSP completion: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspSignatureDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(Some(help)) => {
                    let text = format_signature_help(&help);
                    if !text.is_empty() {
                        state.calltip_text = text.clone();
                        state.status = text;
                    }
                }
                Ok(None) => state.calltip_text.clear(),
                Err(error) => {
                    state.status = format!("LSP firma: {}", lsp_error_hint(&error));
                }
            }
        }
        Msg::LspHoverDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(Some(text)) => {
                    state.plugin_output = text;
                    state.panels.set_dock(2, true);
                    state.status = "LSP: hover nel pannello Plugins".to_string();
                }
                Ok(None) => state.status = "LSP: nessun hover".to_string(),
                Err(error) => state.status = format!("LSP hover: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspHoverAutoDebounce(generation) => return start_lsp_hover_auto(state, generation),
        Msg::LspHoverAutoDone(generation, result) => {
            if generation == state.lsp_hover_generation {
                state.lsp_hover = match result {
                    Ok(Some(text)) if !text.trim().is_empty() => Some(text),
                    _ => None,
                };
            }
        }
        Msg::LspCodeActionsDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(actions) if !actions.is_empty() => {
                    show_popup(
                        state,
                        actions
                            .iter()
                            .enumerate()
                            .map(|(i, action)| {
                                PopupItem::Item(action.title.clone(), Msg::LspApplyCodeAction(i))
                            })
                            .collect(),
                    );
                    state.lsp_code_actions = actions;
                    state.status = "LSP: scegli un'azione rapida".to_string();
                }
                Ok(_) => state.status = "LSP: nessuna azione rapida qui".to_string(),
                Err(error) => {
                    state.status = format!("LSP azioni rapide: {}", lsp_error_hint(&error))
                }
            }
        }
        Msg::LspApplyCodeAction(index) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let Some(action) = state.lsp_code_actions.get(index).cloned() else {
                return Task::none();
            };
            state.lsp_code_actions.clear();
            let mut changed = 0usize;
            for (path, edits) in &action.edits {
                if apply_lsp_edits(state, path, edits) {
                    changed += 1;
                }
            }
            changed += apply_workspace_resources(state, &action.resources);
            if let Some((command, arguments)) = action.command.clone() {
                state.status = format!("Azione «{}»: eseguo il comando {command}", action.title);
                return start_lsp_command(state, action.title, command, arguments);
            }
            if action.edits.is_empty() {
                state.status = format!("Azione «{}» senza modifiche né comando", action.title);
                return Task::none();
            }
            state.status = format!("Azione «{}» applicata a {changed} file", action.title);
        }
        Msg::LspCallHierarchyDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(calls) if !calls.is_empty() => {
                    show_popup(
                        state,
                        calls
                            .iter()
                            .map(|(label, location)| {
                                PopupItem::Item(
                                    format!(
                                        "{label} — {}:{}:{}",
                                        location.file.display(),
                                        location.line,
                                        location.column
                                    ),
                                    Msg::OpenLocation(
                                        location.file.clone(),
                                        location.line,
                                        location.column,
                                    ),
                                )
                            })
                            .collect(),
                    );
                    state.status = format!("LSP: {} chiamate nella gerarchia", calls.len());
                }
                Ok(_) => state.status = "LSP: nessuna gerarchia di chiamate".to_string(),
                Err(error) => {
                    state.status = format!("LSP gerarchia: {}", lsp_error_hint(&error));
                }
            }
        }
        Msg::LspCommandDone(title, result) => {
            state.lsp_running = false;
            match result {
                Ok(workspace) => {
                    let mut changed = 0usize;
                    for (path, file_edits) in &workspace.edits {
                        if apply_lsp_edits(state, path, file_edits) {
                            changed += 1;
                        }
                    }
                    changed += apply_workspace_resources(state, &workspace.resources);
                    if changed > 0 {
                        state.status = format!("Azione «{title}» eseguita ({changed} modifiche)");
                    } else {
                        state.status = format!("Azione «{title}» eseguita");
                    }
                }
                Err(error) => {
                    state.status = format!("LSP comando: {}", lsp_error_hint(&error));
                }
            }
            state.update_editor_diagnostics();
        }
        Msg::LspSemanticDebounce(generation) => {
            if generation == state.lsp_semantic_generation {
                return Task::batch([request_semantic_active(state), request_inlay_active(state)]);
            }
        }
        Msg::LspSemanticDone(tab, revision, result) => {
            if state.lsp_semantic_pending.get(&tab) == Some(&revision) {
                state.lsp_semantic_pending.remove(&tab);
            }
            if state
                .lsp_semantic_cache
                .get(&tab)
                .is_some_and(|(cached, _)| *cached > revision)
            {
                return Task::none();
            }
            let tokens = result.unwrap_or_default();
            state.lsp_semantic_cache.insert(tab, (revision, tokens));
            if state.active() == Some(tab) {
                if state
                    .documents
                    .get(&tab)
                    .is_some_and(|editor| editor.revision() == revision)
                {
                    apply_semantic_tokens(state, tab);
                } else {
                    return request_semantic_active(state);
                }
            }
        }
        Msg::LspInlayDone(tab, revision, result) => {
            if state.lsp_inlay_pending.get(&tab) == Some(&revision) {
                state.lsp_inlay_pending.remove(&tab);
            }
            if state
                .lsp_inlay_cache
                .get(&tab)
                .is_some_and(|(cached, _)| *cached > revision)
            {
                return Task::none();
            }
            let hints = result.unwrap_or_default();
            state.lsp_inlay_cache.insert(tab, (revision, hints));
            if state.active() == Some(tab) {
                if state
                    .documents
                    .get(&tab)
                    .is_some_and(|editor| editor.revision() == revision)
                {
                    apply_inlay_hints(state, tab);
                } else {
                    return request_inlay_active(state);
                }
            }
        }
        Msg::LspOutlineDone(tab, revision, result) => {
            let symbols = result.unwrap_or_default();
            if state.lsp_outline_pending.get(&tab) == Some(&revision) {
                state.lsp_outline_pending.remove(&tab);
            }
            if state
                .lsp_outline_cache
                .get(&tab)
                .is_some_and(|(cached, _)| *cached > revision)
            {
                return Task::none();
            }
            state.lsp_outline_cache.insert(tab, (revision, symbols));
            if state.active() == Some(tab) {
                state.outline_cache.remove(&tab);
                state.refresh_outline();
            }
        }
        Msg::WorkspaceSymbolsDone(symbols) => {
            state.lsp_running = false;
            state.goto_lsp_symbols = symbols
                .into_iter()
                .map(|symbol| {
                    GotoTarget::symbol(
                        format!("{} ({})", symbol.name, symbol.kind),
                        Some(symbol.path),
                        symbol.line,
                    )
                })
                .collect();
            state.goto_cache_generation = state.goto_cache_generation.wrapping_add(1);
        }
        Msg::GotoLspDebounce(generation) => {
            if generation == state.goto_lsp_generation
                && let Some((server, path, text, _, _)) = lsp_context(state)
            {
                let query = state.goto_anything_query.trim().to_string();
                if query.len() >= 3 {
                    state.lsp_running = true;
                    return Task::perform(
                        async move {
                            oxi_lsp::workspace_symbols(
                                &server,
                                &path,
                                &text,
                                &query,
                                Duration::from_secs(6),
                            )
                            .unwrap_or_default()
                        },
                        Msg::WorkspaceSymbolsDone,
                    );
                }
            }
        }
        Msg::OpenLocation(path, line, column) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            if state.open_path_at(path.clone(), line, column) {
                state.status = format!("Aperto {}", path.display());
            }
        }
        Msg::LspDefinitionDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(locations) if locations.len() == 1 => {
                    let first = locations.into_iter().next().expect("len 1");
                    state.open_path_at(first.file, first.line, first.column);
                    state.status = "LSP: definizione trovata".to_string();
                }
                Ok(locations) if !locations.is_empty() => {
                    show_popup(
                        state,
                        locations
                            .iter()
                            .map(|location| {
                                PopupItem::Item(
                                    format!(
                                        "{}:{}:{}",
                                        location.file.display(),
                                        location.line,
                                        location.column
                                    ),
                                    Msg::OpenLocation(
                                        location.file.clone(),
                                        location.line,
                                        location.column,
                                    ),
                                )
                            })
                            .collect(),
                    );
                    state.status =
                        format!("LSP: {} definizioni, scegli quella giusta", locations.len());
                }
                Ok(_) => state.status = "LSP: nessuna definizione".to_string(),
                Err(error) => state.status = format!("LSP definizione: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspReferencesDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(locations) if locations.len() == 1 => {
                    let first = locations.into_iter().next().expect("len 1");
                    state.open_path_at(first.file, first.line, first.column);
                    state.status = "LSP: 1 riferimento".to_string();
                }
                Ok(locations) if !locations.is_empty() => {
                    show_popup(
                        state,
                        locations
                            .iter()
                            .map(|location| {
                                PopupItem::Item(
                                    format!(
                                        "{}:{}:{}",
                                        location.file.display(),
                                        location.line,
                                        location.column
                                    ),
                                    Msg::OpenLocation(
                                        location.file.clone(),
                                        location.line,
                                        location.column,
                                    ),
                                )
                            })
                            .collect(),
                    );
                    state.status = format!("LSP: {} riferimenti", locations.len());
                }
                Ok(_) => state.status = "LSP: nessun riferimento".to_string(),
                Err(error) => state.status = format!("LSP riferimenti: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspRenameDone(result) => {
            state.lsp_running = false;
            match result {
                Ok(files) if !files.is_empty() => {
                    let mut changed = 0usize;
                    for (path, edits) in &files {
                        if apply_lsp_edits(state, path, edits) {
                            changed += 1;
                        }
                    }
                    state.status = format!("LSP: rinominato in {changed} file");
                }
                Ok(_) => state.status = "LSP: nessuna modifica da rinomina".to_string(),
                Err(error) => state.status = format!("LSP rinomina: {}", lsp_error_hint(&error)),
            }
        }
        Msg::LspFormatDone(path, result) => {
            state.lsp_running = false;
            match result {
                Ok(edits) if !edits.is_empty() => {
                    if apply_lsp_edits_in_open_tab(state, &path, &edits) {
                        state.status =
                            format!("LSP: documento formattato ({} modifiche)", edits.len());
                    } else {
                        state.status = "LSP: formattazione senza effetto".to_string();
                    }
                }
                Ok(_) => state.status = "LSP: nessuna modifica di formattazione".to_string(),
                Err(error) => {
                    state.status = format!("LSP formattazione: {}", lsp_error_hint(&error))
                }
            }
        }
        Msg::BuildEditDebounce(generation) => {
            if generation == state.build_edit_generation && state.settings.trigger_on_edit() {
                return start_build(state);
            }
        }
        Msg::UpdateCheckDone(result) => {
            let versione = env!("OXIPAD_VERSION");
            match result {
                Ok(release) if state.update_installed.as_deref() == Some(release.tag.as_str()) => {
                    show_restart_prompt(state, &release.tag);
                    return Task::none();
                }
                Ok(release)
                    if crate::updater::compare_release(&release.tag, versione)
                        .is_some_and(|order| order != std::cmp::Ordering::Greater) =>
                {
                    let tag = &release.tag;
                    let url = &release.url;
                    let body = if crate::updater::compare_release(tag, versione)
                        == Some(std::cmp::Ordering::Equal)
                    {
                        format!("OxiPad {versione} è l'ultima release ({tag}).\n\n{url}")
                    } else {
                        format!(
                            "OxiPad {versione} è più recente dell'ultima release pubblicata ({tag}): nessun aggiornamento.\n\n{url}"
                        )
                    };
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
                Ok(ReleaseInfo {
                    tag,
                    url,
                    asset: Some(asset),
                    notes,
                }) => {
                    if asset.sig_url.is_none() || asset.sha_url.is_none() {
                        state.info = Some((
                            "Controlla aggiornamenti".to_string(),
                            format!(
                                "OxiPad {versione}: la release {tag} non pubblica la firma \
                                 Ed25519 dell'aggiornamento: installazione rifiutata.\n\n{url}"
                            ),
                        ));
                        state.status = format!("Aggiornamento {tag} non firmato");
                        return Task::none();
                    }
                    let megabytes = asset.size.div_ceil(1024 * 1024);
                    state.pending_update = Some(PendingUpdate {
                        tag: tag.clone(),
                        asset,
                    });
                    let notes = crate::updater::notes_excerpt(&notes);
                    let notes = if notes.is_empty() {
                        String::new()
                    } else {
                        format!("{notes}\n\n")
                    };
                    state.prompt = Some(Prompt {
                        title: format!("Aggiornamento {tag} disponibile"),
                        hint: format!(
                            "OxiPad {versione} → {tag} ({megabytes} MB)\n\n{notes}\
                             Il download viene verificato (firma Ed25519, SHA-256 e avvio di prova) \
                             prima di sostituire la versione installata; poi puoi scegliere quando \
                             riavviare.\n\n{url}"
                        ),
                        value: String::new(),
                        kind: PromptKind::UpdateInstall,
                    });
                    state.set_editor_keyboard(false);
                    state.status = format!("Aggiornamento {tag} disponibile");
                    return Task::none();
                }
                Ok(ReleaseInfo { tag, url, .. }) => {
                    let body = format!(
                        "OxiPad {versione}: disponibile la release {tag}, ma nessun \
                         binario scaricabile per questa piattaforma.\n\n{url}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
                Err(UpdateCheckError::NoRelease) => {
                    let body = format!(
                        "OxiPad {versione}: nessuna release disponibile (il repository potrebbe non avere release, oppure è privato e richiede autenticazione).\n\n{OXI_RELEASES_URL}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
                Err(UpdateCheckError::Failed(error)) => {
                    let body = format!(
                        "Controllo non riuscito ({error}).\nPuoi verificare manualmente:\n{OXI_RELEASES_URL}"
                    );
                    state.info = Some(("Controlla aggiornamenti".to_string(), body));
                }
            }
            state.status = "Aggiornamenti verificati".to_string();
        }
        Msg::UpdateDownloadStream(event) => match event {
            UpdateEvent::Progress(received, total) => {
                state.status = if total > 0 {
                    format!(
                        "Scaricamento aggiornamento… {}%",
                        (received * 100).div_ceil(total.max(1)).min(100)
                    )
                } else {
                    format!("Scaricamento aggiornamento… {} KB", received / 1024)
                };
            }
            UpdateEvent::Done(Ok((tag, path))) => {
                let installed = crate::updater::installed_exe()
                    .and_then(|exe| crate::updater::install(&path, &exe, &tag));
                match installed {
                    Ok(()) => {
                        state.update_installed = Some(tag.clone());
                        show_restart_prompt(state, &tag);
                    }
                    Err(error) => {
                        let _ = std::fs::remove_file(&path);
                        state.status = format!("Aggiornamento non applicato: {error}");
                        state.info = Some((
                            "Controlla aggiornamenti".to_string(),
                            format!(
                                "Aggiornamento non applicato: {error}\n\nLa versione installata non è stata modificata."
                            ),
                        ));
                    }
                }
            }
            UpdateEvent::Done(Err(error)) => {
                state.status = format!("Scaricamento aggiornamento fallito: {error}");
            }
        },
        Msg::SpellRefresh(generation) => {
            if generation == state.spell_edit_generation && state.settings.spell_check() {
                return spell_task_background(state);
            }
        }
        Msg::Spell(edit) => return spell::update(state, edit),
        Msg::Incremental(edit) => incremental::update(state, edit),
        Msg::SpellDone(tab, result, announce) => match result {
            Ok(words) if state.active() != Some(tab) || !state.settings.spell_check() => {
                // Risultato di una scheda non più attiva o controllo ormai
                // disattivato: scartato.
                let _ = words;
            }
            Ok(words) => {
                // Come upstream: niente acronimi tutti-maiuscoli né parole
                // corte, e via quelle utente/ignorate in sessione.
                let user: std::collections::HashSet<String> = state
                    .settings
                    .spell_user_words()
                    .iter()
                    .map(|w| w.to_lowercase())
                    .collect();
                let mut seen: std::collections::BTreeMap<String, usize> =
                    std::collections::BTreeMap::new();
                for word in words.lines().map(str::trim).filter(|word| !word.is_empty()) {
                    let lower = word.to_lowercase();
                    if word.chars().count() < 3
                        || word.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
                            && word.chars().any(|c| c.is_alphabetic())
                        || user.contains(&lower)
                        || state.spell_ignored.contains(&lower)
                    {
                        continue;
                    }
                    *seen.entry(word.to_string()).or_insert(0) += 1;
                }
                state.spell_words = seen.keys().cloned().collect();
                if announce {
                    state.status = match seen.len() {
                        0 => "Ortografia: nessun errore".to_string(),
                        total => format!("Ortografia: {total} parole da rivedere"),
                    };
                }
                // I nuovi verdeti devono comparire subito, senza aspettare
                // la finestra di throttle della scansione diagnostica.
                state.spell_last_run = None;
                state.update_editor_diagnostics();
            }
            Err(error) => {
                if state.active() == Some(tab) && announce {
                    state.status = format!("Ortografia: {error}");
                }
            }
        },
        Msg::CompletionPick(index) => {
            state.accept_completion(index);
            state.set_editor_keyboard(true);
        }
        Msg::SpreadsheetSelect(row, col) => {
            state.spreadsheet_selection = Some((row, col));
            if let Some(tab) = state.active()
                && let Some((_, table)) = state.spreadsheet_cache.get(&tab)
            {
                state.spreadsheet_cell = table
                    .rows
                    .get(row)
                    .and_then(|line| line.get(col))
                    .cloned()
                    .unwrap_or_default();
            }
        }
        Msg::SpreadsheetInput(value) => state.spreadsheet_cell = value,
        Msg::SpreadsheetCommit => {
            if let Some((row, col)) = state.spreadsheet_selection {
                let value = state.spreadsheet_cell.clone();
                state.update_spreadsheet_table(|table| {
                    if table.rows.len() <= row {
                        table.rows.resize(row + 1, Vec::new());
                    }
                    if table.rows[row].len() <= col {
                        table.rows[row].resize(col + 1, String::new());
                    }
                    table.rows[row][col] = value;
                });
            }
        }
        Msg::SpreadsheetAddRow => {
            state.update_spreadsheet_table(|table| {
                table.rows.push(vec![String::new(); table.column_count()]);
            });
        }
        Msg::SpreadsheetAddColumn => {
            state.update_spreadsheet_table(|table| {
                for row in &mut table.rows {
                    row.push(String::new());
                }
            });
        }
        Msg::SpreadsheetDeleteRow => {
            if let Some((row, _)) = state.spreadsheet_selection {
                state.update_spreadsheet_table(|table| {
                    if row < table.rows.len() {
                        table.rows.remove(row);
                    }
                });
                state.spreadsheet_selection = None;
                state.spreadsheet_cell.clear();
            }
        }
        Msg::SpreadsheetDeleteColumn => {
            if let Some((_, col)) = state.spreadsheet_selection {
                state.update_spreadsheet_table(|table| {
                    for row in &mut table.rows {
                        if col < row.len() {
                            row.remove(col);
                        }
                    }
                });
                state.spreadsheet_selection = None;
                state.spreadsheet_cell.clear();
            }
        }
        Msg::SpreadsheetDelimiter(delimiter) => {
            state.update_spreadsheet_table(|table| table.delimiter = delimiter);
        }
        Msg::SpreadsheetSave => {
            if state.commit_spreadsheet().is_ok() {
                state.save_active();
            }
        }
        Msg::SpreadsheetSaveAs => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            if state.commit_spreadsheet().is_err() {
                return Task::none();
            }
            let source = state.spreadsheet_sources.get(&tab).cloned();
            let current = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|entry| entry.id == tab)
                .and_then(|entry| entry.path.clone());
            let stem = source
                .as_ref()
                .or(current.as_ref())
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "foglio".to_string());
            return Task::perform(save_table_dialog(stem), move |path| {
                Msg::SpreadsheetSaveAsPicked(tab, path)
            });
        }
        Msg::SpreadsheetSaveAsPicked(tab, path) => {
            let Some(mut path) = path else {
                state.status = "Salvataggio foglio annullato".to_string();
                return Task::none();
            };
            let extension = path
                .extension()
                .and_then(OsStr::to_str)
                .map(str::to_ascii_lowercase)
                .unwrap_or_else(|| "csv".to_string());
            let delimiter = if extension == "tsv" { '\t' } else { ',' };
            if extension != "csv" && extension != "tsv" {
                path.set_extension("csv");
            }
            state.model.apply(Command::ActivateTab(tab));
            state.model.apply(Command::SetPath {
                tab,
                path: path.clone(),
            });
            state.spreadsheet_sources.remove(&tab);
            if let Some((_, table)) = state.spreadsheet_cache.get_mut(&tab) {
                table.delimiter = delimiter;
            }
            if state.commit_spreadsheet().is_err() {
                state.status = "Impossibile applicare il delimitatore al foglio".to_string();
                return Task::none();
            }
            state.save_active();
            state.status = format!("Foglio salvato come {}", path.display());
        }
        Msg::SpreadsheetImport => {
            return Task::perform(open_sheet_dialog(), Msg::SpreadsheetImported);
        }
        Msg::SpreadsheetImported(path) => {
            if let Some(path) = path {
                let extension = path
                    .extension()
                    .and_then(OsStr::to_str)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if matches!(extension.as_str(), "xlsx" | "xls" | "ods" | "xlsb") {
                    match oxi_spreadsheet::parse_workbook(&path) {
                        Ok(table) => {
                            let text = table.to_delimited();
                            state.model.apply(Command::NewUntitled);
                            let Some(tab) = state.model.snapshot().tabs.last().map(|tab| tab.id)
                            else {
                                return Task::none();
                            };
                            let mut editor = Editor::from_text(&text);
                            state.settings.apply(&mut editor);
                            editor.set_keyboard_enabled(state.editor_keyboard);
                            let revision = editor.revision();
                            state
                                .doc_stats
                                .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
                            state.documents.insert(tab, editor);
                            state.spreadsheet_imported.insert(tab);
                            state.spreadsheet_sources.insert(tab, path.clone());
                            state.spreadsheet_cache.insert(tab, (revision, table));
                            state.model.apply(Command::SetModified {
                                tab,
                                modified: true,
                            });
                            state.panels.bottom_open = true;
                            state.panels.bottom_tab = 4;
                            // Dati (15) spostato fuori da Bottom: riapri sul posto.
                            if state.panels.has_dock_layout() {
                                state.panels.activate_panel(15);
                            }
                            state.status = format!("Importati i valori di {}", path.display());
                        }
                        Err(error) => {
                            state.status = format!("Import {}: {error}", path.display());
                        }
                    }
                } else {
                    let events = state.open_paths(vec![path]);
                    state.handle_events(events);
                    state.panels.bottom_open = true;
                    state.panels.bottom_tab = 4;
                    if state.panels.has_dock_layout() {
                        state.panels.activate_panel(15);
                    }
                    state.refresh_spreadsheet();
                }
            }
        }
        Msg::SaveSpreadsheetConfirm => {
            let Some(tab) = state.pending_spreadsheet_save.take() else {
                return Task::none();
            };
            let source = state.spreadsheet_sources.get(&tab).cloned();
            let stem = source
                .as_ref()
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "foglio".to_string());
            return Task::perform(save_csv_dialog(format!("{stem}.csv")), move |path| {
                Msg::SaveSpreadsheetPicked(tab, path)
            });
        }
        Msg::SaveSpreadsheetCancel => {
            state.pending_spreadsheet_save = None;
            state.status = "Salvataggio annullato".to_string();
        }
        Msg::SaveSpreadsheetPicked(tab, path) => {
            if let Some(path) = path {
                let mut path = path;
                if path.extension().and_then(OsStr::to_str) != Some("csv") {
                    path.set_extension("csv");
                }
                state.model.apply(Command::ActivateTab(tab));
                state.model.apply(Command::SetPath {
                    tab,
                    path: path.clone(),
                });
                state.spreadsheet_sources.remove(&tab);
                state.save_active();
                state.status = format!(
                    "Salvato solo CSV: {}. Formule, formattazione e più fogli non sono conservati.",
                    path.display()
                );
            }
        }
        Msg::SaveOdtConfirm => {
            let Some(tab) = state.pending_odt_save.take() else {
                return Task::none();
            };
            let source = state.odt_sources.get(&tab).cloned();
            let stem = source
                .as_ref()
                .and_then(|path| path.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "documento".to_string());
            return Task::perform(save_markdown_dialog(format!("{stem}.md")), move |path| {
                Msg::SaveOdtPicked(tab, path)
            });
        }
        Msg::SaveOdtCancel => {
            state.pending_odt_save = None;
            state.status = "Salvataggio annullato".to_string();
        }
        Msg::SaveOdtPicked(tab, path) => {
            if let Some(path) = path {
                let mut path = path;
                if path.extension().and_then(OsStr::to_str) != Some("md") {
                    path.set_extension("md");
                }
                state.model.apply(Command::ActivateTab(tab));
                state.model.apply(Command::SetPath {
                    tab,
                    path: path.clone(),
                });
                state.odt_sources.remove(&tab);
                state.save_active();
                state.status = format!(
                    "Salvato come Markdown: {}. Formattazione ODT originale non conservata.",
                    path.display()
                );
            }
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}

/// Dialogo «Riavvia ora / Più tardi» dopo l'installazione.
fn show_restart_prompt(state: &mut State, tag: &str) {
    state.prompt = Some(Prompt {
        title: format!("OxiPad {tag} installato"),
        hint: "Riavvia ora per usare la nuova versione: sessione e documenti non salvati vengono ripristinati. Con «Più tardi» la nuova versione parte al prossimo avvio.".to_string(),
        value: String::new(),
        kind: PromptKind::UpdateRestart,
    });
    state.set_editor_keyboard(false);
    state.status = format!("OxiPad {tag} installato: riavvia per usarlo");
}

/// Riavvio dopo l'aggiornamento: salva la sessione (documenti non salvati
/// inclusi), avvia la nuova versione e chiude questa.
pub(crate) fn restart_after_update(state: &mut State) -> Task<Msg> {
    state.save_workspace();
    recovery::clear();
    match crate::updater::installed_exe()
        .and_then(|exe| crate::updater::spawn_successor(&exe).map_err(|error| error.to_string()))
    {
        Ok(()) => iced::exit(),
        Err(error) => {
            state.status = format!("Riavvio non riuscito ({error}): riavvia OxiPad a mano");
            Task::none()
        }
    }
}
