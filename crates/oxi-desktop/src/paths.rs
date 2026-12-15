//! Percorsi utente di OxiPad (XDG), con override per test e sviluppo.

use std::path::PathBuf;

/// `OXIPAD_HOME` raccoglie configurazione, dati e plugin sotto un'unica
/// directory (utile per test manuali e ambienti portatili).
pub fn override_home() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home) = TEST_HOME.with(|home| home.borrow().clone()) {
        return Some(home);
    }
    std::env::var_os("OXIPAD_HOME").map(PathBuf::from)
}

// Home isolata per i test, senza toccare le variabili d'ambiente.
// Thread-local di proposito: i test girano in parallelo su thread
// diversi e un globale unico faceva sì che un test spostasse la
// home sotto un altro a metà asserzione (flake intermittenti su
// recovery/clip-history). I thread di lavoro NON vedono il valore:
// ricadono su `OXIPAD_HOME`/default, come prima per i percorsi
// toccati dai task in background.
#[cfg(test)]
thread_local! {
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Imposta la home isolata del thread corrente (solo test).
#[cfg(test)]
pub fn set_test_home(home: Option<PathBuf>) {
    TEST_HOME.with(|cell| *cell.borrow_mut() = home);
}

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

/// Suffisso dell'istanza isolata (`-n/--new-window`, impostato da `main`
/// in `OXIPAD_INSTANCE_SUFFIX`): distingue sessione e ripristino della
/// finestra separata da quelli dell'istanza principale.
pub(crate) fn instance_suffix() -> Option<std::ffi::OsString> {
    std::env::var_os("OXIPAD_INSTANCE_SUFFIX").filter(|suffix| !suffix.is_empty())
}

pub fn session_path() -> PathBuf {
    match instance_suffix() {
        Some(suffix) => data_dir().join(format!("session-{}.json", suffix.to_string_lossy())),
        None => data_dir().join("session.json"),
    }
}

pub fn plugins_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("OXIPAD_PLUGINS_DIR").filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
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
