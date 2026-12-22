//! Gestione dei messaggi: Menu, barre, benvenuto, Vai a…, prompt, cifratura, scelte.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_menus_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Sort(..)
            | Msg::Crypto(..)
            | Msg::Activate(..)
            | Msg::BarLeave(..)
            | Msg::BibImportPicked(..)
            | Msg::ChooserFilter(..)
            | Msg::ChooserClose
            | Msg::ChooserPick(..)
            | Msg::ColumnDialog(..)
            | Msg::FileDropped(..)
            | Msg::GotoAnythingClose
            | Msg::GotoAnythingInput(..)
            | Msg::GotoAnythingRun(..)
            | Msg::GotoAnythingSubmit
            | Msg::FileRenameReady(..)
            | Msg::GotoClose
            | Msg::GotoInput(..)
            | Msg::GotoSubmit
            | Msg::HelpClose
            | Msg::HelpOpen
            | Msg::HelpPick(..)
            | Msg::HelpQuery(..)
            | Msg::HoverItem { .. }
            | Msg::HoverTop(..)
            | Msg::InfoAction(..)
            | Msg::InfoClose
            | Msg::InfoSave
            | Msg::InfoSavePicked(..)
            | Msg::MenuScroll { .. }
            | Msg::OpenPopup { .. }
            | Msg::OpenSub(..)
            | Msg::PdfViewerOpen
            | Msg::PdfViewerPicked(..)
            | Msg::Print(..)
            | Msg::LspNotificationDone(..)
            | Msg::PromptClose
            | Msg::PromptInput(..)
            | Msg::PromptStep(..)
            | Msg::PromptSubmit
            | Msg::ReplaceAll
            | Msg::ReplaceInput(..)
            | Msg::ReplaceOne
            | Msg::Tick
            | Msg::ExternalFilesChanged
            | Msg::FileBrowserScanned(..)
            | Msg::ToastAction
            | Msg::ToastDismiss
            | Msg::ToggleTop(..)
            | Msg::ToolHover(..)
            | Msg::ToolLeave(..)
            | Msg::ToolchainReady(..)
            | Msg::UsageRefresh
            | Msg::WelcomeAct(..)
            | Msg::WelcomeClose
            | Msg::WelcomeRecent(..)
    )
}

/// Gestisce un messaggio del gruppo (`update_menus_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_menus(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Sort(edit) => return sort_dialog::update(state, edit),
        Msg::Crypto(edit) => return crypto_dialog::update(state, edit),
        Msg::ToggleTop(index) => {
            if state.open_top == Some(index) {
                if state.menu_hover_switch {
                    // Il menu era già passato a questa voce col solo hover:
                    // il clic deve confermarlo, non richiuderlo.
                    state.menu_hover_switch = false;
                } else {
                    state.close_menus();
                }
            } else {
                // Apertura: contesto fresco per gli stati abilitati (un
                // solo ricalcolo qui, non a ogni hover/switch).
                state.menus_generation = state.menus_generation.wrapping_add(1);
                // Il profilo attivo mostrato nel menu Build va risolto ora,
                // non preso dal memo (vedi `ProfileNameMemo`).
                *state.profile_name_memo.borrow_mut() = None;
                state.open_top = Some(index);
                state.open_path.clear();
                state.menu_hover = None;
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.menu_hover_switch = false;
                state.set_editor_keyboard(false);
            }
        }
        Msg::HoverTop(index) => {
            state.bar_hover = Some(index);
            if state.open_top.is_some() && state.open_top != Some(index) {
                state.open_top = Some(index);
                state.open_path.clear();
                state.menu_hover = None;
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.menu_hover_switch = true;
            }
        }
        // L'uscita dalla voce precedente può arrivare dopo l'entrata nella
        // successiva: si cancella solo se riguarda ancora la voce evidenziata.
        Msg::BarLeave(index) => {
            if state.bar_hover == Some(index) {
                state.bar_hover = None;
            }
        }
        Msg::ToolHover(id) => state.tool_hover = Some(id),
        Msg::ToolLeave(id) => {
            if state.tool_hover == Some(id) {
                state.tool_hover = None;
            }
        }
        Msg::OpenPopup { tool, x, y } => {
            state.close_menus();
            if let Some(items) = toolbars::popup_items(state, tool) {
                state.popup = Some(Popup { items, x, y });
                state.menu_hover = None;
                state.open_path.clear();
                state.menu_scroll.clear();
                state.menu_generation = state.menu_generation.wrapping_add(1);
                state.set_editor_keyboard(false);
            }
        }
        Msg::BibImportPicked(picked) => {
            if let Some(path) = picked {
                import_bibtex(state, &path);
            }
        }
        Msg::ToastAction => {
            let action = state.toast.take().and_then(|(_, _, action)| action);
            if let Some(action) = action {
                return update(state, *action);
            }
        }
        Msg::ToastDismiss => {
            state.toast = None;
        }
        Msg::Print(edit) => print::update(state, edit),
        Msg::WelcomeAct(action) => {
            state.welcome = false;
            return update(state, Msg::Activate(action));
        }
        Msg::WelcomeRecent(path) => {
            state.welcome = false;
            return update(state, Msg::Activate(Action::OpenRecent(path)));
        }
        Msg::ToolchainReady(report) => {
            state.info = Some(("Verifica toolchain".to_string(), report));
            state.status = "Toolchain LaTeX verificata".to_string();
        }
        Msg::WelcomeClose => {
            state.welcome = false;
            state.set_editor_keyboard(true);
        }
        Msg::UsageRefresh => {
            let (text, sample) = usage::sample(state.cpu_sample);
            state.usage = text;
            state.cpu_sample = sample;
        }
        Msg::ExternalFilesChanged => {
            follow_file_tick(state);
            return Task::none();
        }
        Msg::Tick => {
            // Al posto del watcher di Qt: l'albero visibile si rilegge,
            // su un worker (prima `read_dir` + `canonicalize` per file sul
            // thread UI ogni 20 s).
            let browser = if state.panels.dock_open(0) {
                state.scan_file_browser()
            } else {
                Task::none()
            };
            if state
                .toast
                .as_ref()
                .is_some_and(|(_, shown, _)| shown.elapsed() > Duration::from_secs(6))
            {
                state.toast = None;
            }
            state.clock = usage::clock_text(chrono::Local::now());
            let (text, sample) = usage::sample(state.cpu_sample);
            state.usage = text;
            state.cpu_sample = sample;
            if let Some(task) = project_files_changed(state) {
                return Task::batch([browser, task]);
            }
            follow_file_tick(state);
            autobackup_tick(state);
            recovery::tick(state);
            return browser;
        }
        Msg::FileBrowserScanned(scan) => {
            let scan = *scan;
            if scan.root == state.file_browser_root
                && scan.descending == state.file_browser_descending
                && scan.expanded == state.expanded_dirs
            {
                state.file_browser_entries = scan.entries;
            }
        }
        Msg::FileDropped(path) => {
            if path.is_dir() {
                state.file_browser_root = path;
                state.panels.set_dock(0, true);
                state.refresh_file_browser();
            } else if let Some(task) = image_drop::handle(state, &path) {
                return task;
            } else {
                let events = state.model.apply(Command::OpenPaths(vec![path]));
                state.handle_events(events);
            }
        }
        Msg::OpenSub(path) => {
            // Il sottomenu appena aperto parte dall'alto: scarta gli offset
            // della colonna stessa e di quelle più profonde.
            state.menu_scroll.retain(|depth, _| *depth < path.len());
            state.menu_hover = Some(path.clone());
            state.open_path = path;
        }
        Msg::HoverItem { path, has_sub } => {
            if state.open_top.is_some() || state.popup.is_some() {
                let column_depth = path.len().saturating_sub(1);
                state.open_path = if has_sub {
                    path.clone()
                } else {
                    path[..path.len().saturating_sub(1)].to_vec()
                };
                state.menu_scroll.retain(|depth, _| *depth <= column_depth);
            }
            state.menu_hover = Some(path);
        }
        Msg::MenuScroll { depth, y } => {
            if state.open_top.is_some() || state.popup.is_some() {
                state.menu_scroll.insert(depth, y.max(0.0));
            }
        }
        Msg::Activate(action) => return run_action(state, action),
        Msg::GotoInput(value) => state.goto_query = value,
        Msg::GotoSubmit => {
            let mut parts = state.goto_query.trim().split([':', ',', ' ']);
            let line = parts.next().and_then(|p| p.parse::<usize>().ok());
            let column = parts
                .next()
                .and_then(|p| p.parse::<usize>().ok())
                .unwrap_or(1);
            if let Some(line) = line
                && let Some(editor) = state.active_editor_mut()
            {
                let total = editor.line_count().max(1) as usize;
                let clamped = line.clamp(1, total);
                let at = textops::offset_of_line(editor.text(), clamped, column);
                editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                editor.ensure_cursor_visible();
                state.goto_open = false;
                state.set_editor_keyboard(true);
                state.status = if clamped != line {
                    format!("Riga {line} fuori intervallo: vado alla riga {clamped} di {total}")
                } else {
                    format!("Riga {clamped}, colonna {}", column.max(1))
                };
            } else {
                state.status = "Numero di riga non valido (es. 120 oppure 120:5)".to_string();
            }
        }
        Msg::GotoClose => {
            state.goto_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::GotoAnythingInput(value) => {
            state.goto_anything_query = value;
            state.goto_anything_selection = 0;
            state.goto_lsp_symbols.clear();
            state.goto_cache_generation = state.goto_cache_generation.wrapping_add(1);
            // Simboli workspace LSP (one-shot, debounce) fusi nei risultati.
            if state.goto_anything_query.trim().len() >= 3
                && tokio::runtime::Handle::try_current().is_ok()
            {
                state.goto_lsp_generation += 1;
                let generation = state.goto_lsp_generation;
                return Task::perform(tokio::time::sleep(Duration::from_millis(400)), move |()| {
                    Msg::GotoLspDebounce(generation)
                });
            }
        }
        Msg::GotoAnythingSubmit => {
            if !state.goto_anything_open {
                return Task::none();
            }
            let target = goto_anything_matches(state)
                .get(state.goto_anything_selection)
                .cloned();
            if let Some(target) = target {
                run_goto_target(state, target);
            }
        }
        Msg::GotoAnythingRun(index) => {
            if state.goto_anything_open {
                let target = goto_anything_matches(state).get(index).cloned();
                if let Some(target) = target {
                    run_goto_target(state, target);
                }
            }
        }
        Msg::GotoAnythingClose => {
            state.goto_anything_open = false;
            state.set_editor_keyboard(true);
        }
        Msg::PromptInput(value) => {
            if let Some(prompt) = &mut state.prompt {
                prompt.value = if prompt.kind.integer() {
                    value.chars().filter(char::is_ascii_digit).collect()
                } else if prompt.kind.numeric() {
                    value
                        .chars()
                        .filter(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == '%')
                        .collect()
                } else {
                    value
                };
            }
        }
        Msg::PromptStep(delta) => {
            if let Some(prompt) = &mut state.prompt
                && prompt.kind.integer()
            {
                let current = prompt.value.trim().parse::<i64>().unwrap_or(0);
                prompt.value = (current + delta).clamp(0, 100_000).to_string();
            }
        }
        Msg::HelpOpen => {
            let query =
                help_query_from_menu(state).unwrap_or_else(|| help_query_from_cursor(state));
            // Se la parola sotto il cursore è un termine dell'interfaccia
            // in un'altra lingua e il manuale inglese non lo trova, mostra
            // e cerca la traduzione inglese (es. Tipografia → Smart
            // typography).
            let query = help_translated_query(&query);
            let entries = help_index(&query);
            state.close_menus();
            state.help = Some(HelpDialog { entries, query });
            state.set_editor_keyboard(false);
            return operation::focus(HELP_INPUT);
        }
        Msg::HelpClose => {
            state.help = None;
            state.set_editor_keyboard(true);
        }
        Msg::HelpQuery(value) => {
            if let Some(help) = &mut state.help {
                help.query = value;
                help.entries = help_index(&help.query);
            }
        }
        Msg::HelpPick(index) => pick_help(state, index),
        Msg::PdfViewerOpen => {
            return Task::perform(open_pdf_dialog(), Msg::PdfViewerPicked);
        }
        Msg::PdfViewerPicked(path) => {
            let Some(path) = path else {
                state.status = "Apertura PDF annullata".to_string();
                return Task::none();
            };
            // Come upstream: il PDF si apre in una scheda (riusata se
            // già aperta).
            state.open_path_at(path, 1, 1);
            return pdf_tab::pump(state);
        }
        Msg::PromptSubmit => {
            let Some(prompt) = state.prompt.take() else {
                return Task::none();
            };
            let tab_width = state.active_tab_width();
            match prompt.kind {
                PromptKind::Bar(ask) => bar_dialogs::answer(state, ask, prompt.value),
                PromptKind::RemoveEveryNth => match prompt.value.trim().parse::<usize>() {
                    Ok(n) if (2..=100).contains(&n) => {
                        let applied = state.edit_with(|text, sel| {
                            textops::line_op(
                                text,
                                sel,
                                textops::LineOp::RemoveEveryNth(n),
                                tab_width,
                            )
                        });
                        if applied {
                            state.status = format!("Rimossa ogni {n}ª riga");
                        }
                    }
                    _ => state.status = "N deve essere un intero tra 2 e 100".to_string(),
                },

                PromptKind::PlayMacroN => {
                    let times = prompt
                        .value
                        .trim()
                        .parse::<usize>()
                        .unwrap_or(1)
                        .clamp(1, 100);
                    let steps = state.macro_steps.clone();
                    return crate::macros::replay(
                        state,
                        &steps,
                        crate::macros::Repeat::Times(times),
                    );
                }
                PromptKind::MacroSave => {
                    let name = if prompt.value.trim().is_empty() {
                        "macro".to_string()
                    } else {
                        prompt.value.trim().to_string()
                    };
                    save_macro_named(state, &name);
                }
                PromptKind::ProjectNew => project::set_name(state, &prompt.value),
                PromptKind::ProjectGroup => project::add_group(state, &prompt.value),
                PromptKind::ProjectRename(index) => {
                    project::rename_group(state, index, &prompt.value)
                }
                PromptKind::TerminalCmd => {
                    state.settings.set_terminal_cmd(prompt.value.trim());
                    state.status = if state.settings.terminal_cmd().is_empty() {
                        "Terminale esterno: automatico".to_string()
                    } else {
                        format!("Terminale esterno: {}", state.settings.terminal_cmd())
                    };
                }
                PromptKind::ExternalViewer => {
                    state
                        .settings
                        .set_preview_external_viewer_command(prompt.value.trim());
                    state.status = match state.settings.preview_external_viewer() {
                        Some(cmd) => format!("Visualizzatore PDF esterno: {cmd}"),
                        None => "Visualizzatore PDF esterno: predefinito".to_string(),
                    };
                }
                PromptKind::AutobackupDir => {
                    state.settings.set_autobackup_dir(prompt.value.trim());
                    state.last_autobackup = Some(Instant::now());
                    state.status = if state.settings.autobackup_dir().is_empty() {
                        "Autobackup: accanto al file".to_string()
                    } else {
                        format!("Autobackup in {}", state.settings.autobackup_dir())
                    };
                }
                PromptKind::DebugBreakpointCondition | PromptKind::DebugBreakpointLog => {
                    return debug_session::apply_breakpoint_prompt(
                        state,
                        &prompt.value,
                        matches!(prompt.kind, PromptKind::DebugBreakpointLog),
                    );
                }
                PromptKind::LspCommands => {
                    if state.settings.set_lsp_commands(&prompt.value) {
                        state.status = "Comandi LSP aggiornati".to_string();
                    }
                }
                PromptKind::CwlDirs => {
                    let dirs: Vec<String> = prompt
                        .value
                        .split([';', ':'])
                        .map(|part| part.trim().to_string())
                        .filter(|part| !part.is_empty())
                        .collect();
                    state.settings.set_cwl_directories(&dirs);
                    state.cwl_model = None;
                    state.cwl_model_root = None;
                    let mut parsed = Vec::new();
                    for dir in &dirs {
                        if let Ok(entries) = fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                let path = entry.path();
                                if path.extension().is_some_and(|ext| ext == "cwl")
                                    && let Ok(text) = fs::read_to_string(&path)
                                {
                                    let name = path
                                        .file_stem()
                                        .map(|stem| stem.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    parsed.push(oxi_cwl::parse_cwl(&text, &name, path.to_str()));
                                }
                            }
                        }
                    }
                    let packages = oxi_cwl::CwlModel::from_packages(parsed, &[])
                        .package_names()
                        .len();
                    state.status = format!(
                        "CWL: {packages} pacchetti caricati da {} directory",
                        dirs.len()
                    );
                }
                PromptKind::UpdateRestart => {
                    if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                        state.status =
                            "Aggiornamento simulato nei test (rete disabilitata)".to_string();
                    } else {
                        return crate::app::restart_after_update(state);
                    }
                }
                PromptKind::UpdateInstall => {
                    if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                        state.pending_update = None;
                        state.status =
                            "Aggiornamento simulato nei test (rete disabilitata)".to_string();
                    } else if let Some((tag, url, size, sha_url)) = state.pending_update.take() {
                        // Prima di scaricare: un'installazione di sistema non
                        // si sovrascrive dall'app.
                        if let Err(error) = crate::updater::installed_exe()
                            .and_then(|exe| crate::updater::check_writable(&exe))
                        {
                            state.status = format!("Aggiornamento non applicato: {error}");
                            state.info = Some(("Controlla aggiornamenti".to_string(), error));
                            return Task::none();
                        }
                        state.status = format!("Scaricamento aggiornamento {tag}…");
                        return start_update_download(tag, url, size, sha_url);
                    } else {
                        state.status = "Nessun aggiornamento in attesa".to_string();
                    }
                }
                PromptKind::PasteImageName => {
                    let Some((width, height, bytes)) = state.pending_clipboard_image.take() else {
                        state.status = "Nessuna immagine in attesa".to_string();
                        return Task::none();
                    };
                    let mut name = prompt.value.trim().to_string();
                    if name.is_empty() || name.contains(['/', '\\']) {
                        state.status = "Nome immagine non valido".to_string();
                        return Task::none();
                    }
                    if !name.to_ascii_lowercase().ends_with(".png") {
                        name.push_str(".png");
                    }
                    let dir = active_path(state)
                        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
                        .unwrap_or_else(|| state.file_browser_root.clone());
                    let target = dir.join(&name);
                    let encoded = (|| -> Result<(), String> {
                        let buffer = ::image::RgbaImage::from_raw(width, height, bytes)
                            .ok_or("dati immagine non validi")?;
                        let mut png = Vec::new();
                        ::image::DynamicImage::ImageRgba8(buffer)
                            .write_to(
                                &mut std::io::Cursor::new(&mut png),
                                ::image::ImageFormat::Png,
                            )
                            .map_err(|error| error.to_string())?;
                        fs::write(&target, png).map_err(|error| error.to_string())
                    })();
                    match encoded {
                        Ok(()) => {
                            let snippet = format!("\\includegraphics{{{name}}}");
                            state.edit_with(|text, sel| {
                                Some(textops::insert(text, sel, &snippet, None))
                            });
                            state.status = format!("Immagine salvata: {}", target.display());
                        }
                        Err(error) => {
                            state.status = format!("Immagine non salvata: {error}");
                        }
                    }
                }
                PromptKind::GitRenameBranch | PromptKind::GitNewBranchFrom => {
                    let rename = prompt.kind == PromptKind::GitRenameBranch;
                    return git_panel::finish_branch_prompt(state, rename, prompt.value.clone());
                }
                PromptKind::GitNewBranch => {
                    let name = prompt.value.trim().to_string();
                    let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                        state.status = "Nessun repository Git".to_string();
                        return Task::none();
                    };
                    return Task::perform(
                        async move { gitview::create_branch(&root, &name) },
                        Msg::GitOpDone,
                    );
                }
                PromptKind::FileNewFile | PromptKind::FileNewFolder | PromptKind::FileRename => {
                    let name = prompt.value.trim().to_string();
                    let target = state.file_op_target.take();
                    let valid_name = !name.is_empty()
                        && name != "."
                        && name != ".."
                        && !name.contains(['/', '\\']);
                    if !valid_name {
                        state.status = "Nome non valido".to_string();
                    } else if let Some(target) = target {
                        match prompt.kind {
                            PromptKind::FileNewFile => {
                                let path = target.join(&name);
                                let result = fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(&path)
                                    .map(|_| ())
                                    .map_err(|e| e.to_string());
                                state.status = match result {
                                    Ok(()) => format!("Fatto: {name}"),
                                    Err(error) => format!("Operazione non riuscita: {error}"),
                                };
                                state.refresh_file_browser();
                                state.refresh_project_includes();
                            }
                            PromptKind::FileNewFolder => {
                                let result =
                                    fs::create_dir(target.join(&name)).map_err(|e| e.to_string());
                                state.status = match result {
                                    Ok(()) => format!("Fatto: {name}"),
                                    Err(error) => format!("Operazione non riuscita: {error}"),
                                };
                                state.refresh_file_browser();
                                state.refresh_project_includes();
                            }
                            _ => {
                                let new_path = target
                                    .parent()
                                    .map_or_else(|| PathBuf::from(&name), |p| p.join(&name));
                                if new_path.exists() {
                                    state.status =
                                        "Operazione non riuscita: un elemento con questo nome esiste già"
                                            .to_string();
                                } else if target.is_file()
                                    && lsp_auto_enabled(state)
                                    && let Some((server, active_path, active_text, _, _)) =
                                        lsp_context(state)
                                {
                                    let old_path = target.clone();
                                    let new_for_lsp = new_path.clone();
                                    state.status = format!("Rinomina {}…", old_path.display());
                                    return Task::perform(
                                        async move {
                                            let old_for_lsp = old_path.clone();
                                            let result = tokio::task::spawn_blocking(move || {
                                                oxi_lsp::will_rename_files(
                                                    &server,
                                                    &active_path,
                                                    &active_text,
                                                    &[(old_for_lsp, new_for_lsp)],
                                                    Duration::from_secs(6),
                                                )
                                                .map_err(|error| error.to_string())
                                            })
                                            .await
                                            .unwrap_or_else(|error| Err(error.to_string()));
                                            (target, new_path, result)
                                        },
                                        |(old, new, result)| Msg::FileRenameReady(old, new, result),
                                    );
                                } else {
                                    match finish_file_rename(state, &target, &new_path) {
                                        Ok(()) => state.status = format!("Fatto: {name}"),
                                        Err(error) => {
                                            state.status =
                                                format!("Operazione non riuscita: {error}");
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                PromptKind::PreviewZoom => {
                    let parsed = prompt
                        .value
                        .trim()
                        .trim_end_matches('%')
                        .trim()
                        .parse::<f32>();
                    match parsed {
                        Ok(percent) if percent > 0.0 => {
                            if let Some(tab) = state.active() {
                                let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
                                state
                                    .pdf_views
                                    .insert(tab, (page, (percent / 100.0).clamp(0.1, 4.0)));
                                return request_pdf_preview(state);
                            }
                        }
                        _ => state.status = "Zoom non valido: usa una percentuale".to_string(),
                    }
                }
                PromptKind::WritingGoal => match prompt.value.trim().parse::<usize>() {
                    Ok(goal) => {
                        state.writing_goal = goal;
                        state.settings.set_writing_goal(goal);
                        let words = state
                            .active_editor()
                            .map_or(0, |editor| textops::word_count(editor.text()).0);
                        state.status = if goal == 0 {
                            "Obiettivo di scrittura rimosso".to_string()
                        } else {
                            format!("Obiettivo: {words}/{goal} parole")
                        };
                    }
                    Err(_) => state.status = "Obiettivo: inserisci un numero di parole".to_string(),
                },
                PromptKind::WrapEnvironment => {
                    let env = prompt.value.trim().to_string();
                    if env.is_empty() {
                        state.status = "Nome ambiente vuoto".to_string();
                    } else {
                        let mode = state
                            .active_editor()
                            .map_or(HighlightMode::Latex, Editor::highlight_mode);
                        let html = matches!(mode, HighlightMode::Markdown);
                        let (before, after) = if html {
                            (format!("<{env}>"), format!("</{env}>"))
                        } else {
                            (format!("\\begin{{{env}}}"), format!("\\end{{{env}}}"))
                        };
                        state
                            .edit_with(|text, sel| Some(textops::wrap(text, sel, &before, &after)));
                    }
                }
                PromptKind::LspRename => {
                    return start_lsp_rename(state, prompt.value.trim().to_string());
                }
                PromptKind::IndentWidth => match prompt.value.trim().parse::<i64>() {
                    Ok(width) if (1..=16).contains(&width) => {
                        state.settings.set_tab_width(width);
                        state.apply_settings();
                        state.status = format!("Larghezza rientro: {width}");
                    }
                    _ => state.status = "Larghezza rientro: intero tra 1 e 16".to_string(),
                },
                PromptKind::WrapLines => match prompt.value.trim().parse::<usize>() {
                    Ok(width) if (20..=500).contains(&width) => {
                        apply_text_transform(state, &format!("Riga spezzata a {width}"), |text| {
                            Some(tools::wrap_text(text, width))
                        });
                    }
                    _ => state.status = "Larghezza: intero tra 20 e 500".to_string(),
                },
                PromptKind::BibWizardField => {
                    if let Some(mut draft) = state.bib_wizard.take() {
                        draft.take_value(prompt.value.clone());
                        if draft.done() {
                            let entry = draft.render();
                            state.edit_with(|_, sel| {
                                let (start, end) = (sel.0.min(sel.1), sel.0.max(sel.1));
                                Some(textops::Edit {
                                    start,
                                    end,
                                    text: entry.clone(),
                                    selection: (start + entry.len(), start + entry.len()),
                                })
                            });
                            state.status = "Voce BibTeX inserita".to_string();
                        } else {
                            let hint = draft.current().map_or_else(
                                || "Chiave BibTeX".to_string(),
                                |field| {
                                    format!(
                                        "Campo {}/{}: {field}",
                                        draft.index + 1,
                                        draft.fields.len()
                                    )
                                },
                            );
                            state.bib_wizard = Some(draft);
                            state.prompt = Some(Prompt {
                                title: "BibTeX Wizard".to_string(),
                                hint,
                                value: String::new(),
                                kind: PromptKind::BibWizardField,
                            });
                        }
                    }
                }
            }
            state.set_editor_keyboard(state.prompt.is_none());
            if state.prompt.is_some() {
                return operation::focus(PROMPT_INPUT);
            }
        }
        Msg::ColumnDialog(edit) => return column_dialog::update(state, edit),
        Msg::PromptClose => {
            if matches!(
                state.prompt.as_ref().map(|prompt| prompt.kind),
                Some(PromptKind::UpdateInstall)
            ) {
                state.pending_update = None;
                state.status = "Aggiornamento annullato".to_string();
            }
            if let Some(tag) = state.update_installed.clone().filter(|_| {
                matches!(
                    state.prompt.as_ref().map(|prompt| prompt.kind),
                    Some(PromptKind::UpdateRestart)
                )
            }) {
                state.status = format!("OxiPad {tag} installato: parte al prossimo avvio");
            }
            state.prompt = None;
            state.bib_wizard = None;
            state.set_editor_keyboard(true);
        }
        Msg::ChooserPick(index) => {
            let Some(chooser) = state.chooser.take() else {
                return Task::none();
            };
            match chooser.kind {
                ChooserKind::ProjectUnsaved => {
                    let next = if chooser.data.first().is_some_and(|tag| tag == "new") {
                        project::Next::New
                    } else {
                        project::Next::Open
                    };
                    return project::confirm(state, next, index == 0);
                }
                ChooserKind::BibEditorFile => {
                    if let Some(path) = chooser.data.get(index) {
                        return bib_editor::open(state, PathBuf::from(path));
                    }
                }
                ChooserKind::DeleteFile => {
                    state.set_editor_keyboard(true);
                    if let Some(path) = chooser.data.first() {
                        file_browser::delete(state, Path::new(path));
                    }
                }
                ChooserKind::Recipe => {
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    return update(state, Msg::Activate(Action::BuildProfile(name)));
                }
                ChooserKind::ProjectTask => {
                    let Some(command) = chooser.data.get(index).cloned() else {
                        return Task::none();
                    };
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    // `save:` delle attività tasks.json: salva prima di eseguire.
                    {
                        let dir = active_path(state)
                            .and_then(|path| path.parent().map(Path::to_path_buf))
                            .unwrap_or_else(|| state.file_browser_root.clone());
                        let ctx = task_context_for(state, &dir);
                        let templates =
                            oxi_build::zed_tasks::load_tasks(&[dir.clone(), paths::config_dir()]);
                        let save = oxi_build::zed_tasks::resolve_tasks(&templates, &ctx)
                            .iter()
                            .find(|task| task.label == name)
                            .map(|task| task.save);
                        match save {
                            Some(oxi_build::zed_tasks::SaveAction::Current) => {
                                state.save_active();
                            }
                            Some(oxi_build::zed_tasks::SaveAction::All) => {
                                let tabs: Vec<TabId> = state
                                    .model
                                    .snapshot()
                                    .tabs
                                    .iter()
                                    .filter(|tab| tab.modified && tab.path.is_some())
                                    .map(|tab| tab.id)
                                    .collect();
                                for tab in tabs {
                                    state.save_tab(tab);
                                }
                            }
                            _ => {}
                        }
                    }
                    let dir = active_path(state)
                        .and_then(|path| path.parent().map(Path::to_path_buf))
                        .unwrap_or_else(|| state.file_browser_root.clone());
                    let timeout = match state.settings.build_timeout() {
                        0 => Duration::MAX,
                        seconds => Duration::from_secs(seconds),
                    };
                    state.panels.bottom_open = true;
                    state.panels.bottom_tab = 0;
                    state.build_output.push_str(&format!("$ {command}\n"));
                    // Attività in un thread con canale: il future non deve
                    // bloccare l'executor con `join()` mentre il comando gira.
                    let (sender, receiver) = futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let context = oxi_build::BuildContext {
                            path: None,
                            line: 1,
                            column: 1,
                            output_dir: None,
                            root_file: None,
                            quote_paths: false,
                            windows: cfg!(windows),
                        };
                        let launch = oxi_build::profiles::launch_command(
                            &command,
                            &context,
                            false,
                            cfg!(windows),
                        );
                        let result =
                            process::run(&launch.program, &launch.args, Some(&dir), timeout);
                        let text = match result {
                            Ok(output) => format!(
                                "{}{}",
                                output.combined(),
                                if output.success() {
                                    format!("✓ {name}\n")
                                } else {
                                    format!("✗ {name} uscita {:?}\n", output.status)
                                }
                            ),
                            Err(error) => format!("{name}: {error}\n"),
                        };
                        let _ = sender.send(text);
                    });
                    return Task::perform(
                        async move {
                            receiver
                                .await
                                .unwrap_or_else(|_| "attività interrotta\n".to_string())
                        },
                        Msg::TaskDone,
                    );
                }
                ChooserKind::Theme => {
                    let Some(name) = chooser.items.get(index).cloned() else {
                        return Task::none();
                    };
                    state.settings.set_theme(&name);
                    state.apply_settings();
                    state.status = format!("Tema: {name}");
                }
                ChooserKind::Language => {
                    let chosen = match index {
                        0 => None,
                        1 => Some("it"),
                        2 => Some("en"),
                        3 => Some("de"),
                        4 => Some("es"),
                        5 => Some("fr"),
                        6 => Some("pl"),
                        7 => Some("ru"),
                        8 => Some("zh"),
                        9 => Some("hi"),
                        _ => None,
                    };
                    state.settings.set_language(chosen);
                    state.status = format!(
                        "Lingua interfaccia: {}",
                        i18n::language_display(&i18n::effective_language(&state.settings))
                    );
                }
                ChooserKind::BibStyle => {
                    if let Some(style) = langbar::BIB_STYLES.get(index) {
                        bar_dialogs::insert(state, &langbar::Snippet::BibStyle((*style).into()));
                    }
                }
                ChooserKind::ExportFormat => {
                    let Some(format) = chooser
                        .data
                        .get(index)
                        .and_then(|extension| ExportFormat::from_extension(extension))
                    else {
                        return Task::none();
                    };
                    return export_as::pick(state, format, false);
                }
                ChooserKind::MarkdownPdf => {
                    let source = if index == 0 {
                        MarkdownPdfSource::Preview
                    } else {
                        MarkdownPdfSource::Text
                    };
                    let name = active_name_pdf(state);
                    state.status = "Scegli dove generare il PDF...".to_string();
                    return Task::perform(save_as_dialog(name), move |path| {
                        Msg::MarkdownPdfPicked(path, source)
                    });
                }
                ChooserKind::ExportPlain => {
                    let format = chooser
                        .data
                        .first()
                        .and_then(|extension| ExportFormat::from_extension(extension));
                    if let Some(format) = format {
                        return export_as::pick(state, format, true);
                    }
                }
                ChooserKind::Citation => {
                    let Some(entry) = state.citation_keys.get(index).cloned() else {
                        return Task::none();
                    };
                    let mut applied = false;
                    state.edit_with(|text, sel| {
                        let edit = latex_tools::citation_edit(text, sel, &entry.key);
                        applied = true;
                        Some(textops::Edit {
                            start: edit.start,
                            end: edit.end,
                            text: edit.text,
                            selection: edit.selection,
                        })
                    });
                    if applied {
                        state.status = format!("Citazione inserita: {}", entry.key);
                    }
                }
                ChooserKind::BibWizard => {
                    let Some(entry) = latex_tools::BIB_TYPES.get(index) else {
                        return Task::none();
                    };
                    begin_bib_wizard(state, entry.kind, entry.required);
                }
                ChooserKind::LatexWizard => {
                    let Some((_, snippet, caret)) = latex_tools::WIZARD_TEMPLATES.get(index) else {
                        return Task::none();
                    };
                    let snippet = (*snippet).to_string();
                    let caret = *caret;
                    state.edit_with(|_, sel| {
                        let (start, end) = (sel.0.min(sel.1), sel.0.max(sel.1));
                        Some(textops::Edit {
                            start,
                            end,
                            text: snippet.clone(),
                            selection: (start + caret, start + caret),
                        })
                    });
                    state.status = "Snippet LaTeX inserito".to_string();
                }
                ChooserKind::Symbols => {
                    let Some((_, command)) = latex_tools::SYMBOLS.get(index) else {
                        return Task::none();
                    };
                    let command = (*command).to_string();
                    state.edit_with(|text, sel| {
                        let edit = latex_tools::insert_command_edit(text, sel, &command);
                        Some(textops::Edit {
                            start: edit.start,
                            end: edit.end,
                            text: edit.text,
                            selection: edit.selection,
                        })
                    });
                    state.status = format!("Simbolo inserito: {command}");
                }
                ChooserKind::ExternalTools => {
                    let Some((tool, _)) = latex_tools::EXTERNAL_TOOLS.get(index) else {
                        return Task::none();
                    };
                    let tool = (*tool).to_string();
                    if latex_tools::resolve_in_path(&tool).is_some() {
                        run_external_tool_action(state, &tool);
                    } else {
                        state.status = format!("{tool} non installato");
                        state.info = Some((
                            tool.to_string(),
                            format!(
                                "{tool} non è installato.\n\nInstalla TeX Live (o il pacchetto che lo contiene) e riprova."
                            ),
                        ));
                    }
                }
                ChooserKind::Recents => {
                    let Some(path) = chooser.data.get(index) else {
                        return Task::none();
                    };
                    let path = PathBuf::from(path);
                    if path.is_file() {
                        let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
                        state.handle_events(events);
                        state.status = format!("Ripristinato {}", path.display());
                    } else {
                        state.status = format!("{}: file non trovato", path.display());
                    }
                }
            }
            state.set_editor_keyboard(state.prompt.is_none());
            if state.prompt.is_some() {
                return operation::focus(PROMPT_INPUT);
            }
        }
        Msg::ChooserFilter(value) => {
            if let Some(chooser) = &mut state.chooser {
                chooser.filter = value;
            }
        }
        Msg::ChooserClose => {
            state.chooser = None;
            state.set_editor_keyboard(true);
        }
        Msg::ReplaceInput(value) => state.replace_text = value,
        Msg::ReplaceOne => replace_current(state),
        Msg::ReplaceAll => replace_all(state),
        Msg::InfoAction(action) => {
            if action.is_edit() {
                return Task::none();
            }
            if matches!(
                &action,
                iced::widget::text_editor::Action::Click(_)
                    | iced::widget::text_editor::Action::Drag(_)
            ) {
                state.set_editor_keyboard(false);
            }
            state.info_editor.perform(action);
        }
        Msg::InfoClose => {
            state.info = None;
            state.set_editor_keyboard(true);
        }
        Msg::InfoSave => {
            if let Some((title, body)) = state.info.clone() {
                let name = info_output_name(state, &title, &body);
                return Task::perform(info_save_dialog(name), Msg::InfoSavePicked);
            }
        }
        Msg::InfoSavePicked(path) => {
            let Some(path) = path else {
                return Task::none();
            };
            let Some((_, body)) = state.info.clone() else {
                return Task::none();
            };
            match fs::write(&path, body.as_bytes()) {
                Ok(()) => state.status = format!("Salvato: {}", path.display()),
                Err(error) => state.status = format!("Errore salvataggio: {error}"),
            }
        }
        Msg::FileRenameReady(old, new, result) => {
            if let Ok(workspace) = result {
                for (path, edits) in &workspace.edits {
                    apply_lsp_edits(state, path, edits);
                }
                apply_workspace_resources(state, &workspace.resources);
            }
            let name = new
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let renamed = finish_file_rename(state, &old, &new);
            match renamed {
                Ok(()) => {
                    state.status = format!("Fatto: {name}");
                    if let Some((server, active_path, active_text, _, _)) = lsp_context(state) {
                        let files = vec![(old, new)];
                        state.background.push(Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    oxi_lsp::did_rename_files(
                                        &server,
                                        &active_path,
                                        &active_text,
                                        &files,
                                    )
                                    .map_err(|error| error.to_string())
                                })
                                .await
                                .unwrap_or_else(|error| Err(error.to_string()))
                            },
                            Msg::LspNotificationDone,
                        ));
                    }
                }
                Err(error) => state.status = format!("Operazione non riuscita: {error}"),
            }
        }
        Msg::LspNotificationDone(result) => {
            if let Err(error) = result {
                state.status = format!("LSP: {}", lsp_error_hint(&error));
            }
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}

/// Nome predefinito per salvare l'output di un dialogo informativo:
/// stesso nome del documento attivo, `.html` per le conversioni verso HTML
/// (o contenuti HTML) e `.txt` altrimenti.
fn info_output_name(state: &State, title: &str, body: &str) -> String {
    let lower_title = title.to_lowercase();
    let trimmed = body.trim_start().to_ascii_lowercase();
    let html = lower_title.contains("→ html")
        || lower_title.contains("-> html")
        || trimmed.starts_with("<!doctype html")
        || trimmed.starts_with("<html");
    let extension = if html { "html" } else { "txt" };
    let stem = active_path(state)
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "output".to_string());
    format!("{stem}.{extension}")
}

/// Rinomina il file/cartella su disco e aggiorna i percorsi delle schede
/// aperte (inclusi i file dentro una cartella rinominata).
fn finish_file_rename(state: &mut State, old: &Path, new: &Path) -> Result<(), String> {
    let was_dir = old.is_dir();
    fs::rename(old, new).map_err(|error| error.to_string())?;
    let tabs = state.model.snapshot().tabs.clone();
    for tab in tabs.iter() {
        let Some(path) = tab.path.as_ref() else {
            continue;
        };
        if same_file_path(path, old) {
            state.model.apply(Command::SetPath {
                tab: tab.id,
                path: new.to_path_buf(),
            });
        } else if was_dir && let Ok(relative) = path.strip_prefix(old) {
            state.model.apply(Command::SetPath {
                tab: tab.id,
                path: new.join(relative),
            });
        }
    }
    state.refresh_file_browser();
    state.refresh_project_includes();
    Ok(())
}
