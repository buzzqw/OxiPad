//! Localizzazione dei menu OxiPad.
//!
//! Le traduzioni vengono dalle tabelle generate dai file i18n
//! upstream di NotePadPQ (`i18n_data.rs`): la chiave è l'etichetta
//! italiana così com'è nei builder di `menu.rs`. La passata sui
//! menu costruiti è per-frame ma solo lookup su hashmap cachate
//! per lingua; le voci senza traduzione restano in italiano.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::menu::{Entry, Menu};
use crate::settings::AppSettings;

fn tables() -> &'static Mutex<HashMap<String, &'static HashMap<&'static str, &'static str>>> {
    static TABLES: OnceLock<Mutex<HashMap<String, &'static HashMap<&'static str, &'static str>>>> =
        OnceLock::new();
    TABLES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn table_for(lang: &str) -> Option<&'static HashMap<&'static str, &'static str>> {
    let mut cache = tables().lock().unwrap();
    if let Some(map) = cache.get(lang) {
        return Some(map);
    }
    let table = crate::i18n_data::table(lang)?;
    let map: HashMap<&'static str, &'static str> = table.iter().copied().collect();
    let leaked: &'static HashMap<&'static str, &'static str> = Box::leak(Box::new(map));
    cache.insert(lang.to_string(), leaked);
    Some(leaked)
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
        _ => "Italiano",
    }
}

/// Lingua effettiva dei menu: impostazione esplicita, altrimenti
/// locale di sistema (`LC_ALL`/`LANG`), altrimenti italiano.
#[must_use]
pub fn effective_language(settings: &AppSettings) -> String {
    if let Some(lang) = settings.language() {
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
    if code == "it" || crate::i18n_data::table(&code).is_some() {
        code
    } else {
        "it".to_string()
    }
}

fn translate_entries(items: &mut [Entry], map: &HashMap<&str, &str>) {
    for entry in items {
        match entry {
            Entry::Item { label, .. } => {
                if let Some(translated) = map.get(label.as_str()) {
                    *label = (*translated).to_string();
                }
            }
            Entry::Sub { label, items } => {
                if let Some(translated) = map.get(label.as_str()) {
                    *label = (*translated).to_string();
                }
                translate_entries(items, map);
            }
            Entry::Note(text) => {
                if let Some(translated) = map.get(text.as_str()) {
                    *text = (*translated).to_string();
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
    let Some(map) = table_for(lang) else {
        return;
    };
    for menu in menus {
        if let Some(translated) = map.get(menu.title.as_str()) {
            menu.title = (*translated).to_string();
        }
        translate_entries(&mut menu.items, &map);
    }
}
