//! Localizzazione dei menu e tooltip OxiPad.
//!
//! Un file YAML per lingua in `assets/i18n/` (chiavi piatte stile
//! upstream + `oxipad.label.*`/`oxipad.tooltip.*`): i menu si
//! traducono per valore italiano tramite indice inverso sul file
//! italiano; i tooltip si traducono per chiave, con fallback
//! lingua → inglese → italiano. Le mappe sono parsate una volta
//! e cachate (`Arc`): nessun costo per frame oltre ai lookup.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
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

const YAML_UI_EN: &str = include_str!("../../../assets/i18n/ui.en.yaml");
const YAML_UI_DE: &str = include_str!("../../../assets/i18n/ui.de.yaml");
const YAML_UI_ES: &str = include_str!("../../../assets/i18n/ui.es.yaml");
const YAML_UI_FR: &str = include_str!("../../../assets/i18n/ui.fr.yaml");
const YAML_UI_PL: &str = include_str!("../../../assets/i18n/ui.pl.yaml");
const YAML_UI_RU: &str = include_str!("../../../assets/i18n/ui.ru.yaml");
const YAML_UI_ZH: &str = include_str!("../../../assets/i18n/ui.zh.yaml");
const YAML_UI_HI: &str = include_str!("../../../assets/i18n/ui.hi.yaml");
/// Visualizzazione italiana delle etichette sorgente rimaste in inglese
/// (non è una tabella di traduzione: le chiavi non sono testi italiani).
const YAML_UI_IT: &str = include_str!("../../../assets/i18n/ui.it.yaml");

fn italian_display() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| ui_pairs(Some(YAML_UI_IT)).into_iter().collect())
}

/// Tabelle dell'interfaccia OxiPad (testo italiano → traduzione).
const UI_TABLES: [(&str, &str); 8] = [
    ("en", YAML_UI_EN),
    ("de", YAML_UI_DE),
    ("es", YAML_UI_ES),
    ("fr", YAML_UI_FR),
    ("pl", YAML_UI_PL),
    // Tabelle complete al pari delle altre (regola: ogni chiave di
    // ui.en.yaml deve esistere in tutte le lingue).
    ("ru", YAML_UI_RU),
    ("zh", YAML_UI_ZH),
    ("hi", YAML_UI_HI),
];

/// Tabella dell'interfaccia OxiPad della lingua, se ne ha una propria.
fn ui_yaml_for(lang: &str) -> Option<&'static str> {
    UI_TABLES
        .iter()
        .find(|(code, _)| *code == lang)
        .map(|(_, yaml)| *yaml)
}

fn ui_pairs(yaml: Option<&str>) -> Vec<(String, String)> {
    yaml.and_then(|yaml| serde_yaml::from_str::<UiFile>(yaml).ok())
        .map(|file| file.strings.into_iter().collect())
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct UiFile {
    #[cfg_attr(not(test), allow(dead_code))]
    language: String,
    strings: HashMap<String, String>,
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
    let mut cache = lang_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
    let mut cache = label_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
        if italian_value.trim().is_empty() {
            continue;
        }
        // Valori italiani su più chiavi (es. "Nuovo" in action.* e
        // button.*): prima le chiavi di menu e azione, poi le altre in
        // ordine lessicale (deterministico); vince la prima tradotta
        // davvero, e solo in mancanza una rimasta in inglese.
        keys.sort_unstable_by_key(|key| {
            (
                !(key.starts_with("menu.") || key.starts_with("action.")),
                *key,
            )
        });
        let mut chosen: Option<&String> = None;
        let mut fallback: Option<&String> = None;
        for key in &keys {
            let english_value = english.as_ref().and_then(|en| en.get(*key));
            let Some(candidate) = target.get(*key).or(english_value) else {
                continue;
            };
            if lang == "en" || english_value != Some(candidate) {
                chosen = Some(candidate);
                break;
            }
            fallback.get_or_insert(candidate);
        }
        let chosen = chosen.or(fallback);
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
    // Nei test la lingua di sistema non conta: i controlli sui testi
    // restano gli stessi su ogni macchina.
    if cfg!(test) {
        return "it".to_string();
    }
    // Una variabile vuota conta come assente (POSIX): `LC_ALL=` non
    // deve nascondere `LANG`.
    let env = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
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

// ---------------------------------------------------------------
// Traduzione dell'interfaccia (ADR 0019)
// ---------------------------------------------------------------

/// Un pezzo di un modello: testo fisso o segnaposto (`{}`, `{nome}`,
/// `{:.1}`, `{nome:?}`). I segnaposto senza nome sono numerati in
/// ordine di comparsa.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Lit(String),
    Hole(String),
}

fn parse_template(source: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut positional = 0usize;
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                literal.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                literal.push('}');
            }
            '{' => {
                let mut inner = String::new();
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                    inner.push(d);
                }
                let name = inner.split(':').next().unwrap_or_default();
                let name = if name.is_empty() {
                    positional += 1;
                    format!("#{}", positional - 1)
                } else {
                    name.to_string()
                };
                if !literal.is_empty() {
                    pieces.push(Piece::Lit(std::mem::take(&mut literal)));
                }
                pieces.push(Piece::Hole(name));
            }
            _ => literal.push(c),
        }
    }
    if !literal.is_empty() {
        pieces.push(Piece::Lit(literal));
    }
    pieces
}

/// Messaggio formattato traducibile: sorgente italiana e traduzione
/// divise in pezzi.
struct Template {
    source: Vec<Piece>,
    target: Vec<Piece>,
}

impl Template {
    /// Utile solo se il testo fisso dice qualcosa (almeno tre lettere)
    /// e se due segnaposto non sono attaccati: «{}{}» non si può
    /// dividere senza ambiguità.
    fn new(source: &str, target: &str) -> Option<Self> {
        let source = parse_template(source);
        let letters: usize = source
            .iter()
            .map(|piece| match piece {
                Piece::Lit(text) => text.chars().filter(|c| c.is_alphabetic()).count(),
                Piece::Hole(_) => 0,
            })
            .sum();
        let adjacent = source
            .windows(2)
            .any(|pair| matches!(pair, [Piece::Hole(_), Piece::Hole(_)]));
        if letters < 3 || adjacent || !source.iter().any(|p| matches!(p, Piece::Hole(_))) {
            return None;
        }
        Some(Self {
            source,
            target: parse_template(target),
        })
    }

    /// Valori dei segnaposto se `text` è un'istanza del modello.
    fn captures<'t>(&self, text: &'t str) -> Option<Vec<(&str, &'t str)>> {
        let mut rest = text;
        let mut values = Vec::new();
        let mut open: Option<&str> = None;
        let count = self.source.len();
        for (index, piece) in self.source.iter().enumerate() {
            match piece {
                Piece::Lit(literal) => {
                    if let Some(name) = open.take() {
                        // L'ultimo testo fisso chiude la stringa; gli
                        // altri si cercano alla prima occorrenza.
                        let at = if index + 1 == count {
                            rest.strip_suffix(literal.as_str()).map(str::len)?
                        } else {
                            rest.find(literal.as_str())?
                        };
                        values.push((name, &rest[..at]));
                        rest = &rest[at + literal.len()..];
                    } else {
                        rest = rest.strip_prefix(literal.as_str())?;
                    }
                }
                Piece::Hole(name) => open = Some(name.as_str()),
            }
        }
        if let Some(name) = open {
            values.push((name, rest));
            rest = "";
        }
        rest.is_empty().then_some(values)
    }

    /// Compone la traduzione; `inner` traduce i valori, che possono
    /// essere a loro volta messaggi («6 caratteri» dentro «selezione:»).
    fn render(&self, values: &[(&str, &str)], inner: &dyn Fn(&str) -> Option<String>) -> String {
        let mut out = String::new();
        for piece in &self.target {
            match piece {
                Piece::Lit(text) => out.push_str(text),
                Piece::Hole(name) => {
                    if let Some((_, value)) = values.iter().find(|(n, _)| n == name) {
                        match inner(value) {
                            Some(translated) => out.push_str(&translated),
                            None => out.push_str(value),
                        }
                    }
                }
            }
        }
        out
    }
}

/// Tabelle pronte di una lingua: testi esatti e modelli indicizzati
/// per il primo carattere del testo fisso iniziale.
struct UiLang {
    exact: HashMap<&'static str, &'static str>,
    templates: Vec<Template>,
    by_first: HashMap<char, Vec<usize>>,
    leading_hole: Vec<usize>,
}

impl UiLang {
    fn build(lang: &str) -> Self {
        let mut pairs: Vec<(String, String)> = Vec::new();
        // 1. Le traduzioni upstream della lingua, per valore italiano.
        //    Per l'interfaccia vincono le chiavi di pulsanti e dialoghi:
        //    «Annulla» di un dialogo è «Cancel», non l'«Undo» del menu.
        //    In inglese la tabella OxiPad viene prima (corregge le voci
        //    ambigue); nelle altre lingue è la riserva.
        //    Poi la tabella OxiPad della lingua e, per i testi che
        //    mancano ancora (lingue senza tabella propria), l'inglese.
        if lang == "it" {
            pairs.extend(ui_pairs(Some(YAML_UI_IT)));
            return Self::from_pairs(pairs);
        }
        let upstream = interface_pairs(lang);
        let own = ui_pairs(ui_yaml_for(lang));
        let sources = if lang == "en" {
            vec![own, upstream]
        } else {
            // Ordine: traduzioni vere di upstream, tabella OxiPad della
            // lingua, tabella OxiPad inglese e solo per ultime le voci che
            // upstream ha lasciato in inglese (uguali alla tabella inglese).
            let english_upstream = interface_pairs("en");
            let english: HashMap<&str, &str> = english_upstream
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            let (translated, untranslated): (Vec<_>, Vec<_>) = upstream
                .into_iter()
                .partition(|(k, v)| english.get(k.as_str()) != Some(&v.as_str()));
            vec![translated, own, ui_pairs(Some(YAML_UI_EN)), untranslated]
        };
        let mut known: HashSet<String> = HashSet::new();
        for source in sources {
            for (k, v) in source {
                if known.insert(k.clone()) {
                    pairs.push((k, v));
                }
            }
        }
        Self::from_pairs(pairs)
    }

    fn from_pairs(pairs: Vec<(String, String)>) -> Self {
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for (source, target) in pairs {
            if source == target {
                continue;
            }
            if source.contains('{')
                && let Some(template) = Template::new(&source, &target)
            {
                templates.push(template);
            }
            // Le chiavi restano anche esatte: un modello usato senza
            // `format!` si mostra così com'è.
            let source: &'static str = Box::leak(source.into_boxed_str());
            let target: &'static str = Box::leak(target.into_boxed_str());
            exact.insert(source, target);
        }
        // I modelli più specifici (più testo fisso) prima.
        templates.sort_by_key(|t: &Template| {
            std::cmp::Reverse(
                t.source
                    .iter()
                    .map(|p| match p {
                        Piece::Lit(text) => text.len(),
                        Piece::Hole(_) => 0,
                    })
                    .sum::<usize>(),
            )
        });
        let mut by_first: HashMap<char, Vec<usize>> = HashMap::new();
        let mut leading_hole = Vec::new();
        for (index, template) in templates.iter().enumerate() {
            match template.source.first() {
                Some(Piece::Lit(text)) => by_first
                    .entry(text.chars().next().unwrap_or_default())
                    .or_default()
                    .push(index),
                _ => leading_hole.push(index),
            }
        }
        Self {
            exact,
            templates,
            by_first,
            leading_hole,
        }
    }

    fn translate(&self, text: &str) -> Option<Cow<'static, str>> {
        self.translate_at(text, 0)
    }

    fn translate_at(&self, text: &str, depth: usize) -> Option<Cow<'static, str>> {
        if let Some(found) = self.exact.get(text) {
            return Some(Cow::Borrowed(found));
        }
        let first = text.chars().next()?;
        let candidates = self
            .by_first
            .get(&first)
            .into_iter()
            .flatten()
            .chain(&self.leading_hole);
        for &index in candidates {
            let template = &self.templates[index];
            if let Some(values) = template.captures(text) {
                let inner = |value: &str| {
                    (depth == 0)
                        .then(|| self.translate_at(value, depth + 1))
                        .flatten()
                        .map(Cow::into_owned)
                };
                return Some(Cow::Owned(template.render(&values, &inner)));
            }
        }
        None
    }
}

/// Coppie italiano → lingua da upstream per l'interfaccia. Un valore
/// italiano su più chiavi prende la chiave della famiglia più adatta a
/// un testo mostrato fuori dai menu; le «&&» di Qt tornano «&».
fn interface_pairs(lang: &str) -> Vec<(String, String)> {
    fn rank(key: &str) -> u8 {
        const ORDER: [&str; 6] = ["button.", "dialog.", "label.", "msg.", "pref.", "tooltip."];
        ORDER
            .iter()
            .position(|prefix| key.starts_with(prefix))
            .map_or(
                if key.starts_with("action.") || key.starts_with("menu.") {
                    8
                } else {
                    7
                },
                |i| u8::try_from(i).unwrap_or(7),
            )
    }
    let (Some(target), english) = (lang_map(lang), lang_map("en")) else {
        return Vec::new();
    };
    // A parità di testo italiano vince la chiave tradotta davvero: una
    // voce rimasta in inglese nella tabella di destinazione cede il posto
    // a un'altra chiave con lo stesso testo che upstream ha tradotto.
    let mut best: HashMap<&str, ((bool, u8), &str)> = HashMap::new();
    let italian = italian_map();
    for (key, value) in italian.iter() {
        if value.trim().is_empty() {
            continue;
        }
        let english_value = english.as_ref().and_then(|en| en.get(key));
        let Some(translated) = target.get(key).or(english_value) else {
            continue;
        };
        let untranslated = lang != "en" && english_value == Some(translated);
        let candidate = ((untranslated, rank(key)), translated.as_str());
        best.entry(value.as_str())
            .and_modify(|current| {
                if candidate.0 < current.0 {
                    *current = candidate;
                }
            })
            .or_insert(candidate);
    }
    best.into_iter()
        .map(|(source, (_, translated))| (source.to_string(), translated.replace("&&", "&")))
        .collect()
}

fn ui_cache() -> &'static Mutex<HashMap<String, Arc<UiLang>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<UiLang>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

thread_local! {
    /// Lingua dell'interfaccia del thread che disegna (`None` =
    /// italiano, nessun lavoro). Per thread: i test in parallelo non si
    /// disturbano.
    static CURRENT: std::cell::RefCell<(String, Option<Arc<UiLang>>)> =
        std::cell::RefCell::new(("it".to_string(), None));
    /// Esiti dei modelli (e dei testi senza traduzione) già calcolati:
    /// la vista ridisegna gli stessi testi a ogni messaggio. Limitata,
    /// si svuota quando cresce troppo (contatori, percentuali…).
    static MEMO: std::cell::RefCell<HashMap<String, Option<String>>> =
        std::cell::RefCell::new(HashMap::new());
}

const MEMO_MAX: usize = 2048;

/// Imposta la lingua dell'interfaccia; costa un confronto se non
/// cambia.
pub fn set_language(lang: &str) {
    CURRENT.with(|current| {
        let mut current = current.borrow_mut();
        if current.0 == lang {
            return;
        }
        // Anche l'italiano ha una tabella (minima): le poche etichette
        // sorgente rimaste in inglese (`ui.it.yaml`).
        let tables = supported(lang).then(|| {
            ui_cache()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .entry(lang.to_string())
                .or_insert_with(|| Arc::new(UiLang::build(lang)))
                .clone()
        });
        *current = (lang.to_string(), tables);
        MEMO.with(|memo| memo.borrow_mut().clear());
    });
}

/// Traduce un testo dell'interfaccia scritto in italiano. I testi
/// lunghi o su più righe oltre i 400 caratteri (contenuti, non
/// etichette) e quelli senza traduzione restano come sono.
#[must_use]
pub fn tr<'a>(text: impl Into<Cow<'a, str>>) -> Cow<'a, str> {
    let text = text.into();
    // Vuoti e spazi non si traducono: un valore italiano vuoto in una
    // tabella tradurrebbe ogni colonna vuota (scorciatoie, stato).
    if text.len() > 400 || text.trim().is_empty() {
        return text;
    }
    CURRENT.with(|current| {
        let current = current.borrow();
        let Some(tables) = current.1.as_ref() else {
            return text;
        };
        if let Some(found) = tables.exact.get(text.as_ref()) {
            return Cow::Borrowed(*found);
        }
        // Tabella senza modelli (italiano): niente memo né ricerca.
        if tables.templates.is_empty() {
            return text;
        }
        MEMO.with(|memo| {
            if let Some(known) = memo.borrow().get(text.as_ref()) {
                return match known {
                    Some(translated) => Cow::Owned(translated.clone()),
                    None => text,
                };
            }
            let result = tables.translate(&text).map(Cow::into_owned);
            let mut memo = memo.borrow_mut();
            if memo.len() >= MEMO_MAX {
                memo.clear();
            }
            memo.insert(text.to_string(), result.clone());
            match result {
                Some(translated) => Cow::Owned(translated),
                None => text,
            }
        })
    })
}

/// Voce di `pick_list` con l'etichetta tradotta: per i tipi dei crate
/// di libreria, il cui `Display` è in italiano ma che non dipendono da
/// questo modulo (ADR 0019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tr<T>(pub T);

impl<T: std::fmt::Display> std::fmt::Display for Tr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&tr(self.0.to_string()))
    }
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

/// Etichetta inglese (la lingua del manuale) di un'etichetta di menu
/// mostrata nella lingua `lang`. Passa dal testo italiano sorgente
/// tramite gli indici inversi; se non la conosce la lascia com'è.
#[must_use]
pub fn english_label(lang: &str, label: &str) -> String {
    let Some(english) = label_map("en") else {
        return label.to_string();
    };
    if lang == "en" {
        return label.to_string();
    }
    if let Some(translated) = english.get(label) {
        return translated.clone();
    }
    if lang != "it"
        && let Some(local) = label_map(lang)
    {
        let mut keys: Vec<&str> = local
            .iter()
            .filter(|(_, value)| value.as_str() == label)
            .map(|(key, _)| key.as_str())
            .collect();
        keys.sort_unstable();
        for key in keys {
            if let Some(translated) = english.get(key) {
                return translated.clone();
            }
        }
    }
    label.to_string()
}

/// Coppie (valore localizzato, valore inglese) delle tabelle i18n per
/// tutte le lingue supportate: servono a tradurre verso l'inglese i
/// termini cercati con F1 in qualunque lingua dell'interfaccia.
fn localized_english_pairs() -> &'static [(String, String)] {
    static PAIRS: OnceLock<Vec<(String, String)>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        let Some(english) = lang_map("en") else {
            return Vec::new();
        };
        let Some(italian) = lang_map("it") else {
            return Vec::new();
        };
        let mut pairs = Vec::new();
        for lang in ["it", "de", "es", "fr", "pl", "ru", "zh", "hi"] {
            let Some(map) = lang_map(lang) else {
                continue;
            };
            for key in italian.keys() {
                let Some(localized) = map.get(key) else {
                    continue;
                };
                let Some(english_value) = english.get(key) else {
                    continue;
                };
                let localized = localized.trim();
                let english_value = english_value.trim();
                if localized.is_empty()
                    || english_value.is_empty()
                    || localized.eq_ignore_ascii_case(english_value)
                {
                    continue;
                }
                pairs.push((localized.to_string(), english_value.to_string()));
            }
        }
        pairs
    })
}

fn push_variant(out: &mut Vec<String>, query: &str, value: &str) {
    let value = value.trim();
    if !value.is_empty()
        && !value.eq_ignore_ascii_case(query)
        && !out.iter().any(|existing| existing == value)
    {
        out.push(value.to_string());
    }
}

/// Traduzioni inglesi plausibili di un termine dell'interfaccia in una
/// qualunque lingua supportata: prima il match esatto, poi l'inizio di
/// parola (es. «Tipografia» → «Smart typography»). Le query già inglesi
/// restano invariate quando il manuale le trova direttamente; qui si
/// restituiscono solo i candidati alternativi.
pub(crate) fn english_variants(text: &str) -> Vec<String> {
    let query = text.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let lower = query.to_lowercase();
    let mut exact = Vec::new();
    let mut partial: Vec<(usize, String, String)> = Vec::new();
    for (localized, translated) in localized_english_pairs() {
        let loc_lower = localized.to_lowercase();
        if loc_lower == lower {
            if !translated.eq_ignore_ascii_case(query) {
                exact.push(translated.clone());
            }
            continue;
        }
        if lower.chars().count() < 3 {
            continue;
        }
        let words: Vec<&str> = loc_lower
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        if words.contains(&lower.as_str()) {
            partial.push((0, localized.clone(), translated.clone()));
        } else if words.iter().any(|word| word.starts_with(&lower)) {
            partial.push((
                1 + localized.chars().count(),
                localized.clone(),
                translated.clone(),
            ));
        }
    }
    partial.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<String> = Vec::new();
    for value in &exact {
        push_variant(&mut out, query, value);
        if out.len() >= 4 {
            break;
        }
    }
    if out.len() < 4 {
        for (_, _, value) in &partial {
            push_variant(&mut out, query, value);
            if out.len() >= 4 {
                break;
            }
        }
    }
    out.truncate(4);
    out
}

/// Applica la traduzione `lang` a titoli ed etichette dei menu.
/// `it` è identità (nessun lavoro).
pub fn translate_menus(menus: &mut [Menu], lang: &str) {
    if lang == "it" {
        let map = italian_display();
        for menu in menus {
            if let Some(translated) = map.get(menu.title.as_str()) {
                menu.title.clone_from(translated);
            }
            translate_entries(&mut menu.items, map);
        }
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

    /// ADR 0019: l'italiano non costa nulla e resta identico; in
    /// inglese passano sia i testi fissi sia i messaggi formattati; il
    /// tedesco usa le chiavi di upstream e ripiega sull'inglese.
    #[test]
    fn menu_titles_prefer_translated_keys() {
        // «Testo» ha più chiavi upstream: la prima in ordine lessicale è
        // rimasta in inglese nel francese, la voce di menu no.
        let map = label_map("fr").unwrap();
        assert_eq!(map.get("Testo").map(String::as_str), Some("Texte"));
        let map = label_map("en").unwrap();
        assert_eq!(map.get("Testo").map(String::as_str), Some("Text"));
    }

    #[test]
    fn interface_texts_follow_the_language() {
        set_language("it");
        assert_eq!(tr("Nessun documento aperto"), "Nessun documento aperto");
        set_language("en");
        assert_eq!(tr("Nessun documento aperto"), "No document open");
        assert_eq!(
            tr("PDF non trovato per tesi.tex"),
            "PDF not found for tesi.tex"
        );
        assert_eq!(tr("Pagina 3 di 12"), "Page 3 of 12");
        assert_eq!(tr("Riga 4, Col 7"), "Line 4, Col 7");
        assert_eq!(
            tr("Testo copiato negli appunti (42 caratteri)"),
            "Text copied to the clipboard (42 characters)"
        );
        assert_eq!(tr("Annulla"), "Cancel", "nei dialoghi è «Cancel»");
        // Le tendine dei tipi di libreria passano da `Tr`.
        assert_eq!(Tr(oxi_rest::Auth::None).to_string(), "None");
        assert_eq!(Tr(oxi_rest::Body::Text).to_string(), "Free text");
        // Le colonne vuote (scorciatoie, stato) restano vuote.
        assert_eq!(tr(""), "");
        assert_eq!(tr("  "), "  ");
        assert_eq!(
            tr("(selezione: 6 caratteri, 2 righe)"),
            "(selection: 6 characters, 2 lines)"
        );
        // Testo dell'utente: resta com'è.
        assert_eq!(tr("capitolo 3 della tesi"), "capitolo 3 della tesi");
        set_language("de");
        let save = tr("Salva tutto");
        assert_ne!(save, "Salva tutto");
        assert_ne!(save, "Save all", "il tedesco di upstream viene prima");
        // Testi solo di OxiPad: dalla tabella della lingua, non più inglesi.
        assert_eq!(tr("Nessun documento aperto"), "Kein Dokument geöffnet");
        assert_eq!(tr("Pagina 3 di 12"), "Seite 3 von 12");
        assert_eq!(
            tr("Annulla"),
            "Abbrechen",
            "nei dialoghi non è «Rückgängig»"
        );
        // Voce che il tedesco di upstream lasciava in inglese.
        assert_eq!(tr("Statistiche colonna"), "Spaltenstatistik");
        set_language("es");
        assert_eq!(tr("Nessun documento aperto"), "Ningún documento abierto");
        assert_eq!(tr("Riga 4, Col 7"), "Línea 4, Col 7");
        set_language("fr");
        // Upstream francese non ha la chiave; un'altra con lo stesso
        // testo italiano è tradotta solo in alcune voci.
        assert_eq!(
            tr("Aggiorna risultati automaticamente"),
            "Actualiser les résultats automatiquement"
        );
        assert_eq!(tr("A capo automatico"), "Retour à la ligne automatique");
        assert_eq!(tr("Nessun documento aperto"), "Aucun document ouvert");
        assert_eq!(
            tr("(selezione: 6 caratteri, 2 righe)"),
            "(sélection : 6 caractères, 2 lignes)"
        );
        set_language("pl");
        assert_eq!(tr("Nessun documento aperto"), "Brak otwartego dokumentu");
        // Russo, cinese e hindi hanno ora tabelle complete.
        set_language("ru");
        assert_eq!(tr("Pagina 3 di 12"), "Страница 3 из 12");
        set_language("zh");
        assert_eq!(tr("Nessun documento aperto"), "没有打开的文档");
        set_language("hi");
        assert_eq!(tr("Nessun documento aperto"), "कोई दस्तावेज़ खुला नहीं");
        set_language("it");
        assert_eq!(tr("Pagina 3 di 12"), "Pagina 3 di 12");
    }

    /// Costo per testo disegnato: una vista ha qualche centinaio di
    /// testi, quindi anche il caso peggiore (modello o nessuna
    /// corrispondenza) deve stare ben sotto il microsecondo per voce.
    #[test]
    fn translation_is_cheap() {
        set_language("en");
        let samples = [
            "Nessun documento aperto",
            "Pagina 3 di 12",
            "(selezione: 6 caratteri, 2 righe)",
            "capitolo 3 della tesi",
            "main.rs",
        ];
        let _ = tr(samples[0]);
        let start = std::time::Instant::now();
        let mut total = 0usize;
        for _ in 0..2_000 {
            for sample in samples {
                total += tr(sample).len();
            }
        }
        let elapsed = start.elapsed();
        eprintln!("10000 traduzioni: {elapsed:?} ({total} byte)");
        set_language("it");
        assert!(elapsed.as_millis() < 20, "{elapsed:?}");
    }

    /// Nessuna tabella ha valori vuoti: un italiano vuoto tradurrebbe
    /// ogni testo vuoto, una traduzione vuota cancellerebbe l'etichetta.
    #[test]
    fn no_table_has_empty_values() {
        for lang in ["it", "en", "de", "es", "fr", "pl", "ru", "zh", "hi"] {
            let map = lang_map(lang).expect("tabella");
            let empty: Vec<&String> = map
                .iter()
                .filter(|(_, value)| value.trim().is_empty())
                .map(|(key, _)| key)
                .collect();
            assert!(empty.is_empty(), "{lang}: {empty:?}");
        }
        for (lang, yaml) in UI_TABLES {
            let ui: UiFile = serde_yaml::from_str(yaml).expect("ui.*.yaml");
            assert_eq!(ui.language, lang);
            assert!(
                ui.strings
                    .iter()
                    .all(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty()),
                "{lang}"
            );
        }
    }

    /// Ogni voce della tabella conserva i segnaposto e tutte le tabelle
    /// delle lingue sono complete: stesse chiavi non vuote di ui.en.yaml.
    #[test]
    fn ui_table_keeps_every_placeholder() {
        let english: UiFile = serde_yaml::from_str(YAML_UI_EN).expect("ui.en.yaml");
        for (lang, yaml) in UI_TABLES {
            let file: UiFile = serde_yaml::from_str(yaml).expect("ui.*.yaml");
            assert!(file.strings.len() > 1500, "{lang}: {}", file.strings.len());
            let missing: Vec<&String> = english
                .strings
                .keys()
                .filter(|key| !file.strings.contains_key(*key))
                .collect();
            assert!(missing.is_empty(), "{lang}: mancano {missing:?}");
            let extra: Vec<&String> = file
                .strings
                .keys()
                .filter(|key| !english.strings.contains_key(*key))
                .collect();
            assert!(extra.is_empty(), "{lang}: chiavi orfane {extra:?}");
            check_placeholders(lang, &file);
        }
    }

    fn check_placeholders(lang: &str, file: &UiFile) {
        for (source, target) in &file.strings {
            let holes = |text: &str| {
                let mut names: Vec<String> = parse_template(text)
                    .into_iter()
                    .filter_map(|piece| match piece {
                        Piece::Hole(name) => Some(name),
                        Piece::Lit(_) => None,
                    })
                    .collect();
                names.sort();
                names
            };
            assert_eq!(
                holes(source),
                holes(target),
                "{lang}: {source:?} → {target:?}"
            );
        }
    }

    #[test]
    fn templates_split_on_their_literals() {
        let template = Template::new("{} «{}»  ({} occorrenze in {} file)", "x").expect("ok");
        let values = template
            .captures("Trova «a b»  (3 occorrenze in 2 file)")
            .expect("match");
        assert_eq!(
            values,
            vec![("#0", "Trova"), ("#1", "a b"), ("#2", "3"), ("#3", "2")]
        );
        assert!(template.captures("Trova «a b»").is_none());
        // Senza testo fisso significativo non è un modello.
        assert!(Template::new("{}: {error}", "{}: {error}").is_none());
        assert!(Template::new("{}{}", "{}{}").is_none());
    }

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

    /// Tutte le tabelle delle lingue devono avere esattamente le chiavi
    /// dell'inglese, senza voci mancanti, orfane o vuote.
    #[test]
    fn all_ui_tables_have_the_english_keys() {
        let english: UiFile = serde_yaml::from_str(YAML_UI_EN).expect("ui.en.yaml");
        for (lang, yaml) in UI_TABLES {
            let file: UiFile = serde_yaml::from_str(yaml).expect("ui.*.yaml");
            assert!(!file.strings.is_empty(), "{lang}: tabella assente");
            let mut own: Vec<&String> = file.strings.keys().collect();
            let mut reference: Vec<&String> = english.strings.keys().collect();
            own.sort_unstable();
            reference.sort_unstable();
            assert_eq!(own, reference, "{lang}: chiavi diverse da ui.en.yaml");
            for (key, value) in &file.strings {
                assert!(!value.trim().is_empty(), "{lang}: {key:?} vuoto");
            }
        }
    }

    /// Le stringhe nuove (Function List, filtro Git) sono tradotte in
    /// tutte le lingue supportate, non solo italiano/inglese.
    #[test]
    fn new_ui_strings_translate_in_every_language() {
        // (lingua, intestazione gruppo, titolo sezione, filtro Git)
        let cases: &[(&str, &str, &str, &str)] = &[
            (
                "en",
                "— FUNCTION —",
                "Function List",
                "No files match the filter",
            ),
            (
                "de",
                "— FUNKTION —",
                "Funktionsliste",
                "Keine Datei entspricht dem Filter",
            ),
            (
                "es",
                "— FUNCIÓN —",
                "Lista de funciones",
                "Ningún archivo coincide con el filtro",
            ),
            (
                "fr",
                "— FONCTION —",
                "Liste des fonctions",
                "Aucun fichier ne correspond au filtre",
            ),
            (
                "pl",
                "— FUNKCJA —",
                "Lista funkcji",
                "Żaden plik nie pasuje do filtra",
            ),
            (
                "ru",
                "— ФУНКЦИЯ —",
                "Список функций",
                "Нет файлов, соответствующих фильтру",
            ),
            ("zh", "— 函数 —", "函数列表", "没有与筛选条件匹配的文件"),
            ("hi", "— फ़ंक्शन —", "फ़ंक्शन सूची", "फ़िल्टर से कोई फ़ाइल मेल नहीं खाती"),
        ];
        for (lang, header, title, git) in cases {
            let table = UiLang::build(lang);
            let check = |source: &str, expected: &str| {
                let got = table
                    .translate(source)
                    .map_or_else(|| source.to_string(), |found| found.into_owned());
                assert_eq!(got, *expected, "{lang}: {source:?}");
            };
            check("— FUNZIONE —", header);
            check("Lista delle funzioni", title);
            check("Nessun file corrisponde al filtro", git);
        }
    }

    /// Ogni letterale italiano dei sorgenti (test esclusi) deve avere
    /// una traduzione inglese: un testo nuovo senza voce in ui.en.yaml
    /// resterebbe in italiano in tutte le altre lingue. Equivalente
    /// Rust di `tools/i18n_check.py --strict`, così gira con la suite.
    #[test]
    fn no_untranslated_ui_literal_in_sources() {
        const SKIP_FILES: &[&str] = &[
            "menu_audit.rs",
            "visual_tests.rs",
            "data.rs",
            "css_colors.rs",
        ];
        // Falsi positivi documentati: titoli tooltip già in francese/
        // spagnolo nella tabella multilingua, classe di caratteri.
        const ALLOWLIST: &[&str] = &[
            "Nouveau depuis un modèle",
            "Posición de la vista previa",
            "il.,:;'|!ìí",
        ];
        const WORDS: &[&str] = &[
            "accessibilità",
            "contrasto",
            "interfaccia",
            "minimo",
            "di",
            "il",
            "la",
            "le",
            "lo",
            "per",
            "non",
            "un",
            "una",
            "del",
            "della",
            "con",
            "nel",
            "alla",
            "dei",
            "gli",
            "è",
            "riga",
            "righe",
            "nuovo",
            "nuova",
            "salva",
            "apri",
            "mostra",
            "usa",
            "chiudi",
            "nessun",
            "nessuna",
            "impossibile",
            "errore",
            "annulla",
            "cerca",
            "sostituisci",
            "scegli",
            "inserisci",
            "seleziona",
        ];
        fn italian_looking(text: &str) -> bool {
            text.to_lowercase()
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|token| WORDS.contains(&token))
        }
        fn unescape(raw: &str) -> String {
            let mut out = String::new();
            let mut chars = raw.chars();
            while let Some(c) = chars.next() {
                if c == '\\'
                    && let Some(next) = chars.next()
                {
                    out.push(match next {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                } else {
                    out.push(c);
                }
            }
            out
        }
        fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect(&path, out);
                } else if path.extension().is_some_and(|ext| ext == "rs")
                    && !SKIP_FILES
                        .iter()
                        .any(|name| path.file_name().is_some_and(|file| file == *name))
                {
                    out.push(path);
                }
            }
        }

        let italian: LangFile = serde_yaml::from_str(YAML_IT).expect("it.yaml");
        let english_menu: LangFile = serde_yaml::from_str(YAML_EN).expect("en.yaml");
        let ui_en: UiFile = serde_yaml::from_str(YAML_UI_EN).expect("ui.en.yaml");
        let mut covered: std::collections::HashSet<String> =
            ui_en.strings.keys().cloned().collect();
        for (key, value) in &italian.strings {
            if english_menu.strings.contains_key(key) {
                covered.insert(value.clone());
            }
        }

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        collect(&root.join("src"), &mut files);
        collect(&root.join("../oxi-arcade/src"), &mut files);
        collect(&root.join("../oxi-completion/src"), &mut files);
        collect(&root.join("../oxi-git/src"), &mut files);
        files.sort();
        let mut missing: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for path in files {
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            let source = match source.find("\n#[cfg(test)]\nmod tests") {
                Some(at) => &source[..at],
                None => &source,
            };
            for (number, line) in source.lines().enumerate() {
                let stripped = line.trim();
                if stripped.starts_with("//")
                    || stripped.starts_with("#[")
                    || stripped.starts_with("assert")
                    || line.contains("starts_with(")
                    || line.contains("unreachable!")
                {
                    continue;
                }
                let chars: Vec<char> = line.chars().collect();
                let mut i = 0;
                while i < chars.len() {
                    if chars[i] != '"' {
                        i += 1;
                        continue;
                    }
                    let mut raw = String::new();
                    let mut j = i + 1;
                    let mut closed = false;
                    while j < chars.len() {
                        match chars[j] {
                            '\\' if j + 1 < chars.len() => {
                                raw.push(chars[j]);
                                raw.push(chars[j + 1]);
                                j += 2;
                            }
                            '"' => {
                                closed = true;
                                break;
                            }
                            c => {
                                raw.push(c);
                                j += 1;
                            }
                        }
                    }
                    if !closed {
                        break;
                    }
                    i = j + 1;
                    let text = unescape(&raw);
                    // Percorsi di menu (chiavi di scorciatoie e profili):
                    // si traducono voce per voce, come la barra dei menu.
                    let menu_path = text.contains(" › ")
                        && text
                            .split(" › ")
                            .all(|part| covered.contains(part.trim()) || !italian_looking(part));
                    if menu_path || covered.contains(&text) || ALLOWLIST.contains(&text.as_str()) {
                        continue;
                    }
                    if !italian_looking(&text) || text.chars().count() <= 3 {
                        continue;
                    }
                    if !text.is_empty()
                        && text
                            .chars()
                            .all(|c| c.is_uppercase() || c.is_ascii_digit() || c == '-' || c == '_')
                    {
                        continue;
                    }
                    let escaped_letter = raw
                        .chars()
                        .collect::<Vec<_>>()
                        .windows(2)
                        .any(|pair| pair[0] == '\\' && pair[1].is_ascii_alphabetic());
                    if escaped_letter
                        || raw.starts_with('%')
                        || raw.starts_with(char::is_whitespace)
                        || raw.contains("::")
                        || raw.starts_with("http:")
                        || raw.starts_with("https:")
                        || (!raw.is_empty()
                            && raw.chars().all(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || "_./-".contains(c)
                            }))
                    {
                        continue;
                    }
                    let shown = path
                        .strip_prefix(&root)
                        .unwrap_or(&path)
                        .display()
                        .to_string();
                    missing
                        .entry(text)
                        .or_insert_with(|| format!("{shown}:{}", number + 1));
                }
            }
        }
        let shown: Vec<String> = missing
            .iter()
            .take(200)
            .map(|(text, loc)| format!("{loc}\t{text:?}"))
            .collect();
        assert!(
            missing.is_empty(),
            "{} testi UI senza traduzione inglese:\n{}",
            missing.len(),
            shown.join("\n")
        );
    }

    /// Il frammento interpolato si traduce insieme al modello.
    #[test]
    fn interpolated_on_off_fragment_follows_the_language() {
        let check = |lang: &str, source: &str, expected: &str| {
            let got = UiLang::build(lang)
                .translate(source)
                .map_or_else(|| source.to_string(), |found| found.into_owned());
            assert_eq!(got, expected, "{lang}: {source:?}");
        };
        check("en", "Rientro automatico: attivo", "Auto-indent: on");
        check("en", "Rientro automatico: disattivo", "Auto-indent: off");
    }

    /// Frammenti minuscoli interpolati nei messaggi (`if on { "attivo" }
    /// else { "disattivo" }`, `unwrap_or("…")`): il test sui letterali li
    /// scarta come identificatori, e mostravano «Auto-indent: attivo» in
    /// inglese. Una parola è italiana se compare nelle chiavi di
    /// ui.en.yaml ma in nessun valore inglese (vocabolario appreso).
    #[test]
    fn interpolated_italian_fragments_are_translated() {
        // Valori non mostrati come etichette (nome file predefinito).
        const ALLOWLIST: &[&str] = &["foglio"];
        let words = |text: &str| -> Vec<String> {
            text.to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .filter(|token| !token.is_empty())
                .map(str::to_string)
                .collect()
        };
        let italian: LangFile = serde_yaml::from_str(YAML_IT).expect("it.yaml");
        let english_menu: LangFile = serde_yaml::from_str(YAML_EN).expect("en.yaml");
        let ui_en: UiFile = serde_yaml::from_str(YAML_UI_EN).expect("ui.en.yaml");
        let mut covered: HashSet<String> = ui_en.strings.keys().cloned().collect();
        for (key, value) in &italian.strings {
            if english_menu.strings.contains_key(key) {
                covered.insert(value.clone());
            }
        }
        let english_words: HashSet<String> = ui_en
            .strings
            .values()
            .chain(english_menu.strings.values())
            .flat_map(|value| words(value))
            .collect();
        let vocabulary: HashSet<String> = ui_en
            .strings
            .keys()
            .flat_map(|key| words(key))
            .filter(|word| !english_words.contains(word))
            .collect();
        let fragment = r#""([a-zàèéìòù][a-zàèéìòù' ]*)""#;
        let patterns = [
            regex::Regex::new(&format!(
                r"\{{\s*{fragment}\s*\}}\s*else\s*\{{\s*{fragment}\s*\}}"
            ))
            .expect("regex if/else"),
            regex::Regex::new(&format!(r"unwrap_or(?:_else)?\((?:\|\|\s*)?{fragment}"))
                .expect("regex unwrap_or"),
        ];
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![
            root.clone(),
            root.join("../../oxi-completion/src"),
            root.join("../../oxi-git/src"),
        ];
        let mut missing = Vec::new();
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");
                if !name.ends_with(".rs")
                    || matches!(
                        name,
                        "menu_audit.rs" | "visual_tests.rs" | "data.rs" | "i18n.rs"
                    )
                {
                    continue;
                }
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let source = source
                    .find("\n#[cfg(test)]\nmod tests")
                    .map_or(source.as_str(), |at| &source[..at]);
                for (number, line) in source.lines().enumerate() {
                    if line.trim_start().starts_with("//") {
                        continue;
                    }
                    for pattern in &patterns {
                        for captures in pattern.captures_iter(line) {
                            for value in captures.iter().skip(1).flatten() {
                                let value = value.as_str();
                                let is_italian =
                                    words(value).iter().any(|word| vocabulary.contains(word));
                                if is_italian
                                    && !covered.contains(value)
                                    && !ALLOWLIST.contains(&value)
                                {
                                    missing.push(format!(
                                        "{}:{}\t{value:?}",
                                        path.strip_prefix(&root).unwrap_or(&path).display(),
                                        number + 1
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "frammenti italiani senza traduzione:\n{}",
            missing.join("\n")
        );
    }
}
