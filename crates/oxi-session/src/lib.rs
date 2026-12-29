//! Read-only reader/validator for the upstream 2.3.0 `session.json`.
//!
//! D-01 (user formats) is still open: this crate **never writes** a session.
//! It mirrors `core/session.py::_valid_session` and `_valid_tiling_layout` so
//! the desktop frontend can show what the 2.3.0 would restore without
//! committing to a new format.
//!
//! ```no_run
//! let session = oxi_session::Session::load("/path/session.json")?;
//! for tab in &session.tabs { println!("{}", tab.path.display()); }
//! # Ok::<(), oxi_session::SessionError>(())
//! ```

#![forbid(unsafe_code)]

pub mod workspace;

pub use workspace::{
    BOTTOM_PANELS, DockArea, DockAreaState, DockGroup, DockLayout, FileEdits, PANEL_CHARACTER,
    PANEL_FIND, PANEL_PREVIEW, PANEL_REFCHECK, PANELS_TOTAL, Panels, UnsavedContent,
    WORKSPACE_SCHEMA, Workspace, WorkspaceTab, bottom_tab_of, panel_of_bottom_tab,
};

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Maximum depth accepted for the tiling layout (same as Python).
pub const MAX_TILING_DEPTH: usize = 24;

#[derive(Debug)]
pub enum SessionError {
    Io(io::Error),
    Json(serde_json::Error),
    Invalid(&'static str),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "session I/O: {error}"),
            Self::Json(error) => write!(f, "session JSON: {error}"),
            Self::Invalid(reason) => write!(f, "invalid session: {reason}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<io::Error> for SessionError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for SessionError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// A file tab saved by the 2.3.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabEntry {
    pub path: PathBuf,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
    #[serde(default)]
    pub encoding: Option<String>,
    #[serde(default)]
    pub tile: Option<String>,
}

/// A spreadsheets tab saved by the 2.3.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpreadsheetEntry {
    pub path: PathBuf,
    #[serde(default)]
    pub delimiter: Option<String>,
    #[serde(default)]
    pub encoding: Option<String>,
    #[serde(default)]
    pub first_row_header: Option<bool>,
}

/// An unsaved buffer saved by the 2.3.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsavedBuffer {
    pub buffer_file: String,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
    #[serde(default)]
    pub encoding: Option<String>,
    #[serde(default)]
    pub tile: Option<String>,
}

/// Recursive tiling layout.  `sizes` is empty or has two positive entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Layout {
    Leaf {
        #[serde(default)]
        id: Option<String>,
    },
    Branch {
        orientation: Orientation,
        #[serde(default)]
        sizes: Vec<u32>,
        children: Vec<Layout>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// The subset of `session.json` the 2.3.0 validates and restores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Session {
    #[serde(default)]
    pub current_index: u32,
    #[serde(default)]
    pub current_tile: Option<String>,
    #[serde(default)]
    pub layout: Option<Layout>,
    #[serde(default)]
    pub tabs: Vec<TabEntry>,
    #[serde(default)]
    pub spreadsheets: Vec<SpreadsheetEntry>,
    #[serde(default)]
    pub unsaved_buffers: Vec<UnsavedBuffer>,
}

impl Session {
    /// Reads and validates `path` like `load_json(..., validate=_valid_session)`.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SessionError> {
        let data = std::fs::read(path)?;
        Self::from_json(&data)
    }

    /// Parses and validates JSON bytes.
    pub fn from_json(bytes: &[u8]) -> Result<Self, SessionError> {
        let session: Self = serde_json::from_slice(bytes)?;
        session.validate()?;
        Ok(session)
    }

    fn validate(&self) -> Result<(), SessionError> {
        if let Some(layout) = &self.layout {
            validate_layout(layout, 0)?;
        }
        for tab in &self.tabs {
            if tab.path.as_os_str().is_empty() {
                return Err(SessionError::Invalid("tab without path"));
            }
        }
        for entry in &self.spreadsheets {
            if entry.path.as_os_str().is_empty() {
                return Err(SessionError::Invalid("spreadsheet without path"));
            }
        }
        for entry in &self.unsaved_buffers {
            if entry.buffer_file.is_empty() {
                return Err(SessionError::Invalid("buffer without file"));
            }
        }
        Ok(())
    }

    /// Tile ids in document order, useful to map tabs to leaves.
    pub fn tile_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        if let Some(layout) = &self.layout {
            collect_ids(layout, &mut ids);
        }
        ids
    }
}

fn validate_layout(node: &Layout, depth: usize) -> Result<(), SessionError> {
    if depth > MAX_TILING_DEPTH {
        return Err(SessionError::Invalid("tiling layout too deep"));
    }
    match node {
        Layout::Leaf { id } => {
            if id.as_deref().is_some_and(str::is_empty) {
                return Err(SessionError::Invalid("empty tile id"));
            }
        }
        Layout::Branch {
            sizes, children, ..
        } => {
            if !sizes.is_empty() && (sizes.len() != 2 || sizes.contains(&0)) {
                return Err(SessionError::Invalid("invalid tiling sizes"));
            }
            if children.len() != 2 {
                return Err(SessionError::Invalid("branch without two children"));
            }
            for child in children {
                validate_layout(child, depth + 1)?;
            }
        }
    }
    Ok(())
}

fn collect_ids(node: &Layout, ids: &mut Vec<String>) {
    match node {
        Layout::Leaf { id: Some(id) } => ids.push(id.clone()),
        Layout::Leaf { id: None } => {}
        Layout::Branch { children, .. } => {
            for child in children {
                collect_ids(child, ids);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        r#"{
            "current_index": 1,
            "current_tile": "t1",
            "layout": {"type": "branch", "orientation": "horizontal", "sizes": [50, 50],
                       "children": [{"type": "leaf", "id": "t0"}, {"type": "leaf", "id": "t1"}]},
            "tabs": [{"path": "/tmp/a.tex", "line": 3, "col": 2, "encoding": "UTF-8", "tile": "t0"}],
            "spreadsheets": [{"path": "/tmp/b.csv", "delimiter": ",", "first_row_header": true}],
            "unsaved_buffers": [{"buffer_file": "buffer_x.txt", "line": 1, "col": 0}]
        }"#
    }

    #[test]
    fn parses_the_real_shape() {
        let session = Session::from_json(sample().as_bytes()).unwrap();
        assert_eq!(session.current_index, 1);
        assert_eq!(session.tabs[0].line, 3);
        assert_eq!(session.tile_ids(), vec!["t0", "t1"]);
    }

    #[test]
    fn rejects_branch_with_one_child() {
        let bad = r#"{"layout": {"type":"branch","orientation":"vertical","children":[{"type":"leaf"}]}}"#;
        assert!(Session::from_json(bad.as_bytes()).is_err());
    }

    #[test]
    fn rejects_bad_sizes() {
        let bad = r#"{"layout": {"type":"branch","orientation":"vertical","sizes":[0,1],"children":[{"type":"leaf"},{"type":"leaf"}]}}"#;
        assert!(Session::from_json(bad.as_bytes()).is_err());
    }

    #[test]
    fn rejects_deep_layout() {
        let mut node = String::from(r#"{"type":"leaf"}"#);
        for _ in 0..MAX_TILING_DEPTH + 2 {
            node = format!(
                r#"{{"type":"branch","orientation":"horizontal","children":[{node},{{"type":"leaf"}}]}}"#
            );
        }
        let json = format!(r#"{{"layout":{node}}}"#);
        assert!(Session::from_json(json.as_bytes()).is_err());
    }

    #[test]
    fn accepts_empty_session() {
        assert_eq!(Session::from_json(b"{}").unwrap(), Session::default());
    }
}
