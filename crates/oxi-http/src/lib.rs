//! HTTP minimale per i plugin integrati di OxiPad.
//!
//! La rete è usata solo su azione esplicita dell'utente; le risposte sono
//! limitate a 2 MiB e gli errori diventano testi leggibili nel pannello.

#![forbid(unsafe_code)]

use std::io::Read;
use std::time::Duration;

/// Limite massimo del corpo scaricato.
pub const MAX_BODY_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub content_type: String,
    pub body: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    Url(String),
    Network(String),
    Status(u16, String),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Url(error) => write!(f, "URL non valido: {error}"),
            Self::Network(error) => write!(f, "rete: {error}"),
            Self::Status(status, body) => write!(f, "HTTP {status}: {body}"),
        }
    }
}

impl std::error::Error for HttpError {}

/// GET con timeout; accetta solo http/https e limita il corpo.
pub fn get(url: &str, timeout: Duration) -> Result<HttpResponse, HttpError> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(HttpError::Url(
            "sono ammessi solo http:// e https://".into(),
        ));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(timeout)
        .user_agent(concat!("OxiPad/", env!("CARGO_PKG_VERSION")))
        .build();
    let response = agent.get(url).call().map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            let body = response.into_string().unwrap_or_default();
            HttpError::Status(status, body.chars().take(500).collect())
        }
        ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
    })?;
    read_response(response)
}

/// POST `application/x-www-form-urlencoded` con timeout e limite del corpo.
pub fn post_form(
    url: &str,
    form: &[(&str, &str)],
    timeout: Duration,
) -> Result<HttpResponse, HttpError> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(HttpError::Url(
            "sono ammessi solo http:// e https://".into(),
        ));
    }
    let body = form
        .iter()
        .map(|(key, value)| format!("{}={}", encode_query(key), encode_query(value)))
        .collect::<Vec<_>>()
        .join("&");
    let agent = ureq::AgentBuilder::new()
        .timeout(timeout)
        .user_agent(concat!("OxiPad/", env!("CARGO_PKG_VERSION")))
        .build();
    let response = agent
        .post(url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&body)
        .map_err(|error| match error {
            ureq::Error::Status(status, response) => {
                let body = response.into_string().unwrap_or_default();
                HttpError::Status(status, body.chars().take(500).collect())
            }
            ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
        })?;
    read_response(response)
}

/// POST JSON con header aggiuntivi.
pub fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    timeout: Duration,
) -> Result<HttpResponse, HttpError> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(HttpError::Url(
            "sono ammessi solo http:// e https://".into(),
        ));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(timeout)
        .user_agent(concat!("OxiPad/", env!("CARGO_PKG_VERSION")))
        .build();
    let mut request = agent.post(url).set("Content-Type", "application/json");
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let response = request.send_string(body).map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            let body = response.into_string().unwrap_or_default();
            HttpError::Status(status, body.chars().take(500).collect())
        }
        ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
    })?;
    read_response(response)
}

fn read_response(response: ureq::Response) -> Result<HttpResponse, HttpError> {
    let status = response.status();
    let content_type = response
        .header("content-type")
        .unwrap_or("application/octet-stream")
        .to_string();
    let mut body = String::new();
    let mut reader = response.into_reader().take(MAX_BODY_BYTES + 1);
    reader
        .read_to_string(&mut body)
        .map_err(|error| HttpError::Network(error.to_string()))?;
    let truncated = body.len() as u64 > MAX_BODY_BYTES;
    if truncated {
        body.truncate(MAX_BODY_BYTES as usize);
    }
    Ok(HttpResponse {
        status,
        content_type,
        body,
        truncated,
    })
}

/// Percent-encoding per i parametri di query.
pub fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn get_reads_a_local_http_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 1024];
            let _ = stream.read(&mut buffer);
            let body = "ciao da oxi-http";
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let response = get(&format!("http://{address}/"), Duration::from_secs(5)).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "text/plain");
        assert_eq!(response.body, "ciao da oxi-http");
        assert!(!response.truncated);
        server.join().unwrap();
    }

    #[test]
    fn post_form_sends_the_encoded_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(500)))
                .unwrap();
            let mut request = String::new();
            let mut buffer = [0u8; 4096];
            while !request.contains("text=citt%C3%A0") {
                let read = stream.read(&mut buffer).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
            assert!(request.starts_with("POST /check "), "{request}");
            assert!(request.contains("text=citt%C3%A0"), "{request}");
            write!(
                stream,
                "HTTP/1.1 200 OK
Content-Type: application/json
Content-Length: 2
Connection: close

{{}}"
            )
            .unwrap();
        });
        let response = post_form(
            &format!("http://{address}/check"),
            &[("text", "città")],
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "{}");
        server.join().unwrap();
    }

    #[test]
    fn rejects_non_http_urls_and_encodes_queries() {
        assert!(matches!(
            get("file:///etc/passwd", Duration::from_secs(1)),
            Err(HttpError::Url(_))
        ));
        assert_eq!(encode_query("città e più"), "citt%C3%A0%20e%20pi%C3%B9");
    }
}
