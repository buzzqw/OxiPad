//! Schema delle impostazioni MIRAGGIO (formato TOML, `schema = 1`).
//!
//! L'elenco delle chiavi note, dei tipi e dei default è derivato 1:1 da
//! `_DEFAULTS` in `config/settings.py` (upstream 2.3.0). Le chiavi logiche
//! restano nella forma `sezione/nome`; nel file TOML diventano
//! `[sezione]` + `nome = valore`.

/// Versione corrente dello schema scritta nel campo `schema` del file.
pub const SCHEMA_VERSION: i64 = 1;

/// Tipo di una chiave nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    Float,
    /// Stringa; il default può essere assente (`None` in Python).
    String,
    StringList,
    /// Byte opachi (geometria/stato finestra); in TOML come stringa esadecimale.
    Bytes,
}

/// Default di una chiave nota. `None` = nessun valore (Python `None`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Default {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'static str),
    EmptyList,
}

/// Descrizione di una chiave nota.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySpec {
    pub key: &'static str,
    pub kind: Kind,
    pub default: Default,
}

const fn b(key: &'static str, v: bool) -> KeySpec {
    KeySpec {
        key,
        kind: Kind::Bool,
        default: Default::Bool(v),
    }
}
const fn i(key: &'static str, v: i64) -> KeySpec {
    KeySpec {
        key,
        kind: Kind::Int,
        default: Default::Int(v),
    }
}
const fn s(key: &'static str, v: &'static str) -> KeySpec {
    KeySpec {
        key,
        kind: Kind::String,
        default: Default::Str(v),
    }
}
const fn s_none(key: &'static str) -> KeySpec {
    KeySpec {
        key,
        kind: Kind::String,
        default: Default::None,
    }
}
const fn bytes(key: &'static str) -> KeySpec {
    KeySpec {
        key,
        kind: Kind::Bytes,
        default: Default::None,
    }
}

/// Sezioni stabili dello schema 1, nell'ordine in cui vengono scritte.
pub const SECTIONS: &[&str] = &[
    "editor",
    "theme",
    "file",
    "file_browser",
    "search",
    "find",
    "autocomplete",
    "lsp",
    "preview",
    "rest",
    "ai",
    "build",
    "i18n",
    "window",
    "view",
    "toolbar",
    "spellcheck",
    "languagetool",
    "latex",
    "function_list",
    "include_list",
    "plugin",
    "crypto",
    "project",
    "git",
    "websearch",
    "ftp",
    "spreadsheet",
    "db",
    "pq",
];

/// Chiavi note dello schema 1 (da `_DEFAULTS` di `config/settings.py`).
#[rustfmt::skip]
pub const KEYS: &[KeySpec] = &[
    // editor
    s_none("editor/font_family"),
    i("editor/font_size", 11),
    i("editor/tab_width", 4),
    b("editor/use_tabs", false),
    b("editor/auto_indent", true),
    b("editor/auto_indent_paste", false),
    b("editor/auto_close", true),
    b("editor/show_line_numbers", true),
    b("editor/show_fold_margin", true),
    b("editor/show_whitespace", false),
    b("editor/show_eol", false),
    b("editor/word_wrap", false),
    b("editor/fast_typing", true),
    b("editor/show_minimap", false),
    b("editor/breadcrumbs", false),
    b("editor/sticky_scroll", false),
    b("editor/minimap_hover_preview", false),
    b("editor/typewriter_mode", false),
    b("editor/git_gutter", true),
    b("editor/git_blame_inline", false),
    KeySpec { key: "editor/context_menu_hidden", kind: Kind::StringList, default: Default::EmptyList },
    b("editor/vim_mode_enabled", false),
    i("editor/edge_column", 0),
    i("editor/typewriter_deadzone", 0),
    b("editor/smart_typography", false),
    b("editor/paragraph_focus", false),
    b("editor/follow_file", false),
    b("editor/smart_highlight_enabled", true),
    b("editor/inline_math_preview", true),
    s("editor/shortcut_overrides", "{}"),
    s("editor/shortcut_profile", "oxipad"),
    // theme
    s("theme/active", "Dark"),
    b("theme/follow_system", false),
    b("theme/min_contrast", false),
    // file
    s("file/default_encoding", "UTF-8"),
    s("file/default_line_ending", "LF"),
    b("file/backup_on_save", false),
    b("file/autobackup_enabled", false),
    b("file/autosave_to_backup", false),
    b("file/crash_recovery", true),
    i("file/autobackup_interval", 5),
    s("file/autobackup_dir", ""),
    i("file/autobackup_max_per_file", 20),
    i("file/autobackup_max_total", 200),
    b("file/trim_trailing", false),
    b("file/add_newline_eof", true),
    b("file/autosave_on_focus_loss", false),
    b("file/autoreload_on_change", false),
    b("file/restore_session", true),
    b("file/restore_unsaved", true),
    b("file/defer_session_tabs", true),
    i("file/defer_tabs_threshold_mb", 4),
    i("file/prefetch_budget_mb", 256),
    i("file/recent_max", 20),
    KeySpec { key: "file/recent_paths", kind: Kind::StringList, default: Default::EmptyList },
    KeySpec { key: "file/pinned_paths", kind: Kind::StringList, default: Default::EmptyList },
    s("file/page_paper", "A4"),
    s("file/page_orientation", "portrait"),
    i("file/page_margin_top", 20),
    i("file/page_margin_bottom", 20),
    i("file/page_margin_left", 25),
    i("file/page_margin_right", 25),
    s("file/page_margins_mm", ""),
    s("file/page_unit", "mm"),
    i("file/pages_per_sheet", 1),
    s("file/page_order", "lrtb"),
    b("build/auto_rerun", true),
    b("preview/sync_reverse", true),
    i("view/tiling_edge_percent", 25),
    i("view/ui_scale", 100),
    // file_browser, search
    b("file_browser/follow_active_file", true),
    b("search/auto_refresh_results", true),
    KeySpec { key: "search/history", kind: Kind::StringList, default: Default::EmptyList },
    // pannello Cerca/Sostituisci (`find/*` di upstream, più il distacco)
    b("find/floating", false),
    b("find/transparent_enabled", false),
    i("find/opacity", 70),
    KeySpec { key: "find/find_history", kind: Kind::StringList, default: Default::EmptyList },
    KeySpec { key: "find/replace_history", kind: Kind::StringList, default: Default::EmptyList },
    // autocomplete
    b("autocomplete/enabled", true),
    i("autocomplete/threshold", 2),
    b("autocomplete/cross_tab", false),
    b("autocomplete/snippets", true),
    b("autocomplete/api_dict", true),
    b("autocomplete/lsp", true),
    s("lsp/commands", ""),
    b("lsp/diagnostics_on_save", true),
    b("lsp/semantic_tokens", true),
    b("lsp/inlay_hints", true),
    b("lsp/format_on_save", false),
    // preview, rest
    b("preview/enabled", false),
    i("preview/delay_ms", 500),
    b("preview/sync_cursor", true),
    b("preview/sync_highlight", false),
    s("preview/external_viewer_command", ""),
    s("preview/pdf_canvas", ""),
    b("preview/mermaid", false),
    b("preview/continuous", true),
    s("preview/renderer", "hayro"),
    b("preview/crop_enabled", false),
    i("preview/crop_top", 0),
    i("preview/crop_bottom", 0),
    i("preview/crop_left", 0),
    i("preview/crop_right", 0),
    b("preview/links_highlight", true),
    i("rest/max_response_bytes", 50 * 1024 * 1024),
    // build
    b("build/save_before", true),
    b("build/panel_always", true),
    s("build/terminal_cmd", ""),
    b("build/keep_synctex", true),
    b("build/clean_aux_before_compile", false),
    b("build/clean_aux_after_compile", false),
    b("build/draft_mode", false),
    b("build/trigger_on_save", false),
    b("build/trigger_on_edit", false),
    b("build/trigger_on_file_change", false),
    i("build/trigger_on_edit_delay_ms", 900),
    b("build/latex_auxiliary_auto", true),
    b("build/respect_magic_program", true),
    b("build/latex_auto_clean_retry", true),
    i("build/output_max_lines", 10000),
    i("build/timeout_seconds", 300),
    s("build/engine", "latexmk"),
    b("build/unified_errors", true),
    // i18n
    s_none("i18n/language"),
    // window
    bytes("window/geometry"),
    bytes("window/state"),
    b("window/fullscreen", false),
    // view
    b("view/toolbar", true),
    b("view/lang_toolbar", false),
    b("view/quick_search", false),
    b("view/statusbar", true),
    b("view/window_title_full_path", true),
    b("view/focus_mode", false),
    b("view/split_sync_zoom", false),
    b("view/split_sync_cursor", false),
    b("view/panel_zoom", false),
    i("editor/writing_goal", 0),
    b("view/tiling_enabled", true),
    KeySpec { key: "view/tiling_edge_ratio", kind: Kind::Float, default: Default::Float(0.25) },
    b("view/tiling_file_browser_only", false),
    KeySpec { key: "view/left_panels", kind: Kind::StringList, default: Default::EmptyList },
    s("view/left_side", "left"),
    s("view/dock_order", ""),
    s("view/detached_panels", ""),
    s("view/floating_panels", ""),
    s("search/incremental_pos", ""),
    s("view/preview_position", "right"),
    b("view/latex_menu_compact", false),
    b("view/latex_layout_on_open", false),
    i("view/preview_height", 280),
    // toolbar
    KeySpec { key: "toolbar/items", kind: Kind::StringList, default: Default::EmptyList },
    // spellcheck, languagetool
    b("spellcheck/enabled", false),
    s("spellcheck/user_words", ""),
    s("spellcheck/language", "it"),
    s("ai/api_key", ""),
    // Token Git (solo nel file segreti, come la chiave AI).
    s("git/github_token", ""),
    s("git/gitlab_token", ""),
    // Chiave della cronologia appunti cifrata (solo nel file segreti).
    s("plugin/clipboard_history_key", ""),
    // Ricerca Web: motori integrati abilitati (id) e personalizzati (JSON).
    KeySpec { key: "websearch/enabled_engines", kind: Kind::StringList, default: Default::EmptyList },
    s("websearch/custom_engines", "[]"),
    // Plugin disabilitati dalla Gestione plugin (id).
    KeySpec { key: "plugin/disabled", kind: Kind::StringList, default: Default::EmptyList },
    s("ai/endpoint", ""),
    // AI Assistant (P-01): provider, modello, system prompt, max token;
    // chiavi e URL locali solo nel file segreti.
    s("ai/provider", ""),
    s("ai/assistant_model", ""),
    s("ai/system_prompt", ""),
    s("ai/max_tokens", ""),
    s("ai/acp_command", ""),
    b("ai/insecure_tls", false),
    KeySpec { key: "ai/git_allowed", kind: Kind::StringList, default: Default::EmptyList },
    KeySpec { key: "ai/audit_log", kind: Kind::StringList, default: Default::EmptyList },
    s("ai/anthropic_key", ""),
    s("ai/openai_key", ""),
    s("ai/gemini_key", ""),
    s("ai/deepseek_key", ""),
    s("ai/ollama_key", ""),
    s("ai/llamacpp_key", ""),
    // Navigatore FTP/SFTP/SMB: profili (JSON, senza password) e password
    // ricordate (JSON, solo nel file segreti).
    s("ftp/profiles", "[]"),
    s("ftp/passwords", ""),
    // Foglio di calcolo: come aprire un CSV/TSV (ask, sheet, text).
    s("spreadsheet/csv_open", "ask"),
    // Database: connessioni salvate (JSON, senza password: quelle stanno
    // nel segreto `db/passwords`) e cronologia delle query.
    s("db/connections", "[]"),
    s("db/passwords", ""),
    s("db/query_history", "[]"),
    // REST Client: raccolta, cronologia, ambienti e bozza (JSON senza
    // segreti: quelli stanno nel segreto `rest/secrets`).
    s("rest/data", ""),
    s("rest/secrets", ""),
    // Ricerca avanzata: cronologia e opzioni (JSON).
    s("pq/state", ""),
    s("ai/model", ""),
    // plugin
    s("plugin/database_path", ""),
    // Compatibilità con la precedente chiave del plugin Encrypt.
    s("plugin/encrypt_algorithm", "aes-gcm"),
    // Algoritmo predefinito del dialogo nativo Cifra/Decifra.
    s("crypto/algorithm", "aes-gcm"),
    s(
        "plugin/catalog_url",
        "https://raw.githubusercontent.com/buzzqw/OxiPad/master/catalog/index.json",
    ),
    // project
    s("project/files", ""),
    b("languagetool/enabled", false),
    s("languagetool/endpoint", "http://127.0.0.1:8081/v2/check"),
    s("languagetool/command", "languagetool"),
    b("languagetool/auto_start", true),
    s("languagetool/language", "it"),
    i("languagetool/max_chars", 100_000),
    // latex
    s("latex/env_usage_counts", "{}"),
    KeySpec { key: "latex/cwl_directories", kind: Kind::StringList, default: Default::EmptyList },
    s("latex/completion_usage_counts", "{}"),
    b("latex/chktex_background", false),
    b("latex/user_constructs", true),
    // function_list
    s("function_list/latex_hidden_kinds", ""),
    s("function_list/disabled_presets", ""),
    s("include_list/ref_folders", "{}"),
    b("function_list/latex_prefer_project_parser", true),
    s("function_list/hidden_kinds", "{}"),
    s("function_list/hidden_kinds_by_lang", "{}"),
];

/// Cerca la descrizione di una chiave nota.
#[must_use]
pub fn spec(key: &str) -> Option<&'static KeySpec> {
    KEYS.iter().find(|k| k.key == key)
}
