//! Import una tantum delle impostazioni QSettings 2.x nel formato TOML.
//!
//! L'importatore è una **funzione pura** del testo INI: non legge né scrive
//! file, e non scrive mai il formato 2.x. Lo stesso INI produce sempre lo
//! stesso [`SettingsFile`] (e quindi gli stessi byte TOML).
//!
//! # Regole di mappatura
//!
//! Per le chiavi dello schema (vedi [`crate::schema::KEYS`]) il valore stringa
//! di QSettings viene tipizzato con le regole di `config/settings.py`:
//!
//! * `Bool`: `true`/`1`/`yes` → `true`, `false`/`0`/`no` → `false`
//!   (senza distinzione di maiuscole). Qualsiasi altra stringa vale `false`
//!   come in Python, ma l'originale viene **anche** conservato in `[legacy]`.
//! * `Int`: intero con spazi ammessi; se non interpretabile la chiave resta al
//!   default (come il fallback Python) e l'originale va in `[legacy]`.
//! * `Float`: numero decimale; altrimenti default + `[legacy]`.
//! * `String`: copiata; una string list o un byte array vanno in `[legacy]`.
//! * `StringList`: lista → lista, stringa singola → lista di un elemento,
//!   stringa vuota → lista vuota (QSettings scrive così le liste di 0/1 voci).
//! * `Bytes`: `@ByteArray(...)` → byte; altro → `[legacy]`.
//! * `@Invalid()` su una chiave nota → chiave assente (default). Non porta
//!   dati, quindi non c'è perdita; se il default non è "assente/lista vuota"
//!   viene annotato nel rapporto.
//!
//! Le chiavi **non** nello schema finiscono in `[legacy]` con il valore 2.x
//! (stringa, lista, byte, `@Invalid()`): nessun dato va perso.
//!
//! # Migrazione idempotente (protocollo per il chiamante)
//!
//! 1. Se il file TOML esiste già, **non** si importa (la migrazione è già
//!    avvenuta; l'INI non viene più letto).
//! 2. Altrimenti si copia l'INI in un backup (es. `NotePadPQ.conf.bak-2x`);
//!    se il backup esiste già non lo si sovrascrive.
//! 3. Si chiama [`import_qsettings_ini_with_report`] sul testo dell'INI e si
//!    salva con [`SettingsFile::save`] (atomico).
//! 4. L'INI originale non viene mai modificato né cancellato.
//!
//! Un'interruzione in qualsiasi punto lascia o nessun TOML (si ripete da 1)
//! o un TOML completo (salvataggio atomico); ripetere l'import sullo stesso
//! INI dà un risultato identico byte per byte.

use crate::file::{LegacyValue, SettingValue, SettingsFile};
use crate::schema::{self, Default, Kind};
use crate::{Settings, Value};

/// Annotazione su una chiave nota importata con perdita di tipo o al default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportNote {
    pub key: String,
    pub message: String,
}

/// Rapporto dell'import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Chiavi note importate con un valore tipizzato.
    pub mapped: Vec<String>,
    /// Chiavi sconosciute conservate in `[legacy]`.
    pub legacy: Vec<String>,
    /// Chiavi note con coercizione, valore non valido o `@Invalid()`.
    pub notes: Vec<ImportNote>,
}

/// Importa il testo di un `NotePadPQ.conf` 2.x.
#[must_use]
pub fn import_qsettings_ini(text: &str) -> SettingsFile {
    import_qsettings_ini_with_report(text).0
}

/// Come [`import_qsettings_ini`], con il rapporto di cosa è stato mappato,
/// conservato in `[legacy]` o annotato.
#[must_use]
pub fn import_qsettings_ini_with_report(text: &str) -> (SettingsFile, ImportReport) {
    let ini = Settings::parse(text);
    let mut out = SettingsFile::new();
    let mut report = ImportReport::default();

    for key in ini.all_keys() {
        let value = ini.value(key).expect("chiave elencata da all_keys");
        let Some(spec) = schema::spec(key) else {
            out.insert_legacy(key.to_owned(), to_legacy(value));
            report.legacy.push(key.to_owned());
            continue;
        };

        let mut note = |message: String| {
            report.notes.push(ImportNote {
                key: key.to_owned(),
                message,
            });
        };

        if *value == Value::Invalid {
            if !matches!(spec.default, Default::None | Default::EmptyList) {
                note("@Invalid() su una chiave con default: resta il default".into());
            }
            continue;
        }

        match convert(spec.kind, value) {
            Converted::Exact(v) => {
                out.insert_value(key.to_owned(), v);
                report.mapped.push(key.to_owned());
            }
            Converted::Coerced(v) => {
                note(format!(
                    "valore {value:?} interpretato come {v:?}; originale in [legacy]"
                ));
                out.insert_value(key.to_owned(), v);
                out.insert_legacy(key.to_owned(), to_legacy(value));
                report.mapped.push(key.to_owned());
            }
            Converted::Rejected => {
                note(format!(
                    "valore {value:?} non valido: resta il default; originale in [legacy]"
                ));
                out.insert_legacy(key.to_owned(), to_legacy(value));
            }
        }
    }

    (out, report)
}

enum Converted {
    Exact(SettingValue),
    /// Accettato con la semantica Python ma non reversibile.
    Coerced(SettingValue),
    Rejected,
}

fn convert(kind: Kind, value: &Value) -> Converted {
    use Converted::{Coerced, Exact, Rejected};
    match (kind, value) {
        (Kind::Bool, Value::Bool(v)) => Exact(SettingValue::Bool(*v)),
        (Kind::Bool, Value::String(s)) => match s.to_lowercase().as_str() {
            "true" | "1" | "yes" => Exact(SettingValue::Bool(true)),
            "false" | "0" | "no" => Exact(SettingValue::Bool(false)),
            _ => Coerced(SettingValue::Bool(false)),
        },
        (Kind::Int, Value::Int(v)) => Exact(SettingValue::Int(*v)),
        (Kind::Int, Value::String(s)) => s
            .trim()
            .parse()
            .map_or(Rejected, |v| Exact(SettingValue::Int(v))),
        (Kind::Float, Value::Double(v)) => Exact(SettingValue::Float(*v)),
        (Kind::Float, Value::String(s)) => match s.trim().parse::<f64>() {
            Ok(v) if v.is_finite() => Exact(SettingValue::Float(v)),
            _ => Rejected,
        },
        (Kind::String, Value::String(s)) => Exact(SettingValue::String(s.clone())),
        (Kind::StringList, Value::StringList(items)) => {
            Exact(SettingValue::StringList(items.clone()))
        }
        (Kind::StringList, Value::String(s)) if s.is_empty() => {
            Exact(SettingValue::StringList(Vec::new()))
        }
        (Kind::StringList, Value::String(s)) => Exact(SettingValue::StringList(vec![s.clone()])),
        (Kind::Bytes, Value::ByteArray(b)) => Exact(SettingValue::Bytes(b.clone())),
        _ => Rejected,
    }
}

fn to_legacy(value: &Value) -> LegacyValue {
    match value {
        Value::Invalid => LegacyValue::Invalid,
        Value::String(s) => LegacyValue::String(s.clone()),
        Value::StringList(items) => LegacyValue::StringList(items.clone()),
        Value::ByteArray(b) => LegacyValue::Bytes(b.clone()),
        // Non prodotti dal parser INI; conservati nella forma testuale.
        Value::Bool(v) => LegacyValue::String(v.to_string()),
        Value::Int(v) => LegacyValue::String(v.to_string()),
        Value::Double(v) => LegacyValue::String(v.to_string()),
    }
}
