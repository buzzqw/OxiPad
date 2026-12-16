//! Database per OxiPad (P-06), come `ui/db_widget.py` dell'upstream:
//! SQLite (`rusqlite`, SQLite incluso), PostgreSQL (`postgres`) e
//! MySQL/MariaDB (`mysql`, TLS con rustls). Oracle è fuori ambito
//! (ADR 0017): in Rust richiede l'Instant Client proprietario.
//!
//! Ogni connessione vive in un thread del chiamante; [`Cancel`] interrompe
//! la query in corso da un altro thread (SQLite `interrupt`, PostgreSQL
//! `cancel_query`, MySQL `KILL QUERY`). I valori arrivano come testo,
//! `None` per `NULL` (upstream li confondeva con la stringa vuota).

#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Kind {
    #[default]
    #[serde(rename = "sqlite")]
    Sqlite,
    #[serde(rename = "postgresql")]
    Postgres,
    #[serde(rename = "mysql")]
    Mysql,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Sqlite, Kind::Postgres, Kind::Mysql];

    pub fn default_port(self) -> u16 {
        match self {
            Kind::Sqlite => 0,
            Kind::Postgres => 5432,
            Kind::Mysql => 3306,
        }
    }

    pub fn crate_name(self) -> &'static str {
        match self {
            Kind::Sqlite => "rusqlite (SQLite 3 incluso)",
            Kind::Postgres => "postgres (rustls)",
            Kind::Mysql => "mysql (rustls)",
        }
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Sqlite => "SQLite",
            Kind::Postgres => "PostgreSQL",
            Kind::Mysql => "MySQL / MariaDB",
        })
    }
}

/// Modalità TLS per PostgreSQL e MySQL (SQLite è un file: niente TLS).
/// Per MySQL la mappa sugli `SslOpts` del crate: `Disable` = connessione
/// in chiaro, `Require` = TLS obbligatorio, `Prefer` = TLS con ripiego
/// in chiaro se la connessione TLS fallisce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SslMode {
    /// Niente TLS: connessione in chiaro (`NoTls`).
    Disable,
    /// TLS se il server lo offre, altrimenti in chiaro.
    #[default]
    Prefer,
    /// Solo TLS: fallisce se il server non lo supporta.
    Require,
}

impl SslMode {
    pub const ALL: [SslMode; 3] = [SslMode::Disable, SslMode::Prefer, SslMode::Require];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "disable" => Some(SslMode::Disable),
            "prefer" => Some(SslMode::Prefer),
            "require" => Some(SslMode::Require),
            _ => None,
        }
    }

    /// Valore della query string `sslmode=` nelle URL (`libpq`).
    pub fn as_query(self) -> &'static str {
        match self {
            SslMode::Disable => "disable",
            SslMode::Prefer => "prefer",
            SslMode::Require => "require",
        }
    }
}

impl std::fmt::Display for SslMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SslMode::Disable => "disabilitato (in chiaro)",
            SslMode::Prefer => "preferito (se disponibile)",
            SslMode::Require => "richiesto (solo TLS)",
        })
    }
}

/// Connessione salvata (la password sta a parte, nel file segreti).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnInfo {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub sqlite_path: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    /// PostgreSQL e MySQL: `disable`/`prefer`/`require` (default `prefer`).
    pub sslmode: SslMode,
    /// Solo MySQL: certificato CA (PEM/DER) da fidare in più alle radici
    /// di sistema; vuoto = solo radici di sistema.
    #[serde(default)]
    pub ssl_root_cert: String,
    /// Solo MySQL: certificato client (PEM/DER) per l'identità TLS;
    /// va sempre insieme a `ssl_client_key`.
    #[serde(default)]
    pub ssl_client_cert: String,
    /// Solo MySQL: chiave privata del certificato client.
    #[serde(default)]
    pub ssl_client_key: String,
}

impl Default for ConnInfo {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: Kind::Sqlite,
            sqlite_path: String::new(),
            host: "localhost".into(),
            port: 0,
            database: String::new(),
            username: String::new(),
            sslmode: SslMode::Prefer,
            ssl_root_cert: String::new(),
            ssl_client_cert: String::new(),
            ssl_client_key: String::new(),
        }
    }
}

impl ConnInfo {
    /// «Host / File» dell'elenco delle connessioni salvate.
    pub fn place(&self) -> String {
        match self.kind {
            Kind::Sqlite => self.sqlite_path.clone(),
            _ => format!("{}:{}/{}", self.host, self.port, self.database),
        }
    }
}

/// Risultato di una query: intestazioni e righe, oppure righe toccate.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QueryResult {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub affected: Option<u64>,
    pub has_more: bool,
    pub elapsed: Duration,
}

/// Interrompe la query in corso da un altro thread.
#[derive(Clone, Default)]
pub struct Cancel(Arc<Mutex<Option<CancelInner>>>);

enum CancelInner {
    Sqlite(rusqlite::InterruptHandle),
    /// Il connettore TLS usato per la connessione (`None` = in chiaro):
    /// `cancel_query` vuole lo stesso tipo di trasporto.
    Postgres(postgres::CancelToken, Option<PgTlsConnector>),
    Mysql(mysql::Opts, u32),
}

impl Cancel {
    pub fn cancel(&self) {
        let guard = self.0.lock().expect("cancel");
        match guard.as_ref() {
            Some(CancelInner::Sqlite(handle)) => handle.interrupt(),
            Some(CancelInner::Postgres(token, connector)) => match connector {
                Some(connector) => {
                    let _ = token.cancel_query(connector.clone());
                }
                None => {
                    let _ = token.cancel_query(postgres::NoTls);
                }
            },
            Some(CancelInner::Mysql(opts, id)) => {
                if let Ok(mut conn) = mysql::Conn::new(opts.clone()) {
                    use mysql::prelude::Queryable;
                    let _ = conn.query_drop(format!("KILL QUERY {id}"));
                }
            }
            None => {}
        }
    }
}

/// Connettore TLS PostgreSQL su rustls (stesso schema di `oxi-remote`):
/// `postgres-rustls` non è nell'indice di questo ambiente, il trait di
/// `tokio-postgres` qui è implementato a mano sopra `tokio-rustls`.
#[derive(Clone)]
struct PgTlsConnector {
    config: Arc<rustls::ClientConfig>,
}

/// Stream già in TLS: delega lettura/scrittura a `tokio-rustls` e
/// dichiara il trait di `tokio-postgres` (niente channel binding:
/// `ChannelBinding::none()` è il default onesto senza `tls-server-end-point`).
struct PgTlsStream<S>(tokio_rustls::client::TlsStream<S>);

impl<S> postgres::tls::TlsStream for PgTlsStream<S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    fn channel_binding(&self) -> postgres::tls::ChannelBinding {
        postgres::tls::ChannelBinding::none()
    }
}

impl<S> tokio::io::AsyncRead for PgTlsStream<S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().0).poll_read(cx, buf)
    }
}

impl<S> tokio::io::AsyncWrite for PgTlsStream<S>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.get_mut().0).poll_write(cx, buf)
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().0).poll_flush(cx)
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
    }
}

struct PgTlsConnect {
    connector: tokio_rustls::TlsConnector,
    domain: rustls::pki_types::ServerName<'static>,
}

impl<S> postgres::tls::TlsConnect<S> for PgTlsConnect
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    type Stream = PgTlsStream<S>;
    type Error = std::io::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Stream, Self::Error>> + Send>,
    >;

    fn connect(self, stream: S) -> Self::Future {
        Box::pin(async move {
            self.connector
                .connect(self.domain, stream)
                .await
                .map(PgTlsStream)
        })
    }
}

impl<S> postgres::tls::MakeTlsConnect<S> for PgTlsConnector
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    type Stream = PgTlsStream<S>;
    type TlsConnect = PgTlsConnect;
    type Error = std::io::Error;

    fn make_tls_connect(&mut self, domain: &str) -> Result<Self::TlsConnect, Self::Error> {
        let domain = rustls::pki_types::ServerName::try_from(domain.to_owned()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "nome host non valido")
        })?;
        Ok(PgTlsConnect {
            connector: tokio_rustls::TlsConnector::from(Arc::clone(&self.config)),
            domain,
        })
    }
}

impl PgTlsConnector {
    // Stesso pattern di oxi-remote/oxi-rest: provider `ring` unico nel
    // workspace (aws-lc-rs vorrebbe un compilatore C e cmake in più).
    #[allow(deprecated)]
    fn new() -> Result<Self, String> {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("TLS PostgreSQL: {error}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
        Ok(Self {
            config: Arc::new(config),
        })
    }
}

enum Inner {
    Sqlite(rusqlite::Connection),
    Postgres(Box<postgres::Client>),
    Mysql(Box<mysql::Conn>),
}

pub struct Db {
    inner: Inner,
    pub kind: Kind,
}

const TIMEOUT: Duration = Duration::from_secs(15);

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Il messaggio vero del server (il `Display` di `postgres::Error` dice
/// solo «db error»).
fn pg_err(error: postgres::Error) -> String {
    match error.as_db_error() {
        Some(db) => {
            let mut text = format!("{}: {}", db.severity(), db.message());
            if let Some(detail) = db.detail() {
                text.push_str(&format!("\n{detail}"));
            }
            if let Some(hint) = db.hint() {
                text.push_str(&format!("\nSuggerimento: {hint}"));
            }
            text
        }
        None => {
            use std::error::Error;
            match error.source() {
                Some(source) => format!("{error}: {source}"),
                None => error.to_string(),
            }
        }
    }
}

/// Opzioni TLS MySQL da `ConnInfo`: `None` solo in `Disable` (in chiaro);
/// `Prefer`/`Require` danno `Some` (il crate rifiuta i server senza
/// `CLIENT_SSL`). Certificato client: o entrambi i campi o nessuno.
pub(crate) fn mysql_ssl_opts(info: &ConnInfo) -> Result<Option<mysql::SslOpts>, String> {
    if info.sslmode == SslMode::Disable {
        return Ok(None);
    }
    let path = |value: &str| {
        let value = value.trim();
        (!value.is_empty()).then(|| std::path::PathBuf::from(value))
    };
    let cert = path(&info.ssl_client_cert);
    let key = path(&info.ssl_client_key);
    let identity = match (cert, key) {
        (Some(cert), Some(key)) => Some(mysql::ClientIdentity::new(cert, key)),
        (None, None) => None,
        _ => {
            return Err("MySQL: certificato client e chiave privata vanno indicati insieme".into());
        }
    };
    Ok(Some(
        mysql::SslOpts::default()
            .with_root_cert_path(path(&info.ssl_root_cert))
            .with_client_identity(identity),
    ))
}

impl Db {
    pub fn open(info: &ConnInfo, password: &str) -> Result<(Self, Cancel), String> {
        let cancel = Cancel::default();
        let inner = match info.kind {
            Kind::Sqlite => {
                let path = info.sqlite_path.trim();
                if path.is_empty() {
                    return Err("Indica il file del database SQLite".into());
                }
                let conn = rusqlite::Connection::open(path).map_err(err)?;
                conn.busy_timeout(Duration::from_secs(5)).map_err(err)?;
                *cancel.0.lock().expect("cancel") =
                    Some(CancelInner::Sqlite(conn.get_interrupt_handle()));
                Inner::Sqlite(conn)
            }
            Kind::Postgres => {
                let mut config = postgres::Config::new();
                config
                    .host(&info.host)
                    .port(if info.port == 0 { 5432 } else { info.port })
                    .user(&info.username)
                    .password(password)
                    .dbname(if info.database.is_empty() {
                        &info.username
                    } else {
                        &info.database
                    })
                    .connect_timeout(TIMEOUT)
                    .ssl_mode(match info.sslmode {
                        SslMode::Disable => postgres::config::SslMode::Disable,
                        SslMode::Prefer => postgres::config::SslMode::Prefer,
                        SslMode::Require => postgres::config::SslMode::Require,
                    })
                    .application_name("OxiPad");
                let (client, connector) = match info.sslmode {
                    SslMode::Disable => (config.connect(postgres::NoTls).map_err(pg_err)?, None),
                    _ => {
                        let connector = PgTlsConnector::new()?;
                        let client = config.connect(connector.clone()).map_err(pg_err)?;
                        (client, Some(connector))
                    }
                };
                *cancel.0.lock().expect("cancel") =
                    Some(CancelInner::Postgres(client.cancel_token(), connector));
                Inner::Postgres(Box::new(client))
            }
            Kind::Mysql => {
                // `ssl_opts(Some(_))` = TLS obbligatorio nel crate: il
                // `Prefer` ripiega in chiaro solo se il tentativo TLS
                // fallisce (server senza SSL o certificato non fidato);
                // con `Require` l'errore resta quello del tentativo TLS.
                let make_opts = |ssl: Option<mysql::SslOpts>| {
                    mysql::Opts::from(
                        mysql::OptsBuilder::new()
                            .ip_or_hostname(Some(info.host.clone()))
                            .tcp_port(if info.port == 0 { 3306 } else { info.port })
                            .user(Some(info.username.clone()))
                            .pass(Some(password.to_string()))
                            .db_name((!info.database.is_empty()).then(|| info.database.clone()))
                            .tcp_connect_timeout(Some(TIMEOUT))
                            .ssl_opts(ssl),
                    )
                };
                let tls_opts = mysql_ssl_opts(info)?;
                let (opts, conn) = match info.sslmode {
                    SslMode::Disable => {
                        let opts = make_opts(None);
                        let conn = mysql::Conn::new(opts.clone()).map_err(err)?;
                        (opts, conn)
                    }
                    SslMode::Require => {
                        let opts = make_opts(tls_opts);
                        let conn = mysql::Conn::new(opts.clone()).map_err(err)?;
                        (opts, conn)
                    }
                    SslMode::Prefer => {
                        let opts = make_opts(tls_opts);
                        match mysql::Conn::new(opts.clone()) {
                            Ok(conn) => (opts, conn),
                            Err(tls_error) => {
                                // Ripiega in chiaro solo se il server dichiara
                                // di non supportare TLS; mai dopo un errore di
                                // certificato/handshake (MITM).
                                let unsupported = tls_error
                                    .to_string()
                                    .to_lowercase()
                                    .contains("does not have this capability");
                                if !unsupported {
                                    return Err(err(tls_error));
                                }
                                let opts = make_opts(None);
                                let conn = mysql::Conn::new(opts.clone()).map_err(err)?;
                                (opts, conn)
                            }
                        }
                    }
                };
                *cancel.0.lock().expect("cancel") =
                    Some(CancelInner::Mysql(opts, conn.connection_id()));
                Inner::Mysql(Box::new(conn))
            }
        };
        Ok((
            Self {
                inner,
                kind: info.kind,
            },
            cancel,
        ))
    }

    /// Tabelle e viste: `(nome, "table" | "view")`.
    pub fn tables(&mut self) -> Result<Vec<(String, String)>, String> {
        let sql = match self.kind {
            Kind::Sqlite => {
                "SELECT name, type FROM sqlite_master WHERE type IN ('table','view') \
                 AND name NOT LIKE 'sqlite_%' ORDER BY name"
            }
            Kind::Postgres => {
                "SELECT table_name, CASE table_type WHEN 'BASE TABLE' THEN 'table' ELSE 'view' END \
                 FROM information_schema.tables \
                 WHERE table_schema NOT IN ('pg_catalog','information_schema') ORDER BY table_name"
            }
            Kind::Mysql => {
                "SELECT table_name, CASE table_type WHEN 'BASE TABLE' THEN 'table' ELSE 'view' END \
                 FROM information_schema.tables WHERE table_schema = DATABASE() ORDER BY table_name"
            }
        };
        let result = self.run(sql, 0, 0)?;
        Ok(result
            .rows
            .into_iter()
            .map(|row| {
                let mut row = row.into_iter().map(Option::unwrap_or_default);
                (
                    row.next().unwrap_or_default(),
                    row.next().unwrap_or_default(),
                )
            })
            .collect())
    }

    /// Colonne di una tabella: `(nome, tipo)`.
    pub fn columns(&mut self, table: &str) -> Result<Vec<(String, String)>, String> {
        let (sql, name, kind) = match self.kind {
            Kind::Sqlite => (
                format!("PRAGMA table_info({})", quote_ident(table, self.kind)),
                1,
                2,
            ),
            Kind::Postgres => (
                format!(
                    "SELECT column_name, data_type FROM information_schema.columns \
                     WHERE table_name = {} ORDER BY ordinal_position",
                    literal(table, self.kind)
                ),
                0,
                1,
            ),
            Kind::Mysql => (format!("DESCRIBE {}", quote_ident(table, self.kind)), 0, 1),
        };
        let result = self.run(&sql, 0, 0)?;
        Ok(result
            .rows
            .into_iter()
            .map(|row| {
                (
                    row.get(name).cloned().flatten().unwrap_or_default(),
                    row.get(kind).cloned().flatten().unwrap_or_default(),
                )
            })
            .collect())
    }

    /// Colonne di tutte le tabelle e viste in una sola query:
    /// `tabella → [(nome, tipo)]`, nell'ordine delle colonne. Lo schema
    /// faceva una query per tabella (fino a 500 round-trip in fila su un
    /// server remoto). I tipi sono gli stessi di [`Self::columns`].
    pub fn all_columns(
        &mut self,
    ) -> Result<std::collections::HashMap<String, Vec<(String, String)>>, String> {
        let sql = match self.kind {
            Kind::Sqlite => {
                "SELECT m.name, p.name, p.type FROM sqlite_master AS m \
                 JOIN pragma_table_info(m.name) AS p \
                 WHERE m.type IN ('table','view') AND m.name NOT LIKE 'sqlite_%' \
                 ORDER BY m.name, p.cid"
            }
            Kind::Postgres => {
                "SELECT table_name, column_name, data_type FROM information_schema.columns \
                 WHERE table_schema NOT IN ('pg_catalog','information_schema') \
                 ORDER BY table_name, ordinal_position"
            }
            Kind::Mysql => {
                "SELECT table_name, column_name, column_type FROM information_schema.columns \
                 WHERE table_schema = DATABASE() ORDER BY table_name, ordinal_position"
            }
        };
        let result = self.run(sql, 0, 0)?;
        let mut columns: std::collections::HashMap<String, Vec<(String, String)>> =
            std::collections::HashMap::new();
        for row in result.rows {
            let mut row = row.into_iter().map(Option::unwrap_or_default);
            let (table, name, kind) = (
                row.next().unwrap_or_default(),
                row.next().unwrap_or_default(),
                row.next().unwrap_or_default(),
            );
            columns.entry(table).or_default().push((name, kind));
        }
        Ok(columns)
    }

    /// Esegue `sql`; con `page_size > 0` una SELECT è paginata sul server.
    pub fn query(
        &mut self,
        sql: &str,
        page_size: usize,
        offset: usize,
    ) -> Result<QueryResult, String> {
        let start = Instant::now();
        let single = single_statement(sql);
        let paginate = page_size > 0 && is_select(sql) && single.is_some();
        let text = match single {
            Some(one) if paginate => wrap_page(one, page_size, offset),
            _ => sql.trim().to_string(),
        };
        let mut result = self.run(&text, 0, 0)?;
        if paginate && result.rows.len() > page_size {
            result.rows.truncate(page_size);
            result.has_more = true;
        }
        result.elapsed = start.elapsed();
        Ok(result)
    }

    fn run(&mut self, sql: &str, _a: usize, _b: usize) -> Result<QueryResult, String> {
        match &mut self.inner {
            Inner::Sqlite(conn) => sqlite_run(conn, sql),
            Inner::Postgres(client) => {
                let mut result = QueryResult::default();
                for message in client.simple_query(sql).map_err(pg_err)? {
                    match message {
                        postgres::SimpleQueryMessage::RowDescription(columns) => {
                            result.headers = columns.iter().map(|c| c.name().to_string()).collect();
                            result.rows.clear();
                        }
                        postgres::SimpleQueryMessage::Row(row) => {
                            if result.headers.is_empty() {
                                result.headers =
                                    row.columns().iter().map(|c| c.name().to_string()).collect();
                            }
                            result.rows.push(
                                (0..row.len())
                                    .map(|i| row.get(i).map(str::to_string))
                                    .collect(),
                            );
                        }
                        postgres::SimpleQueryMessage::CommandComplete(count)
                            if result.headers.is_empty() =>
                        {
                            result.affected = Some(count);
                        }
                        _ => {}
                    }
                }
                Ok(result)
            }
            Inner::Mysql(conn) => {
                use mysql::prelude::Queryable;
                let mut result = QueryResult::default();
                let mut set = conn.query_iter(sql).map_err(err)?;
                let mut first = true;
                while let Some(rows) = set.iter() {
                    let headers: Vec<String> = rows
                        .columns()
                        .as_ref()
                        .iter()
                        .map(|c| c.name_str().into_owned())
                        .collect();
                    let affected = rows.affected_rows();
                    let mut data = Vec::new();
                    for row in rows {
                        let row = row.map_err(err)?;
                        data.push(row.unwrap().into_iter().map(mysql_text).collect());
                    }
                    if first || !headers.is_empty() {
                        result.headers = headers;
                        result.rows = data;
                        result.affected = result.headers.is_empty().then_some(affected);
                        first = false;
                    }
                }
                Ok(result)
            }
        }
    }

    /// Modifica una cella dei risultati con un UPDATE la cui WHERE usa i
    /// valori **originali** dell'intera riga (come upstream, non serve una
    /// chiave primaria); se tocca un numero di righe diverso da 1 si annulla.
    pub fn update_cell(
        &mut self,
        table: &str,
        headers: &[String],
        original: &[Option<String>],
        column: usize,
        value: Option<&str>,
    ) -> Result<(), String> {
        let kind = self.kind;
        let set = format!(
            "UPDATE {} SET {} = {}",
            quote_ident(table, kind),
            quote_ident(&headers[column], kind),
            value.map_or_else(|| "NULL".to_string(), |v| literal(v, kind))
        );
        let conditions: Vec<String> = headers
            .iter()
            .zip(original)
            .map(|(name, old)| {
                let name = quote_ident(name, kind);
                match old {
                    None => format!("{name} IS NULL"),
                    // Confronto sul testo: il valore è arrivato come testo.
                    Some(old) => match kind {
                        Kind::Postgres => format!("CAST({name} AS TEXT) = {}", literal(old, kind)),
                        Kind::Mysql => format!("CAST({name} AS CHAR) = {}", literal(old, kind)),
                        Kind::Sqlite => format!("CAST({name} AS TEXT) = {}", literal(old, kind)),
                    },
                }
            })
            .collect();
        let sql = format!("{set} WHERE {}", conditions.join(" AND "));
        self.run("BEGIN", 0, 0)?;
        let affected = match self.run(&sql, 0, 0) {
            Ok(result) => result.affected.unwrap_or(0),
            Err(error) => {
                let _ = self.run("ROLLBACK", 0, 0);
                return Err(error);
            }
        };
        if affected != 1 {
            self.run("ROLLBACK", 0, 0)?;
            return Err(format!(
                "L'UPDATE avrebbe modificato {affected} righe (atteso 1); annullato."
            ));
        }
        self.run("COMMIT", 0, 0)?;
        Ok(())
    }
}

fn sqlite_text(value: rusqlite::types::ValueRef<'_>) -> Option<String> {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Null => None,
        ValueRef::Integer(n) => Some(n.to_string()),
        ValueRef::Real(n) => Some(if n.fract() == 0.0 && n.abs() < 1e15 {
            format!("{n:.1}")
        } else {
            n.to_string()
        }),
        ValueRef::Text(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => Some(format!("<BLOB {} byte>", bytes.len())),
    }
}

fn sqlite_run(conn: &rusqlite::Connection, sql: &str) -> Result<QueryResult, String> {
    // Più istruzioni: si eseguono tutte, si mostra il risultato dell'ultima.
    let mut result = QueryResult::default();
    let mut rest = sql.trim();
    while !rest.is_empty() {
        let end = statement_end(rest);
        let (one, tail) = rest.split_at(end);
        rest = tail.trim_start_matches(';').trim();
        if one.trim().is_empty() {
            continue;
        }
        result = sqlite_one(conn, one)?;
    }
    Ok(result)
}

fn sqlite_one(conn: &rusqlite::Connection, sql: &str) -> Result<QueryResult, String> {
    let mut statement = conn.prepare(sql).map_err(err)?;
    let headers: Vec<String> = statement.column_names().map(str::to_string).collect();
    if headers.is_empty() {
        let affected = statement.execute([]).map_err(err)?;
        return Ok(QueryResult {
            affected: Some(affected as u64),
            ..QueryResult::default()
        });
    }
    let count = headers.len();
    let mut rows = statement.query([]).map_err(err)?;
    let mut data = Vec::new();
    while let Some(row) = rows.next().map_err(err)? {
        data.push(
            (0..count)
                .map(|i| row.get_ref(i).map(sqlite_text).unwrap_or(None))
                .collect(),
        );
    }
    Ok(QueryResult {
        headers,
        rows: data,
        ..QueryResult::default()
    })
}

/// L'istruzione, se il testo ne contiene una sola (più commenti e `;`).
pub fn single_statement(sql: &str) -> Option<&str> {
    let end = statement_end(sql);
    let rest = sql[end..].trim_start_matches(';');
    let only_comments = rest
        .lines()
        .all(|line| line.trim().is_empty() || line.trim().starts_with("--"));
    only_comments.then(|| sql[..end].trim())
}

/// Fine della prima istruzione (il `;` fuori da stringhe e commenti).
fn statement_end(sql: &str) -> usize {
    let bytes = sql.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None => match b {
                b'\'' | b'"' | b'`' => quote = Some(b),
                b'-' if bytes.get(i + 1) == Some(&b'-') => {
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                b';' => return i,
                _ => {}
            },
        }
        i += 1;
    }
    bytes.len()
}

fn mysql_text(value: mysql::Value) -> Option<String> {
    use mysql::Value;
    Some(match value {
        Value::NULL => return None,
        Value::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Value::Int(n) => n.to_string(),
        Value::UInt(n) => n.to_string(),
        Value::Float(n) => n.to_string(),
        Value::Double(n) => n.to_string(),
        Value::Date(y, m, d, h, mi, s, us) => {
            if (h, mi, s, us) == (0, 0, 0, 0) {
                format!("{y:04}-{m:02}-{d:02}")
            } else if us == 0 {
                format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}")
            } else {
                format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}.{us:06}")
            }
        }
        Value::Time(negative, days, h, m, s, us) => {
            let sign = if negative { "-" } else { "" };
            let hours = u32::from(h) + days * 24;
            if us == 0 {
                format!("{sign}{hours:02}:{m:02}:{s:02}")
            } else {
                format!("{sign}{hours:02}:{m:02}:{s:02}.{us:06}")
            }
        }
    })
}

/// Identificatore quotato per il dialetto (come `_quote_ident`).
pub fn quote_ident(name: &str, kind: Kind) -> String {
    match kind {
        Kind::Mysql => format!("`{}`", name.replace('`', "``")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

/// Stringa SQL letterale con gli apici raddoppiati (e `\` per MySQL).
pub fn literal(value: &str, kind: Kind) -> String {
    let escaped = value.replace('\'', "''");
    match kind {
        Kind::Mysql => format!("'{}'", escaped.replace('\\', "\\\\")),
        // `E'...'` rende sicuro il letterale anche con
        // `standard_conforming_strings=off`: i backslash vanno raddoppiati.
        Kind::Postgres => format!("E'{}'", escaped.replace('\\', "\\\\")),
        _ => format!("'{escaped}'"),
    }
}

pub fn is_select(sql: &str) -> bool {
    sql.trim_start()
        .get(..6)
        .is_some_and(|head| head.eq_ignore_ascii_case("select"))
}

/// SELECT paginata sul server (come `_wrap_page`): una riga in più dice se
/// ce ne sono altre.
pub fn wrap_page(sql: &str, page_size: usize, offset: usize) -> String {
    let inner = sql.trim().trim_end_matches([';', ' ', '\t', '\n', '\r']);
    // A capo prima della parentesi: un commento `--` finale non la mangia.
    format!(
        "SELECT * FROM (\n{inner}\n) AS _npq_ LIMIT {} OFFSET {offset}",
        page_size + 1
    )
}

/// Tabella modificabile se la query è una SELECT semplice da una tabella
/// sola (come `_detect_editable_table`).
pub fn editable_table(sql: &str) -> Option<String> {
    let s = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    let low = s.to_lowercase();
    if !low.starts_with("select") {
        return None;
    }
    for keyword in [
        " join ",
        " group by ",
        " union ",
        " distinct ",
        "count(",
        "sum(",
        "avg(",
        "min(",
        "max(",
    ] {
        if low.contains(keyword) {
            return None;
        }
    }
    let at = low.find(" from ")? + 6;
    let rest = s[at..].trim_start();
    let (table, tail) = match rest.chars().next()? {
        q @ ('"' | '`') => {
            let end = rest[1..].find(q)? + 1;
            (rest[1..end].to_string(), &rest[end + 1..])
        }
        _ => {
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            (rest[..end].to_string(), &rest[end..])
        }
    };
    if table.is_empty() || tail.trim_start().starts_with(',') {
        return None;
    }
    Some(table)
}

/// Parole per il completamento: parole chiave SQL, tabelle e colonne.
pub const KEYWORDS: [&str; 40] = [
    "SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "NULL", "IS", "IN", "LIKE", "BETWEEN", "ORDER",
    "BY", "GROUP", "HAVING", "LIMIT", "OFFSET", "INSERT", "INTO", "VALUES", "UPDATE", "SET",
    "DELETE", "CREATE", "TABLE", "VIEW", "INDEX", "DROP", "ALTER", "JOIN", "LEFT", "INNER", "ON",
    "AS", "DISTINCT", "COUNT", "SUM", "AVG", "CASE", "WHEN",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sqlite() -> (Db, Cancel) {
        let dir = std::env::temp_dir().join(format!("oxi-db-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!(
            "t{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let info = ConnInfo {
            name: "prova".into(),
            kind: Kind::Sqlite,
            sqlite_path: path.display().to_string(),
            ..ConnInfo::default()
        };
        Db::open(&info, "").unwrap()
    }

    #[test]
    fn sqlite_schema_query_paging_and_update() {
        let (mut db, _) = sqlite();
        let created = db
            .query(
                "CREATE TABLE persone (id INTEGER, nome TEXT, voto REAL); \
                 INSERT INTO persone VALUES (1,'Anna',28.5),(2,'Bruno',NULL),(3,'Carla',30); \
                 CREATE VIEW brave AS SELECT * FROM persone WHERE voto > 29",
                0,
                0,
            )
            .unwrap();
        assert!(created.headers.is_empty());
        assert_eq!(
            db.tables().unwrap(),
            vec![
                ("brave".to_string(), "view".to_string()),
                ("persone".into(), "table".into())
            ]
        );
        assert_eq!(
            db.columns("persone").unwrap()[2],
            ("voto".into(), "REAL".into())
        );
        // Una query sola per tutto lo schema, stesse colonne di `columns`.
        let all = db.all_columns().unwrap();
        assert_eq!(all["persone"], db.columns("persone").unwrap());
        assert_eq!(all["brave"], db.columns("brave").unwrap());
        assert_eq!(all.len(), 2);
        let page = db
            .query("SELECT * FROM persone ORDER BY id; -- commento", 2, 0)
            .unwrap();
        assert_eq!(page.headers, vec!["id", "nome", "voto"]);
        assert_eq!(page.rows.len(), 2);
        assert!(page.has_more);
        assert_eq!(
            page.rows[1],
            vec![Some("2".into()), Some("Bruno".into()), None],
            "NULL distinto"
        );
        let last = db.query("SELECT * FROM persone ORDER BY id", 2, 2).unwrap();
        assert_eq!(last.rows.len(), 1);
        assert!(!last.has_more);
        assert_eq!(last.rows[0][2].as_deref(), Some("30.0"));
        let headers = page.headers.clone();
        db.update_cell("persone", &headers, &page.rows[1], 2, Some("27"))
            .unwrap();
        let check = db
            .query("SELECT voto FROM persone WHERE id = 2", 0, 0)
            .unwrap();
        assert_eq!(check.rows[0][0].as_deref(), Some("27.0"), "affinità REAL");
        // Due righe uguali: l'UPDATE è ambiguo e viene annullato.
        db.query("INSERT INTO persone VALUES (1,'Anna',28.5)", 0, 0)
            .unwrap();
        let error = db
            .update_cell("persone", &headers, &page.rows[0], 1, Some("X"))
            .unwrap_err();
        assert!(error.contains("2 righe"), "{error}");
        let changed = db
            .query("UPDATE persone SET voto = 0 WHERE id = 1", 0, 0)
            .unwrap();
        assert_eq!(changed.affected, Some(2));
    }

    #[test]
    fn sqlite_cancel_interrupts_a_long_query() {
        let (mut db, cancel) = sqlite();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            cancel.cancel();
        });
        let error = db
            .query(
                "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n) SELECT count(*) FROM n",
                0,
                0,
            )
            .unwrap_err();
        handle.join().unwrap();
        assert!(error.contains("interrupt"), "{error}");
    }

    #[test]
    fn mysql_ssl_opts_follow_mode_and_certs() {
        let mut info = ConnInfo {
            kind: Kind::Mysql,
            ..ConnInfo::default()
        };
        // Disable: mai TLS, anche con CA indicata.
        info.sslmode = SslMode::Disable;
        info.ssl_root_cert = "/tmp/ca.pem".into();
        assert!(mysql_ssl_opts(&info).unwrap().is_none());
        // Prefer/Require: SslOpts con CA; identità solo con coppia completa.
        for mode in [SslMode::Prefer, SslMode::Require] {
            info.sslmode = mode;
            let opts = mysql_ssl_opts(&info).unwrap().expect("TLS attivo");
            assert_eq!(
                opts.root_cert_path(),
                Some(std::path::Path::new("/tmp/ca.pem"))
            );
            assert!(opts.client_identity().is_none());
        }
        info.ssl_client_cert = "/tmp/client.pem".into();
        info.ssl_client_key = "/tmp/client-key.pem".into();
        let opts = mysql_ssl_opts(&info).unwrap().expect("TLS attivo");
        let identity = opts.client_identity().expect("identità client");
        assert_eq!(
            identity.cert_chain_path(),
            std::path::Path::new("/tmp/client.pem")
        );
        assert_eq!(
            identity.priv_key_path(),
            std::path::Path::new("/tmp/client-key.pem")
        );
        // Metà coppia: errore esplicito, non identità ignorata in silenzio.
        info.ssl_client_key.clear();
        assert!(mysql_ssl_opts(&info).is_err());
    }

    #[test]
    fn helpers_like_upstream() {
        assert_eq!(quote_ident("a\"b", Kind::Postgres), "\"a\"\"b\"");
        assert_eq!(quote_ident("t", Kind::Mysql), "`t`");
        assert_eq!(literal("l'a\\", Kind::Mysql), "'l''a\\\\'");
        assert_eq!(
            wrap_page("SELECT 1;\n", 100, 200),
            "SELECT * FROM (\nSELECT 1\n) AS _npq_ LIMIT 101 OFFSET 200"
        );
        assert_eq!(
            editable_table("select * from clienti where x=1").as_deref(),
            Some("clienti")
        );
        assert_eq!(
            editable_table("SELECT a FROM \"Le note\"").as_deref(),
            Some("Le note")
        );
        assert_eq!(editable_table("SELECT * FROM a, b"), None);
        assert_eq!(editable_table("SELECT * FROM a JOIN b ON 1"), None);
        assert_eq!(editable_table("SELECT count(*) FROM a"), None);
        assert_eq!(statement_end("SELECT ';' ; X"), 11);
        assert_eq!(single_statement("SELECT 1; -- nota\n"), Some("SELECT 1"));
        assert_eq!(single_statement("SELECT 1; SELECT 2"), None);
        let (mut db, _) = super::tests::sqlite();
        let r = db.query("select 1 as a -- nota", 100, 0).unwrap();
        assert_eq!(r.rows, vec![vec![Some("1".to_string())]]);
    }
}

/// Prove su server veri: `OXIPAD_DB_TEST=postgresql://utente:pw@host:porta/db`
/// (o `mysql://…`).
#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore = "serve un server: OXIPAD_DB_TEST"]
    fn a_real_server_runs_schema_query_update_and_cancel() {
        let Ok(url) = std::env::var("OXIPAD_DB_TEST") else {
            return;
        };
        let (scheme, rest) = url.split_once("://").unwrap();
        let (auth, place) = rest.split_once('@').unwrap();
        let (user, password) = auth.split_once(':').unwrap();
        let (address, database) = place.split_once('/').unwrap();
        let (host, port) = address.split_once(':').unwrap();
        let info = ConnInfo {
            name: "live".into(),
            kind: if scheme == "mysql" {
                Kind::Mysql
            } else {
                Kind::Postgres
            },
            host: host.into(),
            port: port.parse().unwrap(),
            database: database.into(),
            username: user.into(),
            ..ConnInfo::default()
        };
        let (mut db, cancel) = Db::open(&info, password).unwrap();
        let _ = db.query("DROP TABLE IF EXISTS oxi_prova", 0, 0);
        db.query(
            "CREATE TABLE oxi_prova (id INTEGER, nome VARCHAR(20), quando DATE)",
            0,
            0,
        )
        .unwrap();
        let inserted = db
            .query(
                "INSERT INTO oxi_prova VALUES (1,'Anna','2026-12-13'),(2,NULL,NULL)",
                0,
                0,
            )
            .unwrap();
        assert_eq!(inserted.affected, Some(2));
        assert!(
            db.tables()
                .unwrap()
                .iter()
                .any(|(n, k)| n == "oxi_prova" && k == "table")
        );
        let columns = db.columns("oxi_prova").unwrap();
        assert_eq!(columns.len(), 3);
        let page = db
            .query("SELECT * FROM oxi_prova ORDER BY id", 1, 0)
            .unwrap();
        assert!(page.has_more);
        assert_eq!(
            page.rows[0],
            vec![
                Some("1".into()),
                Some("Anna".into()),
                Some("2026-12-13".into())
            ]
        );
        let all = db
            .query("SELECT * FROM oxi_prova ORDER BY id", 0, 0)
            .unwrap();
        assert_eq!(all.rows[1], vec![Some("2".into()), None, None]);
        db.update_cell("oxi_prova", &all.headers, &all.rows[1], 1, Some("Bruno"))
            .unwrap();
        let check = db
            .query("SELECT nome FROM oxi_prova WHERE id = 2", 0, 0)
            .unwrap();
        assert_eq!(check.rows[0][0].as_deref(), Some("Bruno"));
        // Annulla una query lunga.
        let sleeper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            cancel.cancel();
        });
        let slow = if info.kind == Kind::Mysql {
            "SELECT SLEEP(10)"
        } else {
            "SELECT pg_sleep(10)"
        };
        let started = Instant::now();
        let error = db.query(slow, 0, 0).unwrap_err();
        sleeper.join().unwrap();
        assert!(
            error.to_lowercase().contains("cancel") || error.contains("interrupt"),
            "{error}"
        );
        let wrong = db.query("SELEC 1", 0, 0).unwrap_err();
        assert!(wrong.contains("syntax"), "{wrong}");
        assert!(started.elapsed() < Duration::from_secs(5), "annullata");
        db.query("DROP TABLE oxi_prova", 0, 0).unwrap();
    }
}
