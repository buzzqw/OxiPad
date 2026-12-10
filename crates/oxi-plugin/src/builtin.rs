//! Plugin integrati in Rust, dietro la stessa interfaccia di quelli esterni.

use serde_json::{Value, json};

use crate::PluginError;
use crate::manifest::{Manifest, PluginCommand};

/// Interfaccia comune ai plugin integrati.
pub trait BuiltinPlugin: Send + Sync {
    fn manifest(&self) -> &Manifest;
    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError>;
}

/// Trasformazioni di testo comuni.
pub struct TextToolsPlugin {
    manifest: Manifest,
}

impl Default for TextToolsPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl TextToolsPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.text",
                "Text tools",
                vec![
                    command("sort_lines", "Ordina righe"),
                    command("unique_lines", "Righe uniche"),
                    command("trim_trailing", "Rimuovi spazi finali"),
                    command("uppercase", "Maiuscolo"),
                    command("lowercase", "Minuscolo"),
                    command("base64_encode", "Codifica Base64"),
                    command("base64_decode", "Decodifica Base64"),
                ],
                vec![],
            ),
        }
    }
}

fn text_arg(args: &Value) -> Result<&str, PluginError> {
    args.get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| PluginError::Protocol("argomento `text` mancante".into()))
}

impl BuiltinPlugin for TextToolsPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        use base64::Engine as _;
        let text = text_arg(args)?;
        let replacement = match command {
            "sort_lines" => {
                let mut lines: Vec<&str> = text.lines().collect();
                lines.sort_unstable();
                lines.join("\n")
            }
            "unique_lines" => {
                let mut seen = std::collections::HashSet::new();
                text.lines()
                    .filter(|line| seen.insert(*line))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            "trim_trailing" => text
                .lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n"),
            "uppercase" => text.to_uppercase(),
            "lowercase" => text.to_lowercase(),
            "base64_encode" => base64::engine::general_purpose::STANDARD.encode(text),
            "base64_decode" => {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(text.trim())
                    .map_err(|_| PluginError::Protocol("Base64 non valido".into()))?;
                String::from_utf8(bytes)
                    .map_err(|_| PluginError::Protocol("Base64 non UTF-8".into()))?
            }
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        Ok(json!({ "replacement": replacement }))
    }
}

/// Cifratura/decifratura AEAD con la stessa busta della 2.3.0.
pub struct EncryptPlugin {
    manifest: Manifest,
}

impl Default for EncryptPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl EncryptPlugin {
    pub fn new() -> Self {
        let command = |id: &str, title: &str| PluginCommand {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            takes_selection: true,
        };
        Self {
            manifest: Manifest::builtin(
                "oxipad.encrypt",
                "Encrypt",
                vec![
                    command("encrypt", "Cifra selezione"),
                    command("decrypt", "Decifra selezione"),
                ],
                vec![],
            ),
        }
    }
}

impl BuiltinPlugin for EncryptPlugin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError> {
        let text = text_arg(args)?;
        let password = args
            .get("password")
            .and_then(Value::as_str)
            .ok_or_else(|| PluginError::Protocol("argomento `password` mancante".into()))?;
        let replacement = match command {
            "encrypt" => oxi_crypto::encrypt(oxi_crypto::Algorithm::AesGcm, text, password),
            "decrypt" => {
                let result = if text.contains(":AGCM") {
                    oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password)
                } else {
                    oxi_crypto::decrypt(oxi_crypto::Algorithm::ChaCha20, text, password).or_else(
                        |_| oxi_crypto::decrypt(oxi_crypto::Algorithm::AesGcm, text, password),
                    )
                };
                result.map_err(|error| PluginError::Protocol(error.to_string()))?
            }
            other => {
                return Err(PluginError::Protocol(format!(
                    "comando sconosciuto: {other}"
                )));
            }
        };
        Ok(json!({ "replacement": replacement }))
    }
}

/// Registro dei plugin integrati.
pub struct BuiltinRegistry {
    plugins: Vec<Box<dyn BuiltinPlugin>>,
}

impl Default for BuiltinRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinRegistry {
    pub fn new() -> Self {
        Self {
            plugins: vec![
                Box::new(TextToolsPlugin::new()),
                Box::new(EncryptPlugin::new()),
            ],
        }
    }

    pub fn plugins(&self) -> impl Iterator<Item = &dyn BuiltinPlugin> {
        self.plugins.iter().map(Box::as_ref)
    }

    pub fn find(&self, plugin_id: &str) -> Option<&dyn BuiltinPlugin> {
        self.plugins
            .iter()
            .find(|plugin| plugin.manifest().id == plugin_id)
            .map(Box::as_ref)
    }

    pub fn run(&self, plugin_id: &str, command: &str, args: &Value) -> Result<Value, PluginError> {
        self.find(plugin_id)
            .ok_or_else(|| PluginError::Protocol(format!("plugin sconosciuto: {plugin_id}")))?
            .call(command, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_tools_transform_selection() {
        let plugin = TextToolsPlugin::new();
        assert_eq!(
            plugin
                .call("sort_lines", &json!({"text": "b\na\nc"}))
                .unwrap(),
            json!({"replacement": "a\nb\nc"})
        );
        assert_eq!(
            plugin
                .call("unique_lines", &json!({"text": "a\nb\na"}))
                .unwrap(),
            json!({"replacement": "a\nb"})
        );
        let encoded = plugin
            .call("base64_encode", &json!({"text": "città"}))
            .unwrap();
        let encoded = encoded["replacement"].as_str().unwrap();
        assert_eq!(
            plugin
                .call("base64_decode", &json!({"text": encoded}))
                .unwrap(),
            json!({"replacement": "città"})
        );
    }

    #[test]
    fn encrypt_round_trip_through_the_plugin() {
        let plugin = EncryptPlugin::new();
        let encrypted = plugin
            .call("encrypt", &json!({"text": "segretò", "password": "pw"}))
            .unwrap();
        let envelope = encrypted["replacement"].as_str().unwrap();
        assert!(envelope.contains("AGCM"));
        assert_eq!(
            plugin
                .call("decrypt", &json!({"text": envelope, "password": "pw"}))
                .unwrap(),
            json!({"replacement": "segretò"})
        );
        assert!(
            plugin
                .call(
                    "decrypt",
                    &json!({"text": envelope, "password": "sbagliata"})
                )
                .is_err()
        );
    }

    #[test]
    fn registry_exposes_builtin_manifests() {
        let registry = BuiltinRegistry::new();
        assert!(registry.find("oxipad.text").is_some());
        assert!(registry.find("oxipad.encrypt").is_some());
        assert!(
            registry
                .find("oxipad.encrypt")
                .unwrap()
                .manifest()
                .capabilities
                .is_empty()
        );
        assert_eq!(
            registry
                .run("oxipad.text", "uppercase", &json!({"text": "ciao"}))
                .unwrap(),
            json!({"replacement": "CIAO"})
        );
    }
}
