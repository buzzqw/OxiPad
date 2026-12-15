//! Probe dei builtin locali: Git completo, Compare tra file,
//! formatter esterni presenti/assenti, FTP su server locale.
//! I test si saltano da soli quando mancano prerequisiti (git,
//! server FTP su 127.0.0.1:2121), come il test git esistente.

use std::path::PathBuf;

use oxi_plugin::builtin::{
    BuiltinPlugin, ComparePlugin, FormatterPlugin, FtpPlugin, GitPlugin, SpreadsheetPlugin,
    TextToolsPlugin,
};
use serde_json::json;

fn tmpdir(tag: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("oxi-probe-{tag}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn git(dir: &std::path::Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[test]
fn git_all_read_only_commands() {
    let dir = tmpdir("git");
    if !git(&dir, &["init", "-q"])
        || !git(&dir, &["config", "user.email", "probe@localhost"])
        || !git(&dir, &["config", "user.name", "probe"])
    {
        std::fs::remove_dir_all(&dir).ok();
        return;
    }
    let file = dir.join("doc.txt");
    std::fs::write(&file, "riga uno\n").unwrap();
    assert!(git(&dir, &["add", "doc.txt"]));
    assert!(git(&dir, &["commit", "-q", "-m", "primo"]));
    std::fs::write(&file, "riga uno\nriga due\n").unwrap();
    assert!(git(&dir, &["add", "doc.txt"]));

    let plugin = GitPlugin::new();
    let dir_s = dir.to_string_lossy().into_owned();
    let call = |cmd: &str, extra: serde_json::Value| {
        let mut args = json!({"directory": dir_s});
        if let Some(obj) = extra.as_object() {
            for (k, v) in obj {
                args.as_object_mut().unwrap().insert(k.clone(), v.clone());
            }
        }
        plugin.call(cmd, &args)
    };
    let out = |cmd: &str, extra: serde_json::Value| -> String {
        call(cmd, extra)
            .unwrap_or_else(|e| panic!("{cmd}: {e}"))
            .get("output")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };

    let status = out("status", json!({}));
    assert!(status.contains("doc.txt"), "status: {status}");
    let branch = out("branch", json!({}));
    assert!(
        !branch.trim().is_empty() && branch != "(nessun output)",
        "branch: {branch}"
    );
    let branches = out("branches", json!({}));
    assert!(
        branches.contains("doc") || branches.contains('*') || !branches.trim().is_empty(),
        "branches: {branches}"
    );
    let log = out("log", json!({}));
    assert!(log.contains("primo"), "log: {log}");
    let staged = out("diff_staged", json!({}));
    assert!(staged.contains("riga due"), "diff_staged: {staged}");
    let _diff = out("diff", json!({})); // nulla di non staged: ok anche vuoto
    let config = out("config", json!({}));
    assert!(config.contains("probe@localhost"), "config: {config}");
    let blame = out("blame", json!({"path": file.to_string_lossy()}));
    assert!(
        blame.contains("riga uno") && blame.contains("probe"),
        "blame: {blame}"
    );

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn compare_diff_files_and_panel_other() {
    let dir = tmpdir("compare");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "uno\ndue\n").unwrap();
    std::fs::write(&b, "uno\nDUE\ntre\n").unwrap();
    let plugin = ComparePlugin::new();
    let out = plugin
        .call(
            "diff_files",
            &json!({"path": a.to_string_lossy(), "other_file": b.to_string_lossy()}),
        )
        .expect("diff_files");
    let text = out["output"].as_str().unwrap();
    assert!(
        text.contains("-due") && text.contains("+DUE") && text.contains("+tre"),
        "{text}"
    );

    let out = plugin
        .call(
            "diff",
            &json!({"text": "uno\ndue\n", "params": {"inputs": {"other": "uno\nDUE\n"}}}),
        )
        .expect("diff da pannello");
    assert!(out["output"].as_str().unwrap().contains("DUE"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn spreadsheet_evaluate_sort_and_tabularx() {
    let plugin = SpreadsheetPlugin::new();

    // evaluate: le formule `=…` delle righe diventano il valore calcolato.
    let out = plugin
        .call(
            "evaluate",
            &json!({"text": "a,b,c\n1,2,=SUM(A2:B2)\n4,5,=SUM(A2:B3)\n"}),
        )
        .expect("evaluate");
    let text = out["replacement"].as_str().unwrap();
    assert!(
        text.contains("1,2,3") && text.contains("4,5,12"),
        "formule valutate attese: {text}"
    );

    // sort: colonna 0-based dai soli args; intestazione ferma se chiesta.
    let out = plugin
        .call(
            "sort",
            &json!({"text": "nome,eta\nBruno,2\nAnna,1\n", "column": 1}),
        )
        .expect("sort per colonna numerica");
    assert_eq!(
        out["replacement"].as_str().unwrap(),
        "Anna,1\nBruno,2\nnome,eta\n",
        "sort senza intestazione ordina tutte le righe per la colonna 1 (numeri prima dei testi)"
    );
    let out = plugin
        .call(
            "sort",
            &json!({
                "text": "nome,eta\nBruno,2\nAnna,1\n",
                "column": "eta",
                "params": {"checks": {"header": true, "ascending": true}},
            }),
        )
        .expect("sort per nome colonna con intestazione");
    assert_eq!(
        out["replacement"].as_str().unwrap(),
        "nome,eta\nAnna,1\nBruno,2\n",
        "con intestazione la prima riga resta ferma e si ordina per «eta»"
    );
    // Argomento mancante: errore chiaro.
    let err = plugin.call("sort", &json!({"text": "b,2\na,1\n"}));
    let message = err
        .expect_err("sort senza colonna deve fallire")
        .to_string();
    assert!(message.contains("indica la colonna"), "{message}");

    // to_tabularx: prima riga = intestazione, resto = dati, didascalia dai campi.
    let out = plugin
        .call(
            "to_tabularx",
            &json!({"text": "nome,eta\nAnna,1\n", "caption": "Persone"}),
        )
        .expect("to_tabularx");
    let text = out["output"].as_str().unwrap();
    assert!(
        text.contains("\\begin{tabularx}")
            && text.contains("\\textbf{nome}")
            && text.contains("Anna")
            && text.contains("\\caption{Persone}"),
        "{text}"
    );
}

#[test]
fn text_tools_preserve_trailing_newline() {
    let plugin = TextToolsPlugin::new();
    let sorted = plugin
        .call("sort_lines", &json!({"text": "b\na\n"}))
        .unwrap();
    assert_eq!(sorted["replacement"].as_str().unwrap(), "a\nb\n");
    let trimmed = plugin
        .call("trim_trailing", &json!({"text": "a  \nb \n"}))
        .unwrap();
    assert_eq!(trimmed["replacement"].as_str().unwrap(), "a\nb\n");
}

#[test]
fn formatter_tools_present_or_graceful() {
    let plugin = FormatterPlugin::new();
    // (comando, testo, path, programma atteso in caso di errore)
    let cases: &[(&str, &str, &str, &str)] = &[
        (
            "rustfmt",
            "fn main(){println!(\"x\");}\n",
            "x.rs",
            "rustfmt",
        ),
        ("black", "x=1\n", "x.py", "black"),
        ("ruff", "x=1\n", "x.py", "ruff"),
        ("prettier", "const x={a:1};\n", "x.js", "prettier"),
        ("gofmt", "package p\nfunc f(){}\n", "x.go", "gofmt"),
        (
            "clang_format",
            "int main(){return 0;}\n",
            "x.c",
            "clang-format",
        ),
        ("shfmt", "echo  hi\n", "x.sh", "shfmt"),
        ("latexindent", "\\section{A}\n", "x.tex", "latexindent"),
    ];
    for (cmd, text, path, program) in cases {
        let result = plugin.call(cmd, &json!({"text": text, "path": path}));
        match result {
            Ok(value) => {
                assert!(
                    value.get("replacement").and_then(|v| v.as_str()).is_some(),
                    "{cmd}: ok senza replacement: {value}"
                );
            }
            Err(error) => {
                let msg = error.to_string();
                assert!(
                    msg.contains(program)
                        || msg.contains("No such file")
                        || msg.to_ascii_lowercase().contains("non trovato")
                        || msg.contains("os error 2"),
                    "{cmd}: errore non attribuibile a {program}: {msg}"
                );
                eprintln!("{cmd}: strumento assente/non riuscito (atteso qui): {msg}");
            }
        }
    }
}

#[test]
fn formatter_generic_json_xml_and_unconfigured() {
    let plugin = FormatterPlugin::new();
    let json_out = plugin
        .call(
            "format",
            &json!({"text": "{\"b\":1}", "language": "json", "formatter_command": ""}),
        )
        .expect("json nativo");
    assert_eq!(
        json_out["replacement"].as_str().unwrap(),
        "{\n  \"b\": 1\n}"
    );
    let xml_out = plugin
        .call(
            "format",
            &json!({"text": "<a><b>x</b></a>", "language": "xml", "formatter_command": ""}),
        )
        .expect("xml nativo");
    assert!(
        xml_out["replacement"]
            .as_str()
            .unwrap()
            .contains("<b>x</b>")
    );
    // Senza lingua/comando: errore chiaro (il desktop deve passarli).
    let err = plugin.call(
        "format",
        &json!({"text": "x", "language": "", "formatter_command": ""}),
    );
    assert!(err.is_err(), "{err:?}");
}

#[test]
fn ftp_list_and_get_on_local_server() {
    // Server FTP di prova su 127.0.0.1:2121 (utente utente/segreta);
    // senza server il test si salta.
    if std::net::TcpStream::connect(("127.0.0.1", 2121)).is_err() {
        eprintln!("SKIP: nessun server FTP su 127.0.0.1:2121");
        return;
    }
    let plugin = FtpPlugin::new();
    let list = plugin
        .call(
            "list",
            &json!({"text": "ftp://utente:segreta@127.0.0.1:2121/"}),
        )
        .expect("FTP list locale");
    let text = list["output"].as_str().unwrap();
    assert!(text.contains("saluto.txt"), "list: {text}");

    let get = plugin
        .call(
            "get",
            &json!({"text": "ftp://utente:segreta@127.0.0.1:2121/saluto.txt"}),
        )
        .expect("FTP get locale");
    let text = get["output"].as_str().unwrap_or_default();
    assert!(!text.trim().is_empty(), "get vuoto: {get}");
}
