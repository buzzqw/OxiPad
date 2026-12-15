//! Analisi degli argomenti della riga di comando (v1, ispirata a VS Code).
//!
//! I token non riconosciuti sono percorsi posizionali, come prima: in
//! questo modo i nomi di file che somigliano a opzioni continuano ad
//! aprirsi. I percorsi `-g` NON entrano in `paths`: chi applica la CLI
//! apre prima `paths` e poi le `gotos`, e `apply_goto_spec` apre il file
//! se non è già aperto (o lo attiva), così un file passato solo con `-g`
//! viene aperto comunque.

use std::ffi::OsString;
use std::path::PathBuf;

/// Un file da aprire a una posizione: `riga:colonna` (entrambe da 1).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GotoSpec {
    pub path: PathBuf,
    pub line: u64,
    pub col: u64,
}

/// Argomenti già analizzati; i campi booleani sono solo registrazioni:
/// precedenze e uscite sono compito di `main`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliArgs {
    /// Posizionali (file e cartelle), ordine preservato.
    pub paths: Vec<PathBuf>,
    /// Destinazioni `-g/--goto`, nell'ordine in cui compaiono.
    pub gotos: Vec<GotoSpec>,
    pub reuse_window: bool,
    pub add: bool,
    pub no_session: bool,
    pub no_plugins: bool,
    pub show_version: bool,
    pub show_help: bool,
    /// `true` se c'era almeno un argomento.
    pub any_token: bool,
    /// Primo errore di analisi, se ce n'è uno.
    pub error: Option<String>,
}

/// Testo dell'aiuto `--help` (niente newline finale: ci pensa chi stampa).
pub const HELP: &str = r#"Uso: oxipad [OPZIONI] [FILE...]
Opzioni:
  --version, -V          stampa la versione ed esce
  --help, -h             mostra questo aiuto
  -g, --goto FILE        apri FILE alla riga[:colonna]; ripetibile
  -r, --reuse-window     riusa la finestra aperta (predefinito)
  -a, --add              aggiungi FILE alla finestra aperta (predefinito)
  --no-session           avvio senza ripristino/salvataggio sessione
  --no-plugins           non caricare i plugin esterni firmati
  --                     i restanti argomenti sono percorsi"#;

/// Messaggio unico per `-g/--goto` senza valore (o con percorso vuoto).
const GOTO_WITHOUT_VALUE: &str = "opzione -g/--goto senza valore";

/// Estrae un suffisso `:cifre` da destra. `Some(n)` con `n >= 1` solo se
/// il testo dopo l'ultimo `:` è tutto cifre e sta in un `u64`.
fn strip_numeric_suffix(text: &str) -> Option<(&str, u64)> {
    let (_, suffix) = text.rsplit_once(':')?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u64 = suffix.parse().ok()?;
    Some((&text[..text.len() - suffix.len() - 1], value.max(1)))
}

/// Analizza `FILE[:RIGA[:COLONNA]]` partendo da destra: prima la colonna,
/// poi la riga. Una coda non numerica resta parte del percorso.
fn parse_goto_spec(spec: &str) -> Result<GotoSpec, String> {
    // Un solo suffisso numerico è la RIGA (grammatica VS Code
    // `file:riga:colonna`): `f.txt:12` → riga 12, `f.txt:12:5` → 12:5.
    let (path, line, col) = match strip_numeric_suffix(spec) {
        Some((rest, last)) => match strip_numeric_suffix(rest) {
            Some((rest, line)) => (rest, line, last),
            None => (rest, last, 1),
        },
        None => (spec, 1, 1),
    };
    if path.is_empty() {
        return Err(GOTO_WITHOUT_VALUE.to_string());
    }
    Ok(GotoSpec {
        path: PathBuf::from(path),
        line,
        col,
    })
}

/// Analizza gli argomenti (senza nome del programma) in un unico passaggio.
pub fn parse(args: &[OsString]) -> CliArgs {
    let mut out = CliArgs {
        any_token: !args.is_empty(),
        ..CliArgs::default()
    };
    let mut terminated = false;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if terminated {
            out.paths.push(arg.clone().into());
            continue;
        }
        // Confronto solo su UTF-8 valido: il resto è un percorso.
        let Some(text) = arg.to_str() else {
            out.paths.push(arg.clone().into());
            continue;
        };
        match text {
            "--" => terminated = true,
            "--version" | "-V" => out.show_version = true,
            "--help" | "-h" => out.show_help = true,
            "-r" | "--reuse-window" => out.reuse_window = true,
            "-a" | "--add" => out.add = true,
            "--no-session" => out.no_session = true,
            "--no-plugins" => out.no_plugins = true,
            // Il valore è consumato alla cieca: anche se sembra un flag.
            "-g" | "--goto" => {
                if i >= args.len() {
                    set_error(&mut out);
                } else {
                    let value = &args[i];
                    i += 1;
                    push_goto(&mut out, value);
                }
            }
            _ => {
                if let Some(spec) = text.strip_prefix("--goto=") {
                    push_goto_str(&mut out, spec);
                } else if text.starts_with("-g") && text.len() > 2 && !text.starts_with("--") {
                    push_goto_str(&mut out, &text[2..]);
                } else {
                    out.paths.push(arg.clone().into());
                }
            }
        }
    }
    out
}

fn set_error(out: &mut CliArgs) {
    if out.error.is_none() {
        out.error = Some(GOTO_WITHOUT_VALUE.to_string());
    }
}

fn push_goto(out: &mut CliArgs, value: &OsString) {
    match value.to_str() {
        Some("") => set_error(out),
        Some(text) => push_goto_str(out, text),
        // Non UTF-8: percorso alla cieca, riga/colonna predefinite.
        None => {
            let path: PathBuf = value.clone().into();
            if path.as_os_str().is_empty() {
                set_error(out);
            } else {
                out.gotos.push(GotoSpec {
                    path,
                    line: 1,
                    col: 1,
                });
            }
        }
    }
}

fn push_goto_str(out: &mut CliArgs, spec: &str) {
    if spec.is_empty() {
        set_error(out);
        return;
    }
    match parse_goto_spec(spec) {
        Ok(goto) => out.gotos.push(goto),
        Err(_) => set_error(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> CliArgs {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse(&args)
    }

    fn goto(path: &str, line: u64, col: u64) -> GotoSpec {
        GotoSpec {
            path: PathBuf::from(path),
            line,
            col,
        }
    }

    #[test]
    fn terminator_makes_everything_positional() {
        let cli = parse_strs(&["--", "--help"]);
        assert_eq!(cli.paths, vec![PathBuf::from("--help")]);
        assert!(!cli.show_help);
        let cli = parse_strs(&["--", "-g", "x.txt", "--"]);
        assert_eq!(
            cli.paths,
            vec![
                PathBuf::from("-g"),
                PathBuf::from("x.txt"),
                PathBuf::from("--")
            ]
        );
        assert!(cli.gotos.is_empty());
    }

    #[test]
    fn goto_separate_equals_and_attached_forms() {
        let cli = parse_strs(&["-g", "a.txt:12:5"]);
        assert_eq!(cli.gotos, vec![goto("a.txt", 12, 5)]);
        assert!(cli.paths.is_empty());
        let cli = parse_strs(&["--goto=b.txt:7"]);
        assert_eq!(cli.gotos, vec![goto("b.txt", 7, 1)]);
        let cli = parse_strs(&["-gc.txt:3:2"]);
        assert_eq!(cli.gotos, vec![goto("c.txt", 3, 2)]);
        let cli = parse_strs(&["--goto", "d.txt"]);
        assert_eq!(cli.gotos, vec![goto("d.txt", 1, 1)]);
    }

    #[test]
    fn goto_suffixes_come_from_the_right() {
        assert_eq!(parse_goto_spec("f.txt:12:5"), Ok(goto("f.txt", 12, 5)));
        assert_eq!(parse_goto_spec("f.txt:12"), Ok(goto("f.txt", 12, 1)));
        assert_eq!(
            parse_goto_spec(r"C:\x.txt:12"),
            Ok(goto(r"C:\x.txt", 12, 1))
        );
        assert_eq!(parse_goto_spec("12:30.txt"), Ok(goto("12:30.txt", 1, 1)));
        assert_eq!(parse_goto_spec("f.txt:abc"), Ok(goto("f.txt:abc", 1, 1)));
        assert_eq!(parse_goto_spec("f.txt:0:0"), Ok(goto("f.txt", 1, 1)));
        assert_eq!(
            parse_goto_spec(":12"),
            Err("opzione -g/--goto senza valore".to_string())
        );
    }

    #[test]
    fn plain_file_with_line_suffix_stays_positional() {
        let cli = parse_strs(&["file:12", "file:12:5"]);
        assert_eq!(
            cli.paths,
            vec![PathBuf::from("file:12"), PathBuf::from("file:12:5")]
        );
        assert!(cli.gotos.is_empty());
    }

    #[test]
    fn version_and_help_are_both_recorded() {
        let cli = parse_strs(&["--help", "--version"]);
        assert!(cli.show_version);
        assert!(cli.show_help);
    }

    #[test]
    fn goto_consumes_the_next_token_blindly() {
        let cli = parse_strs(&["-g", "--help"]);
        assert_eq!(cli.gotos, vec![goto("--help", 1, 1)]);
        assert!(!cli.show_help);
        assert!(cli.paths.is_empty());
    }

    #[test]
    fn goto_without_value_is_an_error() {
        let cli = parse_strs(&["-g"]);
        assert_eq!(cli.error.as_deref(), Some("opzione -g/--goto senza valore"));
        let cli = parse_strs(&["--goto="]);
        assert_eq!(cli.error.as_deref(), Some("opzione -g/--goto senza valore"));
        let cli = parse_strs(&["--goto", ""]);
        assert_eq!(cli.error.as_deref(), Some("opzione -g/--goto senza valore"));
    }

    #[test]
    fn reuse_window_and_add_are_stripped() {
        let cli = parse_strs(&["-r", "--add", "a.txt"]);
        assert!(cli.reuse_window);
        assert!(cli.add);
        assert_eq!(cli.paths, vec![PathBuf::from("a.txt")]);
        let cli = parse_strs(&["--reuse-window", "-a"]);
        assert!(cli.reuse_window && cli.add);
        assert!(cli.paths.is_empty());
    }

    #[test]
    fn unknown_flags_and_dash_are_positional() {
        let cli = parse_strs(&["--bogus", "-x", "-", "-ra"]);
        assert_eq!(
            cli.paths,
            vec![
                PathBuf::from("--bogus"),
                PathBuf::from("-x"),
                PathBuf::from("-"),
                PathBuf::from("-ra")
            ]
        );
        assert!(!cli.reuse_window && !cli.add);
    }

    #[test]
    fn session_and_plugin_flags_are_stripped() {
        let cli = parse_strs(&["--no-session", "--no-plugins"]);
        assert!(cli.no_session && cli.no_plugins);
        assert!(cli.paths.is_empty());
    }

    #[test]
    fn any_token_reflects_presence() {
        assert!(!parse_strs(&[]).any_token);
        assert!(parse_strs(&["a.txt"]).any_token);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_token_is_positional() {
        use std::os::unix::ffi::OsStringExt;
        let raw = OsString::from_vec(vec![0xff, b'a']);
        let cli = parse(std::slice::from_ref(&raw));
        assert_eq!(cli.paths, vec![PathBuf::from(raw)]);
        assert!(cli.error.is_none());
    }
}
