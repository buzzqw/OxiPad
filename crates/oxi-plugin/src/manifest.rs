//! Manifest dichiarativo di un plugin.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const API_VERSION: u32 = 1;
/// ABI 2: importa gli host import `fs_read`/`fs_write`/`http_get`/`spawn`.
pub const API_VERSION_2: u32 = 2;

/// Permesso dichiarato. Le capability non dichiarate non sono visibili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    Fs,
    Net,
    Process,
}

impl Capability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fs => "fs",
            Self::Net => "net",
            Self::Process => "process",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCommand {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub takes_selection: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPanel {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: u32,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub commands: Vec<PluginCommand>,
    #[serde(default)]
    pub panels: Vec<PluginPanel>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, crate::PluginError> {
        let manifest: Self = toml::from_str(text)
            .map_err(|error| crate::PluginError::Manifest(error.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), crate::PluginError> {
        if self.schema != SCHEMA_VERSION {
            return Err(crate::PluginError::Manifest(format!(
                "schema {} non supportato (atteso {SCHEMA_VERSION})",
                self.schema
            )));
        }
        if !(API_VERSION..=API_VERSION_2).contains(&self.api) {
            return Err(crate::PluginError::Manifest(format!(
                "api {} non supportata (attesa {API_VERSION} o {API_VERSION_2})",
                self.api
            )));
        }
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err(crate::PluginError::Manifest("id o nome vuoto".into()));
        }
        let mut ids = std::collections::HashSet::new();
        for command in &self.commands {
            if command.id.trim().is_empty() || !ids.insert(command.id.clone()) {
                return Err(crate::PluginError::Manifest(format!(
                    "comando duplicato o senza id: {}",
                    command.id
                )));
            }
        }
        Ok(())
    }

    pub fn can(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// Manifest per un plugin integrato (stessa forma di quelli esterni).
    pub fn builtin(
        id: &str,
        name: &str,
        commands: Vec<PluginCommand>,
        capabilities: Vec<Capability>,
    ) -> Self {
        Self {
            schema: SCHEMA_VERSION,
            id: id.to_string(),
            name: name.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            api: API_VERSION,
            capabilities,
            commands,
            panels: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"
schema = 1
id = "oxipad.text"
name = "Text tools"
version = "0.1.0"
api = 1
capabilities = ["fs"]
[[commands]]
id = "sort"
title = "Sort lines"
takes_selection = true
"#;

    #[test]
    fn parses_and_validates() {
        let manifest = Manifest::parse(OK).unwrap();
        assert_eq!(manifest.id, "oxipad.text");
        assert!(manifest.can(Capability::Fs));
        assert!(!manifest.can(Capability::Net));
        assert_eq!(manifest.commands[0].id, "sort");
    }

    #[test]
    fn rejects_unknown_api_and_duplicate_commands() {
        let bad = OK.replace("api = 1", "api = 9");
        assert!(Manifest::parse(&bad).is_err());
        let duplicate = OK.replace(
            "[[commands]]",
            "[[commands]]\nid = \"sort\"\ntitle = \"x\"\n[[commands]]",
        );
        assert!(Manifest::parse(&duplicate).is_err());
    }
}
