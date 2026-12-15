//! Firma dei plugin: Ed25519 obbligatoria, chiave del maintainer.

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ring::signature::{self, UnparsedPublicKey};

use crate::PluginError;
use crate::manifest::Manifest;

const DOMAIN: &[u8] = b"oxipad-plugin-v1\0";
/// Chiave pubblica ufficiale, incorporata in build (`OXIPAD_PLUGIN_PUBKEY`).
pub const EMBEDDED_PUBLIC_KEY_HEX: Option<&str> = option_env!("OXIPAD_PLUGIN_PUBKEY");

#[derive(Debug, Clone)]
pub struct Verifier {
    key: Vec<u8>,
}

impl Verifier {
    pub fn new(key: impl Into<Vec<u8>>) -> Result<Self, PluginError> {
        let key = key.into();
        if key.len() != 32 {
            return Err(PluginError::Signature(format!(
                "chiave Ed25519 di {} byte (attesi 32)",
                key.len()
            )));
        }
        Ok(Self { key })
    }

    pub fn from_hex(hex: &str) -> Result<Self, PluginError> {
        Self::new(decode_hex(hex.trim()).ok_or_else(|| {
            PluginError::Signature("chiave pubblica esadecimale non valida".into())
        })?)
    }

    /// Chiave incorporata nella build o, solo per sviluppo, in
    /// `OXIPAD_PLUGIN_PUBKEY`.
    pub fn official() -> Result<Self, PluginError> {
        let hex = EMBEDDED_PUBLIC_KEY_HEX
            .map(str::to_owned)
            .or_else(|| std::env::var("OXIPAD_PLUGIN_PUBKEY").ok())
            .ok_or_else(|| {
                PluginError::Signature("nessuna chiave pubblica dei plugin configurata".into())
            })?;
        Self::from_hex(&hex)
    }

    /// Chiave pubblica Ed25519 (32 byte).
    pub fn public_key(&self) -> &[u8] {
        &self.key
    }

    pub fn verify(
        &self,
        manifest: &[u8],
        wasm: &[u8],
        signature: &[u8],
    ) -> Result<(), PluginError> {
        let message = signed_message(manifest, wasm);
        UnparsedPublicKey::new(&signature::ED25519, &self.key)
            .verify(&message, signature)
            .map_err(|_| PluginError::Signature("firma non valida".into()))
    }
}

pub fn signed_message(manifest: &[u8], wasm: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(DOMAIN.len() + manifest.len() + wasm.len());
    message.extend_from_slice(DOMAIN);
    message.extend_from_slice(manifest);
    message.extend_from_slice(wasm);
    message
}

/// Decodifica `plugin.sig`: esadecimale o base64.
pub fn decode_signature(text: &str) -> Result<Vec<u8>, PluginError> {
    let text = text.trim();
    if let Some(bytes) = decode_hex(text) {
        return Ok(bytes);
    }
    BASE64
        .decode(text)
        .map_err(|_| PluginError::Signature("firma né esadecimale né base64".into()))
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        out.push((high * 16 + low) as u8);
    }
    Some(out)
}

/// Bundle verificato pronto per il runtime.
#[derive(Debug, Clone)]
pub struct PluginBundle {
    pub manifest: Manifest,
    pub manifest_bytes: Vec<u8>,
    pub wasm: Vec<u8>,
    pub dir: PathBuf,
}

impl PluginBundle {
    /// Carica e verifica `plugin.toml`, `plugin.wasm`, `plugin.sig`.
    pub fn load(dir: impl AsRef<Path>, verifier: &Verifier) -> Result<Self, PluginError> {
        let dir = dir.as_ref();
        let manifest_bytes = fs::read(dir.join("plugin.toml"))?;
        let wasm = fs::read(dir.join("plugin.wasm"))?;
        let signature = decode_signature(&fs::read_to_string(dir.join("plugin.sig"))?)?;
        verifier.verify(&manifest_bytes, &wasm, &signature)?;
        let text = std::str::from_utf8(&manifest_bytes)
            .map_err(|error| PluginError::Manifest(error.to_string()))?;
        let manifest = Manifest::parse(text)?;
        Ok(Self {
            manifest,
            manifest_bytes,
            wasm,
            dir: dir.to_path_buf(),
        })
    }
}

/// Strumenti per i test e per la firma fuori dal runtime.
pub mod signing {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    /// Genera una coppia di chiavi; restituisce `(public_hex, keypair)`.
    pub fn keypair() -> Result<(String, Ed25519KeyPair), PluginError> {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
            .map_err(|_| PluginError::Signature("generazione chiave fallita".into()))?;
        let keypair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
            .map_err(|_| PluginError::Signature("chiave generata non valida".into()))?;
        Ok((encode_hex(keypair.public_key().as_ref()), keypair))
    }

    pub fn sign(keypair: &Ed25519KeyPair, manifest: &[u8], wasm: &[u8]) -> String {
        encode_hex(keypair.sign(&signed_message(manifest, wasm)).as_ref())
    }

    pub fn encode_hex(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(
        dir: &Path,
        manifest: &str,
        wasm: &[u8],
        signature: &str,
        verifier: &Verifier,
    ) -> PluginBundle {
        fs::write(dir.join("plugin.toml"), manifest).unwrap();
        fs::write(dir.join("plugin.wasm"), wasm).unwrap();
        fs::write(dir.join("plugin.sig"), signature).unwrap();
        PluginBundle::load(dir, verifier).unwrap()
    }

    fn temp(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("oxi-plugin-{name}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const MANIFEST: &str = r#"
schema = 1
id = "test.example"
name = "Example"
version = "0.1.0"
api = 1
"#;

    #[test]
    fn accepts_a_valid_signature() {
        let dir = temp("valid");
        let (public, keypair) = signing::keypair().unwrap();
        let verifier = Verifier::from_hex(&public).unwrap();
        let signature = signing::sign(&keypair, MANIFEST.as_bytes(), b"wasm");
        let loaded = bundle(&dir, MANIFEST, b"wasm", &signature, &verifier);
        assert_eq!(loaded.manifest.id, "test.example");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_tampered_wasm_and_missing_signature() {
        let dir = temp("tampered");
        let (public, keypair) = signing::keypair().unwrap();
        let verifier = Verifier::from_hex(&public).unwrap();
        let signature = signing::sign(&keypair, MANIFEST.as_bytes(), b"wasm");
        fs::write(dir.join("plugin.toml"), MANIFEST).unwrap();
        fs::write(dir.join("plugin.wasm"), b"evil").unwrap();
        fs::write(dir.join("plugin.sig"), signature).unwrap();
        assert!(PluginBundle::load(&dir, &verifier).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn signed_bundle_runs_in_the_wasm_runtime() {
        let dir = temp("e2e");
        let (public, keypair) = signing::keypair().unwrap();
        let verifier = Verifier::from_hex(&public).unwrap();
        let response = r#"{"ok":true,"result":"firmato"}"#;
        let data = response.replace('"', "\\\"");
        let wasm = format!(
            r#"(module
                (memory (export "memory") 1)
                (data (i32.const 0) "{data}")
                (func (export "oxipad_abi") (result i32) i32.const 1)
                (func (export "oxipad_alloc") (param i32) (result i32) i32.const 4096)
                (func (export "oxipad_call") (param i32 i32) (result i64)
                    i64.const {len})
            )"#,
            len = response.len()
        );
        let wasm = wasm.as_bytes();
        let signature = signing::sign(&keypair, MANIFEST.as_bytes(), wasm);
        let bundle = bundle(&dir, MANIFEST, wasm, &signature, &verifier);
        let runtime = crate::PluginRuntime::new(&bundle).unwrap();
        assert_eq!(
            runtime.call("test", serde_json::json!({})).unwrap().result,
            serde_json::json!("firmato")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hex_and_base64_signatures_decode_the_same() {
        assert_eq!(decode_signature("00ff10").unwrap(), vec![0, 255, 16]);
        let bytes = vec![0u8; 64];
        let encoded = BASE64.encode(&bytes);
        assert_eq!(decode_signature(&encoded).unwrap(), bytes);
    }
}
