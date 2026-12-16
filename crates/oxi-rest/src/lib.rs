//! REST Client di OxiPad (P-12), come `plugins/rest_client_plugin.py` di
//! upstream: richieste con parametri, autenticazione (Bearer, Basic,
//! API key, OAuth 2.0 client credentials), body JSON/XML/form/multipart/
//! testo, ambienti con variabili `{{VAR}}`, dichiarazioni pre-request e
//! test in JSON (mai codice), raccolte in file `.http`, import da cURL e
//! snippet cURL/Python/JavaScript.

#![forbid(unsafe_code)]

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
pub const HISTORY_MAX: usize = 50;
pub const MAX_RESPONSE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Auth {
    #[default]
    None,
    Bearer,
    Basic,
    ApiKey,
    OAuth2,
}

impl Auth {
    pub const ALL: [Auth; 5] = [
        Auth::None,
        Auth::Bearer,
        Auth::Basic,
        Auth::ApiKey,
        Auth::OAuth2,
    ];
}

impl std::fmt::Display for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Auth::None => "Nessuna",
            Auth::Bearer => "Bearer Token",
            Auth::Basic => "Basic (user:pass)",
            Auth::ApiKey => "API Key (header)",
            Auth::OAuth2 => "OAuth 2.0",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Body {
    #[default]
    None,
    Json,
    Xml,
    Form,
    Multipart,
    Text,
}

impl Body {
    pub const ALL: [Body; 6] = [
        Body::None,
        Body::Json,
        Body::Xml,
        Body::Form,
        Body::Multipart,
        Body::Text,
    ];

    pub fn content_type(self) -> Option<&'static str> {
        match self {
            Body::None => None,
            Body::Json => Some("application/json"),
            Body::Xml => Some("application/xml"),
            Body::Form => Some("application/x-www-form-urlencoded"),
            Body::Multipart => Some("multipart/form-data"),
            Body::Text => Some("text/plain"),
        }
    }
}

impl std::fmt::Display for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Body::None => "Nessuno",
            Body::Json => "JSON",
            Body::Xml => "XML",
            Body::Form => "Form (x-www-form-urlencoded)",
            Body::Multipart => "Multipart (form-data)",
            Body::Text => "Testo libero",
        })
    }
}

/// Riga chiave/valore (parametri, header, variabili, campi multipart).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pair {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl Default for Pair {
    fn default() -> Self {
        Self {
            key: String::new(),
            value: String::new(),
            enabled: true,
        }
    }
}

impl Pair {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    pub id: String,
    pub name: String,
    pub method: String,
    pub url: String,
    pub params: Vec<Pair>,
    pub headers: Vec<Pair>,
    pub auth: Auth,
    pub auth_value: String,
    pub auth_header: String,
    pub oauth2_token_url: String,
    pub oauth2_client_id: String,
    pub oauth2_client_secret: String,
    pub oauth2_scope: String,
    pub body_type: Body,
    pub body: String,
    /// Campi multipart: chiave = nome del campo, valore = percorso del file.
    pub files: Vec<Pair>,
    pub timeout: u32,
    pub verify_ssl: bool,
    pub allow_redirects: bool,
    pub pre_script: String,
    pub post_tests: String,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "Nuova richiesta".into(),
            method: "GET".into(),
            url: String::new(),
            params: Vec::new(),
            headers: Vec::new(),
            auth: Auth::None,
            auth_value: String::new(),
            auth_header: "X-Api-Key".into(),
            oauth2_token_url: String::new(),
            oauth2_client_id: String::new(),
            oauth2_client_secret: String::new(),
            oauth2_scope: String::new(),
            body_type: Body::None,
            body: String::new(),
            files: Vec::new(),
            timeout: 30,
            verify_ssl: true,
            allow_redirects: true,
            pre_script: String::new(),
            post_tests: String::new(),
        }
    }
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{nanos:x}{:x}",
        COUNTER.fetch_add(1, Ordering::Relaxed) + u64::from(std::process::id())
    )
}

/// Nomi che indicano un segreto (come `_SENSITIVE_NAME` di upstream).
pub fn is_sensitive(name: &str) -> bool {
    let low = name.to_lowercase();
    [
        "authorization",
        "apikey",
        "api-key",
        "api_key",
        "token",
        "secret",
        "password",
        "cookie",
    ]
    .iter()
    .any(|word| low.contains(word))
}

// ── URL e parametri ──────────────────────────────────────────────────────

pub fn encode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            // Le variabili `{{VAR}}` restano leggibili.
            b'{' | b'}' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                match value
                    .get(i + 1..i + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                    .ok_or(())
                {
                    Ok(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parametri della query dell'URL.
pub fn params_of(url: &str) -> Vec<Pair> {
    let Some((_, query)) = url.split_once('?') else {
        return Vec::new();
    };
    let query = query.split('#').next().unwrap_or("");
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| match part.split_once('=') {
            Some((k, v)) => Pair::new(decode(k), decode(v)),
            None => Pair::new(decode(part), ""),
        })
        .collect()
}

/// L'URL con la query rifatta dai parametri attivi.
pub fn with_params(url: &str, params: &[Pair]) -> String {
    let base = url.split('?').next().unwrap_or("");
    let query: Vec<String> = params
        .iter()
        .filter(|p| p.enabled && !p.key.is_empty())
        .map(|p| {
            if p.value.is_empty() {
                encode(&p.key)
            } else {
                format!("{}={}", encode(&p.key), encode(&p.value))
            }
        })
        .collect();
    if query.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", query.join("&"))
    }
}

// ── Ambienti ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Env {
    pub id: String,
    pub name: String,
    pub variables: Vec<Pair>,
}

impl Default for Env {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "dev".into(),
            variables: Vec::new(),
        }
    }
}

impl Env {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.variables
            .iter()
            .find(|v| v.enabled && v.key == name)
            .map(|v| v.value.as_str())
    }

    pub fn set(&mut self, name: &str, value: &str) {
        match self.variables.iter_mut().find(|v| v.key == name) {
            Some(slot) => {
                slot.value = value.to_string();
                slot.enabled = true;
            }
            None => self.variables.push(Pair::new(name, value)),
        }
    }

    /// Sostituisce `{{VAR}}` con i valori del profilo (le sconosciute restano).
    pub fn resolve(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            match after.find("}}") {
                Some(end)
                    if !after[..end].is_empty()
                        && after[..end]
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '_') =>
                {
                    let name = &after[..end];
                    match self.get(name) {
                        Some(value) => out.push_str(value),
                        None => {
                            out.push_str("{{");
                            out.push_str(name);
                            out.push_str("}}");
                        }
                    }
                    rest = &after[end + 2..];
                }
                _ => {
                    out.push_str("{{");
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
}

// ── Dichiarazioni JSON ───────────────────────────────────────────────────

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn json_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut item = value;
    for part in path.split('.') {
        item = match item {
            Value::Object(map) => map.get(part)?,
            Value::Array(list) => list.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(item)
}

fn scalar(value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok(String::new()),
        Value::String(s) => Ok(s.clone()),
        Value::Bool(b) => Ok(if *b { "True" } else { "False" }.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err("I valori variabile devono essere scalari".into()),
    }
}

/// Variabili della dichiarazione pre-request: `{"NOME": "valore"}` oppure
/// `{"NOME": {"from": "response.json.percorso"}}` dall'ultima risposta.
pub fn pre_request_variables(
    declaration: &str,
    last_response: &str,
) -> Result<Vec<(String, String)>, String> {
    if declaration.trim().is_empty() {
        return Ok(Vec::new());
    }
    let values: Value =
        serde_json::from_str(declaration).map_err(|e| format!("JSON non valido: {e}"))?;
    let Value::Object(values) = values else {
        return Err("Attesa un oggetto JSON".into());
    };
    let response: Value = serde_json::from_str(last_response).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for (name, value) in values {
        if !valid_name(&name) {
            return Err(format!("Nome variabile non valido: {name}"));
        }
        let value = match value {
            Value::Object(map) => {
                let Some(Value::String(from)) = map.get("from").filter(|_| map.len() == 1) else {
                    return Err("Usa solo {\"from\": \"response.json.percorso\"}".into());
                };
                let Some(path) = from.strip_prefix("response.json.") else {
                    return Err("Origine variabile non valida".into());
                };
                if path.split('.').any(str::is_empty) {
                    return Err("Origine variabile non valida".into());
                }
                match json_path(&response, path) {
                    Some(found) => scalar(found)?,
                    None => String::new(),
                }
            }
            other => scalar(&other)?,
        };
        out.push((name, value));
    }
    Ok(out)
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// Esito dei test: lista JSON di condizioni fisse (`status`,
/// `body_contains`, `json_path` + `equals`, `max_elapsed_ms`).
pub fn run_tests(declaration: &str, response: &Response) -> Result<Vec<(String, bool)>, String> {
    if declaration.trim().is_empty() {
        return Ok(Vec::new());
    }
    let tests: Value =
        serde_json::from_str(declaration).map_err(|e| format!("JSON non valido: {e}"))?;
    let Value::Array(tests) = tests else {
        return Err("Attesa una lista JSON".into());
    };
    let body: Value = serde_json::from_str(&response.body).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for test in tests {
        let Some(name) = test.get("name").and_then(Value::as_str) else {
            return Err("Ogni test richiede un nome".into());
        };
        let checks: Vec<&str> = ["status", "body_contains", "json_path", "max_elapsed_ms"]
            .into_iter()
            .filter(|k| test.get(k).is_some())
            .collect();
        if checks.len() != 1 {
            return Err(format!("«{name}»: ogni test richiede una sola condizione"));
        }
        let expected = &test[checks[0]];
        let ok = match checks[0] {
            "status" => expected.as_u64() == Some(u64::from(response.status)),
            "body_contains" => expected
                .as_str()
                .is_some_and(|needle| response.body.contains(needle)),
            "max_elapsed_ms" => expected
                .as_f64()
                .is_some_and(|max| response.elapsed.as_secs_f64() * 1000.0 <= max),
            _ => {
                let Some(path) = expected.as_str() else {
                    return Err("Percorso JSON non valido".into());
                };
                let wanted = test.get("equals").unwrap_or(&Value::Null);
                json_path(&body, path).is_some_and(|found| same(found, wanted))
            }
        };
        out.push((name.to_string(), ok));
    }
    Ok(out)
}

// ── Invio ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub bytes: usize,
    pub elapsed: Duration,
    pub content_type: String,
    pub truncated: bool,
}

impl Response {
    /// Corpo formattato (JSON indentato; XML lasciato com'è se non valido).
    pub fn pretty(&self) -> String {
        pretty(&self.body, &self.content_type)
    }

    /// Cookie da `Set-Cookie`: nome, valore, dominio, percorso.
    pub fn cookies(&self) -> Vec<[String; 4]> {
        self.headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
            .filter_map(|(_, v)| {
                let mut parts = v.split(';');
                let (name, value) = parts.next()?.split_once('=')?;
                let mut domain = String::new();
                let mut path = String::new();
                for attribute in parts {
                    if let Some((k, v)) = attribute.split_once('=') {
                        match k.trim().to_lowercase().as_str() {
                            "domain" => domain = v.trim().to_string(),
                            "path" => path = v.trim().to_string(),
                            _ => {}
                        }
                    }
                }
                Some([
                    name.trim().to_string(),
                    value.trim().to_string(),
                    domain,
                    path,
                ])
            })
            .collect()
    }

    /// Stato, header, riga vuota e corpo.
    pub fn raw(&self) -> String {
        let mut out = format!("HTTP/1.1 {} {}\n", self.status, self.status_text);
        for (k, v) in &self.headers {
            out.push_str(&format!("{k}: {v}\n"));
        }
        out.push('\n');
        out.push_str(&self.body);
        out
    }
}

pub fn pretty(body: &str, content_type: &str) -> String {
    let looks_json = content_type.contains("json")
        || body.trim_start().starts_with('{')
        || body.trim_start().starts_with('[');
    if looks_json && serde_json::from_str::<serde::de::IgnoredAny>(body).is_ok() {
        return reindent_json(body);
    }
    if content_type.contains("xml") || body.trim_start().starts_with('<') {
        return pretty_xml(body).unwrap_or_else(|| body.to_string());
    }
    body.to_string()
}

/// Rientra un JSON valido mantenendo l'ordine delle chiavi del server
/// (`serde_json::Value` le riordinerebbe).
fn reindent_json(body: &str) -> String {
    let mut out = String::with_capacity(body.len() * 2);
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = body.trim().chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth {
            out.push_str("  ");
        }
    };
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '{' | '[' => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
                let close = if ch == '{' { '}' } else { ']' };
                if chars.peek() == Some(&close) {
                    chars.next();
                    out.push(ch);
                    out.push(close);
                } else {
                    out.push(ch);
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(ch);
            }
            ',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}

/// Indentazione semplice di XML ben formato (una tag per riga).
fn pretty_xml(body: &str) -> Option<String> {
    const MAX_XML_BYTES: usize = 4 * 1024 * 1024;
    const MAX_XML_DEPTH: usize = 128;
    const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
    if body.len() > MAX_XML_BYTES {
        return None;
    }
    let mut out = String::new();
    let mut depth: usize = 0;
    let mut rest = body.trim();
    while !rest.is_empty() {
        if out.len() > MAX_OUTPUT_BYTES || depth > MAX_XML_DEPTH {
            return None;
        }
        if let Some(stripped) = rest.strip_prefix('<') {
            let end = stripped.find('>')? + 1;
            let tag = &rest[..=end];
            rest = rest[end + 1..].trim_start();
            let closing = tag.starts_with("</");
            let selfclose = tag.ends_with("/>") || tag.starts_with("<?") || tag.starts_with("<!");
            if closing {
                depth = depth.checked_sub(1)?;
            }
            // `<a>testo</a>` resta su una riga.
            if !closing
                && !selfclose
                && let Some(text_end) = rest.find('<')
                && rest[text_end..].starts_with("</")
                && !rest[..text_end].contains('<')
            {
                let close_end = rest[text_end..].find('>')? + text_end;
                out.push_str(&"  ".repeat(depth));
                out.push_str(tag);
                out.push_str(rest[..=close_end].trim());
                out.push('\n');
                rest = rest[close_end + 1..].trim_start();
                continue;
            }
            out.push_str(&"  ".repeat(depth));
            out.push_str(tag);
            out.push('\n');
            if !closing && !selfclose {
                depth += 1;
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            out.push_str(&"  ".repeat(depth));
            out.push_str(rest[..end].trim());
            out.push('\n');
            rest = rest[end..].trim_start();
        }
    }
    (depth == 0).then_some(out.trim_end().to_string())
}

#[derive(Debug)]
struct NoVerify(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for NoVerify {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn agent(timeout: u32, verify: bool, redirects: bool) -> Result<ureq::Agent, String> {
    let mut builder = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(u64::from(timeout.clamp(1, 300))))
        .redirects(if redirects { 10 } else { 0 })
        .user_agent(concat!("OxiPad-REST/", env!("CARGO_PKG_VERSION")));
    if !verify {
        // ring è il provider che ureq 2 usa già (niente secondo backend TLS).
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoVerify(provider)))
            .with_no_client_auth();
        builder = builder.tls_config(Arc::new(config));
    }
    Ok(builder.build())
}

fn oauth2_token(request: &Request, env: &Env) -> Result<String, String> {
    let url = env.resolve(&request.oauth2_token_url);
    let id = env.resolve(&request.oauth2_client_id);
    let secret = env.resolve(&request.oauth2_client_secret);
    let scope = env.resolve(&request.oauth2_scope);
    if url.is_empty() || id.is_empty() {
        return Err("OAuth 2.0: servono Token URL e Client ID".into());
    }
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"));
    let mut form = vec![("grant_type", "client_credentials")];
    if !scope.is_empty() {
        form.push(("scope", scope.as_str()));
    }
    let response = agent(request.timeout, request.verify_ssl, true)?
        .post(&url)
        .set("Authorization", &format!("Basic {basic}"))
        .send_form(&form);
    let response = match response {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!(
                "OAuth 2.0: richiesta del token fallita (HTTP {code})"
            ));
        }
        Err(e) => return Err(format!("OAuth 2.0: {e}")),
    };
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("OAuth 2.0: {e}"))?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("OAuth 2.0: risposta del token troppo grande".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("OAuth 2.0: risposta non JSON ({e})"))?;
    value
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "OAuth 2.0: nessun access_token nella risposta".into())
}

/// Header finali: autenticazione, header della richiesta, Content-Type.
pub fn final_headers(request: &Request, env: &Env, token: Option<&str>) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = Vec::new();
    let value = env.resolve(&request.auth_value);
    match request.auth {
        Auth::Bearer if !value.is_empty() => {
            headers.push(("Authorization".into(), format!("Bearer {value}")));
        }
        Auth::Basic if !value.is_empty() => {
            let encoded = base64::engine::general_purpose::STANDARD.encode(value);
            headers.push(("Authorization".into(), format!("Basic {encoded}")));
        }
        Auth::ApiKey if !value.is_empty() => {
            let name = if request.auth_header.trim().is_empty() {
                "X-Api-Key".to_string()
            } else {
                env.resolve(request.auth_header.trim())
            };
            headers.push((name, value));
        }
        Auth::OAuth2 => {
            if let Some(token) = token {
                headers.push(("Authorization".into(), format!("Bearer {token}")));
            }
        }
        _ => {}
    }
    for pair in request
        .headers
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
    {
        headers.push((env.resolve(pair.key.trim()), env.resolve(&pair.value)));
    }
    let has_type = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    if !has_type
        && request.body_type != Body::Multipart
        && let Some(kind) = request.body_type.content_type()
        && !request.body.is_empty()
    {
        headers.push(("Content-Type".into(), kind.into()));
    }
    headers
}

fn multipart(request: &Request, env: &Env) -> Result<(String, Vec<u8>), String> {
    let boundary = format!("----OxiPadBoundary{}", new_id());
    let mut body = Vec::new();
    // Il testo del body, se c'è, diventa campi `chiave=valore` (uno per riga).
    for line in env.resolve(&request.body).lines() {
        if let Some((k, v)) = line.split_once('=') {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{}\r\n",
                    k.trim(),
                    v.trim()
                )
                .as_bytes(),
            );
        }
    }
    for file in request
        .files
        .iter()
        .filter(|f| f.enabled && !f.key.is_empty())
    {
        let path = env.resolve(&file.value);
        let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        let name = std::path::Path::new(&path)
            .file_name()
            .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
                file.key
            )
            .as_bytes(),
        );
        body.extend_from_slice(&data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok((format!("multipart/form-data; boundary={boundary}"), body))
}

fn form_body(text: &str) -> String {
    // «chiave=valore» uno per riga oppure già codificato con «&».
    if !text.contains('\n') && text.contains('&') {
        return text.to_string();
    }
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| format!("{}={}", encode(k.trim()), encode(v.trim())))
        .collect::<Vec<_>>()
        .join("&")
}

/// Invia la richiesta (bloccante: va chiamata in un thread).
pub fn send(request: &Request, env: &Env) -> Result<Response, String> {
    let url = env.resolve(&with_params(&request.url, &request.params));
    let url = url.trim().to_string();
    if url.is_empty() {
        return Err("Inserisci un URL prima di inviare.".into());
    }
    let url = if url.contains("://") {
        url
    } else {
        format!("http://{url}")
    };
    let token = if request.auth == Auth::OAuth2 {
        Some(oauth2_token(request, env)?)
    } else {
        None
    };
    let headers = final_headers(request, env, token.as_deref());
    // ureq toglie solo Authorization/Cookie sui redirect: un header
    // segreto personalizzato (X-Api-Key, X-Auth-Token…) verrebbe
    // inoltrato a un altro host. In quel caso non seguiamo i redirect.
    let custom_secret_header = request.auth == Auth::ApiKey
        || headers
            .iter()
            .any(|(name, _)| is_sensitive(name) && !name.eq_ignore_ascii_case("authorization"));
    let follow = request.allow_redirects && !custom_secret_header;
    let agent = agent(request.timeout, request.verify_ssl, follow)?;
    let mut call = agent.request(&request.method, &url);
    for (k, v) in &headers {
        call = call.set(k, v);
    }
    let start = Instant::now();
    let sent = match request.body_type {
        Body::None => call.call(),
        Body::Multipart => {
            let (kind, data) = multipart(request, env)?;
            call.set("Content-Type", &kind).send_bytes(&data)
        }
        Body::Form => call.send_string(&form_body(&env.resolve(&request.body))),
        _ if request.body.is_empty() => call.call(),
        _ => call.send_string(&env.resolve(&request.body)),
    };
    let response = match sent {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => return Err(transport_error(&t)),
    };
    let status = response.status();
    let status_text = response.status_text().to_string();
    let content_type = response.header("content-type").unwrap_or("").to_string();
    let mut headers = Vec::new();
    for name in response.headers_names() {
        for value in response.all(&name) {
            headers.push((name.clone(), value.to_string()));
        }
    }
    let mut data = Vec::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    let truncated = data.len() as u64 > MAX_RESPONSE_BYTES;
    data.truncate(MAX_RESPONSE_BYTES as usize);
    Ok(Response {
        status,
        status_text,
        headers,
        bytes: data.len(),
        body: String::from_utf8_lossy(&data).into_owned(),
        elapsed: start.elapsed(),
        content_type,
        truncated,
    })
}

fn transport_error(error: &ureq::Transport) -> String {
    use std::error::Error;
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        let line = inner.to_string();
        if !text.contains(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        source = inner.source();
    }
    text
}

// ── File .http ───────────────────────────────────────────────────────────

/// Blocco `.http` (formato VS Code REST Client); i segreti non si scrivono.
pub fn to_http_block(request: &Request) -> String {
    let mut lines = vec![
        format!("# {}", request.name),
        format!(
            "{} {}",
            request.method,
            with_params(&request.url, &request.params)
        ),
    ];
    match request.auth {
        Auth::Bearer | Auth::Basic if !request.auth_value.is_empty() => {
            lines.push("# Authorization omitted: stored locally only".into());
        }
        Auth::ApiKey if !request.auth_value.is_empty() => {
            lines.push(format!("# {}: <redacted>", request.auth_header));
        }
        _ => {}
    }
    for pair in request.headers.iter().filter(|p| p.enabled) {
        let value = if is_sensitive(&pair.key) {
            "<redacted>"
        } else {
            pair.value.as_str()
        };
        lines.push(format!("{}: {value}", pair.key));
    }
    let has_type = request
        .headers
        .iter()
        .any(|p| p.key.eq_ignore_ascii_case("content-type"));
    if let Some(kind) = request.body_type.content_type()
        && !has_type
    {
        lines.push(format!("Content-Type: {kind}"));
    }
    if request.body_type != Body::None && !request.body.is_empty() {
        lines.push(String::new());
        lines.push(request.body.clone());
    }
    lines.join("\n")
}

pub fn to_http_file(requests: &[Request]) -> String {
    requests
        .iter()
        .map(to_http_block)
        .collect::<Vec<_>>()
        .join("\n\n###\n\n")
        + "\n"
}

/// Richieste di un file `.http` (blocchi separati da `###`).
pub fn parse_http(text: &str) -> Vec<Request> {
    let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
    let mut names: Vec<Option<String>> = vec![None];
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("###") {
            blocks.push(Vec::new());
            let name = rest.trim();
            names.push((!name.is_empty()).then(|| name.to_string()));
        } else {
            blocks.last_mut().expect("blocco").push(line);
        }
    }
    let mut out = Vec::new();
    for (lines, separator_name) in blocks.into_iter().zip(names) {
        let mut request = Request::default();
        let mut name = separator_name;
        let Some(at) = lines.iter().position(|line| {
            let first = line.split_whitespace().next().unwrap_or("");
            METHODS.contains(&first) && line.split_whitespace().nth(1).is_some()
        }) else {
            continue;
        };
        for line in &lines[..at] {
            let line = line.trim();
            if let Some(comment) = line.strip_prefix('#').or_else(|| line.strip_prefix("//")) {
                let comment = comment.trim_start_matches('#').trim();
                if name.is_none() && !comment.is_empty() && !comment.starts_with('@') {
                    name = Some(comment.to_string());
                }
            }
        }
        let mut parts = lines[at].split_whitespace();
        request.method = parts.next().unwrap_or("GET").to_string();
        let url = parts.next().unwrap_or("").to_string();
        request.params = params_of(&url);
        request.url = url;
        let mut j = at + 1;
        while j < lines.len() && !lines[j].trim().is_empty() {
            let line = lines[j].trim();
            if !line.starts_with('#')
                && let Some((k, v)) = line.split_once(':')
            {
                let (k, v) = (k.trim(), v.trim());
                if k.eq_ignore_ascii_case("content-type") {
                    request.body_type = match v {
                        v if v.contains("json") => Body::Json,
                        v if v.contains("xml") => Body::Xml,
                        v if v.contains("x-www-form-urlencoded") => Body::Form,
                        v if v.contains("multipart") => Body::Multipart,
                        _ => Body::Text,
                    };
                } else if v != "<redacted>" {
                    request.headers.push(Pair::new(k, v));
                }
            }
            j += 1;
        }
        let body = lines
            .get(j + 1..)
            .unwrap_or(&[])
            .join("\n")
            .trim()
            .to_string();
        if !body.is_empty() {
            if request.body_type == Body::None {
                request.body_type = if body.starts_with('{') || body.starts_with('[') {
                    Body::Json
                } else {
                    Body::Text
                };
            }
            request.body = body;
        }
        if let Some(name) = name {
            request.name = name;
        }
        out.push(request);
    }
    out
}

// ── cURL ─────────────────────────────────────────────────────────────────

fn shell_tokens(command: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let (mut single, mut double, mut escaped, mut has) = (false, false, false, false);
    for ch in command.chars() {
        if escaped {
            if ch != '\n' && ch != '\r' {
                current.push(ch);
                has = true;
            }
            escaped = false;
        } else if ch == '\\' && !single {
            escaped = true;
        } else if ch == '\'' && !double {
            single = !single;
            has = true;
        } else if ch == '"' && !single {
            double = !double;
            has = true;
        } else if ch.is_whitespace() && !single && !double {
            if has {
                tokens.push(std::mem::take(&mut current));
                has = false;
            }
        } else {
            current.push(ch);
            has = true;
        }
    }
    if has {
        tokens.push(current);
    }
    tokens
}

/// Richiesta da un comando cURL.
pub fn from_curl(command: &str) -> Result<Request, String> {
    let tokens = shell_tokens(command.trim());
    if tokens.first().is_none_or(|t| t != "curl") {
        return Err("atteso un comando che inizia con «curl»".into());
    }
    let mut request = Request::default();
    let mut method = String::new();
    let mut data: Vec<String> = Vec::new();
    let mut i = 1;
    let next = |i: &mut usize| {
        *i += 1;
        tokens.get(*i).cloned().unwrap_or_default()
    };
    while i < tokens.len() {
        let token = tokens[i].clone();
        match token.as_str() {
            "-X" | "--request" => method = next(&mut i),
            "-H" | "--header" => {
                let header = next(&mut i);
                if let Some((k, v)) = header.split_once(':') {
                    let (k, v) = (k.trim(), v.trim());
                    let low = v.to_lowercase();
                    if k.eq_ignore_ascii_case("authorization") && low.starts_with("bearer ") {
                        request.auth = Auth::Bearer;
                        request.auth_value = v[7..].trim().to_string();
                    } else if k.eq_ignore_ascii_case("authorization") && low.starts_with("basic ") {
                        request.auth = Auth::Basic;
                        request.auth_value = base64::engine::general_purpose::STANDARD
                            .decode(v[6..].trim())
                            .ok()
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or_else(|| v[6..].trim().to_string());
                    } else if k.eq_ignore_ascii_case("content-type") {
                        request.body_type = match low.as_str() {
                            l if l.contains("json") => Body::Json,
                            l if l.contains("xml") => Body::Xml,
                            l if l.contains("x-www-form-urlencoded") => Body::Form,
                            l if l.contains("multipart") => Body::Multipart,
                            _ => Body::Text,
                        };
                    } else {
                        request.headers.push(Pair::new(k, v));
                    }
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii"
            | "--data-urlencode" => data.push(next(&mut i)),
            "--json" => {
                data.push(next(&mut i));
                request.body_type = Body::Json;
            }
            "-F" | "--form" => {
                let field = next(&mut i);
                request.body_type = Body::Multipart;
                if let Some((k, v)) = field.split_once('=') {
                    match v.strip_prefix('@') {
                        Some(path) => request.files.push(Pair::new(k, path)),
                        None => {
                            if !request.body.is_empty() {
                                request.body.push('\n');
                            }
                            request.body.push_str(&format!("{k}={v}"));
                        }
                    }
                }
            }
            "-u" | "--user" => {
                request.auth = Auth::Basic;
                request.auth_value = next(&mut i);
            }
            "-A" | "--user-agent" => {
                let agent = next(&mut i);
                request.headers.push(Pair::new("User-Agent", agent));
            }
            "-b" | "--cookie" => {
                let cookie = next(&mut i);
                request.headers.push(Pair::new("Cookie", cookie));
            }
            "-e" | "--referer" => {
                let referer = next(&mut i);
                request.headers.push(Pair::new("Referer", referer));
            }
            "-m" | "--max-time" | "--connect-timeout" => {
                let seconds = next(&mut i);
                if let Ok(s) = seconds.parse::<f64>() {
                    request.timeout = s.ceil().clamp(1.0, 300.0) as u32;
                }
            }
            "-k" | "--insecure" => request.verify_ssl = false,
            "-L" | "--location" => request.allow_redirects = true,
            "-I" | "--head" => method = "HEAD".into(),
            "--url" => request.url = next(&mut i),
            "-o" | "--output" | "-w" | "--write-out" | "--proxy" | "-x" | "--cacert" | "--cert"
            | "--key" | "-r" | "--range" | "--retry" => {
                next(&mut i);
            }
            other if !other.starts_with('-') && request.url.is_empty() => {
                request.url = other.to_string();
            }
            _ => {}
        }
        i += 1;
    }
    if request.url.is_empty() {
        return Err("cURL senza URL".into());
    }
    if !data.is_empty() && request.body_type != Body::Multipart {
        let body = data.join("&");
        if request.body_type == Body::None {
            let t = body.trim_start();
            request.body_type = if t.starts_with('{') || t.starts_with('[') {
                Body::Json
            } else {
                Body::Text
            };
        }
        request.body = body;
    }
    request.method = if !method.is_empty() {
        method.to_uppercase()
    } else if !request.body.is_empty() || !request.files.is_empty() {
        "POST".into()
    } else {
        "GET".into()
    };
    request.params = params_of(&request.url);
    request.name = format!(
        "{} {}",
        request.method,
        request.url.split('?').next().unwrap_or("")
    );
    Ok(request)
}

fn single_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\"'\"'"))
}

/// Snippet cURL, Python (`requests`) e JavaScript (`fetch`).
pub fn snippets(request: &Request, env: &Env) -> [(&'static str, String); 3] {
    let url = env.resolve(&with_params(&request.url, &request.params));
    let headers = final_headers(request, env, Some("<token OAuth 2.0>"));
    let body = env.resolve(&request.body);
    let mut curl = format!("curl -X {} {}", request.method, single_quoted(&url));
    for (k, v) in &headers {
        curl.push_str(&format!(
            " \\\n  -H {}",
            single_quoted(&format!("{k}: {v}"))
        ));
    }
    if !request.verify_ssl {
        curl.push_str(" \\\n  -k");
    }
    if request.body_type == Body::Multipart {
        for line in body.lines() {
            if line.contains('=') {
                curl.push_str(&format!(" \\\n  -F {}", single_quoted(line.trim())));
            }
        }
        for file in request.files.iter().filter(|f| f.enabled) {
            curl.push_str(&format!(
                " \\\n  -F {}",
                single_quoted(&format!("{}=@{}", file.key, file.value))
            ));
        }
    } else if request.body_type != Body::None && !body.is_empty() {
        curl.push_str(&format!(" \\\n  --data-raw {}", single_quoted(&body)));
    }

    let headers_py: serde_json::Map<String, Value> = headers
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let mut python = format!(
        "import requests\n\nresp = requests.request(\n    {:?},\n    {:?}",
        request.method, url
    );
    if !headers_py.is_empty() {
        python.push_str(&format!(
            ",\n    headers={}",
            serde_json::to_string(&headers_py).unwrap_or_default()
        ));
    }
    if request.body_type == Body::Json && serde_json::from_str::<Value>(&body).is_ok() {
        python.push_str(&format!(",\n    json={}", python_literal(&body)));
    } else if request.body_type != Body::None && !body.is_empty() {
        python.push_str(&format!(",\n    data={body:?}"));
    }
    python.push_str(&format!(",\n    timeout={}", request.timeout));
    if !request.verify_ssl {
        python.push_str(",\n    verify=False");
    }
    python.push_str("\n)\nprint(resp.status_code, resp.text[:500])");

    let mut js = format!("fetch({url:?}, {{\n  method: {:?}", request.method);
    if !headers.is_empty() {
        js.push_str(&format!(
            ",\n  headers: {}",
            serde_json::to_string_pretty(&headers_py)
                .unwrap_or_default()
                .replace('\n', "\n  ")
        ));
    }
    if request.body_type != Body::None && !body.is_empty() {
        if request.body_type == Body::Json && serde_json::from_str::<Value>(&body).is_ok() {
            js.push_str(&format!(
                ",\n  body: JSON.stringify({})",
                compact_json(&body)
            ));
        } else {
            js.push_str(&format!(",\n  body: {body:?}"));
        }
    }
    js.push_str("\n})\n  .then((r) => r.text())\n  .then(console.log);");
    [("cURL", curl), ("Python", python), ("JavaScript", js)]
}

fn compact_json(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .map(|v| v.to_string())
        .unwrap_or_else(|_| body.to_string())
}

/// JSON come letterale Python (`true` → `True`, `null` → `None`).
fn python_literal(body: &str) -> String {
    fn walk(value: &Value) -> String {
        match value {
            Value::Null => "None".into(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => serde_json::to_string(s).unwrap_or_default(),
            Value::Array(list) => {
                format!("[{}]", list.iter().map(walk).collect::<Vec<_>>().join(", "))
            }
            Value::Object(map) => format!(
                "{{{}}}",
                map.iter()
                    .map(|(k, v)| format!(
                        "{}: {}",
                        serde_json::to_string(k).unwrap_or_default(),
                        walk(v)
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
    serde_json::from_str::<Value>(body).map_or_else(|_| body.to_string(), |v| walk(&v))
}

// ── Dati salvati ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// Poche voci salvate: la scatola non varrebbe il rumore in ogni `match`.
#[allow(clippy::large_enum_variant)]
pub enum Entry {
    Request(Request),
    Folder {
        name: String,
        requests: Vec<Request>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub collection: Vec<Entry>,
    pub history: Vec<Request>,
    pub envs: Vec<Env>,
    pub current_env: String,
    /// Richiesta in lavorazione, ritrovata alla riapertura.
    pub draft: Option<Request>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            collection: Vec::new(),
            history: Vec::new(),
            draft: None,
            envs: vec![Env::named("dev"), Env::named("staging"), Env::named("prod")],
            current_env: "dev".into(),
        }
    }
}

impl Data {
    pub fn env(&self, name: &str) -> Env {
        self.envs
            .iter()
            .find(|e| e.name == name)
            .cloned()
            .unwrap_or_else(|| Env::named(name))
    }

    /// Richieste con il luogo (raccolta, cronologia, bozza): la chiave dei
    /// segreti li distingue anche quando l'id coincide.
    fn requests_mut(&mut self) -> impl Iterator<Item = (&'static str, &mut Request)> {
        self.collection
            .iter_mut()
            .flat_map(|entry| match entry {
                Entry::Request(r) => std::slice::from_mut(r).iter_mut(),
                Entry::Folder { requests, .. } => requests.iter_mut(),
            })
            .map(|r| ("c", r))
            .chain(self.history.iter_mut().map(|r| ("h", r)))
            .chain(self.draft.iter_mut().map(|r| ("d", r)))
    }

    /// Toglie i segreti (valori di autenticazione, segreti OAuth, header e
    /// variabili con nomi sensibili) e li restituisce a parte: il file dei
    /// dati resta pulito, i segreti vanno nel file segreti.
    pub fn split_secrets(&mut self) -> std::collections::BTreeMap<String, String> {
        let mut secrets = std::collections::BTreeMap::new();
        for (place, request) in self.requests_mut() {
            let id = format!("{place}.{}", request.id);
            for (field, value) in [
                ("auth_value", &mut request.auth_value),
                ("oauth2_client_secret", &mut request.oauth2_client_secret),
            ] {
                if !value.is_empty() {
                    secrets.insert(format!("req.{id}.{field}"), std::mem::take(value));
                }
            }
            for pair in request.headers.iter_mut().filter(|p| is_sensitive(&p.key)) {
                if !pair.value.is_empty() {
                    secrets.insert(
                        format!("req.{id}.header.{}", pair.key),
                        std::mem::take(&mut pair.value),
                    );
                }
            }
        }
        for env in &mut self.envs {
            for pair in env.variables.iter_mut().filter(|p| is_sensitive(&p.key)) {
                if !pair.value.is_empty() {
                    secrets.insert(
                        format!("env.{}.{}", env.id, pair.key),
                        std::mem::take(&mut pair.value),
                    );
                }
            }
        }
        secrets
    }

    pub fn restore_secrets(&mut self, secrets: &std::collections::BTreeMap<String, String>) {
        for (place, request) in self.requests_mut() {
            let id = format!("{place}.{}", request.id);
            if let Some(v) = secrets.get(&format!("req.{id}.auth_value")) {
                request.auth_value = v.clone();
            }
            if let Some(v) = secrets.get(&format!("req.{id}.oauth2_client_secret")) {
                request.oauth2_client_secret = v.clone();
            }
            for pair in &mut request.headers {
                if let Some(v) = secrets.get(&format!("req.{id}.header.{}", pair.key)) {
                    pair.value = v.clone();
                }
            }
        }
        for env in &mut self.envs {
            for pair in &mut env.variables {
                if let Some(v) = secrets.get(&format!("env.{}.{}", env.id, pair.key)) {
                    pair.value = v.clone();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Server HTTP minimo: risponde a una richiesta e restituisce quella ricevuta.
    fn serve(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.to_lowercase().starts_with("content-length:") {
                    length = line[15..].trim().parse().unwrap();
                }
                head.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            head.push_str(&String::from_utf8_lossy(&body));
            stream.write_all(reply.as_bytes()).unwrap();
            head
        });
        (address, handle)
    }

    #[test]
    fn sends_with_variables_auth_params_and_reads_the_response() {
        let (base, server) = serve(
            "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nSet-Cookie: sid=abc; Path=/; Domain=example.org\r\nContent-Length: 27\r\n\r\n{\"id\":7,\"user\":{\"n\":\"Ada\"}}",
        );
        let mut env = Env::named("dev");
        env.set("base", &base);
        env.set("TOKEN", "segreto");
        let request = Request {
            method: "POST".into(),
            url: "{{base}}/utenti".into(),
            params: vec![
                Pair::new("q", "a b"),
                Pair {
                    enabled: false,
                    ..Pair::new("x", "1")
                },
            ],
            auth: Auth::Bearer,
            auth_value: "{{TOKEN}}".into(),
            headers: vec![Pair::new("X-Prova", "{{TOKEN}}")],
            body_type: Body::Json,
            body: "{\"nome\": \"Ada\"}".into(),
            ..Request::default()
        };
        let response = send(&request, &env).unwrap();
        let received = server.join().unwrap();
        assert!(
            received.starts_with("POST /utenti?q=a%20b HTTP/1.1"),
            "{received}"
        );
        assert!(
            received.contains("Authorization: Bearer segreto"),
            "{received}"
        );
        assert!(received.contains("X-Prova: segreto"));
        assert!(received.contains("Content-Type: application/json"));
        assert!(received.ends_with("{\"nome\": \"Ada\"}"));
        assert_eq!(response.status, 201);
        assert_eq!(
            response.cookies()[0],
            ["sid", "abc", "example.org", "/"].map(String::from)
        );
        assert!(response.pretty().contains("\n  \"id\": 7"));
        let results = run_tests(
            r#"[{"name":"201","status":201},{"name":"id","json_path":"id","equals":7.0},
                {"name":"utente","json_path":"user.n","equals":"Ada"},
                {"name":"testo","body_contains":"Bob"},{"name":"veloce","max_elapsed_ms":60000}]"#,
            &response,
        )
        .unwrap();
        let ok: Vec<bool> = results.iter().map(|(_, ok)| *ok).collect();
        assert_eq!(ok, vec![true, true, true, false, true]);
        let vars = pre_request_variables(
            r#"{"ID": {"from": "response.json.user.n"}, "FISSO": 3}"#,
            &response.body,
        )
        .unwrap();
        assert_eq!(
            vars,
            vec![("FISSO".into(), "3".into()), ("ID".into(), "Ada".into())]
        );
        assert!(pre_request_variables(r#"{"X": {"from": "os.system"}}"#, "").is_err());
    }

    #[test]
    fn error_statuses_are_responses_and_multipart_sends_files() {
        let (base, server) = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\n\r\nnope");
        let dir = std::env::temp_dir().join(format!("oxi-rest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, "contenuto").unwrap();
        let request = Request {
            method: "POST".into(),
            url: base,
            body_type: Body::Multipart,
            body: "campo=valore".into(),
            files: vec![Pair::new("allegato", file.display().to_string())],
            ..Request::default()
        };
        let response = send(&request, &Env::default()).unwrap();
        let received = server.join().unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.body, "nope");
        assert!(received.contains("Content-Type: multipart/form-data; boundary="));
        assert!(received.contains("name=\"campo\"\r\n\r\nvalore"));
        assert!(received.contains("filename=\"a.txt\""));
        assert!(received.contains("contenuto"));
        let refused = send(
            &Request {
                url: "http://127.0.0.1:9/".into(),
                timeout: 2,
                ..Request::default()
            },
            &Env::default(),
        )
        .unwrap_err();
        assert!(!refused.is_empty());
    }

    #[test]
    fn curl_import_http_file_and_snippets() {
        let request = from_curl(
            "curl -X PATCH 'https://api.example.org/v1/items?id=4' \\\n  -H 'Authorization: Bearer abc' \\\n  -H \"Content-Type: application/json\" -H 'X-Uno: 1' \\\n  --data-raw '{\"a\": true}' -k",
        )
        .unwrap();
        assert_eq!(request.method, "PATCH");
        assert_eq!(request.url, "https://api.example.org/v1/items?id=4");
        assert_eq!(request.params, vec![Pair::new("id", "4")]);
        assert_eq!(
            (request.auth, request.auth_value.as_str()),
            (Auth::Bearer, "abc")
        );
        assert_eq!(request.body_type, Body::Json);
        assert_eq!(request.body, "{\"a\": true}");
        assert!(!request.verify_ssl);
        assert_eq!(request.headers, vec![Pair::new("X-Uno", "1")]);
        let basic = from_curl("curl -u ada:pw -d x=1 example.org").unwrap();
        assert_eq!((basic.method.as_str(), basic.auth), ("POST", Auth::Basic));
        assert_eq!(basic.auth_value, "ada:pw");
        assert!(from_curl("wget x").is_err());

        let file = to_http_file(&[request.clone(), basic]);
        assert!(file.contains("# Authorization omitted"));
        assert!(!file.contains("abc"), "niente segreti nel file");
        let back = parse_http(&file);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].method, "PATCH");
        assert_eq!(back[0].url, request.url);
        assert_eq!(back[0].body, request.body);
        assert_eq!(back[0].body_type, Body::Json);
        assert_eq!(back[0].name, request.name);
        let vscode = parse_http(
            "### Lista\nGET https://x.org/a\nAccept: */*\n\n### \n# Crea\nPOST https://x.org/a\n\n{\"n\":1}\n",
        );
        assert_eq!(vscode[0].name, "Lista");
        assert_eq!(vscode[0].headers, vec![Pair::new("Accept", "*/*")]);
        assert_eq!(
            (vscode[1].name.as_str(), vscode[1].body.as_str()),
            ("Crea", "{\"n\":1}")
        );

        let [curl, python, js] = snippets(&request, &Env::default());
        assert!(
            curl.1
                .starts_with("curl -X PATCH 'https://api.example.org/v1/items?id=4'")
        );
        assert!(curl.1.contains("-H 'Authorization: Bearer abc'"));
        assert!(curl.1.contains("--data-raw '{\"a\": true}'"));
        assert!(python.1.contains("json={\"a\": True}"));
        assert!(python.1.contains("verify=False"));
        assert!(js.1.contains("body: JSON.stringify({\"a\":true})"));
        let again = from_curl(&curl.1).unwrap();
        assert_eq!(
            (again.method, again.body),
            ("PATCH".to_string(), request.body.clone())
        );
    }

    #[test]
    fn variables_params_pretty_and_secrets() {
        let mut env = Env::named("e");
        env.set("host", "h.org");
        assert_eq!(
            env.resolve("https://{{host}}/{{nope}}/{{ x }}"),
            "https://h.org/{{nope}}/{{ x }}"
        );
        assert_eq!(
            params_of("http://a/b?x=1&y=a%20b&z"),
            vec![
                Pair::new("x", "1"),
                Pair::new("y", "a b"),
                Pair::new("z", "")
            ]
        );
        assert_eq!(
            with_params("http://a/b?old=1", &[Pair::new("k", "v w")]),
            "http://a/b?k=v%20w"
        );
        assert_eq!(
            pretty("<a><b>1</b><c/></a>", "application/xml"),
            "<a>\n  <b>1</b>\n  <c/>\n</a>"
        );
        assert_eq!(pretty("non json", "application/json"), "non json");
        assert_eq!(
            pretty(
                r#"{"z":1,"a":[ ],"s":"x, {y}: \"q\"","l":[1,{"b":null}]}"#,
                "application/json"
            ),
            "{\n  \"z\": 1,\n  \"a\": [],\n  \"s\": \"x, {y}: \\\"q\\\"\",\n  \"l\": [\n    1,\n    {\n      \"b\": null\n    }\n  ]\n}"
        );

        let mut data = Data::default();
        data.envs[0].set("API_TOKEN", "t0k");
        data.envs[0].set("base", "x");
        data.collection.push(Entry::Folder {
            name: "Utenti".into(),
            requests: vec![Request {
                auth: Auth::Bearer,
                auth_value: "s3gr3to".into(),
                headers: vec![Pair::new("X-Api-Key", "k"), Pair::new("Accept", "json")],
                ..Request::default()
            }],
        });
        let original = data.clone();
        let secrets = data.split_secrets();
        let text = serde_json::to_string(&data).unwrap();
        for secret in ["t0k", "s3gr3to", "\"k\""] {
            assert!(!text.contains(secret), "{secret} nel file");
        }
        assert!(text.contains("\"json\""));
        let mut back: Data = serde_json::from_str(&text).unwrap();
        back.restore_secrets(&secrets);
        assert_eq!(back, original);
    }
}
