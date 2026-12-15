//! Plugin di OxiPad (D-02/D-05, ADR-0008).
//!
//! Un plugin esterno è una directory con:
//!
//! ```text
//! plugin.toml   manifest (schema, id, capability, comandi)
//! plugin.wasm   componente WASM
//! plugin.sig    firma Ed25519 (hex o base64) del maintainer
//! ```
//!
//! La firma copre `DOMAIN || manifest.toml || plugin.wasm`. Il runtime usa
//! `wasmi` (interprete puro Rust) con memoria e fuel limitati. Le capability
//! dichiarate sono le sole visibili al plugin. In ABI 1 rete, filesystem e
//! processi non hanno import host: un modulo che li importa non si istanzia.
//! In ABI 2 (`api = 2` nel manifest, `oxipad_abi() -> 2`) sono collegati
//! anche gli import seguenti, gated da capability e da `HostLimits`;
//! per `api = 1` restano non collegati e l'istanziazione fallisce.
//!
//! ABI:
//!
//! - `oxipad_abi() -> i32` deve restituire la versione dichiarata
//!   nel manifest (1 o 2);
//! - `oxipad_alloc(len: i32) -> i32` restituisce un offset in memoria;
//! - `oxipad_call(ptr: i32, len: i32) -> i64` riceve il JSON
//!   `{"command": "...", "args": ...}` e restituisce `(ptr << 32) | len` di un
//!   JSON.
//!
//! Il plugin può importare `oxipad.log(ptr, len)` e
//! `oxipad.has_capability(ptr, len) -> i32`. Con `api = 2` può inoltre
//! importare `fs_read`/`fs_write` (capability `fs`, confinati in
//! `HostLimits::sandbox_root`), `http_get` (capability `net` e
//! `HostLimits::allow_network`) e `spawn` (capability `process`), tutti
//! con firma `(ptr, len) -> i64` e risposte JSON
//! `{"ok":true,"result":...}` / `{"ok":false,"error":"..."}` allocate
//! dall'host tramite `oxipad_alloc`.

#![forbid(unsafe_code)]

pub mod builtin;
pub mod catalog;
pub mod languagetool;
pub mod manifest;
pub mod runtime;
pub mod signature;

pub use builtin::{
    AiPlugin, BuiltinPlugin, BuiltinRegistry, ComparePlugin, DatabasePlugin, EncryptPlugin,
    FormatterPlugin, FtpPlugin, GitPlugin, HexPlugin, LanguageToolPlugin, RestPlugin,
    RichTextPlugin, SearchPlugin, SpreadsheetPlugin, TextToolsPlugin, WebSearchPlugin,
};
pub use manifest::{
    API_VERSION, API_VERSION_2, API_VERSION_3, Capability, Manifest, PanelWidget, PluginCommand,
    PluginPanel, SCHEMA_VERSION,
};
pub use runtime::{HostLimits, PluginCall, PluginRuntime};
pub use signature::{PluginBundle, Verifier};

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    Io(String),
    Manifest(String),
    Signature(String),
    Runtime(String),
    Protocol(String),
    /// Catalogo: download, integrità o contenuto dell'indice.
    Catalog(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "plugin I/O: {error}"),
            Self::Manifest(error) => write!(f, "plugin manifest: {error}"),
            Self::Signature(error) => write!(f, "plugin signature: {error}"),
            Self::Runtime(error) => write!(f, "plugin runtime: {error}"),
            Self::Protocol(error) => write!(f, "plugin protocol: {error}"),
            Self::Catalog(error) => write!(f, "plugin catalog: {error}"),
        }
    }
}

impl std::error::Error for PluginError {}

impl From<std::io::Error> for PluginError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<wasmi::Error> for PluginError {
    fn from(error: wasmi::Error) -> Self {
        Self::Runtime(error.to_string())
    }
}

impl From<serde_json::Error> for PluginError {
    fn from(error: serde_json::Error) -> Self {
        Self::Protocol(error.to_string())
    }
}
