//! Formato TOML versionato delle impostazioni MIRAGGIO (ADR-0008, D-01).
//!
//! ```toml
//! schema = 1
//!
//! [editor]
//! font_size = 13
//! use_tabs = true
//!
//! [window]
//! geometry = "01d9d0cb0003"      # byte opachi in esadecimale
//!
//! [latex]
//! cwl_directories = ["/opt/cwl", "/home/u/cwl"]
//!
//! [legacy]                       # chiavi 2.x non note, conservate senza perdite
//! "plugins/foo/enabled" = "true"
//! "tricky/list" = ["a", "b"]
//!
//! [legacy."tricky/blob"]         # `@ByteArray(...)`
//! bytes = "00ff"
//!
//! [legacy."tricky/none"]         # `@Invalid()`
//! invalid = true
//! ```
//!
//! Regole:
//!
//! * `schema` è obbligatorio; un valore maggiore di [`SCHEMA_VERSION`] viene
//!   rifiutato (una migrazione futura è un passaggio esplicito).
//! * Si scrivono solo i valori impostati esplicitamente; una chiave assente
//!   vale il default dello schema, come in QSettings.
//! * Chiavi sconosciute nel TOML (scritte a mano o da una versione futura con
//!   lo stesso `schema`) vengono conservate e riscritte invariate.
//! * Un tipo sbagliato su una chiave nota è un errore con il nome della chiave.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::schema::{self, Default, Kind, SCHEMA_VERSION};

/// Valore tipizzato di una chiave nota.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    StringList(Vec<String>),
    Bytes(Vec<u8>),
}

impl SettingValue {
    fn kind(&self) -> Kind {
        match self {
            Self::Bool(_) => Kind::Bool,
            Self::Int(_) => Kind::Int,
            Self::Float(_) => Kind::Float,
            Self::String(_) => Kind::String,
            Self::StringList(_) => Kind::StringList,
            Self::Bytes(_) => Kind::Bytes,
        }
    }

    fn from_default(default: Default) -> Option<Self> {
        match default {
            Default::None => None,
            Default::Bool(v) => Some(Self::Bool(v)),
            Default::Int(v) => Some(Self::Int(v)),
            Default::Float(v) => Some(Self::Float(v)),
            Default::Str(v) => Some(Self::String(v.to_owned())),
            Default::EmptyList => Some(Self::StringList(Vec::new())),
        }
    }
}

/// Valore 2.x non mappato, conservato così com'era nel file QSettings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegacyValue {
    String(String),
    StringList(Vec<String>),
    Bytes(Vec<u8>),
    /// `@Invalid()`.
    Invalid,
}

/// Errori di lettura, scrittura o validazione.
#[derive(Debug)]
pub enum SettingsError {
    Io(io::Error),
    /// TOML sintatticamente non valido.
    Parse(String),
    /// Manca il campo `schema`.
    MissingSchema,
    /// `schema` non supportato da questa versione.
    UnsupportedSchema(i64),
    /// Tipo sbagliato per una chiave nota (o per una voce di `[legacy]`).
    InvalidValue {
        key: String,
        expected: &'static str,
    },
    /// `set` su una chiave che non è nello schema.
    UnknownKey(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "errore di I/O: {e}"),
            Self::Parse(e) => write!(f, "TOML non valido: {e}"),
            Self::MissingSchema => f.write_str("campo `schema` mancante"),
            Self::UnsupportedSchema(v) => {
                write!(f, "schema {v} non supportato (massimo {SCHEMA_VERSION})")
            }
            Self::InvalidValue { key, expected } => {
                write!(f, "valore non valido per `{key}`: atteso {expected}")
            }
            Self::UnknownKey(key) => write!(f, "chiave sconosciuta `{key}`"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<io::Error> for SettingsError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Impostazioni nel formato TOML `schema = 1`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsFile {
    /// Valori impostati esplicitamente, per chiave logica `sezione/nome`.
    values: BTreeMap<String, SettingValue>,
    /// Chiavi 2.x non mappate (sezione `[legacy]`).
    legacy: BTreeMap<String, LegacyValue>,
    /// Contenuto TOML sconosciuto, conservato per il round-trip. Le chiavi
    /// sconosciute dentro una sezione nota stanno in una sotto-tabella.
    extra: toml::Table,
}

impl SettingsFile {
    /// Impostazioni vuote: ogni chiave vale il suo default.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Legge e valida un file TOML.
    ///
    /// # Errors
    /// I/O, TOML non valido, schema mancante/non supportato, tipi sbagliati.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SettingsError> {
        Self::from_toml(&fs::read_to_string(path)?)
    }

    /// Come [`Self::load`], ma un file inesistente dà le impostazioni di default.
    ///
    /// # Errors
    /// Come [`Self::load`], escluso `NotFound`.
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<Self, SettingsError> {
        match fs::read_to_string(path) {
            Ok(text) => Self::from_toml(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::new()),
            Err(e) => Err(e.into()),
        }
    }

    /// Interpreta il testo TOML.
    ///
    /// # Errors
    /// TOML non valido, schema mancante/non supportato, tipi sbagliati.
    pub fn from_toml(text: &str) -> Result<Self, SettingsError> {
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| SettingsError::Parse(e.to_string()))?;
        match table.get("schema") {
            None => return Err(SettingsError::MissingSchema),
            Some(toml::Value::Integer(v)) if *v == SCHEMA_VERSION => {}
            Some(toml::Value::Integer(v)) => return Err(SettingsError::UnsupportedSchema(*v)),
            Some(_) => {
                return Err(SettingsError::InvalidValue {
                    key: "schema".into(),
                    expected: "intero",
                });
            }
        }

        let mut out = Self::new();
        for (name, value) in table {
            match (name.as_str(), value) {
                ("schema", _) => {}
                ("legacy", toml::Value::Table(entries)) => {
                    for (key, raw) in entries {
                        let parsed = legacy_from_toml(&key, raw)?;
                        out.legacy.insert(key, parsed);
                    }
                }
                (section, toml::Value::Table(entries)) if schema::SECTIONS.contains(&section) => {
                    let mut unknown = toml::Table::new();
                    for (field, raw) in entries {
                        let key = format!("{section}/{field}");
                        match schema::spec(&key) {
                            Some(spec) => {
                                let parsed = value_from_toml(&key, spec.kind, raw)?;
                                out.values.insert(key, parsed);
                            }
                            None => {
                                unknown.insert(field, raw);
                            }
                        }
                    }
                    if !unknown.is_empty() {
                        out.extra.insert(name, toml::Value::Table(unknown));
                    }
                }
                ("legacy", _) => {
                    return Err(SettingsError::InvalidValue {
                        key: "legacy".into(),
                        expected: "tabella",
                    });
                }
                (section, _) if schema::SECTIONS.contains(&section) => {
                    return Err(SettingsError::InvalidValue {
                        key: name,
                        expected: "tabella",
                    });
                }
                (_, value) => {
                    out.extra.insert(name, value);
                }
            }
        }
        Ok(out)
    }

    /// Serializza in TOML (deterministico: stesse impostazioni, stessi byte).
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut root = toml::Table::new();
        root.insert("schema".into(), toml::Value::Integer(SCHEMA_VERSION));
        for (name, value) in &self.extra {
            root.insert(name.clone(), value.clone());
        }
        for (key, value) in &self.values {
            let (section, field) = key.split_once('/').expect("chiave nota senza sezione");
            let entry = root
                .entry(section)
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if let toml::Value::Table(t) = entry {
                t.insert(field.to_owned(), value_to_toml(value));
            }
        }
        if !self.legacy.is_empty() {
            let legacy: toml::Table = self
                .legacy
                .iter()
                .map(|(k, v)| (k.clone(), legacy_to_toml(v)))
                .collect();
            root.insert("legacy".into(), toml::Value::Table(legacy));
        }
        toml::to_string(&root).expect("una toml::Table è sempre serializzabile")
    }

    /// Salva in modo atomico: scrive un file temporaneo nella stessa
    /// directory, lo sincronizza su disco e lo rinomina sul file finale.
    /// Un crash lascia il vecchio file o il nuovo, mai uno troncato.
    ///
    /// # Errors
    /// Errori di I/O; in caso di errore il file temporaneo viene rimosso.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SettingsError> {
        write_atomic(path.as_ref(), self.to_toml().as_bytes(), false)?;
        Ok(())
    }

    /// Come [`Self::save`], ma il file nasce già 0600 (per `secrets.toml`:
    /// prima il temporaneo era 0644 e i permessi si stringevano dopo il
    /// rename, lasciando una finestra in cui il segreto era leggibile).
    pub fn save_private(&self, path: impl AsRef<Path>) -> Result<(), SettingsError> {
        write_atomic(path.as_ref(), self.to_toml().as_bytes(), true)?;
        Ok(())
    }

    /// Valore di una chiave nota: quello impostato o il default dello schema.
    /// `None` per chiavi sconosciute o con default assente (`i18n/language`).
    #[must_use]
    pub fn get(&self, key: &str) -> Option<SettingValue> {
        let spec = schema::spec(key)?;
        self.values
            .get(key)
            .cloned()
            .or_else(|| SettingValue::from_default(spec.default))
    }

    /// Chiavi presenti nel file ma assenti dallo schema (importate da
    /// versioni più nuove o scritte a mano): conservate, ma da segnalare.
    #[must_use]
    pub fn unknown_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .values
            .keys()
            .filter(|key| schema::spec(key).is_none())
            .cloned()
            .collect();
        // Le chiavi sconosciute lette dal TOML stanno in `extra` (le note
        // dentro una sezione sono una sotto-tabella): senza questo la
        // funzione restituiva sempre vuoto sui file caricati.
        for (name, value) in &self.extra {
            match value {
                toml::Value::Table(entries) if schema::SECTIONS.contains(&name.as_str()) => {
                    for field in entries.keys() {
                        keys.push(format!("{name}/{field}"));
                    }
                }
                _ => keys.push(name.clone()),
            }
        }
        keys.sort();
        keys.dedup();
        keys
    }

    /// Valore impostato, altrimenti `fallback` (che sostituisce il default
    /// dello schema, come `Settings.get(key, default)` in Python).
    #[must_use]
    pub fn get_or(&self, key: &str, fallback: SettingValue) -> SettingValue {
        self.values.get(key).cloned().unwrap_or(fallback)
    }

    /// Booleano con default dello schema; `None` se la chiave non è booleana.
    #[must_use]
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            SettingValue::Bool(v) => Some(v),
            _ => None,
        }
    }

    /// Intero con default dello schema; `None` se la chiave non è intera.
    #[must_use]
    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.get(key)? {
            SettingValue::Int(v) => Some(v),
            _ => None,
        }
    }

    /// Stringa con default dello schema; `None` se assente o non stringa.
    #[must_use]
    pub fn get_str(&self, key: &str) -> Option<String> {
        match self.get(key)? {
            SettingValue::String(v) => Some(v),
            _ => None,
        }
    }

    /// Imposta una chiave nota, controllando il tipo (un intero è accettato
    /// per una chiave `Float`).
    ///
    /// # Errors
    /// `UnknownKey` se la chiave non è nello schema, `InvalidValue` se il tipo
    /// non corrisponde.
    pub fn set(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        let spec = schema::spec(key).ok_or_else(|| SettingsError::UnknownKey(key.into()))?;
        let value = match (spec.kind, value) {
            #[allow(clippy::cast_precision_loss)]
            (Kind::Float, SettingValue::Int(v)) => SettingValue::Float(v as f64),
            (kind, value) if value.kind() == kind => value,
            (kind, _) => {
                return Err(SettingsError::InvalidValue {
                    key: key.into(),
                    expected: kind_name(kind),
                });
            }
        };
        self.values.insert(key.into(), value);
        Ok(())
    }

    /// Riporta una chiave al default. Restituisce il valore rimosso.
    pub fn unset(&mut self, key: &str) -> Option<SettingValue> {
        self.values.remove(key)
    }

    /// Chiavi impostate esplicitamente, in ordine.
    pub fn explicit_keys(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// Valore 2.x conservato in `[legacy]`.
    #[must_use]
    pub fn legacy(&self, key: &str) -> Option<&LegacyValue> {
        self.legacy.get(key)
    }

    /// Tutte le voci di `[legacy]`.
    #[must_use]
    pub fn legacy_entries(&self) -> &BTreeMap<String, LegacyValue> {
        &self.legacy
    }

    pub(crate) fn insert_value(&mut self, key: String, value: SettingValue) {
        self.values.insert(key, value);
    }

    pub(crate) fn insert_legacy(&mut self, key: String, value: LegacyValue) {
        self.legacy.insert(key, value);
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Bool => "booleano",
        Kind::Int => "intero",
        Kind::Float => "numero",
        Kind::String => "stringa",
        Kind::StringList => "lista di stringhe",
        Kind::Bytes => "stringa esadecimale",
    }
}

fn value_from_toml(key: &str, kind: Kind, raw: toml::Value) -> Result<SettingValue, SettingsError> {
    let invalid = || SettingsError::InvalidValue {
        key: key.into(),
        expected: kind_name(kind),
    };
    Ok(match (kind, raw) {
        (Kind::Bool, toml::Value::Boolean(v)) => SettingValue::Bool(v),
        (Kind::Int, toml::Value::Integer(v)) => SettingValue::Int(v),
        (Kind::Float, toml::Value::Float(v)) => SettingValue::Float(v),
        #[allow(clippy::cast_precision_loss)]
        (Kind::Float, toml::Value::Integer(v)) => SettingValue::Float(v as f64),
        (Kind::String, toml::Value::String(v)) => SettingValue::String(v),
        (Kind::StringList, toml::Value::Array(items)) => {
            SettingValue::StringList(string_array(items).ok_or_else(invalid)?)
        }
        (Kind::Bytes, toml::Value::String(v)) => {
            SettingValue::Bytes(hex_decode(&v).ok_or_else(invalid)?)
        }
        _ => return Err(invalid()),
    })
}

fn value_to_toml(value: &SettingValue) -> toml::Value {
    match value {
        SettingValue::Bool(v) => toml::Value::Boolean(*v),
        SettingValue::Int(v) => toml::Value::Integer(*v),
        SettingValue::Float(v) => toml::Value::Float(*v),
        SettingValue::String(v) => toml::Value::String(v.clone()),
        SettingValue::StringList(v) => string_list_to_toml(v),
        SettingValue::Bytes(v) => toml::Value::String(hex_encode(v)),
    }
}

fn legacy_from_toml(key: &str, raw: toml::Value) -> Result<LegacyValue, SettingsError> {
    let invalid = || SettingsError::InvalidValue {
        key: format!("legacy/{key}"),
        expected: "stringa, lista, { bytes = \"..\" } o { invalid = true }",
    };
    match raw {
        toml::Value::String(v) => Ok(LegacyValue::String(v)),
        toml::Value::Array(items) => Ok(LegacyValue::StringList(
            string_array(items).ok_or_else(invalid)?,
        )),
        toml::Value::Table(t) if t.len() == 1 => match t.into_iter().next() {
            Some((k, toml::Value::String(hex))) if k == "bytes" => {
                Ok(LegacyValue::Bytes(hex_decode(&hex).ok_or_else(invalid)?))
            }
            Some((k, toml::Value::Boolean(true))) if k == "invalid" => Ok(LegacyValue::Invalid),
            _ => Err(invalid()),
        },
        _ => Err(invalid()),
    }
}

fn legacy_to_toml(value: &LegacyValue) -> toml::Value {
    let single = |k: &str, v: toml::Value| {
        let mut t = toml::Table::new();
        t.insert(k.into(), v);
        toml::Value::Table(t)
    };
    match value {
        LegacyValue::String(v) => toml::Value::String(v.clone()),
        LegacyValue::StringList(v) => string_list_to_toml(v),
        LegacyValue::Bytes(v) => single("bytes", toml::Value::String(hex_encode(v))),
        LegacyValue::Invalid => single("invalid", toml::Value::Boolean(true)),
    }
}

fn string_array(items: Vec<toml::Value>) -> Option<Vec<String>> {
    items
        .into_iter()
        .map(|item| match item {
            toml::Value::String(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn string_list_to_toml(items: &[String]) -> toml::Value {
    toml::Value::Array(items.iter().cloned().map(toml::Value::String).collect())
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if digits.len() % 2 != 0 {
        return None;
    }
    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16)?;
            let lo = (pair[1] as char).to_digit(16)?;
            u8::try_from(hi * 16 + lo).ok()
        })
        .collect()
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Scrittura atomica: temporaneo nella stessa directory + `fsync` + `rename`
/// (+ `fsync` della directory su Unix). Conserva i permessi del file esistente.
/// Un `settings.toml` che è un link simbolico (dotfiles) resta un link: si
/// riscrive la sua destinazione. Il file dei segreti no, per non seguire
/// un link messo da altri.
fn write_atomic(path: &Path, data: &[u8], private: bool) -> io::Result<()> {
    let resolved = if private {
        None
    } else {
        fs::canonicalize(path).ok()
    };
    let path = resolved.as_deref().unwrap_or(path);
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso senza nome file"))?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}-{}",
        name.to_string_lossy(),
        std::process::id(),
        TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        if let Ok(meta) = fs::metadata(path) {
            let permissions = if private {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::Permissions::from_mode(0o600)
                }
                #[cfg(not(unix))]
                {
                    meta.permissions()
                }
            } else {
                meta.permissions()
            };
            file.set_permissions(permissions)?;
        }
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        #[cfg(unix)]
        fs::File::open(dir)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let bytes = vec![0, 1, 0x7f, 0x80, 0xff];
        assert_eq!(hex_encode(&bytes), "00017f80ff");
        assert_eq!(hex_decode("00017F80ff"), Some(bytes));
        assert_eq!(hex_decode("0"), None);
        assert_eq!(hex_decode("zz"), None);
    }
}
