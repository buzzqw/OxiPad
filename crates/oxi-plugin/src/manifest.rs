//! Manifest dichiarativo di un plugin.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const API_VERSION: u32 = 1;
/// ABI 2: importa gli host import `fs_read`/`fs_write`/`http_get`/`spawn`.
pub const API_VERSION_2: u32 = 2;
/// ABI 3: in più `http_post` e `ai_chat` (con capability `ai` dedicata
/// e configurazione AI fornita solo dall'host, mai dal guest).
pub const API_VERSION_3: u32 = 3;

/// Permesso dichiarato. Le capability non dichiarate non sono visibili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    Fs,
    Net,
    Process,
    Ai,
}

impl Capability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fs => "fs",
            Self::Net => "net",
            Self::Process => "process",
            Self::Ai => "ai",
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
    /// Widget dichiarativi (renderizzati dal desktop, non pixel).
    #[serde(default)]
    pub widgets: Vec<PanelWidget>,
}

/// Widget di un pannello dichiarativo. I bottoni invocano un comando
/// del manifest ricevendo i valori correnti come `params` JSON:
/// `{"inputs": {id: testo}, "checks": {id: bool}}` negli argomenti.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PanelWidget {
    Label {
        text: String,
    },
    Button {
        command: String,
        label: String,
    },
    Input {
        id: String,
        #[serde(default)]
        placeholder: String,
    },
    Checkbox {
        id: String,
        label: String,
        #[serde(default)]
        default: bool,
    },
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
    /// Facoltativi, per la Gestione plugin.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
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
        if !(API_VERSION..=API_VERSION_3).contains(&self.api) {
            return Err(crate::PluginError::Manifest(format!(
                "api {} non supportata (attesa {API_VERSION}..{API_VERSION_3})",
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
        let mut panel_ids = std::collections::HashSet::new();
        for panel in &self.panels {
            if panel.id.trim().is_empty() || !panel_ids.insert(panel.id.clone()) {
                return Err(crate::PluginError::Manifest(format!(
                    "pannello duplicato o senza id: {}",
                    panel.id
                )));
            }
            let mut widget_ids = std::collections::HashSet::new();
            for widget in &panel.widgets {
                match widget {
                    PanelWidget::Label { .. } => {}
                    PanelWidget::Button { command, .. } => {
                        if !ids.contains(command) {
                            return Err(crate::PluginError::Manifest(format!(
                                "pannello {}: bottone verso comando sconosciuto {}",
                                panel.id, command
                            )));
                        }
                    }
                    PanelWidget::Input { id, .. } | PanelWidget::Checkbox { id, .. } => {
                        if id.trim().is_empty() || !widget_ids.insert(id.clone()) {
                            return Err(crate::PluginError::Manifest(format!(
                                "pannello {}: widget duplicato o senza id: {}",
                                panel.id, id
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Aggiunge pannelli dichiarativi (builder per i plugin integrati).
    #[must_use]
    pub fn with_panels(mut self, panels: Vec<PluginPanel>) -> Self {
        self.panels = panels;
        self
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
            description: String::new(),
            author: "OxiPad".to_string(),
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
    #[test]
    fn parses_panel_widgets_and_validates_refs() {
        let text = r#"
schema = 1
id = "oxipad.demo"
name = "Demo"
version = "0.1.0"
api = 2
[[commands]]
id = "go"
title = "Go"
[[panels]]
id = "main"
title = "Pannello"
[[panels.widgets]]
type = "label"
text = "Scegli"
[[panels.widgets]]
type = "input"
id = "query"
placeholder = "Testo"
[[panels.widgets]]
type = "checkbox"
id = "flag"
label = "Attiva"
default = true
[[panels.widgets]]
type = "button"
command = "go"
label = "Esegui"
"#;
        let manifest = Manifest::parse(text).unwrap();
        assert_eq!(manifest.panels.len(), 1);
        assert_eq!(manifest.panels[0].widgets.len(), 4);

        // Bottone verso comando sconosciuto: rifiuto in validate.
        let bad = text.replace("command = \"go\"", "command = \"nope\"");
        assert!(Manifest::parse(&bad).is_err());

        // Id widget duplicato: rifiuto.
        let dup = text.replace("id = \"flag\"", "id = \"query\"");
        assert!(Manifest::parse(&dup).is_err());

        // Manifest storico senza widgets: continua a parsare.
        let legacy = text.replace(
            "[[panels.widgets]]\ntype = \"label\"\ntext = \"Scegli\"\n",
            "",
        );
        assert!(Manifest::parse(&legacy).is_ok());
    }
}
