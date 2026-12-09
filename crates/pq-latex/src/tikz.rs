//! TikZ semicolon checks, ported from `core/latex_checks.py`.

use std::sync::OnceLock;

use regex::Regex;

use crate::strip_latex_comments;

fn tikz_command() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\\(?:draw|path|fill|filldraw|shade|shadedraw|clip|useasboundingbox|node|coordinate|matrix|graph|pic|foreach)\b",
        )
        .expect("constant regex is valid")
    })
}

fn begin_end() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\(begin|end)\{([^}]+)\}").expect("constant regex is valid"))
}

/// One missing `;` warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TikzIssue {
    pub line: usize,
    pub msg: String,
}

/// Warn when a TikZ drawing command is not terminated by `;`.
pub fn tikz_semicolon_issues(text: &str, already_stripped: bool) -> Vec<TikzIssue> {
    let code = if already_stripped {
        text.to_string()
    } else {
        strip_latex_comments(text)
    };
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum EventKind {
        Begin,
        End,
        Foreach,
        Command,
    }
    let mut events: Vec<(usize, EventKind)> = Vec::new();
    for found in begin_end().captures_iter(&code) {
        let Some(kind) = found.get(1) else { continue };
        let Some(environment) = found.get(2) else {
            continue;
        };
        if environment.as_str().trim().trim_end_matches('*') == "tikzpicture" {
            events.push((
                found.get(0).map(|value| value.start()).unwrap_or(0),
                if kind.as_str() == "end" {
                    EventKind::End
                } else {
                    EventKind::Begin
                },
            ));
        }
    }
    for found in tikz_command().find_iter(&code) {
        events.push((
            found.start(),
            if found.as_str().starts_with("\\foreach") {
                EventKind::Foreach
            } else {
                EventKind::Command
            },
        ));
    }
    events.sort_by_key(|event| event.0);

    let mut next_boundaries = vec![code.len(); events.len()];
    let mut next_boundary = code.len();
    for index in (0..events.len()).rev() {
        next_boundaries[index] = next_boundary;
        if matches!(
            events[index].1,
            EventKind::Command | EventKind::Foreach | EventKind::End
        ) {
            next_boundary = events[index].0;
        }
    }

    let mut issues = Vec::new();
    let mut tikz_depth = 0i64;
    for (index, (position, kind)) in events.iter().enumerate() {
        match kind {
            EventKind::Begin => {
                tikz_depth += 1;
                continue;
            }
            EventKind::End => {
                tikz_depth = (tikz_depth - 1).max(0);
                continue;
            }
            EventKind::Foreach => continue,
            EventKind::Command => {}
        }
        if tikz_depth <= 0 {
            continue;
        }
        let boundary = next_boundaries[index];
        let end = boundary.min(code.len());
        if code[*position..end].contains(';') {
            continue;
        }
        issues.push(TikzIssue {
            line: code[..*position].matches('\n').count(),
            msg: "TikZ command is missing a terminating ';'".to_string(),
        });
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_semicolon_is_reported_inside_tikzpicture() {
        let text = "\\begin{tikzpicture}\n\\draw (0,0) -- (1,1)\n\\end{tikzpicture}";
        let issues = tikz_semicolon_issues(text, false);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].line, 1);
    }

    #[test]
    fn semicolon_and_comments_are_respected() {
        let text = "\\begin{tikzpicture}\n\\draw (0,0); % \\draw x\n\\end{tikzpicture}";
        assert!(tikz_semicolon_issues(text, false).is_empty());
    }
}
