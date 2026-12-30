//! Build command expansion, ported from `core/build_manager.py`.
//!
//! Covers the pure parts: `${NAME}` / `$(NAME)` substitution, shell-value
//! quoting and the "does this command need a shell?" decision.  The Qt parts
//! (editor cursor, signals, process launch) stay in Python.

// `aux.rs` is a reserved file name on Windows (AUX device): git checkout
// fails there, so the file is `aux_files.rs` while the module path stays
// `oxi_build::aux`.
#[path = "aux_files.rs"]
pub mod aux;
pub mod diagnostics;
pub mod export;
pub mod markdown_doc;
pub mod process;
pub mod profiles;
pub mod tasks;
pub mod temp;
pub mod zed_tasks;

pub use zed_tasks::{
    Hide, ResolveContext, ResolvedTask, Reveal, SaveAction, Shell, TaskContext, TaskTemplate,
    load_tasks, load_tasks_from_file, parse_tasks, parse_tasks_json, resolve, resolve_tasks,
    substitute, try_parse_tasks,
};

/// Profili di compilazione LaTeX selezionabili («Build Profiles…»).
pub const LATEX_PROFILES: &[&str] = &["latexmk", "pdflatex", "lualatex", "xelatex", "tectonic"];

/// Comando da eseguire per una build LaTeX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl BuildCommand {
    /// Riga mostrata nel pannello build.
    #[must_use]
    pub fn display(&self) -> String {
        let mut line = self.program.clone();
        for arg in &self.args {
            line.push(' ');
            line.push_str(arg);
        }
        line
    }
}

/// Profilo normalizzato: un motore sconosciuto ricade su `latexmk`.
#[must_use]
pub fn normalize_profile(engine: &str) -> &'static str {
    LATEX_PROFILES
        .iter()
        .copied()
        .find(|profile| *profile == engine)
        .unwrap_or("latexmk")
}

fn direct_engine(profile: &str, draft: bool) -> Option<BuildCommand> {
    let (program, draft_flag) = match profile {
        "pdflatex" => ("pdflatex", true),
        "lualatex" => ("lualatex", true),
        "xelatex" => ("xelatex", true),
        _ => return None,
    };
    let mut args = vec![
        "-synctex=1".to_string(),
        "-interaction=nonstopmode".to_string(),
        "-halt-on-error".to_string(),
    ];
    if draft && draft_flag {
        args.insert(0, "-draftmode".to_string());
    }
    Some(BuildCommand {
        program: program.to_string(),
        args,
    })
}

fn tectonic_command(file: &str) -> BuildCommand {
    BuildCommand {
        program: "tectonic".to_string(),
        args: vec![
            "--synctex".to_string(),
            "--keep-logs".to_string(),
            file.to_string(),
        ],
    }
}

/// Comando per «Compila» (`build`) o «Esegui» (`run`).
///
/// `file` è il nome del sorgente nella cartella di lavoro. In modalità bozza
/// i motori che lo supportano ricevono `-draftmode` (niente PDF); `latexmk`
/// viene sostituito da `pdflatex -draftmode`, perché non ha un equivalente.
/// `tectonic` non supporta `-draftmode` e mantiene il comando normale.
#[must_use]
pub fn latex_build_command(engine: &str, file: &str, draft: bool, run: bool) -> BuildCommand {
    let profile = normalize_profile(engine);
    if draft {
        if profile == "tectonic" {
            return tectonic_command(file);
        }
        let draft_profile = if matches!(profile, "pdflatex" | "lualatex" | "xelatex") {
            profile
        } else {
            // latexmk non ha un `-draftmode` diretto: un passaggio di pdflatex.
            "pdflatex"
        };
        let mut command = direct_engine(draft_profile, true).expect("motore diretto noto");
        command.args.push(file.to_string());
        return command;
    }
    let direct = if run && profile == "latexmk" {
        Some("pdflatex")
    } else if profile == "pdflatex" || run {
        Some(profile)
    } else {
        None
    };
    if let Some(profile) = direct
        && let Some(mut command) = direct_engine(profile, false)
    {
        command.args.push(file.to_string());
        return command;
    }
    if profile == "tectonic" {
        return tectonic_command(file);
    }
    let mut args = vec!["-pdf".to_string()];
    if profile != "latexmk" {
        args.push(format!("-{profile}"));
    }
    args.extend([
        "-synctex=1".to_string(),
        "-interaction=nonstopmode".to_string(),
        "-halt-on-error".to_string(),
        file.to_string(),
    ]);
    BuildCommand {
        program: "latexmk".to_string(),
        args,
    }
}

/// Argomenti di un tool ausiliario richiesto dal sorgente, da eseguire
/// nella cartella di `base`. I file sono passati per nome: con TeX Live
/// (`openout_any = p`) `makeindex` rifiuta di scrivere un percorso
/// assoluto («Not writing to /…/doc.ind»), e l'indice non si generava.
#[must_use]
pub fn auxiliary_command(kind: &str, base: &Path) -> Option<BuildCommand> {
    let stem = base.file_name()?.to_string_lossy().into_owned();
    let named = |extension: &str| format!("{stem}.{extension}");
    match kind {
        "makeindex" => Some(BuildCommand {
            program: "makeindex".to_string(),
            args: vec![named("idx")],
        }),
        "makeglossaries" => Some(BuildCommand {
            program: "makeglossaries".to_string(),
            args: vec![stem],
        }),
        "nomencl" => Some(BuildCommand {
            program: "makeindex".to_string(),
            args: vec![
                "-s".to_string(),
                "nomencl.ist".to_string(),
                named("nlo"),
                "-o".to_string(),
                named("nls"),
            ],
        }),
        "biber" | "bibtex" => Some(BuildCommand {
            program: kind.to_string(),
            args: vec![stem],
        }),
        _ => None,
    }
}

#[cfg(test)]
mod build_command_tests {
    use super::*;

    #[test]
    fn profiles_produce_real_commands() {
        let build = latex_build_command("latexmk", "doc.tex", false, false);
        assert_eq!(build.program, "latexmk");
        assert!(build.args.contains(&"-pdf".to_string()));
        assert_eq!(build.args.last().unwrap(), "doc.tex");

        let run = latex_build_command("pdflatex", "doc.tex", false, true);
        assert_eq!(run.program, "pdflatex");

        let xetex = latex_build_command("xelatex", "doc.tex", false, false);
        assert_eq!(xetex.program, "latexmk");
        assert!(xetex.args.contains(&"-xelatex".to_string()));

        let tectonic = latex_build_command("tectonic", "doc.tex", false, false);
        assert_eq!(tectonic.program, "tectonic");
    }

    #[test]
    fn draft_mode_never_produces_a_pdf() {
        let draft = latex_build_command("latexmk", "doc.tex", true, false);
        assert_eq!(draft.program, "pdflatex");
        assert!(draft.args.contains(&"-draftmode".to_string()));
    }

    #[test]
    fn draft_mode_uses_the_requested_engine() {
        let pdflatex = latex_build_command("pdflatex", "doc.tex", true, false);
        assert_eq!(pdflatex.program, "pdflatex");
        assert!(pdflatex.args.contains(&"-draftmode".to_string()));
        assert_eq!(pdflatex.args.last().unwrap(), "doc.tex");

        let xelatex = latex_build_command("xelatex", "doc.tex", true, false);
        assert_eq!(xelatex.program, "xelatex");
        assert!(xelatex.args.contains(&"-draftmode".to_string()));
        assert_eq!(xelatex.args.last().unwrap(), "doc.tex");

        let lualatex = latex_build_command("lualatex", "doc.tex", true, false);
        assert_eq!(lualatex.program, "lualatex");
        assert!(lualatex.args.contains(&"-draftmode".to_string()));
        assert_eq!(lualatex.args.last().unwrap(), "doc.tex");

        let tectonic = latex_build_command("tectonic", "doc.tex", true, false);
        assert_eq!(
            tectonic,
            latex_build_command("tectonic", "doc.tex", false, false)
        );
        assert_eq!(tectonic.program, "tectonic");
        assert!(!tectonic.args.contains(&"-draftmode".to_string()));
        assert_eq!(tectonic.args.last().unwrap(), "doc.tex");
    }

    #[test]
    fn unknown_profile_falls_back_to_latexmk() {
        assert_eq!(normalize_profile("boh"), "latexmk");
        assert_eq!(
            latex_build_command("boh", "doc.tex", false, false).program,
            "latexmk"
        );
    }
}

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
                "FILE" | "DIR" | "BASENAME" | "BASEFILE" | "EXT" | "FILENAME" | "OUTDIR" | "ROOT"
            ) {
                entry.1 = quote_shell_value(&entry.1, context.windows);
            }
        }
    }
    vals
}

/// Replace `${NAME}` and `$(NAME)` in `command`, in the Python order.
pub fn expand_vars(command: &str, context: &BuildContext) -> String {
    let vals = values(context);
    let lookup = |name: &str| -> Option<&str> {
        vals.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
    };
    let bytes = command.as_bytes();
    let mut out = String::with_capacity(command.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'$'
            && let Some(&open) = bytes.get(i + 1)
            && (open == b'{' || open == b'(')
        {
            let close = if open == b'{' { b'}' } else { b')' };
            if let Some(offset) = bytes[i + 2..].iter().position(|&byte| byte == close) {
                let end = i + 2 + offset;
                if let Ok(name) = std::str::from_utf8(&bytes[i + 2..end])
                    && let Some(value) = lookup(name)
                {
                    // Sostituzione in un solo passaggio: il valore inserito
                    // non viene mai riscansionato (niente doppia
                    // interpretazione di `${DIR}` contenuto in un nome file).
                    out.push_str(value);
                    i = end + 1;
                    continue;
                }
            }
        }
        let character = command[i..].chars().next().expect("indice su confine");
        out.push(character);
        i += character.len_utf8();
    }
    out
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
    fn placeholders_are_substituted_once_not_reparsed() {
        let context = BuildContext {
            path: Some(PathBuf::from("/tmp/d;touch PWN/x${DIR}.tex")),
            quote_paths: true,
            ..Default::default()
        };
        let out = expand_vars("${FILE} ${DIR}", &context);
        assert!(out.contains("x${DIR}.tex"), "{out}");
        assert_eq!(out.matches("/tmp/d;touch PWN").count(), 2, "{out}");
        assert!(!out.contains("PWN/x'/tmp"), "{out}");
    }

    #[test]
    fn bib_backend_checks_the_biblatex_usepackage_options() {
        assert_eq!(
            crate::profiles::detect_bib_backend(
                "\\usepackage{amsmath}\n\\usepackage[backend=bibtex]{biblatex}\n"
            ),
            "bibtex"
        );
        assert_eq!(
            crate::profiles::detect_bib_backend("\\usepackage{biblatex}\n"),
            "biber"
        );
    }

    #[test]
    fn bibliography_tools_take_the_document_stem() {
        for tool in ["biber", "bibtex"] {
            let command = auxiliary_command(tool, Path::new("/tmp/out/main")).unwrap();
            assert_eq!(command.program, tool);
            assert_eq!(command.args, vec!["main".to_string()]);
        }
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
