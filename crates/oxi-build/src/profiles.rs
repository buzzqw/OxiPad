//! Profili di compilazione, portati da `core/build_manager.py` dell'editor di riferimento.
//!
//! Un profilo descrive come compilare, eseguire e fare una build "completa" per
//! un insieme di estensioni. I profili predefiniti sono identici a
//! `DEFAULT_PROFILES`; quelli utente vivono in `build_profiles.json` (stesso
//! formato dell'editor di riferimento, con `__order__` e `__overrides__`) e quelli di
//! progetto in `.notepadpq-build.json`.
//!
//! Il crate non esegue processi: produce comandi già espansi ed environment,
//! così il desktop resta l'unico punto che parla con il sistema operativo.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::diagnostics::strip_tex_comments;
use crate::{BuildContext, expand_shell_vars, expand_vars};

/// Nome del file di progetto compatibile con l'upstream.
pub const PROJECT_FILE: &str = ".notepadpq-build.json";

/// Nome del file utente (dentro la config dir di OxiPad).
pub const USER_FILE: &str = "build_profiles.json";

/// Azione richiesta al profilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildAction {
    Compile,
    Run,
    Build,
}

impl BuildAction {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Compile => "compile",
            Self::Run => "run",
            Self::Build => "build",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Compile => "Compila",
            Self::Run => "Esegui",
            Self::Build => "Build",
        }
    }
}

/// Un passo di pipeline (`nome | comando | stop_on_error`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PipelineStep {
    pub name: String,
    pub cmd: String,
    pub stop_on_error: bool,
}

/// Profilo di compilazione.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildProfile {
    pub name: String,
    pub extensions: Vec<String>,
    pub compile: String,
    pub run: String,
    pub build: String,
    /// `latex` per il parser del log TeX, vuoto per la regex generica.
    pub error_parser: String,
    pub error_regex: String,
    pub error_file_group: usize,
    pub error_line_group: usize,
    pub error_column_group: usize,
    /// `auto`, `bibtex`, `biber` o `none`.
    pub bib_backend: String,
    pub env: BTreeMap<String, String>,
    pub pre_hook: String,
    pub post_hook: String,
    pub pipeline: Vec<PipelineStep>,
    /// Directory degli artefatti (per `${OUTDIR}`); vuota = accanto al file.
    pub output_directory: String,
    /// Compila su tmpfs e copia fuori il risultato (solo LaTeX).
    pub ramdisk: bool,
    /// Campi sconosciuti conservati per non perderli al salvataggio.
    pub extra: BTreeMap<String, Value>,
}

impl Default for BuildProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            extensions: Vec::new(),
            compile: String::new(),
            run: String::new(),
            build: String::new(),
            error_parser: String::new(),
            error_regex: String::new(),
            error_file_group: 1,
            error_line_group: 2,
            error_column_group: 0,
            bib_backend: "auto".to_string(),
            env: BTreeMap::new(),
            pre_hook: String::new(),
            post_hook: String::new(),
            pipeline: Vec::new(),
            output_directory: String::new(),
            ramdisk: false,
            extra: BTreeMap::new(),
        }
    }
}

impl BuildProfile {
    /// Comando del profilo per l'azione richiesta (vuoto se non configurato).
    #[must_use]
    pub fn command(&self, action: BuildAction) -> &str {
        match action {
            BuildAction::Compile => &self.compile,
            BuildAction::Run => &self.run,
            BuildAction::Build => &self.build,
        }
    }

    #[must_use]
    pub fn has_action(&self, action: BuildAction) -> bool {
        !self.command(action).trim().is_empty() || !self.pipeline.is_empty()
    }

    #[must_use]
    pub fn is_latex(&self) -> bool {
        self.error_parser.eq_ignore_ascii_case("latex")
            || self
                .extensions
                .iter()
                .any(|ext| matches!(ext.as_str(), ".tex" | ".ltx" | ".latex"))
    }

    /// Estensioni normalizzate (minuscole, con punto).
    #[must_use]
    pub fn normalized_extensions(&self) -> Vec<String> {
        let mut result = Vec::new();
        for extension in &self.extensions {
            let extension = extension.trim().to_lowercase();
            if extension.is_empty() {
                continue;
            }
            let extension = if extension.starts_with('.') {
                extension
            } else {
                format!(".{extension}")
            };
            if !result.contains(&extension) {
                result.push(extension);
            }
        }
        result
    }

    /// Nome univoco con suffisso numerico se `name` esiste già.
    #[must_use]
    pub fn unique_name(name: &str, taken: impl IntoIterator<Item = String>) -> String {
        let taken: HashSet<String> = taken.into_iter().collect();
        if !taken.contains(name) {
            return name.to_string();
        }
        let mut index = 2;
        loop {
            let candidate = format!("{name} ({index})");
            if !taken.contains(&candidate) {
                return candidate;
            }
            index += 1;
        }
    }
}

/// Profili predefiniti, nell'ordine dell'editor di riferimento.
pub fn default_profiles() -> Vec<BuildProfile> {
    let mut profiles = vec![BuildProfile {
        name: "Python".to_string(),
        extensions: vec![".py".to_string()],
        run: "python3 ${FILE}".to_string(),
        error_regex: r#"File "([^"]+)", line (\d+)"#.to_string(),
        error_file_group: 1,
        error_line_group: 2,
        ..BuildProfile::default()
    }];
    profiles.push(BuildProfile {
        name: "Python (uv)".to_string(),
        extensions: vec![".py".to_string()],
        run: "uv run ${FILE}".to_string(),
        error_regex: r#"File "([^"]+)", line (\d+)"#.to_string(),
        error_file_group: 1,
        error_line_group: 2,
        ..BuildProfile::default()
    });
    profiles.push(BuildProfile {
        name: "C (gcc)".to_string(),
        extensions: vec![".c".to_string()],
        compile: "gcc -Wall -o ${DIR}/${BASENAME} ${FILE}".to_string(),
        run: "${DIR}/${BASENAME}".to_string(),
        build: "gcc -Wall -o ${DIR}/${BASENAME} ${FILE} && ${DIR}/${BASENAME}".to_string(),
        error_regex: r"([^:]+):(\d+):(\d+): (?:fatal )?(?:error|warning): (.+)".to_string(),
        error_file_group: 1,
        error_line_group: 2,
        error_column_group: 3,
        ..BuildProfile::default()
    });
    profiles.push(BuildProfile {
        name: "C++ (g++)".to_string(),
        extensions: [".cpp", ".cxx", ".cc", ".hpp", ".h"]
            .iter()
            .map(|e| (*e).to_string())
            .collect(),
        compile: "g++ -std=c++17 -Wall -o ${DIR}/${BASENAME} ${FILE}".to_string(),
        run: "${DIR}/${BASENAME}".to_string(),
        build: "g++ -std=c++17 -Wall -o ${DIR}/${BASENAME} ${FILE} && ${DIR}/${BASENAME}"
            .to_string(),
        error_regex: r"([^:]+):(\d+):(\d+): (?:fatal )?(?:error|warning): (.+)".to_string(),
        error_file_group: 1,
        error_line_group: 2,
        error_column_group: 3,
        ..BuildProfile::default()
    });

    profiles.push(BuildProfile {
        name: "CMake".to_string(),
        extensions: [
            ".c", ".cc", ".cp", ".cpp", ".cxx", ".c++", ".h", ".hh", ".hpp", ".hxx", ".h++",
        ]
        .iter()
        .map(|e| (*e).to_string())
        .collect(),
        compile: "cmake --build build".to_string(),
        run: String::new(),
        build: "cmake -S . -B build -DCMAKE_EXPORT_COMPILE_COMMANDS=ON && cmake --build build"
            .to_string(),
        error_regex: r"([^:]+):(\d+):(\d+): (?:fatal )?(?:error|warning): (.+)".to_string(),
        error_file_group: 1,
        error_line_group: 2,
        error_column_group: 3,
        ..BuildProfile::default()
    });

    let latex_ext: Vec<String> = [".tex", ".ltx", ".latex"]
        .iter()
        .map(|e| (*e).to_string())
        .collect();
    for (name, engine) in [
        ("LaTeX (pdflatex)", "pdflatex"),
        ("LaTeX (xelatex)", "xelatex"),
        ("LaTeX (lualatex)", "lualatex"),
    ] {
        let flag = match engine {
            "pdflatex" => "-pdf".to_string(),
            other => format!("-{other}"),
        };
        profiles.push(BuildProfile {
            name: name.to_string(),
            extensions: latex_ext.clone(),
            compile: format!(
                "{engine} -file-line-error -synctex=1 -interaction=nonstopmode -output-directory=${{OUTDIR}} ${{FILE}}"
            ),
            run: format!(
                "{engine} -file-line-error -synctex=1 -interaction=nonstopmode -output-directory=${{OUTDIR}} ${{FILE}}"
            ),
            build: format!(
                "latexmk {flag} -file-line-error -synctex=1 -interaction=nonstopmode -output-directory=${{OUTDIR}} ${{FILE}}"
            ),
            error_parser: "latex".to_string(),
            bib_backend: "auto".to_string(),
            ..BuildProfile::default()
        });
    }
    for (name, compile, bib) in [
        (
            "LaTeX (tectonic)",
            "tectonic --synctex --keep-logs ${FILE}",
            "none",
        ),
        ("LaTeX (arara)", "arara ${FILE}", "none"),
    ] {
        profiles.push(BuildProfile {
            name: name.to_string(),
            extensions: latex_ext.clone(),
            compile: compile.to_string(),
            run: compile.to_string(),
            build: compile.to_string(),
            error_parser: "latex".to_string(),
            bib_backend: bib.to_string(),
            ..BuildProfile::default()
        });
    }

    for (name, extensions, compile, run, build, regex, column_group) in [
        (
            "Make",
            &[][..],
            "make",
            "make run",
            "make all",
            r"([^:]+):(\d+):(\d+): (?:error|warning):",
            3,
        ),
        (
            "Bash",
            &[".sh", ".bash"][..],
            "bash -n ${FILE}",
            "bash ${FILE}",
            "bash ${FILE}",
            r"([^:]+): line (\d+):",
            0,
        ),
        (
            "JavaScript (node)",
            &[".js", ".mjs"][..],
            "",
            "node ${FILE}",
            "node ${FILE}",
            r"at .+ \(([^:]+):(\d+):(\d+)\)",
            3,
        ),
        (
            "TypeScript (tsx)",
            &[".ts", ".tsx", ".mts", ".cts"][..],
            "tsc --noEmit",
            "tsx ${FILE}",
            "tsx ${FILE}",
            r"([^(:]+)\((\d+),(\d+)\): (?:error|warning) TS\d+: (.+)",
            3,
        ),
        (
            "TypeScript (tsc)",
            &[".ts", ".tsx", ".mts", ".cts"][..],
            "tsc --noEmit",
            "node ${DIR}/${BASENAME}.js",
            "tsc",
            r"([^(:]+)\((\d+),(\d+)\): (?:error|warning) TS\d+: (.+)",
            3,
        ),
        (
            "Rust (cargo)",
            &[".rs"][..],
            "cargo build",
            "cargo run",
            "cargo build --release",
            r"--\> ([^:]+):(\d+):(\d+)",
            3,
        ),
        (
            "Go",
            &[".go"][..],
            "go build ${FILE}",
            "go run ${FILE}",
            "go build -o ${DIR}/${BASENAME} ${FILE}",
            r"([^:]+):(\d+):(\d+): (.+)",
            3,
        ),
    ] {
        profiles.push(BuildProfile {
            name: name.to_string(),
            extensions: extensions.iter().map(|e| (*e).to_string()).collect(),
            compile: compile.to_string(),
            run: run.to_string(),
            build: build.to_string(),
            error_regex: regex.to_string(),
            error_column_group: column_group,
            ..BuildProfile::default()
        });
    }
    profiles
}

/// I nomi dei profili predefiniti (per capire se un nome è di sistema).
#[must_use]
pub fn default_profile_names() -> Vec<String> {
    default_profiles()
        .into_iter()
        .map(|profile| profile.name)
        .collect()
}

#[must_use]
pub fn is_default_name(name: &str) -> bool {
    default_profiles()
        .iter()
        .any(|profile| profile.name == name)
}

/// Da dove arriva una voce mostrata nel gestore profili.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSource {
    Default,
    User,
    Project,
}

impl ProfileSource {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "predefinito",
            Self::User => "utente",
            Self::Project => "progetto",
        }
    }
}

/// Una voce del gestore: profilo + provenienza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub profile: BuildProfile,
    pub source: ProfileSource,
}

/// Store dei profili utente, con i default sempre presenti.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    path: PathBuf,
    /// Default + profili utente nell'ordine effettivo.
    profiles: Vec<BuildProfile>,
    overrides: BTreeMap<String, String>,
    /// Cambia a ogni modifica (anche fallita a metà): chi memorizza
    /// risultati derivati dallo store lo confronta per invalidarli.
    revision: u64,
}

/// Contatore globale: due store (o lo stesso dopo `reload`) non
/// condividono mai una revisione.
static STORE_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_store_revision() -> u64 {
    STORE_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl ProfileStore {
    /// Apre lo store, caricando il file se esiste. Errori di lettura non
    /// impediscono l'uso dei default.
    #[must_use]
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut store = Self {
            path,
            profiles: default_profiles(),
            overrides: BTreeMap::new(),
            revision: 0,
        };
        store.reload();
        store
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Revisione corrente: diversa dopo ogni modifica o rilettura.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Rilegge il file utente; in caso di JSON non valido mantiene i default.
    pub fn reload(&mut self) {
        self.revision = next_store_revision();
        self.profiles = default_profiles();
        self.overrides.clear();
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return;
        };
        let Ok(Value::Object(mut object)) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let order = object.remove("__order__");
        let overrides = object.remove("__overrides__");
        let defaults = default_profiles();
        for (name, value) in object {
            let Some(profile) = BuildProfile::from_json(&name, &value) else {
                continue;
            };
            if let Some(slot) = self.profiles.iter_mut().find(|p| p.name == name) {
                *slot = profile;
            } else {
                self.profiles.push(profile);
            }
        }
        if let Some(Value::Array(names)) = order {
            let mut reordered = Vec::new();
            for name in names.iter().filter_map(Value::as_str) {
                if let Some(index) = self.profiles.iter().position(|p| p.name == name) {
                    reordered.push(self.profiles.remove(index));
                }
            }
            reordered.append(&mut self.profiles);
            self.profiles = reordered;
        }
        if let Some(Value::Object(map)) = overrides {
            for (ext, name) in map {
                if let Some(name) = name.as_str() {
                    self.overrides
                        .insert(normalize_extension(&ext), name.to_string());
                }
            }
        }
        // I default non modificati devono restare presenti anche se il file
        // conteneva solo una parte di essi.
        for profile in defaults {
            if !self.profiles.iter().any(|p| p.name == profile.name) {
                self.profiles.push(profile);
            }
        }
    }

    #[must_use]
    pub fn profiles(&self) -> &[BuildProfile] {
        &self.profiles
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&BuildProfile> {
        self.profiles.iter().find(|profile| profile.name == name)
    }

    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.name.clone()).collect()
    }

    #[must_use]
    pub fn overrides(&self) -> &BTreeMap<String, String> {
        &self.overrides
    }

    /// Salva nel formato upstream: solo profili nuovi o modificati, più
    /// `__order__` e `__overrides__`.
    pub fn save(&self) -> std::io::Result<()> {
        let defaults = default_profiles();
        let mut object = Map::new();
        for profile in &self.profiles {
            let is_default = defaults.iter().find(|p| p.name == profile.name);
            match is_default {
                Some(default) if default == profile => {}
                _ => {
                    object.insert(profile.name.clone(), profile.to_json());
                }
            }
        }
        object.insert(
            "__order__".to_string(),
            Value::Array(
                self.profiles
                    .iter()
                    .map(|p| Value::String(p.name.clone()))
                    .collect(),
            ),
        );
        if !self.overrides.is_empty() {
            object.insert(
                "__overrides__".to_string(),
                Value::Object(
                    self.overrides
                        .iter()
                        .map(|(ext, name)| (ext.clone(), Value::String(name.clone())))
                        .collect(),
                ),
            );
        }
        let text =
            serde_json::to_string_pretty(&Value::Object(object)).map_err(std::io::Error::other)?;
        write_atomic(&self.path, text.as_bytes())
    }

    /// Aggiunge o sostituisce un profilo utente.
    pub fn upsert(&mut self, profile: BuildProfile) -> std::io::Result<()> {
        self.revision = next_store_revision();
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.name == profile.name) {
            *slot = profile;
        } else {
            self.profiles.push(profile);
        }
        self.save()
    }

    /// Elimina un profilo utente. I default non si eliminano (si ripristinano).
    pub fn remove(&mut self, name: &str) -> std::io::Result<bool> {
        self.revision = next_store_revision();
        if is_default_name(name) {
            return Ok(false);
        }
        let before = self.profiles.len();
        self.profiles.retain(|profile| profile.name != name);
        for value in self.overrides.values_mut() {
            if value == name {
                value.clear();
            }
        }
        self.overrides.retain(|_, value| !value.is_empty());
        let removed = before != self.profiles.len();
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// Ripristina un default modificato (o elimina un profilo utente).
    pub fn reset(&mut self, name: &str) -> std::io::Result<bool> {
        self.revision = next_store_revision();
        if let Some(default) = default_profiles().into_iter().find(|p| p.name == name) {
            if let Some(slot) = self.profiles.iter_mut().find(|p| p.name == name) {
                *slot = default;
            } else {
                self.profiles.push(default);
            }
            self.save()?;
            return Ok(true);
        }
        self.remove(name)
    }

    /// Duplica un profilo esistente con un nome libero.
    pub fn duplicate(&mut self, name: &str) -> std::io::Result<Option<BuildProfile>> {
        self.revision = next_store_revision();
        let Some(profile) = self.get(name).cloned() else {
            return Ok(None);
        };
        let mut copy = profile;
        copy.name = BuildProfile::unique_name(
            &format!("{} (copia)", name),
            self.profiles.iter().map(|p| p.name.clone()),
        );
        self.profiles.push(copy.clone());
        self.save()?;
        Ok(Some(copy))
    }

    /// Sposta un profilo di una posizione (usato dal gestore).
    pub fn move_profile(&mut self, name: &str, delta: isize) -> std::io::Result<bool> {
        self.revision = next_store_revision();
        let Some(index) = self.profiles.iter().position(|p| p.name == name) else {
            return Ok(false);
        };
        let target = index as isize + delta;
        if target < 0 || target as usize >= self.profiles.len() {
            return Ok(false);
        }
        self.profiles.swap(index, target as usize);
        self.save()?;
        Ok(true)
    }

    pub fn set_profile_override(&mut self, extension: &str, name: &str) -> std::io::Result<()> {
        self.revision = next_store_revision();
        let extension = normalize_extension(extension);
        if extension.is_empty() || name.trim().is_empty() {
            return Ok(());
        }
        self.overrides.insert(extension, name.to_string());
        self.save()
    }

    pub fn clear_profile_override(&mut self, extension: &str) -> std::io::Result<()> {
        self.revision = next_store_revision();
        let extension = normalize_extension(extension);
        if self.overrides.remove(&extension).is_some() {
            self.save()?;
        }
        Ok(())
    }

    /// Voce del gestore con provenienza progetto, utente o default.
    #[must_use]
    pub fn entries(&self, project: &BTreeMap<String, BuildProfile>) -> Vec<ProfileEntry> {
        let defaults = default_profiles();
        let mut entries = Vec::new();
        for profile in &self.profiles {
            let source = if project.contains_key(&profile.name) {
                ProfileSource::Project
            } else if let Some(default) = defaults.iter().find(|p| p.name == profile.name) {
                if default == profile {
                    ProfileSource::Default
                } else {
                    ProfileSource::User
                }
            } else {
                ProfileSource::User
            };
            if source == ProfileSource::Project {
                entries.push(ProfileEntry {
                    profile: project[&profile.name].clone(),
                    source,
                });
            } else {
                entries.push(ProfileEntry {
                    profile: profile.clone(),
                    source,
                });
            }
        }
        for (name, profile) in project {
            if !entries.iter().any(|entry| entry.profile.name == *name) {
                entries.push(ProfileEntry {
                    profile: profile.clone(),
                    source: ProfileSource::Project,
                });
            }
        }
        entries
    }

    /// Nome del profilo attivo per un file. Priorità: override per estensione,
    /// profili di progetto, profili utente/predefiniti.
    #[must_use]
    pub fn profile_for_file(
        &self,
        path: &Path,
        project: &BTreeMap<String, BuildProfile>,
    ) -> Option<String> {
        let extension = extension_of(path);
        let latex = is_latex_extension(&extension);
        let override_name = self
            .overrides
            .get(&extension)
            .or_else(|| latex.then(|| self.overrides.get(".tex")).flatten());
        if let Some(name) = override_name
            && (self.get(name).is_some() || project.contains_key(name))
        {
            return Some(name.clone());
        }
        for (name, profile) in project {
            if profile.normalized_extensions().contains(&extension) {
                return Some(name.clone());
            }
        }
        for profile in &self.profiles {
            if profile.normalized_extensions().contains(&extension) {
                return Some(profile.name.clone());
            }
        }
        None
    }

    /// Profilo per `% !TeX program` (alias pdftex/xetex/luatex/latexmk).
    #[must_use]
    pub fn profile_for_program(
        &self,
        program: &str,
        project: &BTreeMap<String, BuildProfile>,
    ) -> Option<String> {
        let lowered = program.trim().to_lowercase();
        let program = match lowered.as_str() {
            "pdftex" => "pdflatex",
            "xetex" => "xelatex",
            "luatex" => "lualatex",
            "latexmk" => "pdflatex",
            other => other,
        };
        let canonical = format!("LaTeX ({program})");
        if self.get(&canonical).is_some() || project.contains_key(&canonical) {
            return Some(canonical);
        }
        let candidates = self.profiles.iter().chain(project.values());
        for profile in candidates {
            for action in [BuildAction::Compile, BuildAction::Run, BuildAction::Build] {
                let command = profile.command(action);
                if command_is_engine(command, program) {
                    return Some(profile.name.clone());
                }
            }
        }
        None
    }

    /// Helper: comando per nome, preferendo il progetto.
    #[must_use]
    pub fn resolve_profile<'a>(
        &'a self,
        name: &str,
        project: &'a BTreeMap<String, BuildProfile>,
    ) -> Option<&'a BuildProfile> {
        project.get(name).or_else(|| self.get(name))
    }
}

fn command_is_engine(command: &str, program: &str) -> bool {
    let command = command.trim();
    if command.is_empty() {
        return false;
    }
    let first = command
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_matches(|c| c == '\'' || c == '"');
    let engine = Path::new(first)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let engine = engine.strip_suffix(".exe").unwrap_or(&engine);
    engine == program
        || (engine == "latexmk"
            && command
                .split_whitespace()
                .any(|arg| arg == format!("-{program}")))
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|extension| format!(".{}", extension.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

fn is_latex_extension(extension: &str) -> bool {
    matches!(extension, ".tex" | ".ltx" | ".latex")
}

fn normalize_extension(extension: &str) -> String {
    let extension = extension.trim().to_lowercase();
    if extension.is_empty() {
        return String::new();
    }
    if extension.starts_with('.') {
        extension
    } else {
        format!(".{extension}")
    }
}

impl BuildProfile {
    /// Profilo da un oggetto JSON (formato upstream).
    #[must_use]
    pub fn from_json(name: &str, value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let mut profile = BuildProfile {
            name: name.to_string(),
            ..BuildProfile::default()
        };
        for (key, value) in object {
            match key.as_str() {
                "extensions" => {
                    profile.extensions = string_list(value);
                }
                "compile" => profile.compile = string_value(value),
                "run" => profile.run = string_value(value),
                "build" => profile.build = string_value(value),
                "error_parser" => profile.error_parser = string_value(value),
                "error_regex" => profile.error_regex = string_value(value),
                "error_file_group" => {
                    profile.error_file_group = group_value(value, 1);
                }
                "error_line_group" => {
                    profile.error_line_group = group_value(value, 2);
                }
                "error_column_group" => {
                    profile.error_column_group = group_value(value, 0);
                }
                "bib_backend" => {
                    let backend = string_value(value);
                    if !backend.is_empty() {
                        profile.bib_backend = backend;
                    }
                }
                "env" => profile.env = env_value(value),
                "pre_hook" => profile.pre_hook = string_value(value),
                "post_hook" => profile.post_hook = string_value(value),
                "pipeline" => profile.pipeline = pipeline_value(value),
                "output_directory" | "output_dir" => {
                    profile.output_directory = string_value(value);
                }
                "ramdisk" => profile.ramdisk = value.as_bool().unwrap_or(false),
                _ => {
                    profile.extra.insert(key.clone(), value.clone());
                }
            }
        }
        Some(profile)
    }

    /// Oggetto JSON compatibile con l'upstream.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        object.insert(
            "extensions".to_string(),
            Value::Array(
                self.extensions
                    .iter()
                    .map(|extension| Value::String(extension.clone()))
                    .collect(),
            ),
        );
        for (key, value) in [
            ("compile", &self.compile),
            ("run", &self.run),
            ("build", &self.build),
        ] {
            if !value.is_empty() {
                object.insert(key.to_string(), Value::String(value.clone()));
            }
        }
        if !self.error_parser.is_empty() {
            object.insert(
                "error_parser".to_string(),
                Value::String(self.error_parser.clone()),
            );
        }
        if !self.error_regex.is_empty() {
            object.insert(
                "error_regex".to_string(),
                Value::String(self.error_regex.clone()),
            );
        }
        if self.error_file_group != 1 {
            object.insert(
                "error_file_group".to_string(),
                Value::from(self.error_file_group),
            );
        }
        if self.error_line_group != 2 {
            object.insert(
                "error_line_group".to_string(),
                Value::from(self.error_line_group),
            );
        }
        if self.error_column_group != 0 {
            object.insert(
                "error_column_group".to_string(),
                Value::from(self.error_column_group),
            );
        }
        if self.bib_backend != "auto" {
            object.insert(
                "bib_backend".to_string(),
                Value::String(self.bib_backend.clone()),
            );
        }
        if !self.env.is_empty() {
            object.insert(
                "env".to_string(),
                Value::Object(
                    self.env
                        .iter()
                        .map(|(key, value)| (key.clone(), Value::String(value.clone())))
                        .collect(),
                ),
            );
        }
        if !self.pre_hook.is_empty() {
            object.insert("pre_hook".to_string(), Value::String(self.pre_hook.clone()));
        }
        if !self.post_hook.is_empty() {
            object.insert(
                "post_hook".to_string(),
                Value::String(self.post_hook.clone()),
            );
        }
        if !self.pipeline.is_empty() {
            object.insert(
                "pipeline".to_string(),
                Value::Array(
                    self.pipeline
                        .iter()
                        .map(|step| {
                            let mut step_object = Map::new();
                            step_object
                                .insert("name".to_string(), Value::String(step.name.clone()));
                            step_object.insert("cmd".to_string(), Value::String(step.cmd.clone()));
                            step_object.insert(
                                "stop_on_error".to_string(),
                                Value::Bool(step.stop_on_error),
                            );
                            Value::Object(step_object)
                        })
                        .collect(),
                ),
            );
        }
        if !self.output_directory.is_empty() {
            object.insert(
                "output_directory".to_string(),
                Value::String(self.output_directory.clone()),
            );
        }
        if self.ramdisk {
            object.insert("ramdisk".to_string(), Value::Bool(true));
        }
        for (key, value) in &self.extra {
            object.insert(key.clone(), value.clone());
        }
        Value::Object(object)
    }
}

fn string_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn string_list(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(string_value)
            .filter(|item| !item.is_empty())
            .collect(),
        Value::String(text) => text
            .split([';', ',', ' ', '\t'])
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(ToString::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn group_value(value: &Value, default: usize) -> usize {
    value
        .as_u64()
        .map(|value| value as usize)
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .unwrap_or(default)
        .min(9)
}

fn env_value(value: &Value) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                env.insert(key.clone(), string_value(value));
            }
        }
        Value::String(text) => {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((key, value)) = line.split_once('=') {
                    env.insert(key.trim().to_string(), value.trim().to_string());
                }
            }
        }
        _ => {}
    }
    env
}

fn pipeline_value(value: &Value) -> Vec<PipelineStep> {
    let Value::Array(items) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            Some(PipelineStep {
                name: object
                    .get("name")
                    .map(string_value)
                    .unwrap_or_else(|| "Passo".to_string()),
                cmd: object.get("cmd").map(string_value).unwrap_or_default(),
                stop_on_error: object
                    .get("stop_on_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            })
        })
        .collect()
}

// ─── Progetti (.notepadpq-build.json) ────────────────────────────────────────

/// Percorso del file di progetto più vicino, risalendo le cartelle.
#[must_use]
pub fn find_project_config(file_path: &Path) -> Option<PathBuf> {
    let mut current = if file_path.is_dir() {
        file_path.to_path_buf()
    } else {
        file_path.parent()?.to_path_buf()
    };
    loop {
        let candidate = current.join(PROJECT_FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
        let parent = current.parent()?;
        if parent == current {
            return None;
        }
        current = parent.to_path_buf();
    }
}

/// Profili definiti dal progetto che contiene `file_path`.
#[must_use]
pub fn project_profiles(file_path: &Path) -> BTreeMap<String, BuildProfile> {
    let Some(path) = find_project_config(file_path) else {
        return BTreeMap::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return BTreeMap::new();
    };
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    let Some(Value::Object(profiles)) = object.get("profiles") else {
        return BTreeMap::new();
    };
    profiles
        .iter()
        .filter_map(|(name, value)| BuildProfile::from_json(name, value))
        .map(|profile| (profile.name.clone(), profile))
        .collect()
}

/// Scrive/aggiorna un profilo nel file di progetto, preservando le altre
/// chiavi (`tasks`, ecc.).
pub fn save_project_profile(config_path: &Path, profile: &BuildProfile) -> std::io::Result<()> {
    let mut root = read_project_object(config_path)?;
    let profiles = root
        .entry("profiles".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !profiles.is_object() {
        *profiles = Value::Object(Map::new());
    }
    if let Some(map) = profiles.as_object_mut() {
        map.insert(profile.name.clone(), profile.to_json());
    }
    write_project_object(config_path, &root)
}

/// Elimina un profilo dal file di progetto.
pub fn remove_project_profile(config_path: &Path, name: &str) -> std::io::Result<()> {
    let mut root = read_project_object(config_path)?;
    if let Some(profiles) = root.get_mut("profiles").and_then(Value::as_object_mut) {
        profiles.remove(name);
    }
    write_project_object(config_path, &root)
}

fn read_project_object(path: &Path) -> std::io::Result<Map<String, Value>> {
    if !path.is_file() {
        return Ok(Map::new());
    }
    let text = std::fs::read_to_string(path)?;
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) => Ok(Map::new()),
        Err(error) => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, error)),
    }
}

fn write_project_object(path: &Path, object: &Map<String, Value>) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&Value::Object(object.clone()))
        .map_err(std::io::Error::other)?;
    write_atomic(path, text.as_bytes())
}

/// Scrittura atomica: temporaneo unico con `create_new`, fsync, rename.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().map_or_else(
        || "profiles".to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = dir.join(format!(".{name}.tmp-{}-{serial}", std::process::id()));
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)?;
        #[cfg(unix)]
        std::fs::File::open(dir)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

// ─── Espansione comandi / environment ────────────────────────────────────────

/// Rileva il backend bibliografico dal contenuto LaTeX.
///
/// Segue upstream: `% !BIB program` esplicito, poi `biblatex`, poi
/// `\bibliography`/`\bibliographystyle`; altrimenti `none`.
#[must_use]
pub fn detect_bib_backend(text: &str) -> String {
    for line in text.lines().take(80) {
        let line = line.trim_start();
        let Some(comment) = line.strip_prefix('%') else {
            continue;
        };
        let Some(magic) = comment.trim_start().strip_prefix('!') else {
            continue;
        };
        let lower = magic.trim_start().to_ascii_lowercase();
        let Some(rest) = lower.strip_prefix("bib") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix("program") else {
            continue;
        };
        if !rest.chars().next().is_none_or(|character| {
            character.is_whitespace() || character == '=' || character == ':'
        }) {
            continue;
        }
        let rest = rest.trim_start_matches(|character: char| {
            character.is_whitespace() || character == '=' || character == ':'
        });
        let name = rest.split_whitespace().next().unwrap_or_default();
        if matches!(name, "bibtex" | "biber") {
            return name.to_string();
        }
    }
    let lower = strip_tex_comments(text).to_lowercase();
    let mut rest = lower.as_str();
    while !rest.is_empty() {
        let next = [
            ("\\usepackage", rest.find("\\usepackage")),
            ("\\requirepackage", rest.find("\\requirepackage")),
        ]
        .into_iter()
        .filter_map(|(command, position)| position.map(|position| (position, command)))
        .min_by_key(|(position, _)| *position);
        let Some((index, command)) = next else {
            break;
        };
        let after = &rest[index + command.len()..];
        let after = after.trim_start();
        let (options, after_options) = if let Some(bracket) = after.strip_prefix('[') {
            match bracket.split_once(']') {
                Some((options, tail)) => (options, tail.trim_start()),
                None => ("", ""),
            }
        } else {
            ("", after)
        };
        let packages = after_options
            .strip_prefix('{')
            .and_then(|block| block.split_once('}'))
            .map(|(list, _)| list)
            .unwrap_or("");
        if packages
            .split(',')
            .any(|package| package.trim() == "biblatex")
        {
            let bibtex = options.split(',').any(|option| {
                option
                    .split_once('=')
                    .is_some_and(|(key, value)| key.trim() == "backend" && value.trim() == "bibtex")
            });
            return if bibtex {
                "bibtex".to_string()
            } else {
                "biber".to_string()
            };
        }
        rest = &rest[index + 1..];
    }
    if lower.contains("\\bibliography") || lower.contains("\\bibliographystyle") {
        return "bibtex".to_string();
    }
    "none".to_string()
}

/// Aggiunge a latexmk solo le opzioni che supporta davvero (`-bibtex` /
/// `-nobibtex`); Biber viene rilevato da latexmk dal file `.bcf`.
/// Le opzioni vanno dopo il primo token eseguibile, non dopo una sottostringa
/// contenuta in un percorso o in un'altra opzione.
#[must_use]
pub fn configure_bibliography(command: &str, backend: &str) -> String {
    let Some((end, program)) = first_token(command) else {
        return command.to_string();
    };
    let name = program.rsplit(['/', '\\']).next().unwrap_or(&program);
    let is_latexmk = {
        let lower = name.to_ascii_lowercase();
        lower == "latexmk" || lower == "latexmk.exe"
    };
    if !is_latexmk {
        return command.to_string();
    }
    let tokens = split_tokens(command).unwrap_or_else(|| {
        command
            .split_whitespace()
            .map(ToString::to_string)
            .collect()
    });
    match backend {
        "bibtex" if !tokens.iter().any(|token| token == "-bibtex") => {
            format!("{} -bibtex{}", &command[..end], &command[end..])
        }
        "none" if !tokens.iter().any(|token| token == "-nobibtex") => {
            format!("{} -nobibtex{}", &command[..end], &command[end..])
        }
        _ => command.to_string(),
    }
}

/// Primo token del comando (rispettando virgolette semplici) come
/// `(fine in byte, valore non quotato)`.
fn first_token(command: &str) -> Option<(usize, String)> {
    let bytes = command.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    if start >= bytes.len() {
        return None;
    }
    let quote = match bytes[start] {
        b'\'' | b'"' => Some(bytes[start]),
        _ => None,
    };
    let mut index = start + usize::from(quote.is_some());
    let mut value = String::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if byte == active {
                return Some((index + 1, value));
            }
            if byte == b'\\' && active == b'"' && index + 1 < bytes.len() {
                let next = command[index + 1..].chars().next()?;
                value.push(next);
                index += 1 + next.len_utf8();
                continue;
            }
        } else if byte.is_ascii_whitespace() {
            return Some((index, value));
        }
        let character = command[index..].chars().next()?;
        value.push(character);
        index += character.len_utf8();
    }
    if quote.is_some() {
        return None;
    }
    Some((index, value))
}

/// Aggiunge `-draftmode` dopo il motore diretto (`pdflatex`/`xelatex`/
/// `lualatex`). `latexmk` non ha un vero `-draftmode` (esce 12 senza
/// PDF): un comando `latexmk` viene riscritto in un singolo passaggio
/// diretto del motore scelto (`-xelatex`/`-lualatex*`/`-pdflatex*`,
/// `pdflatex` per `-pdf` o assenza), tenendo solo le opzioni del motore
/// elencate sotto e scartando le altre flag di latexmk.
#[must_use]
pub fn add_draftmode_flag(command: &str) -> String {
    let parts: Vec<&str> = command.split_whitespace().collect();
    if parts.contains(&"-draftmode") {
        return command.to_string();
    }
    if parts.first() == Some(&"latexmk") {
        let engine = if parts
            .iter()
            .any(|token| *token == "-xelatex" || token.starts_with("-xelatex="))
        {
            "xelatex"
        } else if parts.iter().any(|token| token.starts_with("-lualatex")) {
            "lualatex"
        } else {
            // `-pdflatex*`, `-pdf` o nessun motore esplicito.
            "pdflatex"
        };
        let mut kept: Vec<&str> = Vec::new();
        let mut output_dir_value: Option<usize> = None;
        let mut index = 1;
        while index < parts.len() {
            let token = parts[index];
            if token == "-output-directory" {
                kept.push(token);
                if index + 1 < parts.len() {
                    kept.push(parts[index + 1]);
                    output_dir_value = Some(index + 1);
                    index += 1;
                }
            } else if token.starts_with("-output-directory=")
                || token.starts_with("-interaction=")
                || token.starts_with("-synctex=")
                || token.starts_with("-extra-options=")
                || matches!(
                    token,
                    "-file-line-error" | "-halt-on-error" | "-shell-escape"
                )
            {
                kept.push(token);
            }
            index += 1;
        }
        let Some(file) = parts
            .iter()
            .enumerate()
            .skip(1)
            .rev()
            .find(|(index, token)| !token.starts_with('-') && output_dir_value != Some(*index))
            .map(|(_, token)| *token)
        else {
            return command.to_string();
        };
        let mut result = vec![engine, "-draftmode"];
        result.extend(kept);
        result.push(file);
        return result.join(" ");
    }
    for index in 0..parts.len() {
        if matches!(parts[index], "pdflatex" | "xelatex" | "lualatex") {
            let mut parts = parts;
            parts.insert(index + 1, "-draftmode");
            return parts.join(" ");
        }
    }
    command.to_string()
}

/// Directory di build su tmpfs per `root` (sola lettura di
/// `XDG_RUNTIME_DIR`), come l'upstream `_ramdisk_build_dir`: il tmpfs
/// rispecchia il percorso assoluto della cartella di progetto sotto
/// `$XDG_RUNTIME_DIR/oxipad-latex`. `None` se non disponibile.
#[must_use]
pub fn ramdisk_build_dir(root: &Path) -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir());
    ramdisk_build_dir_in(root, runtime)
}

/// Come [`ramdisk_build_dir`] con runtime dir esplicita (per i test).
#[must_use]
pub fn ramdisk_build_dir_in(root: &Path, runtime: Option<PathBuf>) -> Option<PathBuf> {
    let runtime = runtime?;
    if runtime.as_os_str().is_empty() {
        return None;
    }
    let parent = root.parent()?;
    let mirrored = parent.strip_prefix("/").unwrap_or(parent);
    Some(runtime.join("oxipad-latex").join(mirrored))
}

/// Comando pronto per [`crate::process`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: String,
    pub args: Vec<String>,
    /// `true` quando `program` è la shell e `args` contiene il comando.
    pub shell: bool,
    /// Riga mostrata nel pannello build.
    pub display: String,
}

/// Espande il comando del profilo per un'azione.
///
/// I profili LaTeX mantengono il comportamento a shell con path quotati (come
/// upstream); gli altri usano argv, salvo sintassi shell esplicita.
#[must_use]
pub fn launch_command(
    command: &str,
    context: &BuildContext,
    latex: bool,
    windows: bool,
) -> LaunchCommand {
    if latex {
        let expanded = expand_vars(
            command,
            &BuildContext {
                quote_paths: true,
                ..context.clone()
            },
        );
        return shell_command(expanded, windows);
    }
    if crate::command_needs_shell(command) {
        let expanded = expand_shell_vars(command, context);
        return shell_command(expanded, windows);
    }
    let tokens = split_tokens(command).unwrap_or_else(|| vec![command.to_string()]);
    let args: Vec<String> = tokens
        .iter()
        .map(|token| expand_vars(token, context))
        .collect();
    let (program, args) = args.split_first().map_or_else(
        || (String::new(), Vec::new()),
        |(program, rest)| (program.clone(), rest.to_vec()),
    );
    LaunchCommand {
        display: if args.is_empty() {
            program.clone()
        } else {
            format!("{program} {}", args.join(" "))
        },
        program,
        args,
        shell: false,
    }
}

/// Programma shell per i comandi LaTeX: `$SHELL` dell'ambiente
/// (come `core/platform.py` upstream), fallback `sh`.
#[must_use]
pub fn shell_program() -> String {
    shell_program_from(std::env::var("SHELL").ok())
}

#[must_use]
pub fn shell_program_from(shell: Option<String>) -> String {
    match shell {
        Some(shell) if !shell.trim().is_empty() => shell,
        _ => "sh".to_string(),
    }
}

fn shell_command(expanded: String, windows: bool) -> LaunchCommand {
    let (program, args) = if windows {
        ("cmd".to_string(), vec!["/C".to_string(), expanded.clone()])
    } else {
        (shell_program(), vec!["-c".to_string(), expanded.clone()])
    };
    LaunchCommand {
        program,
        args,
        shell: true,
        display: expanded,
    }
}

/// Tokenizza una riga di comando in stile POSIX (quote semplici e doppie).
#[must_use]
pub fn split_tokens(command: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = command.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(character) = chars.next() {
        match quote {
            Some(active) => {
                if character == active {
                    quote = None;
                } else if character == '\\' && active == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(character);
                }
            }
            None => match character {
                '\'' | '"' => quote = Some(character),
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                c => current.push(c),
            },
        }
    }
    if quote.is_some() {
        return None;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Some(tokens)
}

/// Variabili d'ambiente standard + env del profilo.
#[must_use]
pub fn build_env(profile: &BuildProfile, context: &BuildContext) -> Vec<(String, String)> {
    let path = context.path.as_deref();
    let file = path.map(|p| p.display().to_string()).unwrap_or_default();
    let dir = path
        .and_then(Path::parent)
        .map(|p| {
            if p.as_os_str().is_empty() {
                ".".to_string()
            } else {
                p.display().to_string()
            }
        })
        .unwrap_or_default();
    let stem = path
        .and_then(Path::file_stem)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = path
        .and_then(Path::file_name)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .and_then(Path::extension)
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    let basefile = format!("{dir}/{stem}");
    let outdir = context
        .output_dir
        .as_deref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| dir.clone());
    let root = context
        .root_file
        .as_deref()
        .or(path)
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    let standard = [
        ("FILE", file),
        ("DIR", dir),
        ("BASENAME", stem),
        ("BASEFILE", basefile),
        ("EXT", extension),
        ("FILENAME", name),
        ("OUTDIR", outdir),
        ("ROOT", root),
    ];
    let mut env = Vec::new();
    for (key, value) in &standard {
        env.push((format!("OXIPAD_{key}"), value.clone()));
        env.push((format!("NOTEPADPQ_{key}"), value.clone()));
    }
    for (key, value) in &profile.env {
        env.push((key.clone(), value.clone()));
    }
    env
}

/// Rimuove componenti `.` e `..` senza risolvere i link simbolici, per
/// confronti stabili con percorsi costruiti a mano.
#[must_use]
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("oxipad-profiles-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn draftmode_flag_matches_upstream() {
        assert_eq!(
            add_draftmode_flag("pdflatex -interaction=nonstopmode ${FILE}"),
            "pdflatex -draftmode -interaction=nonstopmode ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag("xelatex -draftmode ${FILE}"),
            "xelatex -draftmode ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag("xelatex -synctex=1 ${FILE}"),
            "xelatex -draftmode -synctex=1 ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag("lualatex -synctex=1 ${FILE}"),
            "lualatex -draftmode -synctex=1 ${FILE}"
        );
        // latexmk non ha un vero -draftmode: riscritto in un passaggio
        // diretto del motore (-pdf -> pdflatex), altre flag scartate.
        assert_eq!(
            add_draftmode_flag("latexmk -pdf ${FILE}"),
            "pdflatex -draftmode ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag("latexmk ${FILE}"),
            "pdflatex -draftmode ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag(
                "latexmk -xelatex -output-directory=DIR -interaction=nonstopmode -bibtex ${FILE}"
            ),
            "xelatex -draftmode -output-directory=DIR -interaction=nonstopmode ${FILE}"
        );
        assert_eq!(
            add_draftmode_flag("latexmk -lualatex -output-directory DIR -shell-escape ${FILE}"),
            "lualatex -draftmode -output-directory DIR -shell-escape ${FILE}"
        );
        // Idempotenza: dopo la riscrittura -draftmode è già presente.
        let rewritten = add_draftmode_flag("latexmk -pdf ${FILE}");
        assert_eq!(add_draftmode_flag(&rewritten), rewritten);
        assert_eq!(
            add_draftmode_flag("latexmk -pdf -draftmode ${FILE}"),
            "latexmk -pdf -draftmode ${FILE}"
        );
        // Senza file da compilare il comando resta invariato.
        assert_eq!(add_draftmode_flag("latexmk -pdf"), "latexmk -pdf");
        // Motori non supportati (tectonic) restano invariati.
        assert_eq!(add_draftmode_flag("tectonic ${FILE}"), "tectonic ${FILE}");
    }

    #[test]
    fn configure_bibliography_inserts_after_the_latexmk_executable() {
        assert_eq!(
            configure_bibliography("latexmk -pdf ${FILE}", "bibtex"),
            "latexmk -bibtex -pdf ${FILE}"
        );
        assert_eq!(
            configure_bibliography("latexmk -pdf ${FILE}", "none"),
            "latexmk -nobibtex -pdf ${FILE}"
        );
        assert_eq!(
            configure_bibliography("latexmk -bibtex -pdf ${FILE}", "bibtex"),
            "latexmk -bibtex -pdf ${FILE}"
        );
        assert_eq!(
            configure_bibliography("latexmk -nobibtex -pdf ${FILE}", "none"),
            "latexmk -nobibtex -pdf ${FILE}"
        );
        // La sottostringa `latexmk` in un percorso non e' il programma.
        assert_eq!(
            configure_bibliography(
                "pdflatex -output-directory=/home/latexmk/out ${FILE}",
                "bibtex"
            ),
            "pdflatex -output-directory=/home/latexmk/out ${FILE}"
        );
        assert_eq!(
            configure_bibliography("/home/latexmk/bin/tool -pdf ${FILE}", "bibtex"),
            "/home/latexmk/bin/tool -pdf ${FILE}"
        );
        assert_eq!(
            configure_bibliography(
                "latexmk -output-directory=/home/latexmk/out ${FILE}",
                "bibtex"
            ),
            "latexmk -bibtex -output-directory=/home/latexmk/out ${FILE}"
        );
        // Percorso eseguibile e quoting semplice.
        assert_eq!(
            configure_bibliography("/usr/bin/latexmk -pdf ${FILE}", "bibtex"),
            "/usr/bin/latexmk -bibtex -pdf ${FILE}"
        );
        assert_eq!(
            configure_bibliography("\"/opt/my latexmk/bin/latexmk\" -pdf ${FILE}", "bibtex"),
            "\"/opt/my latexmk/bin/latexmk\" -bibtex -pdf ${FILE}"
        );
    }

    #[test]
    fn bib_backend_detects_requirepackage_and_magic_comments() {
        assert_eq!(detect_bib_backend("\\RequirePackage{biblatex}\n"), "biber");
        assert_eq!(
            detect_bib_backend("\\RequirePackage[backend=bibtex]{biblatex}\n"),
            "bibtex"
        );
        assert_eq!(
            detect_bib_backend("  % !BIB program = biber\n\\usepackage{biblatex}\n"),
            "biber"
        );
        assert_eq!(
            detect_bib_backend("% !bib program = BIBTEX\n\\usepackage{biblatex}\n"),
            "bibtex"
        );
        // `% !TeX program` non riguarda il backend bibliografico.
        assert_eq!(detect_bib_backend("% !TeX program = xelatex\n"), "none");
    }

    #[test]
    fn bib_backend_comment_masking_handles_escapes_and_verbatim() {
        // `\\%` (due backslash, parita' pari) apre un commento.
        assert_eq!(detect_bib_backend("\\\\% \\usepackage{biblatex}\n"), "none");
        // `\%` e' un percento letterale: il comando successivo resta codice.
        assert_eq!(detect_bib_backend("\\% \\usepackage{biblatex}\n"), "biber");
        assert_eq!(
            detect_bib_backend("\\begin{verbatim}\n\\usepackage{biblatex}\n\\end{verbatim}\n"),
            "none"
        );
        assert_eq!(
            detect_bib_backend("\\begin{verbatim*}\n\\bibliography{refs}\n\\end{verbatim*}\n"),
            "none"
        );
        assert_eq!(
            detect_bib_backend("\\verb|\\usepackage{biblatex}|\n"),
            "none"
        );
    }

    #[test]
    fn shell_program_uses_env_shell_with_sh_fallback() {
        assert_eq!(shell_program_from(Some("/bin/bash".into())), "/bin/bash");
        assert_eq!(
            shell_program_from(Some("/usr/bin/fish".into())),
            "/usr/bin/fish"
        );
        assert_eq!(shell_program_from(Some("  ".into())), "sh");
        assert_eq!(shell_program_from(None), "sh");
    }

    #[test]
    fn ramdisk_dir_mirrors_project_under_runtime() {
        let root = Path::new("/home/andres/proj/main.tex");
        assert_eq!(
            ramdisk_build_dir_in(root, Some(PathBuf::from("/run/user/1000"))),
            Some(PathBuf::from(
                "/run/user/1000/oxipad-latex/home/andres/proj"
            ))
        );
        assert_eq!(ramdisk_build_dir_in(root, None), None);
    }

    #[test]
    fn defaults_match_upstream() {
        let names: Vec<String> = default_profiles().into_iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            vec![
                "Python",
                "Python (uv)",
                "C (gcc)",
                "C++ (g++)",
                "CMake",
                "LaTeX (pdflatex)",
                "LaTeX (xelatex)",
                "LaTeX (lualatex)",
                "LaTeX (tectonic)",
                "LaTeX (arara)",
                "Make",
                "Bash",
                "JavaScript (node)",
                "TypeScript (tsx)",
                "TypeScript (tsc)",
                "Rust (cargo)",
                "Go",
            ]
        );
        let store = ProfileStore::load(temp_dir("defaults").join(USER_FILE));
        let latex = store.get("LaTeX (pdflatex)").unwrap();
        assert!(latex.compile.contains("-file-line-error"));
        assert_eq!(latex.bib_backend, "auto");
        assert_eq!(latex.error_parser, "latex");
        let rust = store.get("Rust (cargo)").unwrap();
        assert_eq!(rust.build, "cargo build --release");
        assert_eq!(rust.error_column_group, 3);
        let tsx = store.get("TypeScript (tsx)").unwrap();
        assert_eq!(tsx.compile, "tsc --noEmit");
        assert_eq!(tsx.run, "tsx ${FILE}");
        assert_eq!(tsx.error_column_group, 3);
        assert!(tsx.normalized_extensions().contains(&".tsx".to_string()));
        let tsc = store.get("TypeScript (tsc)").unwrap();
        assert_eq!(tsc.build, "tsc");
        let cpp = store.get("C++ (g++)").unwrap();
        assert_eq!(cpp.error_column_group, 3);
        let cmake = store.get("CMake").unwrap();
        assert!(cmake.build.contains("CMAKE_EXPORT_COMPILE_COMMANDS=ON"));
        assert_eq!(cmake.error_column_group, 3);
        let go = store.get("Go").unwrap();
        assert_eq!(go.error_column_group, 3);
    }

    #[test]
    fn user_file_roundtrip_keeps_order_and_overrides() {
        let dir = temp_dir("roundtrip");
        let path = dir.join(USER_FILE);
        let mut store = ProfileStore::load(&path);
        let mut custom = store.get("Python").unwrap().clone();
        custom.run = "python3 -u ${FILE}".to_string();
        custom.env.insert("VIRTUAL_ENV".into(), "/tmp/venv".into());
        store.upsert(custom).unwrap();
        store.set_profile_override(".py", "Python (uv)").unwrap();
        store.move_profile("Go", -1).unwrap();

        let reloaded = ProfileStore::load(&path);
        assert_eq!(reloaded.get("Python").unwrap().run, "python3 -u ${FILE}");
        assert_eq!(
            reloaded.overrides().get(".py").map(String::as_str),
            Some("Python (uv)")
        );
        let names = reloaded.names();
        let go = names.iter().position(|name| name == "Go").unwrap();
        assert!(go < names.iter().position(|n| n == "Rust (cargo)").unwrap());

        let text = std::fs::read_to_string(&path).unwrap();
        let json: Value = serde_json::from_str(&text).unwrap();
        assert!(json.get("__order__").is_some());
        assert!(json.get("__overrides__").is_some());
        // I default non modificati non vengono duplicati.
        assert!(json.get("Bash").is_none());
    }

    #[test]
    fn project_profiles_win_and_walk_up() {
        let root = temp_dir("project");
        let chapters = root.join("book").join("chapters");
        std::fs::create_dir_all(&chapters).unwrap();
        std::fs::write(
            root.join(PROJECT_FILE),
            r#"{"profiles":{"Custom":{"extensions":[".tex"],"compile":"custom ${FILE}"}}}"#,
        )
        .unwrap();
        let file = chapters.join("cap.tex");
        std::fs::write(&file, "x").unwrap();

        let project = project_profiles(&file);
        assert!(project.contains_key("Custom"));
        assert_eq!(find_project_config(&file), Some(root.join(PROJECT_FILE)));

        let store = ProfileStore::load(root.join("cfg").join(USER_FILE));
        assert_eq!(
            store.profile_for_file(&file, &project).as_deref(),
            Some("Custom")
        );
    }

    #[test]
    fn overrides_beat_project_and_extensions() {
        let dir = temp_dir("override");
        let store = ProfileStore::load(dir.join(USER_FILE));
        let mut project = BTreeMap::new();
        let mut custom = BuildProfile {
            name: "Custom".into(),
            extensions: vec![".tex".into()],
            ..BuildProfile::default()
        };
        custom.compile = "x".into();
        project.insert("Custom".into(), custom);
        let file = dir.join("doc.tex");
        std::fs::write(&file, "").unwrap();

        let mut store = store;
        store
            .set_profile_override(".tex", "LaTeX (xelatex)")
            .unwrap();
        assert_eq!(
            store.profile_for_file(&file, &project).as_deref(),
            Some("LaTeX (xelatex)")
        );
        store.clear_profile_override(".tex").unwrap();
        assert_eq!(
            store.profile_for_file(&file, &project).as_deref(),
            Some("Custom")
        );
    }

    #[test]
    fn magic_program_alias_finds_latex_profile() {
        let store = ProfileStore::load(temp_dir("magic").join(USER_FILE));
        let project = BTreeMap::new();
        for (program, expected) in [
            ("pdftex", "LaTeX (pdflatex)"),
            ("xetex", "LaTeX (xelatex)"),
            ("luatex", "LaTeX (lualatex)"),
            ("latexmk", "LaTeX (pdflatex)"),
            ("xelatex", "LaTeX (xelatex)"),
        ] {
            assert_eq!(
                store.profile_for_program(program, &project).as_deref(),
                Some(expected)
            );
        }
    }

    #[test]
    fn project_save_preserves_tasks_and_edits_profile() {
        let dir = temp_dir("save-project");
        let path = dir.join(PROJECT_FILE);
        std::fs::write(
            &path,
            r#"{"tasks":[{"name":"t","cmd":"echo"}],"profiles":{}}"#,
        )
        .unwrap();
        let profile = BuildProfile {
            name: "Custom".into(),
            extensions: vec![".py".into()],
            run: "python3 ${FILE}".into(),
            ..BuildProfile::default()
        };
        save_project_profile(&path, &profile).unwrap();
        let project = project_profiles(&dir.join("a.py"));
        assert_eq!(project["Custom"].run, "python3 ${FILE}");
        let json: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(json.get("tasks").is_some());
        remove_project_profile(&path, "Custom").unwrap();
        assert!(project_profiles(&dir.join("a.py")).is_empty());
    }

    #[test]
    fn command_expansion_matches_upstream() {
        let store = ProfileStore::load(temp_dir("expand").join(USER_FILE));
        let context = BuildContext {
            path: Some(PathBuf::from("/home/u/doc/main.py")),
            line: 12,
            column: 4,
            output_dir: None,
            root_file: None,
            quote_paths: false,
            windows: false,
        };
        let project = BTreeMap::new();
        let cmd = store.resolve_profile("Python", &project).unwrap();
        let launch = launch_command(cmd.command(BuildAction::Run), &context, false, false);
        assert_eq!(launch.program, "python3");
        assert_eq!(launch.args, vec!["/home/u/doc/main.py"]);
        assert!(!launch.shell);

        // Spazi nel path: argv non richiede quoting.
        let context = BuildContext {
            path: Some(PathBuf::from("/home/u/a b/main.py")),
            ..context
        };
        let launch = launch_command("python3 ${FILE}", &context, false, false);
        assert_eq!(launch.args, vec!["/home/u/a b/main.py"]);
    }

    #[test]
    fn latex_commands_are_shell_expanded_and_quoted() {
        let context = BuildContext {
            path: Some(PathBuf::from("/home/u/la mia tesi/main.tex")),
            line: 1,
            column: 1,
            output_dir: Some(PathBuf::from("/home/u/la mia tesi")),
            root_file: None,
            quote_paths: false,
            windows: false,
        };
        let launch = launch_command(
            "latexmk -pdf -output-directory=${OUTDIR} ${FILE}",
            &context,
            true,
            false,
        );
        assert_eq!(launch.program, shell_program());
        assert!(launch.shell);
        let script = &launch.args[1];
        assert!(
            script.contains("'/home/u/la mia tesi/main.tex'"),
            "{script}"
        );
        assert!(script.contains("-output-directory='/home/u/la mia tesi'"));
    }

    #[test]
    fn shell_syntax_uses_shell_and_env_placeholders() {
        let context = BuildContext {
            path: Some(PathBuf::from("/tmp/a.c")),
            ..BuildContext::default()
        };
        let launch = launch_command(
            "gcc -o ${DIR}/${BASENAME} ${FILE} && ${DIR}/${BASENAME}",
            &context,
            false,
            false,
        );
        assert!(launch.shell);
        assert_eq!(launch.program, shell_program());
        assert!(launch.args[1].contains("${NOTEPADPQ_DIR}"));
    }

    #[test]
    fn env_contains_standard_and_profile_values() {
        let mut profile = BuildProfile::default();
        profile.env.insert("MY_VAR".into(), "hello".into());
        let context = BuildContext {
            path: Some(PathBuf::from("/tmp/doc.tex")),
            output_dir: Some(PathBuf::from("/tmp/out")),
            ..BuildContext::default()
        };
        let env = build_env(&profile, &context);
        let get = |key: &str| {
            env.iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(get("OXIPAD_FILE"), Some("/tmp/doc.tex"));
        assert_eq!(get("NOTEPADPQ_BASENAME"), Some("doc"));
        assert_eq!(get("NOTEPADPQ_OUTDIR"), Some("/tmp/out"));
        assert_eq!(get("MY_VAR"), Some("hello"));
    }

    #[test]
    fn profile_env_string_is_parsed() {
        let json = serde_json::json!({
            "run": "x",
            "env": "PATH=/custom:$PATH\n# commento\nMY=1\n"
        });
        let profile = BuildProfile::from_json("X", &json).unwrap();
        assert_eq!(profile.env.get("PATH").unwrap(), "/custom:$PATH");
        assert_eq!(profile.env.get("MY").unwrap(), "1");
    }

    #[test]
    fn reset_restores_default_and_delete_only_user() {
        let dir = temp_dir("reset");
        let path = dir.join(USER_FILE);
        let mut store = ProfileStore::load(&path);
        let mut python = store.get("Python").unwrap().clone();
        python.run = "custom".into();
        store.upsert(python).unwrap();
        assert_eq!(store.get("Python").unwrap().run, "custom");
        store.reset("Python").unwrap();
        assert_eq!(store.get("Python").unwrap().run, "python3 ${FILE}");
        assert!(!store.remove("Python").unwrap());
        let mut extra = BuildProfile {
            name: "Extra".into(),
            ..BuildProfile::default()
        };
        extra.run = "echo".into();
        store.upsert(extra).unwrap();
        assert!(store.remove("Extra").unwrap());
        assert!(store.get("Extra").is_none());
    }

    #[test]
    fn entries_show_source() {
        let dir = temp_dir("entries");
        let store = ProfileStore::load(dir.join(USER_FILE));
        let mut project = BTreeMap::new();
        project.insert(
            "Custom".into(),
            BuildProfile {
                name: "Custom".into(),
                ..BuildProfile::default()
            },
        );
        let entries = store.entries(&project);
        assert_eq!(entries[0].source, ProfileSource::Default);
        assert!(entries.iter().any(|entry| {
            entry.profile.name == "Custom" && entry.source == ProfileSource::Project
        }));
    }
}
