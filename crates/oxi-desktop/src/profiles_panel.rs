//! Bozza modificabile del gestore «Profili di compilazione…».
//!
//! La UI iced lavora su stringhe (campi di testo); questa struttura fa da
//! ponte verso il modello tipizzato di `oxi_build::profiles` e valida i campi
//! prima del salvataggio.

use std::collections::BTreeMap;

use oxi_build::profiles::{BuildProfile, PipelineStep};

/// Campo del profilo modificato dall'utente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileField {
    Name,
    Extensions,
    Compile,
    Run,
    Build,
    OutputDirectory,
    Ramdisk,
    ErrorParser,
    ErrorRegex,
    ErrorFileGroup,
    ErrorLineGroup,
    ErrorColumnGroup,
    BibBackend,
    Env,
    PreHook,
    PostHook,
    Pipeline,
}

/// Bozza di un profilo nel gestore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileDraft {
    pub name: String,
    pub extensions: String,
    pub compile: String,
    pub run: String,
    pub build: String,
    pub output_directory: String,
    pub error_parser: String,
    pub error_regex: String,
    pub error_file_group: String,
    pub error_line_group: String,
    pub error_column_group: String,
    pub bib_backend: String,
    pub env: String,
    pub pre_hook: String,
    pub post_hook: String,
    pub pipeline: String,
    pub ramdisk: bool,
    extra: BTreeMap<String, serde_json::Value>,
}

impl ProfileDraft {
    /// Bozza vuota per «Nuovo».
    #[must_use]
    pub fn empty(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            extensions: String::new(),
            compile: String::new(),
            run: String::new(),
            build: String::new(),
            output_directory: String::new(),
            error_parser: String::new(),
            error_regex: String::new(),
            error_file_group: "1".to_string(),
            error_line_group: "2".to_string(),
            error_column_group: "0".to_string(),
            bib_backend: "auto".to_string(),
            env: String::new(),
            pre_hook: String::new(),
            post_hook: String::new(),
            pipeline: String::new(),
            ramdisk: false,
            extra: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn from_profile(profile: &BuildProfile) -> Self {
        let env = profile
            .env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let pipeline = profile
            .pipeline
            .iter()
            .map(|step| {
                format!(
                    "{} | {} | {}",
                    step.name,
                    step.cmd,
                    if step.stop_on_error { "true" } else { "false" }
                )
            })
            .collect::<Vec<_>>()
            .join(" ; ");
        Self {
            name: profile.name.clone(),
            extensions: profile.extensions.join(" "),
            compile: profile.compile.clone(),
            run: profile.run.clone(),
            build: profile.build.clone(),
            output_directory: profile.output_directory.clone(),
            error_parser: profile.error_parser.clone(),
            error_regex: profile.error_regex.clone(),
            error_file_group: profile.error_file_group.to_string(),
            error_line_group: profile.error_line_group.to_string(),
            error_column_group: profile.error_column_group.to_string(),
            bib_backend: profile.bib_backend.clone(),
            env,
            pre_hook: profile.pre_hook.clone(),
            post_hook: profile.post_hook.clone(),
            pipeline,
            ramdisk: profile.ramdisk,
            extra: profile.extra.clone(),
        }
    }

    /// Converte la bozza nel modello, validando nome, estensioni, gruppi e
    /// regex. `Err` contiene un messaggio leggibile per la statusbar.
    pub fn to_profile(&self) -> Result<BuildProfile, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Il nome del profilo non può essere vuoto".to_string());
        }
        let extensions: Vec<String> = self
            .extensions
            .split([' ', '\t', ';', ','])
            .map(str::trim)
            .filter(|extension| !extension.is_empty())
            .map(|extension| {
                let lower = extension.to_lowercase();
                if lower.starts_with('.') {
                    lower
                } else {
                    format!(".{lower}")
                }
            })
            .collect();
        let group = |value: &str, label: &str, max: usize| -> Result<usize, String> {
            value
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("{label} deve essere un numero"))
                .and_then(|value| {
                    if value <= max {
                        Ok(value)
                    } else {
                        Err(format!("{label} deve essere tra 0 e {max}"))
                    }
                })
        };
        let error_file_group = group(&self.error_file_group, "Gruppo file", 9)?;
        let error_line_group = group(&self.error_line_group, "Gruppo riga", 9)?;
        let error_column_group = group(&self.error_column_group, "Gruppo colonna", 9)?;
        if !self.error_regex.trim().is_empty() {
            regex::Regex::new(self.error_regex.trim())
                .map_err(|error| format!("Regex errori non valida: {error}"))?;
        }
        let mut env = BTreeMap::new();
        for line in self.env.split(['\n', ';']) {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("Riga env non valida (manca '='): {line}"));
            };
            let key = key.trim();
            if key.is_empty() {
                return Err(format!("Riga env senza nome: {line}"));
            }
            env.insert(key.to_string(), value.trim().to_string());
        }
        let mut pipeline = Vec::new();
        for line in self.pipeline.split(['\n', ';']) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('|').map(str::trim).collect();
            if parts.len() < 2 || parts[1].is_empty() {
                return Err(format!("Passo pipeline non valido: {line}"));
            }
            let stop = parts
                .get(2)
                .map(|value| !matches!(value.to_lowercase().as_str(), "false" | "0" | "no"))
                .unwrap_or(true);
            pipeline.push(PipelineStep {
                name: if parts[0].is_empty() {
                    "Passo".to_string()
                } else {
                    parts[0].to_string()
                },
                cmd: parts[1].to_string(),
                stop_on_error: stop,
            });
        }
        let bib_backend = match self.bib_backend.trim().to_lowercase().as_str() {
            "" | "auto" => "auto".to_string(),
            "bibtex" => "bibtex".to_string(),
            "biber" => "biber".to_string(),
            "none" => "none".to_string(),
            other => return Err(format!("Backend bibliografico sconosciuto: {other}")),
        };
        Ok(BuildProfile {
            name: name.to_string(),
            extensions,
            compile: self.compile.trim().to_string(),
            run: self.run.trim().to_string(),
            build: self.build.trim().to_string(),
            error_parser: self.error_parser.trim().to_lowercase(),
            error_regex: self.error_regex.trim().to_string(),
            error_file_group,
            error_line_group,
            error_column_group,
            bib_backend,
            env,
            pre_hook: self.pre_hook.trim().to_string(),
            post_hook: self.post_hook.trim().to_string(),
            pipeline,
            output_directory: self.output_directory.trim().to_string(),
            ramdisk: self.ramdisk,
            extra: self.extra.clone(),
        })
    }

    pub fn set(&mut self, field: ProfileField, value: &str) {
        match field {
            ProfileField::Name => self.name = value.to_string(),
            ProfileField::Extensions => self.extensions = value.to_string(),
            ProfileField::Compile => self.compile = value.to_string(),
            ProfileField::Run => self.run = value.to_string(),
            ProfileField::Build => self.build = value.to_string(),
            ProfileField::OutputDirectory => self.output_directory = value.to_string(),
            ProfileField::Ramdisk => self.ramdisk = value == "true",
            ProfileField::ErrorParser => self.error_parser = value.to_string(),
            ProfileField::ErrorRegex => self.error_regex = value.to_string(),
            ProfileField::ErrorFileGroup => self.error_file_group = value.to_string(),
            ProfileField::ErrorLineGroup => self.error_line_group = value.to_string(),
            ProfileField::ErrorColumnGroup => self.error_column_group = value.to_string(),
            ProfileField::BibBackend => self.bib_backend = value.to_string(),
            ProfileField::Env => self.env = value.to_string(),
            ProfileField::PreHook => self.pre_hook = value.to_string(),
            ProfileField::PostHook => self.post_hook = value.to_string(),
            ProfileField::Pipeline => self.pipeline = value.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_roundtrips_profile_fields() {
        let mut profile = BuildProfile {
            name: "Test".into(),
            extensions: vec![".py".into(), ".pyw".into()],
            compile: "python3 -m py_compile ${FILE}".into(),
            error_regex: r#"File "([^"]+)", line (\d+)"#.into(),
            ..BuildProfile::default()
        };
        profile.env.insert("MY_VAR".into(), "ciao".into());
        profile.pre_hook = "echo pre".into();
        profile.pipeline = vec![PipelineStep {
            name: "Lint".into(),
            cmd: "ruff ${FILE}".into(),
            stop_on_error: false,
        }];
        let draft = ProfileDraft::from_profile(&profile);
        let back = draft.to_profile().unwrap();
        assert_eq!(back, profile);
    }

    #[test]
    fn draft_validates_fields() {
        let mut draft = ProfileDraft::empty("X");
        draft.extensions = "py; .PYW".into();
        draft.error_file_group = "12".into();
        assert!(draft.to_profile().unwrap_err().contains("Gruppo file"));
        draft.error_file_group = "1".into();
        draft.error_regex = "([".into();
        assert!(draft.to_profile().unwrap_err().contains("Regex"));
        draft.error_regex.clear();
        draft.env = "SENZA_UGUALE".into();
        assert!(draft.to_profile().unwrap_err().contains("env"));
        draft.env.clear();
        let profile = draft.to_profile().unwrap();
        assert_eq!(profile.extensions, vec![".py", ".pyw"]);
    }

    #[test]
    fn pipeline_lines_are_parsed() {
        let mut draft = ProfileDraft::empty("X");
        draft.pipeline = "Lint | ruff ${FILE} | false\nBuild | make | true".into();
        let profile = draft.to_profile().unwrap();
        assert_eq!(profile.pipeline.len(), 2);
        assert!(!profile.pipeline[0].stop_on_error);
        assert!(profile.pipeline[1].stop_on_error);
    }
}
