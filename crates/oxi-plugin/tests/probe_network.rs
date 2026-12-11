//! Probe end-to-end dei builtin di rete contro server HTTP locali
//! usa-e-getta: verifica costruzione della richiesta e parsing della
//! risposta (i parser puri sono coperti dai test in `builtin.rs`).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use oxi_plugin::builtin::{
    AiPlugin, BuiltinPlugin, LanguageToolPlugin, RestPlugin, WebSearchPlugin,
};
use serde_json::json;

/// Avvia un server HTTP che accetta una richiesta, la registra e
/// risponde con `body`. Restituisce (url_base, handle, richiesta).
fn one_shot(
    body: &str,
    content_type: &str,
) -> (String, Arc<Mutex<String>>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(String::new()));
    let seen2 = seen.clone();
    let body = body.to_string();
    let content_type = content_type.to_string();
    let handle = std::thread::spawn(move || {
        listener.set_nonblocking(false).unwrap();
        if let Ok((mut stream, _)) = listener.accept() {
            stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            // Legge finche' il corpo non e' completo (Content-Length)
            // o la connessione tace; i client dei plugin chiudono o
            // restano in attesa della risposta.
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        let text = String::from_utf8_lossy(&buf);
                        if let Some(pos) = text.find("\r\n\r\n") {
                            let head = &text[..pos];
                            let len = head.lines().find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            });
                            if let Some(len) = len {
                                if text.len() >= pos + 4 + len {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        if buf.len() > 64 * 1024 {
                            break;
                        }
                    }
                }
            }
            *seen2.lock().unwrap() = String::from_utf8_lossy(&buf).into_owned();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}/"), seen, handle)
}

#[test]
fn rest_get_success() {
    let (url, seen, handle) = one_shot("ciao rest\n", "text/plain");
    let plugin = RestPlugin::new();
    let full = format!("{url}pagina?x=1");
    let out = plugin
        .call("get", &json!({"text": full}))
        .expect("GET locale deve riuscire");
    let text = out["output"].as_str().unwrap();
    assert!(text.contains("200"), "{text}");
    assert!(text.contains("ciao rest"), "{text}");
    handle.join().unwrap();
    let req = seen.lock().unwrap().clone();
    assert!(req.starts_with("GET /pagina?x=1"), "{req}");
}

#[test]
fn rest_request_panel_post_sends_headers_and_body() {
    let (url, seen, handle) = one_shot(r#"{"ok":true}"#, "application/json");
    let plugin = RestPlugin::new();
    let out = plugin
        .call(
            "request",
            &json!({
                "text": "",
                "params": {"inputs": {
                    "method": "POST",
                    "url": url,
                    "headers": "X-Probe: si",
                    "body": "corpo-probe"
                }}
            }),
        )
        .expect("POST locale deve riuscire");
    let text = out["output"].as_str().unwrap_or_default();
    assert!(
        text.contains("200") && text.contains("\"ok\":true"),
        "{out}"
    );
    handle.join().unwrap();
    let req = seen.lock().unwrap().clone();
    assert!(req.starts_with("POST /"), "{req}");
    assert!(req.to_ascii_lowercase().contains("x-probe: si"), "{req}");
    assert!(req.contains("corpo-probe"), "{req}");
}

#[test]
fn websearch_wikipedia_and_duckduckgo_success() {
    // Unico test che tocca le env dei due endpoint: sequenziale al suo
    // interno, gli altri test del binario non le usano.
    let wiki_body =
        r#"{"query":{"search":[{"title":"LaTeX","snippet":"<span>LaTeX</span> sistema"}]}}"#;
    let (wiki_url, seen, handle) = one_shot(wiki_body, "application/json");
    unsafe { std::env::set_var("OXIPAD_WIKIPEDIA_API", wiki_url.trim_end_matches('/')) };
    let plugin = WebSearchPlugin::new();
    let out = plugin
        .call("wikipedia", &json!({"text": "latex"}))
        .expect("Wikipedia locale deve riuscire");
    let text = out["output"].as_str().unwrap();
    assert!(text.contains("LaTeX") && text.contains("sistema"), "{text}");
    handle.join().unwrap();
    assert!(seen.lock().unwrap().contains("srsearch=latex"));

    let ddg_body = r##"<a class="result__a" href="https://example.org/ddg">Titolo DDG</a><a class="result__snippet" href="#">snippet ddg</a>"##;
    let (ddg_url, seen2, handle2) = one_shot(ddg_body, "text/html");
    unsafe { std::env::set_var("OXIPAD_DUCKDUCKGO_URL", ddg_url) };
    let out = plugin
        .call("duckduckgo", &json!({"text": "latex"}))
        .expect("DuckDuckGo locale deve riuscire");
    let text = out["output"].as_str().unwrap();
    assert!(
        text.contains("Titolo DDG") && text.contains("snippet ddg"),
        "{text}"
    );
    handle2.join().unwrap();
    assert!(seen2.lock().unwrap().contains("q=latex"));

    unsafe {
        std::env::remove_var("OXIPAD_WIKIPEDIA_API");
        std::env::remove_var("OXIPAD_DUCKDUCKGO_URL");
    }
}

#[test]
fn languagetool_check_success_and_unreachable() {
    let lt_body = r#"{"matches":[{"message":"Errore di prova","offset":0,"length":4,"replacements":[{"value":"correzione"}],"rule":{"id":"PROBE"}}]}"#;
    let (url, seen, handle) = one_shot(lt_body, "application/json");
    let plugin = LanguageToolPlugin::new();
    let out = plugin
        .call(
            "check",
            &json!({"text": "testo con errore", "languagetool_endpoint": url}),
        )
        .expect("LanguageTool locale deve riuscire");
    let text = out["output"].as_str().unwrap();
    assert!(
        text.contains("Errore di prova") && text.contains("correzione"),
        "{text}"
    );
    handle.join().unwrap();
    let req = seen.lock().unwrap().clone();
    assert!(req.starts_with("POST "), "{req}");
    assert!(req.contains("language=it"), "{req}");

    // Porta chiusa: errore esplicito, nessun output inventato.
    let err = plugin.call(
        "check",
        &json!({"text": "ciao", "languagetool_endpoint": "http://127.0.0.1:9/v2/check"}),
    );
    assert!(err.is_err(), "{err:?}");
}

#[test]
fn ai_chat_success_sends_auth_and_parses() {
    let ai_body = r#"{"choices":[{"message":{"content":"risposta probe"}}]}"#;
    let (url, seen, handle) = one_shot(ai_body, "application/json");
    let plugin = AiPlugin::new();
    let out = plugin
        .call(
            "chat",
            &json!({
                "text": "domanda probe",
                "ai_endpoint": url,
                "ai_api_key": "chiave-probe",
                "ai_model": "modello-probe"
            }),
        )
        .expect("AI locale deve riuscire");
    assert_eq!(out["output"].as_str().unwrap(), "risposta probe");
    handle.join().unwrap();
    let req = seen.lock().unwrap().clone();
    assert!(req.starts_with("POST "), "{req}");
    assert!(
        req.to_ascii_lowercase()
            .contains("authorization: bearer chiave-probe"),
        "{req}"
    );
    assert!(
        req.contains("modello-probe") && req.contains("domanda probe"),
        "{req}"
    );
}

#[test]
fn ai_without_key_on_remote_endpoint_is_clear_error() {
    let plugin = AiPlugin::new();
    let err = plugin.call(
        "chat",
        &json!({
            "text": "ciao",
            "ai_endpoint": "https://api.openai.com/v1/chat/completions",
            "ai_api_key": ""
        }),
    );
    // OXIPAD_AI_KEY potrebbe essere impostata dall'ambiente di test:
    // se c'e', la chiamata parte davvero e fallisce per rete, mai
    // con un ok silenzioso.
    assert!(err.is_err(), "{err:?}");
}
