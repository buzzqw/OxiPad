//! Gestione dei messaggi: Interruttori delle impostazioni, pannelli, file, git, tabelle, trascinamenti.
//!
//! Rami di `update_inner` spostati da `main.rs` senza riscritture
//! (ADR 0018): il controllo `matches!` elenca le varianti di questo
//! gruppo, che non compaiono in nessun altro.

use crate::*;

/// Vero se il messaggio appartiene a questo gruppo.
pub(crate) fn update_panels_handles(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Preferences(..)
            | Msg::Ai(..)
            | Msg::BibEditor(..)
            | Msg::BottomTab(..)
            | Msg::BuildMoreMenu
            | Msg::BuildPanel(..)
            | Msg::BuildTab(..)
            | Msg::Clip(..)
            | Msg::ClipboardClearHistory
            | Msg::ClipboardRemove(..)
            | Msg::CloseDock(..)
            | Msg::DockActivate(..)
            | Msg::DockDragCancel
            | Msg::DockDragHover(..)
            | Msg::DockDragLeave
            | Msg::DockMove(..)
            | Msg::DockMoveTo(..)
            | Msg::DockDragStart(..)
            | Msg::StartResizeArea(..)
            | Msg::Compare(..)
            | Msg::CopyText(..)
            | Msg::CsvOpen(..)
            | Msg::CsvRemember(..)
            | Msg::Db(..)
            | Msg::DbConn(..)
            | Msg::DetachPanel(..)
            | Msg::DockSide(..)
            | Msg::ExternalChange(..)
            | Msg::FileBrowserChoose
            | Msg::FileBrowserChosen(..)
            | Msg::FileBrowserDelete(..)
            | Msg::FileBrowserFollow
            | Msg::FileBrowserHome
            | Msg::FileBrowserNewFile(..)
            | Msg::FileBrowserNewFolder(..)
            | Msg::FileBrowserOpen(..)
            | Msg::FileBrowserPathInput(..)
            | Msg::FileBrowserPathSubmit
            | Msg::FileBrowserRename(..)
            | Msg::FileBrowserSelect(..)
            | Msg::FileBrowserSetRoot(..)
            | Msg::FileBrowserSort
            | Msg::FileBrowserToggle(..)
            | Msg::FileBrowserUp
            | Msg::FloatPanel(..)
            | Msg::FloatPanelClose(..)
            | Msg::FloatPanelDragStart(..)
            | Msg::Forwarded(..)
            | Msg::Ftp(..)
            | Msg::GlobalRefs(..)
            | Msg::Git(..)
            | Msg::GitActionsMenu
            | Msg::GitBranchMenu
            | Msg::GitBranchesDone(..)
            | Msg::GitCheckout(..)
            | Msg::GitCommandDone(..)
            | Msg::GitFetch
            | Msg::GitNewBranchPrompt
            | Msg::GitOpDone(..)
            | Msg::GitPull
            | Msg::GitPush
            | Msg::GitRefresh
            | Msg::GitSnapshotDone(..)
            | Msg::GitInspected(..)
            | Msg::GitStageAll
            | Msg::GitStash
            | Msg::GitStashPop
            | Msg::Hex(..)
            | Msg::History(..)
            | Msg::Include(..)
            | Msg::InlineMathCheck(..)
            | Msg::InlineMathHide(..)
            | Msg::InlineMathRendered(..)
            | Msg::JsonXml(..)
            | Msg::Lt(..)
            | Msg::OutlineDragHover(..)
            | Msg::OutlineDragStart(..)
            | Msg::OutlineFilter(..)
            | Msg::OutlineGoto(..)
            | Msg::StructureScroll(..)
            | Msg::OutlineJumpTo(..)
            | Msg::OutlineRefresh
            | Msg::OutlineSort
            | Msg::PdfTab(..)
            | Msg::PluginManager(..)
            | Msg::Sessions(..)
            | Msg::PopupOpen(..)
            | Msg::Pq(..)
            | Msg::Project(..)
            | Msg::ProjectOpen(..)
            | Msg::ReattachPanel(..)
            | Msg::ResetPanelSize(..)
            | Msg::Rest(..)
            | Msg::SettingToggle(..)
            | Msg::Sheet(..)
            | Msg::SheetLoaded(..)
            | Msg::SheetPicked(..)
            | Msg::TabDragEdge(..)
            | Msg::TabDragStart(..)
            | Msg::TabHover(..)
            | Msg::TableAlign(..)
            | Msg::TableCellInput(..)
            | Msg::TableColDelete
            | Msg::TableColInsert
            | Msg::TableDialogApply
            | Msg::TableDialogClose
            | Msg::TableRowDelete
            | Msg::TableRowInsert
            | Msg::TableSpecInput(..)
            | Msg::ToggleBottomPanel
            | Msg::ToggleLeftPanel
            | Msg::ToggleRightPanel
            | Msg::WebSearch(..)
            | Msg::WindowFocused(..)
            | Msg::WordFreq(..)
    )
}

/// Senza layout ad aree (sessione legacy), lo migra dai campi legacy
/// e dalle impostazioni, come all'avvio (`state_init`): serve quando
/// un gesto legacy (pressione su una scheda del pannello inferiore o
/// inizio trascinamento di un titolo) deve poter operare sulle aree.
/// La migrazione è senza perdita per gli stati visibili (vedi test in
/// `oxi-session`), quindi scatta anche al semplice click.
pub(crate) fn ensure_dock_layout(state: &mut State) {
    if state.panels.has_dock_layout() {
        return;
    }
    let dock_order = state.settings.dock_order();
    let preview_area = match state.settings.preview_position().as_str() {
        "left" => oxi_session::workspace::DockArea::Left,
        "bottom" => oxi_session::workspace::DockArea::Bottom,
        _ => oxi_session::workspace::DockArea::Right,
    };
    state.panels.migrate_legacy(&dock_order, preview_area);
}

/// Applica il layout LaTeX in stile TeXstudio: Structure (con Include)
/// a sinistra, Build/Log in basso e Preview PDF a destra.
pub(crate) fn apply_latex_layout(state: &mut State) {
    ensure_dock_layout(state);
    let left = oxi_session::DockArea::Left;
    if state.panels.panel_location(1).map(|(area, _, _)| area) != Some(left) {
        state.panels.move_panel(1, left, None, 0);
    }
    let structure_group = state.panels.panel_location(1).and_then(|(area, group, _)| {
        (area == left).then(|| {
            state.panels.dock_layout.areas[area.index()]
                .groups
                .get(group)
                .map(|group| group.id)
        })?
    });
    if let Some(group_id) = structure_group {
        let same_group = state
            .panels
            .panel_location(5)
            .is_some_and(|(area, group, _)| {
                area == left
                    && state.panels.dock_layout.areas[area.index()]
                        .groups
                        .get(group)
                        .is_some_and(|entry| entry.id == group_id)
            });
        if !same_group {
            state.panels.move_panel(5, left, Some(group_id), usize::MAX);
        }
    }
    if state.panels.panel_location(13).map(|(area, _, _)| area)
        != Some(oxi_session::DockArea::Bottom)
    {
        state
            .panels
            .move_panel(13, oxi_session::DockArea::Bottom, None, 0);
    }
    if state
        .panels
        .panel_location(oxi_session::PANEL_PREVIEW)
        .map(|(area, _, _)| area)
        != Some(oxi_session::DockArea::Right)
    {
        state.panels.move_panel(
            oxi_session::PANEL_PREVIEW,
            oxi_session::DockArea::Right,
            None,
            0,
        );
    }
    state.panels.activate_panel(1);
    state.panels.set_panel(5, true);
    state.panels.activate_panel(13);
    state.panels.activate_panel(oxi_session::PANEL_PREVIEW);
    state.panels.bottom_open = true;
    state.panels.bottom_tab = 0;
    state.panels.right_open = true;
    state.panels.sync_legacy();
}

/// Pannelli del layout TeXstudio.
const LATEX_LAYOUT_PANELS: [u8; 4] = [1, 5, 13, oxi_session::PANEL_PREVIEW];

impl State {
    fn active_tab_is_latex(&self) -> bool {
        active_path(self)
            .and_then(|path| {
                path.extension()
                    .and_then(OsStr::to_str)
                    .map(|ext| ext.to_ascii_lowercase())
            })
            .is_some_and(|ext| matches!(ext.as_str(), "tex" | "ltx" | "latex"))
            || self
                .active_editor()
                .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Latex)
    }

    /// Applica il layout TeXstudio alla scheda LaTeX attiva, ricordando
    /// quali pannelli erano chiusi (aperti solo dall'automatismo).
    pub(crate) fn apply_auto_latex_layout(&mut self) {
        if self.restoring_session {
            return;
        }
        let auto_panels: Vec<u8> = LATEX_LAYOUT_PANELS
            .iter()
            .copied()
            .filter(|panel| !self.panels.panel_open(*panel))
            .collect();
        apply_latex_layout(self);
        self.latex_layout_auto_panels = auto_panels;
        self.latex_layout_tab = self.active();
        self.save_workspace();
    }

    /// Chiude i pannelli aperti automaticamente dal layout TeXstudio;
    /// quelli già aperti dall'utente restano aperti.
    pub(crate) fn clear_auto_latex_layout(&mut self) {
        let auto_panels = std::mem::take(&mut self.latex_layout_auto_panels);
        self.latex_layout_tab = None;
        let mut closed = false;
        for panel in auto_panels {
            if self.panels.panel_open(panel) {
                self.panels.set_panel(panel, false);
                closed = true;
            }
        }
        if closed {
            self.panels.sync_legacy();
            self.save_workspace();
        }
    }

    /// Allinea il layout automatico TeXstudio alla scheda attiva:
    /// applica entrando in una scheda LaTeX, ripristina i pannelli
    /// automatici uscendo verso una scheda non LaTeX.
    pub(crate) fn sync_latex_layout(&mut self) {
        if self.restoring_session {
            return;
        }
        // Un pannello automatico chiuso dall'utente non è più nostro:
        // se lo riapre deve restare aperto.
        self.latex_layout_auto_panels
            .retain(|panel| self.panels.panel_open(*panel));
        let active_tab = self.active();
        let is_latex = self.active_tab_is_latex();
        let changed =
            self.latex_layout_last_tab != active_tab || self.latex_layout_last_is_latex != is_latex;
        self.latex_layout_last_tab = active_tab;
        self.latex_layout_last_is_latex = is_latex;
        if !self.settings.latex_layout_on_open() {
            if self.latex_layout_tab.is_some() {
                self.clear_auto_latex_layout();
            }
            return;
        }
        if is_latex {
            if self.latex_layout_tab.is_none() && changed {
                self.apply_auto_latex_layout();
            } else if self.latex_layout_tab.is_some() {
                self.latex_layout_tab = active_tab;
            }
        } else if self.latex_layout_tab.is_some() {
            self.clear_auto_latex_layout();
        }
    }

    /// All'avvio/in caricamento sessione il layout salvato vince: il sync
    /// parte dalla scheda già attiva, senza applicare nulla finché non
    /// c'è un vero cambio di scheda.
    pub(crate) fn reset_latex_layout_observation(&mut self) {
        self.latex_layout_tab = None;
        self.latex_layout_auto_panels.clear();
        self.latex_layout_last_tab = self.active();
        self.latex_layout_last_is_latex = self.active_tab_is_latex();
    }
}

/// Vero se il pannello è aperto e attivo nella sua scheda di gruppo:
/// a differenza dei mirror legacy (`bottom_open`/`bottom_tab`), vale
/// anche quando il pannello è stato spostato fuori dall'area Bottom.
pub(crate) fn panel_is_active_visible(state: &State, panel: u8) -> bool {
    if !state.panels.panel_open(panel) {
        return false;
    }
    let Some((area, group, tab)) = state.panels.panel_location(panel) else {
        return false;
    };
    state
        .panels
        .dock_layout
        .areas
        .get(area.index())
        .and_then(|area_state| area_state.groups.get(group))
        .is_some_and(|group_state| group_state.active == tab)
}

/// Euristica per il rilascio del mouse: la finestra è nella banda
/// dell'area canonica del pannello (larghezza/altezza da
/// `dock_layout`, `size_or` come fallback a 0), specchiando Left/Right
/// quando «pannello sinistro a destra» è attivo (come
/// `layout::physical_area`). Approssimativa: Bottom lascia fuori la
/// barra di stato (~28 px), Top include menu/barre (~110 px).
pub(crate) fn point_in_panel_area(state: &State, panel: u8, pos: iced::Point) -> bool {
    let Some((area, _, _)) = state.panels.panel_location(panel) else {
        return false;
    };
    let size = f32::from(state.panels.dock_layout.areas[area.index()].size_or(area));
    let physical = if state.settings.left_panel_on_right() {
        match area {
            oxi_session::DockArea::Left => oxi_session::DockArea::Right,
            oxi_session::DockArea::Right => oxi_session::DockArea::Left,
            other => other,
        }
    } else {
        area
    };
    let (w, h) = state.window_size;
    match physical {
        oxi_session::DockArea::Left => pos.x < size,
        oxi_session::DockArea::Right => pos.x > w - size,
        oxi_session::DockArea::Bottom => pos.y > h - size - 28.0,
        oxi_session::DockArea::Top => pos.y < size + 110.0,
    }
}

/// Riallinea il layout ad aree ai campi legacy quando qualche gestore
/// ha scritto solo quelli (anteprima, pannello inferiore): finché i
/// mirror legacy non saranno rimossi, il layout resta la fonte per il
/// rendering e i legacy per il resto del codice.
pub(crate) fn reconcile_panel_layout(state: &mut State) -> Task<Msg> {
    if !state.panels.has_dock_layout() {
        return Task::none();
    }
    let panels = &mut state.panels;
    // Dimensioni: adotta quelle legacy quando divergono (vecchi splitter
    // e aperture che alzano `bottom_height`); i mirror tornano coerenti.
    if panels.left_width != 0 {
        panels.dock_layout.areas[oxi_session::DockArea::Left.index()].size = panels.left_width;
    }
    if panels.docks_right_width != 0 {
        panels.dock_layout.areas[oxi_session::DockArea::Right.index()].size =
            panels.docks_right_width;
    }
    if panels.bottom_height != 0 {
        panels.dock_layout.areas[oxi_session::DockArea::Bottom.index()].size = panels.bottom_height;
    }
    if panels.right_open != panels.panel_open(oxi_session::PANEL_PREVIEW) {
        let open = panels.right_open;
        panels.set_panel(oxi_session::PANEL_PREVIEW, open);
    }
    if panels.bottom_open {
        if panels.bottom_tab == 1 {
            // Sentinella legacy del terminale nel pannello Build:
            // `sync_legacy` la normalizzerebbe a 0, va preservata.
            if !panels.panel_open(13) {
                panels.activate_panel(13);
                panels.bottom_tab = 1;
            }
        } else if let Some(panel) = oxi_session::panel_of_bottom_tab(panels.bottom_tab)
            && !panels.panel_open(panel)
            // Solo se vive ancora nell'area Bottom: un mirror stantio
            // (scheda chiusa da poco) non deve riaprirlo — era il bug
            // «pannello Data che non si chiudeva».
            && panels
                .panel_location(panel)
                .is_some_and(|(area, _, _)| area == oxi_session::DockArea::Bottom)
        {
            panels.activate_panel(panel);
        }
    } else {
        // Striscia inferiore chiusa dai mirror legacy: chiudi solo i
        // pannelli bottom che stanno nell'area Bottom, mai quelli
        // spostati altrove (es. Clip agganciata a destra resta aperta).
        for panel in oxi_session::BOTTOM_PANELS {
            if panels.panel_open(panel)
                && panels
                    .panel_location(panel)
                    .is_some_and(|(area, _, _)| area == oxi_session::DockArea::Bottom)
            {
                panels.set_panel(panel, false);
            }
        }
    }
    for dock in 0..12 {
        if panels.dock_open(dock) != panels.panel_open(dock as u8) {
            let open = panels.dock_open(dock);
            panels.set_panel(dock as u8, open);
        }
    }
    // Specchio della visibilità di Cerca: con layout è autorevole il
    // bit del pannello 21 (apertura, × della scheda, trascinamento);
    // senza layout lo mantiene `find_dock::open`/`FindClose`.
    state.find_open = state.panels.panel_open(oxi_session::PANEL_FIND);
    // Finestre staccate i cui pannelli sono stati chiusi dai bit del
    // layout: sono orfane, chiudile; se era l'ultima finestra rimasta
    // (principale già chiusa), esci come in `ReattachPanel`.
    let detached: Vec<(iced::window::Id, u8)> = state
        .detached_panels
        .iter()
        .map(|(&id, &panel)| (id, panel))
        .collect();
    let closed: Vec<iced::window::Id> = detached
        .iter()
        .filter(|(_, panel)| !state.panels.panel_open(*panel))
        .map(|(id, _)| *id)
        .collect();
    if closed.is_empty() {
        return Task::none();
    }
    let mut tasks: Vec<Task<Msg>> = Vec::with_capacity(closed.len() + 1);
    for id in closed {
        state.detached_panels.remove(&id);
        tasks.push(iced::window::close(id));
    }
    state.persist_detached_panels();
    if state.main_closed && state.detached_panels.is_empty() {
        tasks.push(iced::exit());
    }
    Task::batch(tasks)
}

/// Gestisce un messaggio del gruppo (`update_panels_handles` vero).
#[allow(clippy::too_many_lines)]
pub(crate) fn update_panels(state: &mut State, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Preferences(edit) => return preferences::update(state, edit),
        Msg::SettingToggle(kind) => {
            match kind {
                SettingKind::Theme => {
                    if state.settings.follow_system_theme() {
                        state.settings.toggle_follow_system_theme();
                        let next = if state.settings.is_dark() {
                            "Light"
                        } else {
                            "Dark"
                        };
                        state.settings.set_theme(next);
                    } else {
                        state.settings.toggle_theme();
                    }
                }
                SettingKind::LineNumbers => {
                    state.settings.toggle_line_numbers();
                    state.apply_settings();
                }
                SettingKind::Toolbar => {
                    state.settings.toggle_toolbar();
                }
                SettingKind::Statusbar => {
                    state.settings.toggle_statusbar();
                }
                SettingKind::RestoreSession => {
                    state.settings.toggle_restore_session();
                }
                SettingKind::RestoreUnsaved => {
                    state.settings.toggle_restore_unsaved();
                }
                SettingKind::SaveBeforeBuild => {
                    state.settings.toggle_save_before_build();
                }
                SettingKind::RespectMagicProgram => {
                    state.settings.toggle_respect_magic_program();
                }
                SettingKind::LanguageToolEnabled => {
                    state.settings.toggle_languagetool_enabled();
                }
                SettingKind::LatexMenuCompact => {
                    state.settings.toggle_latex_menu_compact();
                }
                SettingKind::FollowSystemTheme => {
                    state.settings.toggle_follow_system_theme();
                }
                SettingKind::MinContrast => {
                    state.settings.toggle_min_contrast();
                }
                SettingKind::LanguageToolAutoStart => {
                    state.settings.toggle_languagetool_auto_start();
                }
                SettingKind::WordWrap => {
                    state.settings.toggle_word_wrap();
                }
                SettingKind::Minimap => {
                    state.settings.toggle_minimap();
                }
                SettingKind::StickyScroll => {
                    state.settings.toggle_sticky_scroll();
                }
                SettingKind::UseTabs => {
                    state.settings.toggle_use_tabs();
                }
                SettingKind::BackupOnSave => {
                    state.settings.toggle_backup_on_save();
                }
                SettingKind::TrimTrailing => {
                    state.settings.toggle_trim_trailing();
                }
                SettingKind::AddNewlineEof => {
                    state.settings.toggle_add_newline_eof();
                }
                SettingKind::AutosaveOnFocusLoss => {
                    state.settings.toggle_autosave_on_focus_loss();
                }
                SettingKind::AutoreloadOnChange => {
                    state.settings.toggle_autoreload_on_change();
                }
                SettingKind::DeferSessionTabs => {
                    state.settings.toggle_defer_session_tabs();
                }
                SettingKind::AutobackupEnabled => {
                    state.settings.toggle_autobackup_enabled();
                    state.last_autobackup = Some(Instant::now());
                }
                SettingKind::AutosaveToBackup => {
                    state.settings.toggle_autosave_to_backup();
                }
                SettingKind::CrashRecovery => {
                    if !state.settings.toggle_crash_recovery() {
                        recovery::clear();
                    }
                    state.recovery_fingerprint = None;
                }
                SettingKind::PanelAlways => {
                    state.settings.toggle_panel_always();
                }
                SettingKind::TriggerOnSave => {
                    state.settings.toggle_trigger_on_save();
                }
                SettingKind::UnifiedErrors => {
                    state.settings.toggle_unified_errors();
                }
                SettingKind::PreviewSyncCursor => {
                    let value = !state.settings.preview_sync_cursor();
                    state.settings.set_preview_sync_cursor(value);
                }
                SettingKind::PreviewMermaid => {
                    state.settings.toggle_preview_mermaid();
                    // L'anteprima aperta si ridisegna con/senza diagrammi.
                    state.mermaid_cache.clear();
                    state.markdown_cache.clear();
                    state.refresh_markdown();
                }
                SettingKind::PreviewRenderer => {
                    state.settings.toggle_preview_renderer();
                    // La pagina corrente va ridisegnata col nuovo motore.
                    if let Some(tab) = state.active() {
                        state.pdf_previews.remove(&tab);
                    }
                }
                SettingKind::VimMode => {
                    state.settings.toggle_vim_mode_enabled();
                    // Subito sui documenti aperti, non al prossimo avvio.
                    state.apply_settings();
                }
                SettingKind::LatexProjectParser => {
                    state.settings.toggle_latex_prefer_project_parser();
                    state.refresh_outline();
                }
                SettingKind::LatexUserConstructs => {
                    state.settings.toggle_latex_user_constructs();
                }
                SettingKind::LatexLayoutOnOpen => {
                    let enabled = state.settings.toggle_latex_layout_on_open();
                    if enabled {
                        if state.active_tab_is_latex() {
                            state.apply_auto_latex_layout();
                        }
                    } else {
                        state.clear_auto_latex_layout();
                    }
                }
                SettingKind::PdfCanvasCycle => {
                    state.settings.cycle_preview_pdf_canvas();
                }
                SettingKind::AutoIndent => {
                    state.settings.toggle_auto_indent();
                }
                SettingKind::Tiling => {
                    state.settings.toggle_tiling();
                }
                SettingKind::AutoRerun => {
                    state.settings.toggle_auto_rerun();
                }
                SettingKind::PreviewSyncReverse => {
                    state.settings.toggle_preview_sync_reverse();
                }
                SettingKind::WindowTitleFullPath => {
                    state.settings.toggle_window_title_full_path();
                }
                SettingKind::AutocompleteEnabled => {
                    let value = !state.settings.autocomplete_enabled();
                    state.settings.set_autocomplete("enabled", value);
                }
            }
            state.apply_settings();
            state.status = match kind {
                SettingKind::Tiling => on_off(
                    "Divisione col trascinamento",
                    state.settings.tiling_enabled(),
                ),
                SettingKind::AutoRerun => {
                    on_off("Riesecuzione automatica", state.settings.auto_rerun())
                }
                SettingKind::PreviewSyncReverse => on_off(
                    "Clic nel PDF → sorgente",
                    state.settings.preview_sync_reverse(),
                ),
                SettingKind::WindowTitleFullPath => on_off(
                    "Percorso completo nella barra del titolo",
                    state.settings.window_title_full_path(),
                ),
                SettingKind::Theme => format!("Tema: {}", state.settings.theme_name()),
                SettingKind::LineNumbers => {
                    on_off("Numeri di riga", state.settings.show_line_numbers())
                }
                SettingKind::Toolbar => on_off("Barra degli strumenti", state.settings.toolbar()),
                SettingKind::Statusbar => on_off("Barra di stato", state.settings.statusbar()),
                SettingKind::RestoreSession => {
                    on_off("Ripristino sessione", state.settings.restore_session())
                }
                SettingKind::RestoreUnsaved => on_off(
                    "Buffer non salvati in sessione",
                    state.settings.restore_unsaved_buffers(),
                ),
                SettingKind::SaveBeforeBuild => on_off(
                    "Salva prima di compilare",
                    state.settings.save_before_build(),
                ),
                SettingKind::RespectMagicProgram => on_off(
                    "Rispetta % !TEX program",
                    state.settings.respect_magic_program(),
                ),
                SettingKind::LatexMenuCompact => {
                    on_off("Menu LaTeX compatto", state.settings.latex_menu_compact())
                }
                SettingKind::LanguageToolEnabled => on_off(
                    "Controllo grammaticale (LanguageTool)",
                    state.settings.languagetool_enabled(),
                ),
                SettingKind::FollowSystemTheme => on_off(
                    "Segui tema di sistema",
                    state.settings.follow_system_theme(),
                ),
                SettingKind::MinContrast => {
                    on_off("Contrasto minimo WCAG AA", state.settings.min_contrast())
                }
                SettingKind::LanguageToolAutoStart => on_off(
                    "Avvio automatico LanguageTool",
                    state.settings.languagetool_auto_start(),
                ),
                SettingKind::WordWrap => on_off("A capo automatico", state.settings.word_wrap()),
                SettingKind::Minimap => on_off("Minimappa", state.settings.show_minimap()),
                SettingKind::StickyScroll => {
                    on_off("Sezione corrente in alto", state.settings.sticky_scroll())
                }
                SettingKind::UseTabs => on_off("Usa tabulazioni", state.settings.use_tabs()),
                SettingKind::BackupOnSave => {
                    on_off("Backup al salvataggio", state.settings.backup_on_save())
                }
                SettingKind::TrimTrailing => on_off(
                    "Rimuovi spazi in coda al salvataggio",
                    state.settings.trim_trailing_on_save(),
                ),
                SettingKind::AddNewlineEof => {
                    on_off("Nuova riga a fine file", state.settings.add_newline_eof())
                }
                SettingKind::AutosaveOnFocusLoss => on_off(
                    "Autosave alla perdita di focus",
                    state.settings.autosave_on_focus_loss(),
                ),
                SettingKind::AutoreloadOnChange => on_off(
                    "Ricarica file modificati su disco",
                    state.settings.autoreload_on_change(),
                ),
                SettingKind::DeferSessionTabs => on_off(
                    "Carica i tab di sessione all'attivazione",
                    state.settings.defer_session_tabs(),
                ),
                SettingKind::AutobackupEnabled => {
                    on_off("Autobackup periodico", state.settings.autobackup_enabled())
                }
                SettingKind::AutosaveToBackup => on_off(
                    "Autosave nella directory di backup",
                    state.settings.autosave_to_backup(),
                ),
                SettingKind::CrashRecovery => on_off(
                    "Ripristino dopo arresto anomalo",
                    state.settings.crash_recovery(),
                ),
                SettingKind::PanelAlways => on_off(
                    "Pannello build sempre visibile",
                    state.settings.panel_always(),
                ),
                SettingKind::TriggerOnSave => {
                    on_off("Compila al salvataggio", state.settings.trigger_on_save())
                }
                SettingKind::UnifiedErrors => on_off(
                    "Errori unificati LSP + Build",
                    state.settings.unified_errors(),
                ),
                SettingKind::PreviewSyncCursor => on_off(
                    "Sincronizzazione cursore ↔ anteprima",
                    state.settings.preview_sync_cursor(),
                ),
                SettingKind::PreviewMermaid => on_off(
                    "Rendering diagrammi Mermaid",
                    state.settings.preview_mermaid(),
                ),
                SettingKind::PreviewRenderer => on_off(
                    "Motore PDF esterno (Poppler)",
                    state.settings.preview_renderer() == "pdftoppm",
                ),
                SettingKind::VimMode => on_off("Modalità Vim", state.settings.vim_mode_enabled()),
                SettingKind::LatexProjectParser => on_off(
                    "Parser di progetto LaTeX (Function List)",
                    state.settings.latex_prefer_project_parser(),
                ),
                SettingKind::LatexUserConstructs => on_off(
                    "Comandi/ambienti definiti nel documento",
                    state.settings.latex_user_constructs(),
                ),
                SettingKind::LatexLayoutOnOpen => on_off(
                    "Layout LaTeX all'apertura di file .tex",
                    state.settings.latex_layout_on_open(),
                ),
                SettingKind::PdfCanvasCycle => {
                    let bg = state.settings.preview_pdf_canvas();
                    if bg.is_empty() {
                        "Sfondo PDF: predefinito".to_string()
                    } else {
                        format!("Sfondo PDF: {bg}")
                    }
                }
                SettingKind::AutoIndent => {
                    on_off("Indentazione automatica", state.settings.auto_indent())
                }
                SettingKind::AutocompleteEnabled => {
                    on_off("Autocompletamento", state.settings.autocomplete_enabled())
                }
            };
        }
        Msg::ToggleLeftPanel => {
            state.focus_mode = false;
            // Chiude tutti i dock; li riapre com'erano (o il file browser).
            if state.panels.docks_open == 0 {
                state.panels.docks_open = state.docks_last.max(1);
                if state.panels.dock_open(1) {
                    state.refresh_outline();
                }
            } else {
                state.docks_last = state.panels.docks_open;
                state.panels.docks_open = 0;
                state.set_editor_keyboard(true);
            }
            let layout_task = reconcile_panel_layout(state);
            state.save_workspace();
            return layout_task;
        }
        Msg::ToggleBottomPanel => {
            state.focus_mode = false;
            state.panels.bottom_open = !state.panels.bottom_open;
            let layout_task = reconcile_panel_layout(state);
            state.save_workspace();
            return layout_task;
        }
        Msg::ToggleRightPanel => {
            state.focus_mode = false;
            state.panels.right_open = !state.panels.right_open;
            let layout_task = reconcile_panel_layout(state);
            state.save_workspace();
            if state.panels.right_open {
                state.refresh_outline();
                state.refresh_markdown();
                let request = request_pdf_preview(state);
                return match pdf_scroll_restore_active_task(state) {
                    Some(scroll) => Task::batch([layout_task, request, scroll]),
                    None => Task::batch([layout_task, request]),
                };
            }
            return layout_task;
        }
        Msg::CloseDock(index) => {
            // I pannelli ≥12 (anteprima/inferiori) non hanno bit legacy:
            // chiudere passa dal layout, gli altri da entrambi i mirror.
            if index < 12 {
                state.panels.set_dock(index, false);
            }
            if index < usize::from(oxi_session::PANELS_TOTAL) {
                state.panels.set_panel(index as u8, false);
            }
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::DockSide(index, right) => {
            // `set_dock_side` sposta nel gruppo in testa all'area
            // (Left/Right canonici) con layout presente, mirror legacy
            // altrimenti: solo cambio lato, come prima.
            state.panels.set_dock_side(index, right);
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::DockMove(index, delta) => {
            // Canonicale: sposta la scheda entro il suo gruppo (dopo
            // l'estrazione `move_panel` inserisce a `pos`, posizione
            // finale desiderata). Senza layout: ordine legacy
            // equivalente a `layout::move_dock` (non dipende più da lì).
            let panel = index as u8;
            let mut handled = false;
            if let Some((area, group_index, tab_index)) = state.panels.panel_location(panel) {
                let target = state.panels.dock_layout.areas[area.index()]
                    .groups
                    .get(group_index)
                    .map(|group| {
                        (
                            group.id,
                            (tab_index as isize + delta)
                                .clamp(0, group.panels.len().saturating_sub(1) as isize)
                                as usize,
                        )
                    });
                if let Some((group_id, pos)) = target
                    && pos != tab_index
                {
                    state.panels.move_panel(panel, area, Some(group_id), pos);
                    state.save_workspace();
                    handled = true;
                }
            }
            if !handled && dock_move_legacy(state, index, delta) {
                handled = true;
            }
            if handled {
                state.popup_menu = None;
                state.set_editor_keyboard(true);
            }
        }
        Msg::DockDragStart(panel) => {
            // Legacy: il trascinamento opera sulle aree, quindi prima
            // si migra (lo snapshot di annullo è già post-migrazione).
            ensure_dock_layout(state);
            // Transato (step 5): snapshot per l'annullo, nessuna mutazione
            // finché `finish_dock_drag` non applica la destinazione.
            state.dock_drag = Some(DockDrag {
                panel,
                origin: state.pointer_pos,
                moved: false,
                target: None,
                snapshot: state.panels.clone(),
            });
            state.popup_menu = None;
        }
        Msg::DockActivate(panel) => {
            // Legacy (schede del pannello inferiore storico): si migra
            // ad aree prima di attivare, così attivazione e drag
            // funzionano dove il pannello si trova.
            ensure_dock_layout(state);
            if panel == oxi_session::PANEL_FIND {
                state.find.loaded = true;
            }
            state.panels.activate_panel(panel);
            // La pressione sulla scheda arma anche il drag transato:
            // senza movimento è un semplice click (commit no-op).
            state.dock_drag = Some(DockDrag {
                panel,
                origin: state.pointer_pos,
                moved: false,
                target: None,
                snapshot: state.panels.clone(),
            });
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::DockMoveTo(panel, area, new_group) => {
            ensure_dock_layout(state);
            if new_group {
                // Gruppo nuovo in coda all'area (`move_panel(None)`).
                state.panels.move_panel(panel, area, None, usize::MAX);
            } else if let Some(group) = state.panels.dock_layout.areas[area.index()]
                .groups
                .first()
                .map(|group| group.id)
            {
                // Primo gruppo esistente dell'area, in coda alle schede.
                state
                    .panels
                    .move_panel(panel, area, Some(group), usize::MAX);
            } else {
                state.panels.move_panel(panel, area, None, usize::MAX);
            }
            state.panels.activate_panel(panel);
            state.save_workspace();
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::FloatPanel(panel) => {
            // Il Cerca ha il suo sistema flottante (impostazione
            // `find/floating` + barra e trasparenza proprie): qui no.
            if panel == oxi_session::PANEL_FIND {
                return Task::none();
            }
            // Già in finestra OS: alza quella, non duplicare.
            if let Some((&id, _)) = state
                .detached_panels
                .iter()
                .find(|&(_, &detached)| detached == panel)
            {
                state.popup_menu = None;
                return iced::window::minimize::<Msg>(id, false)
                    .chain(iced::window::gain_focus(id));
            }
            if state.floating_panels.remove(&panel).is_none() {
                // Legacy: si migra ad aree prima di attivare (come
                // `DockActivate`), poi il pannello va in overlay.
                ensure_dock_layout(state);
                state.panels.activate_panel(panel);
                let origin = default_float_origin(state, panel);
                state.floating_panels.insert(panel, origin);
            }
            state.persist_floating_panels();
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::FloatPanelClose(panel) => {
            state.floating_panels.remove(&panel);
            state.persist_floating_panels();
            if panel < 12 {
                state.panels.set_dock(usize::from(panel), false);
            }
            state.panels.set_panel(panel, false);
            state.popup_menu = None;
            state.set_editor_keyboard(true);
        }
        Msg::FloatPanelDragStart(panel, at) => {
            if let Some(&stored) = state.floating_panels.get(&panel) {
                let origin = clamp_float_origin(state, stored);
                state.floating_drag = Some(FloatPanelDrag {
                    panel,
                    grab: (at.x - origin.0, at.y - origin.1),
                    start: origin,
                });
                state.floating_snap = None;
            }
        }
        Msg::DetachPanel(panel) => {
            // Già staccato: alza la finestra esistente invece di
            // aprirne una seconda (pattern `single_instance::open`).
            let existing = state
                .detached_panels
                .iter()
                .find(|&(_, &detached)| detached == panel)
                .map(|(&id, _)| id);
            if let Some(id) = existing {
                state.popup_menu = None;
                state.set_editor_keyboard(true);
                return iced::window::minimize::<Msg>(id, false)
                    .chain(iced::window::gain_focus(id));
            }
            let (id, task) = iced::window::open(iced::window::Settings {
                size: Size::new(760.0, 520.0),
                min_size: Some(Size::new(320.0, 200.0)),
                exit_on_close_request: false,
                ..Default::default()
            });
            state.detached_panels.insert(id, panel);
            state.persist_detached_panels();
            // Staccato in finestra OS: niente più overlay flottante.
            if state.floating_panels.remove(&panel).is_some() {
                state.persist_floating_panels();
            }
            if panel == oxi_session::PANEL_FIND {
                state.find_open = false;
            }
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            return task.map(|_| Msg::Nothing);
        }
        Msg::ReattachPanel(id) => {
            if let Some(panel) = state.detached_panels.remove(&id) {
                state.panels.activate_panel(panel);
                state.persist_detached_panels();
            }
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            let close = iced::window::close(id);
            // Daemon: se la principale è già chiusa e questo era
            // l'ultimo pannello staccato, esci (niente finestre = processo).
            if state.main_closed && state.detached_panels.is_empty() {
                return Task::batch([close, iced::exit()]);
            }
            return close;
        }
        Msg::DockDragHover(target) => {
            // Solo registrazione: la preview è render (layout), il
            // commit è al rilascio (`finish_dock_drag`).
            if let Some(drag) = &mut state.dock_drag
                && drag.moved
            {
                drag.target = Some(target);
            }
        }
        Msg::DockDragLeave => {
            if let Some(drag) = &mut state.dock_drag {
                drag.target = None;
            }
        }
        Msg::DockDragCancel => {
            cancel_dock_drag(state);
        }
        Msg::StartResizeArea(area) => {
            state.resizing = Some(ResizeKind::Area(area));
        }
        Msg::ExternalChange(edit) => {
            let Some((tab, stamp, len)) = state.external_change.take() else {
                return Task::none();
            };
            let path = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|entry| entry.id == tab)
                .and_then(|entry| entry.path.clone());
            let seen = |state: &mut State| {
                state.follow_mtimes.insert(tab, (stamp, len));
                state.external_notices.remove(&tab);
            };
            match edit {
                ExternalEdit::Reload => {
                    if let Some(path) = &path {
                        state.reload_tab(tab, path);
                    }
                    seen(state);
                    state.set_editor_keyboard(true);
                }
                ExternalEdit::Differences => {
                    seen(state);
                    state.set_editor_keyboard(true);
                    if let Some(path) = &path {
                        return match compare_view::file_source(path) {
                            Ok(source) => compare_view::open(state, Some(source)),
                            Err(error) => {
                                state.status = error;
                                Task::none()
                            }
                        };
                    }
                }
                ExternalEdit::Keep => {
                    seen(state);
                    state.set_editor_keyboard(true);
                    state.status =
                        "Versione in memoria mantenuta: al salvataggio sovrascriverà il file esterno"
                            .to_string();
                }
                ExternalEdit::DiscardTab => {
                    state.set_editor_keyboard(true);
                    state.close(Command::CloseTab {
                        tab,
                        unsaved: UnsavedPolicy::Discard,
                    });
                }
            }
        }
        Msg::BottomTab(index) => {
            // Terminale unificato (upstream 2.3.1): la shell prende il
            // posto del log nel pannello Build.
            if index == 1 {
                state.panels.bottom_tab = 0;
                state.panels.bottom_open = true;
                // Build (13) spostato fuori da Bottom: riapri sul posto.
                if state.panels.has_dock_layout()
                    && let Some(panel) = oxi_session::panel_of_bottom_tab(0)
                {
                    state.panels.activate_panel(panel);
                }
                state.build_tab = 0;
                state.build_terminal = true;
                resize_terminal_pty(state);
                return update(state, Msg::TerminalFocus);
            }
            state.panels.bottom_tab = if index == 2 {
                0
            } else {
                index.min(find_dock::TAB)
            };
            state.panels.bottom_open = true;
            resize_terminal_pty(state);
            state.terminal_focused = false;
            state.set_editor_keyboard(true);
            if state.panels.bottom_tab == 4 {
                state.refresh_spreadsheet();
            }
            if state.panels.bottom_tab == rest_panel::TAB {
                return update(state, Msg::Rest(rest_panel::Edit::Open));
            }
            if state.panels.bottom_tab == pq_panel::TAB {
                return update(state, Msg::Pq(pq_panel::Edit::Open));
            }
            // Pannello spostato fuori da Bottom: attiva dove si trova
            // (REST/PQ sopra si attivano già con la loro `Open`).
            // Dopo i controlli sui mirror qui sopra: `activate_panel`
            // risincronizza i legacy e potrebbe riscrivere `bottom_tab`.
            if state.panels.has_dock_layout()
                && let Some(panel) = oxi_session::panel_of_bottom_tab(state.panels.bottom_tab)
            {
                state.panels.activate_panel(panel);
            }
        }
        Msg::FileBrowserPathInput(value) => state.file_browser_input = value,
        Msg::FileBrowserPathSubmit => {
            let raw = state.file_browser_input.trim().to_string();
            state.file_browser_input.clear();
            if raw.is_empty() {
                return Task::none();
            }
            let path = PathBuf::from(&raw);
            if path.is_dir() {
                file_browser::set_root(state, path);
            } else {
                state.status = format!("Cartella non trovata: {raw}");
            }
        }
        Msg::FileBrowserUp => {
            if let Some(parent) = state.file_browser_root.parent() {
                let parent = parent.to_path_buf();
                file_browser::set_root(state, parent);
            }
        }
        Msg::FileBrowserHome => {
            if let Some(home) = std::env::var_os("HOME") {
                file_browser::set_root(state, PathBuf::from(home));
            }
        }
        Msg::FileBrowserChoose => return file_browser::choose(state),
        Msg::FileBrowserChosen(folder) => {
            if let Some(folder) = folder {
                file_browser::set_root(state, folder);
            }
        }
        Msg::FileBrowserFollow => file_browser::toggle_follow(state),
        Msg::FileBrowserSelect(path) => state.file_browser_selected = Some(path),
        Msg::FileBrowserSort => {
            state.file_browser_descending = !state.file_browser_descending;
            state.refresh_file_browser();
        }
        Msg::FileBrowserOpen(path) => {
            if path.is_dir() {
                state.file_browser_root = path;
                state.expanded_dirs.clear();
                state.refresh_file_browser();
            } else {
                let events = state.open_paths(vec![path]);
                state.handle_events(events);
            }
        }
        Msg::FileBrowserToggle(path) => {
            if !state.expanded_dirs.remove(&path) {
                state.expanded_dirs.insert(path);
            }
            state.refresh_file_browser();
        }
        Msg::PopupOpen(items) => show_popup(state, items),
        Msg::CopyText(text) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.status = "Copiato negli appunti".to_string();
            return iced::clipboard::write(text);
        }
        Msg::ClipboardRemove(index) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            clip_history::ensure_loaded(state);
            if index < state.clipboard_history.len() {
                let _ = state.clipboard_history.remove(index);
                state.clip.selected = None;
                state.clip.dirty = true;
                state.status = "Voce rimossa dalla cronologia appunti".to_string();
            }
        }
        Msg::ClipboardClearHistory => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            clip_history::ensure_loaded(state);
            state.clipboard_history.clear();
            state.clip.selected = None;
            state.clip.dirty = true;
            state.status = "Cronologia appunti svuotata".to_string();
        }
        Msg::OutlineFilter(filter) => {
            state.outline_filter = filter;
            state.set_editor_keyboard(false);
        }
        Msg::OutlineSort => state.outline_sorted = !state.outline_sorted,
        Msg::OutlineRefresh => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            state.refresh_outline();
            state.status = "Struttura aggiornata".to_string();
        }
        Msg::OutlineJumpTo(index) => {
            state.popup_menu = None;
            if let Some(item) = state
                .active()
                .and_then(|tab| state.outline_cache.get(&tab))
                .and_then(|cache| cache.items.get(index))
                .cloned()
            {
                let same_file = active_path(state).is_some_and(|path| path == item.file);
                if same_file || item.file.as_os_str().is_empty() {
                    if let Some(editor) = state.active_editor_mut() {
                        let at = editor.offset_for(item.line, 0);
                        editor.set_selection(Selection::caret(at));
                        editor.ensure_cursor_visible();
                    }
                } else {
                    state.open_path_at(item.file.clone(), item.line + 1, 1);
                }
                state.set_editor_keyboard(true);
            }
        }
        Msg::ResetPanelSize(kind) => match kind {
            ResizeKind::Left => state.panels.left_width = 240,
            ResizeKind::Docks => state.panels.docks_right_width = 240,
            ResizeKind::Bottom => state.panels.bottom_height = 180,
            ResizeKind::Right | ResizeKind::PreviewLeft => state.panels.right_width = 480,
            ResizeKind::PreviewBottom => {
                state.settings.set_preview_height_in_memory(280);
            }
            ResizeKind::Split => state.panels.split_ratio = 50,
            ResizeKind::Area(area) => {
                state.panels.dock_layout.areas[area.index()].size = area.default_size();
                state.panels.sync_legacy();
            }
        },
        Msg::FileBrowserNewFile(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuovo file".to_string(),
                hint: "Nome del file (es. note.txt)".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFile,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserNewFolder(dir) => {
            state.popup_menu = None;
            state.file_op_target = Some(dir);
            state.prompt = Some(Prompt {
                title: "Nuova cartella".to_string(),
                hint: "Nome della cartella".to_string(),
                value: String::new(),
                kind: PromptKind::FileNewFolder,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserRename(path) => {
            state.popup_menu = None;
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            state.file_op_target = Some(path);
            state.prompt = Some(Prompt {
                title: "Rinomina".to_string(),
                hint: "Nuovo nome".to_string(),
                value: name,
                kind: PromptKind::FileRename,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::FileBrowserDelete(path) => file_browser::ask_delete(state, &path),
        Msg::FileBrowserSetRoot(path) => {
            state.set_editor_keyboard(true);
            file_browser::set_root(state, path);
        }
        Msg::ProjectOpen(path) => {
            state.open_project_file(path);
        }
        Msg::Project(edit) => return project::update(state, edit),
        Msg::Include(edit) => return include_list::update(state, edit),
        Msg::Forwarded(delivery) => return single_instance::open(state, delivery),
        Msg::JsonXml(edit) => return json_xml::update(state, edit),
        Msg::Hex(edit) => return hex_view::update(state, edit),
        Msg::Clip(edit) => return clip_history::update(state, edit),
        Msg::PluginManager(edit) => return plugin_manager::update(state, edit),
        Msg::Sessions(edit) => return sessions_dialog::update(state, edit),
        Msg::WebSearch(edit) => return web_search::update(state, edit),
        Msg::Ai(edit) => return ai_panel::update(state, edit),
        Msg::Ftp(edit) => return ftp_panel::update(state, edit),
        Msg::Db(tab, edit) => return db_tab::update(state, tab, edit),
        Msg::DbConn(edit) => return db_tab::dialog_update(state, edit),
        Msg::Rest(edit) => return rest_panel::update(state, edit),
        Msg::Pq(edit) => return pq_panel::update(state, edit),
        Msg::GlobalRefs(edit) => return global_refs_panel::update(state, edit),
        Msg::WordFreq(edit) => return word_freq_panel::update(state, edit),
        Msg::BibEditor(edit) => return bib_editor::update(state, edit),
        Msg::Lt(edit) => return lt_panel::update(state, edit),
        Msg::Sheet(tab, edit) => return sheet_tab::update(state, tab, edit),
        Msg::SheetLoaded(tab, path, result) => {
            if state
                .sheet_tabs
                .get(&tab)
                .is_some_and(|sheet| sheet.path == path)
            {
                match *result {
                    Ok(sheet) => {
                        state.doc_stats.insert(tab, (sheet.rows.len() as u64, 0));
                        state.sheet_tabs.insert(tab, sheet);
                    }
                    Err(error) => {
                        if let Some(sheet) = state.sheet_tabs.get_mut(&tab) {
                            sheet.status = format!("Errore caricamento foglio: {error}");
                        }
                        state.status = format!("Impossibile aprire il file: {error}");
                    }
                }
            }
            return Task::none();
        }
        Msg::CsvOpen(choice) => return sheet_tab::csv_answer(state, choice),
        Msg::CsvRemember(on) => {
            if let Some((_, _, remember)) = &mut state.csv_ask {
                *remember = on;
            }
        }
        Msg::SheetPicked(path) => {
            if let Some(path) = path {
                sheet_tab::open_path(state, path);
            }
        }
        Msg::Compare(edit) => return compare_view::update(state, edit),
        // Ciò che è stato copiato in altre applicazioni mentre si era via.
        Msg::WindowFocused(_) => {
            follow_file_tick(state);
            return iced::clipboard::read().map(Msg::ClipboardSeed);
        }
        Msg::History(edit) => return local_history::update(state, edit),
        Msg::GitRefresh => {
            let dir = git_panel::search_dir(state);
            state.git_panel.scan_generation = state.git_panel.scan_generation.wrapping_add(1);
            let generation = state.git_panel.scan_generation;
            state.git_panel.scanning = true;
            state.status = "Git: scansione repository…".into();
            // Processi git: su un thread bloccante, non su un worker async.
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        let root = gitview::repo_root(&dir)?;
                        let entries = gitview::repo_entries(&root)?;
                        let branch = gitview::current_branch(&root);
                        Some((root, entries, branch))
                    })
                    .await
                    .ok()
                    .flatten()
                },
                move |snapshot| Msg::GitSnapshotDone(generation, snapshot),
            );
        }
        Msg::GitInspected(result) => state.git_inspected(*result),
        Msg::GitSnapshotDone(generation, snapshot) => {
            if generation != state.git_panel.scan_generation {
                return Task::none();
            }
            state.git_panel.scanning = false;
            state.git_tab_snapshot = snapshot;
            return git_panel::refresh_tab(state);
        }
        Msg::BuildTab(index) => {
            state.build_tab = index.min(5);
            if state.build_tab == 5 {
                test_runner::ensure_discovered(state, false);
            }
            if state.build_tab == 3 {
                state.build_tasks = collect_project_tasks(state);
                if state.build_tasks.is_empty() {
                    state.status = "Nessuna attività di progetto".to_string();
                }
            }
        }
        Msg::BuildPanel(edit) => return build_panel::update(state, edit),
        Msg::PdfTab(tab, edit) => return pdf_tab::update(state, tab, edit),
        Msg::InlineMathCheck(generation) => return inline_math::check(state, generation),
        Msg::InlineMathRendered(formula, result) => inline_math::rendered(state, formula, result),
        Msg::InlineMathHide(generation) => inline_math::hide(state, generation),
        Msg::BuildMoreMenu => {
            show_popup(
                state,
                vec![
                    PopupItem::Item("Copia log".to_string(), Msg::CopyBuildLog),
                    PopupItem::Item("Profili…".to_string(), Msg::Activate(Action::BuildProfiles)),
                    PopupItem::Item(
                        "Pulisci ausiliari".to_string(),
                        Msg::Activate(Action::CleanAuxNow),
                    ),
                    PopupItem::Sep,
                    PopupItem::Item("Avvia LSP".to_string(), Msg::LspStart),
                ],
            );
        }
        Msg::GitActionsMenu => {
            if state.git_tab_snapshot.is_none() {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            }
            show_popup(
                state,
                vec![
                    PopupItem::Item("Prepara tutte le modifiche".to_string(), Msg::GitStageAll),
                    PopupItem::Item("Commit…".to_string(), Msg::Git(git_panel::Edit::Commit)),
                    PopupItem::Sep,
                    PopupItem::Item("Push".to_string(), Msg::GitPush),
                    PopupItem::Item("Pull".to_string(), Msg::GitPull),
                    PopupItem::Item("Fetch".to_string(), Msg::GitFetch),
                    PopupItem::Sep,
                    PopupItem::Item("Stash".to_string(), Msg::GitStash),
                    PopupItem::Item("Ripristina stash".to_string(), Msg::GitStashPop),
                ],
            );
        }
        Msg::Git(edit) => return git_panel::update(state, edit),
        Msg::GitStageAll => return run_git_menu_command(state, gitview::stage_all),
        Msg::GitPush => return run_git_menu_command(state, gitview::push),
        Msg::GitPull => return run_git_menu_command(state, gitview::pull),
        Msg::GitFetch => return run_git_menu_command(state, gitview::fetch),
        Msg::GitStash => return run_git_menu_command(state, gitview::stash),
        Msg::GitStashPop => return run_git_menu_command(state, gitview::stash_pop),
        Msg::GitCommandDone(result) => {
            match result {
                Ok(output) => {
                    let last = output.lines().last().unwrap_or("completato").to_string();
                    git_panel::log_line(state, Some(true), last);
                }
                Err(error) => git_panel::log_line(state, Some(false), error),
            }
            return update(state, Msg::GitRefresh);
        }
        Msg::GitCheckout(branch) => {
            state.popup_menu = None;
            state.set_editor_keyboard(true);
            if state.git_panel.busy() {
                state.status = "Operazione Git in corso…".to_string();
                return Task::none();
            }
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                return Task::none();
            };
            git_panel::log_line(state, None, format!("Checkout {branch} in corso…"));
            return Task::perform(
                async move { gitview::checkout_branch(&root, &branch) },
                Msg::GitOpDone,
            );
        }
        Msg::GitBranchMenu => {
            let Some((root, _, _)) = state.git_tab_snapshot.clone() else {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            };
            return Task::perform(
                async move { gitview::local_branches(&root) },
                Msg::GitBranchesDone,
            );
        }
        Msg::GitBranchesDone(branches) => {
            let current = state
                .git_tab_snapshot
                .as_ref()
                .and_then(|(_, _, branch)| branch.clone())
                .unwrap_or_default();
            let mut items: Vec<PopupItem> = branches
                .iter()
                .map(|name| {
                    let mark = if *name == current { "✓ " } else { "" };
                    PopupItem::Item(format!("{mark}{name}"), Msg::GitCheckout(name.clone()))
                })
                .collect();
            items.push(PopupItem::Sep);
            items.push(PopupItem::Item(
                "Nuova branca…".to_string(),
                Msg::GitNewBranchPrompt,
            ));
            show_popup(state, items);
        }
        Msg::GitNewBranchPrompt => {
            state.popup_menu = None;
            state.prompt = Some(Prompt {
                title: "Nuova branca Git".to_string(),
                hint: "Nome della branca (checkout -b)".to_string(),
                value: String::new(),
                kind: PromptKind::GitNewBranch,
            });
            state.set_editor_keyboard(false);
            return operation::focus(PROMPT_INPUT);
        }
        Msg::GitOpDone(result) => match result {
            Ok(()) => {
                git_panel::log_line(state, Some(true), "Operazione completata");
                show_toast(state, "Git: operazione completata".to_string(), None);
                return update(state, Msg::GitRefresh);
            }
            Err(error) => git_panel::log_line(state, Some(false), error),
        },
        Msg::TableDialogClose => {
            state.table_dialog = None;
            state.set_editor_keyboard(true);
        }
        Msg::TableDialogApply => return apply_table_dialog(state),
        Msg::TableCellInput(row, col, value) => {
            if let Some(dlg) = &mut state.table_dialog
                && let Some(latex_tools::TableRow::Data { cells, .. }) = dlg.model.rows.get_mut(row)
            {
                if col >= cells.len() {
                    cells.resize(col + 1, String::new());
                }
                cells[col] = value;
                let data_index = dlg
                    .model
                    .data_row_indices()
                    .iter()
                    .position(|&r| r == row)
                    .unwrap_or(0);
                dlg.selected = (data_index, col);
            }
        }
        Msg::TableSpecInput(value) => {
            if let Some(dlg) = &mut state.table_dialog {
                dlg.model.spec = value;
            }
        }
        Msg::TableAlign(col, align) => {
            if let Some(dlg) = &mut state.table_dialog
                && !dlg.model.set_alignment(col, align)
            {
                state.status =
                    "Allineamento non applicabile: colonna non semplice (p{}, X, modificatori)"
                        .to_string();
            }
        }
        Msg::TableRowInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                dlg.model.insert_row(row);
            }
        }
        Msg::TableRowDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let row = dlg.selected.0;
                if dlg.model.delete_row(row) {
                    let count = dlg.model.data_row_indices().len();
                    dlg.selected.0 = dlg.selected.0.min(count.saturating_sub(1));
                }
            }
        }
        Msg::TableColInsert => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.insert_column(col + 1) {
                    dlg.selected.1 = col + 1;
                }
            }
        }
        Msg::TableColDelete => {
            if let Some(dlg) = &mut state.table_dialog {
                let col = dlg.selected.1;
                if dlg.model.delete_column(col) {
                    let cols = dlg.model.col_count();
                    dlg.selected.1 = dlg.selected.1.min(cols.saturating_sub(1));
                }
            }
        }
        Msg::TabHover(over) => {
            // Un clic non è un trascinamento: niente riordino né cambio
            // pannello finché il puntatore non si è mosso davvero.
            if !state.tab_drag.as_ref().is_some_and(|drag| drag.moved) {
                return Task::none();
            }
            let panel = state.panel_of.get(&over).copied().unwrap_or(0);
            if let Some(drag) = &mut state.tab_drag {
                drag.target = Some(TabDragTarget::Panel(panel));
            }
            if let Some(dragged) = state.tab_reorder
                && dragged != over
                && state.panel_of.get(&dragged).copied().unwrap_or(0) == panel
                && let Some(index) = state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .position(|tab| tab.id == over)
            {
                state.model.apply(Command::MoveTab {
                    tab: dragged,
                    index,
                });
            }
        }
        Msg::TabDragStart(tab) => {
            state.tab_reorder = Some(tab);
            if let Some(split) = &mut state.split {
                let panel = state.panel_of.get(&tab).copied().unwrap_or(0);
                split.active_panel = panel;
            }
            let task = update(state, Msg::Tab(tab));
            if state.settings.tiling_enabled() {
                state.tab_drag = Some(TabDrag {
                    tab,
                    target: None,
                    origin: state.pointer_pos,
                    moved: false,
                });
            }
            return task;
        }
        Msg::TabDragEdge(edge) => {
            if let Some(drag) = &mut state.tab_drag
                && drag.moved
            {
                drag.target = Some(edge);
            }
        }
        Msg::OutlineDragStart(index) => {
            if let Some(tab) = state.active()
                && let Some(item) = state
                    .outline_cache
                    .get(&tab)
                    .and_then(|cache| cache.items.get(index))
            {
                state.outline_drag = Some(OutlineDrag {
                    src: index,
                    target: Some(index),
                    file: item.file.clone(),
                    from_line: item.line,
                    name: item.name.clone(),
                });
            }
        }
        Msg::OutlineDragHover(index) => {
            if let Some(drag) = &mut state.outline_drag {
                drag.target = Some(index);
            }
        }
        Msg::StructureScroll(offset, height) => {
            state.structure_scroll = (offset, height);
        }
        Msg::OutlineGoto(path, line) => {
            let target = state
                .model
                .snapshot()
                .tabs
                .iter()
                .find(|tab| tab.path.as_ref() == Some(&path))
                .map(|tab| tab.id);
            let tab = if let Some(tab) = target {
                state.model.apply(Command::ActivateTab(tab));
                Some(tab)
            } else if path.is_file() {
                let events = state.model.apply(Command::OpenPaths(vec![path.clone()]));
                state.handle_events(events);
                state
                    .model
                    .snapshot()
                    .tabs
                    .iter()
                    .find(|tab| tab.path.as_ref() == Some(&path))
                    .map(|tab| tab.id)
            } else {
                None
            };
            if let Some(tab) = tab
                && let Some(editor) = state.documents.get_mut(&tab)
            {
                let at = editor.offset_for(line, 0);
                editor.set_selection(Selection::caret(at));
                editor.ensure_cursor_visible();
                // Come upstream: dopo il salto si scrive nell'editor.
                editor.request_focus();
                state.set_editor_keyboard(true);
            }
        }
        _ => unreachable!("variante fuori dal gruppo"),
    }
    Task::none()
}

/// Fallback legacy di `Msg::DockMove` senza layout canonico: stesso
/// algoritmo di `app::layout::move_dock` (scambia con il vicino dello
/// stesso lato in `view/dock_order`), senza dipendere da quel modulo.
fn dock_move_legacy(state: &mut State, dock: usize, delta: isize) -> bool {
    if delta == 0 {
        return false;
    }
    let side_right = state.panels.dock_on_right(dock) != state.settings.left_panel_on_right();
    let mut order = state.settings.dock_order();
    let Some(start) = order.iter().position(|entry| *entry == dock) else {
        return false;
    };
    let step = delta.signum();
    let mut moved = false;
    let mut position = start;
    for _ in 0..delta.unsigned_abs() {
        let same_side = |state: &State, other: usize| {
            (state.panels.dock_on_right(other) != state.settings.left_panel_on_right())
                == side_right
        };
        let neighbour = if step < 0 {
            (0..position).rev().find(|at| same_side(state, order[*at]))
        } else {
            (position + 1..order.len()).find(|at| same_side(state, order[*at]))
        };
        let Some(neighbour) = neighbour else {
            break;
        };
        order.swap(position, neighbour);
        position = neighbour;
        moved = true;
    }
    if moved {
        let _ = state.settings.set_dock_order(&order);
        let _ = state.settings.save();
    }
    moved
}
