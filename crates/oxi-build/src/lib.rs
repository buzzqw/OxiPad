//! Build command expansion, ported from `core/build_manager.py`.
//!
//! Covers the pure parts: `${NAME}` / `$(NAME)` substitution, shell-value
//! quoting and the "does this command need a shell?" decision.  The Qt parts
//! (editor cursor, signals, process launch) stay in Python.

pub mod diagnostics;
pub mod process;

use std::path::{Path, PathBuf};

/// Everything the substitution needs, resolved by the caller.
#[derive(Debug, Clone, Default)]
pub struct BuildContext {
    /// File being compiled.
    pub path: Option<PathBuf>,
    /// 1-based cursor line.
    pub line: usize,
    /// 1-based cursor column.
    pub column: usize,
    /// Output directory, if configured.
    pub output_dir: Option<PathBuf>,
    /// Project root file, if any.
    pub root_file: Option<PathBuf>,
    /// Quote path values for shell-backed LaTeX profiles.
    pub quote_paths: bool,
    /// Target is Windows (different quoting and placeholders).
    pub windows: bool,
}

/// Python `str(Path(...))`: the parent of a bare name is `.`.
fn path_display(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return ".".to_string();
    }
    path.display().to_string()
}

fn parent_display(path: &Path) -> String {
    match path.parent() {
        Some(parent) if parent.as_os_str().is_empty() => ".".to_string(),
        Some(parent) => parent.display().to_string(),
        None => ".".to_string(),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn suffix(path: &Path) -> String {
    path.extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default()
}

/// Quote one value for a POSIX shell, like `shlex.quote`.
pub fn quote_shell_value(value: &str, windows: bool) -> String {
    if windows {
        return format!("\"{}\"", value.replace('"', "\\\""));
    }
    if value.is_empty() {
        return "''".to_string();
    }
    let safe = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if safe {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

/// Does the command use shell syntax (and therefore need a shell)?
///
/// `${NAME}` / `$(NAME)` placeholders are ignored: they are values, not
/// shell syntax.
pub fn command_needs_shell(command: &str) -> bool {
    let bytes = command.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'$' {
            if i + 1 < bytes.len() && matches!(bytes[i + 1], b'{' | b'(') {
                let close = if bytes[i + 1] == b'{' { b'}' } else { b')' };
                let mut j = i + 2;
                while j < bytes.len() && bytes[j].is_ascii_uppercase() {
                    j += 1;
                }
                if j > i + 2 && j < bytes.len() && bytes[j] == close {
                    i = j + 1;
                    continue;
                }
                if bytes[i + 1] == b'(' {
                    // `$(` is shell command substitution.
                    return true;
                }
                i += 1;
                continue;
            }
            // `$` not followed by `{`: the regex `\$(?!\{)` matches.
            return true;
        }
        match b {
            b'&' => {
                if bytes.get(i + 1) == Some(&b'&') {
                    return true;
                }
                i += 1;
            }
            b'|' | b';' | b'<' | b'>' | b'`' | b'\n' | b'*' | b'?' | b'[' => return true,
            _ => i += 1,
        }
    }
    false
}

/// Values substituted in `_expand_vars`, in the Python insertion order.
fn values(context: &BuildContext) -> Vec<(&'static str, String)> {
    let path = context.path.as_deref();
    let mut vals: Vec<(&'static str, String)> = vec![
        (
            "FILE",
            path.map_or(String::new(), |p| p.display().to_string()),
        ),
        ("DIR", path.map_or(String::new(), parent_display)),
        ("BASENAME", path.map_or(String::new(), stem)),
        (
            "BASEFILE",
            path.map_or(String::new(), |p| {
                format!("{}/{}", parent_display(p), stem(p))
            }),
        ),
        ("EXT", path.map_or(String::new(), suffix)),
        ("FILENAME", path.map_or(String::new(), name)),
        ("LINE", context.line.to_string()),
        ("COL", context.column.to_string()),
        (
            "OUTDIR",
            context
                .output_dir
                .as_deref()
                .map(path_display)
                .or_else(|| path.map(parent_display))
                .unwrap_or_default(),
        ),
        (
            "ROOT",
            context
                .root_file
                .as_deref()
                .or(path)
                .map(path_display)
                .unwrap_or_default(),
        ),
    ];
    if context.quote_paths {
        for entry in &mut vals {
            if matches!(
                entry.0,
                "FILE" | "DIR" | "BASENAME" | "BASEFILE" | "FILENAME" | "OUTDIR" | "ROOT"
            ) {
                entry.1 = quote_shell_value(&entry.1, context.windows);
            }
        }
    }
    vals
}

/// Replace `${NAME}` and `$(NAME)` in `command`, in the Python order.
pub fn expand_vars(command: &str, context: &BuildContext) -> String {
    let mut command = command.to_string();
    for (name, value) in values(context) {
        command = command.replace(&format!("${{{name}}}"), &value);
        command = command.replace(&format!("$({name})"), &value);
    }
    command
}

/// Shell-profile expansion: point placeholders at environment variables
/// first, so the shell does not reparse the values.
pub fn expand_shell_vars(command: &str, context: &BuildContext) -> String {
    const ENV_NAMES: [(&str, &str); 8] = [
        ("FILE", "NOTEPADPQ_FILE"),
        ("DIR", "NOTEPADPQ_DIR"),
        ("BASENAME", "NOTEPADPQ_BASENAME"),
        ("BASEFILE", "NOTEPADPQ_BASEFILE"),
        ("EXT", "NOTEPADPQ_EXT"),
        ("FILENAME", "NOTEPADPQ_FILENAME"),
        ("OUTDIR", "NOTEPADPQ_OUTDIR"),
        ("ROOT", "NOTEPADPQ_ROOT"),
    ];
    let mut command = command.to_string();
    for (name, env_name) in ENV_NAMES {
        let value_ref = if context.windows {
            format!("\"%{env_name}%\"")
        } else {
            format!("\"${{{env_name}}}\"")
        };
        command = command.replace(&format!("${{{name}}}"), &value_ref);
        command = command.replace(&format!("$({name})"), &value_ref);
    }
    expand_vars(&command, context)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> BuildContext {
        BuildContext {
            path: Some(PathBuf::from("/home/u/doc/main.tex")),
            line: 12,
            column: 4,
            output_dir: Some(PathBuf::from("/tmp/out")),
            root_file: None,
            quote_paths: false,
            windows: false,
        }
    }

    #[test]
    fn expands_all_placeholders() {
        let out = expand_vars("${FILE}|$(DIR)|${BASENAME}|${EXT}|${LINE}:${COL}", &ctx());
        assert_eq!(out, "/home/u/doc/main.tex|/home/u/doc|main|.tex|12:4");
        assert_eq!(expand_vars("${OUTDIR}", &ctx()), "/tmp/out");
        assert_eq!(expand_vars("${ROOT}", &ctx()), "/home/u/doc/main.tex");
    }

    #[test]
    fn bare_file_parent_is_dot() {
        let context = BuildContext {
            path: Some(PathBuf::from("a.tex")),
            ..Default::default()
        };
        assert_eq!(expand_vars("${DIR}", &context), ".");
        assert_eq!(expand_vars("${BASEFILE}", &context), "./a");
    }

    #[test]
    fn quotes_paths_for_shell_profiles() {
        let context = BuildContext {
            path: Some(PathBuf::from("/tmp/a b/c.tex")),
            quote_paths: true,
            ..Default::default()
        };
        assert_eq!(expand_vars("${FILE}", &context), "'/tmp/a b/c.tex'");
    }

    #[test]
    fn shlex_quote_rules() {
        assert_eq!(quote_shell_value("abc-1.2/x_y", false), "abc-1.2/x_y");
        assert_eq!(quote_shell_value("a b", false), "'a b'");
        assert_eq!(quote_shell_value("", false), "''");
        assert_eq!(quote_shell_value("it's", false), "'it'\"'\"'s'");
        assert_eq!(quote_shell_value("a\"b", true), "\"a\\\"b\"");
    }

    #[test]
    fn shell_detection() {
        for command in [
            "latexmk -pdf ${FILE}",
            "pandoc $(FILE) -o out.pdf",
            "python3 main.py",
        ] {
            assert!(!command_needs_shell(command), "{command}");
        }
        for command in [
            "latexmk -pdf ${FILE} && echo ok",
            "cat a | b",
            "x > y",
            "echo `date`",
            "ls *.tex",
            "echo $HOME",
            "echo $(date)",
        ] {
            assert!(command_needs_shell(command), "{command}");
        }
    }
}
