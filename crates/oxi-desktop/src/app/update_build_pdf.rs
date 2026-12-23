//! Gestione dei messaggi: Compilazione, profili, flussi del terminale, PDF e SyncTeX.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_build_pdf_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::BuildDone(..)
            | Msg::BuildLogScrolled(..)
            | Msg::BuildStart
            | Msg::BuildStream(..)
            | Msg::CopyBuildLog
            | Msg::DapActionDone(..)
            | Msg::DapEvent(..)
            | Msg::DapLaunched(..)
            | Msg::DapScopes(..)
            | Msg::DapSelectFrame(..)
            | Msg::DapSnapshot(..)
            | Msg::DapWatchDone(..)
            | Msg::DapToggleVariable(..)
            | Msg::DapVariables(..)
            | Msg::DapSelectThread(..)
            | Msg::DapReplDone(..)
            | Msg::DebugWatchInput(..)
            | Msg::DebugWatchSubmit
            | Msg::DebugReplInput(..)
            | Msg::DebugReplSubmit
            | Msg::ExternalDone(..)
            | Msg::MathPreviewClose
            | Msg::MathPreviewDone(..)
            | Msg::PanelPress
            | Msg::PdfClick(..)
            | Msg::PdfCropStep(..)
            | Msg::PdfFitPage
            | Msg::PdfFitWidth
            | Msg::PdfLinkOpen(..)
            | Msg::PdfLinks(..)
            | Msg::PdfOpenExternal
            | Msg::PdfPage(..)
            | Msg::PdfPageInput(..)
            | Msg::PdfPageSubmit
            | Msg::PdfRefresh
            | Msg::PdfRendered(..)
            | Msg::PdfScrollAnchor(..)
            | Msg::PdfToggleContinuous
            | Msg::PdfToggleCrop
            | Msg::PdfToggleLinks
            | Msg::PdfToggleSync
            | Msg::PdfToggleSyncHighlight
            | Msg::PdfVisiblePage(..)
            | Msg::PdfWindowTick(..)
            | Msg::PdfZoom(..)
            | Msg::PdfZoomCustom
            | Msg::PdfZoomReset
            | Msg::PreviewCompile
            | Msg::PreviewSyncTick(..)
            | Msg::ProfilesClearActive
            | Msg::ProfilesClose
            | Msg::ProfilesDelete
            | Msg::ProfilesDuplicate
            | Msg::ProfilesField(..)
            | Msg::ProfilesMove(..)
            | Msg::ProfilesNew
            | Msg::ProfilesReset
            | Msg::ProfilesSave
            | Msg::ProfilesSelect(..)
            | Msg::ProfilesSetActive
            | Msg::SyncTexBackwardDone(..)
            | Msg::SyncTexForwardDone(..)
            | Msg::TestDiscover
            | Msg::TestRunAll
            | Msg::TestRunFailed
            | Msg::TestRunItem(..)
            | Msg::TerminalArea(..)
            | Msg::TerminalCopy
            | Msg::TerminalPaste(..)
            | Msg::TerminalScroll(..)
            | Msg::TerminalStream(..)
    )
}

/// Gestisce un messaggio del gruppo (`update_build_pdf_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_build_pdf(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::BuildStart => return start_build(state),
        Msg::CopyBuildLog => {
            // Stessa formattazione delle righe diagnostico del pannello.
            let mut text = String::new();
            for diagnostic in &state.build_diagnostics {
                text.push_str(&format!(
                    "{}:{}:{}  {}\n",
                    diagnostic.file.as_deref().unwrap_or("log"),
                    diagnostic.line.unwrap_or(1),
                    diagnostic.column.unwrap_or(1),
                    diagnostic.message
                ));
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&state.build_output);
            if text.is_empty() {
                state.status = "Log vuoto: niente da copiare".to_string();
            } else {
                state.status = "Log di compilazione copiato negli appunti".to_string();
                return iced::clipboard::write(text);
            }
        }
        Msg::PanelPress => {}
        Msg::ProfilesClose => {
            state.profiles_ui = None;
            state.set_editor_keyboard(true);
        }
        Msg::ProfilesSelect(index) => profiles_select(state, index),
        Msg::ProfilesField(field, value) => {
            if let Some(ui) = state.profiles_ui.as_mut() {
                ui.draft.set(field, &value);
                ui.message.clear();
            }
        }
        Msg::ProfilesSave => profiles_save(state),
        Msg::ProfilesNew => profiles_new(state),
        Msg::ProfilesDuplicate => profiles_duplicate(state),
        Msg::ProfilesDelete => profiles_delete(state),
        Msg::ProfilesReset => profiles_reset(state),
        Msg::ProfilesSetActive => profiles_set_active(state, true),
        Msg::ProfilesClearActive => profiles_set_active(state, false),
        Msg::ProfilesMove(delta) => profiles_move(state, delta),
        Msg::BuildDone(result) => return finish_build(state, result, false),
        Msg::BuildStream(BuildEvent::Partial(chunk)) => {
            append_build_output(state, &chunk);
            // Durante una build il log segue sempre la coda: l'ultima
            // riga utile resta visibile a ogni chunk in arrivo.
            state.build_log_follow = true;
            return build_log_bottom_task();
        }
        Msg::BuildLogScrolled(at_bottom) => {
            // Durante una build gli scroll programmatici non devono
            // spegnere il follow-tail (generano eventi a metà corsa).
            if !state.build_running {
                state.build_log_follow = at_bottom;
            }
        }
        Msg::BuildStream(BuildEvent::Done(result)) => {
            return finish_build(state, result, true);
        }
        Msg::TerminalStream(BuildEvent::Partial(chunk)) => {
            // Trascrizione grezza (limitata) per «file:riga» e i test.
            state.terminal_output.push_str(&chunk);
            state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
            if state.terminal_output.len() > 400_000 {
                let mut cut = state.terminal_output.len() - 300_000;
                while !state.terminal_output.is_char_boundary(cut) {
                    cut += 1;
                }
                state.terminal_output.drain(..cut);
            }
            if let Some(emulator) = state.terminal_emu.as_mut() {
                let replies = emulator.feed(chunk.as_bytes());
                if !replies.is_empty()
                    && let Some(session) = state.terminal_session.as_mut()
                {
                    use std::io::Write as _;
                    let _ = session.writer.write_all(&replies);
                    let _ = session.writer.flush();
                }
                return Task::none();
            }
            return operation::snap_to(
                TERMINAL_SCROLL_ID,
                iced::widget::scrollable::RelativeOffset {
                    x: None,
                    y: Some(1.0),
                },
            );
        }
        Msg::TerminalArea(size) => {
            state.terminal_area = Some((size.width, size.height));
            resize_terminal_pty(state);
        }
        Msg::TerminalScroll(lines) => {
            if let Some(emulator) = state.terminal_emu.as_mut() {
                emulator.scroll(lines);
            }
        }
        Msg::TerminalPaste(text) => {
            let Some(text) = text.filter(|text| !text.is_empty()) else {
                return Task::none();
            };
            let bracketed = state
                .terminal_emu
                .as_ref()
                .is_some_and(terminal_emu::Emulator::bracketed_paste);
            if let Some(emulator) = state.terminal_emu.as_mut() {
                emulator.scroll_to_bottom();
            }
            return terminal_write_bytes(state, &terminal_emu::paste_bytes(&text, bracketed));
        }
        Msg::TerminalCopy => {
            let text = state.terminal_emu.as_ref().map_or_else(
                || terminal_display_text(&state.terminal_output),
                terminal_emu::Emulator::text,
            );
            state.status = "Contenuto del terminale copiato".to_string();
            return iced::clipboard::write(text);
        }
        Msg::TerminalStream(BuildEvent::Done(result)) => {
            if state.terminal_pty_active {
                state.terminal_session = None;
                state.terminal_pty_active = false;
                state.terminal_running = false;
                state.status = "Sessione terminale chiusa".to_string();
                return Task::none();
            }
            state.terminal_running = false;
            match result {
                Ok(output) => {
                    state.status = if output.success() {
                        "Comando completato".to_string()
                    } else {
                        format!("Comando terminato: {:?}", output.status)
                    };
                }
                Err(error) => {
                    state.terminal_output.push_str(&format!("{error}\n"));
                    state.terminal_output_revision = state.terminal_output_revision.wrapping_add(1);
                    state.status = format!("Comando non avviato: {error}");
                }
            }
        }
        Msg::PdfRendered(tab, result) => {
            state.pdf_pending.remove(&tab);
            match result {
                Ok((rendered, stamp, page, pages, zoom, page_size, links_doc)) => {
                    prewarm_synctex(state, tab, stamp);
                    let indices: Vec<usize> = rendered.iter().map(|page| page.0).collect();
                    let links_task = links_doc.map(|doc| {
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    let links = indices
                                        .into_iter()
                                        .map(|index| {
                                            (index, doc.page_links(index).unwrap_or_default())
                                        })
                                        .collect();
                                    // Letti i link, l'albero del PDF non
                                    // serve più: decine di MB su un manuale.
                                    release_free_memory();
                                    links
                                })
                                .await
                                .unwrap_or_default()
                            },
                            move |links| Msg::PdfLinks(tab, stamp, links),
                        )
                    });
                    let crop_requested = if state.settings.preview_crop_enabled() {
                        state.settings.preview_crop_margins()
                    } else {
                        (0.0, 0.0, 0.0, 0.0)
                    };
                    let continuous = state.settings.preview_continuous();
                    // Pagine in più dello stesso PDF, viste scorrendo: le
                    // altezze restano quelle, la vista non va spostata.
                    let mut same_layout = false;
                    let mut preview = match state.pdf_previews.get(&tab) {
                        Some(p)
                            if p.stamp == stamp
                                && p.zoom == zoom
                                && p.crop_requested == crop_requested
                                && p.continuous == continuous
                                && p.pages == pages =>
                        {
                            same_layout = p.page_size == page_size;
                            state.pdf_previews.remove(&tab).expect("preview presente")
                        }
                        _ => PdfPreview {
                            stamp,
                            page,
                            pages,
                            zoom,
                            handles: vec![None; pages],
                            page_size,
                            sync_marker: None,
                            continuous,
                            crop: (0.0, 0.0, 0.0, 0.0),
                            crop_requested,
                            crops: vec![(0.0, 0.0, 0.0, 0.0); pages],
                            links: vec![Vec::new(); pages],
                        },
                    };
                    preview.stamp = stamp;
                    // Ancora = pagina correntemente desiderata:
                    // `pdf_views` la aggiornano rotella, pulsanti e
                    // SyncTeX; un render partito per un'ancora vecchia
                    // non deve trascinarla (avanti o indietro).
                    let anchored = state
                        .pdf_views
                        .get(&tab)
                        .map_or_else(|| preview.page.max(page), |(p, _)| *p)
                        .min(pages.saturating_sub(1));
                    preview.page = anchored;
                    preview.pages = pages;
                    preview.zoom = zoom;
                    preview.page_size = page_size;
                    preview.continuous = continuous;
                    preview.crop_requested = crop_requested;
                    for (index, handle, crop, links) in rendered {
                        if index < pages {
                            preview.handles[index] = Some(handle);
                            preview.crops[index] = crop;
                            preview.links[index] = links;
                        }
                    }
                    // Come upstream (`release_pixmap` fuori viewport):
                    // oltre il raggio attorno all'ancora gli handle si buttano.
                    prune_pdf_preview(&mut preview, anchored);
                    preview.crop = preview
                        .crops
                        .get(anchored)
                        .copied()
                        .unwrap_or((0.0, 0.0, 0.0, 0.0));
                    state.pdf_previews.insert(tab, preview);
                    state.pdf_views.insert(tab, (anchored, zoom));
                    state.pdf_page_text = (anchored + 1).to_string();
                    state.status = format!("Anteprima PDF: pagina {} di {pages}", anchored + 1);
                    // Nuova geometria (zoom/resize): l'offset assoluto
                    // dello scrollable punta altrove o negli spacer —
                    // riporta la vista alla pagina ancora, altrimenti
                    // l'anteprima resta vuota finché non si scorre.
                    // Differito: uno scroll_to immediato verrebbe
                    // applicato sulla vecchia layout (offset clampato
                    // alla vecchia altezza) e non recupererebbe.
                    if std::env::var_os("OXIPAD_PDF_DEBUG").is_some() {
                        eprintln!(
                            "[pdf] rendered anchored={anchored} zoom={zoom} pages={pages} handles={:?}",
                            state.pdf_previews.get(&tab).map(|preview| preview
                                .handles
                                .iter()
                                .map(|slot| if slot.is_some() { "x" } else { "·" }.to_string())
                                .collect::<Vec<_>>())
                        );
                    }
                    if same_layout {
                        return links_task.unwrap_or_else(Task::none);
                    }
                    state.pdf_anchor_pending = Some((tab, anchored));
                    let anchor = Task::perform(
                        async move { tokio::time::sleep(Duration::from_millis(60)).await },
                        move |()| Msg::PdfScrollAnchor(tab, anchored, 0),
                    );
                    let task = match links_task {
                        Some(links) => Task::batch([links, anchor]),
                        None => anchor,
                    };
                    return task;
                }
                Err(error) => state.status = format!("Anteprima PDF: {error}"),
            }
        }
        Msg::PdfScrollAnchor(tab, page, attempt) => {
            // Catena di ritentativi: uno `scroll_to` contro la layout
            // sbagliata o precedente viene clampato e perso; ogni
            // tentativo riprova sulla geometria corrente finché
            // `PdfVisiblePage` non conferma la pagina (pending cleared).
            if std::env::var_os("OXIPAD_PDF_DEBUG").is_some() {
                eprintln!(
                    "[pdf] scroll-anchor page={page} attempt={attempt} pending={:?} views={:?} zoom={:?}",
                    state.pdf_anchor_pending,
                    state.pdf_views.get(&tab).copied(),
                    state.pdf_previews.get(&tab).map(|preview| preview.zoom),
                );
            }
            if state.pdf_anchor_pending != Some((tab, page)) {
                return Task::none();
            }
            if !state
                .pdf_views
                .get(&tab)
                .is_some_and(|(anchor, _)| *anchor == page)
            {
                state.pdf_anchor_pending = None;
                return Task::none();
            }
            let Some(task) = pdf_page_scroll_task(state, tab, page) else {
                state.pdf_anchor_pending = None;
                return Task::none();
            };
            if attempt >= 10 {
                state.pdf_anchor_pending = None;
                return task;
            }
            let retry = Task::perform(
                async move { tokio::time::sleep(Duration::from_millis(60)).await },
                move |()| Msg::PdfScrollAnchor(tab, page, attempt + 1),
            );
            return Task::batch([task, retry]);
        }
        Msg::PdfLinks(tab, stamp, links) => {
            if let Some(preview) = state.pdf_previews.get_mut(&tab)
                && preview.stamp == stamp
            {
                for (index, page_links) in links {
                    if let Some(slot) = preview.links.get_mut(index) {
                        *slot = page_links;
                    }
                }
            }
        }
        Msg::PdfPage(delta) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let (page, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            let page = if delta < 0 {
                page.saturating_sub((-delta) as usize)
            } else {
                page + delta as usize
            };
            state.pdf_views.insert(tab, (page, zoom));
            let request = request_pdf_preview(state);
            return match pdf_page_scroll_task(state, tab, page) {
                Some(scroll) => Task::batch([request, scroll]),
                None => request,
            };
        }
        Msg::PdfPageInput(value) => {
            state.pdf_page_text = value;
        }
        Msg::PdfPageSubmit => {
            if let Some(page) = state
                .pdf_page_text
                .trim()
                .trim_end_matches('/')
                .parse::<usize>()
                .ok()
                .filter(|page| *page >= 1)
            {
                let target = page - 1;
                if let Some(tab) = state.active() {
                    let zoom = state
                        .pdf_views
                        .get(&tab)
                        .map_or(oxi_pdf::DEFAULT_SCALE, |(_, zoom)| *zoom);
                    state.pdf_views.insert(tab, (target, zoom));
                    state.pdf_page_text = page.to_string();
                    let request = request_pdf_preview(state);
                    return match pdf_page_scroll_task(state, tab, target) {
                        Some(scroll) => Task::batch([request, scroll]),
                        None => request,
                    };
                }
            }
        }
        Msg::PdfVisiblePage(first, offset_y) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            if !state.settings.preview_continuous() {
                return Task::none();
            }
            // Durante il resize del pannello la geometria cambia a
            // ogni movimento: l'offset assoluto segnalato dallo
            // scrollable è stale e ricalcolerebbe l'ancora a vuoto
            // (salti a fine documento). Lo scroll di riproiezione
            // in Msg::Pointer tiene la pagina àncora. Lo stesso vale
            // subito dopo il rilascio e mentre un dialogo copre la vista.
            if matches!(
                state.resizing,
                Some(ResizeKind::PreviewLeft)
                    | Some(ResizeKind::Right)
                    | Some(ResizeKind::PreviewBottom)
                    | Some(ResizeKind::Area(_))
            ) || state.dialog_open()
                || state
                    .pdf_scroll_guard
                    .is_some_and(|until| Instant::now() < until)
            {
                return Task::none();
            }
            let (current, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            let first = state
                .pdf_previews
                .get(&tab)
                .map_or(first, |preview| first.min(preview.pages.saturating_sub(1)));
            if std::env::var_os("OXIPAD_PDF_DEBUG").is_some() {
                eprintln!(
                    "[pdf] visible first={first} current={current} pending={:?}",
                    state.pdf_anchor_pending
                );
            }
            if state.pdf_anchor_pending == Some((tab, first)) {
                // La pagina ancora è visibile: stop alla catena di scroll.
                state.pdf_anchor_pending = None;
            }
            // Offset intra-pagina: va salvato anche senza cambio pagina,
            // altrimenti al rimontaggio del pannello si riparte da zero.
            state.pdf_scrolls.insert(tab, offset_y.max(0.0));
            if first == current {
                return Task::none();
            }
            state.pdf_views.insert(tab, (first, zoom));
            state.pdf_page_text = (first + 1).to_string();
            if let Some(preview) = state.pdf_previews.get_mut(&tab) {
                preview.page = first;
            }
            // Debounce: scroll veloce = un solo render a fine burst,
            // non uno per tacca di rotella (ogni render = pagine hayro).
            state.pdf_window_generation = state.pdf_window_generation.wrapping_add(1);
            let generation = state.pdf_window_generation;
            return Task::perform(tokio::time::sleep(Duration::from_millis(120)), move |()| {
                Msg::PdfWindowTick(generation)
            });
        }
        Msg::PdfWindowTick(generation) => {
            if generation == state.pdf_window_generation {
                return request_pdf_preview(state);
            }
        }
        Msg::PdfClick(page, x, y) => {
            if state.settings.preview_sync_reverse() {
                return sync_tex_click(state, page, x, y);
            }
        }
        Msg::PdfToggleLinks => {
            let value = state.settings.toggle_preview_links_highlight();
            state.status = on_off("Evidenzia link PDF", value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfLinkOpen(uri, dest_page) => {
            if let Some(uri) = uri {
                state.status = format!("Link: {uri}");
                open_url(&uri);
            } else if let Some(dest) = dest_page
                && let Some(tab) = state.active()
            {
                let zoom = state
                    .pdf_views
                    .get(&tab)
                    .map_or(oxi_pdf::DEFAULT_SCALE, |(_, zoom)| *zoom);
                state.pdf_views.insert(tab, (dest, zoom));
                let request = request_pdf_preview(state);
                return match pdf_page_scroll_task(state, tab, dest) {
                    Some(scroll) => Task::batch([request, scroll]),
                    None => request,
                };
            }
        }
        Msg::PdfZoom(delta) => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let (page, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
            state
                .pdf_views
                .insert(tab, (page, (zoom + delta).clamp(0.5, 3.0)));
            return request_pdf_preview(state);
        }
        Msg::PdfFitWidth => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(preview) = state.pdf_previews.get(&tab) else {
                return Task::none();
            };
            let zoom = (preview_panel_width(state) / preview.page_size.0.max(1.0)).clamp(0.1, 4.0);
            let page = preview.page;
            state.pdf_views.insert(tab, (page, zoom));
            return request_pdf_preview(state);
        }
        Msg::PdfFitPage => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let Some(preview) = state.pdf_previews.get(&tab) else {
                return Task::none();
            };
            let zoom = (preview_panel_width(state) / preview.page_size.0.max(1.0))
                .min(preview_panel_height(state) / preview.page_size.1.max(1.0))
                .clamp(0.1, 4.0);
            let page = preview.page;
            state.pdf_views.insert(tab, (page, zoom));
            return request_pdf_preview(state);
        }
        Msg::PdfZoomReset => {
            let Some(tab) = state.active() else {
                return Task::none();
            };
            let page = state.pdf_views.get(&tab).map_or(0, |(page, _)| *page);
            state.pdf_views.insert(tab, (page, 1.0));
            return request_pdf_preview(state);
        }
        Msg::PdfZoomCustom => {
            let current = state
                .active()
                .and_then(|tab| state.pdf_views.get(&tab))
                .map_or(150, |(_, zoom)| (zoom * 100.0) as i64);
            state.prompt = Some(Prompt {
                title: "Zoom personalizzato".to_string(),
                hint: "Percentuale (10-400)".to_string(),
                value: current.to_string(),
                kind: PromptKind::PreviewZoom,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::PdfToggleContinuous => {
            let value = !state.settings.preview_continuous();
            state.settings.set_preview_continuous(value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfToggleCrop => {
            let value = !state.settings.preview_crop_enabled();
            state.settings.set_preview_crop_enabled(value);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfCropStep(edge, delta) => {
            let margins = state.settings.preview_crop_margins();
            let current = [margins.0, margins.1, margins.2, margins.3]
                .get(edge as usize)
                .copied()
                .unwrap_or(0.0);
            let next = (current + delta as f32).clamp(0.0, 500.0);
            state
                .settings
                .set_preview_crop_margin(edge as usize, next as i64);
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::PdfToggleSync => {
            let value = !state.settings.preview_sync_cursor();
            state.settings.set_preview_sync_cursor(value);
            state.status = if value {
                "Sync cursore: attivo".to_string()
            } else {
                "Sync cursore: disattivato".to_string()
            };
        }
        Msg::PdfToggleSyncHighlight => {
            let value = !state.settings.preview_sync_highlight();
            state.settings.set_preview_sync_highlight(value);
            state.status = if value {
                "Evidenziazione SyncTeX: attiva".to_string()
            } else {
                "Evidenziazione SyncTeX: disattivata".to_string()
            };
        }
        Msg::PdfOpenExternal => {
            let Some(pdf) = project_pdf_path(state).filter(|path| path.is_file()) else {
                state.status = "Nessun PDF da aprire".to_string();
                return Task::none();
            };
            match state.settings.preview_external_viewer() {
                Some(command) => {
                    return Task::perform(
                        async move {
                            let path_text = pdf.to_string_lossy().into_owned();
                            let tokens: Vec<String> = oxi_build::profiles::split_tokens(&command)
                                .unwrap_or_default()
                                .iter()
                                .map(|token| token.replace("{PDF}", &path_text))
                                .collect();
                            if tokens.is_empty() {
                                return "Comando visualizzatore vuoto".to_string();
                            }
                            match std::process::Command::new(&tokens[0])
                                .args(&tokens[1..])
                                .spawn()
                            {
                                Ok(_) => format!("Aperto nel visualizzatore: {path_text}"),
                                Err(error) => format!("Visualizzatore non avviato: {error}"),
                            }
                        },
                        Msg::ExternalDone,
                    );
                }
                None => {
                    state.status = open_url(&format!("file://{}", pdf.display()));
                }
            }
        }
        Msg::PdfRefresh => {
            if let Some(tab) = state.active() {
                state.pdf_previews.remove(&tab);
            }
            return request_pdf_preview(state);
        }
        Msg::MathPreviewClose => {
            state.math_preview = None;
            state.set_editor_keyboard(true);
        }
        Msg::MathPreviewDone(formula, result) => match result {
            Ok(handle) => {
                state.math_cache.insert(formula.clone(), handle.clone());
                if let Some(preview) = &mut state.math_preview
                    && preview.formula == formula
                {
                    preview.image = Some(handle);
                    preview.error = None;
                }
            }
            Err(error) => {
                if let Some(preview) = &mut state.math_preview
                    && preview.formula == formula
                {
                    preview.error = Some(error);
                }
            }
        },
        Msg::PreviewCompile => {
            state.panels.right_open = true;
            return start_build(state);
        }
        Msg::PreviewSyncTick(generation) => {
            if generation == state.preview_sync_generation && state.settings.preview_sync_cursor() {
                return sync_tex_forward(state);
            }
        }
        Msg::ExternalDone(message) => {
            state.status = message;
        }
        Msg::SyncTexForwardDone(tab, result) => match result {
            Ok(hit) => {
                if let Some(preview) = state.pdf_previews.get_mut(&tab) {
                    preview.sync_marker = Some((hit.page.saturating_sub(1), hit.x, hit.y));
                }
                let (_, zoom) = state.pdf_views.get(&tab).copied().unwrap_or((0, 1.5));
                let page = hit.page.saturating_sub(1);
                state.pdf_views.insert(tab, (page, zoom));
                state.pdf_page_text = (page + 1).to_string();
                state.panels.right_open = true;
                state.status = format!("SyncTeX: pagina {}", hit.page);
                let request = request_pdf_preview(state);
                return match pdf_page_scroll_task(state, tab, page) {
                    Some(scroll) => Task::batch([request, scroll]),
                    None => request,
                };
            }
            Err(error) => state.status = error,
        },
        Msg::SyncTexBackwardDone(_tab, result) => match result {
            Ok(hit) => {
                if state.open_path_at(hit.file.clone(), hit.line as u64, 1) {
                    state.status = format!("SyncTeX: {}:{}", hit.file.display(), hit.line);
                } else {
                    state.status = format!("SyncTeX: impossibile aprire {}", hit.file.display());
                }
            }
            Err(error) => state.status = error,
        },
        Msg::TestDiscover => test_runner::ensure_discovered(state, true),
        Msg::TestRunItem(index) => return test_runner::run_item(state, index),
        Msg::TestRunAll => return test_runner::run_all_project(state),
        Msg::TestRunFailed => return test_runner::rerun_failed(state),
        Msg::DapEvent(message) => return debug_session::handle_event(state, message),
        Msg::DapLaunched(label, result) => debug_session::handle_launched(state, label, result),
        Msg::DapSnapshot(result) => debug_session::handle_snapshot(state, result),
        Msg::DapScopes(result) => debug_session::handle_scopes(state, result),
        Msg::DapActionDone(result) => debug_session::handle_action_done(state, result),
        Msg::DapSelectFrame(index) => return debug_session::select_frame(state, index),
        Msg::DapWatchDone(expression, result) => {
            debug_session::handle_watch_done(state, expression, result);
        }
        Msg::DebugWatchInput(value) => state.debug_watch = value,
        Msg::DebugWatchSubmit => return debug_session::evaluate_watch(state),
        Msg::DapToggleVariable(reference) => {
            return debug_session::toggle_variable(state, reference);
        }
        Msg::DapVariables(reference, result) => {
            debug_session::handle_variables(state, reference, result);
        }
        Msg::DapSelectThread(thread_id) => return debug_session::select_thread(state, thread_id),
        Msg::DebugReplInput(value) => state.debug_repl = value,
        Msg::DebugReplSubmit => return debug_session::evaluate_repl(state),
        Msg::DapReplDone(expression, result) => {
            debug_session::handle_repl_done(state, expression, result);
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}
