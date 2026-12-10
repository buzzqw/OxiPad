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
//! dichiarate sono le sole visibili al plugin; rete, filesystem e processi non
//! hanno import host: un modulo che li importa non si istanzia.
//!
//! ABI (versione 1):
//!
//! - `oxipad_abi() -> i32` deve restituire `1`;
//! - `oxipad_alloc(len: i32) -> i32` restituisce un offset in memoria;
//! - `oxipad_call(ptr: i32, len: i32) -> i64` riceve il JSON
//!   `{"command": "...", "args": ...}` e restituisce `(ptr << 32) | len` di un
//!   JSON.
//!
//! Il plugin può importare `oxipad.log(ptr, len)` e
//! `oxipad.has_capability(ptr, len) -> i32`.

#![forbid(unsafe_code)]

pub mod builtin;
pub mod manifest;
pub mod runtime;
pub mod signature;

pub use builtin::{
    BuiltinPlugin, BuiltinRegistry, ComparePlugin, EncryptPlugin, FormatterPlugin, GitPlugin,
    HexPlugin, LanguageToolPlugin, RestPlugin, SpreadsheetPlugin, TextToolsPlugin, WebSearchPlugin,
};
pub use manifest::{API_VERSION, Capability, Manifest, PluginCommand, PluginPanel, SCHEMA_VERSION};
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
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "plugin I/O: {error}"),
            Self::Manifest(error) => write!(f, "plugin manifest: {error}"),
            Self::Signature(error) => write!(f, "plugin signature: {error}"),
            Self::Runtime(error) => write!(f, "plugin runtime: {error}"),
            Self::Protocol(error) => write!(f, "plugin protocol: {error}"),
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
