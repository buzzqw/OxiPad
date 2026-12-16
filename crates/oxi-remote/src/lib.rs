//! File remoti per il Navigatore FTP/SFTP/SMB (P-07): FTPS esplicito e
//! FTP con `suppaftp`, SFTP con `russh` (Rust puro, niente libssh2).
//!
//! L'interfaccia è sincrona: ogni operazione gira nel thread di lavoro del
//! pannello. Per SFTP la connessione tiene un runtime tokio a thread
//! singolo e la chiave del server è controllata alla prima connessione
//! (TOFU) contro il file `known_hosts` di OxiPad: se cambia, la
//! connessione è rifiutata.

#![forbid(unsafe_code)]

use std::io::Read;
use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

/// Dimensione massima di un file aperto nell'editor.
pub const MAX_DOWNLOAD: u64 = 50 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Protocol {
    #[default]
    #[serde(rename = "FTPS")]
    Ftps,
    #[serde(rename = "SFTP")]
    Sftp,
    #[serde(rename = "FTP")]
    Ftp,
    #[serde(rename = "SMB")]
    Smb,
}

impl Protocol {
    pub const ALL: [Protocol; 4] = [Protocol::Ftps, Protocol::Sftp, Protocol::Ftp, Protocol::Smb];

    #[must_use]
    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Ftps | Protocol::Ftp => 21,
            Protocol::Sftp => 22,
            Protocol::Smb => 445,
        }
    }

    #[must_use]
    pub fn scheme(self) -> &'static str {
        match self {
            Protocol::Ftps => "ftps",
            Protocol::Sftp => "sftp",
            Protocol::Ftp => "ftp",
            Protocol::Smb => "smb",
        }
    }
}

impl std::fmt::Display for Protocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Protocol::Ftps => "FTPS",
            Protocol::Sftp => "SFTP",
            Protocol::Ftp => "FTP",
            Protocol::Smb => "SMB",
        })
    }
}

/// Profilo di connessione, come `FtpProfile` di upstream (la password non
/// sta qui: va nel file segreti o si chiede alla connessione).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub protocol: Protocol,
    pub remote_dir: String,
    pub domain: String,
    pub smb_share: String,
    pub allow_insecure_ftp: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            host: String::new(),
            port: 21,
            user: "anonymous".into(),
            protocol: Protocol::Ftps,
            remote_dir: "/".into(),
            domain: String::new(),
            smb_share: String::new(),
            allow_insecure_ftp: false,
        }
    }
}

impl Profile {
    /// `sftp://utente@host:22/percorso`, per titoli e suggerimenti.
    #[must_use]
    pub fn uri(&self, path: &str) -> String {
        format!(
            "{}://{}@{}:{}{}",
            self.protocol.scheme(),
            self.user,
            self.host,
            self.port,
            path
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// Unisce una directory remota e un nome (`/a` + `b` = `/a/b`).
#[must_use]
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// Directory superiore (`/a/b` → `/a`, `/a` → `/`).
#[must_use]
pub fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) | None => "/".into(),
        Some(index) => trimmed[..index].to_string(),
    }
}

fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

type FtpPlain = suppaftp::FtpStream;
type FtpTls = suppaftp::RustlsFtpStream;

enum Inner {
    Ftp(FtpPlain),
    Ftps(Box<FtpTls>),
    Sftp(Box<Sftp>),
}

struct Sftp {
    runtime: tokio::runtime::Runtime,
    session: russh_sftp::client::SftpSession,
    _handle: russh::client::Handle<HostCheck>,
}

/// Connessione aperta.
pub struct Connection {
    inner: Inner,
    pub home: String,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Connection")
    }
}

fn ftp_error(error: suppaftp::FtpError) -> String {
    error.to_string()
}

fn sftp_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn address(profile: &Profile) -> Result<std::net::SocketAddr, String> {
    (profile.host.as_str(), profile.port)
        .to_socket_addrs()
        .map_err(|error| format!("Host non trovato: {error}"))?
        .next()
        .ok_or_else(|| "Host non trovato".to_string())
}

/// Provider `ring`, lo stesso del resto del workspace (aws-lc-rs vorrebbe
/// un compilatore C e cmake in più).
#[allow(deprecated)]
fn tls_connector() -> suppaftp::RustlsConnector {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("protocolli TLS predefiniti")
    .with_root_certificates(roots)
    .with_no_client_auth();
    suppaftp::RustlsConnector::from(Arc::new(config))
}

/// Controllo della chiave del server SFTP contro `known_hosts`.
pub struct HostCheck {
    file: PathBuf,
    host: String,
    /// Errore leggibile se la chiave è cambiata.
    mismatch: Arc<std::sync::Mutex<Option<String>>>,
}

/// Riga `host:porta tipo base64` del file `known_hosts` di OxiPad.
fn known_key(file: &Path, host: &str) -> Option<String> {
    let meta = std::fs::symlink_metadata(file).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().find_map(|line| {
        let (name, key) = line.split_once(' ')?;
        (name == host).then(|| key.trim().to_string())
    })
}

impl russh::client::Handler for HostCheck {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        if let Ok(meta) = std::fs::symlink_metadata(&self.file)
            && (meta.file_type().is_symlink() || !meta.is_file())
        {
            return Ok(false);
        }
        let russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Ok(false);
        };
        let Ok(openssh) = key.to_openssh() else {
            return Ok(false);
        };
        match known_key(&self.file, &self.host) {
            Some(known) if known == openssh => Ok(true),
            Some(_) => {
                *self.mismatch.lock().expect("mutex") = Some(format!(
                    "La chiave del server {} è cambiata rispetto alla prima connessione: connessione rifiutata. Se il cambio è voluto, togli la riga da {}.",
                    self.host,
                    self.file.display()
                ));
                Ok(false)
            }
            None => {
                if let Some(dir) = self.file.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                use std::io::Write as _;
                let mut options = std::fs::OpenOptions::new();
                options.create(true).append(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                if let Ok(mut out) = options.open(&self.file) {
                    let _ = writeln!(out, "{} {openssh}", self.host);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            &self.file,
                            std::fs::Permissions::from_mode(0o600),
                        );
                    }
                }
                Ok(true)
            }
        }
    }
}

impl Connection {
    /// Apre la connessione e porta nella directory remota del profilo.
    pub fn connect(profile: &Profile, password: &str, known_hosts: &Path) -> Result<Self, String> {
        if profile.host.trim().is_empty() {
            return Err("Inserire l'host.".into());
        }
        let user = if profile.user.trim().is_empty() {
            "anonymous"
        } else {
            profile.user.trim()
        };
        match profile.protocol {
            Protocol::Smb => Err("SMB si monta come cartella (gio), non come connessione".into()),
            Protocol::Ftp => {
                if !profile.allow_insecure_ftp {
                    return Err("Il FTP semplice è disabilitato perché espone credenziali e file. Modifica questo profilo e consenti esplicitamente il FTP non sicuro, oppure usa FTPS o SFTP.".into());
                }
                let mut stream =
                    FtpPlain::connect_timeout(address(profile)?, TIMEOUT).map_err(ftp_error)?;
                stream.login(user, password).map_err(ftp_error)?;
                stream.set_mode(suppaftp::Mode::ExtendedPassive);
                let _ = stream.transfer_type(suppaftp::types::FileType::Binary);
                let home = stream.pwd().unwrap_or_else(|_| "/".into());
                Ok(Self {
                    inner: Inner::Ftp(stream),
                    home,
                })
            }
            Protocol::Ftps => {
                let stream =
                    FtpTls::connect_timeout(address(profile)?, TIMEOUT).map_err(ftp_error)?;
                let mut stream = stream
                    .into_secure(tls_connector(), profile.host.trim())
                    .map_err(|e| format!("FTPS: il server non accetta TLS ({e})"))?;
                stream.login(user, password).map_err(ftp_error)?;
                stream.set_mode(suppaftp::Mode::ExtendedPassive);
                let _ = stream.transfer_type(suppaftp::types::FileType::Binary);
                let home = stream.pwd().unwrap_or_else(|_| "/".into());
                Ok(Self {
                    inner: Inner::Ftps(Box::new(stream)),
                    home,
                })
            }
            Protocol::Sftp => {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?;
                let mismatch = Arc::new(std::sync::Mutex::new(None));
                let check = HostCheck {
                    file: known_hosts.to_path_buf(),
                    host: format!("{}:{}", profile.host.trim(), profile.port),
                    mismatch: mismatch.clone(),
                };
                let config = Arc::new(russh::client::Config {
                    inactivity_timeout: Some(Duration::from_secs(600)),
                    ..Default::default()
                });
                let target = (profile.host.trim().to_string(), profile.port);
                let (handle, session, home) = runtime.block_on(async {
                    let mut handle = tokio::time::timeout(
                        TIMEOUT,
                        russh::client::connect(config, target, check),
                    )
                    .await
                    .map_err(|_| "Timeout di connessione".to_string())?
                    .map_err(|e| {
                        mismatch
                            .lock()
                            .expect("mutex")
                            .clone()
                            .unwrap_or_else(|| e.to_string())
                    })?;
                    let auth = handle
                        .authenticate_password(user, password)
                        .await
                        .map_err(sftp_error)?;
                    if !auth.success() {
                        return Err("Autenticazione fallita: utente o password errati".to_string());
                    }
                    let channel = handle.channel_open_session().await.map_err(sftp_error)?;
                    channel
                        .request_subsystem(true, "sftp")
                        .await
                        .map_err(sftp_error)?;
                    let session = russh_sftp::client::SftpSession::new(channel.into_stream())
                        .await
                        .map_err(sftp_error)?;
                    let home = session
                        .canonicalize(".")
                        .await
                        .map(|path| path.to_string())
                        .unwrap_or_else(|_| "/".into());
                    Ok::<_, String>((handle, session, home))
                })?;
                Ok(Self {
                    inner: Inner::Sftp(Box::new(Sftp {
                        runtime,
                        session,
                        _handle: handle,
                    })),
                    home,
                })
            }
        }
    }

    /// Contenuto di una directory: prima le cartelle, poi i file, per nome.
    pub fn list(&mut self, path: &str) -> Result<Vec<Entry>, String> {
        let mut entries = match &mut self.inner {
            Inner::Ftp(stream) => ftp_list(stream, path)?,
            Inner::Ftps(stream) => ftp_list(stream, path)?,
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                sftp.runtime.block_on(async {
                    let entries = session
                        .read_dir(path.to_string())
                        .await
                        .map_err(sftp_error)?;
                    Ok::<_, String>(
                        entries
                            .map(|entry| {
                                let metadata = entry.metadata();
                                Entry {
                                    name: entry.file_name().to_string(),
                                    is_dir: metadata.is_dir(),
                                    size: metadata.size.unwrap_or(0),
                                    modified: metadata.modified().ok(),
                                }
                            })
                            .filter(|e| e.name != "." && e.name != "..")
                            .collect(),
                    )
                })?
            }
        };
        sort(&mut entries);
        Ok(entries)
    }

    /// Scarica un file (al più [`MAX_DOWNLOAD`] byte); `cancel` interrompe.
    pub fn read(&mut self, path: &str, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
        let limit = MAX_DOWNLOAD;
        let check = |data: &mut dyn Read| -> std::io::Result<Vec<u8>> {
            let mut out = Vec::new();
            let mut buffer = [0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(std::io::Error::other("Operazione annullata."));
                }
                let read = data.read(&mut buffer)?;
                if read == 0 {
                    return Ok(out);
                }
                out.extend_from_slice(&buffer[..read]);
                if out.len() as u64 > limit {
                    return Err(std::io::Error::other(format!(
                        "File oltre {} MB: troppo grande per l'editor",
                        limit / 1024 / 1024
                    )));
                }
            }
        };
        match &mut self.inner {
            Inner::Ftp(stream) => stream
                .retr(path, |data| {
                    check(data).map_err(suppaftp::FtpError::ConnectionError)
                })
                .map_err(ftp_error),
            Inner::Ftps(stream) => stream
                .retr(path, |data| {
                    check(data).map_err(suppaftp::FtpError::ConnectionError)
                })
                .map_err(ftp_error),
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                sftp.runtime.block_on(async {
                    use tokio::io::AsyncReadExt;
                    let mut file = session.open(path.to_string()).await.map_err(sftp_error)?;
                    let mut out = Vec::new();
                    let mut buffer = vec![0u8; 64 * 1024];
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            return Err("Operazione annullata.".to_string());
                        }
                        let read = file.read(&mut buffer).await.map_err(sftp_error)?;
                        if read == 0 {
                            break;
                        }
                        out.extend_from_slice(&buffer[..read]);
                        if out.len() as u64 > limit {
                            return Err(format!(
                                "File oltre {} MB: troppo grande per l'editor",
                                limit / 1024 / 1024
                            ));
                        }
                    }
                    drop(file);
                    Ok(out)
                })
            }
        }
    }

    /// Scrive (crea o sostituisce) un file.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<(), String> {
        match &mut self.inner {
            Inner::Ftp(stream) => stream
                .put_file(path, &mut std::io::Cursor::new(data))
                .map(|_| ())
                .map_err(ftp_error),
            Inner::Ftps(stream) => stream
                .put_file(path, &mut std::io::Cursor::new(data))
                .map(|_| ())
                .map_err(ftp_error),
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                sftp.runtime
                    .block_on(session.write(path.to_string(), data))
                    .map_err(sftp_error)
            }
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        match &mut self.inner {
            Inner::Ftp(stream) => stream.rename(from, to).map_err(ftp_error),
            Inner::Ftps(stream) => stream.rename(from, to).map_err(ftp_error),
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                sftp.runtime
                    .block_on(session.rename(from.to_string(), to.to_string()))
                    .map_err(sftp_error)
            }
        }
    }

    pub fn remove(&mut self, path: &str, is_dir: bool) -> Result<(), String> {
        match &mut self.inner {
            Inner::Ftp(stream) if is_dir => stream.rmdir(path).map_err(ftp_error),
            Inner::Ftp(stream) => stream.rm(path).map_err(ftp_error),
            Inner::Ftps(stream) if is_dir => stream.rmdir(path).map_err(ftp_error),
            Inner::Ftps(stream) => stream.rm(path).map_err(ftp_error),
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                let path = path.to_string();
                sftp.runtime
                    .block_on(async {
                        if is_dir {
                            session.remove_dir(path).await
                        } else {
                            session.remove_file(path).await
                        }
                    })
                    .map_err(sftp_error)
            }
        }
    }

    pub fn mkdir(&mut self, path: &str) -> Result<(), String> {
        match &mut self.inner {
            Inner::Ftp(stream) => stream.mkdir(path).map_err(ftp_error),
            Inner::Ftps(stream) => stream.mkdir(path).map_err(ftp_error),
            Inner::Sftp(sftp) => {
                let session = &sftp.session;
                sftp.runtime
                    .block_on(session.create_dir(path.to_string()))
                    .map_err(sftp_error)
            }
        }
    }

    pub fn close(self) {
        match self.inner {
            Inner::Ftp(mut stream) => {
                let _ = stream.quit();
            }
            Inner::Ftps(mut stream) => {
                let _ = stream.quit();
            }
            Inner::Sftp(sftp) => {
                let Sftp {
                    runtime,
                    session,
                    _handle,
                } = *sftp;
                runtime.block_on(async {
                    let _ = session.close().await;
                    let _ = _handle
                        .disconnect(russh::Disconnect::ByApplication, "", "it")
                        .await;
                });
            }
        }
    }
}

fn ftp_list<T>(stream: &mut suppaftp::ImplFtpStream<T>, path: &str) -> Result<Vec<Entry>, String>
where
    T: suppaftp::TlsStream,
{
    // MLSD (date e tipi certi) se il server lo ha, altrimenti LIST.
    let (lines, mlsd) = match stream.mlsd(Some(path)) {
        Ok(lines) => (lines, true),
        Err(_) => (stream.list(Some(path)).map_err(ftp_error)?, false),
    };
    Ok(lines
        .iter()
        .filter_map(|line| {
            let file = if mlsd {
                suppaftp::list::ListParser::parse_mlsd(line).ok()
            } else {
                suppaftp::list::File::try_from(line.as_str()).ok()
            }?;
            let name = file.name().to_string();
            (name != "." && name != "..").then(|| Entry {
                name,
                is_dir: file.is_directory(),
                size: file.size() as u64,
                modified: Some(file.modified()),
            })
        })
        .collect())
}

/// SMB: percorso della share montata da GVFS, se c'è.
#[must_use]
pub fn smb_mount_path(host: &str, share: &str) -> Option<PathBuf> {
    let uid = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let gvfs = Path::new(&uid).join("gvfs");
    let wanted_host = host.to_lowercase();
    let wanted_share = share.to_lowercase();
    std::fs::read_dir(&gvfs).ok()?.flatten().find_map(|entry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let rest = name.strip_prefix("smb-share:")?;
        let mut server = None;
        let mut found_share = None;
        for part in rest.split(',') {
            if let Some(value) = part.strip_prefix("server=") {
                server = Some(value.to_string());
            } else if let Some(value) = part.strip_prefix("share=") {
                found_share = Some(value.to_string());
            }
        }
        (server.as_deref() == Some(wanted_host.as_str())
            && found_share.as_deref() == Some(wanted_share.as_str()))
        .then(|| entry.path())
    })
}

/// SMB: monta la share con `gio mount` (GVFS, senza root, a differenza di
/// `mount.cifs` di upstream); la password passa da stdin, non dalla riga di
/// comando.
pub fn smb_mount(profile: &Profile, password: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    if profile.smb_share.trim().is_empty() {
        return Err("Inserire il nome della share SMB.".into());
    }
    if let Some(path) = smb_mount_path(&profile.host, &profile.smb_share) {
        return Ok(path);
    }
    let mut who = String::new();
    if !profile.domain.trim().is_empty() {
        who.push_str(profile.domain.trim());
        who.push(';');
    }
    if !profile.user.trim().is_empty() && profile.user != "anonymous" {
        who.push_str(profile.user.trim());
        who.push('@');
    }
    let uri = format!(
        "smb://{who}{}/{}",
        profile.host.trim(),
        profile.smb_share.trim()
    );
    let mut child = std::process::Command::new("gio")
        .args(["mount", &uri])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("gio non trovato ({e}): installa gvfs-backends"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // Utente, dominio e password nell'ordine in cui gio li chiede.
        let _ = writeln!(stdin, "{password}");
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if error.is_empty() {
            "mount non riuscito".into()
        } else {
            error
        });
    }
    smb_mount_path(&profile.host, &profile.smb_share)
        .ok_or_else(|| "Share montata ma non trovata sotto GVFS".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_profiles() {
        assert_eq!(join("/a", "b"), "/a/b");
        assert_eq!(join("/", "b"), "/b");
        assert_eq!(parent("/a/b/"), "/a");
        assert_eq!(parent("/a"), "/");
        let profile = Profile {
            host: "example.org".into(),
            protocol: Protocol::Sftp,
            port: 22,
            user: "io".into(),
            ..Profile::default()
        };
        assert_eq!(profile.uri("/x.txt"), "sftp://io@example.org:22/x.txt");
        let json = serde_json_like(&profile);
        assert!(json.contains("SFTP"));
        assert_eq!(Protocol::Smb.default_port(), 445);
    }

    fn serde_json_like(profile: &Profile) -> String {
        format!("{:?}", profile.protocol).to_uppercase()
    }

    #[test]
    fn plain_ftp_needs_explicit_consent() {
        let profile = Profile {
            host: "127.0.0.1".into(),
            protocol: Protocol::Ftp,
            ..Profile::default()
        };
        let error = Connection::connect(&profile, "", Path::new("/nonexistent")).unwrap_err();
        assert!(error.contains("FTP semplice è disabilitato"), "{error}");
    }

    #[test]
    fn sorted_folders_first() {
        let mut entries = vec![
            Entry {
                name: "b.txt".into(),
                is_dir: false,
                size: 1,
                modified: None,
            },
            Entry {
                name: "Z".into(),
                is_dir: true,
                size: 0,
                modified: None,
            },
            Entry {
                name: "a.txt".into(),
                is_dir: false,
                size: 1,
                modified: None,
            },
        ];
        sort(&mut entries);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Z", "a.txt", "b.txt"]);
    }
}

/// Prove su server veri, a mano: `OXIPAD_REMOTE_TEST=sftp://utente@host:22`
/// (o `ftp://utente@127.0.0.1:2121`) e `OXIPAD_REMOTE_PASSWORD`.
#[cfg(test)]
mod live {
    use super::*;

    fn profile() -> Option<(Profile, String)> {
        let url = std::env::var("OXIPAD_REMOTE_TEST").ok()?;
        let password = std::env::var("OXIPAD_REMOTE_PASSWORD").unwrap_or_default();
        let (scheme, rest) = url.split_once("://")?;
        let (user, address) = rest.split_once('@')?;
        let (host, port) = address.split_once(':')?;
        let protocol = match scheme {
            "sftp" => Protocol::Sftp,
            "ftps" => Protocol::Ftps,
            _ => Protocol::Ftp,
        };
        Some((
            Profile {
                name: "prova".into(),
                host: host.into(),
                port: port.parse().ok()?,
                user: user.into(),
                protocol,
                allow_insecure_ftp: true,
                ..Profile::default()
            },
            password,
        ))
    }

    #[test]
    #[ignore = "serve un server: OXIPAD_REMOTE_TEST"]
    fn a_real_server_lists_writes_reads_renames_and_removes() {
        let Some((profile, password)) = profile() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("oxi-remote-{}", std::process::id()));
        let known = dir.join("known_hosts");
        let mut conn = Connection::connect(&profile, &password, &known).unwrap();
        let base = join(&conn.home, &format!("oxipad-prova-{}", std::process::id()));
        conn.mkdir(&base).unwrap();
        let file = join(&base, "ciao.txt");
        conn.write(&file, "Ciao, mondo è".as_bytes()).unwrap();
        let entries = conn.list(&base).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "ciao.txt");
        assert_eq!(entries[0].size, "Ciao, mondo è".len() as u64);
        assert!(!entries[0].is_dir);
        let cancel = AtomicBool::new(false);
        assert_eq!(
            conn.read(&file, &cancel).unwrap(),
            "Ciao, mondo è".as_bytes()
        );
        let renamed = join(&base, "nuovo.txt");
        conn.rename(&file, &renamed).unwrap();
        assert_eq!(conn.list(&base).unwrap()[0].name, "nuovo.txt");
        cancel.store(true, Ordering::Relaxed);
        assert!(conn.read(&renamed, &cancel).is_err(), "annullato");
        conn.remove(&renamed, false).unwrap();
        conn.remove(&base, true).unwrap();
        let gone = format!("oxipad-prova-{}", std::process::id());
        let home = conn.home.clone();
        assert!(conn.list(&home).unwrap().iter().all(|e| e.name != gone));
        conn.close();
        if profile.protocol == Protocol::Sftp {
            // Seconda connessione: la chiave salvata combacia.
            Connection::connect(&profile, &password, &known)
                .unwrap()
                .close();
            // Chiave diversa salvata: connessione rifiutata.
            let line = std::fs::read_to_string(&known).unwrap();
            let (host, _) = line.split_once(' ').unwrap();
            std::fs::write(&known, format!("{host} ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGZha2Vfa2V5X2Zvcl90ZXN0aW5nX29ubHlfMDAwMDAw\n")).unwrap();
            let error = Connection::connect(&profile, &password, &known).unwrap_err();
            assert!(error.contains("è cambiata"), "{error}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
