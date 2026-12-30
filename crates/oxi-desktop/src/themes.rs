//! Temi cromatici OxiPad: i 17 temi built-in dell'upstream 2.3.0
//! (dati da `fixtures/ui/themes.json`, esportati da
//! `config/themes.py`) più i temi importati dall'utente,
//! persistiti in `themes_custom.json` nella directory config.
//! Solo dati: la traduzione in palette/chrome sta in `main.rs`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use oxi_editor::{HighlightClass, Palette};
use serde_json::Value;

const BUILTIN_JSON: &str = include_str!("../../../fixtures/ui/themes.json");

/// Chiavi UI modificabili nell'editor temi (in ordine di riga).
pub const THEME_UI_KEYS: &[&str] = &[
    "editor_bg",
    "editor_fg",
    "margin_bg",
    "margin_fg",
    "caret_line_bg",
    "selection_bg",
];

#[derive(Debug, Clone)]
pub struct ThemeDef {
    pub name: String,
    pub dark: bool,
    /// Colori UI (`editor_bg`, `margin_fg`, …) in `#rrggbb`.
    pub ui: HashMap<String, String>,
    /// Tonalità per token (`default`, `comment`, …) in `#rrggbb`.
    pub tokens: HashMap<String, String>,
    /// Sfondo per token (temi Zed/VS Code) in `#rrggbb`.
    pub token_bg: HashMap<String, String>,
    /// `(bold, italic)` per token (temi Zed/VS Code).
    pub token_styles: HashMap<String, (bool, bool)>,
    /// Oggetto JSON originale completo (per export/import tondi).
    pub raw: Value,
}

fn custom_path() -> PathBuf {
    crate::paths::config_dir().join("themes_custom.json")
}

fn parse_def(name: &str, value: &Value) -> Option<ThemeDef> {
    let meta = value.get("meta")?;
    let dark = meta.get("dark")?.as_bool().unwrap_or(!matches!(
        name,
        "Light" | "Plain Light" | "Solarized Light" | "GitHub Light"
    ));
    let string_map = |key: &str| -> HashMap<String, String> {
        value
            .get(key)
            .and_then(Value::as_object)
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    };
    // Flag bold/italic: bool JSON oppure stringa "true" (come in
    // alcuni temi importati stile VS Code).
    let flag = |token: &Value, key: &str| -> Option<bool> {
        match token.get(key) {
            Some(Value::Bool(bold)) => Some(*bold),
            Some(Value::String(text)) => Some(text.eq_ignore_ascii_case("true")),
            _ => None,
        }
    };
    let mut tokens = HashMap::new();
    let mut token_bg = HashMap::new();
    let mut token_styles = HashMap::new();
    if let Some(object) = value.get("tokens").and_then(Value::as_object) {
        for (key, token) in object {
            // Token come stringa nuda "#rrggbb": è il colore di primo piano.
            if let Some(fg) = token.as_str() {
                tokens.insert(key.clone(), fg.to_string());
                continue;
            }
            if let Some(fg) = token.get("fg").and_then(Value::as_str) {
                tokens.insert(key.clone(), fg.to_string());
            }
            if let Some(bg) = token.get("bg").and_then(Value::as_str) {
                token_bg.insert(key.clone(), bg.to_string());
            }
            let bold = flag(token, "bold");
            let italic = flag(token, "italic");
            if bold.is_some() || italic.is_some() {
                token_styles.insert(
                    key.clone(),
                    (bold.unwrap_or(false), italic.unwrap_or(false)),
                );
            }
        }
    }
    Some(ThemeDef {
        name: name.to_string(),
        dark,
        ui: string_map("ui"),
        tokens,
        token_bg,
        token_styles,
        raw: value.clone(),
    })
}

fn load_all() -> Vec<ThemeDef> {
    let mut themes = Vec::new();
    if let Ok(root) = serde_json::from_str::<Value>(BUILTIN_JSON)
        && let (Some(order), Some(by_name)) = (
            root.get("order").and_then(Value::as_array),
            root.get("themes").and_then(Value::as_object),
        )
    {
        for entry in order {
            if let Some(name) = entry.as_str()
                && let Some(value) = by_name.get(name)
                && let Some(def) = parse_def(name, value)
            {
                themes.push(def);
            }
        }
    }
    // Temi utente: sostituiscono i built-in con lo stesso nome.
    if let Ok(content) = std::fs::read_to_string(custom_path())
        && let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&content)
    {
        for item in &items {
            let Some(name) = item
                .get("meta")
                .and_then(|meta| meta.get("name"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let Some(def) = parse_def(name, item) else {
                continue;
            };
            if let Some(existing) = themes.iter_mut().find(|t| t.name == def.name) {
                *existing = def;
            } else {
                themes.push(def);
            }
        }
    }
    themes
}

/// Temi condivisi: `theme_named` è chiamato più volte per frame (chrome,
/// palette) e restituisce un `Arc`, senza clonare mappe e JSON.
fn themes() -> &'static Mutex<Vec<Arc<ThemeDef>>> {
    static THEMES: OnceLock<Mutex<Vec<Arc<ThemeDef>>>> = OnceLock::new();
    THEMES.get_or_init(|| Mutex::new(load_all().into_iter().map(Arc::new).collect()))
}

/// Tutti i temi disponibili, built-in seguiti dai personalizzati.
#[must_use]
pub fn theme_names() -> Vec<String> {
    themes()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|theme| theme.name.clone())
        .collect()
}

/// Ultima lettura della preferenza di sistema e stato del refresh.
struct SystemDark {
    value: Option<bool>,
    checked: std::time::Instant,
    refreshing: bool,
}

/// Ogni quanto rileggere `gsettings` (in background).
const SYSTEM_DARK_REFRESH: std::time::Duration = std::time::Duration::from_secs(5);

fn system_dark_cache() -> &'static Mutex<SystemDark> {
    static CACHE: OnceLock<Mutex<SystemDark>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(SystemDark {
            value: query_system_dark(),
            checked: std::time::Instant::now(),
            refreshing: false,
        })
    })
}

#[must_use]
/// Preferenza chiaro/scuro del sistema via `gsettings` (GNOME/KDE):
/// `color-scheme` prefer-dark, altrimenti suffisso `-dark` del gtk-theme.
/// `None` fuori da quei desktop o senza `gsettings`.
///
/// Chiamata da `view()` (palette e chrome) più volte per frame: prima
/// lanciava 1-2 processi `gsettings` a ogni chiamata. Ora solo la prima
/// lettura è sincrona; poi si restituisce la cache e, se più vecchia di
/// [`SYSTEM_DARK_REFRESH`], un thread la rinnova senza bloccare la UI.
pub fn system_prefers_dark() -> Option<bool> {
    let cache = system_dark_cache();
    let mut state = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !state.refreshing && state.checked.elapsed() >= SYSTEM_DARK_REFRESH {
        state.refreshing = true;
        let spawned = std::thread::Builder::new()
            .name("oxipad-system-theme".to_string())
            .spawn(|| {
                let value = query_system_dark();
                let mut state = system_dark_cache()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.value = value;
                state.checked = std::time::Instant::now();
                state.refreshing = false;
            });
        if spawned.is_err() {
            state.refreshing = false;
            state.checked = std::time::Instant::now();
        }
    }
    state.value
}

fn query_system_dark() -> Option<bool> {
    let get = |key: &str| -> Option<String> {
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", key])
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        output.status.success().then(|| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .trim_matches('\'')
                .to_string()
        })
    };
    if let Some(scheme) = get("color-scheme") {
        if scheme.contains("prefer-dark") {
            return Some(true);
        }
        if scheme.contains("prefer-light") {
            return Some(false);
        }
    }
    get("gtk-theme").map(|theme| theme.to_ascii_lowercase().contains("-dark"))
}

/// Primo tema incorporato con la luminosità chiesta (nome).
pub fn first_theme_with_dark(dark: bool) -> Option<String> {
    // Usa la cache già caricata: prima rileggeva e riparsava il JSON dei
    // temi (e il file utente) a ogni frame quando «segui sistema» era attivo.
    themes()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|def| def.dark == dark)
        .map(|def| def.name.clone())
}

pub fn theme_named(name: &str) -> Option<Arc<ThemeDef>> {
    // Prima: cache dell'ultimo tema con clone completo a ogni chiamata, e
    // un tema reimportato con lo stesso nome restava vecchio in cache.
    themes()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|theme| theme.name == name)
        .cloned()
}

/// Scuro/chiaro dichiarato dal tema; `None` se il nome è ignoto.
#[must_use]
pub fn is_dark_name(name: &str) -> Option<bool> {
    // Senza clone: lettura diretta sotto lock.
    themes()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|theme| theme.name == name)
        .map(|theme| theme.dark)
}

/// JSON del tema (formato upstream) per l'export su file.
#[must_use]
pub fn export_theme_json(name: &str) -> Option<String> {
    let def = theme_named(name)?;
    serde_json::to_string_pretty(&def.raw).ok()
}

/// Genera un tema coordinato a partire da due soli colori (#rrggbb):
/// sfondo e testo. Token e colori UI derivano da miscele e tinte armoniche.
pub fn theme_from_two_colors(name: &str, fg: &str, bg: &str) -> Result<String, String> {
    let (fr, fg_g, fb) =
        parse_hex_color(fg).ok_or_else(|| format!("colore testo non valido: {fg}"))?;
    let (br, bg_g, bb) =
        parse_hex_color(bg).ok_or_else(|| format!("colore sfondo non valido: {bg}"))?;
    let name = name.trim();
    if name.is_empty() {
        return Err("nome tema vuoto".into());
    }
    let hex = |r: u8, g: u8, b: u8| format!("#{r:02x}{g:02x}{b:02x}");
    let hex_rgb = |rgb: (u8, u8, u8)| hex(rgb.0, rgb.1, rgb.2);
    let mix = |a: (u8, u8, u8), b: (u8, u8, u8), t: f32| -> (u8, u8, u8) {
        let blend = |x: u8, y: u8| (f32::from(x) * (1.0 - t) + f32::from(y) * t).round() as u8;
        (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
    };
    let bg_rgb = (br, bg_g, bb);
    let fg_rgb = (fr, fg_g, fb);
    let luminance =
        (0.2126 * f32::from(br) + 0.7152 * f32::from(bg_g) + 0.0722 * f32::from(bb)) / 255.0;
    let dark = luminance < 0.5;
    let hue_color = |h: f32, s: f32| -> (u8, u8, u8) {
        let l: f32 = if dark { 0.72 } else { 0.34 };
        // HSL → RGB
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let h6 = h / 60.0;
        let x = c * (1.0 - (h6 % 2.0 - 1.0).abs());
        let (r1, g1, b1) = match h6 as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        (
            ((r1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
            ((g1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
            ((b1 + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    };
    let comment = mix(fg_rgb, bg_rgb, 0.45);
    let muted = mix(fg_rgb, bg_rgb, 0.25);
    let mut tokens = serde_json::Map::new();
    let mut insert = |key: &str, color: (u8, u8, u8)| {
        tokens.insert(
            key.to_string(),
            serde_json::json!({"fg": hex(color.0, color.1, color.2)}),
        );
    };
    insert("default", fg_rgb);
    insert("comment", comment);
    insert("comment_block", comment);
    insert("comment_line", comment);
    insert("keyword", hue_color(212.0, 0.62));
    insert("keyword_type", hue_color(190.0, 0.55));
    insert("function", hue_color(275.0, 0.55));
    insert("class", hue_color(45.0, 0.68));
    insert("string", hue_color(125.0, 0.50));
    insert("number", hue_color(28.0, 0.72));
    insert("operator", mix(fg_rgb, bg_rgb, 0.12));
    insert("constant", hue_color(335.0, 0.55));
    insert("error", hue_color(0.0, 0.75));
    insert("heading", hue_color(212.0, 0.66));
    insert("link", hue_color(195.0, 0.62));
    insert("command", hue_color(280.0, 0.52));
    insert("environment", hue_color(165.0, 0.48));
    insert("math", hue_color(150.0, 0.45));
    insert("special", hue_color(48.0, 0.65));
    insert("verbatim", mix(fg_rgb, bg_rgb, 0.10));
    insert("option", hue_color(20.0, 0.60));
    insert("refarg", hue_color(180.0, 0.50));
    insert("builtin", hue_color(240.0, 0.55));
    insert("decorator", hue_color(300.0, 0.50));
    insert("namespace", hue_color(220.0, 0.42));
    insert("preprocessor", hue_color(340.0, 0.60));
    insert("escape", hue_color(55.0, 0.60));
    insert("bold", fg_rgb);
    insert("italic", fg_rgb);
    insert("code", hue_color(125.0, 0.45));
    insert("list", hue_color(200.0, 0.52));
    insert("quote", comment);
    let mut ui = serde_json::Map::new();
    for (key, value) in [
        ("editor_bg", hex(br, bg_g, bb)),
        ("editor_fg", hex(fr, fg_g, fb)),
        ("margin_bg", hex_rgb(mix(bg_rgb, fg_rgb, 0.06))),
        ("margin_fg", hex_rgb(muted)),
        ("caret_line_bg", hex_rgb(mix(bg_rgb, fg_rgb, 0.07))),
        ("selection_bg", hex_rgb(mix(bg_rgb, fg_rgb, 0.28))),
    ] {
        ui.insert(key.to_string(), serde_json::json!(value));
    }
    let raw = serde_json::json!({
        "meta": {"name": name, "dark": dark, "generated": "two-colors"},
        "ui": ui,
        "tokens": tokens,
    });
    serde_json::to_string_pretty(&raw).map_err(|e| e.to_string())
}

/// Genera e salva/attiva un tema da due colori.
pub fn create_theme_from_colors(name: &str, fg: &str, bg: &str) -> Result<String, String> {
    let json = theme_from_two_colors(name, fg, bg)?;
    import_theme_json(&json)
}

/// Importa un tema da JSON: lo registra (o sostituisce l'omonimo) e
/// lo persiste in `themes_custom.json`. Restituisce il nome.
pub fn import_theme_json(text: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let name = value
        .get("meta")
        .and_then(|meta| meta.get("name"))
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| "tema senza meta.name".to_string())?
        .to_string();
    let def = parse_def(&name, &value).ok_or_else(|| "tema incompleto".to_string())?;
    {
        let mut all = themes()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = all.iter_mut().find(|theme| theme.name == def.name) {
            *existing = Arc::new(def);
        } else {
            all.push(Arc::new(def));
        }
    }
    persist_custom()?;
    Ok(name)
}

fn persist_custom() -> Result<(), String> {
    // Solo i temi non presenti nei built-in originali sopravvivono
    // al riavvio come personalizzati: riscriviamo tutti i temi
    // correnti che differiscono dal JSON incorporato.
    let builtin_names: Vec<String> = serde_json::from_str::<Value>(BUILTIN_JSON)
        .ok()
        .and_then(|root| {
            root.get("order")?.as_array().map(|order| {
                order
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
        })
        .unwrap_or_default();
    let builtin_raw: HashMap<String, Value> = serde_json::from_str::<Value>(BUILTIN_JSON)
        .ok()
        .and_then(|root| {
            root.get("themes")?
                .as_object()
                .map(|object| object.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        })
        .unwrap_or_default();
    let custom: Vec<Value> = themes()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|theme| {
            !builtin_names.contains(&theme.name) || builtin_raw.get(&theme.name) != Some(&theme.raw)
        })
        .map(|theme| theme.raw.clone())
        .collect();
    let path = custom_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&Value::Array(custom)).map_err(|e| e.to_string())?;
    crate::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}

/// `#rrggbb` (o `#rgb`) -> `(r, g, b)`.
#[must_use]
pub fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let digit = |byte: u8| (byte as char).to_digit(16).map(|d| d as u8);
    let bytes = hex.as_bytes();
    match bytes.len() {
        6 => Some((
            digit(bytes[0])? * 16 + digit(bytes[1])?,
            digit(bytes[2])? * 16 + digit(bytes[3])?,
            digit(bytes[4])? * 16 + digit(bytes[5])?,
        )),
        3 => Some((
            digit(bytes[0])? * 17,
            digit(bytes[1])? * 17,
            digit(bytes[2])? * 17,
        )),
        _ => None,
    }
}

const ALL_CLASSES: [HighlightClass; HighlightClass::COUNT] = [
    HighlightClass::Default,
    HighlightClass::Command,
    HighlightClass::Environment,
    HighlightClass::MathCommand,
    HighlightClass::Comment,
    HighlightClass::Math,
    HighlightClass::Operator,
    HighlightClass::Option,
    HighlightClass::RefArg,
    HighlightClass::Special,
    HighlightClass::Verbatim,
    HighlightClass::Keyword,
    HighlightClass::KeywordType,
    HighlightClass::Builtin,
    HighlightClass::CommentBlock,
    HighlightClass::String,
    HighlightClass::Number,
    HighlightClass::Function,
    HighlightClass::Class,
    HighlightClass::Decorator,
    HighlightClass::Namespace,
    HighlightClass::Preprocessor,
    HighlightClass::Escape,
    HighlightClass::Error,
    HighlightClass::CommentLine,
    HighlightClass::Heading,
    HighlightClass::Bold,
    HighlightClass::Italic,
    HighlightClass::Code,
    HighlightClass::Link,
    HighlightClass::List,
    HighlightClass::Quote,
    HighlightClass::Bracket1,
    HighlightClass::Bracket2,
    HighlightClass::Bracket3,
    HighlightClass::Bracket4,
    HighlightClass::Bracket5,
];

/// Applica un tema alla palette base (dark o light secondo il tema):
/// colori UI dell'editor e tonalità token dal tema, il resto resta
/// dalla base (gutter git, selezione di riserva, classi senza token).
#[must_use]
pub fn apply_to_palette(def: &ThemeDef, base: &Palette) -> Palette {
    let ui = |key: &str| def.ui.get(key).and_then(|v| parse_hex_color(v));
    let color = |rgb: Option<(u8, u8, u8)>, fallback: iced::Color| {
        rgb.map_or(fallback, |(r, g, b)| iced::Color::from_rgb8(r, g, b))
    };
    let mut palette = *base;
    palette.background = color(ui("editor_bg"), base.background);
    palette.gutter_background = color(ui("margin_bg"), base.gutter_background);
    palette.gutter_text = color(ui("margin_fg"), base.gutter_text);
    palette.text = color(ui("editor_fg"), base.text);
    palette.selection = color(ui("selection_bg"), base.selection);
    palette.cursor = color(ui("caret_fg"), base.cursor);
    palette.current_line = color(ui("caret_line_bg"), base.current_line);
    palette.guide = color(ui("whitespace_fg"), base.guide);
    palette.dim_text = color(ui("margin_fg"), base.dim_text);
    palette.subtle = color(ui("whitespace_fg"), base.subtle);
    {
        let mut syntax = base.syntax;
        for class in ALL_CLASSES {
            if let Some((r, g, b)) = def
                .tokens
                .get(class.theme_key())
                .and_then(|v| parse_hex_color(v))
            {
                syntax.set(class, iced::Color::from_rgb8(r, g, b));
            }
            if let Some((r, g, b)) = def
                .token_bg
                .get(class.theme_key())
                .and_then(|v| parse_hex_color(v))
            {
                // Uno sfondo uguale a quello dell'editor coprirebbe riga
                // corrente, guide e selezione senza cambiare nulla.
                let background = iced::Color::from_rgb8(r, g, b);
                syntax.set_background(
                    class,
                    (background != palette.background).then_some(background),
                );
            }
            if let Some(&(bold, italic)) = def.token_styles.get(class.theme_key()) {
                syntax.set_style(class, bold, italic);
            }
        }
        // Enfasi Markdown come upstream (`config/themes.py`): ** e i
        // titoli sono sempre in grassetto, * sempre in corsivo, qualunque
        // sia il tema; il colore resta quello della chiave del tema.
        syntax.set_style(HighlightClass::Bold, true, false);
        syntax.set_style(HighlightClass::Heading, true, false);
        syntax.set_style(HighlightClass::Italic, false, true);
        palette.syntax = syntax;
    }
    palette
}

/// Soglia WCAG 2.x livello AA per il testo normale.
pub const WCAG_AA: f32 = 4.5;

/// Luminanza relativa WCAG 2.x (sRGB linearizzato).
pub fn relative_luminance(color: iced::Color) -> f32 {
    let channel = |c: f32| {
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// Rapporto di contrasto WCAG tra due colori opachi (1–21).
pub fn contrast_ratio(a: iced::Color, b: iced::Color) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `fg` se già raggiunge `min` contro `bg`, altrimenti il colore più
/// vicino a `fg` (stessa tinta, mescolata verso bianco o nero, nella
/// direzione che allontana dallo sfondo) che lo raggiunge.
pub fn ensure_contrast(fg: iced::Color, bg: iced::Color, min: f32) -> iced::Color {
    if contrast_ratio(fg, bg) >= min {
        return fg;
    }
    let mix = |target: f32, t: f32| {
        let lerp = |c: f32| c + (target - c) * t;
        iced::Color::from_rgba(lerp(fg.r), lerp(fg.g), lerp(fg.b), fg.a)
    };
    // Verso il polo opposto allo sfondo; se non basta (sfondi medi),
    // l'altro polo.
    let dark_bg = relative_luminance(bg) < 0.18;
    let poles = if dark_bg { [1.0, 0.0] } else { [0.0, 1.0] };
    for target in poles {
        if contrast_ratio(mix(target, 1.0), bg) < min {
            continue;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..20 {
            let mid = (lo + hi) / 2.0;
            if contrast_ratio(mix(target, mid), bg) >= min {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        return mix(target, hi);
    }
    if dark_bg {
        iced::Color::WHITE
    } else {
        iced::Color::BLACK
    }
}

/// Opzione «Contrasto minimo WCAG AA»: porta testo, numeri di riga,
/// testo attenuato e ogni colore di token almeno a 4,5:1 sul proprio
/// sfondo (quello del token se c'è, altrimenti dell'editor).
pub fn enforce_palette_contrast(palette: &mut Palette) {
    let bg = palette.background;
    palette.text = ensure_contrast(palette.text, bg, WCAG_AA);
    palette.dim_text = ensure_contrast(palette.dim_text, bg, WCAG_AA);
    palette.subtle = ensure_contrast(palette.subtle, bg, WCAG_AA);
    palette.gutter_text = ensure_contrast(palette.gutter_text, palette.gutter_background, WCAG_AA);
    for class in ALL_CLASSES {
        let back = palette.syntax.background(class).unwrap_or(bg);
        let color = ensure_contrast(palette.syntax.color(class), back, WCAG_AA);
        palette.syntax.set(class, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_ratio_matches_wcag_reference_values() {
        let ratio = contrast_ratio(iced::Color::BLACK, iced::Color::WHITE);
        assert!((ratio - 21.0).abs() < 0.01, "{ratio}");
        // #767676 su bianco: il grigio più chiaro che passa AA (4,54:1).
        let grey = iced::Color::from_rgb8(0x76, 0x76, 0x76);
        assert!((contrast_ratio(grey, iced::Color::WHITE) - 4.54).abs() < 0.02);
    }

    /// Con l'opzione attiva ogni tema incorporato passa AA su testo,
    /// numeri di riga e tutti i token; i colori già buoni non cambiano.
    #[test]
    fn every_builtin_theme_reaches_wcag_aa_when_enforced() {
        for name in theme_names() {
            let def = theme_named(&name).unwrap();
            let base = if def.dark {
                Palette::default()
            } else {
                Palette::light()
            };
            let original = apply_to_palette(&def, &base);
            let mut palette = original;
            enforce_palette_contrast(&mut palette);
            let check = |what: &str, fg: iced::Color, bg: iced::Color| {
                let ratio = contrast_ratio(fg, bg);
                assert!(ratio >= WCAG_AA - 0.01, "{name}: {what} a {ratio:.2}:1");
            };
            check("testo", palette.text, palette.background);
            check(
                "numeri di riga",
                palette.gutter_text,
                palette.gutter_background,
            );
            for class in ALL_CLASSES {
                let back = palette
                    .syntax
                    .background(class)
                    .unwrap_or(palette.background);
                check(class.theme_key(), palette.syntax.color(class), back);
                if contrast_ratio(original.syntax.color(class), back) >= WCAG_AA {
                    assert_eq!(palette.syntax.color(class), original.syntax.color(class));
                }
            }
        }
    }

    #[test]
    fn token_background_never_repaints_the_editor_background() {
        for name in theme_names() {
            let def = theme_named(&name).unwrap();
            let palette = apply_to_palette(&def, &Palette::default());
            for class in ALL_CLASSES {
                assert_ne!(
                    palette.syntax.background(class),
                    Some(palette.background),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn builtin_themes_load_with_dark_and_light() {
        let names = theme_names();
        assert!(names.len() >= 17, "{names:?}");
        assert_eq!(is_dark_name("Dark"), Some(true));
        assert_eq!(is_dark_name("Light"), Some(false));
        assert_eq!(is_dark_name("Solarized Dark"), Some(true));
        let dark = theme_named("Dark").unwrap();
        assert_eq!(
            dark.ui.get("editor_bg").map(String::as_str),
            Some("#1e1e1e")
        );
        assert_eq!(parse_hex_color("#308CC6"), Some((0x30, 0x8c, 0xc6)));
        assert_eq!(parse_hex_color("#abc"), Some((0xaa, 0xbb, 0xcc)));
    }

    #[test]
    fn parse_token_con_bg_e_stili_e_token_stringa() {
        let value = serde_json::json!({
            "meta": { "name": "Imported", "dark": true },
            "ui": {},
            "tokens": {
                "comment": {
                    "fg": "#112233",
                    "bg": "#445566",
                    "bold": true,
                    "italic": "true"
                },
                "keyword": "#aabbcc",
                "string": { "fg": "#010203", "italic": true },
                "number": { "fg": "#040506" }
            }
        });
        let def = parse_def("Imported", &value).expect("tema valido");
        assert_eq!(
            def.tokens.get("comment").map(String::as_str),
            Some("#112233")
        );
        assert_eq!(
            def.tokens.get("keyword").map(String::as_str),
            Some("#aabbcc")
        );
        assert_eq!(
            def.token_bg.get("comment").map(String::as_str),
            Some("#445566")
        );
        assert!(!def.token_bg.contains_key("keyword"));
        assert_eq!(def.token_styles.get("comment"), Some(&(true, true)));
        assert_eq!(def.token_styles.get("string"), Some(&(false, true)));
        assert!(!def.token_styles.contains_key("number"));
        // Il JSON originale resta verbatim per round-trip export/import.
        assert_eq!(def.raw, value);
    }

    #[test]
    fn apply_to_palette_imposta_bg_e_stili_e_rispetta_le_chiavi_assenti() {
        use oxi_editor::HighlightClass;
        let value = serde_json::json!({
            "meta": { "name": "Imported", "dark": true },
            "ui": {},
            "tokens": {
                "comment": {
                    "fg": "#112233",
                    "bg": "#445566",
                    "bold": true,
                    "italic": "true"
                },
                "keyword": "#aabbcc",
                "string": { "fg": "#010203", "italic": true }
            }
        });
        let def = parse_def("Imported", &value).expect("tema valido");
        let base = Palette::default();
        let palette = apply_to_palette(&def, &base);
        let syntax = &palette.syntax;
        assert_eq!(
            syntax.color(HighlightClass::Comment),
            iced::Color::from_rgb8(0x11, 0x22, 0x33)
        );
        assert_eq!(
            syntax.background(HighlightClass::Comment),
            Some(iced::Color::from_rgb8(0x44, 0x55, 0x66))
        );
        assert!(syntax.bold(HighlightClass::Comment));
        assert!(syntax.italic(HighlightClass::Comment));
        // Stringa nuda: solo il primo piano.
        assert_eq!(
            syntax.color(HighlightClass::Keyword),
            iced::Color::from_rgb8(0xaa, 0xbb, 0xcc)
        );
        assert_eq!(syntax.background(HighlightClass::Keyword), None);
        assert!(!syntax.bold(HighlightClass::Keyword));
        assert!(!syntax.italic(HighlightClass::Keyword));
        // Solo italic dichiarato: bold resta spento, nessuno sfondo.
        assert!(syntax.italic(HighlightClass::String));
        assert!(!syntax.bold(HighlightClass::String));
        assert_eq!(syntax.background(HighlightClass::String), None);
        // Classe senza token nel tema: tutto invariato dalla base.
        assert_eq!(
            syntax.color(HighlightClass::Function),
            base.syntax.color(HighlightClass::Function)
        );
        assert_eq!(syntax.background(HighlightClass::Function), None);
        assert!(!syntax.bold(HighlightClass::Function));
        assert!(!syntax.italic(HighlightClass::Function));
    }

    #[test]
    fn markdown_emphasis_matches_upstream_in_every_theme() {
        use oxi_editor::HighlightClass;
        for name in theme_names() {
            let def = theme_named(&name).unwrap();
            let palette = apply_to_palette(&def, &Palette::default());
            let syntax = &palette.syntax;
            assert!(syntax.bold(HighlightClass::Bold), "{name}");
            assert!(syntax.italic(HighlightClass::Italic), "{name}");
            assert!(syntax.bold(HighlightClass::Heading), "{name}");
            // ** ha il colore della chiave «keyword», * quello di «string»
            // (se il tema le definisce: i temi utente creati da altri test
            // in parallelo possono averne solo alcune).
            if def.tokens.contains_key("keyword") {
                assert_eq!(
                    syntax.color(HighlightClass::Bold),
                    syntax.color(HighlightClass::Keyword),
                    "{name}"
                );
            }
            if def.tokens.contains_key("string") {
                assert_eq!(
                    syntax.color(HighlightClass::Italic),
                    syntax.color(HighlightClass::String),
                    "{name}"
                );
            }
        }
    }
}

#[cfg(test)]
mod panic_regression_themes {
    use super::{parse_def, parse_hex_color, theme_from_two_colors};

    #[test]
    fn non_ascii_hex_color_is_rejected_without_panicking() {
        assert_eq!(parse_hex_color("#aééa"), None);
        assert_eq!(parse_hex_color("#abc"), Some((0xaa, 0xbb, 0xcc)));
    }

    #[test]
    fn theme_from_two_colors_produces_a_valid_palette() {
        let json = theme_from_two_colors("Seeded", "#e8e8e8", "#141414").unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["meta"]["dark"], serde_json::json!(true));
        let def = parse_def("Seeded", &value).unwrap();
        assert_eq!(def.ui.get("editor_bg").map(String::as_str), Some("#141414"));
        assert_eq!(def.ui.get("editor_fg").map(String::as_str), Some("#e8e8e8"));
        assert!(def.tokens.contains_key("keyword"));
        let light = theme_from_two_colors("LightSeed", "#202020", "#f5f5f5").unwrap();
        assert!(light.contains("\"dark\": false"));
        assert!(theme_from_two_colors("Bad", "#zzz", "#000000").is_err());
        assert!(theme_from_two_colors("", "#ffffff", "#000000").is_err());
    }
}
