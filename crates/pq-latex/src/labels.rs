//! Label-context classifier, ported from `core/latex_labels.py`.
//!
//! The kind of a `\label` is guessed from the key prefix first, then from the
//! nearest sectioning command or environment in the preceding 600 characters
//! (comments stripped).

use std::collections::HashMap;
use std::path::Path;

use regex::Regex;
use std::sync::OnceLock;

use crate::strip_latex_comments;

/// One label definition as seen by the classifier.
pub struct LabelDefinition<'a> {
    pub key: &'a str,
    pub file: Option<&'a Path>,
    /// Character offset of the `\label` command.
    pub command_start: usize,
}

/// Minimal source view.
pub struct LabelSource<'a> {
    pub path: Option<&'a Path>,
    pub text: &'a str,
}

fn section_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\\(part|chapter|section|subsection|subsubsection|paragraph|subparagraph)")
            .expect("constant regex is valid")
    })
}

fn environment_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\begin\{([^}]+)\}").expect("constant regex is valid"))
}

fn prefix_type(prefix: &str) -> Option<&'static str> {
    Some(match prefix {
        "fig" | "figure" => "figura",
        "tab" | "tbl" | "table" => "tabella",
        "eq" | "eqn" => "equazione",
        "sec" | "sect" | "section" => "sezione",
        "sub" | "subsec" => "sottosezione",
        "ch" | "chap" => "capitolo",
        "alg" | "algo" => "algoritmo",
        "lst" | "listing" | "code" => "codice",
        "thm" | "theorem" => "teorema",
        "lem" => "lemma",
        "prop" => "proposizione",
        "cor" => "corollario",
        "def" => "definizione",
        "app" => "appendice",
        _ => return None,
    })
}

fn environment_type(name: &str) -> &'static str {
    match name {
        "figure" | "figure*" | "subfigure" => "figura",
        "table" | "table*" => "tabella",
        "equation" | "equation*" | "align" | "align*" | "gather" | "gather*" | "eqnarray"
        | "eqnarray*" | "multline" | "multline*" | "flalign" | "flalign*" => "equazione",
        "algorithm" | "algorithm2e" => "algoritmo",
        "lstlisting" | "verbatim" | "minted" => "codice",
        "theorem" | "thm" => "teorema",
        "lemma" | "lem" => "lemma",
        "proposition" => "proposizione",
        "corollary" => "corollario",
        "definition" | "defn" => "definizione",
        "proof" => "dimostrazione",
        "frame" => "slide",
        _ => "label",
    }
}

fn section_type(name: &str) -> &'static str {
    match name {
        "part" => "parte",
        "chapter" => "capitolo",
        "section" => "sezione",
        "subsection" => "sottosezione",
        "subsubsection" => "sottosottosezione",
        "paragraph" => "paragrafo",
        "subparagraph" => "sottoparagrafo",
        _ => "sezione",
    }
}

/// Sorted `(key, kind)` for the unique label definitions.
pub fn label_contexts(
    definitions: &[LabelDefinition<'_>],
    sources: &[LabelSource<'_>],
) -> Vec<(String, String)> {
    // Resolve each definition's source once, then map only the character
    // offsets we actually need in one pass per source.  Scanning from the
    // start for every label was O(text × labels).
    let source_index: Vec<Option<usize>> = definitions
        .iter()
        .map(|definition| {
            definition
                .file
                .and_then(|file| sources.iter().position(|source| source.path == Some(file)))
                .or_else(|| sources.iter().position(|source| source.path.is_none()))
        })
        .collect();
    let mut needed: Vec<Vec<usize>> = vec![Vec::new(); sources.len()];
    for (definition, source) in definitions.iter().zip(&source_index) {
        if let Some(source) = source {
            let end = definition.command_start;
            needed[*source].push(end.saturating_sub(600));
            needed[*source].push(end);
        }
    }
    let mut offsets: Vec<HashMap<usize, usize>> = Vec::with_capacity(sources.len());
    for (source, wanted) in sources.iter().zip(&mut needed) {
        wanted.sort_unstable();
        wanted.dedup();
        let mut map: HashMap<usize, usize> = HashMap::with_capacity(wanted.len());
        let mut next = 0usize;
        let mut char_index = 0usize;
        for (byte, _) in source.text.char_indices() {
            while wanted.get(next) == Some(&char_index) {
                map.insert(char_index, byte);
                next += 1;
            }
            char_index += 1;
        }
        let end = source.text.len();
        while wanted.get(next) == Some(&char_index) {
            map.insert(char_index, end);
            next += 1;
        }
        // Offsets beyond the text clamp to the end, like Python slicing.
        while next < wanted.len() {
            map.insert(wanted[next], end);
            next += 1;
        }
        offsets.push(map);
    }

    let mut seen: Vec<String> = Vec::new();
    let mut result: Vec<(String, String)> = Vec::new();
    for (position, definition) in definitions.iter().enumerate() {
        let key = definition.key.to_string();
        if seen.iter().any(|existing| existing == &key) {
            continue;
        }
        seen.push(key.clone());
        let prefix = key.split_once(':').map(|(prefix, _)| prefix.to_lowercase());
        if let Some(kind) = prefix.as_deref().and_then(prefix_type) {
            result.push((key, kind.to_string()));
            continue;
        }
        let context = match source_index[position] {
            Some(source) => {
                let start = offsets[source][&definition.command_start.saturating_sub(600)];
                let end = offsets[source][&definition.command_start];
                strip_latex_comments(&sources[source].text[start..end])
            }
            None => String::new(),
        };
        let section = section_re().captures_iter(&context).last();
        let environment = environment_re().captures_iter(&context).last();
        let kind = if let Some(section) = &section {
            let section_start = section.get(0).map(|found| found.start()).unwrap_or(0);
            let environment_is_later = environment.as_ref().is_none_or(|environment| {
                section_start >= environment.get(0).map(|found| found.start()).unwrap_or(0)
            });
            if environment_is_later {
                section_type(section.get(1).map(|found| found.as_str()).unwrap_or(""))
            } else {
                environment_type(
                    &environment
                        .as_ref()
                        .and_then(|environment| environment.get(1))
                        .map(|found| found.as_str().to_lowercase())
                        .unwrap_or_default(),
                )
            }
        } else if let Some(environment) = &environment {
            environment_type(
                &environment
                    .get(1)
                    .map(|found| found.as_str().to_lowercase())
                    .unwrap_or_default(),
            )
        } else {
            "label"
        };
        result.push((key, kind.to_string()));
    }
    result.sort_by(|left, right| left.0.cmp(&right.0));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs<'a>(keys: &'a [(&'a str, Option<&'a Path>, usize)]) -> Vec<LabelDefinition<'a>> {
        keys.iter()
            .map(|(key, file, start)| LabelDefinition {
                key,
                file: *file,
                command_start: *start,
            })
            .collect()
    }

    #[test]
    fn prefixes_decide_the_kind() {
        let definitions = defs(&[
            ("fig:one", None, 0),
            ("eq:two", None, 0),
            ("x:three", None, 0),
        ]);
        let sources = [LabelSource {
            path: None,
            text: "",
        }];
        assert_eq!(
            label_contexts(&definitions, &sources),
            vec![
                ("eq:two".to_string(), "equazione".to_string()),
                ("fig:one".to_string(), "figura".to_string()),
                ("x:three".to_string(), "label".to_string()),
            ]
        );
    }

    #[test]
    fn nearest_section_or_environment_wins() {
        let definitions = defs(&[("one", None, 100), ("two", None, 100)]);
        let sources = [LabelSource {
            path: None,
            text: "\\section{Intro}",
        }];
        assert_eq!(
            label_contexts(&definitions, &sources),
            vec![
                ("one".to_string(), "sezione".to_string()),
                ("two".to_string(), "sezione".to_string()),
            ]
        );

        let sources = [LabelSource {
            path: None,
            text: "\\section{Intro}\\begin{figure}",
        }];
        assert_eq!(
            label_contexts(&definitions, &sources),
            vec![
                ("one".to_string(), "figura".to_string()),
                ("two".to_string(), "figura".to_string()),
            ]
        );
    }

    #[test]
    fn comments_do_not_influence_the_context() {
        let definitions = defs(&[("one", None, 100)]);
        let sources = [LabelSource {
            path: None,
            text: "% \\begin{figure}\n\\section{X}",
        }];
        assert_eq!(
            label_contexts(&definitions, &sources),
            vec![("one".to_string(), "sezione".to_string())]
        );
    }
}
