//! Syntax highlighting styles, ported from `editor/pygments_lexer.py`.
//!
//! The editor talks to Scintilla through numeric style IDs; themes map those
//! IDs to token keys.  Those two contracts are stable and live here.  The
//! lexer engine itself will be added in later units (see
//! `docs/storico/analisi/syntax-highlight.md`).

#![forbid(unsafe_code)]

pub mod engine;
pub mod languages;
pub mod style;

/// QScintilla style IDs, identical to `S_*` in `editor/pygments_lexer.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Style {
    Default = 0,
    Keyword = 1,
    KeywordType = 2,
    Builtin = 3,
    Comment = 4,
    DocString = 5,
    String = 6,
    Number = 7,
    Operator = 8,
    Function = 9,
    Class = 10,
    Decorator = 11,
    Namespace = 12,
    Preprocessor = 13,
    Escape = 14,
    Error = 15,
    CommentLine = 16,
}

impl Style {
    pub const COUNT: usize = 17;

    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => Self::Default,
            1 => Self::Keyword,
            2 => Self::KeywordType,
            3 => Self::Builtin,
            4 => Self::Comment,
            5 => Self::DocString,
            6 => Self::String,
            7 => Self::Number,
            8 => Self::Operator,
            9 => Self::Function,
            10 => Self::Class,
            11 => Self::Decorator,
            12 => Self::Namespace,
            13 => Self::Preprocessor,
            14 => Self::Escape,
            15 => Self::Error,
            16 => Self::CommentLine,
            _ => return None,
        })
    }

    /// `description(style)` in the Python lexer.
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Keyword => "Keyword",
            Self::KeywordType => "Type",
            Self::Builtin => "Builtin",
            Self::Comment => "Comment",
            Self::DocString => "Docstring",
            Self::String => "String",
            Self::Number => "Number",
            Self::Operator => "Operator",
            Self::Function => "Function",
            Self::Class => "Class",
            Self::Decorator => "Decorator",
            Self::Namespace => "Namespace",
            Self::Preprocessor => "Preprocessor",
            Self::Escape => "Escape",
            Self::Error => "Error",
            Self::CommentLine => "Line comment",
        }
    }

    /// Key in the theme's token dictionary (`_STYLE_TO_TOKEN_KEY`).
    pub fn theme_key(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Keyword => "keyword",
            Self::KeywordType => "keyword2",
            Self::Builtin => "identifier",
            Self::Comment => "comment",
            Self::DocString => "comment_block",
            Self::String => "string",
            Self::Number => "number",
            Self::Operator => "operator",
            Self::Function => "function",
            Self::Class => "class_name",
            Self::Decorator => "decorator",
            Self::Namespace => "keyword",
            Self::Preprocessor => "preprocessor",
            Self::Escape => "string_raw",
            Self::Error => "unclosed_string",
            Self::CommentLine => "comment",
        }
    }

    /// True when a style may start a new highlighting window: the lexer state
    /// after it is safe to assume `root` (`_restart_position`).
    pub fn is_safe_restart(self) -> bool {
        matches!(self, Self::Default | Self::CommentLine)
    }
}

/// True when `token_type` is `base` or one of its Pygments children.
fn within(token_type: &str, base: &str) -> bool {
    token_type == base
        || token_type
            .strip_prefix(base)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Map a Pygments token type path (e.g. `Name.Builtin.Pseudo`) to a style.
pub fn classify(token_type: &str) -> Style {
    // Pygments may print the root as a prefix (`Token.Comment`); the editor
    // classification works on the token object, so accept both spellings.
    let token_type = token_type.strip_prefix("Token.").unwrap_or(token_type);
    let token_type = token_type.strip_prefix("Literal.").unwrap_or(token_type);
    if within(token_type, "Keyword.Type") {
        Style::KeywordType
    } else if within(token_type, "Keyword") {
        Style::Keyword
    } else if within(token_type, "Comment.Preproc") || within(token_type, "Comment.PreprocFile") {
        Style::Preprocessor
    } else if within(token_type, "Comment.Single") {
        Style::CommentLine
    } else if within(token_type, "Comment") {
        Style::Comment
    } else if within(token_type, "String.Doc") {
        Style::DocString
    } else if within(token_type, "String.Escape") {
        Style::Escape
    } else if within(token_type, "String") {
        Style::String
    } else if within(token_type, "Number") {
        Style::Number
    } else if within(token_type, "Name.Class") {
        Style::Class
    } else if within(token_type, "Name.Function") {
        Style::Function
    } else if within(token_type, "Name.Decorator") {
        Style::Decorator
    } else if within(token_type, "Name.Namespace") {
        Style::Namespace
    } else if within(token_type, "Name.Builtin") {
        Style::Builtin
    } else if within(token_type, "Operator") {
        Style::Operator
    } else if token_type == "Error" {
        Style::Error
    } else {
        Style::Default
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_names_and_theme_keys_are_stable() {
        for id in 0..=16u8 {
            let style = Style::from_id(id).expect("all ids 0..16 are defined");
            assert_eq!(style as u8, id);
            assert!(!style.name().is_empty());
            assert!(!style.theme_key().is_empty());
        }
        assert_eq!(Style::from_id(17), None);
        assert!(Style::Default.is_safe_restart());
        assert!(Style::CommentLine.is_safe_restart());
        assert!(!Style::Comment.is_safe_restart());
    }

    #[test]
    fn classification_follows_the_pygments_hierarchy() {
        for (token, expected) in [
            ("Keyword.Type", Style::KeywordType),
            ("Keyword.Type.C", Style::KeywordType),
            ("Keyword", Style::Keyword),
            ("Keyword.Namespace", Style::Keyword),
            ("Comment.Preproc", Style::Preprocessor),
            ("Comment.PreprocFile", Style::Preprocessor),
            ("Comment.Single", Style::CommentLine),
            ("Comment.Multiline", Style::Comment),
            ("String.Doc", Style::DocString),
            ("String.Escape", Style::Escape),
            ("String.Interpol", Style::String),
            ("Number.Float", Style::Number),
            ("Name.Class", Style::Class),
            ("Name.Function.Magic", Style::Function),
            ("Name.Decorator", Style::Decorator),
            ("Name.Namespace", Style::Namespace),
            ("Name.Builtin.Pseudo", Style::Builtin),
            ("Name.Variable", Style::Default),
            ("Operator.Word", Style::Operator),
            ("Punctuation", Style::Default),
            ("Error", Style::Error),
            ("Error.Something", Style::Default),
            ("Token", Style::Default),
            ("", Style::Default),
        ] {
            assert_eq!(classify(token), expected, "{token}");
        }
    }
}
