//! Le due estremità di `\begin{nome}`/`\end{nome}`, come `env_token_at` e
//! `find_structural_match` dell'upstream: l'altro capo si trova per
//! annidamento, non per nome, perché durante la rinomina i nomi differiscono.

use std::sync::LazyLock;

use regex::Regex;

use crate::mask_latex_comments;

/// Oltre, la coppia non si cerca.
const MAX_LINES: usize = 3000;

static PAIR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\(begin|end)\{([^{}]*)\}").expect("pattern fisso"));

/// L'argomento `{nome}` di un `\begin`/`\end`; colonne in byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvToken {
    pub closing: bool,
    pub start: usize,
    pub name_start: usize,
    pub name_end: usize,
    pub name: String,
}

/// Il token il cui argomento contiene la colonna.
pub fn env_token_at(line: &str, column: usize) -> Option<EnvToken> {
    let code = mask_latex_comments(line);
    PAIR.captures_iter(&code).find_map(|found| {
        let name = found.get(2)?;
        (name.start() <= column && column <= name.end()).then(|| EnvToken {
            closing: &found[1] == "end",
            start: found.get(0).map_or(0, |all| all.start()),
            name_start: name.start(),
            name_end: name.end(),
            name: name.as_str().to_string(),
        })
    })
}

/// Riga e colonne del nome all'altro capo della coppia che ha il token in
/// `line`/`start`.
pub fn structural_match(text: &str, line: usize, start: usize) -> Option<(usize, usize, usize)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let code = mask_latex_comments(lines.get(line)?);
    let anchor = PAIR
        .captures_iter(&code)
        .find(|found| found.get(0).is_some_and(|all| all.start() == start))?;
    let closing = &anchor[1] == "end";
    let numbers: Box<dyn Iterator<Item = usize>> = if closing {
        Box::new((line.saturating_sub(MAX_LINES)..=line).rev())
    } else {
        Box::new(line..lines.len().min(line + MAX_LINES))
    };
    let mut depth = 0i32;
    for number in numbers {
        let code = mask_latex_comments(lines[number]);
        let mut found: Vec<_> = PAIR.captures_iter(&code).collect();
        if closing {
            found.reverse();
        }
        for pair in found {
            let (Some(all), Some(name)) = (pair.get(0), pair.get(2)) else {
                continue;
            };
            let beyond = if closing {
                all.start() > start
            } else {
                all.start() < start
            };
            if number == line && beyond {
                continue;
            }
            depth += if (&pair[1] == "end") == closing {
                1
            } else {
                -1
            };
            if depth == 0 {
                return Some((number, name.start(), name.end()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_argument_is_recognised_even_when_empty() {
        let token = env_token_at(r"  \begin{tabular}{cc}", 12).unwrap();
        assert_eq!(
            (token.name.as_str(), token.start, token.closing),
            ("tabular", 2, false)
        );
        assert_eq!(env_token_at(r"\end{}", 5).unwrap().name, "");
        assert_eq!(env_token_at(r"\begin{a} testo", 12), None);
        assert_eq!(env_token_at(r"% \begin{a}", 9), None);
    }

    #[test]
    fn the_other_end_is_found_by_nesting_not_by_name() {
        let text = "\\begin{xl}\n  \\begin{center}\n  \\end{center}\n% \\end{no}\n\\end{tabular}";
        assert_eq!(structural_match(text, 0, 0), Some((4, 5, 12)));
        assert_eq!(structural_match(text, 4, 0), Some((0, 7, 9)));
        assert_eq!(
            structural_match(r"\begin{a}x\end{b}", 0, 0),
            Some((0, 15, 16))
        );
        assert_eq!(structural_match("\\begin{a}", 0, 0), None);
    }
}
