//! Ed25519 signatures for OxiPad release assets.
//!
//! The public key is committed in `assets/keys/update-ed25519.pub` and
//! embedded at compile time. The private key stays outside the repository;
//! `oxipad-release-sign` signs published binaries with it.

use std::io::Read;
use std::path::Path;

use ring::signature::{self, Ed25519KeyPair, UnparsedPublicKey};
use sha2::{Digest, Sha256};

/// Domain separator: signatures cannot be reused for plugins or catalogs.
pub const DOMAIN: &[u8] = b"oxipad-update-v1\0";

/// Official update public key (32-byte Ed25519, hexadecimal).
pub const PUBLIC_KEY_HEX: &str = include_str!("../../../assets/keys/update-ed25519.pub");

pub fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        out.push((high * 16 + low) as u8);
    }
    Some(out)
}

pub fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Message signed for one release asset: domain, tag, asset file name and
/// lowercase SHA-256 hex digest, separated by NUL bytes.
pub fn signed_message(tag: &str, asset_name: &str, sha256_hex: &str) -> Vec<u8> {
    let mut message =
        Vec::with_capacity(DOMAIN.len() + tag.len() + asset_name.len() + sha256_hex.len() + 2);
    message.extend_from_slice(DOMAIN);
    message.extend_from_slice(tag.as_bytes());
    message.push(0);
    message.extend_from_slice(asset_name.as_bytes());
    message.push(0);
    message.extend_from_slice(sha256_hex.as_bytes());
    message
}

#[derive(Debug, Clone)]
pub struct Verifier {
    key: [u8; 32],
}

impl Verifier {
    pub fn from_bytes(key: &[u8]) -> Result<Self, String> {
        let key: [u8; 32] = key
            .try_into()
            .map_err(|_| format!("chiave Ed25519 di {} byte (attesi 32)", key.len()))?;
        Ok(Self { key })
    }

    pub fn from_hex(hex: &str) -> Result<Self, String> {
        let bytes =
            decode_hex(hex).ok_or_else(|| "chiave pubblica esadecimale non valida".to_string())?;
        Self::from_bytes(&bytes)
    }

    /// Key committed in the repository and embedded in every build.
    pub fn official() -> Result<Self, String> {
        Self::from_hex(PUBLIC_KEY_HEX.trim())
    }

    pub fn public_key(&self) -> &[u8; 32] {
        &self.key
    }

    pub fn verify(
        &self,
        tag: &str,
        asset_name: &str,
        sha256_hex: &str,
        signature: &[u8],
    ) -> Result<(), String> {
        if signature.len() != 64 {
            return Err("firma Ed25519 di 64 byte attesa".to_string());
        }
        let message = signed_message(tag, asset_name, sha256_hex);
        UnparsedPublicKey::new(&signature::ED25519, &self.key)
            .verify(&message, signature)
            .map_err(|_| "firma Ed25519 non valida".to_string())
    }

    pub fn verify_hex(
        &self,
        tag: &str,
        asset_name: &str,
        sha256_hex: &str,
        signature_hex: &str,
    ) -> Result<(), String> {
        let bytes = decode_hex(signature_hex)
            .ok_or_else(|| "firma Ed25519 esadecimale non valida".to_string())?;
        self.verify(tag, asset_name, sha256_hex, &bytes)
    }
}

pub fn load_keypair(pkcs8: &[u8]) -> Result<Ed25519KeyPair, String> {
    Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| "chiave Ed25519 PKCS#8 non valida".to_string())
}

pub fn sign_update(
    keypair: &Ed25519KeyPair,
    tag: &str,
    asset_name: &str,
    sha256_hex: &str,
) -> String {
    let message = signed_message(tag, asset_name, sha256_hex);
    encode_hex(keypair.sign(&message).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::KeyPair;

    fn test_keypair() -> (Verifier, Ed25519KeyPair) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let keypair = load_keypair(pkcs8.as_ref()).unwrap();
        let public = encode_hex(keypair.public_key().as_ref());
        (Verifier::from_hex(&public).unwrap(), keypair)
    }

    #[test]
    fn official_key_is_a_valid_ed25519_key() {
        let verifier = Verifier::official().expect("chiave pubblica ufficiale valida");
        assert_eq!(verifier.public_key().len(), 32);
        assert_ne!(verifier.public_key(), &[0u8; 32]);
        assert_eq!(decode_hex(PUBLIC_KEY_HEX.trim()).unwrap().len(), 32);
    }

    #[test]
    fn signature_binds_tag_asset_name_and_hash() {
        let (verifier, keypair) = test_keypair();
        let hash = "a".repeat(64);
        let signature = sign_update(&keypair, "v1.2.3", "oxipad-v1.2.3-linux-x86_64", &hash);
        verifier
            .verify_hex("v1.2.3", "oxipad-v1.2.3-linux-x86_64", &hash, &signature)
            .unwrap();

        let other_hash = "b".repeat(64);
        for (tag, name, candidate_hash) in [
            ("v1.2.4", "oxipad-v1.2.3-linux-x86_64", hash.as_str()),
            ("v1.2.3", "oxipad-v1.2.3-windows-x86_64.exe", hash.as_str()),
            ("v1.2.3", "oxipad-v1.2.3-linux-x86_64", other_hash.as_str()),
        ] {
            assert!(
                verifier
                    .verify_hex(tag, name, candidate_hash, &signature)
                    .is_err()
            );
        }
        let mut tampered = decode_hex(&signature).unwrap();
        tampered[0] ^= 0xff;
        assert!(
            verifier
                .verify("v1.2.3", "oxipad-v1.2.3-linux-x86_64", &hash, &tampered)
                .is_err()
        );
        assert!(decode_hex("zz").is_none());
        assert!(Verifier::from_hex("00").is_err());
        assert!(
            verifier
                .verify("v1.2.3", "asset", &hash, &[0u8; 63])
                .is_err()
        );
    }
}
