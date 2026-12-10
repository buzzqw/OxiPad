//! Deterministic ChkTeX quick fixes, ported from `core/latex_quickfixes.py`.

use std::sync::OnceLock;

use fancy_regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickFix {
    pub title: &'static str,
    pub edits: Vec<TextEdit>,
}

impl QuickFix {
    /// Apply the edits to one line (character columns).
    pub fn apply(&self, line: &str) -> String {
        let mut edits = self.edits.clone();
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.start));
        let mut result = line.to_string();
        for edit in edits {
            let chars: Vec<char> = result.chars().collect();
            let start = edit.start.min(chars.len());
            let end = edit.end.min(chars.len()).max(start);
            let mut next: String = chars[..start].iter().collect();
            next.push_str(&edit.text);
            next.extend(chars[end..].iter());
            result = next;
        }
        result
    }
}

fn ref_commands() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\\(?:ref|eqref|pageref|autoref|cref|Cref|cite|citep|citet|parencite|textcite|vref|vpageref|labelcref)\b",
        )
        .expect("constant regex is valid")
    })
}

fn command_space() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\[A-Za-z@]+\*?(\s)").expect("constant regex is valid"))
}

fn inline_math() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?<!\$)(?<!\\)\$([^$\n]+?)(?<!\\)\$(?!\$)").expect("constant regex is valid")
    })
}

fn display_math() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?<!\\)\$\$(.+?)(?<!\\)\$\$").expect("constant regex is valid"))
}

fn dots() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\.\.\.").expect("constant regex is valid"))
}

fn char_index(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

fn closest(positions: &[usize], index: usize, limit: usize) -> Option<usize> {
    positions
        .iter()
        .copied()
        .min_by_key(|position| position.abs_diff(index))
        .filter(|position| position.abs_diff(index) <= limit)
}

fn fix_command_space(line: &str, index: usize) -> Option<QuickFix> {
    let spaces: Vec<usize> = command_space()
        .captures_iter(line)
        .filter_map(Result::ok)
        .filter_map(|captures| captures.get(1).map(|found| char_index(line, found.start())))
        .collect();
    let position = closest(&spaces, index, 2)?;
    Some(QuickFix {
        title: "Inserisci {} dopo il comando",
        edits: vec![TextEdit {
            start: position,
            end: position,
            text: "{}".to_string(),
        }],
    })
}

fn fix_nonbreaking_space(line: &str, index: usize) -> Option<QuickFix> {
    let starts: Vec<usize> = ref_commands()
        .find_iter(line)
        .filter_map(Result::ok)
        .map(|found| char_index(line, found.start()))
        .collect();
    let position = closest(&starts, index, 2)?;
    let chars: Vec<char> = line.chars().collect();
    if position == 0 || chars.get(position - 1) != Some(&' ') {
        return None;
    }
    Some(QuickFix {
        title: "Usa uno spazio non separabile (~)",
        edits: vec![TextEdit {
            start: position - 1,
            end: position,
            text: "~".to_string(),
        }],
    })
}

fn fix_dots(line: &str, index: usize) -> Option<QuickFix> {
    let chars: Vec<char> = line.chars().collect();
    let starts: Vec<usize> = dots()
        .find_iter(line)
        .filter_map(Result::ok)
        .map(|found| char_index(line, found.start()))
        .filter(|&start| start == 0 || chars[start - 1] != '\\')
        .collect();
    let position = closest(&starts, index, 2)?;
    Some(QuickFix {
        title: "Sostituisci ... con \\dots",
        edits: vec![TextEdit {
            start: position,
            end: position + 3,
            text: "\\dots".to_string(),
        }],
    })
}

fn fix_inline_math(line: &str, index: usize) -> Option<QuickFix> {
    for found in inline_math().find_iter(line).filter_map(Result::ok) {
        let start = char_index(line, found.start());
        let end = char_index(line, found.end());
        if start <= index && index <= end {
            return Some(QuickFix {
                title: "Usa \\(...\\) invece di $...$",
                edits: vec![
                    TextEdit {
                        start,
                        end: start + 1,
                        text: "\\(".to_string(),
                    },
                    TextEdit {
                        start: end - 1,
                        end,
                        text: "\\)".to_string(),
                    },
                ],
            });
        }
    }
    None
}

fn fix_display_math(line: &str, index: usize) -> Option<QuickFix> {
    for found in display_math().find_iter(line).filter_map(Result::ok) {
        let start = char_index(line, found.start());
        let end = char_index(line, found.end());
        if start <= index && index <= end {
            return Some(QuickFix {
                title: "Usa \\[...\\] invece di $$...$$",
                edits: vec![
                    TextEdit {
                        start,
                        end: start + 2,
                        text: "\\[".to_string(),
                    },
                    TextEdit {
                        start: end - 2,
                        end,
                        text: "\\]".to_string(),
                    },
                ],
            });
        }
    }
    None
}

fn fix_quote(line: &str, index: usize) -> Option<QuickFix> {
    let chars: Vec<char> = line.chars().collect();
    let mut position = index;
    if chars.get(position) != Some(&'"') {
        // Python uses str.find('"', max(0, index - 1)): search forward.
        position = chars
            .iter()
            .enumerate()
            .skip(index.saturating_sub(1))
            .find(|(_, character)| **character == '"')
            .map(|(position, _)| position)
            .unwrap_or(usize::MAX);
    }
    if position == usize::MAX || chars.get(position) != Some(&'"') {
        return None;
    }
    let prefix: String = chars[..position].iter().collect();
    let before = prefix.trim_end();
    let had_space = before.len() != prefix.len();
    let opening = before.is_empty()
        || had_space
        || before
            .chars()
            .last()
            .is_some_and(|character| "([{-—".contains(character));
    let replacement = if opening { "``" } else { "''" };
    Some(QuickFix {
        title: "Usa le virgolette tipografiche",
        edits: vec![TextEdit {
            start: position,
            end: position + 1,
            text: replacement.to_string(),
        }],
    })
}

/// Deterministic fix for a ChkTeX diagnostic, if one exists.
pub fn quick_fix_for(
    source: &str,
    code: &str,
    line: &str,
    column: Option<usize>,
) -> Option<QuickFix> {
    if source != "chktex" {
        return None;
    }
    let column = column?;
    let index = column.saturating_sub(1).min(line.chars().count());
    match code {
        "1" => fix_command_space(line, index),
        "2" => fix_nonbreaking_space(line, index),
        "11" => fix_dots(line, index),
        "18" | "32" | "33" | "34" => fix_quote(line, index),
        "45" => fix_inline_math(line, index),
        "46" => fix_display_math(line, index),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(code: &str, line: &str, column: usize) -> Option<QuickFix> {
        quick_fix_for("chktex", code, line, Some(column))
    }

    #[test]
    fn documented_fixes_match_the_python_oracle() {
        assert_eq!(
            fix("1", r"\LaTeX is great", 7)
                .unwrap()
                .apply(r"\LaTeX is great"),
            r"\LaTeX{} is great"
        );
        assert_eq!(
            fix("2", r"see \ref{fig:x}", 4)
                .unwrap()
                .apply(r"see \ref{fig:x}"),
            r"see~\ref{fig:x}"
        );
        assert_eq!(
            fix("11", r"a ... b", 3).unwrap().apply(r"a ... b"),
            r"a \dots b"
        );
        assert_eq!(fix("45", r"$x^2$", 2).unwrap().apply(r"$x^2$"), r"\(x^2\)");
        assert_eq!(fix("46", r"$$x$$", 3).unwrap().apply(r"$$x$$"), r"\[x\]");
        assert_eq!(
            fix("18", r#"He said "hi"."#, 9)
                .unwrap()
                .apply(r#"He said "hi"."#),
            "He said ``hi\"."
        );
    }

    #[test]
    fn unknown_codes_and_sources_have_no_fix() {
        assert!(fix("99", r"\LaTeX is", 7).is_none());
        assert!(quick_fix_for("lacheck", "1", r"\LaTeX is", Some(7)).is_none());
        assert!(quick_fix_for("chktex", "1", r"\LaTeX is", None).is_none());
    }
}
