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

/// Verificatore accettato solo quando l'utente abilita esplicitamente
/// «ignora certificato TLS» (proxy/MITM o rete locale).
#[derive(Debug)]
struct NoVerify(std::sync::Arc<rustls::crypto::CryptoProvider>);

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

fn agent_builder(insecure_tls: bool) -> Result<ureq::AgentBuilder, HttpError> {
    let mut builder =
        ureq::AgentBuilder::new().user_agent(concat!("OxiPad/", env!("CARGO_PKG_VERSION")));
    if insecure_tls {
        // ring è il provider che ureq 2 usa già: niente secondo backend TLS.
        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|error| HttpError::Network(format!("TLS: {error}")))?
            .dangerous()
            .with_custom_certificate_verifier(std::sync::Arc::new(NoVerify(provider)))
            .with_no_client_auth();
        builder = builder.tls_config(std::sync::Arc::new(config));
    }
    Ok(builder)
}

fn check_url(url: &str) -> Result<(), HttpError> {
    if url.starts_with("http://") || url.starts_with("https://") {
        Ok(())
    } else {
        Err(HttpError::Url(
            "sono ammessi solo http:// e https://".into(),
        ))
    }
}

/// GET con timeout; accetta solo http/https e limita il corpo.
pub fn get(url: &str, timeout: Duration) -> Result<HttpResponse, HttpError> {
    get_tls(url, timeout, false)
}

/// Come [`get`], con verifica del certificato TLS disattivabile.
pub fn get_tls(
    url: &str,
    timeout: Duration,
    insecure_tls: bool,
) -> Result<HttpResponse, HttpError> {
    check_url(url)?;
    let agent = agent_builder(insecure_tls)?.timeout(timeout).build();
    let response = agent.get(url).call().map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            HttpError::Status(status, error_body(response, 500))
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
    let agent = agent_builder(false)?.timeout(timeout).build();
    let response = agent
        .post(url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&body)
        .map_err(|error| match error {
            ureq::Error::Status(status, response) => {
                HttpError::Status(status, error_body(response, 500))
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
    post_json_tls(url, headers, body, timeout, false)
}

/// Come [`post_json`], con verifica del certificato TLS disattivabile.
pub fn post_json_tls(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    timeout: Duration,
    insecure_tls: bool,
) -> Result<HttpResponse, HttpError> {
    check_url(url)?;
    let agent = agent_builder(insecure_tls)?.timeout(timeout).build();
    let mut request = agent.post(url).set("Content-Type", "application/json");
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let response = request.send_string(body).map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            HttpError::Status(status, error_body(response, 500))
        }
        ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
    })?;
    read_response(response)
}

/// Corpo breve di una risposta di errore, letto con un tetto (prima
/// `into_string()` leggeva l'intero corpo, anche se poi se ne tenevano
/// solo 500 caratteri: un server ostile poteva far allocare gigabyte).
fn error_body(response: ureq::Response, limit: usize) -> String {
    let mut bytes = Vec::new();
    let _ = response
        .into_reader()
        .take(64 * 1024)
        .read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes)
        .chars()
        .take(limit)
        .collect()
}

fn read_response(response: ureq::Response) -> Result<HttpResponse, HttpError> {
    let status = response.status();
    let content_type = response
        .header("content-type")
        .unwrap_or("application/octet-stream")
        .to_string();
    let mut reader = response.into_reader().take(MAX_BODY_BYTES + 1);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| HttpError::Network(error.to_string()))?;
    let truncated = bytes.len() as u64 > MAX_BODY_BYTES;
    let end = if truncated {
        // Non tagliare a metà un carattere UTF-8: `String::truncate`
        // manderebbe in panico e il corpo è comunque solo testo da mostrare.
        let mut end = MAX_BODY_BYTES as usize;
        while end > 0 && bytes[end] & 0b1100_0000 == 0b1000_0000 {
            end -= 1;
        }
        end
    } else {
        bytes.len()
    };
    let body = String::from_utf8_lossy(&bytes[..end]).into_owned();
    Ok(HttpResponse {
        status,
        content_type,
        body,
        truncated,
    })
}

/// GET con intestazioni (elenchi modelli dei provider AI).
pub fn get_with_headers(
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
) -> Result<HttpResponse, HttpError> {
    get_with_headers_tls(url, headers, timeout, false)
}

/// Come [`get_with_headers`], con verifica del certificato TLS disattivabile.
pub fn get_with_headers_tls(
    url: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    insecure_tls: bool,
) -> Result<HttpResponse, HttpError> {
    check_url(url)?;
    let agent = agent_builder(insecure_tls)?.timeout(timeout).build();
    let mut request = agent.get(url);
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            HttpError::Status(status, error_body(response, 500))
        }
        ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
    })?;
    read_response(response)
}

/// POST JSON con risposta in streaming (SSE o JSON per riga): ogni riga
/// arriva a `on_line` appena letta; `on_line` restituisce `false` per
/// interrompere (pulsante «Ferma»). Nessun limite di durata complessiva:
/// solo connessione (`connect`) e attesa tra due blocchi (`idle`).
pub fn post_json_lines(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    connect: Duration,
    idle: Duration,
    on_line: impl FnMut(&str) -> bool,
) -> Result<(), HttpError> {
    post_json_lines_tls(url, headers, body, connect, idle, false, on_line)
}

/// Come [`post_json_lines`], con verifica del certificato TLS disattivabile.
pub fn post_json_lines_tls(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    connect: Duration,
    idle: Duration,
    insecure_tls: bool,
    on_line: impl FnMut(&str) -> bool,
) -> Result<(), HttpError> {
    check_url(url)?;
    let agent = agent_builder(insecure_tls)?
        .timeout_connect(connect)
        .timeout_read(idle)
        .build();
    let mut request = agent.post(url).set("Content-Type", "application/json");
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let response = request.send_string(body).map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            HttpError::Status(status, error_body(response, 800))
        }
        ureq::Error::Transport(error) => HttpError::Network(error.to_string()),
    })?;
    read_lines_capped(
        response.into_reader(),
        MAX_STREAM_BYTES,
        MAX_STREAM_LINE,
        on_line,
    )
}

/// Limite complessivo di una risposta in streaming.
const MAX_STREAM_BYTES: u64 = 64 * 1024 * 1024;
/// Limite di una singola riga: prima una riga senza `\n` (server rotto o
/// ostile) cresceva in memoria senza fine.
const MAX_STREAM_LINE: usize = 4 * 1024 * 1024;

/// Righe di `reader` (senza `\n`/`\r\n`) a `on_line`, entro i limiti.
fn read_lines_capped(
    reader: impl std::io::Read,
    max_total: u64,
    max_line: usize,
    mut on_line: impl FnMut(&str) -> bool,
) -> Result<(), HttpError> {
    use std::io::BufRead;
    let mut reader = std::io::BufReader::new(reader);
    let mut total = 0u64;
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let read = (&mut reader)
            .take(max_line as u64 + 1)
            .read_until(b'\n', &mut buffer)
            .map_err(|error| HttpError::Network(error.to_string()))?;
        if read == 0 {
            return Ok(());
        }
        total += read as u64;
        if total > max_total {
            return Err(HttpError::Network(format!(
                "risposta oltre {} MiB",
                max_total / (1024 * 1024)
            )));
        }
        if buffer.last() == Some(&b'\n') {
            buffer.pop();
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
        } else if buffer.len() > max_line {
            return Err(HttpError::Network(format!(
                "riga oltre {} MiB",
                max_line / (1024 * 1024)
            )));
        }
        let line =
            std::str::from_utf8(&buffer).map_err(|error| HttpError::Network(error.to_string()))?;
        if !on_line(line) {
            return Ok(());
        }
    }
}

/// Percent-encoding per i parametri di query.
pub fn encode_query(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Legge tutta la richiesta HTTP (header + `Content-Length` byte di
    /// corpo) prima che il server finto risponda e chiuda: con una sola
    /// `read`, sotto carico il corpo poteva arrivare dopo, restare non
    /// letto e far mandare al kernel un RST alla chiusura (il client
    /// vedeva «connection reset» invece della risposta).
    fn read_full_request(stream: &mut std::net::TcpStream) {
        use std::io::Read;
        let mut data = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if data.len() >= end + 4 + length {
                    return;
                }
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(read) => data.extend_from_slice(&chunk[..read]),
            }
        }
    }

    #[test]
    fn insecure_tls_agent_builder_is_available() {
        assert!(agent_builder(false).is_ok());
        assert!(agent_builder(true).is_ok());
    }

    #[test]
    fn streamed_lines_are_split_and_capped() {
        let mut lines = Vec::new();
        read_lines_capped(&b"a\r\nbb\n\nccc"[..], 1024, 16, |line| {
            lines.push(line.to_string());
            true
        })
        .unwrap();
        assert_eq!(lines, ["a", "bb", "", "ccc"]);
        // Riga senza fine oltre il limite di riga.
        let long = [b'x'; 40];
        assert!(read_lines_capped(&long[..], 1024, 16, |_| true).is_err());
        // Limite totale.
        let many = b"0123456789\n".repeat(10);
        assert!(read_lines_capped(&many[..], 50, 16, |_| true).is_err());
        // `on_line` che si ferma: nessun errore.
        let mut seen = 0;
        read_lines_capped(&many[..], 50, 16, |_| {
            seen += 1;
            false
        })
        .unwrap();
        assert_eq!(seen, 1);
    }

    use std::io::Write;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn get_reads_a_local_http_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_full_request(&mut stream);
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
    fn truncation_does_not_panic_on_multibyte_boundary() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_full_request(&mut stream);
            // Un carattere di due byte a cavallo del limite di 2 MiB.
            let body = format!(
                "{}è{}",
                "a".repeat(MAX_BODY_BYTES as usize - 1),
                "b".repeat(16)
            );
            // Il client chiude dopo il limite: un errore di scrittura qui è
            // atteso e non deve far fallire il test.
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
        });
        let response = get(&format!("http://{address}/"), Duration::from_secs(5)).unwrap();
        assert!(response.truncated, "risposta non troncata");
        assert_eq!(response.body.len(), MAX_BODY_BYTES as usize - 1);
        assert!(response.body.ends_with('a'));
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
