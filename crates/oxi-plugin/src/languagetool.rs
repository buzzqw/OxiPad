//! LanguageTool locale, come `plugins/language_tool_plugin.py` di
//! NotePadPQ: mascheramento del markup LaTeX a lunghezza costante,
//! richiesta al server HTTP (`/v2/check`), avvio automatico del server
//! locale e lettura dei suggerimenti.
//!
//! Gli offset di LanguageTool sono in **caratteri** del testo inviato; il
//! mascheramento non cambia né la lunghezza né le righe, quindi valgono
//! anche sul testo originale.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:8081/v2/check";
pub const DEFAULT_LANGUAGE: &str = "it";
/// Pausa dopo l'ultima modifica prima del controllo automatico.
pub const CHECK_DELAY_MS: u64 = 900;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

const MATH_ENVIRONMENTS: [&str; 12] = [
    "equation",
    "equation*",
    "align",
    "align*",
    "alignat",
    "alignat*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "displaymath",
    "math",
];
/// Comandi il cui argomento non è prosa (etichette, chiavi, file).
const STRUCTURAL: [&str; 24] = [
    "begin",
    "end",
    "documentclass",
    "usepackage",
    "requirepackage",
    "label",
    "ref",
    "eqref",
    "pageref",
    "cite",
    "citet",
    "citep",
    "parencite",
    "textcite",
    "autocite",
    "include",
    "input",
    "includeonly",
    "bibliography",
    "bibliographystyle",
    "graphicspath",
    "href",
    "url",
    "path",
];

/// Un suggerimento di LanguageTool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Inizio e lunghezza, in caratteri.
    pub offset: usize,
    pub length: usize,
    pub message: String,
    pub short_message: String,
    pub rule_id: String,
    pub category: String,
    /// Al massimo otto, come upstream.
    pub replacements: Vec<String>,
}

/// Le corrispondenze della risposta JSON (`_parse_matches`).
pub fn parse_matches(body: &str) -> Result<Vec<Match>, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|e| format!("risposta non valida: {e}"))?;
    let Some(matches) = value.get("matches").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
    Ok(matches
        .iter()
        .filter_map(|m| {
            let offset = usize::try_from(m.get("offset")?.as_i64()?).ok()?;
            let length = usize::try_from(m.get("length")?.as_i64()?).ok()?;
            if length == 0 {
                return None;
            }
            let rule = m.get("rule");
            let message = text(m.get("message"));
            Some(Match {
                offset,
                length,
                message: if message.is_empty() {
                    "Possibile errore linguistico".to_string()
                } else {
                    message
                },
                short_message: text(m.get("shortMessage")),
                rule_id: text(rule.and_then(|r| r.get("id"))),
                category: text(
                    rule.and_then(|r| r.get("category"))
                        .and_then(|c| c.get("id")),
                ),
                replacements: m
                    .get("replacements")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(|r| r.get("value").and_then(Value::as_str))
                            .take(8)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect())
}

/// Maschera il markup LaTeX come `_mask_latex`: commenti, formule
/// (`$…$`, `$$…$$`, `\[…\]`, `\(…\)`, ambienti matematici), nomi dei
/// comandi, argomenti dei comandi strutturali (`\label{…}`, `\cite{…}`…) e
/// le sole graffe degli altri (`\emph{testo}` resta controllato). Le
/// righe restano dove sono; `visible[i]` dice se il carattere `i` è prosa.
pub fn mask_latex(text: &str) -> (String, Vec<bool>) {
    let src: Vec<char> = text.chars().collect();
    let mut chars = src.clone();
    let mut visible = vec![true; src.len()];
    let mut mask = |start: usize, end: usize, chars: &mut Vec<char>| {
        for i in start..end.min(src.len()) {
            if src[i] != '\n' {
                chars[i] = ' ';
                visible[i] = false;
            }
        }
    };
    let find = |from: usize, needle: &[char]| -> Option<usize> {
        (from..src.len().saturating_sub(needle.len() - 1)).find(|&i| src[i..].starts_with(needle))
    };
    // Commenti.
    let mut i = 0;
    while i < src.len() {
        if src[i] == '%' && (i == 0 || src[i - 1] != '\\') {
            let end = (i..src.len())
                .find(|&j| src[j] == '\n')
                .unwrap_or(src.len());
            mask(i, end, &mut chars);
            i = end;
        } else {
            i += 1;
        }
    }
    // Ambienti matematici (il primo \end di uno qualsiasi chiude, come la
    // regex non avida di upstream).
    let lower: Vec<char> = src.iter().map(|c| c.to_ascii_lowercase()).collect();
    let env_at = |i: usize, word: &str| -> Option<usize> {
        let prefix: Vec<char> = format!("\\{word}").chars().collect();
        if !lower[i..].starts_with(&prefix) {
            return None;
        }
        let mut j = i + prefix.len();
        while j < src.len() && src[j].is_whitespace() {
            j += 1;
        }
        if src.get(j) != Some(&'{') {
            return None;
        }
        let close = (j..src.len()).find(|&k| src[k] == '}')?;
        let name: String = src[j + 1..close].iter().collect();
        MATH_ENVIRONMENTS
            .contains(&name.to_ascii_lowercase().as_str())
            .then_some(close + 1)
    };
    let mut i = 0;
    while i < src.len() {
        if src[i] == '\\'
            && let Some(after) = env_at(i, "begin")
        {
            let end = (after..src.len())
                .find_map(|k| (src[k] == '\\').then(|| env_at(k, "end")).flatten());
            if let Some(end) = end {
                mask(i, end, &mut chars);
                i = end;
                continue;
            }
        }
        i += 1;
    }
    for (open, close) in [(['\\', '['], ['\\', ']']), (['\\', '('], ['\\', ')'])] {
        let mut from = 0;
        while let Some(start) = find(from, &open) {
            let Some(end) = find(start + 2, &close) else {
                break;
            };
            mask(start, end + 2, &mut chars);
            from = end + 2;
        }
    }
    // $…$ e $$…$$ non preceduti da barra.
    let mut i = 0;
    while i < src.len() {
        if src[i] == '$' && (i == 0 || src[i - 1] != '\\') {
            let delimiter: &[char] = if src.get(i + 1) == Some(&'$') {
                &['$', '$']
            } else {
                &['$']
            };
            if let Some(end) = find(i + delimiter.len(), delimiter) {
                mask(i, end + delimiter.len(), &mut chars);
                i = end + delimiter.len();
                continue;
            }
        }
        i += 1;
    }
    let group_end = |start: usize, open: char, close: char| -> Option<usize> {
        if src.get(start) != Some(&open) {
            return None;
        }
        let mut depth = 0i32;
        for (k, &c) in src.iter().enumerate().skip(start) {
            if c == '\\' {
                continue;
            }
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
        }
        None
    };
    // Comandi con lettere: nome mascherato, argomenti secondo il comando.
    let mut i = 0;
    while i < src.len() {
        if src[i] != '\\'
            || !src
                .get(i + 1)
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == '@')
        {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < src.len() && (src[j].is_ascii_alphabetic() || src[j] == '@') {
            j += 1;
        }
        let name: String = src[i + 1..j]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if src.get(j) == Some(&'*') {
            j += 1;
        }
        mask(i, j, &mut chars);
        let mut cursor = j;
        while cursor < src.len() && matches!(src[cursor], ' ' | '\t') {
            cursor += 1;
        }
        if let Some(end) = group_end(cursor, '[', ']') {
            mask(cursor, end + 1, &mut chars);
            cursor = end + 1;
        }
        if let Some(end) = group_end(cursor, '{', '}') {
            if STRUCTURAL.contains(&name.as_str()) {
                mask(cursor, end + 1, &mut chars);
            } else {
                mask(cursor, cursor + 1, &mut chars);
                mask(end, end + 1, &mut chars);
            }
        }
        i = j;
    }
    // Comandi a simbolo (\%, \&, \_…) e \\.
    let mut i = 0;
    while i + 1 < src.len() {
        if src[i] == '\\'
            && (src[i + 1] == '\\'
                || !(src[i + 1].is_ascii_alphabetic() || src[i + 1].is_whitespace()))
        {
            mask(i, i + 2, &mut chars);
            i += 2;
        } else {
            i += 1;
        }
    }
    (chars.into_iter().collect(), visible)
}

/// Indirizzi web (`http…` fino al primo spazio) sostituiti da spazi:
/// LanguageTool li segnalerebbe come errori di ortografia.
pub fn mask_urls(text: &str, visible: &mut [bool]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let at_word =
            i == 0 || chars[i - 1].is_whitespace() || matches!(chars[i - 1], '(' | '<' | '[' | '{');
        let starts = |p: &str| chars[i..].iter().take(p.len()).copied().eq(p.chars());
        if at_word && (starts("http://") || starts("https://") || starts("www.")) {
            while i < chars.len() && !chars[i].is_whitespace() {
                chars[i] = ' ';
                if let Some(v) = visible.get_mut(i) {
                    *v = false;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    chars.into_iter().collect()
}

fn port_of(endpoint: &str) -> Option<u16> {
    let after_scheme = endpoint.split("://").nth(1).unwrap_or(endpoint);
    let authority = after_scheme.split('/').next().unwrap_or("");
    authority.rsplit_once(':').and_then(|(_, p)| p.parse().ok())
}

fn is_local(endpoint: &str) -> bool {
    let after_scheme = endpoint.split("://").nth(1).unwrap_or(endpoint);
    let host = after_scheme.split('/').next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1")
}

fn on_path(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        return path.is_file().then_some(path);
    }
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|dir| dir.join(program))
        .find(|candidate| candidate.is_file())
}

/// Server avviato da OxiPad: si ferma con [`stop_server`].
static SERVER: Mutex<Option<std::process::Child>> = Mutex::new(None);

/// Avvia il server locale se l'endpoint è su questa macchina, come
/// `_start_server_if_needed`: `command` (vuoto = `languagetool`, poi
/// `languagetool-server`), con `--http` e `--port` aggiunti se mancano.
/// Attende che la porta accetti connessioni (l'avvio Java è lento).
pub fn start_server(endpoint: &str, command: &str) -> bool {
    if !is_local(endpoint) {
        return false;
    }
    let port = port_of(endpoint).unwrap_or(8081);
    if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
        return true;
    }
    let mut slot = SERVER.lock().unwrap_or_else(|e| e.into_inner());
    let running = slot
        .as_mut()
        .is_some_and(|child| matches!(child.try_wait(), Ok(None)));
    if !running {
        let custom: Vec<String> = command.split_whitespace().map(str::to_string).collect();
        let mut candidates: Vec<Vec<String>> = Vec::new();
        if !custom.is_empty() {
            candidates.push(custom);
        }
        for name in [
            "languagetool",
            "languagetool-server",
            "languagetool-http-server",
        ] {
            if !candidates.iter().any(|c| c[0] == name) {
                candidates.push(vec![name.to_string()]);
            }
        }
        for mut args in candidates {
            let Some(program) = on_path(&args[0]) else {
                continue;
            };
            let joined = args.join(" ").to_lowercase();
            if args[0].ends_with("languagetool")
                && !joined.contains("--http")
                && !joined.contains("httpserver")
            {
                args.push("--http".into());
            }
            if !joined.contains("--port") {
                args.push("--port".into());
                args.push(port.to_string());
            }
            let spawned = std::process::Command::new(program)
                .args(&args[1..])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(child) = spawned {
                *slot = Some(child);
                break;
            }
        }
    }
    if slot.is_none() {
        return false;
    }
    drop(slot);
    for _ in 0..75 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    false
}

/// Ferma il server avviato da OxiPad (all'uscita, come upstream).
pub fn stop_server() {
    let mut slot = SERVER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut child) = slot.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Controlla `text` (già mascherato). Con `auto_start` avvia il server
/// locale se non risponde e riprova, come il worker di upstream.
pub fn check(
    endpoint: &str,
    language: &str,
    text: &str,
    auto_start: bool,
    command: &str,
) -> Result<Vec<Match>, String> {
    let post = || {
        oxi_http::post_form(
            endpoint,
            &[("language", language), ("text", text)],
            REQUEST_TIMEOUT,
        )
        .map_err(|e| e.to_string())
    };
    let response = match post() {
        Ok(response) => response,
        Err(error) => {
            if !(auto_start && start_server(endpoint, command)) {
                return Err(error);
            }
            // Il server può rispondere prima di aver caricato i modelli.
            let mut last = error;
            let mut ok = None;
            for attempt in 0..8u64 {
                match post() {
                    Ok(response) => {
                        ok = Some(response);
                        break;
                    }
                    Err(e) => last = e,
                }
                std::thread::sleep(Duration::from_millis((500 * (attempt + 1)).min(1500)));
            }
            ok.ok_or(last)?
        }
    };
    parse_matches(&response.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        mask_latex(text).0
    }

    #[test]
    fn latex_mask_keeps_prose_and_positions() {
        let text = "\\section{Introduzione} Il testo \\emph{importante} % nota\nvedi \\ref{fig:a} e $x^2$ \\cite[p.~3]{knuth} fine.\\\\\n\\begin{equation}\na=b\n\\end{equation}\nDopo \\[y\\] e \\(z\\) 50\\% ok.";
        let (masked, visible) = mask_latex(text);
        assert_eq!(masked.chars().count(), text.chars().count());
        assert_eq!(masked.lines().count(), text.lines().count());
        assert_eq!(visible.len(), text.chars().count());
        let words: Vec<&str> = masked.split_whitespace().collect();
        assert_eq!(
            words,
            [
                "Introduzione",
                "Il",
                "testo",
                "importante",
                "vedi",
                "e",
                "fine.",
                "Dopo",
                "e",
                "50",
                "ok."
            ],
            "{masked:?}"
        );
        // Il carattere di «Introduzione» è prosa, la barra no.
        assert!(visible[9] && !visible[0]);
        assert_eq!(shown("\\textbf{a {b} c}"), "        a {b} c ");
    }

    #[test]
    fn check_posts_language_and_text_to_the_server() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                request.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&request);
                if let Some(head_end) = text.find("\r\n\r\n") {
                    let length: usize = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if request.len() >= head_end + 4 + length {
                        break;
                    }
                }
            }
            let body = r#"{"matches":[{"message":"m","offset":0,"length":3,"replacements":[],"rule":{"id":"X"}}]}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        let endpoint = format!("http://127.0.0.1:{port}/v2/check");
        let matches = check(&endpoint, "it", "ciao a tutti", false, "").unwrap();
        assert_eq!(matches.len(), 1);
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v2/check"));
        assert!(
            request.contains("language=it") && request.contains("text=ciao"),
            "{request}"
        );
        // Porta chiusa e niente avvio: errore spiegato.
        assert!(check("http://127.0.0.1:9/v2/check", "it", "x", false, "").is_err());
    }

    #[test]
    fn urls_and_matches() {
        let mut visible = vec![true; 30];
        assert_eq!(
            mask_urls("vedi https://x.it/a ora", &mut visible),
            "vedi                ora"
        );
        assert!(!visible[5] && visible[0]);
        let body = r#"{"matches":[{"message":"Errore","shortMessage":"Ort","offset":3,"length":4,
            "replacements":[{"value":"a"},{"value":"b"}],"rule":{"id":"R1","category":{"id":"TYPOS"}}},
            {"message":"vuoto","offset":1,"length":0}]}"#;
        let matches = parse_matches(body).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(
            matches[0],
            Match {
                offset: 3,
                length: 4,
                message: "Errore".into(),
                short_message: "Ort".into(),
                rule_id: "R1".into(),
                category: "TYPOS".into(),
                replacements: vec!["a".into(), "b".into()],
            }
        );
        assert!(parse_matches("no").is_err());
        assert_eq!(port_of("http://127.0.0.1:8081/v2/check"), Some(8081));
        assert!(is_local("http://localhost:8010/v2/check"));
        assert!(!is_local("https://api.languagetool.org/v2/check"));
    }
}
