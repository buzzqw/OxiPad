//! Style-byte pipeline, ported from `PygmentsLexer._style_runs`.

use crate::Style;
use crate::engine::Lexer;

/// Style the first `span` bytes of `text`.
///
/// Pygments' regexes often expect a final newline (line comments); it is added
/// for tokenization only and the excess is clipped by `span`.  Gaps between
/// tokens stay [`Style::Default`], exactly like `_style_runs`.
pub fn style_bytes(text: &str, span: usize, lexer: &Lexer) -> Vec<u8> {
    let mut owned;
    let source = if text.ends_with('\n') {
        text
    } else {
        owned = String::with_capacity(text.len() + 1);
        owned.push_str(text);
        owned.push('\n');
        &owned
    };
    let mut styles = vec![Style::Default as u8; span];
    for token in lexer.tokenize(source) {
        if token.start >= span {
            break;
        }
        let end = token.end.min(span);
        if end <= token.start {
            continue;
        }
        styles[token.start..end].fill(crate::classify(&token.token_type) as u8);
    }
    styles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go() -> Lexer {
        Lexer::from_tables(include_str!("../../../fixtures/syntax/lexers.json"), "go")
            .expect("go lexer")
    }

    #[test]
    fn keywords_and_default_gaps_are_styled() {
        let text = "package main\n";
        let styles = style_bytes(text, text.len(), &go());
        assert_eq!(styles.len(), text.len());
        assert_eq!(styles[0], Style::Keyword as u8);
        assert_eq!(styles[7], Style::Default as u8); // whitespace maps to Default
        assert_eq!(styles[8], Style::Default as u8); // Name.Other
    }

    #[test]
    fn spans_are_truncated_and_filled_with_default() {
        let styles = style_bytes("package main\n", 4, &go());
        assert_eq!(styles, vec![Style::Keyword as u8; 4]);
        let styles = style_bytes("package main\n", 40, &go());
        assert_eq!(styles.len(), 40);
        assert!(
            styles[20..]
                .iter()
                .all(|&style| style == Style::Default as u8)
        );
    }

    #[test]
    fn missing_final_newline_does_not_change_the_visible_prefix() {
        let with = style_bytes("// comment\n", 11, &go());
        let without = style_bytes("// comment", 10, &go());
        assert_eq!(&with[..10], &without[..]);
        assert_eq!(with[0], Style::CommentLine as u8);
    }
}
