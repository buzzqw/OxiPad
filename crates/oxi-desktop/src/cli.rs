//! Analisi degli argomenti della riga di comando (v1, ispirata a VS Code).
//!
//! I token non riconosciuti sono percorsi posizionali, come prima: in
//! questo modo i nomi di file che somigliano a opzioni continuano ad
//! aprirsi. I percorsi `-g` NON entrano in `paths`: chi applica la CLI
//! apre prima `paths` e poi le `gotos`, e `apply_goto_spec` apre il file
//! se non è già aperto (o lo attiva), così un file passato solo con `-g`
//! viene aperto comunque. `-n<line>`, invece, aggiunge il file sia a
//! `paths` sia a `gotos` (stessa semantica di un posizionale con `-g`).
//! La coppia `-d` non entra né in `paths` né in `gotos`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
    pub new_window: bool,
    /// `--user-data-dir`: home alternativa (cfg/dati/sessioni).
    pub user_data_dir: Option<PathBuf>,
    /// `--plugins-dir`: cartella dei plugin esterni.
    pub plugins_dir: Option<PathBuf>,
    pub disable_gpu: bool,
    pub status: bool,
    pub list_plugins: bool,
    /// `--install-plugin DIR`: cartella del plugin da installare.
    pub install_plugin: Option<PathBuf>,
    /// `--uninstall-plugin ID` (stringa: è un id, non un percorso).
    pub uninstall_plugin: Option<String>,
    /// `-d/--diff A B` (i due file non entrano in `paths`).
    pub diff: Option<(PathBuf, PathBuf)>,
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
  -n, --new-window       nuova finestra separata (sessione isolata)
  -r, --reuse-window     riusa la finestra aperta (predefinito)
  -a, --add              aggiungi FILE alla finestra aperta (predefinito)
  -d, --diff FILE FILE   confronta due file
  --user-data-dir DIR    usa DIR come home (cfg/dati/sessioni)
  --plugins-dir DIR      cartella dei plugin esterni
  --disable-gpu          rendering software (niente GPU)
  --status               stampa info di stato ed esce
  --list-plugins         elenca i plugin esterni installati
  --install-plugin DIR   installa un plugin dalla cartella DIR
  --uninstall-plugin ID  rimuove il plugin con id ID
  --no-session           avvio senza ripristino/salvataggio sessione
  --no-plugins           non caricare i plugin esterni firmati
  --                     i restanti argomenti sono percorsi"#;

/// Messaggio unico per `-g/--goto` senza valore (o con percorso vuoto).
const GOTO_WITHOUT_VALUE: &str = "opzione -g/--goto senza valore";
/// Messaggio per `-d/--diff` senza i due file.
const DIFF_WITHOUT_PAIR: &str = "opzione -d/--diff richiede due file";
const USER_DATA_DIR_WITHOUT_VALUE: &str = "opzione --user-data-dir senza valore";
const PLUGINS_DIR_WITHOUT_VALUE: &str = "opzione --plugins-dir senza valore";
const INSTALL_PLUGIN_WITHOUT_VALUE: &str = "opzione --install-plugin senza valore";
const UNINSTALL_PLUGIN_WITHOUT_VALUE: &str = "opzione --uninstall-plugin senza valore";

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
    // Riga in attesa da `-n<line>`: si applica al prossimo posizionale,
    // anche se nel mezzo ci sono altre opzioni; poi si azzera.
    let mut pending_line: Option<u64> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if terminated {
            push_positional(&mut out, &mut pending_line, arg.clone().into());
            continue;
        }
        // Confronto solo su UTF-8 valido: il resto è un percorso.
        let Some(text) = arg.to_str() else {
            push_positional(&mut out, &mut pending_line, arg.clone().into());
            continue;
        };
        match text {
            "--" => terminated = true,
            "--version" | "-V" => out.show_version = true,
            "--help" | "-h" => out.show_help = true,
            "-n" | "--new-window" => out.new_window = true,
            "-r" | "--reuse-window" => out.reuse_window = true,
            "-a" | "--add" => out.add = true,
            "--no-session" | "-nosession" => out.no_session = true,
            "--no-plugins" | "--disable-extensions" | "-noPlugin" => out.no_plugins = true,
            "--disable-gpu" => out.disable_gpu = true,
            "--status" => out.status = true,
            "--list-plugins" => out.list_plugins = true,
            // Il valore è consumato alla cieca: anche se sembra un flag.
            "-g" | "--goto" => {
                if i >= args.len() {
                    set_error(&mut out, GOTO_WITHOUT_VALUE);
                } else {
                    let value = &args[i];
                    i += 1;
                    push_goto(&mut out, value);
                }
            }
            "-d" | "--diff" => {
                let first = next_value(args, &mut i);
                let second = next_value(args, &mut i);
                match (first, second) {
                    (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => {
                        out.diff = Some((a.clone().into(), b.clone().into()));
                    }
                    _ => set_error(&mut out, DIFF_WITHOUT_PAIR),
                }
            }
            "--user-data-dir" => {
                if set_path_value(&mut out.user_data_dir, args, &mut i).is_err() {
                    set_error(&mut out, USER_DATA_DIR_WITHOUT_VALUE);
                }
            }
            "--plugins-dir" => {
                if set_path_value(&mut out.plugins_dir, args, &mut i).is_err() {
                    set_error(&mut out, PLUGINS_DIR_WITHOUT_VALUE);
                }
            }
            "--install-plugin" => {
                if set_path_value(&mut out.install_plugin, args, &mut i).is_err() {
                    set_error(&mut out, INSTALL_PLUGIN_WITHOUT_VALUE);
                }
            }
            "--uninstall-plugin" => {
                if set_id_value(&mut out.uninstall_plugin, args, &mut i).is_err() {
                    set_error(&mut out, UNINSTALL_PLUGIN_WITHOUT_VALUE);
                }
            }
            _ => {
                if let Some(spec) = text.strip_prefix("--goto=") {
                    push_goto_str(&mut out, spec);
                } else if let Some(value) = text.strip_prefix("--user-data-dir=") {
                    if set_path_from_str(&mut out.user_data_dir, value).is_err() {
                        set_error(&mut out, USER_DATA_DIR_WITHOUT_VALUE);
                    }
                } else if let Some(value) = text.strip_prefix("--plugins-dir=") {
                    if set_path_from_str(&mut out.plugins_dir, value).is_err() {
                        set_error(&mut out, PLUGINS_DIR_WITHOUT_VALUE);
                    }
                } else if let Some(value) = text.strip_prefix("--install-plugin=") {
                    if set_path_from_str(&mut out.install_plugin, value).is_err() {
                        set_error(&mut out, INSTALL_PLUGIN_WITHOUT_VALUE);
                    }
                } else if let Some(value) = text.strip_prefix("--uninstall-plugin=") {
                    if set_id_from_str(&mut out.uninstall_plugin, value).is_err() {
                        set_error(&mut out, UNINSTALL_PLUGIN_WITHOUT_VALUE);
                    }
                } else if text.starts_with("-g") && text.len() > 2 && !text.starts_with("--") {
                    push_goto_str(&mut out, &text[2..]);
                } else if let Some(line) = pending_line_from(text) {
                    pending_line = Some(line);
                } else {
                    push_positional(&mut out, &mut pending_line, arg.clone().into());
                }
            }
        }
    }
    out
}

/// Riga di `-n<line>` attaccata al token (solo cifre dopo `-n`); `0`
/// si assesta a 1. `None` se il resto non è tutto cifre o non sta in un
/// `u64` (il token resta allora un percorso come gli altri).
fn pending_line_from(text: &str) -> Option<u64> {
    let rest = text.strip_prefix("-n")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u64>().ok().map(|line| line.max(1))
}

/// Aggiunge un percorso posizionale; se c'è una riga in attesa da
/// `-n<line>`, emette anche la destinazione corrispondente.
fn push_positional(out: &mut CliArgs, pending_line: &mut Option<u64>, path: PathBuf) {
    if let Some(line) = pending_line.take() {
        out.gotos.push(GotoSpec {
            path: path.clone(),
            line,
            col: 1,
        });
    }
    out.paths.push(path);
}

/// Prossimo token, consumato alla cieca (valore di un'opzione).
fn next_value<'a>(args: &'a [OsString], i: &mut usize) -> Option<&'a OsString> {
    let value = args.get(*i)?;
    *i += 1;
    Some(value)
}

fn set_error(out: &mut CliArgs, message: &str) {
    if out.error.is_none() {
        out.error = Some(message.to_string());
    }
}

/// Opzione con valore-percorso: token successivo; `Err(())` se manca o
/// è vuoto (il messaggio lo sceglie il chiamante, che ha già `out`).
fn set_path_value(slot: &mut Option<PathBuf>, args: &[OsString], i: &mut usize) -> Result<(), ()> {
    match next_value(args, i) {
        Some(value) if !value.is_empty() => {
            *slot = Some(value.clone().into());
            Ok(())
        }
        _ => Err(()),
    }
}

fn set_path_from_str(slot: &mut Option<PathBuf>, value: &str) -> Result<(), ()> {
    if value.is_empty() {
        Err(())
    } else {
        *slot = Some(PathBuf::from(value));
        Ok(())
    }
}

/// Come [`set_path_value`], per il valore testuale di un id plugin.
fn set_id_value(slot: &mut Option<String>, args: &[OsString], i: &mut usize) -> Result<(), ()> {
    match next_value(args, i).and_then(|value| value.to_str()) {
        Some(value) if !value.is_empty() => {
            *slot = Some(value.to_string());
            Ok(())
        }
        _ => Err(()),
    }
}

fn set_id_from_str(slot: &mut Option<String>, value: &str) -> Result<(), ()> {
    if value.is_empty() {
        Err(())
    } else {
        *slot = Some(value.to_string());
        Ok(())
    }
}

fn push_goto(out: &mut CliArgs, value: &OsString) {
    match value.to_str() {
        Some("") => set_error(out, GOTO_WITHOUT_VALUE),
        Some(text) => push_goto_str(out, text),
        // Non UTF-8: percorso alla cieca, riga/colonna predefinite.
        None => {
            let path: PathBuf = value.clone().into();
            if path.as_os_str().is_empty() {
                set_error(out, GOTO_WITHOUT_VALUE);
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
        set_error(out, GOTO_WITHOUT_VALUE);
        return;
    }
    match parse_goto_spec(spec) {
        Ok(goto) => out.gotos.push(goto),
        Err(_) => set_error(out, GOTO_WITHOUT_VALUE),
    }
}

/// Id usabile come nome di cartella sotto `plugins_dir`: niente
/// separatori né `..` (e mai `.` da solo, che sarebbe la cartella stessa).
fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty() && id != "." && !id.contains('/') && !id.contains('\\') && !id.contains("..")
}

/// Elenca i plugin esterni in `plugins_dir`: una riga `id<TAB>nome<TAB>
/// versione` per ogni sottocartella con `plugin.toml` leggibile e valido,
/// in ordine di cartella. Le cartelle senza manifest (o illeggibili) sono
/// saltate, come le cartelle assenti (elenco vuoto).
pub(crate) fn list_plugins(plugins_dir: &Path) -> Result<String, String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    match std::fs::read_dir(plugins_dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(String::new());
        }
        Err(error) => {
            return Err(format!("lettura {}: {error}", plugins_dir.display()));
        }
    }
    dirs.sort();
    let mut lines = Vec::new();
    for dir in dirs {
        let Ok(text) = std::fs::read_to_string(dir.join("plugin.toml")) else {
            continue;
        };
        let Ok(manifest) = oxi_plugin::Manifest::parse(&text) else {
            continue;
        };
        lines.push(format!(
            "{}\t{}\t{}",
            manifest.id, manifest.name, manifest.version
        ));
    }
    Ok(lines.join("\n"))
}

/// Installa il plugin dalla cartella `src` (servono `plugin.toml`,
/// `plugin.wasm` e `plugin.sig`) in `plugins_dir/<id dal manifest>`,
/// copiando i file regolari della sorgente. Restituisce il percorso di
/// destinazione; errore se manca un file, l'id non è un nome sicuro o la
/// destinazione esiste già.
pub(crate) fn install_plugin(src: &Path, plugins_dir: &Path) -> Result<String, String> {
    for name in ["plugin.toml", "plugin.wasm", "plugin.sig"] {
        let file = src.join(name);
        if !file.is_file() {
            return Err(format!("file plugin mancante: {}", file.display()));
        }
    }
    let manifest_path = src.join("plugin.toml");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("lettura {}: {error}", manifest_path.display()))?;
    let manifest = oxi_plugin::Manifest::parse(&text).map_err(|error| error.to_string())?;
    let id = manifest.id;
    if !valid_plugin_id(&id) {
        return Err(format!("id plugin non valido: {}", id));
    }
    let dest = plugins_dir.join(&id);
    if dest.exists() {
        return Err(format!("plugin già installato: {}", dest.display()));
    }
    std::fs::create_dir_all(&dest)
        .map_err(|error| format!("creazione {}: {error}", dest.display()))?;
    if let Err(error) = copy_regular_files(src, &dest) {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(error);
    }
    Ok(dest.display().to_string())
}

/// Copia i file regolari (non cartelle né collegamenti) da `src` a `dest`.
fn copy_regular_files(src: &Path, dest: &Path) -> Result<(), String> {
    let entries =
        std::fs::read_dir(src).map_err(|error| format!("lettura {}: {error}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let is_file = entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_file();
        if !is_file {
            continue;
        }
        let target = dest.join(entry.file_name());
        std::fs::copy(entry.path(), &target)
            .map_err(|error| format!("copia {}: {error}", target.display()))?;
    }
    Ok(())
}

/// Rimuove `plugins_dir/<id>`; restituisce il percorso rimosso. Errore se
/// l'id non è un nome sicuro o il plugin non è installato.
pub(crate) fn uninstall_plugin(id: &str, plugins_dir: &Path) -> Result<String, String> {
    if !valid_plugin_id(id) {
        return Err(format!("id plugin non valido: {}", id));
    }
    let dest = plugins_dir.join(id);
    if !dest.exists() {
        return Err(format!("plugin non installato: {}", dest.display()));
    }
    std::fs::remove_dir_all(&dest)
        .map_err(|error| format!("rimozione {}: {error}", dest.display()))?;
    Ok(dest.display().to_string())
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

    #[test]
    fn new_window_exact_and_long_forms() {
        let cli = parse_strs(&["-n"]);
        assert!(cli.new_window);
        assert!(cli.paths.is_empty() && cli.gotos.is_empty());
        let cli = parse_strs(&["--new-window", "a.txt"]);
        assert!(cli.new_window);
        assert_eq!(cli.paths, vec![PathBuf::from("a.txt")]);
        assert!(cli.gotos.is_empty());
    }

    #[test]
    fn n_line_attached_gives_path_and_goto() {
        let cli = parse_strs(&["-n12", "a.txt"]);
        assert!(!cli.new_window);
        assert_eq!(cli.paths, vec![PathBuf::from("a.txt")]);
        assert_eq!(cli.gotos, vec![goto("a.txt", 12, 1)]);
    }

    #[test]
    fn n_line_survives_other_flags_and_clears_after_use() {
        let cli = parse_strs(&["-n7", "--no-session", "a.txt", "b.txt"]);
        assert_eq!(
            cli.paths,
            vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
        assert_eq!(cli.gotos, vec![goto("a.txt", 7, 1)]);
        let cli = parse_strs(&["-n3", "--", "a.txt"]);
        assert_eq!(cli.gotos, vec![goto("a.txt", 3, 1)]);
    }

    #[test]
    fn n_zero_clamps_to_line_one() {
        let cli = parse_strs(&["-n0", "a.txt"]);
        assert_eq!(cli.gotos, vec![goto("a.txt", 1, 1)]);
    }

    #[test]
    fn n_line_without_positional_is_ignored() {
        let cli = parse_strs(&["-n12"]);
        assert!(cli.paths.is_empty() && cli.gotos.is_empty());
        assert!(cli.error.is_none());
        assert!(!cli.new_window);
    }

    #[test]
    fn n_with_nondigits_is_positional() {
        let cli = parse_strs(&["-nabc", "-n12x"]);
        assert_eq!(
            cli.paths,
            vec![PathBuf::from("-nabc"), PathBuf::from("-n12x")]
        );
        assert!(cli.gotos.is_empty());
        assert!(!cli.new_window);
    }

    #[test]
    fn diff_pair_is_consumed_blindly_and_not_positional() {
        let cli = parse_strs(&["-d", "a.txt", "b.txt", "c.txt"]);
        assert_eq!(
            cli.diff,
            Some((PathBuf::from("a.txt"), PathBuf::from("b.txt")))
        );
        assert_eq!(cli.paths, vec![PathBuf::from("c.txt")]);
        let cli = parse_strs(&["--diff", "--help", "x.txt"]);
        assert_eq!(
            cli.diff,
            Some((PathBuf::from("--help"), PathBuf::from("x.txt")))
        );
        assert!(!cli.show_help);
    }

    #[test]
    fn diff_without_two_files_is_an_error() {
        for args in [&["-d"][..], &["--diff", "a.txt"][..], &["-d", "a.txt"][..]] {
            let cli = parse_strs(args);
            assert_eq!(
                cli.error.as_deref(),
                Some("opzione -d/--diff richiede due file")
            );
            assert_eq!(cli.diff, None);
        }
    }

    #[test]
    fn dir_options_take_next_token_or_equals_value() {
        let cli = parse_strs(&["--user-data-dir", "/tmp/home"]);
        assert_eq!(cli.user_data_dir, Some(PathBuf::from("/tmp/home")));
        assert!(cli.paths.is_empty());
        let cli = parse_strs(&["--user-data-dir=/tmp/home2"]);
        assert_eq!(cli.user_data_dir, Some(PathBuf::from("/tmp/home2")));
        let cli = parse_strs(&["--plugins-dir", "/tmp/plug"]);
        assert_eq!(cli.plugins_dir, Some(PathBuf::from("/tmp/plug")));
        let cli = parse_strs(&["--plugins-dir=/tmp/plug2"]);
        assert_eq!(cli.plugins_dir, Some(PathBuf::from("/tmp/plug2")));
        assert!(cli.paths.is_empty());
    }

    #[test]
    fn dir_options_without_value_are_errors() {
        let cases: &[(&[&str], &str)] = &[
            (&["--user-data-dir"], "opzione --user-data-dir senza valore"),
            (
                &["--user-data-dir="],
                "opzione --user-data-dir senza valore",
            ),
            (&["--plugins-dir"], "opzione --plugins-dir senza valore"),
            (&["--plugins-dir="], "opzione --plugins-dir senza valore"),
            (
                &["--install-plugin"],
                "opzione --install-plugin senza valore",
            ),
            (
                &["--install-plugin="],
                "opzione --install-plugin senza valore",
            ),
            (
                &["--uninstall-plugin"],
                "opzione --uninstall-plugin senza valore",
            ),
            (
                &["--uninstall-plugin="],
                "opzione --uninstall-plugin senza valore",
            ),
        ];
        for &(args, message) in cases {
            assert_eq!(parse_strs(args).error.as_deref(), Some(message));
        }
    }

    #[test]
    fn status_list_and_disable_gpu_flags() {
        let cli = parse_strs(&["--status", "--list-plugins", "--disable-gpu"]);
        assert!(cli.status && cli.list_plugins && cli.disable_gpu);
        assert!(cli.paths.is_empty());
    }

    #[test]
    fn install_and_uninstall_plugin_values() {
        let cli = parse_strs(&["--install-plugin", "/tmp/src"]);
        assert_eq!(cli.install_plugin, Some(PathBuf::from("/tmp/src")));
        let cli = parse_strs(&["--install-plugin=/tmp/src2"]);
        assert_eq!(cli.install_plugin, Some(PathBuf::from("/tmp/src2")));
        let cli = parse_strs(&["--uninstall-plugin", "example.hello"]);
        assert_eq!(cli.uninstall_plugin.as_deref(), Some("example.hello"));
        let cli = parse_strs(&["--uninstall-plugin=example.hello"]);
        assert_eq!(cli.uninstall_plugin.as_deref(), Some("example.hello"));
    }

    #[test]
    fn legacy_aliases_map_to_no_plugins_and_no_session() {
        let cli = parse_strs(&["--disable-extensions"]);
        assert!(cli.no_plugins && cli.paths.is_empty());
        let cli = parse_strs(&["-noPlugin"]);
        assert!(cli.no_plugins && cli.paths.is_empty());
        let cli = parse_strs(&["-nosession"]);
        assert!(cli.no_session && cli.paths.is_empty());
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxipad-cli-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_plugin(dir: &Path, id: &str, name: &str, version: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            dir.join("plugin.toml"),
            format!(
                "schema = 1\nid = \"{id}\"\nname = \"{name}\"\nversion = \"{version}\"\napi = 1\n"
            ),
        )
        .unwrap();
        std::fs::write(dir.join("plugin.wasm"), b"wasm").unwrap();
        std::fs::write(dir.join("plugin.sig"), "sig").unwrap();
    }

    #[test]
    fn list_plugins_reads_manifests_sorted_by_dir() {
        let root = temp_root("list");
        let plugins = root.join("plugins");
        write_plugin(&plugins.join("zeta"), "aaa.first", "First", "1.0.0");
        write_plugin(&plugins.join("alpha"), "zzz.last", "Last", "2.0.0");
        std::fs::create_dir_all(plugins.join("no-manifest")).unwrap();
        std::fs::write(plugins.join("a-file"), "x").unwrap();
        let text = list_plugins(&plugins).unwrap();
        assert_eq!(text, "zzz.last\tLast\t2.0.0\naaa.first\tFirst\t1.0.0");
        assert_eq!(list_plugins(&root.join("absent")).unwrap(), "");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_plugin_copies_files_and_rejects_duplicates_and_bad_ids() {
        let root = temp_root("install");
        let src = root.join("src");
        write_plugin(&src, "example.hello", "Hello", "0.1.0");
        std::fs::write(src.join("extra.txt"), "extra").unwrap();
        std::fs::create_dir_all(src.join("subdir")).unwrap();
        let plugins = root.join("plugins");
        let dest = install_plugin(&src, &plugins).unwrap();
        assert_eq!(dest, plugins.join("example.hello").display().to_string());
        for name in ["plugin.toml", "plugin.wasm", "plugin.sig", "extra.txt"] {
            assert!(plugins.join("example.hello").join(name).is_file(), "{name}");
        }
        assert!(!plugins.join("example.hello").join("subdir").exists());
        let err = install_plugin(&src, &plugins).unwrap_err();
        assert!(err.contains("già installato"), "{err}");

        let incomplete = root.join("incomplete");
        std::fs::create_dir_all(&incomplete).unwrap();
        std::fs::write(incomplete.join("plugin.toml"), "schema = 1\n").unwrap();
        assert!(install_plugin(&incomplete, &plugins).is_err());

        let bad = root.join("bad");
        write_plugin(&bad, "../evil", "Evil", "0.1.0");
        assert!(install_plugin(&bad, &plugins).is_err());
        assert!(!root.join("evil").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uninstall_plugin_removes_only_installed_valid_ids() {
        let root = temp_root("uninstall");
        let src = root.join("src");
        write_plugin(&src, "example.hello", "Hello", "0.1.0");
        let plugins = root.join("plugins");
        install_plugin(&src, &plugins).unwrap();
        let removed = uninstall_plugin("example.hello", &plugins).unwrap();
        assert_eq!(removed, plugins.join("example.hello").display().to_string());
        assert!(!plugins.join("example.hello").exists());
        assert!(uninstall_plugin("example.hello", &plugins).is_err());
        assert!(uninstall_plugin("../evil", &plugins).is_err());
        assert!(uninstall_plugin("..", &plugins).is_err());
        assert!(uninstall_plugin("", &plugins).is_err());
        assert!(plugins.exists());
        let _ = std::fs::remove_dir_all(&root);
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
