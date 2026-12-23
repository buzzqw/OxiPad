//! Richieste LSP, wikilink, LanguageTool e ortografia legati al cursore.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// Le chiamate `oxi_lsp` (processo server, handshake, attesa risposta)
/// e il controllo ortografico sono bloccanti: girano su un thread
/// dedicato, non su un worker dell'executor asincrono dell'interfaccia.
async fn lsp_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
}

/// Comando LSP configurato per il linguaggio del file, se presente.
pub(crate) fn lsp_command_override(state: &State, path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    state.settings.lsp_command_override(&extension)
}

/// Server LSP per il file, tenendo conto degli override per linguaggio.
pub(crate) fn lsp_server_for(state: &State, path: &Path) -> Option<LspServer> {
    LspServer::for_path_with_command(path, lsp_command_override(state, path).as_deref())
}

/// Vero se il programma del server è eseguibile (PATH o percorso assoluto).
pub(crate) fn server_installed(program: &str) -> bool {
    if program.contains('/') || program.contains('\\') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// LSP attivo automaticamente per il file: la preferenza esplicita vince;
/// con il default (nessuna scelta salvata) si attiva solo se il server è
/// installato, così l'editor non genera errori su macchine senza server.
pub(crate) fn lsp_auto_enabled_for(state: &State, path: &Path) -> bool {
    if !state.settings.autocomplete_enabled() || !state.settings.autocomplete_lsp() {
        return false;
    }
    if state.settings.autocomplete_lsp_explicit() {
        return true;
    }
    lsp_server_for(state, path).is_some_and(|server| server_installed(&server.program))
}

/// Come [`lsp_auto_enabled_for`] per il documento attivo.
pub(crate) fn lsp_auto_enabled(state: &State) -> bool {
    active_path(state).is_some_and(|path| lsp_auto_enabled_for(state, &path))
}

pub(crate) fn lsp_context(state: &State) -> Option<(LspServer, PathBuf, String, u64, u64)> {
    let path = active_path(state)?;
    let server = lsp_server_for(state, &path)?;
    let editor = state.active().and_then(|tab| state.documents.get(&tab))?;
    let (line, column) = editor.lsp_position();
    Some((server, path, editor.text().to_string(), line, column))
}

pub(crate) fn start_lsp_completion(state: &mut State, explicit: bool) -> Task<Msg> {
    if !explicit && (!state.settings.autocomplete_enabled() || !state.settings.autocomplete_lsp()) {
        state.status =
            "Completamento LSP disattivato nelle Preferenze (Autocompletamento)".to_string();
        return Task::none();
    }
    // Come le altre richieste: una sola alla volta (prima il completamento
    // poteva sovrapporsi a sé stesso e a hover/definizione).
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        if explicit {
            state.status = "Nessun server LSP per il documento".to_string();
        }
        return Task::none();
    };
    if !explicit && !lsp_auto_enabled_for(state, &path) {
        return Task::none();
    }
    state.lsp_running = true;
    if explicit {
        state.status = format!("LSP: completion con {}", server.program);
    }
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::completion(&server, &path, &text, line, column, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspCompletionDone,
    )
}

pub(crate) fn start_lsp_hover(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: hover con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::hover(&server, &path, &text, line, column, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspHoverDone,
    )
}

/// Posizione LSP (riga 0-based, colonna in unità UTF-16) per un offset byte.
pub(crate) fn lsp_pos_of(text: &str, byte: usize) -> (u64, u64) {
    let upto = &text[..byte.min(text.len())];
    let line = upto.matches('\n').count() as u64;
    let start = upto.rfind('\n').map_or(0, |i| i + 1);
    (line, upto[start..].encode_utf16().count() as u64)
}

pub(crate) fn start_lsp_code_actions(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, _, _)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    let Some(editor) = state.active_editor() else {
        return Task::none();
    };
    let selection = editor.selection();
    let (start_line, start_column) = lsp_pos_of(&text, selection.anchor.0 as usize);
    let (end_line, end_column) = lsp_pos_of(&text, selection.head.0 as usize);
    // Diagnostiche correnti del documento attivo, nel formato interno LSP:
    // `diagnostic_path` risolve i nomi relativi (log LaTeX) rispetto alla
    // directory del documento e `same_file_path` pareggia symlink/relativi.
    let diagnostics: Vec<oxi_lsp::LspDiagnostic> = state
        .build_diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let file = diagnostic_path(state, diagnostic)?;
            if same_file_path(&file, &path) {
                Some(oxi_lsp::LspDiagnostic {
                    file,
                    line: diagnostic.line.unwrap_or(1) as u64,
                    column: diagnostic.column.unwrap_or(1) as u64,
                    severity: diagnostic.severity.clone(),
                    message: diagnostic.message.clone(),
                    source: diagnostic.source.clone(),
                    code: diagnostic.code.clone(),
                })
            } else {
                None
            }
        })
        .collect();
    state.lsp_running = true;
    state.status = format!("LSP: azioni rapide con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::code_actions(
                    &server,
                    &path,
                    &text,
                    start_line,
                    start_column,
                    end_line,
                    end_column,
                    diagnostics,
                    Duration::from_secs(6),
                )
                .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspCodeActionsDone,
    )
}

pub(crate) fn start_lsp_definition(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: definizione con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::definition(&server, &path, &text, line, column, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspDefinitionDone,
    )
}

pub(crate) fn start_lsp_references(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: riferimenti con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::references(&server, &path, &text, line, column, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspReferencesDone,
    )
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LspNavigation {
    TypeDefinition,
    Implementation,
}

fn start_lsp_navigation(state: &mut State, kind: LspNavigation) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!(
        "LSP: {} con {}",
        match kind {
            LspNavigation::TypeDefinition => "definizione del tipo",
            LspNavigation::Implementation => "implementazione",
        },
        server.program
    );
    Task::perform(
        async move {
            lsp_blocking(move || {
                let result = match kind {
                    LspNavigation::TypeDefinition => oxi_lsp::type_definition(
                        &server,
                        &path,
                        &text,
                        line,
                        column,
                        Duration::from_secs(6),
                    ),
                    LspNavigation::Implementation => oxi_lsp::implementation(
                        &server,
                        &path,
                        &text,
                        line,
                        column,
                        Duration::from_secs(6),
                    ),
                };
                result.map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspDefinitionDone,
    )
}

pub(crate) fn start_lsp_type_definition(state: &mut State) -> Task<Msg> {
    start_lsp_navigation(state, LspNavigation::TypeDefinition)
}

pub(crate) fn start_lsp_implementation(state: &mut State) -> Task<Msg> {
    start_lsp_navigation(state, LspNavigation::Implementation)
}

/// Gerarchia di chiamate della funzione sotto il cursore: raccoglie
/// chiamate entranti e uscenti per il popup di navigazione.
pub(crate) fn start_lsp_call_hierarchy(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: gerarchia chiamate con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                let items = oxi_lsp::prepare_call_hierarchy(
                    &server,
                    &path,
                    &text,
                    line,
                    column,
                    Duration::from_secs(6),
                )
                .map_err(|error| error.to_string())?;
                let mut calls = Vec::new();
                for item in items.iter().take(5) {
                    if let Ok(incoming) = oxi_lsp::incoming_calls(
                        &server,
                        &path,
                        &text,
                        &item.item,
                        Duration::from_secs(6),
                    ) {
                        for (name, location) in incoming {
                            calls.push((format!("← {name}"), location));
                        }
                    }
                    if let Ok(outgoing) = oxi_lsp::outgoing_calls(
                        &server,
                        &path,
                        &text,
                        &item.item,
                        Duration::from_secs(6),
                    ) {
                        for (name, location) in outgoing {
                            calls.push((format!("→ {name}"), location));
                        }
                    }
                }
                Ok(calls)
            })
            .await
        },
        Msg::LspCallHierarchyDone,
    )
}

pub(crate) fn start_lsp_format(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, _, _)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    let tab_size = state.active_tab_width() as u64;
    let insert_spaces = !state.active_use_tabs();
    // Il percorso viaggia con il messaggio: al completamento la scheda
    // attiva può essere un'altra e le modifiche vanno a quella di partenza.
    let done_path = path.clone();
    state.lsp_running = true;
    state.status = format!("LSP: formattazione con {}", server.program);
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::formatting(
                    &server,
                    &path,
                    &text,
                    tab_size,
                    insert_spaces,
                    Duration::from_secs(6),
                )
                .map_err(|error| error.to_string())
            })
            .await
        },
        move |result| Msg::LspFormatDone(done_path, result),
    )
}

pub(crate) fn start_lsp_rename(state: &mut State, new_name: String) -> Task<Msg> {
    if new_name.trim().is_empty() {
        state.status = "Rinomina: nome vuoto".to_string();
        return Task::none();
    }
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: rinomina in {new_name:?}");
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::rename(
                    &server,
                    &path,
                    &text,
                    line,
                    column,
                    &new_name,
                    Duration::from_secs(6),
                )
                .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspRenameDone,
    )
}

/// Classe di evidenziazione per un tipo di token semantico LSP. I tipi
/// senza un colore dedicato restituiscono `None` (resta il colore del lexer).
pub(crate) fn semantic_highlight_class(kind: &str) -> Option<oxi_editor::HighlightClass> {
    use oxi_editor::HighlightClass as Class;
    Some(match kind {
        "namespace" => Class::Namespace,
        "type" | "typeParameter" => Class::KeywordType,
        "class" | "enum" | "interface" | "struct" => Class::Class,
        "property" | "enumMember" | "event" => Class::Builtin,
        "function" | "method" | "macro" => Class::Function,
        "keyword" | "modifier" => Class::Keyword,
        "comment" => Class::CommentLine,
        "string" | "regexp" => Class::String,
        "number" => Class::Number,
        "operator" => Class::Operator,
        "decorator" => Class::Decorator,
        _ => return None,
    })
}

/// Applica all'editor della scheda i token semantici in cache per la sua
/// revisione corrente.
pub(crate) fn apply_semantic_tokens(state: &mut State, tab: TabId) {
    let revision = state.documents.get(&tab).map(Editor::revision);
    let tokens = state
        .lsp_semantic_cache
        .get(&tab)
        .filter(|(cached, _)| Some(*cached) == revision)
        .map(|(_, tokens)| tokens.clone());
    let ranges: Vec<(u64, u64, oxi_editor::HighlightClass)> = tokens
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter_map(|token| {
            semantic_highlight_class(&token.kind)
                .map(|class| (token.start as u64, token.end as u64, class))
        })
        .collect();
    if let Some(editor) = state.documents.get_mut(&tab)
        && editor.semantic_tokens() != ranges.as_slice()
    {
        editor.set_semantic_tokens(ranges);
    }
}

/// Richiesta asincrona dei token semantici per una scheda di codice.
pub(crate) fn start_lsp_semantic(state: &State, tab: TabId, revision: u64) -> Option<Task<Msg>> {
    let path = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)?
        .path
        .clone()?;
    let server = lsp_server_for(state, &path)?;
    let editor = state.documents.get(&tab)?;
    if editor.revision() != revision || editor.len_bytes() > 64 * 1024 * 1024 {
        return None;
    }
    let text = editor.text().to_string();
    Some(Task::perform(
        async move {
            let result = lsp_blocking(move || {
                oxi_lsp::semantic_tokens(&server, &path, &text, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await;
            (tab, revision, result)
        },
        |(tab, revision, result)| Msg::LspSemanticDone(tab, revision, result),
    ))
}

/// Applica la cache semantica della scheda attiva o richiede i token al
/// server se la revisione corrente non è ancora coperta.
pub(crate) fn request_semantic_active(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(revision) = state.documents.get(&tab).map(Editor::revision) else {
        return Task::none();
    };
    let Some(path) = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone())
    else {
        return Task::none();
    };
    let eligible = lsp_auto_enabled_for(state, &path)
        && state.settings.lsp_semantic_tokens()
        && state
            .documents
            .get(&tab)
            .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
        && lsp_server_for(state, &path).is_some();
    if !eligible {
        if let Some(editor) = state.documents.get_mut(&tab)
            && !editor.semantic_tokens().is_empty()
        {
            editor.set_semantic_tokens(Vec::new());
        }
        return Task::none();
    }
    if state
        .lsp_semantic_cache
        .get(&tab)
        .is_some_and(|(cached, _)| *cached == revision)
    {
        apply_semantic_tokens(state, tab);
        return Task::none();
    }
    if state.lsp_semantic_pending.get(&tab) == Some(&revision) {
        return Task::none();
    }
    if let Some(editor) = state.documents.get_mut(&tab)
        && !editor.semantic_tokens().is_empty()
    {
        editor.set_semantic_tokens(Vec::new());
    }
    state.lsp_semantic_pending.insert(tab, revision);
    match start_lsp_semantic(state, tab, revision) {
        Some(task) => task,
        None => {
            state.lsp_semantic_pending.remove(&tab);
            Task::none()
        }
    }
}

/// Tipo locale di un `CompletionItem` LSP (per icone/ordinamento nel popup).
pub(crate) fn lsp_completion_kind(kind: Option<u64>) -> &'static str {
    match kind {
        Some(2) | Some(4) => "method",
        Some(3) => "function",
        Some(5) | Some(10) => "field",
        Some(6) | Some(12) | Some(21) => "variable",
        Some(7) | Some(8) | Some(22) => "class",
        Some(9) => "module",
        Some(13) => "enum",
        Some(14) => "keyword",
        Some(15) => "snippet",
        Some(23) => "event",
        Some(25) => "type",
        _ => "lsp",
    }
}

/// Applica all'editor della scheda gli inlay hint in cache, raggruppati per
/// riga come annotazione a fine riga.
pub(crate) fn apply_inlay_hints(state: &mut State, tab: TabId) {
    let revision = state.documents.get(&tab).map(Editor::revision);
    let hints = state
        .lsp_inlay_cache
        .get(&tab)
        .filter(|(cached, _)| Some(*cached) == revision)
        .map(|(_, hints)| hints.clone());
    let mut per_line: std::collections::BTreeMap<u64, Vec<(u64, String)>> =
        std::collections::BTreeMap::new();
    for hint in hints.unwrap_or_default() {
        per_line
            .entry(hint.line)
            .or_default()
            .push((hint.column, hint.text));
    }
    let rows: Vec<(u64, String)> = per_line
        .into_iter()
        .map(|(line, mut items)| {
            items.sort_by_key(|(column, _)| *column);
            let joined = items
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join(" ");
            let mut text: String = joined.chars().take(90).collect();
            if joined.chars().count() > 90 {
                text.push('…');
            }
            (line, text)
        })
        .collect();
    if let Some(editor) = state.documents.get_mut(&tab)
        && editor.inlay_hints() != rows.as_slice()
    {
        editor.set_inlay_hints(rows);
    }
}

/// Richiesta asincrona degli inlay hint per una scheda di codice.
pub(crate) fn start_lsp_inlay(state: &State, tab: TabId, revision: u64) -> Option<Task<Msg>> {
    let path = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)?
        .path
        .clone()?;
    let server = lsp_server_for(state, &path)?;
    let editor = state.documents.get(&tab)?;
    if editor.revision() != revision || editor.len_bytes() > 64 * 1024 * 1024 {
        return None;
    }
    let text = editor.text().to_string();
    Some(Task::perform(
        async move {
            let result = lsp_blocking(move || {
                oxi_lsp::inlay_hints(&server, &path, &text, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await;
            (tab, revision, result)
        },
        |(tab, revision, result)| Msg::LspInlayDone(tab, revision, result),
    ))
}

/// Applica la cache inlay della scheda attiva o richiede gli hint al server.
pub(crate) fn request_inlay_active(state: &mut State) -> Task<Msg> {
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(revision) = state.documents.get(&tab).map(Editor::revision) else {
        return Task::none();
    };
    let Some(path) = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone())
    else {
        return Task::none();
    };
    let eligible = lsp_auto_enabled_for(state, &path)
        && state.settings.lsp_inlay_hints()
        && state
            .documents
            .get(&tab)
            .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
        && lsp_server_for(state, &path).is_some();
    if !eligible {
        if let Some(editor) = state.documents.get_mut(&tab)
            && !editor.inlay_hints().is_empty()
        {
            editor.set_inlay_hints(Vec::new());
        }
        return Task::none();
    }
    if state
        .lsp_inlay_cache
        .get(&tab)
        .is_some_and(|(cached, _)| *cached == revision)
    {
        apply_inlay_hints(state, tab);
        return Task::none();
    }
    if state.lsp_inlay_pending.get(&tab) == Some(&revision) {
        return Task::none();
    }
    if let Some(editor) = state.documents.get_mut(&tab)
        && !editor.inlay_hints().is_empty()
    {
        editor.set_inlay_hints(Vec::new());
    }
    state.lsp_inlay_pending.insert(tab, revision);
    match start_lsp_inlay(state, tab, revision) {
        Some(task) => task,
        None => {
            state.lsp_inlay_pending.remove(&tab);
            Task::none()
        }
    }
}

/// Caratteri che aprono il completamento LSP nei file di codice: accesso a
/// membri/campi (`.`, `->`, `::`), percorsi (`/`) e stringhe (virgolette).
pub(crate) fn lsp_completion_trigger(text: &str) -> bool {
    text.chars().count() == 1
        && text
            .chars()
            .next()
            .is_some_and(|ch| matches!(ch, '.' | '>' | ':' | '/' | '"' | '\''))
}

/// Hover LSP automatico sotto il puntatore: azzera il tooltip corrente,
/// incrementa la generazione e, se il documento è di codice con LSP attivo,
/// programma la richiesta dopo un breve debounce.
pub(crate) fn update_lsp_hover(state: &mut State, line: u64, column: u64) -> Task<Msg> {
    state.lsp_hover = None;
    state.lsp_hover_generation = state.lsp_hover_generation.wrapping_add(1);
    let generation = state.lsp_hover_generation;
    if line == u64::MAX {
        state.lsp_hover_cell = None;
        return Task::none();
    }
    let Some(tab) = state.active() else {
        state.lsp_hover_cell = None;
        return Task::none();
    };
    let path = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone());
    let can_hover = state
        .documents
        .get(&tab)
        .is_some_and(|editor| matches!(editor.highlight_mode(), HighlightMode::Code(_)))
        && path
            .as_deref()
            .is_some_and(|path| lsp_auto_enabled_for(state, path))
        && !state.lsp_running;
    let has_server = path
        .as_deref()
        .and_then(|path| lsp_server_for(state, path))
        .is_some();
    if !can_hover || !has_server {
        state.lsp_hover_cell = None;
        return Task::none();
    }
    state.lsp_hover_cell = Some((line, column));
    if tokio::runtime::Handle::try_current().is_err() {
        return Task::none();
    }
    Task::perform(tokio::time::sleep(Duration::from_millis(250)), move |()| {
        Msg::LspHoverAutoDebounce(generation)
    })
}

/// Esegue la richiesta `textDocument/hover` per la cella sotto il puntatore.
pub(crate) fn start_lsp_hover_auto(state: &State, generation: u64) -> Task<Msg> {
    if generation != state.lsp_hover_generation || state.lsp_running {
        return Task::none();
    }
    let Some((line, column)) = state.lsp_hover_cell else {
        return Task::none();
    };
    let Some(tab) = state.active() else {
        return Task::none();
    };
    let Some(editor) = state.documents.get(&tab) else {
        return Task::none();
    };
    let Some(path) = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.path.clone())
    else {
        return Task::none();
    };
    let Some(server) = lsp_server_for(state, &path) else {
        return Task::none();
    };
    let text = editor.text().to_string();
    let offset = editor.offset_for(line, column).0 as usize;
    let (line, column) = lsp_pos_of(&text, offset);
    Task::perform(
        async move {
            let result = lsp_blocking(move || {
                oxi_lsp::hover(&server, &path, &text, line, column, Duration::from_secs(4))
                    .map_err(|error| error.to_string())
            })
            .await;
            (generation, result)
        },
        |(generation, result)| Msg::LspHoverAutoDone(generation, result),
    )
}

/// Firma leggibile per la barra di stato: etichetta, parametro attivo e
/// prima riga di documentazione.
pub(crate) fn format_signature_help(help: &oxi_lsp::SignatureHelp) -> String {
    let Some(first) = help.signatures.first() else {
        return String::new();
    };
    let index = help
        .active_signature
        .map_or(0, |value| value as usize)
        .min(help.signatures.len() - 1);
    let signature = help.signatures.get(index).unwrap_or(first);
    let mut text = format!("LSP: {}", signature.label);
    if let Some(active) = help.active_parameter
        && let Some(parameter) = signature.parameters.get(active as usize)
        && !parameter.label.is_empty()
    {
        text.push_str(&format!(" — parametro {}: {}", active + 1, parameter.label));
    }
    if let Some(documentation) = &signature.documentation
        && let Some(line) = documentation
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
    {
        text.push_str(" — ");
        text.push_str(line);
    }
    text
}

/// Signature help alla posizione del cursore, richiesta mentre si digita
/// `(` o `,` nei file di codice (con LSP attivo).
pub(crate) fn start_lsp_signature(state: &mut State) -> Task<Msg> {
    if state.lsp_running {
        return Task::none();
    }
    let Some((server, path, text, line, column)) = lsp_context(state) else {
        return Task::none();
    };
    if !lsp_auto_enabled_for(state, &path) {
        return Task::none();
    }
    state.lsp_running = true;
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::signature_help(&server, &path, &text, line, column, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspSignatureDone,
    )
}

/// Richiesta asincrona dei simboli documento per la Function List di una
/// scheda di codice. Non usa `lsp_running` (è in sottofondo e non blocca i
/// comandi interattivi); il risultato arriva con `Msg::LspOutlineDone`.
pub(crate) fn start_lsp_outline(state: &State, tab: TabId, revision: u64) -> Option<Task<Msg>> {
    let path = state
        .model
        .snapshot()
        .tabs
        .iter()
        .find(|entry| entry.id == tab)?
        .path
        .clone()?;
    let server = lsp_server_for(state, &path)?;
    let editor = state.documents.get(&tab)?;
    if editor.revision() != revision || editor.len_bytes() > 64 * 1024 * 1024 {
        return None;
    }
    let text = editor.text().to_string();
    Some(Task::perform(
        async move {
            let result = lsp_blocking(move || {
                oxi_lsp::document_symbols(&server, &path, &text, Duration::from_secs(6))
                    .map_err(|error| error.to_string())
            })
            .await;
            (tab, revision, result)
        },
        |(tab, revision, result)| Msg::LspOutlineDone(tab, revision, result),
    ))
}

/// Esegue un comando LSP (`workspace/executeCommand`) di una code action,
/// applicando le modifiche restituite o inviate con `workspace/applyEdit`.
pub(crate) fn start_lsp_command(
    state: &mut State,
    title: String,
    command: String,
    arguments: serde_json::Value,
) -> Task<Msg> {
    if state.lsp_running {
        state.status = "LSP già in corso".to_string();
        return Task::none();
    }
    let Some((server, path, text, _, _)) = lsp_context(state) else {
        state.status = "Nessun server LSP per il documento".to_string();
        return Task::none();
    };
    state.lsp_running = true;
    state.status = format!("LSP: comando {command}");
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::execute_command_workspace(
                    &server,
                    &path,
                    &text,
                    &command,
                    arguments,
                    Duration::from_secs(10),
                )
                .map_err(|error| error.to_string())
            })
            .await
        },
        move |result| Msg::LspCommandDone(title, result),
    )
}

/// Applica le operazioni su file di un `WorkspaceEdit` (create/rename/delete)
/// confinate al progetto del documento attivo. Restituisce quante ne sono
/// state applicate.
pub(crate) fn apply_workspace_resources(
    state: &mut State,
    resources: &[oxi_lsp::ResourceOperation],
) -> usize {
    let mut applied = 0usize;
    for resource in resources {
        match resource {
            oxi_lsp::ResourceOperation::Create { path, overwrite } => {
                if !lsp_path_allowed(state, path) {
                    continue;
                }
                if path.exists() && (!overwrite || !lsp_discard(state, path)) {
                    continue;
                }
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if fs::write(path, b"").is_ok() {
                    applied += 1;
                }
            }
            oxi_lsp::ResourceOperation::Delete {
                path,
                recursive,
                ignore_if_not_exists,
            } => {
                if !lsp_path_allowed(state, path) {
                    continue;
                }
                if !path.exists() {
                    if *ignore_if_not_exists {
                        applied += 1;
                    }
                    continue;
                }
                // Senza `recursive` una cartella si elimina solo se vuota.
                if path.is_dir()
                    && !*recursive
                    && fs::read_dir(path).map_or(true, |mut entries| entries.next().is_some())
                {
                    continue;
                }
                let tabs = lsp_tabs_under(state, path);
                if lsp_discard(state, path) {
                    for (tab, _) in tabs {
                        let events = state.model.apply(Command::CloseTab {
                            tab,
                            unsaved: UnsavedPolicy::Discard,
                        });
                        state.handle_events(events);
                    }
                    applied += 1;
                }
            }
            oxi_lsp::ResourceOperation::Rename {
                old_path,
                new_path,
                overwrite,
            } => {
                if !lsp_path_allowed(state, old_path) || !lsp_path_allowed(state, new_path) {
                    continue;
                }
                if lsp_is_root(state, old_path)
                    || (new_path.exists() && (!*overwrite || !lsp_discard(state, new_path)))
                {
                    continue;
                }
                if let Some(parent) = new_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if fs::rename(old_path, new_path).is_err() {
                    continue;
                }
                if let Some(tab) = state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|entry| {
                        entry
                            .path
                            .as_deref()
                            .is_some_and(|open| same_file_path(open, old_path))
                    })
                    .map(|entry| entry.id)
                {
                    state.model.apply(Command::SetPath {
                        tab,
                        path: new_path.clone(),
                    });
                }
                applied += 1;
            }
        }
    }
    applied
}

/// Schede aperte sul file `path` o, se è una cartella, su un file al suo
/// interno, con il loro stato «modificato».
fn lsp_tabs_under(state: &State, path: &Path) -> Vec<(TabId, bool)> {
    let Ok(target) = path.canonicalize() else {
        return Vec::new();
    };
    state
        .model
        .snapshot()
        .tabs
        .iter()
        .filter(|entry| {
            entry
                .path
                .as_deref()
                .and_then(|open| open.canonicalize().ok())
                .is_some_and(|open| open.starts_with(&target))
        })
        .map(|entry| (entry.id, entry.modified))
        .collect()
}

/// Vero se `path` è la radice del progetto o una cartella che la contiene.
fn lsp_is_root(state: &State, path: &Path) -> bool {
    active_path(state)
        .and_then(|active| lsp_workspace_root(&active).canonicalize().ok())
        .zip(path.canonicalize().ok())
        .is_none_or(|(root, target)| root.starts_with(target))
}

/// Toglie un file o una cartella per conto del server LSP: nel cestino,
/// mai la radice del progetto e mai ciò che ha modifiche non salvate.
fn lsp_discard(state: &mut State, path: &Path) -> bool {
    if lsp_is_root(state, path)
        || lsp_tabs_under(state, path)
            .iter()
            .any(|(_, modified)| *modified)
    {
        let message = format!(
            "LSP: eliminazione rifiutata (radice del progetto o modifiche non salvate): {}",
            path.display()
        );
        show_toast(state, message, None);
        return false;
    }
    // I test non devono riempire il cestino di chi li esegue.
    #[cfg(test)]
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    #[cfg(not(test))]
    let result = trash::delete(path);
    if let Err(error) = result {
        let message = format!("Errore eliminazione: {error}");
        show_toast(state, message, None);
        return false;
    }
    true
}

/// Confronta percorsi anche quando uno è relativo o passa da un symlink: il
/// server LSP restituisce sempre URI canonici, il modello conserva il percorso
/// con cui il file è stato aperto.
pub(crate) fn same_file_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    a.canonicalize()
        .ok()
        .zip(b.canonicalize().ok())
        .is_some_and(|(a, b)| a == b)
}

/// Radice del progetto per il file attivo: marker comuni risalendo le
/// cartelle; senza marker la cartella del documento.
fn lsp_workspace_root(path: &Path) -> PathBuf {
    let start = path.parent().unwrap_or_else(|| Path::new("."));
    for ancestor in start.ancestors() {
        if [
            "Cargo.toml",
            ".git",
            "pyproject.toml",
            "go.mod",
            "package.json",
            "tsconfig.json",
            "CMakeLists.txt",
            "compile_commands.json",
        ]
        .iter()
        .any(|marker| ancestor.join(marker).exists())
        {
            return ancestor.to_path_buf();
        }
    }
    start.to_path_buf()
}

/// Un edit LSP su disco deve restare dentro il progetto del documento
/// attivo: un server compromesso non deve poter riscrivere `~/.bashrc`.
fn lsp_path_allowed(state: &State, path: &Path) -> bool {
    let Some(active) = active_path(state) else {
        return false;
    };
    let root = lsp_workspace_root(&active);
    let canonical = |p: &Path| -> Option<PathBuf> {
        if p.exists() {
            return p.canonicalize().ok();
        }
        let parent = p.parent()?.canonicalize().ok()?;
        Some(parent.join(p.file_name()?))
    };
    match (canonical(&root), canonical(path)) {
        (Some(root), Some(target)) => target.starts_with(root),
        _ => false,
    }
}

pub(crate) fn apply_lsp_edits(state: &mut State, path: &Path, edits: &[oxi_lsp::TextEdit]) -> bool {
    if !lsp_path_allowed(state, path) {
        state.status = "LSP: modifica fuori dal progetto rifiutata".to_string();
        return false;
    }
    let snapshot = state.model.snapshot();
    if let Some(tab) = snapshot
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_deref()
                .is_some_and(|open| same_file_path(open, path))
        })
        .map(|tab| tab.id)
    {
        if state.active() != Some(tab) {
            state.model.apply(Command::ActivateTab(tab));
        }
        let before = state
            .documents
            .get(&tab)
            .map(|editor| editor.text().to_string())
            .unwrap_or_default();
        state.edit_with(|source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: oxi_lsp::apply_text_edits(source, edits),
                selection: (0, 0),
            })
        });
        return state
            .documents
            .get(&tab)
            .is_some_and(|editor| editor.text() != before);
    }
    // File non aperto: applica su disco.
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let updated = oxi_lsp::apply_text_edits(&text, edits);
    fs::write(path, updated).is_ok()
}

/// Come `apply_lsp_edits`, ma solo per una scheda già aperta e senza
/// attivarla: serve alla formattazione, il cui completamento non deve
/// né cambiare scheda né scrivere su disco se la scheda è stata chiusa
/// nel frattempo.
pub(crate) fn apply_lsp_edits_in_open_tab(
    state: &mut State,
    path: &Path,
    edits: &[oxi_lsp::TextEdit],
) -> bool {
    let snapshot = state.model.snapshot();
    let Some(tab) = snapshot
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_deref()
                .is_some_and(|open| same_file_path(open, path))
        })
        .map(|tab| tab.id)
    else {
        return false;
    };
    let before = state
        .documents
        .get(&tab)
        .map(|editor| editor.text().to_string())
        .unwrap_or_default();
    state.edit_tab(tab, |source, _| {
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text: oxi_lsp::apply_text_edits(source, edits),
            selection: (0, 0),
        })
    });
    state
        .documents
        .get(&tab)
        .is_some_and(|editor| editor.text() != before)
}

pub(crate) fn word_at(text: &str, at: usize) -> Option<(usize, usize, String)> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..at.min(text.len())]
        .char_indices()
        .rev()
        .find(|&(_, c)| !is_word(c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = text[at.min(text.len())..]
        .char_indices()
        .find(|&(_, c)| !is_word(c))
        .map_or(text.len(), |(i, _)| at + i);
    if start >= end {
        return None;
    }
    Some((start, end, text[start..end].to_string()))
}

/// Wikilink `[[target]]`/`[[target|label]]` sulla riga del cursore.
pub(crate) fn wikilink_at_cursor(editor: &oxi_editor::Editor) -> Option<String> {
    let text = editor.text();
    let at = editor.cursor().0 as usize;
    let line_start = text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[at.min(text.len())..]
        .find('\n')
        .map_or(text.len(), |i| at + i);
    let line = &text[line_start..line_end];
    let caret = at - line_start;
    let open = line[..caret].rfind("[[")?;
    let close = line[caret..].find("]]")? + caret;
    let inner = &line[open + 2..close];
    let target = inner.split('|').next().unwrap_or_default().trim();
    (!target.is_empty()).then(|| target.to_string())
}

/// Salto semantico: `\ref{key}` → `\label{key}`; `\cite{key}` → voce `.bib`.
pub(crate) fn semantic_jump_to(state: &mut State, key: &str, is_cite: bool) {
    if state
        .active_editor()
        .is_some_and(|editor| editor.len_bytes() > 64 * 1024 * 1024)
    {
        state.status = "Documento troppo grande per il salto semantico".to_string();
        return;
    }
    let Some((path, text, files)) = state.active_latex_sources() else {
        state.status = "Nessun progetto LaTeX attivo".to_string();
        return;
    };
    if is_cite {
        for file in &files {
            let is_current = path
                .as_ref()
                .is_some_and(|p| p.canonicalize().ok() == file.canonicalize().ok());
            let content = if is_current {
                text.clone()
            } else {
                fs::read_to_string(file).unwrap_or_default()
            };
            if file.extension().is_some_and(|e| e == "bib") {
                for (i, line) in content.lines().enumerate() {
                    if line.contains(&format!("{{{key},")) || line.contains(&format!("{{{key} ")) {
                        if state.open_path_at(file.clone(), i as u64 + 1, 1) {
                            state.status = format!("Voce {key} in {}", file.display());
                        }
                        return;
                    }
                }
            }
        }
        state.status = format!("Voce bibliografica {key} non trovata");
        return;
    }
    let mut sources = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for file in files {
        let canonical = file.canonicalize().unwrap_or_else(|_| file.clone());
        if !seen.insert(canonical) {
            continue;
        }
        let is_current = path
            .as_ref()
            .is_some_and(|p| p.canonicalize().ok() == file.canonicalize().ok());
        let content = if is_current {
            text.clone()
        } else {
            fs::read_to_string(&file).unwrap_or_default()
        };
        sources.push(IndexedSource::new(Some(file), content));
    }
    let index = LatexIndex::build(sources, path.clone());
    match index.definitions.iter().find(|def| def.key == key) {
        Some(def) => match &def.file {
            Some(file) => {
                let label = file.display().to_string();
                if state.open_path_at(file.clone(), def.line as u64 + 1, 1) {
                    state.status = format!("Definizione di {key} in {label}");
                }
            }
            None => {
                if let Some(editor) = state.active_editor_mut() {
                    let at = editor.offset_for(def.line as u64, 0);
                    editor.set_selection(Selection::caret(at));
                    editor.ensure_cursor_visible();
                    state.status = format!("Definizione di {key} in questo file");
                }
            }
        },
        None => state.status = format!("Etichetta {key} non trovata nel progetto"),
    }
}

/// Apre il target di un wikilink Markdown relativo al documento attivo.
pub(crate) fn open_wikilink_target(state: &mut State, target: &str) {
    let Some(dir) =
        active_path(state).and_then(|path| path.parent().map(std::path::Path::to_path_buf))
    else {
        state.status = "Documento senza percorso: wikilink non risolvibile".to_string();
        return;
    };
    let target_path = PathBuf::from(target);
    let mut candidates = vec![dir.join(&target_path)];
    if target_path.extension().is_none() {
        candidates.push(dir.join(format!("{target}.md")));
    }
    match candidates.iter().find(|candidate| candidate.is_file()) {
        Some(found) => {
            if state.open_path_at(found.clone(), 1, 1) {
                state.status = format!("Aperto {target}");
            }
        }
        None => state.status = format!("Wikilink «{target}» non trovato"),
    }
}

/// URL semplice http/https/ftp con host, come `is_url` upstream.
pub(crate) fn is_simple_url(value: &str) -> bool {
    let value = value.trim();
    let Some(rest) = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .or_else(|| value.strip_prefix("ftp://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty() && !value.contains(char::is_whitespace)
}

/// URL immagine: schema valido e percorso con estensione immagine nota.
pub(crate) fn is_image_url_simple(value: &str) -> bool {
    if !is_simple_url(value) {
        return false;
    }
    let path = value
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".bmp", ".ico", ".tif", ".tiff",
    ]
    .iter()
    .any(|ext| path.ends_with(ext))
}

/// Suggerimenti LanguageTool come ondulate ambra.
pub(crate) fn lt_grammar(diags: &[lt_panel::Diag]) -> Vec<oxi_editor::Diagnostic> {
    diags
        .iter()
        .map(|d| oxi_editor::Diagnostic {
            start: d.start as u64,
            end: d.end as u64,
            kind: oxi_editor::DiagKind::Grammar,
        })
        .collect()
}

/// Voci LanguageTool dell'ultimo controllo che toccano il cursore:
/// `(inizio byte, fine byte, messaggio, suggerimenti)`. Il formato è
/// quello di `parse_languagetool_in` nel plugin: `offset N (+L) [regola]
/// messaggio → s1, s2 «…»`; gli offset sono in caratteri del testo.
pub(crate) fn languagetool_entries_at(
    output: &str,
    text: &str,
    caret: usize,
) -> Vec<(usize, usize, String, Vec<String>)> {
    let char_to_byte = |char_offset: usize| -> usize {
        text.char_indices()
            .nth(char_offset)
            .map_or(text.len(), |(byte, _)| byte)
    };
    let mut out = Vec::new();
    for line in output.lines() {
        let Some(rest) = line.strip_prefix("offset ") else {
            continue;
        };
        let Some((off, rest)) = rest.split_once(" (+") else {
            continue;
        };
        let Ok(offset) = off.parse::<usize>() else {
            continue;
        };
        let Some((len, rest)) = rest.split_once(") ") else {
            continue;
        };
        let Ok(length) = len.parse::<usize>() else {
            continue;
        };
        let start = char_to_byte(offset);
        let end = char_to_byte(offset + length);
        if caret < start || caret > end {
            continue;
        }
        let body = rest.split("] ").nth(1).unwrap_or(rest);
        let (message, suggestions) = match body.split_once(" → ") {
            Some((msg, sugg)) => {
                let sugg = sugg
                    .split(" «")
                    .next()
                    .unwrap_or(sugg)
                    .split(", ")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                (msg.trim().to_string(), sugg)
            }
            None => (body.trim().to_string(), Vec::new()),
        };
        out.push((start, end, message, suggestions));
    }
    out
}

pub(crate) fn spell_task(state: &mut State) -> Task<Msg> {
    spell_task_with(state, true)
}

/// Controllo in background dopo una modifica: non tocca la status bar.
pub(crate) fn spell_task_background(state: &mut State) -> Task<Msg> {
    spell_task_with(state, false)
}

fn spell_task_with(state: &mut State, announce: bool) -> Task<Msg> {
    let Some(editor) = state.active_editor() else {
        if announce {
            state.status = "Nessun documento attivo".to_string();
        }
        return Task::none();
    };
    // Tutto fuori dal thread UI: scansione LaTeX, dedup (su un documento
    // grande le occorrenze sono ~15× le parole uniche), filtro della
    // cache verdetti e scrittura del file temporaneo. Solo la prosa:
    // comandi, chiavi e matematica non si controllano.
    let tab = state.active().expect("editor attivo");
    let full_text = editor.text().to_string();
    let revision = editor.revision();
    let user_words: std::collections::HashSet<String> =
        state.settings.spell_user_words().into_iter().collect();
    let language = state.settings.dictionary_language().to_string();
    state.spell_checked_revision = Some((tab, revision));
    state.spell_edit_generation = state.spell_edit_generation.wrapping_add(1);
    if announce {
        state.status = "Controllo ortografico…".to_string();
    }
    Task::perform(
        async move {
            lsp_blocking(move || {
                let mut list: Vec<String> = spell::words(&full_text)
                    .into_iter()
                    .map(|word| word.text)
                    .filter(|word| !user_words.contains(word))
                    .collect();
                list.sort();
                list.dedup();
                let list = spell::filter_known_words(&list, &language);
                if list.is_empty() {
                    return Ok(String::new());
                }
                let dictionary = spell::dictionary(&language);
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_nanos());
                let path = std::env::temp_dir()
                    .join(format!("oxipad-spell-{}-{stamp}.txt", std::process::id()));
                if let Err(error) = fs::write(&path, list.join("\n")) {
                    return Err(error.to_string());
                }
                let output = std::process::Command::new("hunspell")
                    .args(["-l", "-d", dictionary.as_str(), &path.to_string_lossy()])
                    .output();
                let _ = fs::remove_file(&path);
                match output {
                    Ok(output) if output.status.success() => {
                        let text = String::from_utf8_lossy(&output.stdout).into_owned();
                        let unknown: std::collections::HashSet<String> =
                            text.lines().map(str::to_string).collect();
                        spell::remember_known_words(&list, &unknown, &language);
                        Ok(text)
                    }
                    Ok(output) => {
                        let detail = String::from_utf8_lossy(&output.stderr);
                        let detail = detail.trim();
                        Err(if detail.is_empty() {
                            format!("hunspell è uscito con {}", output.status)
                        } else {
                            format!("hunspell ({dictionary}): {detail}")
                        })
                    }
                    Err(error) => Err(error.to_string()),
                }
            })
            .await
        },
        move |result| Msg::SpellDone(tab, result, announce),
    )
}

/// Suggerimento installazione quando il server LSP non si avvia.
pub(crate) fn lsp_error_hint(error: &str) -> String {
    if error.contains("No such file") || error.contains("os error 2") {
        let hint = if error.contains("clangd") {
            "installa clangd (apt install clangd / pacman -S clang)"
        } else if error.contains("rust-analyzer") {
            "installa rust-analyzer (rustup component add rust-analyzer)"
        } else if error.contains("gopls") {
            "installa gopls (go install golang.org/x/tools/gopls@latest)"
        } else if error.contains("typescript-language-server") {
            "installa typescript-language-server (npm i -g typescript-language-server)"
        } else if error.contains("pylsp") {
            "installa pylsp (pip install python-lsp-server)"
        } else if error.contains("texlab") {
            "installa texlab (github.com/latex-lsp/texlab)"
        } else {
            "installa il server LSP per questo linguaggio o imposta OXIPAD_LSP_COMMAND"
        };
        format!("{error} — {hint}")
    } else {
        error.to_string()
    }
}

pub(crate) fn start_lsp(state: &mut State) -> Task<Msg> {
    start_lsp_mode(state, true)
}

/// Diagnostica LSP automatica dopo il salvataggio, quando Autocomplete → LSP
/// è attivo: aggiorna l'elenco errori senza aprire il pannello.
pub(crate) fn lsp_after_save(state: &mut State, path: &Path) {
    if !state.settings.lsp_diagnostics_on_save() || state.lsp_running {
        return;
    }
    if !lsp_auto_enabled_for(state, path) || lsp_server_for(state, path).is_none() {
        return;
    }
    if !active_path(state).is_some_and(|active| same_file_path(&active, path)) {
        return;
    }
    let task = start_lsp_mode(state, false);
    state.background.push(task);
}

fn start_lsp_mode(state: &mut State, announce: bool) -> Task<Msg> {
    if state.lsp_running {
        if announce {
            state.status = "LSP già in corso".to_string();
        }
        return Task::none();
    }
    let Some(path) = active_path(state) else {
        if announce {
            state.status = "Nessun documento attivo".to_string();
        }
        return Task::none();
    };
    let Some(server) = lsp_server_for(state, &path) else {
        if announce {
            state.status = format!("Nessun server LSP per {}", path.display());
        }
        return Task::none();
    };
    let Some(editor) = state.active().and_then(|tab| state.documents.get(&tab)) else {
        if announce {
            state.status = "Nessun documento attivo".to_string();
        }
        return Task::none();
    };
    let text = editor.text().to_string();
    state.lsp_running = true;
    state.lsp_quiet_diagnostics = !announce;
    if announce {
        state.panels.bottom_open = true;
        state.panels.bottom_tab = 0;
        state.status = format!("LSP: avvio {}", server.program);
    }
    Task::perform(
        async move {
            lsp_blocking(move || {
                oxi_lsp::diagnostics(&server, &path, &text, Duration::from_secs(15))
                    .map_err(|error| error.to_string())
            })
            .await
        },
        Msg::LspDone,
    )
}

/// Tipo e icona della Function List per un `SymbolKind` LSP.
fn lsp_symbol_kind(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "Function" => ("function", "𝑓"),
        "Method" | "Constructor" => ("method", "⚙"),
        "Class" | "Struct" => ("class", "🔷"),
        "Enum" => ("enum", "≡"),
        "Interface" | "Trait" => ("interface", "📋"),
        "Module" | "Namespace" | "Package" => ("module", "📦"),
        "Variable" => ("variable", "·"),
        "Constant" => ("const", "·"),
        "Field" | "Property" => ("property", "·"),
        "TypeParameter" => ("type", "🔹"),
        "Event" => ("event", "⚡"),
        _ => ("symbol", "•"),
    }
}

/// Converte i simboli documento LSP in voci della Function List, con la
/// stessa filtrazione dei kind nascosti usata dai preset.
pub(crate) fn lsp_outline_items(
    symbols: &[oxi_lsp::LspSymbol],
    fallback: &Path,
    hidden: &std::collections::HashSet<String>,
) -> Vec<OutlineItem> {
    symbols
        .iter()
        .filter_map(|symbol| {
            let (kind, icon) = lsp_symbol_kind(&symbol.kind);
            if hidden.contains(kind) {
                return None;
            }
            Some(OutlineItem {
                level: symbol.depth.min(8) as u8 + 1,
                kind: kind.to_string(),
                name: format!("{icon} {}", symbol.name),
                line: symbol.line,
                file: if symbol.path.as_os_str().is_empty() {
                    fallback.to_path_buf()
                } else {
                    symbol.path.clone()
                },
            })
        })
        .collect()
}
