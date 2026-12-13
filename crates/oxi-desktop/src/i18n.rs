//! Localizzazione dei menu e tooltip OxiPad.
//!
//! Un file YAML per lingua in `assets/i18n/` (chiavi piatte stile
//! NotePadPQ + `oxipad.label.*`/`oxipad.tooltip.*`): i menu si
//! traducono per valore italiano tramite indice inverso sul file
//! italiano; i tooltip si traducono per chiave, con fallback
//! lingua → inglese → italiano. Le mappe sono parsate una volta
//! e cachate (`Arc`): nessun costo per frame oltre ai lookup.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;

use crate::menu::{Entry, Menu};
use crate::settings::AppSettings;

#[derive(Deserialize)]
struct LangFile {
    #[allow(dead_code)]
    language: String,
    #[allow(dead_code)]
    name: String,
    strings: HashMap<String, String>,
}

const YAML_IT: &str = include_str!("../../../assets/i18n/it.yaml");
const YAML_EN: &str = include_str!("../../../assets/i18n/en.yaml");
const YAML_DE: &str = include_str!("../../../assets/i18n/de.yaml");
const YAML_ES: &str = include_str!("../../../assets/i18n/es.yaml");
const YAML_FR: &str = include_str!("../../../assets/i18n/fr.yaml");
const YAML_PL: &str = include_str!("../../../assets/i18n/pl.yaml");
const YAML_RU: &str = include_str!("../../../assets/i18n/ru.yaml");
const YAML_ZH: &str = include_str!("../../../assets/i18n/zh.yaml");
const YAML_HI: &str = include_str!("../../../assets/i18n/hi.yaml");

fn yaml_for(lang: &str) -> Option<&'static str> {
    match lang {
        "it" => Some(YAML_IT),
        "en" => Some(YAML_EN),
        "de" => Some(YAML_DE),
        "es" => Some(YAML_ES),
        "fr" => Some(YAML_FR),
        "pl" => Some(YAML_PL),
        "ru" => Some(YAML_RU),
        "zh" => Some(YAML_ZH),
        "hi" => Some(YAML_HI),
        _ => None,
    }
}

/// Lingue con tabella disponibile.
#[must_use]
pub fn supported(lang: &str) -> bool {
    yaml_for(lang).is_some()
}

type StringMap = HashMap<String, String>;
type MapCache = HashMap<String, Arc<StringMap>>;

fn lang_cache() -> &'static Mutex<MapCache> {
    static CACHE: OnceLock<Mutex<MapCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lang_map(lang: &str) -> Option<Arc<StringMap>> {
    let mut cache = lang_cache().lock().unwrap();
    if let Some(map) = cache.get(lang) {
        return Some(map.clone());
    }
    let parsed: LangFile = serde_yaml::from_str(yaml_for(lang)?).ok()?;
    let arc = Arc::new(parsed.strings);
    cache.insert(lang.to_string(), arc.clone());
    Some(arc)
}

fn italian_map() -> Arc<StringMap> {
    lang_map("it").expect("tabella italiana incorporata")
}

/// Indice inverso italiano→chiave (solo valori univoci) per lingua,
/// costruito una volta dalla cache delle mappe.
fn label_cache() -> &'static Mutex<MapCache> {
    static CACHE: OnceLock<Mutex<MapCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn label_map(lang: &str) -> Option<Arc<StringMap>> {
    let mut cache = label_cache().lock().unwrap();
    if let Some(map) = cache.get(lang) {
        return Some(map.clone());
    }
    let target = lang_map(lang)?;
    let english = lang_map("en");
    let italian = italian_map();
    let mut by_value: HashMap<&str, Vec<&str>> = HashMap::new();
    for (key, value) in italian.iter() {
        by_value
            .entry(value.as_str())
            .or_default()
            .push(key.as_str());
    }
    let mut map = HashMap::new();
    for (italian_value, mut keys) in by_value {
        // Valori italiani su più chiavi (es. "Nuovo" in action.* e
        // button.*): se le traduzioni coincidono si usa quella, se
        // divergono si prende la prima chiave in ordine lessicale
        // (deterministico; di solito è la voce di menu).
        keys.sort_unstable();
        let mut chosen: Option<&String> = None;
        for key in &keys {
            if let Some(candidate) = target
                .get(*key)
                .or_else(|| english.as_ref().and_then(|en| en.get(*key)))
            {
                chosen = Some(candidate);
                break;
            }
        }
        if let Some(translated) = chosen {
            map.insert(italian_value.to_string(), translated.clone());
        }
    }
    let arc = Arc::new(map);
    cache.insert(lang.to_string(), arc.clone());
    Some(arc)
}

/// Nome visualizzato della lingua.
#[must_use]
pub fn language_display(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "de" => "Deutsch",
        "es" => "Español",
        "fr" => "Français",
        "pl" => "Polski",
        "ru" => "Русский",
        "zh" => "中文",
        "hi" => "हिन्दी",
        _ => "Italiano",
    }
}

/// Lingua effettiva dei menu: impostazione esplicita, altrimenti
/// locale di sistema (`LC_ALL`/`LANG`), altrimenti italiano.
#[must_use]
pub fn effective_language(settings: &AppSettings) -> String {
    if let Some(lang) = settings.language()
        && supported(&lang)
    {
        return lang;
    }
    let env = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let code = env
        .split(['.', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if supported(&code) {
        code
    } else {
        "it".to_string()
    }
}

/// Traduce una chiave i18n con fallback lingua → inglese → italiano.
#[must_use]
pub fn translate_key(lang: &str, key: &str) -> String {
    if let Some(map) = lang_map(lang)
        && let Some(value) = map.get(key)
    {
        return value.clone();
    }
    if lang != "en"
        && let Some(map) = lang_map("en")
        && let Some(value) = map.get(key)
    {
        return value.clone();
    }
    italian_map()
        .get(key)
        .cloned()
        .unwrap_or_else(|| key.to_string())
}

/// Traduce un'etichetta; un prefisso decorativo (emoji come «🖊  » o
/// «⚡ » di upstream) resta e si traduce il resto.
fn translate_label(label: &mut String, map: &HashMap<String, String>) {
    if let Some(translated) = map.get(label.as_str()) {
        label.clone_from(translated);
        return;
    }
    let rest = label.trim_start_matches(|c: char| !c.is_ascii() && !c.is_alphanumeric());
    let body = rest.trim_start();
    if body.len() < label.len()
        && let Some(translated) = map.get(body)
    {
        let prefix = &label[..label.len() - body.len()];
        *label = format!("{prefix}{translated}");
    }
}

fn translate_entries(items: &mut [Entry], map: &HashMap<String, String>) {
    for entry in items {
        match entry {
            Entry::Item { label, .. } => translate_label(label, map),
            Entry::Sub { label, items } => {
                translate_label(label, map);
                translate_entries(items, map);
            }
            Entry::Note(text) => {
                if let Some(translated) = map.get(text.as_str()) {
                    *text = translated.clone();
                }
            }
            Entry::Sep => {}
        }
    }
}

/// Applica la traduzione `lang` a titoli ed etichette dei menu.
/// `it` è identità (nessun lavoro).
pub fn translate_menus(menus: &mut [Menu], lang: &str) {
    if lang == "it" {
        return;
    }
    let Some(map) = label_map(lang) else {
        return;
    };
    for menu in menus {
        if let Some(translated) = map.get(menu.title.as_str()) {
            menu.title.clone_from(translated);
        }
        translate_entries(&mut menu.items, &map);
    }
}

/// Tooltip descrittivo di un'azione nella lingua attiva, se previsto.
#[must_use]
pub fn tooltip_for_action(lang: &str, action: &crate::menu::Action) -> Option<String> {
    let key = action.tooltip_key()?;
    Some(translate_key(lang, key))
}

/// Tooltip di una voce di sottomenu, se previsto.
#[must_use]
pub fn tooltip_for_submenu(lang: &str, label: &str) -> Option<String> {
    let key = crate::menu::submenu_tooltip_key(label)?;
    Some(translate_key(lang, key))
}

/// Tooltip del titolo di un menu principale, se previsto.
#[must_use]
pub fn tooltip_for_title(lang: &str, title: &str) -> Option<String> {
    let key = crate::menu::menu_tooltip_key(title)?;
    Some(translate_key(lang, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorative_prefix_is_kept_and_the_rest_translated() {
        let map: HashMap<String, String> =
            [("Multi-cursore".to_string(), "Multi-cursor".to_string())].into();
        let mut label = "🖊  Multi-cursore".to_string();
        translate_label(&mut label, &map);
        assert_eq!(label, "🖊  Multi-cursor");
        // LaTeX e simboli ASCII non sono prefissi decorativi.
        let mut latex = "\\section{}".to_string();
        translate_label(&mut latex, &map);
        assert_eq!(latex, "\\section{}");
        let english = label_map("en").expect("tabella inglese");
        let mut menu = "🖊  Multi-cursore".to_string();
        translate_label(&mut menu, &english);
        assert_eq!(menu, "🖊  Multi-cursor");
    }
}
