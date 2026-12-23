//! Parser and completion queries for TeXstudio-style `.cwl` files.
//!
//! This is a port of the pure parts of `editor/cwl.py`: reading a `.cwl` text
//! into a package, resolving `#include` graphs between packages and answering
//! the queries used by autocompletion. Reading files from disk, caching and
//! integration with the editor stay in Python; this crate only sees text.
//!
//! The format is parsed conservatively: malformed lines are skipped or reduced
//! to their command name, and nothing is ever evaluated.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

include!(concat!(env!("OUT_DIR"), "/bundled_cwl.rs"));

/// Packages parsed from the bundled corpus (`fixtures/cwl/*.cwl`).
#[must_use]
pub fn bundled_packages() -> Vec<CwlPackage> {
    BUNDLED_CWL
        .iter()
        .map(|(name, text)| parse_cwl(text, name, None))
        .collect()
}

/// Parses every `.cwl` file in `directories` (in order, files sorted by
/// name); unreadable/malformed files are skipped, like the Python loader.
#[must_use]
pub fn load_directories(directories: &[PathBuf]) -> Vec<CwlPackage> {
    let mut packages = Vec::new();
    for dir in directories {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("cwl"))
            })
            .collect();
        paths.sort();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            packages.push(parse_cwl(&text, &name, path.to_str()));
        }
    }
    packages
}

/// Model from bundled packages followed by the given directories
/// (later sources win on package collisions, as upstream).
#[must_use]
pub fn load_model(directories: &[PathBuf]) -> CwlModel {
    let mut packages = bundled_packages();
    packages.extend(load_directories(directories));
    CwlModel::from_packages(packages, &[])
}

/// One command argument as written in a CWL signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CwlArgument {
    /// Argument name, without the surrounding delimiters.
    pub name: String,
    /// Whether the argument was written in `[...]` (optional).
    pub optional: bool,
    /// Opening delimiter (`[`, `{`, `(` or `<`).
    pub opening: char,
    /// Closing delimiter (`]`, `}`, `)` or `>`).
    pub closing: char,
}

impl Default for CwlArgument {
    fn default() -> Self {
        Self {
            name: String::new(),
            optional: false,
            opening: '{',
            closing: '}',
        }
    }
}

/// A parsed command completion entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CwlCommand {
    /// Command name, including the leading backslash.
    pub name: String,
    /// Full signature as written in the file (name, star and argument groups).
    pub signature: String,
    /// Arguments in signature order.
    pub arguments: Vec<CwlArgument>,
    /// `#D{...}` description, if any.
    pub description: String,
    /// Package that owns the entry.
    pub package: String,
    /// Whether the command carried an explicit `*`.
    pub star: bool,
}

impl CwlCommand {
    /// Alias matching the terminology used by CWL files.
    #[must_use]
    pub fn command(&self) -> &str {
        &self.name
    }

    /// Safe insertion form used by the editor: `\name*` plus empty argument
    /// delimiters for every argument.
    #[must_use]
    pub fn completion(&self) -> String {
        let mut result = self.name.clone();
        if self.star {
            result.push('*');
        }
        for argument in &self.arguments {
            result.push(argument.opening);
            result.push(argument.closing);
        }
        result
    }

    /// Completion plus the `?1` priority marker and, when present, the
    /// description on a second line.
    #[must_use]
    pub fn as_api_term(&self) -> String {
        let mut result = format!("{}?1", self.completion());
        if !self.description.is_empty() {
            result.push('\n');
            result.push_str(&self.description);
        }
        result
    }
}

/// An environment supplied by a CWL package (`\begin{name}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CwlEnvironment {
    /// Environment name as written.
    pub name: String,
    /// `#D{...}` description, if any.
    pub description: String,
    /// Package that owns the environment.
    pub package: String,
}

/// Ordered `name -> variants` map. The key is the exact command name.
pub type CommandVariants = Vec<(String, Vec<CwlCommand>)>;

/// Ordered, case-folded `context -> key/value candidates` map.
pub type KeyvalEntries = Vec<(String, Vec<String>)>;

/// Ordered `include -> conditions` list. A condition prefixed with `!` is
/// negated.
pub type ConditionalIncludes = Vec<(String, Vec<String>)>;

/// All entries loaded from one package file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CwlPackage {
    /// Package name, normally the file stem.
    pub name: String,
    /// Optional source path, only carried through (the crate never reads it).
    pub source: Option<String>,
    /// Package description.
    pub description: String,
    /// First variant per command name, in insertion order.
    pub commands: Vec<CwlCommand>,
    /// Every signature per command name, in file order.
    pub variants: CommandVariants,
    /// Environments keyed (case-folded) by name.
    pub environments: Vec<CwlEnvironment>,
    /// Key/value hints keyed by case-folded context.
    pub keyvals: KeyvalEntries,
    /// Unconditional includes.
    pub includes: Vec<String>,
    /// Includes guarded by `#ifOption`/`#else`.
    pub conditional_includes: ConditionalIncludes,
}

impl CwlPackage {
    /// Create an empty package with the given name.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// First variant of an exact command name.
    #[must_use]
    pub fn command(&self, name: &str) -> Option<&CwlCommand> {
        self.commands.iter().find(|command| command.name == name)
    }

    /// All variants of an exact command name.
    #[must_use]
    pub fn variants_for(&self, name: &str) -> Option<&[CwlCommand]> {
        self.variants
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, group)| group.as_slice())
    }

    /// Environment by case-insensitive name.
    #[must_use]
    pub fn environment(&self, name: &str) -> Option<&CwlEnvironment> {
        let wanted = casefold(name);
        self.environments
            .iter()
            .find(|environment| casefold(&environment.name) == wanted)
    }

    /// Key/value hints for a case-insensitive context.
    #[must_use]
    pub fn keyval(&self, context: &str) -> Option<&[String]> {
        let wanted = casefold(context);
        self.keyvals
            .iter()
            .find(|(key, _)| *key == wanted)
            .map(|(_, entries)| entries.as_slice())
    }
}

/// Merged CWL completion data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CwlModel {
    /// Packages keyed by case-folded name, in resolution order.
    pub packages: Vec<CwlPackage>,
    /// Merged commands, keyed by exact name.
    pub commands: Vec<CwlCommand>,
    /// Merged variants, keyed by exact name.
    pub variants: CommandVariants,
    /// Merged environments, keyed by case-folded name.
    pub environments: Vec<CwlEnvironment>,
}

impl CwlModel {
    /// Sorted package names.
    #[must_use]
    pub fn package_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .packages
            .iter()
            .map(|package| package.name.as_str())
            .collect();
        names.sort_unstable();
        names
    }

    /// Package by case-insensitive name.
    #[must_use]
    pub fn package(&self, name: &str) -> Option<&CwlPackage> {
        let wanted = casefold(name);
        self.packages
            .iter()
            .find(|package| casefold(&package.name) == wanted)
    }

    /// Merged command by exact name.
    #[must_use]
    pub fn command(&self, name: &str) -> Option<&CwlCommand> {
        self.commands.iter().find(|command| command.name == name)
    }

    /// Commands of the requested packages (all packages when the list is
    /// empty), deduplicated by package, name, signature and star.
    #[must_use]
    pub fn commands_for(&self, packages: &[&str]) -> Vec<CwlCommand> {
        self.command_refs_for(packages)
            .into_iter()
            .cloned()
            .collect()
    }

    /// Like [`Self::commands_for`], borrowing the entries: completion asks on
    /// every key and cloning the whole dictionary dominated the request.
    #[must_use]
    pub fn command_refs_for(&self, packages: &[&str]) -> Vec<&CwlCommand> {
        let wanted: HashSet<String> = packages
            .iter()
            .map(|package| casefold(package.trim()))
            .collect();
        let mut commands: Vec<&CwlCommand> = Vec::new();
        for package in &self.packages {
            if wanted.is_empty() || wanted.contains(&casefold(&package.name)) {
                if package.variants.is_empty() {
                    commands.extend(&package.commands);
                } else {
                    commands.extend(package.variants.iter().flat_map(|(_, group)| group));
                }
            }
        }
        if self.variants.is_empty() {
            commands.extend(&self.commands);
        } else {
            commands.extend(self.variants.iter().flat_map(|(_, group)| group));
        }
        let from_model = commands.len()
            - if self.variants.is_empty() {
                self.commands.len()
            } else {
                self.variants.iter().map(|(_, group)| group.len()).sum()
            };
        // Few distinct packages: fold each name once, not per command.
        let mut folded: HashMap<&str, String> = HashMap::new();
        for command in &commands {
            folded
                .entry(command.package.as_str())
                .or_insert_with(|| casefold(&command.package));
        }
        let mut seen: HashSet<(&str, &str, &str, bool)> = HashSet::with_capacity(commands.len());
        commands
            .into_iter()
            .enumerate()
            .filter(|(at, command)| {
                let package = &folded[command.package.as_str()];
                (*at < from_model || wanted.is_empty() || wanted.contains(package))
                    && seen.insert((package, &command.name, &command.signature, command.star))
            })
            .map(|(_, command)| command)
            .collect()
    }

    /// Environments of the requested packages (all when the list is empty),
    /// deduplicated by package and case-insensitive name.
    #[must_use]
    pub fn environments_for(&self, packages: &[&str]) -> Vec<CwlEnvironment> {
        let wanted: HashSet<String> = packages
            .iter()
            .map(|package| casefold(package.trim()))
            .collect();
        if wanted.is_empty() {
            return self.environments.clone();
        }

        let mut environments = Vec::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        for package in &self.packages {
            if !wanted.contains(&casefold(&package.name)) {
                continue;
            }
            for environment in &package.environments {
                let key = (casefold(&environment.package), casefold(&environment.name));
                if seen.insert(key) {
                    environments.push(environment.clone());
                }
            }
        }
        for environment in &self.environments {
            let key = (casefold(&environment.package), casefold(&environment.name));
            if wanted.contains(&casefold(&environment.package)) && seen.insert(key) {
                environments.push(environment.clone());
            }
        }
        environments
    }

    /// Optional argument names and `#keyvals` hints for a command.
    #[must_use]
    pub fn option_candidates_for(&self, command: &str, packages: &[&str]) -> Vec<String> {
        let wanted: HashSet<String> = packages
            .iter()
            .map(|package| casefold(package.trim()))
            .collect();
        let command_name = casefold(command);
        let mut candidates: HashSet<String> = HashSet::new();

        let entries: Vec<&CwlCommand> = if wanted.is_empty() {
            self.commands.iter().collect()
        } else {
            self.command_refs_for(packages)
        };
        for entry in entries {
            if casefold(&entry.name) != command_name {
                continue;
            }
            for argument in &entry.arguments {
                let name = argument.name.trim().trim_matches(|c| c == '<' || c == '>');
                let folded = casefold(name);
                if !argument.optional
                    || name.is_empty()
                    || folded == "option"
                    || folded == "options"
                    || folded.ends_with("%keyvals")
                {
                    continue;
                }
                if name.ends_with('=') {
                    candidates.insert(name.to_string());
                } else {
                    candidates.insert(format!("{name}="));
                }
            }
        }

        for package in &self.packages {
            if !wanted.is_empty() && !wanted.contains(&casefold(&package.name)) {
                continue;
            }
            for (context, entries) in &package.keyvals {
                let context_name = context.split('#').next().unwrap_or(context);
                let base_context = context_name.split('/').next().unwrap_or(context_name);
                if context_name == command_name || base_context == command_name {
                    candidates.extend(entries.iter().cloned());
                }
            }
        }

        let mut result: Vec<String> = candidates.into_iter().collect();
        result.sort_unstable();
        result
    }

    /// Build a model from already parsed packages, resolving `#include`
    /// graphs exactly like the Python loader (minus disk access).
    ///
    /// `package_options` maps a package name to the options actually used by
    /// the document; it drives conditional includes.
    #[must_use]
    pub fn from_packages(packages: Vec<CwlPackage>, package_options: &[(&str, &[&str])]) -> Self {
        let options = normalize_options(package_options);

        // Later files with the same package name replace earlier ones while
        // keeping the original position, like dict assignment in Python.
        let mut ordered: Vec<CwlPackage> = Vec::new();
        for package in packages {
            if package.commands.is_empty()
                && package.environments.is_empty()
                && package.keyvals.is_empty()
                && package.description.is_empty()
                && package.includes.is_empty()
            {
                continue;
            }
            let key = casefold(&package.name);
            if let Some(slot) = ordered
                .iter_mut()
                .find(|existing| casefold(&existing.name) == key)
            {
                *slot = package;
            } else {
                ordered.push(package);
            }
        }

        let index: HashMap<String, usize> = ordered
            .iter()
            .enumerate()
            .map(|(position, package)| (casefold(&package.name), position))
            .collect();

        let mut effective: HashMap<String, CwlPackage> = HashMap::new();
        let mut effective_order: Vec<String> = Vec::new();
        let mut resolving: HashSet<String> = HashSet::new();
        for package in &ordered {
            resolve_package(
                &casefold(&package.name),
                &ordered,
                &index,
                &mut effective,
                &mut effective_order,
                &options,
                &mut resolving,
            );
        }

        let resolved_packages: Vec<CwlPackage> = effective_order
            .iter()
            .filter_map(|name| effective.get(name).cloned())
            .collect();
        let mut model = Self {
            packages: resolved_packages,
            ..Self::default()
        };

        // Merge in the original file order so later sources keep their
        // documented precedence on collisions.
        for package in &ordered {
            let name = casefold(&package.name);
            let Some(effective_package) = effective.get(&name) else {
                continue;
            };
            for command in &effective_package.commands {
                upsert_command(&mut model.commands, command.clone());
            }
            for (key, group) in &effective_package.variants {
                variants_entry(&mut model.variants, key).extend(group.iter().cloned());
            }
            for environment in &effective_package.environments {
                upsert_environment(&mut model.environments, environment.clone());
            }
        }
        model
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_package(
    name: &str,
    packages: &[CwlPackage],
    index: &HashMap<String, usize>,
    effective: &mut HashMap<String, CwlPackage>,
    effective_order: &mut Vec<String>,
    options: &HashMap<String, HashSet<String>>,
    resolving: &mut HashSet<String>,
) -> CwlPackage {
    if let Some(package) = effective.get(name) {
        return package.clone();
    }
    let Some(&position) = index.get(name) else {
        return CwlPackage::new(name);
    };
    let package = packages[position].clone();
    if !resolving.insert(name.to_string()) {
        // An include cycle: the Python loader returns the not-yet-resolved
        // package without caching it.
        return package;
    }

    let mut commands = package.commands.clone();
    let mut variants = package.variants.clone();
    let mut environments = package.environments.clone();
    let mut keyvals = package.keyvals.clone();

    let package_options = options.get(name).cloned().unwrap_or_default();
    let mut includes = package.includes.clone();
    for (raw_include, conditions) in &package.conditional_includes {
        let enabled = conditions.iter().all(|condition| {
            let negated = condition.starts_with('!');
            let base = casefold(condition.trim_start_matches('!'));
            let present = package_options.contains(&base);
            present != negated
        });
        if enabled {
            includes.push(raw_include.clone());
        }
    }

    for raw_include in includes {
        let include_name = casefold(&path_stem(&raw_include));
        if !index.contains_key(&include_name) {
            continue;
        }
        let included = resolve_package(
            &include_name,
            packages,
            index,
            effective,
            effective_order,
            options,
            resolving,
        );
        for command in included.commands {
            if !commands.iter().any(|local| local.name == command.name) {
                commands.push(CwlCommand {
                    package: package.name.clone(),
                    ..command
                });
            }
        }
        for (key, group) in included.variants {
            if variants.iter().any(|(local, _)| *local == key) {
                continue;
            }
            let group = group
                .into_iter()
                .map(|command| CwlCommand {
                    package: package.name.clone(),
                    ..command
                })
                .collect();
            variants.push((key, group));
        }
        for environment in included.environments {
            let key = casefold(&environment.name);
            if !environments
                .iter()
                .any(|local| casefold(&local.name) == key)
            {
                environments.push(CwlEnvironment {
                    package: package.name.clone(),
                    ..environment
                });
            }
        }
        for (key, entries) in included.keyvals {
            merge_keyvals(&mut keyvals, key, &entries);
        }
    }

    resolving.remove(name);
    let resolved = CwlPackage {
        commands,
        variants,
        environments,
        keyvals,
        ..package
    };
    if !effective.contains_key(name) {
        effective_order.push(name.to_string());
    }
    effective.insert(name.to_string(), resolved.clone());
    resolved
}

fn normalize_options(package_options: &[(&str, &[&str])]) -> HashMap<String, HashSet<String>> {
    let mut normalized: HashMap<String, HashSet<String>> = HashMap::new();
    for (package, values) in package_options {
        let options: HashSet<String> = values
            .iter()
            .map(|option| option.trim())
            .filter(|option| !option.is_empty())
            .map(|option| casefold(option.split('=').next().unwrap_or("")))
            .collect();
        normalized.insert(casefold(package.trim()), options);
    }
    normalized
}

fn upsert_command(commands: &mut Vec<CwlCommand>, command: CwlCommand) {
    if let Some(existing) = commands
        .iter_mut()
        .find(|existing| existing.name == command.name)
    {
        *existing = command;
    } else {
        commands.push(command);
    }
}

fn upsert_environment(environments: &mut Vec<CwlEnvironment>, environment: CwlEnvironment) {
    let key = casefold(&environment.name);
    if let Some(existing) = environments
        .iter_mut()
        .find(|existing| casefold(&existing.name) == key)
    {
        *existing = environment;
    } else {
        environments.push(environment);
    }
}

fn variants_entry<'a>(variants: &'a mut CommandVariants, key: &str) -> &'a mut Vec<CwlCommand> {
    let position = match variants.iter().position(|(existing, _)| existing == key) {
        Some(position) => position,
        None => {
            variants.push((key.to_string(), Vec::new()));
            variants.len() - 1
        }
    };
    &mut variants[position].1
}

fn merge_keyvals(keyvals: &mut KeyvalEntries, key: String, entries: &[String]) {
    if let Some((_, existing)) = keyvals.iter_mut().find(|(existing, _)| *existing == key) {
        for entry in entries {
            if !existing.contains(entry) {
                existing.push(entry.clone());
            }
        }
    } else {
        keyvals.push((key, dedup_strings(entries.iter().cloned())));
    }
}

fn finish_keyvals(contexts: &Option<Vec<String>>, entries: &[String], keyvals: &mut KeyvalEntries) {
    let Some(contexts) = contexts else {
        return;
    };
    let entries = dedup_strings(entries.iter().cloned());
    for context in contexts {
        let key = casefold(context);
        let mut merged: Vec<String> = keyvals
            .iter()
            .find(|(existing, _)| *existing == key)
            .map(|(_, existing)| existing.clone())
            .unwrap_or_default();
        merged.extend(entries.iter().cloned());
        let merged = dedup_strings(merged);
        if let Some((_, existing)) = keyvals.iter_mut().find(|(existing, _)| *existing == key) {
            *existing = merged;
        } else {
            keyvals.push((key, merged));
        }
    }
}

fn dedup_strings(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            result.push(item);
        }
    }
    result
}

/// Parse a CWL string without raising for malformed input.
///
/// `package` is normally the file stem and `source` is carried through as-is.
/// `#D{...}` descriptions, optional `[...]` arguments, hidden `#S` entries,
/// `#N{n}` argument counts, `#keyvals` blocks, includes and `\begin` entries
/// (exposed as environments) are supported.
#[must_use]
pub fn parse_cwl(text: &str, package: &str, source: Option<&str>) -> CwlPackage {
    let package_name = package.trim().to_string();
    let mut result = CwlPackage {
        name: package_name.clone(),
        source: source.map(str::to_string),
        ..CwlPackage::default()
    };
    let mut package_description = String::new();
    let mut includes: Vec<String> = Vec::new();
    let mut conditional_includes: ConditionalIncludes = Vec::new();
    let mut conditions: Vec<(String, bool)> = Vec::new();
    let mut keyval_contexts: Option<Vec<String>> = None;
    let mut keyval_entries: Vec<String> = Vec::new();

    for raw_line in split_lines(text) {
        let line = raw_line.trim();
        if keyval_contexts.is_some() {
            if casefold(line).starts_with("#endkeyvals") {
                finish_keyvals(&keyval_contexts, &keyval_entries, &mut result.keyvals);
                keyval_contexts = None;
                keyval_entries = Vec::new();
                continue;
            }
            if !line.is_empty() && !line.starts_with('#') {
                if let Some((key, values)) = line.split_once('#') {
                    let key = key.trim();
                    if key.ends_with('=') && values.starts_with('#') {
                        keyval_entries.push(key.to_string());
                        continue;
                    }
                    let values: Vec<&str> = values
                        .split(',')
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .collect();
                    if !key.is_empty() && !values.is_empty() {
                        let key = key.split('=').next().unwrap_or("").trim();
                        keyval_entries
                            .extend(values.into_iter().map(|value| format!("{key}={value}")));
                    }
                } else if let Some((key, _)) = line.split_once('=') {
                    let key = key.trim();
                    if !key.is_empty() {
                        keyval_entries.push(format!("{key}="));
                    }
                } else {
                    keyval_entries.push(line.to_string());
                }
            }
            continue;
        }

        let folded = casefold(line);
        if folded.starts_with("#keyvals:") {
            let header = line.split_once(':').map_or("", |(_, header)| header);
            let contexts: Vec<String> = header
                .split(',')
                .map(str::trim)
                .filter(|context| !context.is_empty())
                .map(str::to_string)
                .collect();
            if !contexts.is_empty() {
                keyval_contexts = Some(contexts);
                keyval_entries = Vec::new();
            }
            continue;
        }
        if folded.starts_with("#ifoption:") {
            let condition = line.split_once(':').map_or("", |(_, value)| value).trim();
            if !condition.is_empty() {
                conditions.push((condition.to_string(), true));
            }
            continue;
        }
        if folded.starts_with("#else") {
            if let Some((_, enabled)) = conditions.last_mut() {
                *enabled = !*enabled;
            }
            continue;
        }
        if folded.starts_with("#endif") {
            conditions.pop();
            continue;
        }
        if folded.starts_with("#include:") {
            let include = line.split_once(':').map_or("", |(_, value)| value).trim();
            if !include.is_empty() {
                if conditions.is_empty() {
                    includes.push(include.to_string());
                } else {
                    let guards = conditions
                        .iter()
                        .map(|(condition, enabled)| {
                            if *enabled {
                                condition.clone()
                            } else {
                                format!("!{condition}")
                            }
                        })
                        .collect();
                    conditional_includes.push((include.to_string(), guards));
                }
            }
            continue;
        }

        if line.is_empty() || line.starts_with('%') || line.starts_with('#') {
            if let Some((kind, value)) = parse_package_header(line) {
                if kind == "description" && result.description.is_empty() {
                    result.description = value;
                } else if kind == "package" && package_description.is_empty() {
                    // Older files used ``# package:`` as a description; keep
                    // the fallback but let ``# description:`` win.
                    package_description = value;
                }
            }
            continue;
        }

        let (signature, description, number, hidden) = description_and_metadata(line);
        if hidden {
            continue;
        }
        let Some((name, tail, star)) = split_command(&signature) else {
            continue;
        };
        let groups = find_groups(&tail);
        let mut arguments: Vec<CwlArgument> = groups
            .iter()
            .map(|group| CwlArgument {
                name: strip_group(group),
                optional: group.starts_with('['),
                opening: group.chars().next().unwrap_or('{'),
                closing: group.chars().last().unwrap_or('}'),
            })
            .collect();
        if let Some(number) = number {
            if arguments.is_empty() {
                arguments = (0..number).map(|_| CwlArgument::default()).collect();
            }
        }

        if name == "\\begin" && !groups.is_empty() {
            // The environment name is the first brace group; optional
            // arguments (``\begin{frame}[fragile]``) may come before it.
            let environment_name = groups
                .iter()
                .find(|group| group.starts_with('{'))
                .map(|group| group[1..group.len() - 1].trim())
                .unwrap_or("");
            if !environment_name.is_empty() {
                upsert_environment(
                    &mut result.environments,
                    CwlEnvironment {
                        name: environment_name.to_string(),
                        description,
                        package: package_name.clone(),
                    },
                );
            }
            continue;
        }
        if name == "\\end" {
            continue;
        }

        let command = CwlCommand {
            name: name.clone(),
            signature,
            arguments,
            description,
            package: package_name.clone(),
            star,
        };
        // Exact key: ``\cref`` and ``\Cref`` are different commands.
        if !result.commands.iter().any(|existing| existing.name == name) {
            result.commands.push(command.clone());
        }
        variants_entry(&mut result.variants, &name).push(command);
    }

    if keyval_contexts.is_some() {
        finish_keyvals(&keyval_contexts, &keyval_entries, &mut result.keyvals);
    }
    if result.description.is_empty() {
        result.description = package_description;
    }
    result.includes = dedup_strings(includes);
    let mut seen = HashSet::new();
    result.conditional_includes = conditional_includes
        .into_iter()
        .filter(|include| seen.insert(include.clone()))
        .collect();
    result
}

fn strip_group(group: &str) -> String {
    // Drop the first and last delimiter (always ASCII) and trim.
    group
        .chars()
        .skip(1)
        .take(group.chars().count().saturating_sub(2))
        .collect::<String>()
        .trim()
        .to_string()
}

fn split_command(signature: &str) -> Option<(String, String, bool)> {
    let mut chars = signature.char_indices();
    match chars.next() {
        Some((_, '\\')) => {}
        _ => return None,
    }
    let mut end = 1;
    for (index, c) in signature.char_indices().skip(1) {
        if c.is_ascii_alphabetic() || matches!(c, '@' | ':' | '_') {
            end = index + c.len_utf8();
        } else {
            break;
        }
    }
    if end == 1 {
        return None;
    }
    let name = signature[..end].to_string();
    let rest = &signature[end..];
    if let Some(tail) = rest.strip_prefix('*') {
        Some((name, tail.to_string(), true))
    } else {
        Some((name, rest.to_string(), false))
    }
}

fn find_groups(tail: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = tail.char_indices().collect();
    let mut groups = Vec::new();
    let mut position = 0;
    while position < chars.len() {
        let (start, opener) = chars[position];
        let closer = match opener {
            '[' => Some(']'),
            '{' => Some('}'),
            '(' => Some(')'),
            '<' => Some('>'),
            _ => None,
        };
        let Some(closer) = closer else {
            position += 1;
            continue;
        };
        let mut cursor = position + 1;
        let mut valid = true;
        while cursor < chars.len() {
            let (_, c) = chars[cursor];
            if c == closer {
                break;
            }
            if (opener == '{' && c == '{')
                || (opener == '(' && c == '(')
                || (opener == '<' && c == '<')
            {
                valid = false;
                break;
            }
            cursor += 1;
        }
        if valid && cursor < chars.len() {
            let (close_start, close_char) = chars[cursor];
            groups.push(tail[start..close_start + close_char.len_utf8()].to_string());
            position = cursor + 1;
        } else {
            position += 1;
        }
    }
    groups
}

fn description_and_metadata(line: &str) -> (String, String, Option<usize>, bool) {
    let hidden = has_hidden_marker(line);
    let number = find_number(line);
    let mut signature = line;
    let mut description = String::new();
    if let Some((start, text)) = find_description(line) {
        description = text;
        signature = line[..start].trim_end();
    }
    if let Some(start) = signature.find('#') {
        signature = signature[..start].trim_end();
    }
    (signature.to_string(), description, number, hidden)
}

fn has_hidden_marker(line: &str) -> bool {
    let mut search = 0;
    while let Some(relative) = line[search..].find("#S") {
        let index = search + relative;
        match line[index + 2..].chars().next() {
            None => return true,
            Some(c) if c.is_whitespace() => return true,
            _ => {}
        }
        search = index + 2;
    }
    false
}

fn find_number(line: &str) -> Option<usize> {
    let start = line.find("#N{")? + 3;
    let rest = &line[start..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let after = &rest[digits.len()..];
    if !after.starts_with('}') {
        return None;
    }
    digits.parse().ok()
}

fn find_description(line: &str) -> Option<(usize, String)> {
    let mut search = 0;
    while let Some(relative) = line[search..].find("#D") {
        let index = search + relative;
        let after = &line[index + 2..];
        if let Some(rest) = after.strip_prefix('{') {
            if let Some(end) = rest.find('}') {
                let inner = &rest[..end];
                if !inner.contains('{') {
                    return Some((index, inner.trim().to_string()));
                }
            }
        } else if after.chars().next().is_some_and(char::is_whitespace) {
            let content_start = after.len() - after.trim_start().len();
            for end in content_start..=after.len() {
                if !after.is_char_boundary(end) {
                    continue;
                }
                let suffix = &after[end..];
                let trimmed = suffix.trim_start();
                if trimmed.starts_with('#') || end == after.len() {
                    return Some((index, after[content_start..end].trim().to_string()));
                }
            }
        }
        search = index + 2;
    }
    None
}

fn parse_package_header(line: &str) -> Option<(String, String)> {
    let first = line.chars().next()?;
    if first != '#' && first != '%' {
        return None;
    }
    let rest = line[first.len_utf8()..].trim_start();
    for kind in ["package", "description"] {
        if rest
            .get(..kind.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(kind))
        {
            let after = rest[kind.len()..].trim_start();
            if let Some(value) = after.strip_prefix(':') {
                let value = value.trim();
                if !value.is_empty() {
                    return Some((kind.to_string(), value.to_string()));
                }
            }
        }
    }
    None
}

fn path_stem(raw: &str) -> String {
    let trimmed = raw.trim_end_matches('/');
    let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if name.is_empty() || name == "." || name == ".." {
        return String::new();
    }
    match name.rfind('.') {
        Some(position) if position > 0 => name[..position].to_string(),
        _ => name.to_string(),
    }
}

/// Split text on the same line boundaries as Python's `str.splitlines`.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let boundary = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if boundary {
            lines.push(&text[start..index]);
            if c == '\r' {
                if let Some((next_index, '\n')) = chars.peek().copied() {
                    chars.next();
                    start = next_index + 1;
                    continue;
                }
            }
            start = index + c.len_utf8();
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// Case folding used for package/context keys.
///
/// Matches Python's `str.casefold()` for the Latin cases that occur in CWL
/// files (including `ß -> ss`, the final sigma and the common ligatures).
/// Exotic full-fold expansions are documented as a divergence.
#[must_use]
pub fn casefold(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'ß' | 'ẞ' => result.push_str("ss"),
            'ς' => result.push('σ'),
            'ﬀ' => result.push_str("ff"),
            'ﬁ' => result.push_str("fi"),
            'ﬂ' => result.push_str("fl"),
            'ﬃ' => result.push_str("ffi"),
            'ﬄ' => result.push_str("ffl"),
            'ﬅ' | 'ﬆ' => result.push_str("st"),
            _ => result.extend(c.to_lowercase()),
        }
    }
    result
}

#[cfg(test)]
mod tests;
