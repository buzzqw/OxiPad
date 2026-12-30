//! Group-aware LaTeX scanners, ported from `core/latex_tokenizer.py`.
//!
//! `scan_document` classifies the whole command surface in a single pass; the
//! per-construct helpers are thin views over it.  The input must already be
//! comment-masked (`mask_latex_comments`), which preserves offsets.
//!
//! All offsets are **character** indices, like Python, at the public boundary;
//! scanning is done on byte offsets internally.

use std::collections::BTreeSet;

use crate::{escaped_at_byte, group_span_bytes};

const SECTION_COMMANDS: &[&str] = &[
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
];
const PACKAGE_COMMANDS: &[&str] = &["usepackage", "RequirePackage", "documentclass"];
const COMMAND_DEFINITION_COMMANDS: &[&str] = &["newcommand", "renewcommand", "providecommand"];
/// xparse / LaTeX 2020+ document commands: `\NewDocumentCommand{\x}{spec}{body}`.
const DOCUMENT_COMMAND_DEFINITIONS: &[&str] = &[
    "NewDocumentCommand",
    "RenewDocumentCommand",
    "ProvideDocumentCommand",
    "DeclareDocumentCommand",
    "NewExpandableDocumentCommand",
];
const OPERATOR_DEFINITION_COMMANDS: &[&str] = &["DeclareMathOperator", "def", "let"];
const ENVIRONMENT_DEFINITION_COMMANDS: &[&str] = &[
    "newenvironment",
    "renewenvironment",
    "NewDocumentEnvironment",
    "RenewDocumentEnvironment",
    "ProvideDocumentEnvironment",
    "DeclareDocumentEnvironment",
    "newtcolorbox",
    "renewtcolorbox",
    "newtcblisting",
    "renewtcblisting",
    "newtheorem",
];
const BIBLIOGRAPHY_COMMANDS: &[&str] = &["bibliography", "addbibresource", "addglobalbib"];
const HYPERTARGET_COMMANDS: &[&str] = &["hypertarget"];
const INCLUDE_COMMANDS: &[&str] = &["include", "input", "subfile", "includegraphics"];
const IMPORT_COMMANDS: &[&str] = &[
    "import",
    "subimport",
    "includefrom",
    "subincludefrom",
    "inputfrom",
    "subinputfrom",
];

/// File referenziato da un comando LaTeX (`\input`, `\includegraphics`, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeReference {
    pub kind: &'static str,
    pub argument: String,
    /// Character offset of the command's backslash.
    pub offset: usize,
}

/// A `(content_start, content_end)` span in bytes.
type Span = (usize, usize);
/// One command call: `(name, command_start, optionals, mandatories)`.
type CommandCall<'a> = (&'a str, usize, Vec<Span>, Vec<Span>);

/// A section heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionSpan {
    pub kind: String,
    pub name: String,
    pub offset: usize,
}

/// A custom command definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomCommandSpan {
    /// Including the leading backslash, e.g. `\foo`.
    pub name: String,
    pub offset: usize,
    pub arguments: Option<usize>,
    pub has_default: bool,
    /// Byte span of the replacement text (`{...}` content), when found.
    pub body: Option<(usize, usize)>,
}

/// A custom environment definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomEnvironmentSpan {
    pub name: String,
    pub offset: usize,
}

/// Everything the analysis layer reads from one document source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentSpans {
    pub sections: Vec<SectionSpan>,
    pub packages: BTreeSet<String>,
    pub custom_commands: Vec<CustomCommandSpan>,
    pub custom_environments: Vec<CustomEnvironmentSpan>,
    pub hypertargets: BTreeSet<String>,
    pub bibliography_references: Vec<String>,
    pub includes: Vec<IncludeReference>,
}

fn char_at_byte(text: &str, byte: usize) -> Option<(char, usize)> {
    text[byte..].chars().next().map(|c| (c, c.len_utf8()))
}

/// Skip whitespace and TeX comments from `index` onwards (byte offsets).
pub fn skip_space(text: &str, index: usize) -> usize {
    let bytes = text.as_bytes();
    let mut index = index;
    while index < bytes.len() {
        let Some((c, width)) = char_at_byte(text, index) else {
            break;
        };
        if c.is_whitespace() {
            index += width;
        } else if bytes[index] == b'%' && !escaped_at_byte(bytes, index) {
            index = match text[index..].find('\n') {
                Some(newline) => index + newline + 1,
                None => bytes.len(),
            };
        } else {
            break;
        }
    }
    index
}

/// Content span of a balanced `[...]` group at `start` (byte offsets).
fn read_bracket_bytes(text: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    if start >= bytes.len() || bytes[start] != b'[' {
        return None;
    }
    let mut depth = 1i32;
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if bytes[index] == b'[' {
            depth += 1;
        } else if bytes[index] == b']' {
            depth -= 1;
            if depth == 0 {
                return Some((start + 1, index));
            }
        }
        index += 1;
    }
    None
}

/// Content span of a balanced `[...]` group at `start` (character indices).
pub fn read_bracket(text: &str, start: usize) -> Option<(usize, usize)> {
    let (content_start, content_end) = read_bracket_bytes(text, crate::byte_at(text, start))?;
    Some((
        crate::char_at(text, content_start),
        crate::char_at(text, content_end),
    ))
}

/// Read up to `n_optional` `[...]` and `n_mandatory` `{...}` arguments.
fn read_arguments(
    text: &str,
    cursor: usize,
    n_optional: usize,
    n_mandatory: usize,
) -> (Vec<Span>, Vec<Span>) {
    let mut optionals: Vec<Span> = Vec::new();
    let mut mandatories: Vec<Span> = Vec::new();
    let mut cursor = cursor;
    for _ in 0..n_optional {
        cursor = skip_space(text, cursor);
        if cursor >= text.len() || text.as_bytes()[cursor] != b'[' {
            break;
        }
        let Some(bracket) = read_bracket_bytes(text, cursor) else {
            break;
        };
        optionals.push(bracket);
        cursor = bracket.1 + 1;
    }
    for _ in 0..n_mandatory {
        cursor = skip_space(text, cursor);
        let Some(group) = group_span_bytes(text, cursor, b'{') else {
            break;
        };
        mandatories.push(group);
        cursor = group.1 + 1;
    }
    (optionals, mandatories)
}

/// `{\name}` or a bare `\name` definition target (byte offsets).
fn read_command_name(text: &str, start: usize) -> Option<(String, usize)> {
    let cursor = skip_space(text, start);
    if cursor < text.len() && text.as_bytes()[cursor] == b'{' {
        let (content_start, content_end) = group_span_bytes(text, cursor, b'{')?;
        let inner = text[content_start..content_end].trim();
        if inner.starts_with('\\') {
            return Some((inner.to_string(), content_end + 1));
        }
        return None;
    }
    let (end, name) = crate::command_name(text, cursor)?;
    Some((format!("\\{name}"), end))
}

fn custom_command(
    text: &str,
    command_start: usize,
    command_end: usize,
) -> Option<CustomCommandSpan> {
    let (command, mut cursor) = read_command_name(text, command_end)?;
    let mut arguments: Option<usize> = None;
    let mut has_default = false;
    cursor = skip_space(text, cursor);
    if cursor < text.len()
        && text.as_bytes()[cursor] == b'['
        && let Some((bracket_start, bracket_end)) = read_bracket_bytes(text, cursor)
    {
        let raw = text[bracket_start..bracket_end].trim();
        if !raw.is_empty() && raw.chars().all(|c| c.is_ascii_digit()) {
            arguments = raw.parse().ok();
            cursor = skip_space(text, bracket_end + 1);
            if cursor < text.len()
                && text.as_bytes()[cursor] == b'['
                && read_bracket_bytes(text, cursor).is_some()
            {
                has_default = true;
            }
        }
    }
    // Replacement text: skip a default `[...]` (or `\def` parameter
    // text) up to the first brace group.
    let mut body_at = skip_space(text, cursor);
    if has_default && let Some((_, end)) = read_bracket_bytes(text, body_at) {
        body_at = skip_space(text, end + 1);
    }
    let body = text[body_at..]
        .find(['{', '\n'])
        .filter(|offset| *offset < 64)
        .map(|offset| body_at + offset)
        .filter(|at| text.as_bytes()[*at] == b'{')
        .and_then(|at| group_span_bytes(text, at, b'{'));
    Some(CustomCommandSpan {
        name: command,
        offset: command_start,
        arguments,
        has_default,
        body,
    })
}

/// `\NewDocumentCommand{\x}{spec}{body}`: arguments from the xparse spec
/// (`m` mandatory, `o`/`O{..}` optional, `s` star, …).
fn document_command(
    text: &str,
    command_start: usize,
    command_end: usize,
) -> Option<CustomCommandSpan> {
    let (command, cursor) = read_command_name(text, command_end)?;
    let spec_at = skip_space(text, cursor);
    if text.as_bytes().get(spec_at) != Some(&b'{') {
        return None;
    }
    let (spec_start, spec_end) = group_span_bytes(text, spec_at, b'{')?;
    let spec = &text[spec_start..spec_end];
    let mut mandatory = 0usize;
    let mut optional = 0usize;
    let mut depth = 0usize;
    for ch in spec.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            'm' | 'r' | 'R' | 'v' | 'b' if depth == 0 => mandatory += 1,
            'o' | 'O' | 'd' | 'D' if depth == 0 => optional += 1,
            _ => {}
        }
    }
    let body_at = skip_space(text, spec_end + 1);
    let body = (text.as_bytes().get(body_at) == Some(&b'{'))
        .then(|| group_span_bytes(text, body_at, b'{'))
        .flatten();
    Some(CustomCommandSpan {
        name: command,
        offset: command_start,
        arguments: (mandatory + optional > 0).then_some(mandatory + usize::from(optional > 0)),
        has_default: optional > 0,
        body,
    })
}

/// Classify sections, packages, custom macros and bibliographies in one pass.
pub fn scan_document(code: &str) -> DocumentSpans {
    let bytes = code.as_bytes();
    let mut spans = DocumentSpans::default();
    let mut index = 0usize;
    // Character offset of `index`; advanced incrementally so each command does
    // not rescan the prefix (that was O(document × commands)).
    let mut char_index = 0usize;
    while index < bytes.len() {
        let Some(backslash) = memchr::memchr(b'\\', &bytes[index..]).map(|p| p + index) else {
            break;
        };
        char_index += code[index..backslash].chars().count();
        let backslash_char = char_index;
        let Some((command_end, name)) = crate::command_name(code, backslash) else {
            index = backslash + 1;
            char_index += 1;
            continue;
        };
        char_index += code[backslash..command_end].chars().count();
        index = command_end;
        // An escaped backslash ("\\") starts no command.
        if escaped_at_byte(bytes, backslash) {
            continue;
        }
        // `_COMMAND_RE`'s optional star: only section commands use it as a
        // suffix of the name; the name itself never contains '*'.
        let star = usize::from(bytes.get(command_end) == Some(&b'*'));
        let after = command_end + star;

        if SECTION_COMMANDS.contains(&name) {
            let (optionals, mandatories) = read_arguments(code, after, 1, 1);
            let Some(&(content_start, content_end)) = mandatories.first() else {
                continue;
            };
            let title = match optionals.first() {
                Some(&(short_start, short_end)) => &code[short_start..short_end],
                None => &code[content_start..content_end],
            };
            spans.sections.push(SectionSpan {
                kind: name.to_string(),
                name: title.to_string(),
                offset: backslash_char,
            });
        } else if PACKAGE_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 1, 1);
            if let Some(&(content_start, content_end)) = mandatories.first() {
                for package in code[content_start..content_end].split(',') {
                    let package = package.trim();
                    if !package.is_empty() {
                        spans.packages.insert(package.to_string());
                    }
                }
            }
        } else if COMMAND_DEFINITION_COMMANDS.contains(&name)
            || OPERATOR_DEFINITION_COMMANDS.contains(&name)
        {
            if let Some(definition) = custom_command(code, backslash, after) {
                spans.custom_commands.push(definition);
            }
        } else if DOCUMENT_COMMAND_DEFINITIONS.contains(&name) {
            if let Some(definition) = document_command(code, backslash, after) {
                spans.custom_commands.push(definition);
            }
        } else if ENVIRONMENT_DEFINITION_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 1, 1);
            if let Some(&(content_start, content_end)) = mandatories.first() {
                let environment = code[content_start..content_end].trim();
                if !environment.is_empty() {
                    spans.custom_environments.push(CustomEnvironmentSpan {
                        name: environment.to_string(),
                        offset: backslash_char,
                    });
                }
            }
        } else if HYPERTARGET_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 0, 1);
            if let Some(&(content_start, content_end)) = mandatories.first() {
                let target = code[content_start..content_end].trim();
                if !target.is_empty() {
                    spans.hypertargets.insert(target.to_string());
                }
            }
        } else if BIBLIOGRAPHY_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 1, 1);
            if let Some(&(content_start, content_end)) = mandatories.first() {
                for reference in code[content_start..content_end].split(',') {
                    let reference = reference.trim();
                    if !reference.is_empty() {
                        spans.bibliography_references.push(reference.to_string());
                        spans.includes.push(IncludeReference {
                            kind: "bibliography",
                            argument: reference.to_string(),
                            offset: backslash_char,
                        });
                    }
                }
            }
        } else if INCLUDE_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 1, 1);
            if let Some(&(content_start, content_end)) = mandatories.first() {
                let argument = code[content_start..content_end].trim();
                if !argument.is_empty() {
                    let kind: &'static str = match name {
                        "include" => "include",
                        "input" => "input",
                        "subfile" => "subfile",
                        _ => "includegraphics",
                    };
                    spans.includes.push(IncludeReference {
                        kind,
                        argument: argument.to_string(),
                        offset: backslash_char,
                    });
                }
            }
        } else if IMPORT_COMMANDS.contains(&name) {
            let (_, mandatories) = read_arguments(code, after, 0, 2);
            if mandatories.len() >= 2 {
                let (first, second) = (mandatories[0], mandatories[1]);
                let directory = code[first.0..first.1].trim().trim_end_matches('/');
                let name = code[second.0..second.1].trim();
                if !name.is_empty() {
                    let argument = if directory.is_empty() {
                        name.to_string()
                    } else {
                        format!("{directory}/{name}")
                    };
                    spans.includes.push(IncludeReference {
                        kind: "import",
                        argument,
                        offset: backslash_char,
                    });
                }
            }
        }
    }
    spans
}

/// Commands with their read arguments, in document order.
///
/// `optionals`/`mandatories` are `(content_start, content_end)` spans in bytes.
pub fn iter_command_calls<'a>(
    code: &'a str,
    names: &[&str],
    n_optional: usize,
    n_mandatory: usize,
) -> Vec<CommandCall<'a>> {
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let mut index = 0usize;
    let mut char_index = 0usize;
    while index < bytes.len() {
        let Some(backslash) = memchr::memchr(b'\\', &bytes[index..]).map(|p| p + index) else {
            break;
        };
        char_index += code[index..backslash].chars().count();
        let backslash_char = char_index;
        let Some((command_end, name)) = crate::command_name(code, backslash) else {
            index = backslash + 1;
            char_index += 1;
            continue;
        };
        char_index += code[backslash..command_end].chars().count();
        index = command_end;
        if escaped_at_byte(bytes, backslash) || !names.contains(&name) {
            continue;
        }
        let star = usize::from(bytes.get(command_end) == Some(&b'*'));
        let (optionals, mandatories) =
            read_arguments(code, command_end + star, n_optional, n_mandatory);
        let to_char = |byte: usize| backslash_char + code[backslash..byte].chars().count();
        out.push((
            name,
            backslash,
            optionals
                .into_iter()
                .map(|(start, end)| (to_char(start), to_char(end)))
                .collect(),
            mandatories
                .into_iter()
                .map(|(start, end)| (to_char(start), to_char(end)))
                .collect(),
        ));
    }
    out
}

/// Packages loaded with `\usepackage`/`\RequirePackage` (not the class).
pub fn scan_used_packages(code: &str) -> BTreeSet<String> {
    let mut packages = BTreeSet::new();
    for (_name, _start, _optionals, mandatories) in
        iter_command_calls(code, &["usepackage", "RequirePackage"], 1, 1)
    {
        if let Some(&(content_start, content_end)) = mandatories.first() {
            for package in code[content_start..content_end].split(',') {
                let package = package.trim();
                if !package.is_empty() {
                    packages.insert(package.to_string());
                }
            }
        }
    }
    packages
}

/// `{package: {option}}` for classes and packages, TeXstudio-style.
///
/// Only the option name (before `=`) is kept.
pub fn scan_package_options(code: &str) -> Vec<(String, BTreeSet<String>)> {
    let mut options: Vec<(String, BTreeSet<String>)> = Vec::new();
    for (_name, _start, optionals, mandatories) in iter_command_calls(
        code,
        &["usepackage", "RequirePackage", "documentclass"],
        1,
        1,
    ) {
        let (Some(&(option_start, option_end)), Some(&(package_start, package_end))) =
            (optionals.first(), mandatories.first())
        else {
            continue;
        };
        let raw_options = &code[option_start..option_end];
        if raw_options.is_empty() {
            continue;
        }
        let option_names: BTreeSet<String> = raw_options
            .split(',')
            .filter(|option| !option.trim().is_empty())
            .map(|option| {
                option
                    .trim()
                    .to_lowercase()
                    .split('=')
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
            .collect();
        for package in code[package_start..package_end].split(',') {
            let package = package.trim().to_lowercase();
            if package.is_empty() {
                continue;
            }
            match options.iter_mut().find(|(name, _)| *name == package) {
                Some((_, set)) => set.extend(option_names.iter().cloned()),
                None => {
                    options.push((package, option_names.clone()));
                }
            }
        }
    }
    options
}

/// Chiavi di `\\bibitem[etichetta]{chiave}` (ambiente `thebibliography`):
/// senza queste un `\\cite` verso una bibliografia scritta a mano risultava
/// non definito e non veniva suggerito.
#[must_use]
pub fn scan_bibitems(code: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let mut rest = code;
    let finder = memchr::memmem::Finder::new("\\bibitem");
    while let Some(at) = finder.find(rest.as_bytes()) {
        rest = &rest[at + "\\bibitem".len()..];
        // `\\bibitemsep` e simili non sono \\bibitem.
        if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let mut tail = rest.trim_start();
        if let Some(after) = tail.strip_prefix('[') {
            let mut depth = 1usize;
            let mut end = None;
            for (index, ch) in after.char_indices() {
                match ch {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(index);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { continue };
            tail = after[end + 1..].trim_start();
        }
        if let Some(after) = tail.strip_prefix('{')
            && let Some(close) = after.find('}')
        {
            let key = after[..close].trim();
            if !key.is_empty() && !key.contains(char::is_whitespace) {
                keys.insert(key.to_string());
            }
        }
    }
    keys
}

/// BibTeX entry keys from a `.bib` source (commenti e blocchi
/// `@comment`/`@string`/`@preamble` esclusi).
pub fn scan_bib_entries(code: &str) -> BTreeSet<String> {
    if !oxi_bibtex::may_contain_entries(code) {
        return BTreeSet::new();
    }
    oxi_bibtex::find_bibtex_keys(code).into_iter().collect()
}

/// Citation keys from a LaTeX source, ignoring `*` and `nocite` wildcards.
pub fn scan_citation_keys(code: &str) -> BTreeSet<String> {
    let spans = crate::annotations::scan_annotations(code, false, true);
    spans
        .citations
        .into_iter()
        .map(|citation| citation.key)
        .filter(|key| key != "*")
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_are_nested_and_multiline_safe() {
        let code = "\\section{Intro}\n\\section[Short]{A\nlong title}\n\\\\section{not}\n";
        let spans = scan_document(code);
        assert_eq!(spans.sections.len(), 2);
        assert_eq!(spans.sections[0].name, "Intro");
        assert_eq!(spans.sections[1].name, "Short");
        assert_eq!(spans.sections[0].offset, 0);
    }

    #[test]
    fn packages_and_options() {
        let code = "\\documentclass[11pt,a4paper]{article}\n\\usepackage[utf8, x=1]{inputenc}\n";
        let spans = scan_document(code);
        assert_eq!(
            spans.packages,
            BTreeSet::from(["article".to_string(), "inputenc".to_string()])
        );
        let options = scan_package_options(code);
        let article = options.iter().find(|(name, _)| name == "article").unwrap();
        assert_eq!(
            article.1,
            BTreeSet::from(["11pt".to_string(), "a4paper".to_string()])
        );
        let inputenc = options.iter().find(|(name, _)| name == "inputenc").unwrap();
        assert_eq!(
            inputenc.1,
            BTreeSet::from(["utf8".to_string(), "x".to_string()])
        );
    }

    #[test]
    fn custom_definitions() {
        let code = "\\newcommand{\\foo}[2][x]{...}\n\\def\\bar{y}\n\\newenvironment{env}{}{}\n";
        let spans = scan_document(code);
        assert_eq!(spans.custom_commands.len(), 2);
        assert_eq!(spans.custom_commands[0].name, "\\foo");
        assert_eq!(spans.custom_commands[0].arguments, Some(2));
        assert!(spans.custom_commands[0].has_default);
        assert_eq!(spans.custom_commands[1].name, "\\bar");
        assert_eq!(spans.custom_environments[0].name, "env");
    }

    #[test]
    fn bib_entries() {
        let code = "@article{key1, title={A, b}}\n@book{ key2 , year=1}\n@string{x=y}";
        assert_eq!(
            scan_bib_entries(code),
            BTreeSet::from(["key1".to_string(), "key2".to_string()])
        );
    }

    #[test]
    fn modern_environment_definitions_and_module_includes() {
        let code = "\\NewDocumentEnvironment{narratore}{m}{}{}\n\\newtcolorbox{riquadro}[1][]{x}\n\\newtheorem{teorema}{Teorema}\n\\addbibresource[location=local]{lib.bib}\n\\import{capitoli/}{intro}\n\\includegraphics[width=1cm]{foto.png}\n";
        let spans = scan_document(code);
        let envs: Vec<&str> = spans
            .custom_environments
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(envs, ["narratore", "riquadro", "teorema"]);
        assert_eq!(spans.bibliography_references, ["lib.bib"]);
        let includes: Vec<(&str, &str)> = spans
            .includes
            .iter()
            .map(|i| (i.kind, i.argument.as_str()))
            .collect();
        assert_eq!(
            includes,
            [
                ("bibliography", "lib.bib"),
                ("import", "capitoli/intro"),
                ("includegraphics", "foto.png")
            ]
        );
    }

    #[test]
    fn citation_keys_ignore_wildcards() {
        let code = "\\cite{a,b} \\citep{c} \\nocite{*}";
        assert_eq!(
            scan_citation_keys(code),
            BTreeSet::from(["a".to_string(), "b".to_string(), "c".to_string()])
        );
    }
}
