//! Sessione di lavoro di OxiPad, formato nuovo e versionato (D-01/ADR-0008).
//!
//! Il `session.json` della 2.3.0 resta leggibile da [`crate::Session`] per la
//! migrazione una tantum. Questo modulo è la fonte di verità per OxiPad:
//! schema esplicito, tab con cursore, pannelli e dimensioni del layout.
//!
//! Il salvataggio è atomico e conserva una copia `.bak` della sessione
//! precedente: un crash non lascia mai un file troncato.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::SessionError;

/// Versione del formato sessione scritta nel campo `schema`.
pub const WORKSPACE_SCHEMA: u32 = 1;

fn schema_one() -> u32 {
    WORKSPACE_SCHEMA
}

/// Un file aperto con la posizione del cursore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTab {
    pub path: PathBuf,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
    /// Aperto come foglio di calcolo (CSV/TSV; XLSX e ODS lo sono sempre).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sheet: bool,
}

impl WorkspaceTab {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            line: 0,
            col: 0,
            sheet: false,
        }
    }
}

/// Pannelli e loro dimensioni, in pixel logici.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panels {
    /// Dock aperti, un bit ciascuno: 0 file, 1 struttura, 2 plugin,
    /// 3 cerca nei file, 4 progetto, 5 include, 6 git, 7 JSON/XML, 8 hex, 9 ricerca web.
    /// All'avvio nessuno, come nell'upstream. `u16` dal 2026-12-13 (prima
    /// `u8`): le sessioni salvate restano leggibili.
    #[serde(default)]
    pub docks_open: u16,
    /// Dock agganciati a destra (gli altri stanno a sinistra).
    #[serde(default = "docks_right")]
    pub docks_right: u16,
    /// Larghezza della colonna dei dock di destra.
    #[serde(default = "left_width")]
    pub docks_right_width: u16,
    /// Altezza del pannello Cerca/Sostituisci.
    #[serde(default = "find_height")]
    pub find_height: u16,
    #[serde(default)]
    pub bottom_open: bool,
    /// 0 = build, 1 = terminale, 2 = preview.
    #[serde(default)]
    pub bottom_tab: usize,
    #[serde(default = "left_width")]
    pub left_width: u16,
    #[serde(default = "bottom_height")]
    pub bottom_height: u16,
    /// Pannello dell'anteprima PDF/Markdown, a destra dell'editor.
    #[serde(default)]
    pub right_open: bool,
    #[serde(default = "right_width")]
    pub right_width: u16,
    /// Vista divisa in due editor, orientamento e percentuale del primo.
    #[serde(default)]
    pub split_open: bool,
    #[serde(default)]
    pub split_top_bottom: bool,
    #[serde(default = "split_ratio")]
    pub split_ratio: u16,
}

/// Struttura e include a destra, come nell'upstream.
fn docks_right() -> u16 {
    1 << 1 | 1 << 5 | 1 << 7 | 1 << 10
}
fn find_height() -> u16 {
    360
}
fn left_width() -> u16 {
    240
}
fn bottom_height() -> u16 {
    180
}
fn right_width() -> u16 {
    480
}
/// Percentuale del primo pannello nella vista divisa (50% = metà esatta).
fn split_ratio() -> u16 {
    50
}

/// Numero dei dock.
pub const DOCKS: usize = 12;

impl Panels {
    #[must_use]
    pub fn dock_open(&self, dock: usize) -> bool {
        dock < DOCKS && self.docks_open & (1 << dock) != 0
    }

    pub fn set_dock(&mut self, dock: usize, open: bool) {
        if dock < DOCKS {
            self.docks_open = (self.docks_open & !(1 << dock)) | (u16::from(open) << dock);
        }
    }

    #[must_use]
    pub fn dock_on_right(&self, dock: usize) -> bool {
        dock < DOCKS && self.docks_right & (1 << dock) != 0
    }

    pub fn set_dock_side(&mut self, dock: usize, right: bool) {
        if dock < DOCKS {
            self.docks_right = (self.docks_right & !(1 << dock)) | (u16::from(right) << dock);
        }
    }
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            docks_open: 0,
            find_height: find_height(),
            docks_right: docks_right(),
            docks_right_width: left_width(),
            bottom_open: false,
            bottom_tab: 0,
            left_width: left_width(),
            bottom_height: bottom_height(),
            right_open: false,
            right_width: right_width(),
            split_open: false,
            split_top_bottom: false,
            split_ratio: split_ratio(),
        }
    }
}

/// Contenuto non salvato su disco, conservato nella sessione.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsavedContent {
    pub content: String,
    #[serde(default)]
    pub path: Option<PathBuf>,
    /// File XLS/XLSX/ODS da cui è stato importato il foglio, se presente.
    #[serde(default)]
    pub spreadsheet_source: Option<PathBuf>,
    /// File ODT da cui è stato estratto il testo Markdown, se presente.
    #[serde(default)]
    pub odt_source: Option<PathBuf>,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
}

/// Sessione completa di OxiPad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default = "schema_one")]
    pub schema: u32,
    /// Indice del tab attivo in `tabs` (0 se vuoto).
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub tabs: Vec<WorkspaceTab>,
    #[serde(default)]
    pub panels: Panels,
    /// Buffer modificati o senza nome, con il contenuto completo.
    #[serde(default)]
    pub unsaved: Vec<UnsavedContent>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            schema: WORKSPACE_SCHEMA,
            active: 0,
            tabs: Vec::new(),
            panels: Panels::default(),
            unsaved: Vec::new(),
        }
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Legge e valida una sessione; un file assente dà la sessione vuota.
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<Self, SessionError> {
        match fs::read(path) {
            Ok(bytes) => Self::from_json(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::new()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, SessionError> {
        let workspace: Self = serde_json::from_slice(bytes)?;
        workspace.validate()?;
        Ok(workspace)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("Workspace è serializzabile")
    }

    /// Salva in modo atomico, con backup `.bak` della versione precedente.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SessionError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        if path.is_file() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "session".to_string());
            fs::copy(path, path.with_file_name(format!("{name}.bak")))?;
        }
        let temporary = path.with_file_name(format!(
            ".{}.tmp-{}",
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "session".to_string()),
            std::process::id()
        ));
        let result = (|| -> Result<(), io::Error> {
            let mut file = File::create(&temporary)?;
            file.write_all(self.to_json().as_bytes())?;
            file.sync_all()?;
            fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result.map_err(SessionError::Io)
    }

    fn validate(&self) -> Result<(), SessionError> {
        if self.schema != WORKSPACE_SCHEMA {
            return Err(SessionError::Invalid("unsupported workspace schema"));
        }
        if !self.tabs.is_empty() && self.active >= self.tabs.len() {
            return Err(SessionError::Invalid("active tab out of range"));
        }
        if usize::from(self.panels.docks_open) >= 1 << DOCKS || self.panels.bottom_tab > 7 {
            return Err(SessionError::Invalid("panel tab out of range"));
        }
        for tab in &self.tabs {
            if tab.path.as_os_str().is_empty() {
                return Err(SessionError::Invalid("tab without path"));
            }
        }
        for buffer in &self.unsaved {
            if buffer
                .path
                .as_ref()
                .is_some_and(|path| path.as_os_str().is_empty())
            {
                return Err(SessionError::Invalid("unsaved buffer with empty path"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("oxi-session-{name}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_preserves_tabs_and_panels() {
        let mut workspace = Workspace::new();
        workspace.tabs.push(WorkspaceTab {
            path: PathBuf::from("/tmp/a.tex"),
            line: 12,
            col: 4,
            sheet: true,
        });
        workspace.active = 0;
        workspace.panels.bottom_open = true;
        workspace.panels.bottom_tab = 2;
        let json = workspace.to_json();
        assert_eq!(Workspace::from_json(json.as_bytes()).unwrap(), workspace);
    }

    #[test]
    fn unsaved_buffers_round_trip() {
        let mut workspace = Workspace::new();
        workspace.unsaved.push(UnsavedContent {
            content: "non salvato\n".to_string(),
            path: None,
            spreadsheet_source: None,
            odt_source: None,
            line: 1,
            col: 0,
        });
        let json = workspace.to_json();
        assert_eq!(Workspace::from_json(json.as_bytes()).unwrap(), workspace);
    }

    #[test]
    fn missing_file_is_an_empty_workspace() {
        let dir = temp_dir("missing");
        let workspace = Workspace::load_or_default(dir.join("nope.json")).unwrap();
        assert!(workspace.tabs.is_empty());
        assert_eq!(workspace.schema, WORKSPACE_SCHEMA);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn future_schema_is_rejected() {
        let bad = br#"{"schema": 2, "tabs": []}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn active_index_must_exist() {
        let bad = br#"{"schema":1,"active":3,"tabs":[{"path":"/tmp/a"}]}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn docks_start_closed_and_remember_side() {
        let old = br#"{"schema":1,"tabs":[],"panels":{"left_open":true,"left_tab":4}}"#;
        let mut panels = Workspace::from_json(old).unwrap().panels;
        assert_eq!(panels.docks_open, 0);
        assert!(panels.dock_on_right(1) && !panels.dock_on_right(0));
        panels.set_dock(4, true);
        panels.set_dock_side(4, true);
        assert!(panels.dock_open(4) && panels.dock_on_right(4));
        panels.set_dock(4, false);
        assert!(!panels.dock_open(4));
        let bad = br#"{"schema":1,"tabs":[],"panels":{"docks_open":5000}}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn save_creates_backup_and_is_atomic() {
        let dir = temp_dir("save");
        let path = dir.join("session.json");
        let mut first = Workspace::new();
        first.tabs.push(WorkspaceTab::new("/tmp/a.tex"));
        first.save(&path).unwrap();
        let mut second = first.clone();
        second.active = 0;
        second.panels.bottom_open = true;
        second.save(&path).unwrap();

        assert!(path.with_file_name("session.json.bak").is_file());
        assert_eq!(Workspace::load_or_default(&path).unwrap(), second);
        assert!(fs::read_dir(&dir).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".tmp-")
        }));
        fs::remove_dir_all(dir).unwrap();
    }
}
