//! Compila/Esegui: modalità di compilazione, riesecuzioni, esportazione HTML.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// «Esegui», «Compila» e «Build&View» usano rispettivamente `run`, `compile`
/// e `build` del profilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildMode {
    Run,
    Compile,
    Build,
}

/// biblatex chiede di eseguire BibTeX/Biber, non un altro passaggio del
/// motore: ripetere solo il motore non risolve nulla e può lasciare il
/// documento in un ciclo di riferimenti indefiniti.
fn bibliography_tool_needed(output: &str) -> bool {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)Please\s+(?:\(re\)\s*|re)?run\s+(?:BibTeX|Biber)")
            .expect("espressione costante")
    });
    RE.is_match(output)
}

/// Il log chiede un altro passaggio e il motore non lo fa da sé
/// (`core/build_manager.py`).
pub(crate) fn needs_rerun(command: &str, output: &str) -> bool {
    use std::sync::LazyLock;
    static HINT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)Rerun to get cross-references right|Label\(s\) may have changed|Rerun LaTeX|\(re\)run\s+LaTeX|rerun[^\n]*cross-references",
        )
        .expect("espressione costante")
    });
    static ENGINES: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)\b(pdflatex|xelatex|lualatex|pdftex|xetex|luatex|platex|uplatex|latex)\b",
        )
        .expect("espressione costante")
    });
    drives_engine_directly(command, &ENGINES)
        && !bibliography_tool_needed(output)
        && HINT.is_match(output)
}

fn drives_engine_directly(command: &str, engines: &regex::Regex) -> bool {
    let lower = command.to_ascii_lowercase();
    !["latexmk", "tectonic", "arara"]
        .iter()
        .any(|tool| lower.contains(tool))
        && engines.is_match(command)
}

/// Al primo passaggio senza `.aux` il motore non suggerisce di rieseguire
/// («Rerun…» compare solo se l'`.aux` esisteva già): i riferimenti
/// risultano indefiniti ma le etichette sono ormai nel nuovo `.aux`.
pub(crate) fn undefined_refs_on_first_pass(command: &str, output: &str) -> bool {
    use std::sync::LazyLock;
    static ENGINES: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)\b(pdflatex|xelatex|lualatex|pdftex|xetex|luatex|platex|uplatex|latex)\b",
        )
        .expect("espressione costante")
    });
    drives_engine_directly(command, &ENGINES)
        && !bibliography_tool_needed(output)
        && output.contains("There were undefined references")
}

/// Numero massimo di ripetizioni automatiche.
pub(crate) const MAX_AUTO_RERUNS: u8 = 3;

/// Nota aggiunta all'output quando la pulizia post-build rimuove il
/// `.synctex.gz`: `finish_build` la riconosce nel testo combinato e
/// ripete l'avviso nella riga di stato.
pub(crate) const SYNCTEX_REMOVED_HINT: &str =
    "SyncTeX non disponibile finché non ricompili con .synctex.gz";

pub(crate) fn start_build(state: &mut State) -> Task<Msg> {
    start_build_mode(state, BuildMode::Compile)
}

/// Accoda output al pannello build mantenendo il tetto
/// `build/output_max_lines` (le righe più vecchie cadono).
/// Porta lo scrollable del log in fondo (l'offset viene clampato
/// dal widget all'altezza del contenuto corrente).
/// A ogni avvio di compilazione il pannello Build deve essere
/// visibile: attivo nel suo gruppo nel layout (o alzato nella sua
/// finestra se è staccato), specchi legacy allineati e follow-tail
/// del log riarmato. Restituisce il Task eventuale (focus finestra).
pub(crate) fn ensure_build_panel(state: &mut State) -> Task<Msg> {
    state.panels.bottom_open = true;
    state.panels.bottom_tab = 0;
    if state.panels.has_dock_layout() {
        state.panels.activate_panel(13);
    }
    state.build_log_follow = true;
    if let Some((&id, _)) = state
        .detached_panels
        .iter()
        .find(|(_, detached)| **detached == 13)
    {
        return iced::window::minimize::<Msg>(id, false).chain(iced::window::gain_focus(id));
    }
    Task::none()
}

pub(crate) fn build_log_bottom_task() -> Task<Msg> {
    operation::scroll_to(
        BUILD_LOG_ID,
        iced::widget::scrollable::AbsoluteOffset {
            x: None,
            y: Some(f32::MAX),
        },
    )
}

pub(crate) fn append_build_output(state: &mut State, chunk: &str) {
    state.build_output.push_str(chunk);
    state.build_output_lines += chunk.matches('\n').count();
    let max = state.settings.build_output_max_lines();
    if state.build_output_lines > max {
        let excess = state.build_output_lines - max;
        if let Some((index, _)) = state.build_output.match_indices('\n').nth(excess - 1) {
            state.build_output.drain(..=index);
        }
        state.build_output_lines = max;
    }
}

/// Chiusura di una build (streaming o classica): diagnostiche,
/// verdetto in statusbar e anteprima se il pannello è aperto.
/// Con `streamed` l'output è già stato mostrato in tempo reale.
/// Mostra un toast non modale; stesso testo = solo reset del timer (dedup).
pub(crate) fn show_toast(state: &mut State, text: String, action: Option<Msg>) {
    if matches!(&state.toast, Some((current, _, _)) if *current == text) {
        if let Some((_, shown, _)) = &mut state.toast {
            *shown = Instant::now();
        }
        return;
    }
    state.toast = Some((text, Instant::now(), action.map(Box::new)));
}

/// Durata di un avviso che non chiede una scelta.
pub(crate) const TOAST_TIMEOUT: Duration = Duration::from_secs(6);

/// Avvisi che non scadono da soli: un salvataggio fallito e
/// l'esportazione in corso (che si toglie da sé quando finisce).
pub(crate) fn toast_is_sticky(state: &State) -> bool {
    matches!(
        &state.toast,
        Some((_, _, Some(action))) if matches!(**action, Msg::SaveRetry(..) | Msg::ExportCancel)
    )
}

/// Toglie l'avviso scaduto.
pub(crate) fn expire_toast(state: &mut State) {
    if !toast_is_sticky(state)
        && state
            .toast
            .as_ref()
            .is_some_and(|(_, shown, _)| shown.elapsed() >= TOAST_TIMEOUT)
    {
        state.toast = None;
    }
}

/// Vero se il documento attivo è Markdown (estensione o lingua).
pub(crate) fn is_markdown_document(state: &State) -> bool {
    active_path(state).is_some_and(|path| {
        path.extension()
            .and_then(OsStr::to_str)
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown"))
    }) || state
        .active_editor()
        .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Markdown)
}

/// Chiede se il PDF Markdown va generato dall'anteprima formattata o
/// dal testo del file.
pub(crate) fn ask_markdown_pdf_source(state: &mut State) {
    state.chooser = Some(Chooser {
        title: "Genera PDF dal Markdown".to_string(),
        items: vec![
            "Dall'anteprima (formattato)".to_string(),
            "Dal file di testo (sorgente non formattato)".to_string(),
        ],
        kind: ChooserKind::MarkdownPdf,
        filter: String::new(),
        data: vec!["preview".into(), "text".into()],
    });
    state.set_editor_keyboard(false);
}

/// Nome file proposto per l'esportazione nel formato scelto.
pub(crate) fn export_name_for(state: &State, format: ExportFormat) -> String {
    let stem = active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "documento".to_string());
    format!("{stem}.{}", format.extension())
}

/// Escape minimo per contenuti XML (DOCX/ODT/HTML).
pub(crate) fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// HTML autonomo: Markdown convertito (pulldown-cmark, tabelle GFM),
/// altrimenti testo semplice in un blocco `pre`.
pub(crate) fn export_html(text: &str, markdown_document: bool, title: &str) -> String {
    let body = if markdown_document {
        let mut options = pulldown_cmark::Options::empty();
        options.insert(pulldown_cmark::Options::ENABLE_TABLES);
        options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
        options.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
        let parser = pulldown_cmark::Parser::new_ext(text, options);
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, parser);
        html
    } else {
        format!("<pre>{}</pre>", xml_escape(text))
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"it\"><head><meta charset=\"utf-8\">\
         <title>{}</title><style>body{{font-family:sans-serif;max-width:52rem;\
         margin:2rem auto;line-height:1.5;padding:0 1rem}}\
         pre{{background:#f4f4f4;padding:.8rem;overflow:auto}}\
         code{{font-family:monospace}}</style></head><body>\n{body}\n</body></html>\n",
        xml_escape(title)
    )
}

/// Scrive il PDF generato e apre l'esito nella barra di stato.
pub(crate) fn finish_generated_pdf(state: &mut State, path: &Path, bytes: &[u8]) {
    match crate::write_atomic(path, bytes) {
        Ok(()) => {
            let opened = open_url(&path.to_string_lossy());
            state.status = if opened.starts_with("Impossibile") {
                format!("PDF generato in {} (avviso: {opened})", path.display())
            } else {
                format!("PDF generato in {}", path.display())
            };
        }
        Err(error) => state.status = format!("Generazione PDF non riuscita: {error}"),
    }
}

/// Esegue l'esportazione nel formato scelto e scrive il file.
pub(crate) fn start_export(state: &mut State, format: ExportFormat, path: PathBuf) -> Task<Msg> {
    if format == ExportFormat::Xlsx {
        return export_as::convert_xlsx(state, path);
    }
    let Some(text) = state
        .active_editor()
        .map(|editor| editor.text().to_string())
    else {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    };
    let markdown_document = active_path(state).is_some_and(|path| {
        path.extension()
            .and_then(OsStr::to_str)
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown"))
    });
    let title = active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "documento".to_string());
    let base = active_path(state).and_then(|path| path.parent().map(Path::to_path_buf));
    let bytes: Result<Vec<u8>, String> = match format {
        ExportFormat::Pdf => Ok(if markdown_document {
            markdown_pdf_for(&state.settings, &text, base.as_deref())
        } else {
            page_pdf_for(&state.settings, &text)
        }),
        ExportFormat::Html => Ok(export_html(&text, markdown_document, &title).into_bytes()),
        ExportFormat::Docx | ExportFormat::Odt | ExportFormat::Tex | ExportFormat::Xlsx => {
            return export_as::convert(state, format, path);
        }
    };
    let message =
        match bytes.and_then(|bytes| fs::write(&path, bytes).map_err(|error| error.to_string())) {
            Ok(()) => {
                let note = format!("Esportato {} in {}", format.label(), path.display());
                show_toast(state, note.clone(), None);
                note
            }
            Err(error) => format!("Esportazione non riuscita: {error}"),
        };
    state.status = message.clone();
    Task::perform(async move { message }, Msg::ExportFinished)
}

pub(crate) fn finish_build(
    state: &mut State,
    result: Result<ProcessOutput, String>,
    streamed: bool,
) -> Task<Msg> {
    state.build_running = false;
    let mut succeeded = false;
    match result {
        Ok(output) => {
            succeeded = !output.cancelled && !output.timed_out && output.status == Some(0);
            let text = output.combined();
            if !streamed {
                append_build_output(state, &text);
                if !text.ends_with('\n') && !text.is_empty() {
                    append_build_output(state, "\n");
                }
            }
            let default_file = active_path(state).and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
            state.build_diagnostics = match &state.build_profile_used {
                Some(profile) if profile.error_parser.eq_ignore_ascii_case("latex") => {
                    latex_log_diagnostics(state, profile, &text, default_file.as_deref())
                }
                Some(profile) if !profile.error_regex.is_empty() => parse_profile_diagnostics(
                    &text,
                    &profile.name,
                    default_file.as_deref(),
                    &profile.error_regex,
                    profile.error_file_group,
                    profile.error_line_group,
                    profile.error_column_group,
                ),
                _ => Vec::new(),
            };
            let verdict = if output.cancelled {
                "annullata".to_string()
            } else if output.timed_out {
                "timeout".to_string()
            } else {
                output
                    .status
                    .map_or_else(|| "terminata".to_string(), |code| format!("uscita {code}"))
            };
            // Tradotto qui: dentro «✓ … in 0,9 s — profilo» non è più una voce.
            let verdict = crate::i18n::tr(verdict);
            let synctex_hint = if text.contains(SYNCTEX_REMOVED_HINT) {
                format!(" ({SYNCTEX_REMOVED_HINT})")
            } else {
                String::new()
            };
            state.status = format!(
                "Build {verdict} in {:.1} s{synctex_hint}",
                output.duration.as_secs_f64()
            );
            state.build_status = build_panel::Status::Done(
                succeeded,
                format!(
                    "{verdict} in {:.1} s — {}",
                    output.duration.as_secs_f64(),
                    state
                        .build_profile_used
                        .as_ref()
                        .map_or("typst", |profile| profile.name.as_str())
                ),
            );
            show_toast(state, format!("Build {verdict}"), Some(Msg::BottomTab(0)));
        }
        Err(error) => {
            append_build_output(state, &format!("{error}\n"));
            state.status = format!("Build non avviata: {error}");
            state.build_status = build_panel::Status::Done(false, format!("non avviata: {error}"));
        }
    }
    state.refresh_file_browser();
    if let Some(attempt) = rerun_wanted(state, succeeded) {
        // Prima dell'avvio: la preparazione distingue il primo passaggio
        // dalle riesecuzioni (la bibliografia si elabora solo al primo).
        state.build_reruns = attempt;
        let task = start_build_mode(state, BuildMode::Compile);
        append_build_output(
            state,
            &format!("Riferimenti cambiati: rieseguo LaTeX ({attempt}/{MAX_AUTO_RERUNS})…\n"),
        );
        return task;
    }
    state.build_reruns = 0;
    // Debug richiesto su un binario da compilare: al termine di una build
    // riuscita lo si avvia automaticamente.
    let start_debug = std::mem::take(&mut state.debug_after_build);
    if start_debug && !succeeded {
        state.status = format!("{} — build fallita, debug non avviato", state.status);
    }
    // A fine build il log resta sull'ultima riga utile, sempre.
    state.build_log_follow = true;
    let mut task = build_log_bottom_task();
    if state.panels.right_open {
        task = Task::batch([task, request_pdf_preview(state)]);
    }
    if start_debug && succeeded {
        task = Task::batch([task, debug_session::start(state)]);
    }
    task
}

fn read_log_tail(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let tail = bytes.len().saturating_sub(65_536);
    Some(String::from_utf8_lossy(&bytes[tail..]).into_owned())
}

/// Il prossimo tentativo di riesecuzione, se la build appena finita lo vuole.
pub(crate) fn rerun_wanted(state: &State, succeeded: bool) -> Option<u8> {
    (state.settings.auto_rerun() && succeeded && state.build_reruns < MAX_AUTO_RERUNS)
        .then(|| {
            // Preferisce il `.log` dell'ultimo passaggio: l'output combinato
            // contiene anche i passaggi intermedi (e i loro avvisi ormai
            // superati) e gli strumenti ausiliari.
            let log = match &state.build_log_path {
                Some(path) => read_log_tail(path).unwrap_or_default(),
                None => active_path(state)
                    .and_then(|path| read_log_tail(&path.with_extension("log")))
                    .unwrap_or_default(),
            };
            let output = if log.is_empty() {
                state.build_output.as_str()
            } else {
                log.as_str()
            };
            needs_rerun(&state.build_command_line, output)
                || (state.build_reruns == 0
                    && undefined_refs_on_first_pass(&state.build_command_line, output))
        })
        .filter(|wanted| *wanted)
        .map(|_| state.build_reruns + 1)
}

/// Aggiunge la cartella del documento alle ricerche di BibTeX/Biber: con
/// una `output_directory` (o il ramdisk) i `.bib` restano nella cartella
/// sorgente mentre `.aux`/`.bcf` stanno nella cartella di output.
pub(crate) fn environment_with_bibliography_paths(
    env: &[(String, String)],
    source_dir: &Path,
) -> Vec<(String, String)> {
    let separator = if cfg!(windows) { ';' } else { ':' };
    let mut result = env.to_vec();
    for key in ["BIBINPUTS", "BSTINPUTS"] {
        let existing = result
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .or_else(|| std::env::var(key).ok())
            .unwrap_or_default();
        result.retain(|(name, _)| name != key);
        let mut value = source_dir.display().to_string();
        value.push(separator);
        if !existing.is_empty() {
            value.push_str(&existing);
            if !existing.ends_with(separator) {
                value.push(separator);
            }
        }
        result.push((key.to_string(), value));
    }
    result
}

pub(crate) fn start_build_mode(state: &mut State, mode: BuildMode) -> Task<Msg> {
    if state.build_running {
        state.status = "Build già in corso".to_string();
        return Task::none();
    }
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    // Come l'upstream (`build/save_before`): una build manuale compila ciò che
    // si vede nell'editor, non una versione obsoleta rimasta su disco.
    let dirty = state.active().is_some_and(|tab| {
        state
            .model
            .snapshot()
            .tabs
            .iter()
            .any(|entry| entry.id == tab && entry.modified)
    });
    if dirty && state.settings.save_before_build() {
        state.save_active();
        let still_dirty = state.active().is_some_and(|tab| {
            state
                .model
                .snapshot()
                .tabs
                .iter()
                .any(|entry| entry.id == tab && entry.modified)
        });
        if still_dirty {
            state.status = "Build annullata: salva o chiudi le modifiche al documento".to_string();
            return Task::none();
        }
    }
    let timeout = match state.settings.build_timeout() {
        0 => Duration::MAX,
        seconds => Duration::from_secs(seconds),
    };
    let keep_synctex = state.settings.keep_synctex();
    let clean_before = state.settings.clean_aux_before();
    let clean_after = state.settings.clean_aux_after();
    let retry = state.settings.latex_auto_clean_retry();

    if extension == "typ" {
        let text = document_text(state, &path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let output = path.with_extension("pdf");
        let output_name = output
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "output.pdf".to_string());
        let plan = BuildCommand {
            program: "typst".to_string(),
            args: vec!["compile".to_string(), name, output_name],
        };
        let Some(dir) = path.parent().map(Path::to_path_buf) else {
            state.status = "Il file non ha una cartella".to_string();
            return Task::none();
        };
        let _ = text;
        let panel_task = ensure_build_panel(state);
        state.build_running = true;
        state.build_status =
            build_panel::Status::Running("▶ Compila in corso — typst …".to_string());
        state.build_profile_used = None;
        let cancel = process::CancelHandle::new();
        state.build_cancel = cancel.clone();
        state.build_output = if state.settings.draft_mode() {
            format!(
                "Modalità Draft non supportata da questo profilo: verrà prodotto il PDF.\n$ {}\n",
                plan.display()
            )
        } else {
            format!("$ {}\n", plan.display())
        };
        state.build_command_line = plan.display();
        state.build_log_path = None;
        state.build_output_lines = state.build_output.matches('\n').count();
        state.build_log_follow = true;
        return Task::batch([
            panel_task,
            Task::perform(
                async move {
                    run_build_command(plan, dir, timeout, cancel)
                        .await
                        .map_err(|error| format!("typst: {error}"))
                },
                Msg::BuildDone,
            ),
        ]);
    }

    let action = match mode {
        BuildMode::Run => BuildAction::Run,
        BuildMode::Compile => BuildAction::Compile,
        BuildMode::Build => BuildAction::Build,
    };
    let prepared = match prepare_build(state, &path, action) {
        Ok(prepared) => prepared,
        Err(error) => {
            state.status = error;
            return ensure_build_panel(state);
        }
    };
    if clean_before {
        aux::clean_aux_files(&prepared.base, keep_synctex);
    }
    // Il pannello Build deve comparire a ogni compilazione, dovunque
    // sia agganciato (o alzato nella sua finestra se staccato).
    let panel_task = ensure_build_panel(state);
    state.build_running = true;
    state.build_status = build_panel::Status::Running(format!(
        "▶ {} in corso — profilo: {} …",
        match mode {
            BuildMode::Run => "Esegui",
            BuildMode::Compile => "Compila",
            BuildMode::Build => "Build",
        },
        prepared.profile.name
    ));
    state.build_profile_used = Some(prepared.profile.clone());
    let cancel = process::CancelHandle::new();
    state.build_cancel = cancel.clone();
    // Serve a `rerun_wanted`: senza la riga di comando non si riconosce
    // il motore LaTeX e le riesecuzioni automatiche non partono mai.
    state.build_command_line = if prepared.pipeline.is_empty() {
        prepared.plan.display.clone()
    } else {
        prepared
            .pipeline
            .iter()
            .map(|(step, _)| step.display.as_str())
            .collect::<Vec<_>>()
            .join(" && ")
    };
    state.build_log_path = matches!(extension.as_str(), "tex" | "ltx" | "latex")
        .then(|| prepared.base.with_extension("log"));
    let mut header = if prepared.pipeline.is_empty() {
        format!(
            "$ {}  [{}: {}]\n",
            prepared.plan.display,
            prepared.profile_name,
            action.label()
        )
    } else {
        let mut header = format!(
            "$ pipeline ({} passi)  [{}: {}]\n",
            prepared.pipeline.len(),
            prepared.profile_name,
            action.label()
        );
        for (index, (step, _)) in prepared.pipeline.iter().enumerate() {
            header.push_str(&format!("  {}. {}\n", index + 1, step.display));
        }
        header
    };
    if let Some(note) = &prepared.note {
        header = format!("{note}\n{header}");
    }
    if let Some(hook) = &prepared.pre_hook {
        header.push_str(&format!("pre-hook: {}\n", hook.display));
    }
    if let Some(hook) = &prepared.post_hook {
        header.push_str(&format!("post-hook: {}\n", hook.display));
    }
    state.build_output_lines = header.matches('\n').count();
    state.build_output = header;
    state.build_log_follow = true;

    use futures::StreamExt as _;
    let (sender, receiver) = futures::channel::mpsc::unbounded::<BuildEvent>();
    std::thread::spawn(move || {
        let result = (|| -> Result<ProcessOutput, String> {
            let PreparedBuild {
                plan,
                pipeline,
                ramdisk_copy,
                pre_hook,
                post_hook,
                dir,
                work_dir,
                env,
                base,
                aux_tools,
                ..
            } = prepared;
            let run_in = |launch: LaunchCommand,
                          cwd: &Path,
                          env: &[(String, String)]|
             -> Result<ProcessOutput, String> {
                let program = launch.program.clone();
                process::run_streaming_with_env(
                    &launch.program,
                    &launch.args,
                    Some(cwd),
                    timeout,
                    &cancel,
                    env,
                    &mut |line: &str| {
                        let _ = sender.unbounded_send(BuildEvent::Partial(line.to_string()));
                    },
                )
                .map_err(|error| format!("{program}: {error}"))
            };
            let run_one = |launch: LaunchCommand| run_in(launch, &work_dir, &env);
            // Gli ausiliari lavorano dove stanno i loro file (anche nella
            // cartella di output), e li ricevono per nome.
            let aux_dir = base
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map_or_else(|| dir.clone(), Path::to_path_buf);
            // BibTeX/Biber cercano i database `.bib` e i `.bst` nella
            // cartella sorgente, non in quella di output/ramdisk.
            let aux_env = environment_with_bibliography_paths(&env, &dir);
            let mut output = ProcessOutput {
                program: plan.program.clone(),
                args: plan.args.clone(),
                status: Some(0),
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
                cancelled: false,
                duration: Duration::ZERO,
            };
            if let Some(hook) = pre_hook {
                let hook_output = run_one(hook)?;
                let ok = hook_output.success();
                append_output(&mut output, hook_output);
                if !ok {
                    return Ok(output);
                }
            }
            let main_ok = if pipeline.is_empty() {
                let main_output = run_one(plan.clone())?;
                let ok = main_output.success();
                append_output(&mut output, main_output);
                ok
            } else {
                let mut ok = true;
                for (step, stop_on_error) in &pipeline {
                    let step_output = run_one(step.clone())?;
                    let step_ok = step_output.success();
                    append_output(&mut output, step_output);
                    if !step_ok {
                        ok = false;
                        if *stop_on_error {
                            break;
                        }
                    }
                }
                ok
            };
            let mut aux_ran = false;
            for kind in &aux_tools {
                // biber/bibtex servono solo se il motore ha prodotto il file
                // da elaborare (`.bcf`, o `\\bibdata` nell'`.aux`).
                let sibling = |extension: &str| format!("{}.{extension}", base.display());
                let needed = match *kind {
                    "biber" => Path::new(&sibling("bcf")).exists(),
                    "bibtex" => fs::read_to_string(sibling("aux"))
                        .is_ok_and(|aux| aux.contains("\\bibdata")),
                    _ => true,
                };
                if !needed {
                    continue;
                }
                let Some(tool) = oxi_build::auxiliary_command(kind, &base) else {
                    continue;
                };
                aux_ran = true;
                let tool = LaunchCommand {
                    program: tool.program,
                    args: tool.args,
                    shell: false,
                    display: String::new(),
                };
                // Un tool assente non deve interrompere la build: la seconda
                // passata del motore riporta comunque lo stato reale.
                let tool_env = if matches!(*kind, "bibtex" | "biber") {
                    &aux_env
                } else {
                    &env
                };
                if let Ok(tool_output) = run_in(tool, &aux_dir, tool_env) {
                    append_output(&mut output, tool_output);
                }
            }
            if pipeline.is_empty() && aux_ran {
                let second = run_one(plan.clone())?;
                append_output(&mut output, second);
            }
            if pipeline.is_empty()
                && retry
                && !main_ok
                && oxi_build::aux::is_stale_aux_error(&output.combined())
            {
                let removed = oxi_build::aux::clean_stale_aux_files(&base);
                if !removed.is_empty() {
                    let retried = run_one(plan)?;
                    let note = format!(
                        "Ausiliari obsoleti rimossi e build ritentata: {}\n",
                        removed.join(", ")
                    );
                    append_output(&mut output, retried);
                    output.stdout = format!("{note}{}", output.stdout);
                }
            }
            if let Some((tmpfs_dir, final_dir, stem)) = &ramdisk_copy
                && output.success()
            {
                finalize_ramdisk(&mut output, tmpfs_dir, final_dir, stem);
            }
            // Come l'upstream: il post-hook gira solo se la build è
            // riuscita, così un hook non può mascherare un fallimento.
            if let Some(hook) = post_hook
                && output.success()
                && let Ok(hook_output) = run_one(hook)
            {
                append_output(&mut output, hook_output);
            }
            if clean_after {
                let removed = oxi_build::aux::clean_aux_files(&base, keep_synctex);
                if !keep_synctex && removed.iter().any(|name| name.ends_with(".synctex.gz")) {
                    if !output.stdout.is_empty() && !output.stdout.ends_with('\n') {
                        output.stdout.push('\n');
                    }
                    output.stdout.push_str(&format!("{SYNCTEX_REMOVED_HINT}\n"));
                }
            }
            Ok(output)
        })();
        let _ = sender.unbounded_send(BuildEvent::Done(result));
    });
    Task::batch([panel_task, Task::stream(receiver.map(Msg::BuildStream))])
}

pub(crate) fn append_output(total: &mut ProcessOutput, other: ProcessOutput) {
    // Lo stato si aggiorna anche per comandi silenziosi: un passo che
    // fallisce senza output non deve perdere il proprio exit status.
    total.status = other.status;
    total.timed_out |= other.timed_out;
    total.cancelled |= other.cancelled;
    total.duration += other.duration;
    if other.stdout.is_empty() && other.stderr.is_empty() {
        return;
    }
    if !total.stdout.is_empty() && !total.stdout.ends_with('\n') {
        total.stdout.push('\n');
    }
    total.stdout.push_str(&other.combined());
}

/// Copia PDF e SyncTeX dal tmpfs ramdisk alla directory finale
/// (come l'upstream `_finalize_ramdisk_output`); un PDF assente segna
/// la build come fallita invece di fingere successo.
pub(crate) fn finalize_ramdisk(
    output: &mut ProcessOutput,
    tmpfs_dir: &Path,
    final_dir: &Path,
    stem: &str,
) {
    let src_pdf = tmpfs_dir.join(format!("{stem}.pdf"));
    if !src_pdf.exists() {
        output.stdout.push_str(&format!(
            "RAM disk: PDF non trovato in {}\n",
            src_pdf.display()
        ));
        output.status = Some(1);
        return;
    }
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(final_dir)?;
        fs::copy(&src_pdf, final_dir.join(format!("{stem}.pdf")))?;
        let src_sync = tmpfs_dir.join(format!("{stem}.synctex.gz"));
        if src_sync.exists() {
            fs::copy(&src_sync, final_dir.join(format!("{stem}.synctex.gz")))?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => output.stdout.push_str(&format!(
            "RAM disk: output copiato in {}\n",
            final_dir.display()
        )),
        Err(error) => {
            output
                .stdout
                .push_str(&format!("RAM disk: copia fallita: {error}\n"));
            output.status = Some(1);
        }
    }
}

async fn run_build_command(
    command: BuildCommand,
    dir: PathBuf,
    timeout: Duration,
    cancel: process::CancelHandle,
) -> Result<ProcessOutput, String> {
    let program = command.program.clone();
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = process::run_cancellable(
            &command.program,
            &command.args,
            Some(&dir),
            timeout,
            &cancel,
        );
        let _ = sender.send(result);
    });
    match receiver.await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) => Err(format!("{program}: {error}")),
        Err(_) => Err("build interrotta".to_string()),
    }
}

/// File sorgente/bibliografia del progetto attivo, per «Compila al cambio
/// dei file di progetto».
pub(crate) fn project_source_files(path: &Path) -> Vec<PathBuf> {
    fn walk(directory: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 5 {
            return;
        }
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if path.is_dir() {
                walk(&path, depth + 1, out);
            } else if matches!(
                path.extension().and_then(OsStr::to_str),
                Some("tex" | "ltx" | "latex" | "bib")
            ) {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    if let Some(parent) = path.parent() {
        walk(parent, 0, &mut files);
    }
    files
}

pub(crate) fn project_files_changed(state: &mut State) -> Option<Task<Msg>> {
    if !state.settings.trigger_on_file_change() || state.build_running {
        return None;
    }
    let path = active_path(state)?;
    if path.extension().and_then(OsStr::to_str) != Some("tex") {
        return None;
    }
    let files = project_source_files(&path);
    let mut changed = false;
    let mut seen = HashSet::new();
    for file in files {
        let stamp = fs::metadata(&file).and_then(|meta| meta.modified()).ok();
        seen.insert(file.clone());
        match state.project_watch.get(&file) {
            Some(previous) if *previous == stamp => {}
            Some(_) => changed = true,
            None => {}
        }
        state.project_watch.insert(file, stamp);
    }
    state.project_watch.retain(|file, _| seen.contains(file));
    changed.then(|| start_build(state))
}
