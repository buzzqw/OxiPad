//! Impostazioni OxiPad: TOML versionato (`oxi-config`), import 2.x una tantum
//! e applicazione alle metriche dell'editor.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use oxi_config::{SettingValue, SettingsFile, import_qsettings_ini};
use oxi_editor::Editor;

use crate::paths;

/// Limiti dello zoom dell'interfaccia (`view/ui_scale`, percento).
pub const UI_SCALE_MIN: i64 = 80;
pub const UI_SCALE_MAX: i64 = 200;

#[derive(Clone)]
pub struct AppSettings {
    file: SettingsFile,
    path: PathBuf,
    /// Messaggio da mostrare nella statusbar (import, errore, ...).
    pub note: Option<String>,
    /// Cache in memoria dei conteggi completamento
    /// (`latex/completion_usage_counts`), parsata una sola volta
    /// al caricamento: prima `completion_usage_map()` ri-parsava
    /// il JSON TOML a ogni refresh del popup. È la sorgente
    /// autorevole dopo il load; `flush_usage_counts()` (o il
    /// prossimo `set()` qualsiasi) la riversa nel file nello
    /// stesso formato/chiavi di sempre.
    usage_cache: std::collections::HashMap<String, i64>,
    /// Come sopra per `latex/env_usage_counts`.
    env_usage_cache: std::collections::HashMap<String, i64>,
    /// `true` se la cache rispettiva ha incrementi non ancora
    /// salvati su disco (vedi `track_*`).
    usage_dirty: bool,
    env_usage_dirty: bool,
}

impl AppSettings {
    /// Carica `settings.toml`; al primo avvio importa il QSettings 2.x.
    pub fn load() -> Self {
        Self::load_from(paths::settings_path(), paths::legacy_settings_path())
    }

    pub fn load_from(path: PathBuf, legacy: Option<PathBuf>) -> Self {
        if path.is_file() {
            return match SettingsFile::load(&path) {
                Ok(file) => {
                    let unknown = file.unknown_keys();
                    let note = if unknown.is_empty() {
                        None
                    } else {
                        Some(format!(
                            "Chiavi impostazioni sconosciute ignorate: {}",
                            unknown.join(", ")
                        ))
                    };
                    Self::from_file(file, path, note)
                }
                Err(error) => {
                    // Backup del file corrotto prima che la prima `set()`
                    // lo sovrascriva con i soli default: recuperabile a mano.
                    let backup = path.with_extension("toml.bak-corrupt");
                    let _ = std::fs::copy(&path, &backup);
                    Self::from_file(
                        SettingsFile::new(),
                        path,
                        Some(format!(
                            "Impostazioni non valide: {error} (copia in {})",
                            backup.display()
                        )),
                    )
                }
            };
        }

        let Some(legacy) = legacy.filter(|path| path.is_file()) else {
            return Self::from_file(SettingsFile::new(), path, None);
        };
        let note = match std::fs::read_to_string(&legacy) {
            Ok(text) => {
                let mut file = import_qsettings_ini(&text);
                // La chiave API non deve mai finire in chiaro in settings.toml
                // (né nella copia di backup): si migra prima del primo salvataggio.
                let legacy_key = file
                    .get_str("ai/api_key")
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if !legacy_key.is_empty() {
                    file.unset("ai/api_key");
                    let secrets = path.with_file_name("secrets.toml");
                    if let Ok(mut secret_file) = SettingsFile::load_or_default(&secrets)
                        && secret_file
                            .set("ai/api_key", oxi_config::SettingValue::String(legacy_key))
                            .is_ok()
                    {
                        let _ = secret_file.save_private(&secrets);
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let _ = std::fs::set_permissions(
                                &secrets,
                                std::fs::Permissions::from_mode(0o600),
                            );
                        }
                    }
                }
                let backup = path.with_extension("toml.bak-2x");
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::copy(&legacy, &backup);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ =
                        std::fs::set_permissions(&backup, std::fs::Permissions::from_mode(0o600));
                }
                match file.save(&path) {
                    Ok(()) => Some(format!("Impostazioni 2.x importate in {}", path.display())),
                    Err(error) => Some(format!("Import impostazioni non salvato: {error}")),
                }
            }
            Err(error) => Some(format!("Impostazioni 2.x non leggibili: {error}")),
        };
        let file = SettingsFile::load_or_default(&path).unwrap_or_default();
        Self::from_file(file, path, note)
    }

    /// Costruisce da file già caricato, parsando una sola volta le
    /// due mappe conteggi nella cache in memoria.
    fn from_file(file: SettingsFile, path: PathBuf, note: Option<String>) -> Self {
        let usage_cache = parse_counts_json(
            &file
                .get_str("latex/completion_usage_counts")
                .unwrap_or_default(),
        );
        let env_usage_cache =
            parse_counts_json(&file.get_str("latex/env_usage_counts").unwrap_or_default());
        let mut settings = Self {
            file,
            path,
            note,
            usage_cache,
            env_usage_cache,
            usage_dirty: false,
            env_usage_dirty: false,
        };
        settings.migrate_legacy_ai_key();
        settings
    }

    /// Migrazione una tantum: un `ai/api_key` finito in `settings.toml`
    /// (import QSettings) viene spostato nel file segreti dedicato e
    /// rimosso dal file principale.
    fn migrate_legacy_ai_key(&mut self) {
        let main_key = self.file.get_str("ai/api_key").unwrap_or_default();
        if main_key.trim().is_empty() {
            return;
        }
        if self.ai_api_key().trim().is_empty() {
            self.set_ai_api_key(&main_key);
        }
        self.file.unset("ai/api_key");
        let _ = self.file.save(&self.path);
    }

    pub fn save(&self) -> Result<(), oxi_config::SettingsError> {
        self.file.save(&self.path)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn font_size(&self) -> i64 {
        self.file
            .get_int("editor/font_size")
            .unwrap_or(11)
            .clamp(8, 48)
    }

    pub fn tab_width(&self) -> usize {
        self.file
            .get_int("editor/tab_width")
            .unwrap_or(4)
            .clamp(1, 16) as usize
    }

    pub fn show_line_numbers(&self) -> bool {
        self.file
            .get_bool("editor/show_line_numbers")
            .unwrap_or(true)
    }

    /// Margine di piegatura nel gutter (`editor/show_fold_margin`).
    pub fn show_fold_margin(&self) -> bool {
        self.file
            .get_bool("editor/show_fold_margin")
            .unwrap_or(true)
    }

    pub fn toggle_fold_margin(&mut self) -> bool {
        let value = !self.show_fold_margin();
        self.set("editor/show_fold_margin", SettingValue::Bool(value))
    }

    /// Barra di ricerca rapida nella toolbar (`view/quick_search`).
    pub fn quick_search(&self) -> bool {
        self.file.get_bool("view/quick_search").unwrap_or(false)
    }

    pub fn toggle_quick_search(&mut self) -> bool {
        let value = !self.quick_search();
        self.set("view/quick_search", SettingValue::Bool(value))
    }

    /// Percorso completo del file attivo nella barra del titolo della
    /// finestra (`view/window_title_full_path`, default attivo).
    pub fn window_title_full_path(&self) -> bool {
        self.file
            .get_bool("view/window_title_full_path")
            .unwrap_or(true)
    }

    pub fn toggle_window_title_full_path(&mut self) -> bool {
        let value = !self.window_title_full_path();
        self.set("view/window_title_full_path", SettingValue::Bool(value))
    }

    /// Pulsanti della barra principale (`toolbar/items`); chiave assente
    /// o lista vuota = elenco predefinito upstream.
    pub fn toolbar_items(&self) -> Vec<String> {
        match self.file.get_or(
            "toolbar/items",
            SettingValue::StringList(crate::toolbars::default_toolbar_items()),
        ) {
            SettingValue::StringList(items) if !items.is_empty() => items,
            _ => crate::toolbars::default_toolbar_items(),
        }
    }

    pub fn set_toolbar_items(&mut self, items: &[String]) -> bool {
        if self.toolbar_items() == items {
            return false;
        }
        self.set("toolbar/items", SettingValue::StringList(items.to_vec()))
    }

    pub fn word_wrap(&self) -> bool {
        self.file.get_bool("editor/word_wrap").unwrap_or(false)
    }

    pub fn show_minimap(&self) -> bool {
        self.file.get_bool("editor/show_minimap").unwrap_or(false)
    }

    /// Barra di navigazione (breadcrumbs) sopra l'editor, default spenta.
    pub fn breadcrumbs_enabled(&self) -> bool {
        self.file.get_bool("editor/breadcrumbs").unwrap_or(false)
    }

    pub fn toggle_breadcrumbs(&mut self) -> bool {
        let value = !self.breadcrumbs_enabled();
        self.set("editor/breadcrumbs", SettingValue::Bool(value));
        value
    }

    /// Intestazioni della sezione o del blocco corrente in cima
    /// all'editor, default spente.
    pub fn sticky_scroll(&self) -> bool {
        self.file.get_bool("editor/sticky_scroll").unwrap_or(false)
    }

    pub fn toggle_sticky_scroll(&mut self) -> bool {
        let value = !self.sticky_scroll();
        self.set("editor/sticky_scroll", SettingValue::Bool(value));
        value
    }

    pub fn minimap_hover_preview(&self) -> bool {
        self.file
            .get_bool("editor/minimap_hover_preview")
            .unwrap_or(false)
    }

    pub fn toggle_minimap_hover_preview(&mut self) -> bool {
        let value = !self.minimap_hover_preview();
        self.set("editor/minimap_hover_preview", SettingValue::Bool(value))
    }

    pub fn show_whitespace(&self) -> bool {
        self.file
            .get_bool("editor/show_whitespace")
            .unwrap_or(false)
    }

    pub fn toggle_show_whitespace(&mut self) -> bool {
        let value = !self.show_whitespace();
        self.set("editor/show_whitespace", SettingValue::Bool(value))
    }

    pub fn show_eol(&self) -> bool {
        self.file.get_bool("editor/show_eol").unwrap_or(false)
    }

    pub fn toggle_show_eol(&mut self) -> bool {
        let value = !self.show_eol();
        self.set("editor/show_eol", SettingValue::Bool(value))
    }

    pub fn typewriter_mode(&self) -> bool {
        self.file
            .get_bool("editor/typewriter_mode")
            .unwrap_or(false)
    }

    pub fn toggle_typewriter_mode(&mut self) -> bool {
        let value = !self.typewriter_mode();
        self.set("editor/typewriter_mode", SettingValue::Bool(value))
    }

    pub fn focus_mode(&self) -> bool {
        self.file.get_bool("view/focus_mode").unwrap_or(false)
    }

    pub fn set_focus_mode(&mut self, enabled: bool) -> bool {
        if enabled == self.focus_mode() {
            return false;
        }
        self.set("view/focus_mode", SettingValue::Bool(enabled))
    }

    /// Sincronizzazione dello zoom tra i pannelli della vista divisa
    /// (`view/split_sync_zoom`, come l'upstream).
    /// Drag&drop dei tab per il tiling (`view/tiling_enabled`).
    pub fn tiling_enabled(&self) -> bool {
        self.file.get_bool("view/tiling_enabled").unwrap_or(true)
    }

    /// Parte dell'editor, in percento, che al bordo attiva la divisione.
    /// Pannello Cerca/Sostituisci fluttuante sopra l'editor (upstream lo
    /// staccava come finestra del dock).
    pub fn find_floating(&self) -> bool {
        self.file.get_bool("find/floating").unwrap_or(false)
    }

    pub fn set_find_floating(&mut self, value: bool) -> bool {
        self.set("find/floating", SettingValue::Bool(value))
    }

    /// Trasparenza del pannello fluttuante (`find/transparent_enabled` e
    /// `find/opacity` di upstream, 20–100, predefinita 70).
    pub fn find_transparent(&self) -> bool {
        self.file
            .get_bool("find/transparent_enabled")
            .unwrap_or(false)
    }

    pub fn set_find_transparent(&mut self, value: bool) -> bool {
        self.set("find/transparent_enabled", SettingValue::Bool(value))
    }

    pub fn find_opacity(&self) -> u8 {
        self.file
            .get_int("find/opacity")
            .unwrap_or(70)
            .clamp(20, 100) as u8
    }

    pub fn set_find_opacity(&mut self, value: u8) -> bool {
        self.set(
            "find/opacity",
            SettingValue::Int(i64::from(value.clamp(20, 100))),
        )
    }

    pub fn tiling_edge_percent(&self) -> i64 {
        self.file
            .get_int("view/tiling_edge_percent")
            .unwrap_or(25)
            .clamp(10, 45)
    }

    pub fn set_tiling_edge_percent(&mut self, value: i64) -> bool {
        let value = value.clamp(10, 45);
        value != self.tiling_edge_percent()
            && self.set("view/tiling_edge_percent", SettingValue::Int(value))
    }

    pub fn toggle_tiling(&mut self) -> bool {
        let value = !self.tiling_enabled();
        self.set("view/tiling_enabled", SettingValue::Bool(value)) && value
    }

    /// «Riesegui LaTeX se servono più passaggi».
    pub fn auto_rerun(&self) -> bool {
        self.file.get_bool("build/auto_rerun").unwrap_or(true)
    }

    pub fn toggle_auto_rerun(&mut self) -> bool {
        let value = !self.auto_rerun();
        self.set("build/auto_rerun", SettingValue::Bool(value)) && value
    }

    /// «Clic nel PDF → sorgente».
    pub fn preview_sync_reverse(&self) -> bool {
        self.file.get_bool("preview/sync_reverse").unwrap_or(true)
    }

    pub fn toggle_preview_sync_reverse(&mut self) -> bool {
        let value = !self.preview_sync_reverse();
        self.set("preview/sync_reverse", SettingValue::Bool(value)) && value
    }

    pub fn split_sync_zoom(&self) -> bool {
        self.file.get_bool("view/split_sync_zoom").unwrap_or(false)
    }

    pub fn set_split_sync_zoom(&mut self, enabled: bool) -> bool {
        if enabled == self.split_sync_zoom() {
            return false;
        }
        self.set("view/split_sync_zoom", SettingValue::Bool(enabled))
    }

    pub fn split_sync_cursor(&self) -> bool {
        self.file
            .get_bool("view/split_sync_cursor")
            .unwrap_or(false)
    }

    pub fn set_split_sync_cursor(&mut self, enabled: bool) -> bool {
        if enabled == self.split_sync_cursor() {
            return false;
        }
        self.set("view/split_sync_cursor", SettingValue::Bool(enabled))
    }

    pub fn string_list(&self, key: &str) -> Vec<String> {
        match self.file.get(key) {
            Some(SettingValue::StringList(list)) => list,
            _ => Vec::new(),
        }
    }

    pub fn set_string_list(&mut self, key: &str, list: &[String]) -> bool {
        if self.string_list(key) == list {
            return false;
        }
        self.set(key, SettingValue::StringList(list.to_vec()))
    }

    pub fn writing_goal(&self) -> usize {
        self.file
            .get_int("editor/writing_goal")
            .unwrap_or(0)
            .max(0)
            .unsigned_abs() as usize
    }

    pub fn set_writing_goal(&mut self, goal: usize) -> bool {
        if goal == self.writing_goal() {
            return false;
        }
        self.set(
            "editor/writing_goal",
            SettingValue::Int(i64::try_from(goal).unwrap_or(0)),
        )
    }

    pub fn panel_zoom(&self) -> bool {
        self.file.get_bool("view/panel_zoom").unwrap_or(false)
    }

    pub fn set_panel_zoom(&mut self, enabled: bool) -> bool {
        if enabled == self.panel_zoom() {
            return false;
        }
        self.set("view/panel_zoom", SettingValue::Bool(enabled))
    }

    pub fn git_gutter(&self) -> bool {
        self.file.get_bool("editor/git_gutter").unwrap_or(true)
    }

    pub fn toggle_git_gutter(&mut self) -> bool {
        let value = !self.git_gutter();
        self.set("editor/git_gutter", SettingValue::Bool(value))
    }

    pub fn git_blame_inline(&self) -> bool {
        self.file
            .get_bool("editor/git_blame_inline")
            .unwrap_or(false)
    }

    pub fn toggle_git_blame_inline(&mut self) -> bool {
        let value = !self.git_blame_inline();
        self.set("editor/git_blame_inline", SettingValue::Bool(value))
    }

    /// Timeout di build in secondi; `0` = nessun timeout, come
    /// upstream (`build/timeout_seconds`, spin 0–86400). Il vecchio
    /// clamp 10–3600 uccideva le build lunghe con valore importato 0.
    pub fn build_timeout(&self) -> u64 {
        match self.file.get_int("build/timeout_seconds") {
            None => 300,
            Some(value) if value <= 0 => 0,
            Some(value) => value.clamp(1, 86_400) as u64,
        }
    }

    pub fn build_engine(&self) -> String {
        self.file
            .get_str("build/engine")
            .unwrap_or_else(|| "latexmk".to_string())
    }

    pub fn set_build_engine(&mut self, engine: &str) -> bool {
        let engine = oxi_build::normalize_profile(engine);
        if engine == self.build_engine() {
            return false;
        }
        self.set("build/engine", SettingValue::String(engine.to_string()))
    }

    fn build_flag(&self, key: &str, default: bool) -> bool {
        self.file.get_bool(key).unwrap_or(default)
    }

    fn toggle_build_flag(&mut self, key: &str, default: bool) -> bool {
        let value = !self.build_flag(key, default);
        self.set(key, SettingValue::Bool(value))
    }

    pub fn clean_aux_before(&self) -> bool {
        self.build_flag("build/clean_aux_before_compile", false)
    }

    pub fn toggle_clean_aux_before(&mut self) -> bool {
        self.toggle_build_flag("build/clean_aux_before_compile", false)
    }

    pub fn clean_aux_after(&self) -> bool {
        self.build_flag("build/clean_aux_after_compile", false)
    }

    pub fn toggle_clean_aux_after(&mut self) -> bool {
        self.toggle_build_flag("build/clean_aux_after_compile", false)
    }

    pub fn keep_synctex(&self) -> bool {
        self.build_flag("build/keep_synctex", true)
    }

    pub fn toggle_keep_synctex(&mut self) -> bool {
        self.toggle_build_flag("build/keep_synctex", true)
    }

    pub fn draft_mode(&self) -> bool {
        self.build_flag("build/draft_mode", false)
    }

    pub fn toggle_draft_mode(&mut self) -> bool {
        self.toggle_build_flag("build/draft_mode", false)
    }

    pub fn latex_auxiliary_auto(&self) -> bool {
        self.build_flag("build/latex_auxiliary_auto", true)
    }

    pub fn toggle_latex_auxiliary_auto(&mut self) -> bool {
        self.toggle_build_flag("build/latex_auxiliary_auto", true)
    }

    pub fn latex_auto_clean_retry(&self) -> bool {
        self.build_flag("build/latex_auto_clean_retry", true)
    }

    pub fn respect_magic_program(&self) -> bool {
        self.build_flag("build/respect_magic_program", true)
    }

    pub fn save_before_build(&self) -> bool {
        self.build_flag("build/save_before", true)
    }

    pub fn toggle_latex_auto_clean_retry(&mut self) -> bool {
        self.toggle_build_flag("build/latex_auto_clean_retry", true)
    }

    pub fn trigger_on_save(&self) -> bool {
        self.build_flag("build/trigger_on_save", false)
    }

    pub fn toggle_trigger_on_save(&mut self) -> bool {
        self.toggle_build_flag("build/trigger_on_save", false)
    }

    pub fn trigger_on_edit(&self) -> bool {
        self.build_flag("build/trigger_on_edit", false)
    }

    pub fn toggle_trigger_on_edit(&mut self) -> bool {
        self.toggle_build_flag("build/trigger_on_edit", false)
    }

    pub fn trigger_on_file_change(&self) -> bool {
        self.build_flag("build/trigger_on_file_change", false)
    }

    pub fn toggle_trigger_on_file_change(&mut self) -> bool {
        self.toggle_build_flag("build/trigger_on_file_change", false)
    }

    pub fn unified_errors(&self) -> bool {
        self.build_flag("build/unified_errors", true)
    }

    pub fn toggle_unified_errors(&mut self) -> bool {
        self.toggle_build_flag("build/unified_errors", true)
    }

    pub fn restore_session(&self) -> bool {
        self.file.get_bool("file/restore_session").unwrap_or(true)
    }

    pub fn restore_unsaved_buffers(&self) -> bool {
        self.file.get_bool("file/restore_unsaved").unwrap_or(true)
    }

    pub fn toggle_restore_unsaved(&mut self) -> bool {
        let value = !self.restore_unsaved_buffers();
        self.set("file/restore_unsaved", SettingValue::Bool(value))
    }

    pub fn toggle_save_before_build(&mut self) -> bool {
        self.toggle_build_flag("build/save_before", true)
    }

    pub fn toggle_respect_magic_program(&mut self) -> bool {
        self.toggle_build_flag("build/respect_magic_program", true)
    }

    pub fn backup_on_save(&self) -> bool {
        self.file.get_bool("file/backup_on_save").unwrap_or(false)
    }

    pub fn trim_trailing_on_save(&self) -> bool {
        self.file.get_bool("file/trim_trailing").unwrap_or(false)
    }

    pub fn add_newline_eof(&self) -> bool {
        self.file.get_bool("file/add_newline_eof").unwrap_or(true)
    }

    pub fn toggle_backup_on_save(&mut self) -> bool {
        let value = !self.backup_on_save();
        self.set("file/backup_on_save", SettingValue::Bool(value)) && value
    }

    pub fn toggle_trim_trailing(&mut self) -> bool {
        let value = !self.trim_trailing_on_save();
        self.set("file/trim_trailing", SettingValue::Bool(value)) && value
    }

    pub fn toggle_add_newline_eof(&mut self) -> bool {
        let value = !self.add_newline_eof();
        self.set("file/add_newline_eof", SettingValue::Bool(value)) && value
    }

    pub fn autosave_on_focus_loss(&self) -> bool {
        self.file
            .get_bool("file/autosave_on_focus_loss")
            .unwrap_or(false)
    }

    pub fn toggle_autosave_on_focus_loss(&mut self) -> bool {
        let value = !self.autosave_on_focus_loss();
        self.set("file/autosave_on_focus_loss", SettingValue::Bool(value)) && value
    }

    pub fn autoreload_on_change(&self) -> bool {
        self.file
            .get_bool("file/autoreload_on_change")
            .unwrap_or(false)
    }

    pub fn toggle_autoreload_on_change(&mut self) -> bool {
        let value = !self.autoreload_on_change();
        self.set("file/autoreload_on_change", SettingValue::Bool(value)) && value
    }

    pub fn defer_session_tabs(&self) -> bool {
        self.file
            .get_bool("file/defer_session_tabs")
            .unwrap_or(true)
    }

    pub fn toggle_defer_session_tabs(&mut self) -> bool {
        let value = !self.defer_session_tabs();
        self.set("file/defer_session_tabs", SettingValue::Bool(value)) && value
    }

    pub fn defer_tabs_threshold_mb(&self) -> i64 {
        self.file
            .get_int("file/defer_tabs_threshold_mb")
            .unwrap_or(4)
            .clamp(0, 64)
    }

    pub fn set_defer_tabs_threshold_mb(&mut self, value: i64) -> bool {
        let value = value.clamp(0, 64);
        if value == self.defer_tabs_threshold_mb() {
            return false;
        }
        self.set("file/defer_tabs_threshold_mb", SettingValue::Int(value))
    }

    pub fn autobackup_max_per_file(&self) -> usize {
        let value = self
            .file
            .get_int("file/autobackup_max_per_file")
            .unwrap_or(20);
        usize::try_from(value).unwrap_or(20)
    }

    pub fn autobackup_enabled(&self) -> bool {
        self.file
            .get_bool("file/autobackup_enabled")
            .unwrap_or(false)
    }

    pub fn toggle_autobackup_enabled(&mut self) -> bool {
        let value = !self.autobackup_enabled();
        self.set("file/autobackup_enabled", SettingValue::Bool(value)) && value
    }

    pub fn autosave_to_backup(&self) -> bool {
        self.file
            .get_bool("file/autosave_to_backup")
            .unwrap_or(false)
    }

    /// Ripristino dopo arresto anomalo (`recovery.json`), acceso di serie.
    pub fn crash_recovery(&self) -> bool {
        self.file.get_bool("file/crash_recovery").unwrap_or(true)
    }

    pub fn toggle_crash_recovery(&mut self) -> bool {
        let value = !self.crash_recovery();
        self.set("file/crash_recovery", SettingValue::Bool(value)) && value
    }

    pub fn toggle_autosave_to_backup(&mut self) -> bool {
        let value = !self.autosave_to_backup();
        self.set("file/autosave_to_backup", SettingValue::Bool(value)) && value
    }

    pub fn autobackup_interval_min(&self) -> i64 {
        self.file
            .get_int("file/autobackup_interval")
            .unwrap_or(5)
            .clamp(1, 120)
    }

    pub fn set_autobackup_interval_min(&mut self, value: i64) -> bool {
        let value = value.clamp(1, 120);
        if value == self.autobackup_interval_min() {
            return false;
        }
        self.set("file/autobackup_interval", SettingValue::Int(value))
    }

    pub fn autobackup_dir(&self) -> String {
        self.file.get_str("file/autobackup_dir").unwrap_or_default()
    }

    pub fn set_autobackup_dir(&mut self, dir: &str) -> bool {
        if dir.trim() == self.autobackup_dir() {
            return false;
        }
        self.set(
            "file/autobackup_dir",
            SettingValue::String(dir.trim().to_string()),
        )
    }

    pub fn recent_max(&self) -> usize {
        self.file
            .get_int("file/recent_max")
            .unwrap_or(20)
            .clamp(5, 50) as usize
    }

    pub fn set_recent_max(&mut self, value: i64) -> bool {
        let value = value.clamp(5, 50);
        if value as usize == self.recent_max() {
            return false;
        }
        self.set("file/recent_max", SettingValue::Int(value))
    }

    pub fn set_default_encoding(&mut self, encoding: &str) -> bool {
        const ALLOWED: [&str; 6] = [
            "UTF-8",
            "UTF-8-BOM",
            "Latin-1",
            "CP1252",
            "GB2312",
            "UTF-16",
        ];
        if !ALLOWED.contains(&encoding) || encoding == self.default_encoding() {
            return false;
        }
        self.set(
            "file/default_encoding",
            SettingValue::String(encoding.to_string()),
        )
    }

    /// Nome visuale del fine riga predefinito (`LF`/`CRLF`/`CR`), per le
    /// liste di scelta: [`Self::default_line_ending`] dà la sequenza reale.
    pub fn default_line_ending_name(&self) -> &'static str {
        match self.default_line_ending() {
            "\r\n" => "CRLF",
            "\r" => "CR",
            _ => "LF",
        }
    }

    pub fn set_default_line_ending_pref(&mut self, ending: &str) -> bool {
        if !matches!(ending, "LF" | "CRLF" | "CR") || ending == self.default_line_ending_name() {
            return false;
        }
        self.set(
            "file/default_line_ending",
            SettingValue::String(ending.to_string()),
        )
    }

    pub fn panel_always(&self) -> bool {
        self.file.get_bool("build/panel_always").unwrap_or(true)
    }

    pub fn toggle_panel_always(&mut self) -> bool {
        let value = !self.panel_always();
        self.set("build/panel_always", SettingValue::Bool(value)) && value
    }

    pub fn set_build_output_max_lines(&mut self, value: i64) -> bool {
        let value = value.clamp(100, 100_000);
        if value as usize == self.build_output_max_lines() {
            return false;
        }
        self.set("build/output_max_lines", SettingValue::Int(value))
    }

    pub fn set_build_timeout(&mut self, value: i64) -> bool {
        let value = value.clamp(0, 86_400);
        if value as u64 == self.build_timeout() {
            return false;
        }
        self.set("build/timeout_seconds", SettingValue::Int(value))
    }

    pub fn terminal_cmd(&self) -> String {
        self.file.get_str("build/terminal_cmd").unwrap_or_default()
    }

    pub fn set_terminal_cmd(&mut self, cmd: &str) -> bool {
        if cmd.trim() == self.terminal_cmd() {
            return false;
        }
        self.set(
            "build/terminal_cmd",
            SettingValue::String(cmd.trim().to_string()),
        )
    }

    pub fn edge_column(&self) -> usize {
        self.file
            .get_int("editor/edge_column")
            .unwrap_or(0)
            .clamp(0, 300) as usize
    }

    pub fn set_edge_column(&mut self, value: i64) -> bool {
        let value = value.clamp(0, 300);
        if value as usize == self.edge_column() {
            return false;
        }
        self.set("editor/edge_column", SettingValue::Int(value))
    }

    pub fn typewriter_deadzone(&self) -> usize {
        self.file
            .get_int("editor/typewriter_deadzone")
            .unwrap_or(0)
            .clamp(0, 20) as usize
    }

    pub fn set_typewriter_deadzone(&mut self, value: i64) -> bool {
        let value = value.clamp(0, 20);
        if value as usize == self.typewriter_deadzone() {
            return false;
        }
        self.set("editor/typewriter_deadzone", SettingValue::Int(value))
    }

    pub fn vim_mode_enabled(&self) -> bool {
        self.file
            .get_bool("editor/vim_mode_enabled")
            .unwrap_or(false)
    }

    pub fn toggle_vim_mode_enabled(&mut self) -> bool {
        let value = !self.vim_mode_enabled();
        self.set("editor/vim_mode_enabled", SettingValue::Bool(value)) && value
    }

    pub fn toggle_use_tabs(&mut self) -> bool {
        let value = !self.use_tabs();
        let _saved = self.set_use_tabs(value);
        value
    }

    pub fn preview_links_highlight(&self) -> bool {
        self.file
            .get_bool("preview/links_highlight")
            .unwrap_or(true)
    }

    pub fn toggle_preview_links_highlight(&mut self) -> bool {
        let value = !self.preview_links_highlight();
        self.set("preview/links_highlight", SettingValue::Bool(value)) && value
    }

    pub fn preview_mermaid(&self) -> bool {
        self.file.get_bool("preview/mermaid").unwrap_or(true)
    }

    pub fn toggle_preview_mermaid(&mut self) -> bool {
        let value = !self.preview_mermaid();
        self.set("preview/mermaid", SettingValue::Bool(value)) && value
    }

    pub fn set_preview_external_viewer_command(&mut self, cmd: &str) -> bool {
        if cmd.trim() == self.preview_external_viewer().unwrap_or_default() {
            return false;
        }
        self.set(
            "preview/external_viewer_command",
            SettingValue::String(cmd.trim().to_string()),
        )
    }

    pub fn autocomplete_enabled(&self) -> bool {
        self.file.get_bool("autocomplete/enabled").unwrap_or(true)
    }

    pub fn autocomplete_lsp(&self) -> bool {
        self.file.get_bool("autocomplete/lsp").unwrap_or(true)
    }

    /// Vero se l'utente ha scelto esplicitamente LSP on/off (non il default).
    pub fn autocomplete_lsp_explicit(&self) -> bool {
        self.file.get("autocomplete/lsp").is_some()
    }

    /// Comandi LSP per estensione (`rs=rust-analyzer; go=gopls`).
    pub fn lsp_commands(&self) -> String {
        self.file.get_str("lsp/commands").unwrap_or_default()
    }

    pub fn set_lsp_commands(&mut self, value: &str) -> bool {
        self.set(
            "lsp/commands",
            SettingValue::String(value.trim().to_string()),
        )
    }

    /// Comando LSP configurato per un'estensione (senza punto), se presente.
    pub fn lsp_command_override(&self, extension: &str) -> Option<String> {
        let wanted = extension.trim_start_matches('.').to_ascii_lowercase();
        for entry in self.lsp_commands().split([';', '\n']) {
            let Some((key, command)) = entry.split_once('=') else {
                continue;
            };
            let key = key.trim().trim_start_matches('.').to_ascii_lowercase();
            let command = command.trim();
            if key == wanted && !command.is_empty() {
                return Some(command.to_string());
            }
        }
        None
    }

    pub fn lsp_diagnostics_on_save(&self) -> bool {
        self.file
            .get_bool("lsp/diagnostics_on_save")
            .unwrap_or(true)
    }

    pub fn lsp_semantic_tokens(&self) -> bool {
        self.file.get_bool("lsp/semantic_tokens").unwrap_or(true)
    }

    pub fn lsp_inlay_hints(&self) -> bool {
        self.file.get_bool("lsp/inlay_hints").unwrap_or(true)
    }

    pub fn lsp_format_on_save(&self) -> bool {
        self.file.get_bool("lsp/format_on_save").unwrap_or(false)
    }

    pub fn toggle_lsp_flag(&mut self, key: &'static str) -> bool {
        let (setting, value) = match key {
            "diagnostics" => ("lsp/diagnostics_on_save", !self.lsp_diagnostics_on_save()),
            "semantic" => ("lsp/semantic_tokens", !self.lsp_semantic_tokens()),
            "inlay" => ("lsp/inlay_hints", !self.lsp_inlay_hints()),
            "format" => ("lsp/format_on_save", !self.lsp_format_on_save()),
            _ => return false,
        };
        if self.set(setting, SettingValue::Bool(value)) {
            value
        } else {
            !value
        }
    }

    pub fn autocomplete_flag(&self, key: &str) -> bool {
        match key {
            "enabled" => self.autocomplete_enabled(),
            "lsp" => self.autocomplete_lsp(),
            "cross_tab" => self
                .file
                .get_bool("autocomplete/cross_tab")
                .unwrap_or(false),
            "snippets" => self.file.get_bool("autocomplete/snippets").unwrap_or(true),
            "api_dict" => self.file.get_bool("autocomplete/api_dict").unwrap_or(true),
            _ => false,
        }
    }

    pub fn set_autocomplete(&mut self, key: &str, value: bool) -> bool {
        match key {
            "enabled" | "cross_tab" | "snippets" | "api_dict" | "lsp" => {
                self.set(&format!("autocomplete/{key}"), SettingValue::Bool(value))
            }
            _ => false,
        }
    }

    pub fn autocomplete_threshold(&self) -> i64 {
        self.file
            .get_int("autocomplete/threshold")
            .unwrap_or(2)
            .clamp(1, 10)
    }

    pub fn set_autocomplete_threshold(&mut self, value: i64) -> bool {
        let value = value.clamp(1, 10);
        if value == self.autocomplete_threshold() {
            return false;
        }
        self.set("autocomplete/threshold", SettingValue::Int(value))
    }

    /// Motori integrati abilitati (`websearch/enabled_engines`); assente =
    /// tutti, come `_DEFAULT_ENABLED` di upstream.
    pub fn websearch_enabled(&self) -> Vec<String> {
        let all: Vec<String> = crate::web_search::BUILTIN
            .iter()
            .map(|(id, _, _)| id.to_string())
            .collect();
        match self
            .file
            .get_or("websearch/enabled_engines", SettingValue::StringList(all))
        {
            SettingValue::StringList(list) => list,
            _ => Vec::new(),
        }
    }

    /// Motori personalizzati `(nome, url)` (`websearch/custom_engines`,
    /// JSON `[{"name","url"}]` come upstream).
    pub fn websearch_custom(&self) -> Vec<(String, String)> {
        let raw = self
            .file
            .get_str("websearch/custom_engines")
            .unwrap_or_default();
        serde_json::from_str::<Vec<serde_json::Value>>(&raw)
            .unwrap_or_default()
            .iter()
            .filter_map(|item| {
                Some((
                    item.get("name")?.as_str()?.to_string(),
                    item.get("url")?.as_str()?.to_string(),
                ))
            })
            .collect()
    }

    pub fn set_websearch(&mut self, enabled: &[String], custom: &[(String, String)]) -> bool {
        let json = serde_json::Value::Array(
            custom
                .iter()
                .map(|(name, url)| serde_json::json!({"name": name, "url": url}))
                .collect(),
        );
        let a = self.set(
            "websearch/enabled_engines",
            SettingValue::StringList(enabled.to_vec()),
        );
        let b = self.set(
            "websearch/custom_engines",
            SettingValue::String(json.to_string()),
        );
        a || b
    }

    /// Algoritmo predefinito del dialogo nativo Cifra/Decifra
    /// (`crypto/algorithm`): `"aes-gcm"`, `"chacha20"` o `"cbc-hmac"`.
    pub fn encrypt_algorithm(&self) -> &'static str {
        let value = self
            .file
            .get_str("crypto/algorithm")
            .filter(|value| !value.trim().is_empty())
            .or_else(|| self.file.get_str("plugin/encrypt_algorithm"))
            .unwrap_or_default();
        normalize_encrypt_algorithm(&value)
    }

    pub fn set_encrypt_algorithm(&mut self, algorithm: &str) -> bool {
        self.set(
            "crypto/algorithm",
            SettingValue::String(normalize_encrypt_algorithm(algorithm).to_string()),
        )
    }

    /// Indice del catalogo plugin (`plugin/catalog_url`, firmato).
    pub fn plugin_catalog_url(&self) -> String {
        self.file
            .get_str("plugin/catalog_url")
            .filter(|url| !url.trim().is_empty())
            .unwrap_or_else(|| {
                "https://raw.githubusercontent.com/buzzqw/OxiPad/master/catalog/index.json"
                    .to_string()
            })
    }

    /// Id dei plugin disabilitati (`plugin/disabled`).
    pub fn disabled_plugins(&self) -> Vec<String> {
        match self.file.get("plugin/disabled") {
            Some(SettingValue::StringList(list)) => list,
            _ => Vec::new(),
        }
    }

    pub fn set_disabled_plugins(&mut self, ids: &[String]) -> bool {
        self.set("plugin/disabled", SettingValue::StringList(ids.to_vec()))
    }

    pub fn cwl_directories(&self) -> Vec<String> {
        match self.file.get("latex/cwl_directories") {
            Some(SettingValue::StringList(list)) => list.clone(),
            Some(SettingValue::String(text)) => text
                .split([';', ':'])
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn set_cwl_directories(&mut self, directories: &[String]) -> bool {
        self.set(
            "latex/cwl_directories",
            SettingValue::StringList(directories.to_vec()),
        )
    }

    /// Comandi/ambienti definiti nel documento: completamento e tooltip.
    pub fn latex_user_constructs(&self) -> bool {
        self.file.get_bool("latex/user_constructs").unwrap_or(true)
    }

    pub fn toggle_latex_user_constructs(&mut self) -> bool {
        let value = !self.latex_user_constructs();
        self.set("latex/user_constructs", SettingValue::Bool(value)) && value
    }

    /// Colore di sfondo dell'area attorno alle pagine PDF (vuoto = tema).
    pub fn preview_pdf_canvas(&self) -> String {
        self.file.get_str("preview/pdf_canvas").unwrap_or_default()
    }

    pub fn cycle_preview_pdf_canvas(&mut self) -> String {
        let presets = ["", "#ffffff", "#1e1e1e", "#808080", "#d0d0d0"];
        let current = self.preview_pdf_canvas();
        let next = presets
            .iter()
            .position(|value| *value == current)
            .map_or(presets[1], |index| presets[(index + 1) % presets.len()]);
        self.set("preview/pdf_canvas", SettingValue::String(next.to_string()));
        next.to_string()
    }

    pub fn latex_prefer_project_parser(&self) -> bool {
        self.file
            .get_bool("function_list/latex_prefer_project_parser")
            .unwrap_or(true)
    }

    pub fn toggle_latex_prefer_project_parser(&mut self) -> bool {
        let value = !self.latex_prefer_project_parser();
        self.set(
            "function_list/latex_prefer_project_parser",
            SettingValue::Bool(value),
        ) && value
    }

    pub fn font_family(&self) -> Option<String> {
        self.file
            .get_str("editor/font_family")
            .filter(|family| !family.trim().is_empty())
    }

    pub fn set_font_family(&mut self, family: Option<&str>) -> bool {
        let desired = family
            .map(str::trim)
            .filter(|family| !family.is_empty())
            .map(str::to_string);
        if self.font_family() == desired {
            return false;
        }
        self.set(
            "editor/font_family",
            SettingValue::String(desired.unwrap_or_default()),
        )
    }

    pub fn default_encoding(&self) -> String {
        self.file
            .get_str("file/default_encoding")
            .filter(|encoding| !encoding.trim().is_empty())
            .unwrap_or_else(|| "UTF-8".to_string())
    }

    /// Fine riga dei nuovi documenti: `\n`, `\r\n` o `\r`.
    pub fn default_line_ending(&self) -> &'static str {
        match self
            .file
            .get_str("file/default_line_ending")
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase()
            .as_str()
        {
            "CRLF" => "\r\n",
            "CR" => "\r",
            _ => "\n",
        }
    }

    pub fn set_preview_delay_ms(&mut self, millis: i64) -> bool {
        let value = millis.clamp(100, 5_000);
        if value == self.preview_delay_ms() as i64 {
            return false;
        }
        self.set("preview/delay_ms", SettingValue::Int(value))
    }

    /// Azzera tutte le chiavi note (come `Settings.reset_to_defaults`
    /// upstream): restano solo i default dello schema.
    pub fn reset_to_defaults(&mut self) -> bool {
        self.usage_cache.clear();
        self.env_usage_cache.clear();
        self.usage_dirty = false;
        self.env_usage_dirty = false;
        for spec in oxi_config::schema::KEYS {
            self.file.unset(spec.key);
        }
        // Anche il segreto AI torna vuoto: il reset non lascia chiavi vive.
        let _ = self.set_ai_api_key("");
        self.save().is_ok()
    }

    /// Ricerca progetto automatica alla digitazione
    /// (`search/auto_refresh_results`, default acceso come upstream).
    pub fn search_auto_refresh(&self) -> bool {
        self.file
            .get_bool("search/auto_refresh_results")
            .unwrap_or(true)
    }

    /// File del Project Manager aggiunti a mano dall'utente
    /// (`project/files`, percorsi separati da newline); vuota = lista
    /// derivata (inclusi LaTeX o file del browser).
    pub fn project_files_persisted(&self) -> Vec<PathBuf> {
        self.file
            .get_str("project/files")
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    pub fn set_project_files_persisted(&mut self, files: &[PathBuf]) -> bool {
        let joined = files
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("\n");
        self.set("project/files", SettingValue::String(joined))
    }

    /// Ritardo del debounce «compila durante la modifica» in millisecondi
    /// (`build/trigger_on_edit_delay_ms`).
    pub fn trigger_on_edit_delay_ms(&self) -> u64 {
        let value = self
            .file
            .get_int("build/trigger_on_edit_delay_ms")
            .unwrap_or(900);
        value.clamp(0, 60_000) as u64
    }

    /// Il file browser segue la cartella del documento attivo a ogni
    /// cambio scheda (`file_browser/follow_active_file`).
    pub fn follow_active_file(&self) -> bool {
        self.file
            .get_bool("file_browser/follow_active_file")
            .unwrap_or(true)
    }

    pub fn set_follow_active_file(&mut self, follow: bool) -> bool {
        self.set(
            "file_browser/follow_active_file",
            SettingValue::Bool(follow),
        )
    }

    /// Tetto totale dei file `.autosave` conservati nella cartella di
    /// backup (`file/autobackup_max_total`); 0 = nessun pruning.
    pub fn autobackup_max_total(&self) -> usize {
        let value = self
            .file
            .get_int("file/autobackup_max_total")
            .unwrap_or(200);
        value.max(0) as usize
    }

    /// Parole aggiunte al dizionario dal menu contestuale dell'editor
    /// («Aggiungi al dizionario»), persistite in `spellcheck/user_words`.
    pub fn spell_user_words(&self) -> Vec<String> {
        self.file
            .get_str("spellcheck/user_words")
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    }

    pub fn add_spell_user_word(&mut self, word: &str) -> bool {
        let word = word.trim();
        if word.is_empty() || self.spell_user_words().iter().any(|w| w == word) {
            return false;
        }
        let mut words = self.spell_user_words();
        words.push(word.to_string());
        self.set(
            "spellcheck/user_words",
            SettingValue::String(words.join("\n")),
        )
    }

    pub fn languagetool_enabled(&self) -> bool {
        self.file.get_bool("languagetool/enabled").unwrap_or(false)
    }

    /// Endpoint OpenAI-compatibile configurato (vuoto = default plugin).
    pub fn ai_endpoint(&self) -> String {
        self.file.get_str("ai/endpoint").unwrap_or_default()
    }

    /// Modello AI configurato (vuoto = default plugin).
    pub fn ai_model(&self) -> String {
        self.file.get_str("ai/model").unwrap_or_default()
    }

    /// Percorso del database SQLite del plugin Database (vuoto = nessuno;
    /// `OXIPAD_DB_PATH` resta come override da ambiente nel plugin).
    /// Cartelle di confronto del pannello Include, per documento (JSON).
    pub fn include_ref_folders(&self) -> String {
        self.file
            .get_str("include_list/ref_folders")
            .unwrap_or_default()
    }

    pub fn set_include_ref_folders(&mut self, json: &str) -> bool {
        self.set(
            "include_list/ref_folders",
            SettingValue::String(json.to_string()),
        )
    }

    pub fn database_path(&self) -> String {
        self.file
            .get_str("plugin/database_path")
            .unwrap_or_default()
    }

    pub fn set_database_path(&mut self, path: &str) -> bool {
        self.set(
            "plugin/database_path",
            SettingValue::String(path.trim().to_string()),
        )
    }

    pub fn set_ai(&mut self, endpoint: &str, model: &str) -> bool {
        let endpoint_ok = self.set(
            "ai/endpoint",
            SettingValue::String(endpoint.trim().to_string()),
        );
        let model_ok = self.set("ai/model", SettingValue::String(model.trim().to_string()));
        endpoint_ok && model_ok
    }

    /// Chiave API AI dal file segreti dedicato (`secrets.toml`, 0600),
    /// accanto a `settings.toml`. Mai nel file impostazioni principale.
    pub fn ai_api_key(&self) -> String {
        let Some(path) = self.secrets_path() else {
            return String::new();
        };
        SettingsFile::load_or_default(&path)
            .ok()
            .and_then(|file| file.get_str("ai/api_key"))
            .unwrap_or_default()
    }

    /// Salva la chiave API nel file segreti (permessi 0600 su Unix).
    pub fn set_ai_api_key(&self, key: &str) -> bool {
        let Some(path) = self.secrets_path() else {
            return false;
        };
        let Ok(mut file) = SettingsFile::load_or_default(&path) else {
            return false;
        };
        if file
            .set("ai/api_key", SettingValue::String(key.trim().to_string()))
            .is_err()
        {
            return false;
        }
        if file.save_private(&path).is_err() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        true
    }

    /// Segreto qualsiasi dal file segreti (`git/github_token`, …).
    pub fn secret(&self, key: &str) -> String {
        let Some(path) = self.secrets_path() else {
            return String::new();
        };
        SettingsFile::load_or_default(&path)
            .ok()
            .and_then(|file| file.get_str(key))
            .unwrap_or_default()
    }

    /// Salva un segreto nel file segreti (0600 su Unix), come la chiave AI.
    pub fn set_secret(&self, key: &str, value: &str) -> bool {
        let Some(path) = self.secrets_path() else {
            return false;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(mut file) = SettingsFile::load_or_default(&path) else {
            return false;
        };
        if file
            .set(key, SettingValue::String(value.trim().to_string()))
            .is_err()
            || file.save_private(&path).is_err()
        {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        true
    }

    fn secrets_path(&self) -> Option<PathBuf> {
        self.path.parent().map(|dir| dir.join("secrets.toml"))
    }

    /// Mappa conteggi uso completamento (`latex/completion_usage_counts`):
    /// clone della cache caricata una volta al `load_from` (niente
    /// re-parse del JSON a ogni refresh); include gli incrementi
    /// non ancora flushati su disco.
    pub fn completion_usage_map(&self) -> std::collections::HashMap<String, i64> {
        self.usage_cache.clone()
    }

    /// Mappa conteggi uso ambienti (`latex/env_usage_counts`), come
    /// [`Self::completion_usage_map`] ma per gli ambienti.
    pub fn env_usage_map(&self) -> std::collections::HashMap<String, i64> {
        self.env_usage_cache.clone()
    }

    /// `true` se ci sono incrementi usage non ancora salvati.
    #[allow(dead_code)] // wiring in `main.rs` (patch documentata)
    pub fn usage_counts_dirty(&self) -> bool {
        self.usage_dirty || self.env_usage_dirty
    }

    /// Riversa le cache usage nel file (stesso formato/chiavi di
    /// sempre) e salva; esplicito o implicito al prossimo `set()`.
    /// Restituisce `false` (con `note` impostata) se il salvataggio
    /// fallisce: i dirty restano attivi per un nuovo tentativo.
    #[allow(dead_code)] // wiring in `main.rs` (patch documentata)
    pub fn flush_usage_counts(&mut self) -> bool {
        if !self.usage_counts_dirty() {
            return true;
        }
        self.sync_usage_to_file();
        match self.save() {
            Ok(()) => {
                self.usage_dirty = false;
                self.env_usage_dirty = false;
                true
            }
            Err(error) => {
                self.note = Some(format!("Impostazioni non salvate: {error}"));
                false
            }
        }
    }

    /// Serializza le cache sporche dentro `file` (senza salvare):
    /// il salvataggio avviene in `set()`/`flush_usage_counts()`.
    fn sync_usage_to_file(&mut self) {
        if self.usage_dirty {
            let text =
                serde_json::to_string(&self.usage_cache).unwrap_or_else(|_| "{}".to_string());
            let _ = self
                .file
                .set("latex/completion_usage_counts", SettingValue::String(text));
        }
        if self.env_usage_dirty {
            let text =
                serde_json::to_string(&self.env_usage_cache).unwrap_or_else(|_| "{}".to_string());
            let _ = self
                .file
                .set("latex/env_usage_counts", SettingValue::String(text));
        }
    }

    /// Registra un uso (ranking popup come upstream): aggiorna
    /// solo la cache in memoria e marca sporco — niente parse,
    /// serializzazione e salvataggio del TOML a ogni accettazione
    /// come prima. Persistenza via `flush_usage_counts()` o il
    /// prossimo `set()` (che sincronizza prima di salvare).
    pub fn track_completion_usage(&mut self, category: &str, value: &str) {
        let value = value.trim();
        if value.is_empty() {
            return;
        }
        let key = format!("{category}:{value}");
        *self.usage_cache.entry(key).or_insert(0) += 1;
        if self.usage_cache.len() > 5000 {
            // Potatura semplice: rimuovi le voci a conteggio minimo.
            let min = self.usage_cache.values().copied().min().unwrap_or(0);
            self.usage_cache.retain(|_, count| *count > min);
        }
        self.usage_dirty = true;
    }

    pub fn track_env_usage(&mut self, env: &str) {
        let env = env.trim();
        if env.is_empty() {
            return;
        }
        *self.env_usage_cache.entry(env.to_string()).or_insert(0) += 1;
        self.env_usage_dirty = true;
    }

    pub fn toggle_languagetool_enabled(&mut self) -> bool {
        let value = !self.languagetool_enabled();
        self.set("languagetool/enabled", SettingValue::Bool(value))
    }

    pub fn languagetool_endpoint(&self) -> String {
        // Vuoto se non configurato: il plugin ripiega su env/default
        // (un default non vuoto qui scavalcava sempre l'env).
        self.file
            .get_str("languagetool/endpoint")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_default()
    }

    pub fn languagetool_command(&self) -> String {
        self.file
            .get_str("languagetool/command")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "languagetool".to_string())
    }

    pub fn languagetool_language(&self) -> String {
        self.file
            .get_str("languagetool/language")
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "it".to_string())
    }

    pub fn languagetool_max_chars(&self) -> i64 {
        let value = self
            .file
            .get_int("languagetool/max_chars")
            .unwrap_or(100_000);
        if value <= 0 {
            100_000
        } else {
            value.min(1_000_000)
        }
    }

    pub fn languagetool_auto_start(&self) -> bool {
        self.file
            .get_bool("languagetool/auto_start")
            .unwrap_or(true)
    }

    pub fn toggle_languagetool_auto_start(&mut self) -> bool {
        let value = !self.languagetool_auto_start();
        self.set("languagetool/auto_start", SettingValue::Bool(value))
    }

    pub fn set_languagetool(
        &mut self,
        endpoint: &str,
        command: &str,
        language: &str,
        max_chars: i64,
    ) {
        self.set(
            "languagetool/endpoint",
            SettingValue::String(endpoint.to_string()),
        );
        self.set(
            "languagetool/command",
            SettingValue::String(command.to_string()),
        );
        self.set(
            "languagetool/language",
            SettingValue::String(language.to_string()),
        );
        self.set(
            "languagetool/max_chars",
            SettingValue::Int(max_chars.clamp(1, 1_000_000)),
        );
    }

    pub fn build_output_max_lines(&self) -> usize {
        self.file
            .get_int("build/output_max_lines")
            .unwrap_or(10_000)
            .clamp(100, 100_000) as usize
    }

    /// Tipi LaTeX nascosti (`function_list/latex_hidden_kinds`, CSV).
    pub fn latex_hidden_kinds(&self) -> std::collections::HashSet<String> {
        self.file
            .get_str("function_list/latex_hidden_kinds")
            .unwrap_or_default()
            .split(',')
            .map(|kind| kind.trim().to_string())
            .filter(|kind| !kind.is_empty())
            .collect()
    }

    /// Preset Function List disabilitati (`function_list/disabled_presets`, CSV).
    pub fn disabled_presets(&self) -> std::collections::HashSet<String> {
        self.file
            .get_str("function_list/disabled_presets")
            .unwrap_or_default()
            .split(',')
            .map(|kind| kind.trim().to_string())
            .filter(|kind| !kind.is_empty())
            .collect()
    }

    /// Alterna l'abilitazione di un preset Function List (`disabled_presets`, CSV).
    pub fn toggle_disabled_preset(&mut self, language: &str) -> bool {
        let mut presets = self.disabled_presets();
        let disabled = if presets.contains(language) {
            presets.remove(language);
            false
        } else {
            presets.insert(language.to_string());
            true
        };
        let mut list: Vec<&str> = presets.iter().map(String::as_str).collect();
        list.sort_unstable();
        let saved = self.set(
            "function_list/disabled_presets",
            SettingValue::String(list.join(",")),
        );
        saved && disabled
    }

    /// Kinds nascosti per un preset Function List (`function_list/
    /// hidden_kinds_by_lang`, JSON `{lingua: [tipi nascosti]}`, come
    /// upstream): nascondere `function` in Python non tocca gli altri.
    #[must_use]
    pub fn hidden_kinds_for(&self, lang: &str) -> std::collections::HashSet<String> {
        let raw = self
            .file
            .get_str("function_list/hidden_kinds_by_lang")
            .unwrap_or_default();
        let mut hidden = std::collections::HashSet::new();
        if let Ok(serde_json::Value::Object(object)) =
            serde_json::from_str::<serde_json::Value>(&raw)
            && let Some(serde_json::Value::Array(kinds)) = object.get(lang)
        {
            for kind in kinds {
                if let Some(kind) = kind.as_str() {
                    hidden.insert(kind.to_string());
                }
            }
        }
        hidden
    }

    pub fn set_hidden_kind_for(&mut self, lang: &str, kind: &str, hidden: bool) -> bool {
        let raw = self
            .file
            .get_str("function_list/hidden_kinds_by_lang")
            .unwrap_or_default();
        let mut by_lang = std::collections::BTreeMap::<String, Vec<String>>::new();
        if let Ok(serde_json::Value::Object(object)) =
            serde_json::from_str::<serde_json::Value>(&raw)
        {
            for (entry_lang, value) in object {
                if let serde_json::Value::Array(kinds) = value {
                    by_lang.insert(
                        entry_lang,
                        kinds
                            .iter()
                            .filter_map(|kind| kind.as_str().map(str::to_string))
                            .collect(),
                    );
                }
            }
        }
        let entry = by_lang.entry(lang.to_string()).or_default();
        if hidden {
            if !entry.iter().any(|existing| existing == kind) {
                entry.push(kind.to_string());
            }
        } else {
            entry.retain(|existing| existing != kind);
        }
        entry.sort();
        entry.dedup();
        if entry.is_empty() {
            by_lang.remove(lang);
        }
        let text = serde_json::Value::Object(
            by_lang
                .into_iter()
                .map(|(entry_lang, kinds)| {
                    (
                        entry_lang,
                        serde_json::Value::Array(
                            kinds.into_iter().map(serde_json::Value::String).collect(),
                        ),
                    )
                })
                .collect(),
        )
        .to_string();
        self.set(
            "function_list/hidden_kinds_by_lang",
            SettingValue::String(text),
        )
    }

    /// Alterna un kind nascosto per un preset; ritorna il nuovo stato.
    pub fn toggle_hidden_kind_for(&mut self, lang: &str, kind: &str) -> bool {
        let next = !self.hidden_kinds_for(lang).contains(kind);
        self.set_hidden_kind_for(lang, kind, next) && next
    }

    pub fn left_panel_on_right(&self) -> bool {
        self.file.get_str("view/left_side").as_deref() == Some("right")
    }

    pub fn set_left_panel_side(&mut self, right: bool) -> bool {
        let value = if right { "right" } else { "left" };
        if self.left_panel_on_right() == right {
            return false;
        }
        self.set("view/left_side", SettingValue::String(value.to_string()))
    }

    /// Ordine verticale dei pannelli laterali (indici di `menu::LEFT_TABS`).
    /// Le voci mancanti o duplicate si completano nell'ordine naturale.
    pub fn dock_order(&self) -> Vec<usize> {
        let count = crate::menu::LEFT_TABS.len();
        let raw = self.file.get_str("view/dock_order").unwrap_or_default();
        let mut order = Vec::with_capacity(count);
        for part in raw.split(',') {
            if let Ok(index) = part.trim().parse::<usize>()
                && index < count
                && !order.contains(&index)
            {
                order.push(index);
            }
        }
        for index in 0..count {
            if !order.contains(&index) {
                order.push(index);
            }
        }
        order
    }

    pub fn set_dock_order(&mut self, order: &[usize]) -> bool {
        let text = order
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        if self.file.get_str("view/dock_order").as_deref() == Some(text.as_str()) {
            return false;
        }
        self.set("view/dock_order", SettingValue::String(text))
    }

    /// Pannelli agganciabili (0..=23) da riaprire staccati all'avvio
    /// (`view/detached_panels`, CSV di id): duplicati e fuori intervallo
    /// ignorati, ordine conservato.
    pub fn detached_panels(&self) -> Vec<u8> {
        let raw = self
            .file
            .get_str("view/detached_panels")
            .unwrap_or_default();
        let mut panels = Vec::new();
        for part in raw.split(',') {
            if let Ok(id) = part.trim().parse::<u8>()
                && id <= 23
                && !panels.contains(&id)
            {
                panels.push(id);
            }
        }
        panels
    }

    pub fn set_detached_panels(&mut self, panels: &[u8]) -> bool {
        let text = panels
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",");
        if self.file.get_str("view/detached_panels").as_deref() == Some(text.as_str()) {
            return false;
        }
        self.set("view/detached_panels", SettingValue::String(text))
    }

    /// Pannelli flottanti nella finestra principale con la loro
    /// posizione (`view/floating_panels`, voci `pannello@x@y`).
    pub fn floating_panels(&self) -> Vec<(u8, (f32, f32))> {
        let raw = self
            .file
            .get_str("view/floating_panels")
            .unwrap_or_default();
        let mut panels = Vec::new();
        for part in raw.split(',') {
            let mut fields = part.split('@');
            let (Some(panel), Some(x), Some(y)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if let (Ok(panel), Ok(x), Ok(y)) = (
                panel.trim().parse::<u8>(),
                x.trim().parse::<f32>(),
                y.trim().parse::<f32>(),
            ) && panel <= 23
                && x.is_finite()
                && y.is_finite()
                && !panels.iter().any(|&(p, _)| p == panel)
            {
                panels.push((panel, (x, y)));
            }
        }
        panels
    }

    pub fn set_floating_panels(&mut self, panels: &[(u8, (f32, f32))]) -> bool {
        let text = panels
            .iter()
            .map(|(panel, (x, y))| format!("{panel}@{:.0}@{:.0}", x.round(), y.round()))
            .collect::<Vec<_>>()
            .join(",");
        if self.file.get_str("view/floating_panels").as_deref() == Some(text.as_str()) {
            return false;
        }
        self.set("view/floating_panels", SettingValue::String(text))
    }

    pub fn preview_position(&self) -> String {
        let raw = self
            .file
            .get_str("view/preview_position")
            .unwrap_or_default();
        match raw.trim().to_ascii_lowercase().as_str() {
            "bottom" | "left" => raw.trim().to_ascii_lowercase(),
            _ => "right".to_string(),
        }
    }

    pub fn set_preview_position(&mut self, position: &str) -> bool {
        if self.preview_position() == position {
            return false;
        }
        self.set(
            "view/preview_position",
            SettingValue::String(position.to_string()),
        )
    }

    pub fn preview_height(&self) -> u16 {
        self.file
            .get_int("view/preview_height")
            .unwrap_or(280)
            .clamp(120, 800) as u16
    }

    /// Come `set_preview_height` ma senza salvataggio su disco:
    /// durante il drag del bordo anteprima si aggiorna solo in
    /// memoria, il salvataggio avviene una volta al rilascio
    /// (prima: serialize+fsync a ogni mouse-move).
    pub fn set_preview_height_in_memory(&mut self, height: u16) {
        let value = i64::from(height.clamp(120, 800));
        let _ = self
            .file
            .set("view/preview_height", SettingValue::Int(value));
    }

    /// Motore di rendering dell'anteprima PDF: `hayro` (interno) o
    /// `pdftoppm` (Poppler esterno, se disponibile).
    #[must_use]
    pub fn preview_renderer(&self) -> String {
        match self
            .file
            .get_str("preview/renderer")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "pdftoppm" => "pdftoppm".to_string(),
            _ => "hayro".to_string(),
        }
    }

    pub fn set_preview_renderer(&mut self, value: &str) -> bool {
        let normalized = if value == "pdftoppm" {
            "pdftoppm"
        } else {
            "hayro"
        };
        if self.preview_renderer() == normalized {
            return false;
        }
        self.set(
            "preview/renderer",
            SettingValue::String(normalized.to_string()),
        )
    }

    pub fn toggle_preview_renderer(&mut self) -> bool {
        let value = self.preview_renderer() != "pdftoppm";
        self.set_preview_renderer(if value { "pdftoppm" } else { "hayro" }) && value
    }

    pub fn preview_continuous(&self) -> bool {
        self.file.get_bool("preview/continuous").unwrap_or(true)
    }

    pub fn set_preview_continuous(&mut self, value: bool) -> bool {
        if self.preview_continuous() == value {
            return false;
        }
        self.set("preview/continuous", SettingValue::Bool(value))
    }

    pub fn preview_crop_enabled(&self) -> bool {
        self.file.get_bool("preview/crop_enabled").unwrap_or(false)
    }

    pub fn set_preview_crop_enabled(&mut self, value: bool) -> bool {
        if self.preview_crop_enabled() == value {
            return false;
        }
        self.set("preview/crop_enabled", SettingValue::Bool(value))
    }

    /// Margini di ritaglio anteprima in punti PDF (alto, basso,
    /// sinistra, destra), clampati 0–500 come gli spin upstream.
    pub fn preview_crop_margins(&self) -> (f32, f32, f32, f32) {
        let get = |key: &str| self.file.get_int(key).unwrap_or(0).clamp(0, 500) as f32;
        (
            get("preview/crop_top"),
            get("preview/crop_bottom"),
            get("preview/crop_left"),
            get("preview/crop_right"),
        )
    }

    pub fn set_preview_crop_margin(&mut self, edge: usize, value: i64) {
        let key = [
            "preview/crop_top",
            "preview/crop_bottom",
            "preview/crop_left",
            "preview/crop_right",
        ]
        .get(edge)
        .copied()
        .unwrap_or("preview/crop_top");
        self.set(key, SettingValue::Int(value.clamp(0, 500)));
    }

    pub fn preview_sync_cursor(&self) -> bool {
        self.file.get_bool("preview/sync_cursor").unwrap_or(true)
    }

    pub fn set_preview_sync_cursor(&mut self, value: bool) -> bool {
        if self.preview_sync_cursor() == value {
            return false;
        }
        self.set("preview/sync_cursor", SettingValue::Bool(value))
    }

    pub fn preview_sync_highlight(&self) -> bool {
        self.file
            .get_bool("preview/sync_highlight")
            .unwrap_or(false)
    }

    pub fn set_preview_sync_highlight(&mut self, value: bool) -> bool {
        if self.preview_sync_highlight() == value {
            return false;
        }
        self.set("preview/sync_highlight", SettingValue::Bool(value))
    }

    pub fn preview_external_viewer(&self) -> Option<String> {
        self.file
            .get_str("preview/external_viewer_command")
            .filter(|value| !value.trim().is_empty())
    }

    pub fn preview_delay_ms(&self) -> u64 {
        self.file
            .get_int("preview/delay_ms")
            .unwrap_or(500)
            .clamp(100, 5_000) as u64
    }

    pub fn toolbar(&self) -> bool {
        self.file.get_bool("view/toolbar").unwrap_or(true)
    }

    pub fn statusbar(&self) -> bool {
        self.file.get_bool("view/statusbar").unwrap_or(true)
    }

    pub fn theme_name(&self) -> String {
        self.file
            .get_str("theme/active")
            .unwrap_or_else(|| "Dark".to_string())
    }

    /// Segui il tema chiaro/scuro di sistema (`theme/follow_system`).
    pub fn follow_system_theme(&self) -> bool {
        self.file.get_bool("theme/follow_system").unwrap_or(false)
    }

    /// Accessibilità: porta i colori dell'editor ad almeno 4,5:1 (WCAG AA).
    pub fn min_contrast(&self) -> bool {
        self.file.get_bool("theme/min_contrast").unwrap_or(false)
    }

    pub fn toggle_min_contrast(&mut self) -> bool {
        let value = !self.min_contrast();
        self.set("theme/min_contrast", SettingValue::Bool(value)) && value
    }

    /// Zoom dell'intera interfaccia in percento (menu, dialoghi, editor).
    pub fn ui_scale_percent(&self) -> i64 {
        self.file
            .get_int("view/ui_scale")
            .unwrap_or(100)
            .clamp(UI_SCALE_MIN, UI_SCALE_MAX)
    }

    pub fn set_ui_scale_percent(&mut self, value: i64) {
        let value = value.clamp(UI_SCALE_MIN, UI_SCALE_MAX);
        self.set("view/ui_scale", SettingValue::Int(value));
    }

    pub fn ui_scale(&self) -> f32 {
        self.ui_scale_percent() as f32 / 100.0
    }

    pub fn toggle_follow_system_theme(&mut self) -> bool {
        let value = !self.follow_system_theme();
        self.set("theme/follow_system", SettingValue::Bool(value));
        value
    }

    pub fn is_dark(&self) -> bool {
        if self.follow_system_theme()
            && let Some(dark) = crate::themes::system_prefers_dark()
        {
            return dark;
        }
        crate::themes::is_dark_name(&self.theme_name()).unwrap_or_else(|| {
            !matches!(
                self.theme_name().as_str(),
                "Light" | "Plain Light" | "Solarized Light" | "GitHub Light"
            )
        })
    }

    pub fn set_theme(&mut self, name: &str) -> bool {
        if self.theme_name() == name {
            return false;
        }
        self.set("theme/active", SettingValue::String(name.to_string()))
    }

    /// Applica le impostazioni alle metriche del documento.
    pub fn apply(&self, editor: &mut Editor) {
        apply_metrics(self, editor);
        editor.set_vim_mode(self.vim_mode_enabled());
    }

    pub fn set_font_size(&mut self, size: i64) -> bool {
        let size = size.clamp(8, 48);
        if size == self.font_size() {
            return false;
        }
        self.set("editor/font_size", SettingValue::Int(size))
    }

    pub fn set_tab_width(&mut self, width: i64) -> bool {
        let width = width.clamp(1, 16);
        if width as usize == self.tab_width() {
            return false;
        }
        self.set("editor/tab_width", SettingValue::Int(width))
    }

    pub fn toggle_word_wrap(&mut self) -> bool {
        let value = !self.word_wrap();
        self.set("editor/word_wrap", SettingValue::Bool(value))
    }

    pub fn toggle_minimap(&mut self) -> bool {
        let value = !self.show_minimap();
        self.set("editor/show_minimap", SettingValue::Bool(value))
    }

    pub fn toggle_line_numbers(&mut self) -> bool {
        let value = !self.show_line_numbers();
        self.set("editor/show_line_numbers", SettingValue::Bool(value))
    }

    pub fn auto_indent(&self) -> bool {
        self.file.get_bool("editor/auto_indent").unwrap_or(true)
    }

    pub fn toggle_auto_indent(&mut self) -> bool {
        let value = !self.auto_indent();
        self.set("editor/auto_indent", SettingValue::Bool(value))
    }

    pub fn spell_check(&self) -> bool {
        self.file.get_bool("spellcheck/enabled").unwrap_or(false)
    }

    pub fn toggle_spell_check(&mut self) -> bool {
        let value = !self.spell_check();
        self.set("spellcheck/enabled", SettingValue::Bool(value))
    }

    pub fn dictionary_language(&self) -> String {
        self.file
            .get_str("spellcheck/language")
            .unwrap_or_else(|| "it".to_string())
    }

    pub fn set_dictionary_language(&mut self, language: &str) -> bool {
        if language == self.dictionary_language() {
            return false;
        }
        self.set(
            "spellcheck/language",
            SettingValue::String(language.to_string()),
        )
    }

    pub fn use_tabs(&self) -> bool {
        self.file.get_bool("editor/use_tabs").unwrap_or(false)
    }

    pub fn set_use_tabs(&mut self, use_tabs: bool) -> bool {
        if use_tabs == self.use_tabs() {
            return false;
        }
        self.set("editor/use_tabs", SettingValue::Bool(use_tabs))
    }

    pub fn auto_indent_paste(&self) -> bool {
        self.file
            .get_bool("editor/auto_indent_paste")
            .unwrap_or(false)
    }

    pub fn toggle_auto_indent_paste(&mut self) -> bool {
        let value = !self.auto_indent_paste();
        self.set("editor/auto_indent_paste", SettingValue::Bool(value))
    }

    pub fn auto_close(&self) -> bool {
        self.file.get_bool("editor/auto_close").unwrap_or(true)
    }

    pub fn toggle_auto_close(&mut self) -> bool {
        let value = !self.auto_close();
        self.set("editor/auto_close", SettingValue::Bool(value))
    }

    pub fn smart_typography(&self) -> bool {
        self.file
            .get_bool("editor/smart_typography")
            .unwrap_or(false)
    }

    pub fn toggle_smart_typography(&mut self) -> bool {
        let value = !self.smart_typography();
        self.set("editor/smart_typography", SettingValue::Bool(value))
    }

    pub fn paragraph_focus(&self) -> bool {
        self.file
            .get_bool("editor/paragraph_focus")
            .unwrap_or(false)
    }

    pub fn toggle_paragraph_focus(&mut self) -> bool {
        let value = !self.paragraph_focus();
        self.set("editor/paragraph_focus", SettingValue::Bool(value))
    }

    pub fn follow_file(&self) -> bool {
        self.file.get_bool("editor/follow_file").unwrap_or(false)
    }

    pub fn toggle_follow_file(&mut self) -> bool {
        let value = !self.follow_file();
        self.set("editor/follow_file", SettingValue::Bool(value))
    }

    /// Formato e margini (mm) dell'impostazione di pagina.
    pub fn page_setup(&self) -> (String, [i64; 4]) {
        let paper = self
            .file
            .get_str("file/page_paper")
            .unwrap_or_else(|| "A4".to_string());
        let margin =
            |key: &str, default: i64| self.file.get_int(key).unwrap_or(default).clamp(0, 100);
        (
            paper,
            [
                margin("file/page_margin_top", 20),
                margin("file/page_margin_bottom", 20),
                margin("file/page_margin_left", 25),
                margin("file/page_margin_right", 25),
            ],
        )
    }

    /// Orientamento pagina (`file/page_orientation`): true = orizzontale.
    pub fn page_landscape(&self) -> bool {
        self.file
            .get_str("file/page_orientation")
            .is_some_and(|value| value.eq_ignore_ascii_case("landscape"))
    }

    pub fn set_page_orientation(&mut self, landscape: bool) -> bool {
        if self.page_landscape() == landscape {
            return false;
        }
        self.set(
            "file/page_orientation",
            SettingValue::String(if landscape { "landscape" } else { "portrait" }.to_string()),
        )
    }

    pub fn set_page_setup(&mut self, paper: &str, margins: [i64; 4]) -> bool {
        let paper = paper.trim();
        if paper.is_empty() {
            return false;
        }
        let margins = margins.map(|value| value.clamp(0, 100));
        let changed = self.page_setup() != (paper.to_string(), margins);
        if changed {
            self.set("file/page_paper", SettingValue::String(paper.to_string()));
            for (key, value) in [
                ("file/page_margin_top", margins[0]),
                ("file/page_margin_bottom", margins[1]),
                ("file/page_margin_left", margins[2]),
                ("file/page_margin_right", margins[3]),
            ] {
                self.set(key, SettingValue::Int(value));
            }
        }
        changed
    }

    /// Anteprima della formula al cursore (`editor/inline_math_preview`).
    pub fn inline_math_preview(&self) -> bool {
        self.file
            .get_bool("editor/inline_math_preview")
            .unwrap_or(true)
    }

    /// «Evidenziazione automatica parola» (`editor/smart_highlight_enabled`).
    pub fn smart_highlight(&self) -> bool {
        self.file
            .get_bool("editor/smart_highlight_enabled")
            .unwrap_or(true)
    }

    pub fn set_smart_highlight(&mut self, value: bool) -> bool {
        self.set("editor/smart_highlight_enabled", SettingValue::Bool(value))
    }

    /// Margini in mm con i decimali; in mancanza, quelli interi.
    pub fn page_margins_mm(&self) -> [f32; 4] {
        let (_, whole) = self.page_setup();
        let exact: Vec<f32> = self
            .file
            .get_str("file/page_margins_mm")
            .unwrap_or_default()
            .split(',')
            .filter_map(|value| value.trim().parse::<f32>().ok())
            .collect();
        match exact.as_slice() {
            [top, bottom, left, right] => {
                [*top, *bottom, *left, *right].map(|v| v.clamp(0.0, 100.0))
            }
            _ => whole.map(|value| value as f32),
        }
    }

    pub fn set_page_margins_mm(&mut self, margins: [f32; 4]) -> bool {
        let value = margins.map(|mm| format!("{mm}")).join(",");
        self.set("file/page_margins_mm", SettingValue::String(value))
    }

    /// Unità mostrata in «Impostazioni pagina»: `mm`, `in` o `pt`.
    pub fn page_unit(&self) -> String {
        self.file
            .get_str("file/page_unit")
            .unwrap_or_else(|| "mm".to_string())
    }

    pub fn set_page_unit(&mut self, unit: &str) -> bool {
        self.set("file/page_unit", SettingValue::String(unit.to_string()))
    }

    pub fn pages_per_sheet(&self) -> u8 {
        self.file
            .get_int("file/pages_per_sheet")
            .unwrap_or(1)
            .clamp(1, 16) as u8
    }

    pub fn page_order(&self) -> String {
        self.file
            .get_str("file/page_order")
            .unwrap_or_else(|| "lrtb".to_string())
    }

    pub fn set_pages_per_sheet(&mut self, pages: u8, order: &str) -> bool {
        self.set("file/pages_per_sheet", SettingValue::Int(i64::from(pages)));
        self.set("file/page_order", SettingValue::String(order.to_string()))
    }

    /// Scorciatoie personalizzate: percorso di menu (`File › Salva`) → chord.
    /// Profilo di scorciatoie scelto (`keymaps::PROFILES`); predefinito OxiPad.
    pub fn shortcut_profile(&self) -> String {
        self.file
            .get_str("editor/shortcut_profile")
            .unwrap_or_else(|| crate::keymaps::DEFAULT.to_string())
    }

    pub fn set_shortcut_profile(&mut self, id: &str) -> bool {
        if self.shortcut_profile() == id {
            return false;
        }
        self.set(
            "editor/shortcut_profile",
            SettingValue::String(id.to_string()),
        );
        true
    }

    /// Se disattivare la verifica del certificato TLS per le richieste AI.
    pub fn ai_insecure_tls(&self) -> bool {
        self.file.get_bool("ai/insecure_tls").unwrap_or(false)
    }

    pub fn set_ai_insecure_tls(&mut self, value: bool) -> bool {
        self.set("ai/insecure_tls", SettingValue::Bool(value))
    }

    /// Menu LaTeX compatto (`menu::LATEX_COMPACT`).
    pub fn latex_menu_compact(&self) -> bool {
        self.file
            .get_bool("view/latex_menu_compact")
            .unwrap_or(false)
    }

    pub fn toggle_latex_menu_compact(&mut self) -> bool {
        let value = !self.latex_menu_compact();
        self.set("view/latex_menu_compact", SettingValue::Bool(value));
        value
    }

    /// All'apertura di un file `.tex`: apre il layout LaTeX stile TeXstudio.
    pub fn latex_layout_on_open(&self) -> bool {
        self.file
            .get_bool("view/latex_layout_on_open")
            .unwrap_or(false)
    }

    pub fn toggle_latex_layout_on_open(&mut self) -> bool {
        let value = !self.latex_layout_on_open();
        self.set("view/latex_layout_on_open", SettingValue::Bool(value));
        value
    }

    pub fn shortcut_overrides(&self) -> BTreeMap<String, String> {
        self.file
            .get_str("editor/shortcut_overrides")
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn set_shortcut_override(&mut self, path: &str, chord: &str) -> bool {
        let mut map = self.shortcut_overrides();
        let previous = map.insert(path.to_string(), chord.to_string());
        if previous.as_deref() == Some(chord) {
            return false;
        }
        self.set(
            "editor/shortcut_overrides",
            SettingValue::String(serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())),
        )
    }

    pub fn clear_shortcut_override(&mut self, path: &str) -> bool {
        let mut map = self.shortcut_overrides();
        if map.remove(path).is_none() {
            return false;
        }
        self.set(
            "editor/shortcut_overrides",
            SettingValue::String(serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())),
        )
    }

    /// Ripristina tutte le scorciatoie predefinite (dialogo Editor
    /// scorciatoie → «Ripristina tutto»).
    pub fn clear_shortcut_overrides(&mut self) -> bool {
        if self.shortcut_overrides().is_empty() {
            return false;
        }
        self.set(
            "editor/shortcut_overrides",
            SettingValue::String("{}".to_string()),
        )
    }

    /// Barra di formattazione LaTeX/Markdown (`view/lang_toolbar` della 2.x).
    /// Default spento come `checked=false` upstream in 2.3.0.
    pub fn lang_toolbar(&self) -> bool {
        self.file.get_bool("view/lang_toolbar").unwrap_or(false)
    }

    pub fn toggle_lang_toolbar(&mut self) -> bool {
        let value = !self.lang_toolbar();
        self.set("view/lang_toolbar", SettingValue::Bool(value))
    }

    /// «ChkTeX automatico al salvataggio» (`latex/chktex_background`).
    pub fn chktex_on_save(&self) -> bool {
        self.file
            .get_bool("latex/chktex_background")
            .unwrap_or(false)
    }

    pub fn toggle_chktex_on_save(&mut self) -> bool {
        let value = !self.chktex_on_save();
        self.set("latex/chktex_background", SettingValue::Bool(value));
        value
    }

    pub fn toggle_toolbar(&mut self) -> bool {
        let value = !self.toolbar();
        self.set("view/toolbar", SettingValue::Bool(value))
    }

    pub fn toggle_statusbar(&mut self) -> bool {
        let value = !self.statusbar();
        self.set("view/statusbar", SettingValue::Bool(value))
    }

    pub fn toggle_theme(&mut self) -> bool {
        let next = if self.is_dark() { "Light" } else { "Dark" };
        self.set("theme/active", SettingValue::String(next.to_string()))
    }

    /// Lingua interfaccia esplicita (`i18n/language`); assente = auto.
    pub fn language(&self) -> Option<String> {
        let raw = self.file.get_str("i18n/language")?;
        let code = raw.trim().to_ascii_lowercase();
        (!code.is_empty()).then_some(code)
    }

    pub fn set_language(&mut self, language: Option<&str>) -> bool {
        let value = language.unwrap_or_default();
        if self.language().as_deref() == (!value.is_empty()).then_some(value) {
            return false;
        }
        self.set("i18n/language", SettingValue::String(value.to_string()))
    }

    pub fn toggle_restore_session(&mut self) -> bool {
        let value = !self.restore_session();
        self.set("file/restore_session", SettingValue::Bool(value))
    }

    /// File aperti di recente, dal più recente.
    pub fn recent_files(&self) -> Vec<PathBuf> {
        match self.file.get("file/recent_paths") {
            Some(SettingValue::StringList(list)) => list.into_iter().map(PathBuf::from).collect(),
            _ => Vec::new(),
        }
    }

    pub fn push_recent(&mut self, path: &Path) {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let text = path.to_string_lossy().into_owned();
        let max = self.recent_max();
        let mut list: Vec<String> = self
            .recent_files()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .filter(|p| *p != text)
            .collect();
        list.insert(0, text);
        list.truncate(max);
        self.set("file/recent_paths", SettingValue::StringList(list));
    }

    pub fn remove_recent(&mut self, path: &Path) {
        let list: Vec<String> = self
            .recent_files()
            .into_iter()
            .filter(|p| p != path)
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        self.set("file/recent_paths", SettingValue::StringList(list));
    }

    pub fn clear_recent(&mut self) {
        self.set("file/recent_paths", SettingValue::StringList(Vec::new()));
        // Il menu Recenti mostra fissati + recenti: «Svuota elenco» deve
        // svuotarlo davvero.
        self.set("file/pinned_paths", SettingValue::StringList(Vec::new()));
    }

    /// File fissati in cima ai recenti (pin dal menu contestuale tab).
    pub fn pinned_paths(&self) -> Vec<PathBuf> {
        match self.file.get("file/pinned_paths") {
            Some(SettingValue::StringList(list)) => list.into_iter().map(PathBuf::from).collect(),
            _ => Vec::new(),
        }
    }

    pub fn reset_font_size(&mut self) -> bool {
        self.set_font_size(11)
    }

    /// Cartella della configurazione (accanto a `settings.toml`).
    pub fn config_dir(&self) -> Option<PathBuf> {
        self.path.parent().map(Path::to_path_buf)
    }

    /// Stringa qualsiasi (chiavi del pannello AI).
    pub fn get_string(&self, key: &str) -> String {
        self.file.get_str(key).unwrap_or_default()
    }

    pub fn set_string(&mut self, key: &str, value: &str) -> bool {
        self.set(key, SettingValue::String(value.to_string()))
    }

    fn set(&mut self, key: &str, value: SettingValue) -> bool {
        // Scrittura diretta delle chiavi usage: la cache resta la
        // sorgente autorevole (il valore passato la sostituisce e
        // non è più sporco). Per ogni altra chiave, riversa prima
        // le cache sporche nel file: il salvataggio qui sotto le
        // persiste insieme al resto (flush implicito).
        match (key, &value) {
            ("latex/completion_usage_counts", SettingValue::String(text)) => {
                self.usage_cache = parse_counts_json(text);
                self.usage_dirty = false;
            }
            ("latex/env_usage_counts", SettingValue::String(text)) => {
                self.env_usage_cache = parse_counts_json(text);
                self.env_usage_dirty = false;
            }
            _ => self.sync_usage_to_file(),
        }
        if self.file.set(key, value).is_err() {
            return false;
        }
        match self.save() {
            Ok(()) => {
                self.usage_dirty = false;
                self.env_usage_dirty = false;
                true
            }
            Err(error) => {
                self.note = Some(format!("Impostazioni non salvate: {error}"));
                // I dirty restano attivi: il prossimo `set()` o un
                // `flush_usage_counts()` riproverà a salvare.
                true
            }
        }
    }
}

/// Normalizza il nome dell'algoritmo di cifratura (`aes-gcm`,
/// `chacha20`, `cbc-hmac`) con le stesse varianti accettate dal plugin.
fn normalize_encrypt_algorithm(value: &str) -> &'static str {
    match value.trim().to_ascii_lowercase().as_str() {
        "chacha20" | "chacha" | "c20p" | "chacha20-poly1305" => "chacha20",
        "cbc-hmac"
        | "aes-cbc-hmac"
        | "aes-cbc-hmac-sha512"
        | "cbc512"
        | "aes-256-cbc-hmac-sha512" => "cbc-hmac",
        _ => "aes-gcm",
    }
}

/// Parsa una mappa JSON `{"cat:value": n}` (tollerante).
fn parse_counts_json(raw: &str) -> std::collections::HashMap<String, i64> {
    let mut out = std::collections::HashMap::new();
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(raw) {
        for (key, value) in map {
            if let Some(n) = value.as_i64() {
                out.insert(key, n);
            }
        }
    }
    out
}

fn apply_metrics(settings: &AppSettings, editor: &mut Editor) {
    let mut metrics = editor.metrics().clone();
    metrics.font_family = settings.font_family();
    editor.set_default_eol(settings.default_line_ending());
    let font_size = settings.font_size() as f32;
    metrics.set_point_size(font_size);
    metrics.tab_width = settings.tab_width();
    editor.set_metrics(metrics);
    editor.set_show_line_numbers(settings.show_line_numbers());
    editor.set_show_fold_margin(settings.show_fold_margin());
    editor.set_sticky_scroll(settings.sticky_scroll());
    editor.set_show_whitespace(settings.show_whitespace());
    editor.set_show_eol(settings.show_eol());
    editor.set_typewriter_mode(settings.typewriter_mode());
    editor.set_edge_column(settings.edge_column());
    editor.set_typewriter_deadzone(settings.typewriter_deadzone());
    editor.set_show_git_gutter(settings.git_gutter());
    editor.set_show_git_blame(settings.git_blame_inline());
    editor.set_word_wrap(settings.word_wrap());
    editor.set_auto_indent(settings.auto_indent());
    editor.set_auto_close(settings.auto_close());
    editor.set_use_tabs(settings.use_tabs());
    editor.set_smart_typography(settings.smart_typography());
    editor.set_paragraph_focus(settings.paragraph_focus());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "oxi-settings-{name}-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Una chiave fuori dallo schema non si salva e non dà errore: ogni
    /// chiave scritta nel sorgente deve essere registrata.
    #[test]
    fn every_written_key_is_in_the_schema() {
        let source = include_str!("settings.rs");
        let source = source.split("\n#[cfg(test)]").next().unwrap();
        let written = regex::Regex::new(r#""([a-z][a-z_]*/[a-z0-9_]+)""#).unwrap();
        let missing: std::collections::BTreeSet<&str> = written
            .captures_iter(source)
            .map(|found| found.get(1).unwrap().as_str())
            .filter(|key| oxi_config::schema::spec(key).is_none())
            .collect();
        assert!(missing.is_empty(), "chiavi fuori schema: {missing:?}");
    }

    #[test]
    fn encrypt_algorithm_is_saved_and_normalized() {
        let dir = temp_dir("encrypt-algorithm");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert_eq!(settings.encrypt_algorithm(), "aes-gcm");
        settings.set_encrypt_algorithm("chacha");
        let path_a = dir.join("settings-a.toml");
        let again = AppSettings::load_from(path.clone(), None);
        assert_eq!(again.encrypt_algorithm(), "chacha20");
        let mut settings = AppSettings::load_from(path_a, None);
        settings.set_encrypt_algorithm("AES-256-CBC-HMAC-SHA512");
        assert_eq!(settings.encrypt_algorithm(), "cbc-hmac");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn page_setup_extras_are_saved() {
        let dir = temp_dir("pagina");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.set_page_margins_mm([12.5, 10.0, 8.0, 9.0]);
        settings.set_page_unit("in");
        settings.set_pages_per_sheet(4, "rltb");
        settings.set_smart_highlight(false);
        let again = AppSettings::load_from(path, None);
        assert_eq!(again.page_margins_mm(), [12.5, 10.0, 8.0, 9.0]);
        assert_eq!(again.page_unit(), "in");
        assert_eq!(
            (again.pages_per_sheet(), again.page_order()),
            (4, "rltb".into())
        );
        assert!(!again.smart_highlight());
    }

    #[test]
    fn dock_order_round_trips_and_completes_missing_entries() {
        let dir = temp_dir("dock-order");
        let path = dir.join("settings.toml");
        let count = crate::menu::LEFT_TABS.len();
        let mut settings = AppSettings::load_from(path.clone(), None);
        let order: Vec<usize> = (0..count).rev().collect();
        assert!(settings.set_dock_order(&order));
        let again = AppSettings::load_from(path.clone(), None);
        assert_eq!(again.dock_order(), order);

        // File parziale o con duplicati: si completa nell'ordine naturale.
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.set_dock_order(&[5, 5]);
        let again = AppSettings::load_from(path, None);
        let filled = again.dock_order();
        assert_eq!(filled[0], 5);
        assert_eq!(filled.len(), count);
        assert_eq!(filled.iter().filter(|index| **index == 5).count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn floating_panels_round_trip_and_filter() {
        let dir = temp_dir("floating-panels");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert!(settings.floating_panels().is_empty());
        assert!(settings.set_floating_panels(&[(21, (100.0, 80.0)), (13, (250.0, 90.0))]));
        let again = AppSettings::load_from(path.clone(), None);
        assert_eq!(
            again.floating_panels(),
            [(21, (100.0, 80.0)), (13, (250.0, 90.0))]
        );
        // Voci rotte, fuori intervallo o duplicate: ignorate.
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.set_string("view/floating_panels", "99@1@2,13@x@y,13@10@20");
        let again = AppSettings::load_from(path, None);
        assert_eq!(again.floating_panels(), [(13, (10.0, 20.0))]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detached_panels_round_trip_and_filter() {
        let dir = temp_dir("detached-panels");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert!(settings.detached_panels().is_empty());
        assert!(settings.set_detached_panels(&[21, 13]));
        let again = AppSettings::load_from(path.clone(), None);
        assert_eq!(again.detached_panels(), [21, 13]);
        // Duplicati e id fuori dall'intervallo pannelli: ignorati.
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.set_detached_panels(&[21, 21]);
        settings.set_string("view/detached_panels", "21,99,13");
        let again = AppSettings::load_from(path, None);
        assert_eq!(again.detached_panels(), [21, 13]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preview_renderer_round_trips_and_normalizes() {
        let dir = temp_dir("preview-renderer");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert_eq!(settings.preview_renderer(), "hayro");
        assert!(settings.toggle_preview_renderer());
        assert_eq!(settings.preview_renderer(), "pdftoppm");
        let mut again = AppSettings::load_from(path.clone(), None);
        assert_eq!(again.preview_renderer(), "pdftoppm");
        assert!(!again.toggle_preview_renderer());
        assert_eq!(again.preview_renderer(), "hayro");
        // Valori ignoti ricadono su hayro.
        assert!(again.set_preview_renderer("pdftoppm"));
        assert!(again.set_preview_renderer("sconosciuto"));
        assert_eq!(again.preview_renderer(), "hayro");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn defaults_apply_to_the_editor() {
        let dir = temp_dir("defaults");
        let mut settings = AppSettings::load_from(dir.join("settings.toml"), None);
        let mut editor = Editor::from_text("ciao\n");
        settings.apply(&mut editor);
        assert_eq!(editor.metrics().font_size, 11.0);
        assert_eq!(editor.metrics().tab_width, 4);
        assert!(editor.show_line_numbers());
        assert!(settings.set_font_size(16));
        settings.apply(&mut editor);
        assert_eq!(editor.metrics().font_size, 16.0);
        assert_eq!(editor.metrics().row_height, 27.0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn build_timeout_zero_disables_instead_of_clamping() {
        let dir = temp_dir("timeout");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert_eq!(settings.build_timeout(), 300);
        settings.set("build/timeout_seconds", SettingValue::Int(0));
        assert_eq!(settings.build_timeout(), 0, "0 = nessun timeout (upstream)");
        settings.set("build/timeout_seconds", SettingValue::Int(999_999));
        assert_eq!(settings.build_timeout(), 86_400);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_and_preview_defaults_match_upstream() {
        let dir = temp_dir("save-defaults");
        let path = dir.join("settings.toml");
        let settings = AppSettings::load_from(path, None);
        assert!(!settings.backup_on_save());
        assert!(!settings.trim_trailing_on_save());
        assert!(settings.add_newline_eof());
        assert_eq!(settings.preview_delay_ms(), 500);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_unsaved_defaults_on_and_toggles() {
        let dir = temp_dir("restore-unsaved");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path, None);
        assert!(settings.restore_unsaved_buffers());
        assert!(settings.toggle_restore_unsaved());
        assert!(!settings.restore_unsaved_buffers());
        assert!(settings.toggle_restore_unsaved());
        assert!(settings.restore_unsaved_buffers());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_round_trip_through_toml() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.set_font_size(15);
        settings.set_tab_width(8);
        settings.toggle_line_numbers();
        settings.set_build_engine("pdflatex");
        settings.toggle_word_wrap();
        settings.toggle_minimap();
        settings.toggle_show_whitespace();
        settings.toggle_show_eol();
        settings.toggle_typewriter_mode();
        settings.toggle_minimap_hover_preview();
        settings.set_focus_mode(true);
        settings.toggle_git_blame_inline();
        let reloaded = AppSettings::load_from(path, None);
        assert_eq!(reloaded.font_size(), 15);
        assert_eq!(reloaded.tab_width(), 8);
        assert!(!reloaded.show_line_numbers());
        assert_eq!(reloaded.build_engine(), "pdflatex");
        assert!(reloaded.word_wrap());
        assert!(reloaded.show_minimap());
        assert!(reloaded.show_whitespace());
        assert!(reloaded.show_eol());
        assert!(reloaded.typewriter_mode());
        assert!(reloaded.minimap_hover_preview());
        assert!(reloaded.focus_mode());
        assert!(reloaded.git_blame_inline());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn toolbar_items_default_and_round_trip() {
        let dir = temp_dir("toolbar");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        assert_eq!(
            settings.toolbar_items(),
            crate::toolbars::default_toolbar_items()
        );
        let custom = vec!["new".to_string(), "save".to_string()];
        assert!(settings.set_toolbar_items(&custom));
        let mut reloaded = AppSettings::load_from(path.clone(), None);
        assert_eq!(reloaded.toolbar_items(), custom);
        // Come upstream: lista vuota/mancante ricade sul default.
        assert!(reloaded.set_toolbar_items(&[]));
        let empty = AppSettings::load_from(path, None);
        assert_eq!(
            empty.toolbar_items(),
            crate::toolbars::default_toolbar_items()
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_qsettings_are_imported_once() {
        let dir = temp_dir("legacy");
        let path = dir.join("settings.toml");
        let legacy = dir.join("NotePadPQ.conf");
        fs::write(
            &legacy,
            "[editor]\nfont_size=13\ntab_width=2\nshow_line_numbers=false\n",
        )
        .unwrap();
        let first = AppSettings::load_from(path.clone(), Some(legacy.clone()));
        assert!(path.is_file());
        assert!(dir.join("settings.toml.bak-2x").is_file());
        assert_eq!(first.font_size(), 13);
        assert!(!first.show_line_numbers());
        assert!(first.note.is_some());
        fs::write(&path, "schema = 1\n\n[editor]\nfont_size = 14\n").unwrap();
        let second = AppSettings::load_from(path, Some(legacy));
        assert_eq!(second.font_size(), 14);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn usage_counts_are_cached_dirty_then_flushed() {
        let dir = temp_dir("usage-cache");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.track_completion_usage("cmd", "\\section");
        settings.track_completion_usage("cmd", "\\section");
        settings.track_env_usage("itemize");
        // Cache in memoria aggiornata subito, disco non ancora:
        // niente salvataggio TOML a ogni accettazione.
        assert!(settings.usage_counts_dirty());
        assert_eq!(
            settings.completion_usage_map().get("cmd:\\section"),
            Some(&2)
        );
        assert_eq!(settings.env_usage_map().get("itemize"), Some(&1));
        let on_disk = AppSettings::load_from(path.clone(), None);
        assert!(on_disk.completion_usage_map().is_empty());
        // Flush esplicito: stesso formato/chiavi, ricaricabile.
        assert!(settings.flush_usage_counts());
        assert!(!settings.usage_counts_dirty());
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("completion_usage_counts"), "{raw}");
        assert!(raw.contains("env_usage_counts"), "{raw}");
        let reloaded = AppSettings::load_from(path, None);
        assert_eq!(
            reloaded.completion_usage_map().get("cmd:\\section"),
            Some(&2)
        );
        assert_eq!(reloaded.env_usage_map().get("itemize"), Some(&1));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn any_set_flushes_dirty_usage_counts() {
        let dir = temp_dir("usage-set-flush");
        let path = dir.join("settings.toml");
        let mut settings = AppSettings::load_from(path.clone(), None);
        settings.track_completion_usage("cmd", "\\alpha");
        assert!(settings.usage_counts_dirty());
        // Un `set()` qualsiasi sincronizza le cache prima di salvare.
        assert!(settings.set_font_size(15));
        assert!(!settings.usage_counts_dirty());
        let reloaded = AppSettings::load_from(path, None);
        assert_eq!(reloaded.completion_usage_map().get("cmd:\\alpha"), Some(&1));
        assert_eq!(reloaded.font_size(), 15);
        // Reset azzera anche le cache.
        let mut reloaded = reloaded;
        reloaded.track_env_usage("figure");
        assert!(reloaded.reset_to_defaults());
        assert!(reloaded.completion_usage_map().is_empty());
        assert!(reloaded.env_usage_map().is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
