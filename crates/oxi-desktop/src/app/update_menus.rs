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
        Msg::Activate(..)
            | Msg::BarLeave(..)
            | Msg::BibImportPicked(..)
            | Msg::ChooserClose
            | Msg::ChooserPick(..)
            | Msg::ColumnDialog(..)
            | Msg::CryptoAlgorithm(..)
            | Msg::CryptoClose
            | Msg::CryptoOpen(..)
            | Msg::CryptoPassword(..)
            | Msg::CryptoShift(..)
            | Msg::CryptoSubmit
            | Msg::CryptoToggleLegacy
            | Msg::CryptoToggleShow
            | Msg::FileDropped(..)
            | Msg::GotoAnythingClose
            | Msg::GotoAnythingInput(..)
            | Msg::GotoAnythingRun(..)
            | Msg::GotoAnythingSubmit
            | Msg::GotoClose
            | Msg::GotoInput(..)
            | Msg::GotoSubmit
            | Msg::HelpClose
            | Msg::HelpOpen
            | Msg::HelpPick(..)
            | Msg::HelpQuery(..)
            | Msg::HoverItem { .. }
            | Msg::HoverTop(..)
            | Msg::InfoClose
            | Msg::MenuScroll { .. }
            | Msg::OpenPopup { .. }
            | Msg::OpenSub(..)
            | Msg::PdfViewerOpen
            | Msg::PdfViewerPicked(..)
            | Msg::Print(..)
            | Msg::PromptClose
            | Msg::PromptInput(..)
            | Msg::PromptStep(..)
            | Msg::PromptSubmit
            | Msg::ReplaceAll
            | Msg::ReplaceInput(..)
            | Msg::ReplaceOne
            | Msg::SortClose
            | Msg::SortPick(..)
            | Msg::SortSubmit
            | Msg::Tick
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
        Msg::Tick => {
            // Al posto del watcher di Qt: l'albero visibile si rilegge.
            if state.panels.dock_open(0) {
                state.refresh_file_browser();
            }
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
                return task;
            }
            follow_file_tick(state);
            autobackup_tick(state);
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
                let at = textops::offset_of_line(editor.text(), line, column);
                editor.set_selection(Selection::caret(ByteOffset(at as u64)));
                editor.ensure_cursor_visible();
                state.goto_open = false;
                state.set_editor_keyboard(true);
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
        Msg::SortPick(choice) => state.sort_choice = choice,
        Msg::SortSubmit => {
            state.sort_dialog = false;
            let tab_width = state.active_tab_width();
            let op = state.sort_choice.op();
            state.edit_with(|text, sel| textops::line_op(text, sel, op, tab_width));
            state.set_editor_keyboard(true);
        }
        Msg::SortClose => {
            state.sort_dialog = false;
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
        Msg::CryptoOpen(decrypt) => {
            state.crypto = Some(CryptoDialog::new(decrypt));
            state.info = None;
            state.chooser = None;
            state.set_editor_keyboard(false);
            return operation::focus(CRYPTO_PASSWORD_INPUT);
        }
        Msg::CryptoClose => {
            state.crypto = None;
            state.set_editor_keyboard(true);
        }
        Msg::CryptoAlgorithm(index) => {
            if let Some(dialog) = &mut state.crypto {
                dialog.algorithm = index;
            }
        }
        Msg::CryptoPassword(value) => {
            if let Some(dialog) = &mut state.crypto {
                dialog.password = value;
            }
        }
        Msg::CryptoToggleShow => {
            if let Some(dialog) = &mut state.crypto {
                dialog.show = !dialog.show;
            }
        }
        Msg::CryptoToggleLegacy => {
            if let Some(dialog) = &mut state.crypto {
                dialog.legacy = !dialog.legacy;
                let count = dialog.algorithms().len();
                dialog.algorithm = dialog.algorithm.min(count.saturating_sub(1));
            }
        }
        Msg::CryptoShift(value) => {
            if let Some(dialog) = &mut state.crypto {
                dialog.shift = value.chars().filter(char::is_ascii_digit).collect();
            }
        }
        Msg::CryptoSubmit => return submit_crypto(state),
        Msg::HelpOpen => {
            let query = help_query_from_cursor(state);
            state.help = Some(HelpDialog {
                entries: help_index(&query),
                query,
            });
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
                        state.edit_with(|text, sel| {
                            textops::line_op(
                                text,
                                sel,
                                textops::LineOp::RemoveEveryNth(n),
                                tab_width,
                            )
                        });
                        state.status = format!("Rimossa ogni {n}ª riga");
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
                    replay_macro(state, times);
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
                PromptKind::SessionSave => {
                    save_named_session(state, &prompt.value);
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
                PromptKind::UpdateInstall => {
                    if !prompt.value.trim().eq_ignore_ascii_case("installa") {
                        state.pending_update = None;
                        state.status = "Aggiornamento annullato".to_string();
                    } else if std::env::var_os("OXIPAD_NO_UPDATE_CHECK").is_some() {
                        state.pending_update = None;
                        state.status =
                            "Aggiornamento simulato nei test (rete disabilitata)".to_string();
                    } else if let Some((tag, url, size, sha_url)) = state.pending_update.take() {
                        state.status = format!("Scaricamento aggiornamento {tag}…");
                        return start_update_download(url, size, sha_url);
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
                        let result = match prompt.kind {
                            PromptKind::FileNewFile => {
                                let path = target.join(&name);
                                fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(&path)
                                    .map(|_| ())
                                    .map_err(|e| e.to_string())
                            }
                            PromptKind::FileNewFolder => {
                                fs::create_dir(target.join(&name)).map_err(|e| e.to_string())
                            }
                            _ => {
                                let new_path = target
                                    .parent()
                                    .map_or_else(|| PathBuf::from(&name), |p| p.join(&name));
                                if new_path.exists() {
                                    Err("Un elemento con questo nome esiste già".to_string())
                                } else {
                                    fs::rename(&target, &new_path).map_err(|e| e.to_string())
                                }
                            }
                        };
                        state.status = match result {
                            Ok(()) => format!("Fatto: {name}"),
                            Err(error) => format!("Operazione non riuscita: {error}"),
                        };
                        state.refresh_file_browser();
                        state.refresh_project_includes();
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
                ChooserKind::Sessions => {
                    if index == 0 {
                        state.prompt = Some(Prompt {
                            title: "Salva sessione corrente".to_string(),
                            hint: "Nome della sessione".to_string(),
                            value: "sessione".to_string(),
                            kind: PromptKind::SessionSave,
                        });
                    } else if index == 1 {
                        let files = session_files();
                        if files.is_empty() {
                            state.status = "Nessuna sessione da eliminare".to_string();
                        } else {
                            state.chooser = Some(Chooser {
                                title: "Elimina sessione".to_string(),
                                items: files.iter().map(|path| session_name(path)).collect(),
                                kind: ChooserKind::SessionsDelete,
                                data: Vec::new(),
                            });
                        }
                    } else if let Some(path) = session_files().get(index - 2) {
                        load_named_session(state, path);
                    } else {
                        state.status = "Sessione non trovata".to_string();
                    }
                }
                ChooserKind::SessionsDelete => {
                    if let Some(path) = session_files().get(index) {
                        let name = session_name(path);
                        match fs::remove_file(path) {
                            Ok(()) => state.status = format!("Sessione eliminata: {name}"),
                            Err(error) => state.status = format!("Sessione non eliminata: {error}"),
                        }
                    } else {
                        state.status = "Sessione non trovata".to_string();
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
                    return Task::perform(
                        async move {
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
                            let result = std::thread::spawn(move || {
                                process::run(&launch.program, &launch.args, Some(&dir), timeout)
                            })
                            .join()
                            .unwrap_or_else(|_| {
                                Err(std::io::Error::other("thread attività interrotta"))
                            });
                            match result {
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
                            }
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
                    let Some(format) = EXPORT_FORMATS.get(index).copied() else {
                        return Task::none();
                    };
                    return export_as::pick(state, format, false);
                }
                ChooserKind::ExportPlain => {
                    let format = EXPORT_FORMATS
                        .iter()
                        .find(|f| chooser.data.first().is_some_and(|d| d == f.extension()));
                    if let Some(format) = format {
                        return export_as::pick(state, *format, true);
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
        Msg::ChooserClose => {
            state.chooser = None;
            state.set_editor_keyboard(true);
        }
        Msg::ReplaceInput(value) => state.replace_text = value,
        Msg::ReplaceOne => replace_current(state),
        Msg::ReplaceAll => replace_all(state),
        Msg::InfoClose => state.info = None,
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
