//! Percorsi utente di OxiPad (XDG), con override per test e sviluppo.

use std::path::PathBuf;

/// `OXIPAD_HOME` raccoglie configurazione, dati e plugin sotto un'unica
/// directory (utile per test manuali e ambienti portatili).
pub fn override_home() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home) = TEST_HOME.lock().ok().and_then(|home| home.clone()) {
        return Some(home);
    }
    std::env::var_os("OXIPAD_HOME").map(PathBuf::from)
}

/// Home isolata per i test, senza toccare le variabili d'ambiente.
#[cfg(test)]
pub static TEST_HOME: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn xdg(variable: &str, fallback: impl FnOnce(&PathBuf) -> PathBuf) -> Option<PathBuf> {
    if let Some(path) = override_home() {
        return Some(path);
    }
    if let Some(path) = std::env::var_os(variable).map(PathBuf::from) {
        return Some(path);
    }
    home().map(|home| fallback(&home))
}

pub fn config_dir() -> PathBuf {
    if let Some(home) = override_home() {
        return home.join("config");
    }
    xdg("XDG_CONFIG_HOME", |home| home.join(".config"))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("oxipad")
}

pub fn data_dir() -> PathBuf {
    if let Some(home) = override_home() {
        return home.join("data");
    }
    xdg("XDG_DATA_HOME", |home| home.join(".local").join("share"))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("oxipad")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.toml")
}

pub fn session_path() -> PathBuf {
    data_dir().join("session.json")
}

pub fn plugins_dir() -> PathBuf {
    data_dir().join("plugins")
}

/// Impostazioni QSettings della 2.3.0, solo per l'import una tantum.
pub fn legacy_settings_path() -> Option<PathBuf> {
    if override_home().is_some() {
        return None;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|home| home.join(".config")))?;
    Some(base.join("NotePadPQ").join("NotePadPQ.conf"))
}

/// `session.json` della 2.3.0, solo per l'import una tantum.
pub fn legacy_session_path() -> Option<PathBuf> {
    if override_home().is_some() {
        return None;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|home| home.join(".config")))?;
    Some(base.join("NotePadPQ").join("session.json"))
}
