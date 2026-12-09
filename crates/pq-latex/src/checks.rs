//! Pure LaTeX structural checks, ported from `core/latex_checks.py`.
//!
//! Only the environment-balance check lives here for now.  It is the part the
//! shared project index consumes, and it is pure: the caller passes already
//! comment-masked text and receives offsets in **character** units, like the
//! Python implementation.

/// One unbalanced `\begin`/`\end` occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceIssue {
    /// `unmatched_end`, `mismatch` or `unclosed`.
    pub kind: &'static str,
    /// Environment named in the offending `\begin`/`\end`.
    pub environment: String,
    /// Character offset of the offending command (the backslash).
    pub offset: usize,
    /// Environment still open on a `mismatch`.
    pub open_environment: Option<String>,
    /// Character offset of the `\begin` still open on a `mismatch`.
    pub open_offset: Option<usize>,
}

/// Return `\begin`/`\end` problems in `code`.
///
/// `code` must already be comment-masked (offsets preserved).  A mismatch does
/// not pop the stack, matching the historical Python checker:
/// `\begin{a}\begin{b}\end{a}\end{b}` yields two issues, not a silent cascade.
pub fn environment_balance(code: &str) -> Vec<BalanceIssue> {
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut issues: Vec<BalanceIssue> = Vec::new();
    let mut byte_cursor = 0usize;
    let mut char_cursor = 0usize;

    while let Some(relative) = code[byte_cursor..].find('\\') {
        let start = byte_cursor + relative;
        char_cursor += code[byte_cursor..start].chars().count();

        let Some((after, environment, is_begin)) = super::begin_end_at(code, start) else {
            // Not a complete `\begin{...}`/`\end{...}`: skip the backslash.
            char_cursor += 1;
            byte_cursor = start + 1;
            continue;
        };

        let start_char = char_cursor;
        if is_begin {
            stack.push((environment.to_string(), start_char));
        } else if stack.is_empty() {
            issues.push(BalanceIssue {
                kind: "unmatched_end",
                environment: environment.to_string(),
                offset: start_char,
                open_environment: None,
                open_offset: None,
            });
        } else {
            let top_environment = stack.last().map(|item| item.0.clone()).unwrap_or_default();
            let top_offset = stack.last().map(|item| item.1).unwrap_or_default();
            if top_environment == environment {
                stack.pop();
            } else {
                issues.push(BalanceIssue {
                    kind: "mismatch",
                    environment: environment.to_string(),
                    offset: start_char,
                    open_environment: Some(top_environment),
                    open_offset: Some(top_offset),
                });
            }
        }

        char_cursor += code[start..after].chars().count();
        byte_cursor = after;
    }

    for (environment, offset) in stack.into_iter().rev() {
        issues.push(BalanceIssue {
            kind: "unclosed",
            environment,
            offset,
            open_environment: None,
            open_offset: None,
        });
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatch_does_not_pop() {
        let issues = environment_balance(r"\begin{a} \begin{b} \end{a} \end{b}");
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].kind, "mismatch");
        assert_eq!(issues[0].environment, "a");
        assert_eq!(issues[0].open_environment.as_deref(), Some("b"));
        assert_eq!(issues[1].kind, "unclosed");
        assert_eq!(issues[1].environment, "a");
    }

    #[test]
    fn unmatched_end_and_offsets_are_characters() {
        let issues = environment_balance("é\\end{only}");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, "unmatched_end");
        assert_eq!(issues[0].offset, 1);
    }

    #[test]
    fn empty_group_is_not_a_match() {
        assert!(environment_balance(r"\begin{}").is_empty());
    }
}
