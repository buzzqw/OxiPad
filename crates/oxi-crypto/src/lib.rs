//! Encryption envelopes ported from `plugins/encrypt_plugin.py`.
//!
//! Byte-for-byte compatible with the Python implementation:
//!
//! - `NPQ1:AGCM:` + base64(salt[16] || nonce[12] || AES-256-GCM ciphertext+tag),
//!   AAD `b"NPQ1:AGCM"`, PBKDF2-HMAC-SHA256 with 600 000 iterations;
//! - `NPQ1:C20P:` + base64(salt || nonce || ChaCha20-Poly1305 ciphertext+tag),
//!   AAD `b"NPQ1:C20P"`, same KDF;
//! - `NPQ1:CBC512:` + base64(salt[16] || iv[16] || ciphertext || tag[64]),
//!   AES-256-CBC with PKCS#7 + HMAC-SHA512 (Encrypt-then-MAC, separate
//!   encryption and MAC keys from the same 600 000-iteration PBKDF2);
//! - legacy (pre-NPQ1) blobs: base64(salt || nonce || ciphertext+tag) with no
//!   AAD and 100 000 iterations.
//!
//! - legacy CBC blobs (read only, as upstream): AES-256/AES-128 with
//!   base64(salt[16] || iv[16] || ciphertext), 3DES/DES with
//!   base64(salt[8] || iv[8] || ciphertext), PKCS#7 padding, PBKDF2 with
//!   100 000 iterations; single DES is upstream's `TripleDES(key * 3)`;
//! - XOR and Caesar.

use std::fmt;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce as AesNonce};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::{ChaCha20Poly1305, Nonce as ChaChaNonce};
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac;
use sha2::{Sha256, Sha512};
use zeroize::Zeroizing;

pub const ENVELOPE_PREFIX: &str = "NPQ1";
/// Iterations for the authenticated envelopes.
pub const MODERN_KDF_ITERATIONS: u32 = 600_000;
/// Iterations for the pre-NPQ1 formats.
pub const LEGACY_KDF_ITERATIONS: u32 = 100_000;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// `(salt, nonce, ciphertext+tag)` split from an envelope.
type EnvelopeParts = (Vec<u8>, Vec<u8>, Vec<u8>);

const AAD_AES_GCM: &[u8] = b"NPQ1:AGCM";
const AAD_CHACHA: &[u8] = b"NPQ1:C20P";
const AAD_CBC_HMAC: &[u8] = b"NPQ1:CBC512";
const CBC_HMAC_IV_LEN: usize = 16;
const CBC_HMAC_TAG_LEN: usize = 64;

/// Authenticated algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    AesGcm,
    ChaCha20,
    /// AES-256-CBC (PKCS#7) + HMAC-SHA512, Encrypt-then-MAC with separate
    /// encryption and authentication keys.
    AesCbcHmacSha512,
}

impl Algorithm {
    fn envelope_name(self) -> &'static str {
        match self {
            Algorithm::AesGcm => "AGCM",
            Algorithm::ChaCha20 => "C20P",
            Algorithm::AesCbcHmacSha512 => "CBC512",
        }
    }

    fn aad(self) -> &'static [u8] {
        match self {
            Algorithm::AesGcm => AAD_AES_GCM,
            Algorithm::ChaCha20 => AAD_CHACHA,
            Algorithm::AesCbcHmacSha512 => AAD_CBC_HMAC,
        }
    }
}

/// Why an operation failed.  Messages mirror the Python `ValueError`s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// Not a supported authenticated envelope.
    NotAnEnvelope,
    /// Base64 is not valid.
    InvalidEncoding,
    /// Envelope too short (missing salt, nonce or tag).
    InvalidEnvelope,
    /// The AEAD authentication failed (wrong password or tampered data).
    AuthenticationFailed,
    /// The decrypted bytes are not valid UTF-8.
    InvalidUtf8,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CryptoError::NotAnEnvelope => {
                f.write_str("Not a supported authenticated encryption envelope")
            }
            CryptoError::InvalidEncoding => f.write_str("Invalid encryption envelope encoding"),
            CryptoError::InvalidEnvelope => f.write_str("Invalid encryption envelope"),
            CryptoError::AuthenticationFailed => f.write_str("Invalid key or corrupted data"),
            CryptoError::InvalidUtf8 => f.write_str("Decrypted data is not valid UTF-8"),
        }
    }
}

impl std::error::Error for CryptoError {}

/// PBKDF2-HMAC-SHA256, like `hashlib.pbkdf2_hmac`.
///
/// La chiave derivata vive in [`Zeroizing`]: quando l'ultimo riferimento
/// viene rilasciato la memoria viene azzerata invece di restare in heap.
pub fn derive_key(
    password: &str,
    salt: &[u8],
    key_len: usize,
    iterations: u32,
) -> Zeroizing<Vec<u8>> {
    let mut key = Zeroizing::new(vec![0u8; key_len]);
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut key);
    key
}

fn random_bytes(length: usize) -> Vec<u8> {
    let mut buf = vec![0u8; length];
    // INVARIANT: the OS RNG is available on every supported platform; a
    // failure here would mean the process cannot safely encrypt anyway.
    getrandom::getrandom(&mut buf).expect("OS random source available");
    buf
}

/// A fresh random 256-bit key, base64-encoded, for [`seal`]/[`open`].
pub fn random_key() -> String {
    BASE64.encode(random_bytes(32))
}

/// Encrypt with a stored random key (no KDF: for local files whose key
/// lives in the 0600 secrets file). `OXK1:` + base64(nonce || ciphertext),
/// ChaCha20-Poly1305.
pub fn seal(key: &str, plaintext: &str) -> Result<String, CryptoError> {
    let key = Zeroizing::new(
        BASE64
            .decode(key.trim())
            .map_err(|_| CryptoError::InvalidEncoding)?,
    );
    let nonce = random_bytes(NONCE_LEN);
    let ciphertext = aead_encrypt(Algorithm::ChaCha20, &key, &nonce, plaintext.as_bytes())?;
    let mut blob = nonce;
    blob.extend_from_slice(&ciphertext);
    Ok(format!("OXK1:{}", BASE64.encode(blob)))
}

/// Inverse of [`seal`].
pub fn open(key: &str, envelope: &str) -> Result<String, CryptoError> {
    let key = Zeroizing::new(
        BASE64
            .decode(key.trim())
            .map_err(|_| CryptoError::InvalidEncoding)?,
    );
    let encoded = envelope
        .trim()
        .strip_prefix("OXK1:")
        .ok_or(CryptoError::NotAnEnvelope)?;
    let blob = BASE64
        .decode(encoded)
        .map_err(|_| CryptoError::InvalidEncoding)?;
    if blob.len() < NONCE_LEN + TAG_LEN {
        return Err(CryptoError::InvalidEnvelope);
    }
    let (nonce, ciphertext) = blob.split_at(NONCE_LEN);
    utf8(aead_decrypt(
        Algorithm::ChaCha20,
        &key,
        nonce,
        ciphertext,
        Algorithm::ChaCha20.aad(),
    )?)
}

/// `NPQ1:<algorithm>:` + base64(salt || nonce || ciphertext).
pub fn encode_envelope(
    algorithm: Algorithm,
    salt: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
) -> String {
    let mut blob = Vec::with_capacity(salt.len() + nonce.len() + ciphertext.len());
    blob.extend_from_slice(salt);
    blob.extend_from_slice(nonce);
    blob.extend_from_slice(ciphertext);
    format!(
        "{ENVELOPE_PREFIX}:{}:{}",
        algorithm.envelope_name(),
        BASE64.encode(blob)
    )
}

/// Split an envelope into `(salt, nonce, ciphertext+tag)`.
pub fn decode_envelope(text: &str, algorithm: Algorithm) -> Result<EnvelopeParts, CryptoError> {
    let prefix = format!("{ENVELOPE_PREFIX}:{}:", algorithm.envelope_name());
    let trimmed = text.trim();
    let Some(encoded) = trimmed.strip_prefix(&prefix) else {
        return Err(CryptoError::NotAnEnvelope);
    };
    let blob = BASE64
        .decode(encoded)
        .map_err(|_| CryptoError::InvalidEncoding)?;
    if blob.len() < SALT_LEN + NONCE_LEN + TAG_LEN {
        return Err(CryptoError::InvalidEnvelope);
    }
    Ok((
        blob[..SALT_LEN].to_vec(),
        blob[SALT_LEN..SALT_LEN + NONCE_LEN].to_vec(),
        blob[SALT_LEN + NONCE_LEN..].to_vec(),
    ))
}

fn aead_encrypt(
    algorithm: Algorithm,
    key: &[u8],
    nonce: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let payload = Payload {
        msg: plaintext,
        aad: algorithm.aad(),
    };
    match algorithm {
        Algorithm::AesGcm => Aes256Gcm::new_from_slice(key)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .encrypt(AesNonce::from_slice(nonce), payload),
        Algorithm::ChaCha20 => ChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .encrypt(ChaChaNonce::from_slice(nonce), payload),
        Algorithm::AesCbcHmacSha512 => return Err(CryptoError::NotAnEnvelope),
    }
    .map_err(|_| CryptoError::AuthenticationFailed)
}

fn aead_decrypt(
    algorithm: Algorithm,
    key: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let payload = Payload {
        msg: ciphertext,
        aad,
    };
    match algorithm {
        Algorithm::AesGcm => Aes256Gcm::new_from_slice(key)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt(AesNonce::from_slice(nonce), payload),
        Algorithm::ChaCha20 => ChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt(ChaChaNonce::from_slice(nonce), payload),
        Algorithm::AesCbcHmacSha512 => return Err(CryptoError::NotAnEnvelope),
    }
    .map_err(|_| CryptoError::AuthenticationFailed)
}

fn derive_cbc_hmac_keys(password: &str, salt: &[u8]) -> (Zeroizing<Vec<u8>>, Zeroizing<Vec<u8>>) {
    let key = derive_key(password, salt, 64, MODERN_KDF_ITERATIONS);
    (
        Zeroizing::new(key[..32].to_vec()),
        Zeroizing::new(key[32..].to_vec()),
    )
}

fn cbc_hmac_tag(
    mac_key: &[u8],
    salt: &[u8],
    iv: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut mac =
        <Hmac<Sha512> as Mac>::new_from_slice(mac_key).map_err(|_| CryptoError::InvalidEnvelope)?;
    mac.update(AAD_CBC_HMAC);
    mac.update(salt);
    mac.update(iv);
    mac.update(ciphertext);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn encrypt_cbc_hmac(text: &str, password: &str, salt: &[u8], iv: &[u8]) -> String {
    use cbc::cipher::block_padding::Pkcs7;
    use cbc::cipher::{BlockEncryptMut, KeyIvInit};

    let (enc_key, mac_key) = derive_cbc_hmac_keys(password, salt);
    let ciphertext = cbc::Encryptor::<aes::Aes256>::new_from_slices(&enc_key, iv)
        .expect("valid key and iv lengths")
        .encrypt_padded_vec_mut::<Pkcs7>(text.as_bytes());
    let tag = cbc_hmac_tag(&mac_key, salt, iv, &ciphertext).expect("valid HMAC key");
    let mut blob = Vec::with_capacity(salt.len() + iv.len() + ciphertext.len() + tag.len());
    blob.extend_from_slice(salt);
    blob.extend_from_slice(iv);
    blob.extend_from_slice(&ciphertext);
    blob.extend_from_slice(&tag);
    format!("NPQ1:CBC512:{}", BASE64.encode(blob))
}

fn decrypt_cbc_hmac(envelope: &str, password: &str) -> Result<String, CryptoError> {
    use cbc::cipher::block_padding::Pkcs7;
    use cbc::cipher::{BlockDecryptMut, KeyIvInit};

    let encoded = envelope
        .trim()
        .strip_prefix("NPQ1:CBC512:")
        .ok_or(CryptoError::NotAnEnvelope)?;
    let blob = BASE64
        .decode(encoded)
        .map_err(|_| CryptoError::InvalidEncoding)?;
    if blob.len() < SALT_LEN + CBC_HMAC_IV_LEN + 16 + CBC_HMAC_TAG_LEN {
        return Err(CryptoError::InvalidEnvelope);
    }
    let salt = &blob[..SALT_LEN];
    let iv = &blob[SALT_LEN..SALT_LEN + CBC_HMAC_IV_LEN];
    let rest = &blob[SALT_LEN + CBC_HMAC_IV_LEN..];
    let (ciphertext, tag) = rest.split_at(rest.len() - CBC_HMAC_TAG_LEN);
    if ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
        return Err(CryptoError::InvalidEnvelope);
    }
    let (enc_key, mac_key) = derive_cbc_hmac_keys(password, salt);
    let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(&mac_key)
        .map_err(|_| CryptoError::InvalidEnvelope)?;
    mac.update(AAD_CBC_HMAC);
    mac.update(salt);
    mac.update(iv);
    mac.update(ciphertext);
    mac.verify_slice(tag)
        .map_err(|_| CryptoError::AuthenticationFailed)?;
    let plain = cbc::Decryptor::<aes::Aes256>::new_from_slices(&enc_key, iv)
        .map_err(|_| CryptoError::InvalidEnvelope)?
        .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
        .map_err(|_| CryptoError::AuthenticationFailed)?;
    utf8(plain)
}

fn utf8(bytes: Vec<u8>) -> Result<String, CryptoError> {
    String::from_utf8(bytes).map_err(|_| CryptoError::InvalidUtf8)
}

/// Encrypt with an explicit salt and nonce (deterministic; for tests).
pub fn encrypt_with(
    algorithm: Algorithm,
    text: &str,
    password: &str,
    salt: &[u8],
    nonce: &[u8],
) -> String {
    assert_eq!(salt.len(), SALT_LEN);
    assert_eq!(nonce.len(), NONCE_LEN);
    let key = derive_key(password, salt, 32, MODERN_KDF_ITERATIONS);
    // INVARIANT: key length is 32 and nonce length is 12, checked above.
    let ciphertext =
        aead_encrypt(algorithm, &key, nonce, text.as_bytes()).expect("valid key and nonce");
    encode_envelope(algorithm, salt, nonce, &ciphertext)
}

/// Encrypt into a versioned, authenticated text envelope.
pub fn encrypt(algorithm: Algorithm, text: &str, password: &str) -> String {
    let salt = random_bytes(SALT_LEN);
    if algorithm == Algorithm::AesCbcHmacSha512 {
        let iv = random_bytes(CBC_HMAC_IV_LEN);
        return encrypt_cbc_hmac(text, password, &salt, &iv);
    }
    let nonce = random_bytes(NONCE_LEN);
    encrypt_with(algorithm, text, password, &salt, &nonce)
}

/// Decrypt a current envelope.
pub fn decrypt(
    algorithm: Algorithm,
    envelope: &str,
    password: &str,
) -> Result<String, CryptoError> {
    if algorithm == Algorithm::AesCbcHmacSha512 {
        return decrypt_cbc_hmac(envelope, password);
    }
    let (salt, nonce, ciphertext) = decode_envelope(envelope, algorithm)?;
    let key = derive_key(password, &salt, 32, MODERN_KDF_ITERATIONS);
    utf8(aead_decrypt(
        algorithm,
        &key,
        &nonce,
        &ciphertext,
        algorithm.aad(),
    )?)
}

fn decode_legacy(text: &str) -> Result<EnvelopeParts, CryptoError> {
    let blob = BASE64
        .decode(text.trim())
        .map_err(|_| CryptoError::InvalidEncoding)?;
    if blob.len() < SALT_LEN + NONCE_LEN + TAG_LEN {
        return Err(CryptoError::InvalidEnvelope);
    }
    Ok((
        blob[..SALT_LEN].to_vec(),
        blob[SALT_LEN..SALT_LEN + NONCE_LEN].to_vec(),
        blob[SALT_LEN + NONCE_LEN..].to_vec(),
    ))
}

/// Compatibility reader for the pre-NPQ1 authenticated formats.
pub fn legacy_decrypt(
    algorithm: Algorithm,
    envelope: &str,
    password: &str,
) -> Result<String, CryptoError> {
    let (salt, nonce, ciphertext) = decode_legacy(envelope)?;
    let key = derive_key(password, &salt, 32, LEGACY_KDF_ITERATIONS);
    utf8(aead_decrypt(algorithm, &key, &nonce, &ciphertext, &[])?)
}

/// Unauthenticated legacy CBC formats (decrypt only, like upstream).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyCbc {
    Aes256,
    Aes128,
    TripleDes,
    Des,
}

/// Reader for upstream's `_aes_decrypt` / `_des_decrypt`.  A wrong password
/// almost always breaks the PKCS#7 padding; when it does not, the bytes are
/// rarely UTF-8 — both are reported as [`CryptoError::AuthenticationFailed`]
/// / [`CryptoError::InvalidUtf8`], as in Python.
pub fn legacy_cbc_decrypt(
    format: LegacyCbc,
    envelope: &str,
    password: &str,
) -> Result<String, CryptoError> {
    use cbc::cipher::block_padding::Pkcs7;
    use cbc::cipher::{BlockDecryptMut, KeyIvInit};

    let blob = BASE64
        .decode(envelope.trim())
        .map_err(|_| CryptoError::InvalidEncoding)?;
    let (salt_len, block) = match format {
        LegacyCbc::Aes256 | LegacyCbc::Aes128 => (16, 16),
        LegacyCbc::TripleDes | LegacyCbc::Des => (8, 8),
    };
    let body = blob.len().saturating_sub(salt_len + block);
    if blob.len() < salt_len + block + block || body % block != 0 {
        return Err(CryptoError::InvalidEnvelope);
    }
    let salt = &blob[..salt_len];
    let iv = &blob[salt_len..salt_len + block];
    let ciphertext = &blob[salt_len + block..];
    let key_len = match format {
        LegacyCbc::Aes256 => 32,
        LegacyCbc::TripleDes => 24,
        LegacyCbc::Aes128 => 16,
        LegacyCbc::Des => 8,
    };
    let key = derive_key(password, salt, key_len, LEGACY_KDF_ITERATIONS);
    let wrong = |_| CryptoError::AuthenticationFailed;
    let plain = match format {
        LegacyCbc::Aes256 => cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, iv)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(wrong)?,
        LegacyCbc::Aes128 => cbc::Decryptor::<aes::Aes128>::new_from_slices(&key, iv)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(wrong)?,
        LegacyCbc::TripleDes => cbc::Decryptor::<des::TdesEde3>::new_from_slices(&key, iv)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(wrong)?,
        // `TripleDES(key * 3)` di upstream è DES singolo.
        LegacyCbc::Des => cbc::Decryptor::<des::Des>::new_from_slices(&key, iv)
            .map_err(|_| CryptoError::InvalidEnvelope)?
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(wrong)?,
    };
    utf8(plain)
}

/// Base64 decode with Python's default (lenient) behavior: characters
/// outside the alphabet are discarded.
fn base64_decode_lenient(text: &str) -> Result<Vec<u8>, CryptoError> {
    let filtered: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
        .collect();
    BASE64
        .decode(filtered)
        .map_err(|_| CryptoError::InvalidEncoding)
}

/// XOR decrypt from Base64 (unauthenticated legacy format).
pub fn xor_decrypt(envelope: &str, password: &str) -> Result<String, CryptoError> {
    let raw = base64_decode_lenient(envelope.trim())?;
    let key = password.as_bytes();
    if key.is_empty() {
        // Python raises ZeroDivisionError; an explicit error is friendlier.
        return Err(CryptoError::AuthenticationFailed);
    }
    let out: Vec<u8> = raw
        .iter()
        .enumerate()
        .map(|(i, &b)| b ^ key[i % key.len()])
        .collect();
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Caesar decrypt, with Python's `isupper`/`islower` semantics (Unicode
/// letters are shifted by their code point, exactly like the reference).
pub fn caesar_decrypt(text: &str, shift: i32) -> String {
    text.chars()
        .map(|c| {
            let code = c as i32;
            let shifted = if c.is_uppercase() {
                Some((code - 65 - shift).rem_euclid(26) + 65)
            } else if c.is_lowercase() {
                Some((code - 97 - shift).rem_euclid(26) + 97)
            } else {
                None
            };
            shifted
                .and_then(|v| u32::try_from(v).ok())
                .and_then(char::from_u32)
                .unwrap_or(c)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_modern() {
        for algorithm in [
            Algorithm::AesGcm,
            Algorithm::ChaCha20,
            Algorithm::AesCbcHmacSha512,
        ] {
            for text in ["", "hello", "Città – 日本語 😀", &"x".repeat(10_000)] {
                let envelope = encrypt(algorithm, text, "pässwörd");
                assert!(envelope.starts_with("NPQ1:"));
                assert_eq!(decrypt(algorithm, &envelope, "pässwörd").unwrap(), text);
                assert_eq!(
                    decrypt(algorithm, &envelope, "wrong"),
                    Err(CryptoError::AuthenticationFailed)
                );
            }
        }
    }

    #[test]
    fn cbc_hmac_rejects_tampering_and_wrong_format() {
        let envelope = encrypt(Algorithm::AesCbcHmacSha512, "segreto", "pw");
        assert!(envelope.starts_with("NPQ1:CBC512:"));
        let encoded = envelope.strip_prefix("NPQ1:CBC512:").unwrap();
        let mut blob = BASE64.decode(encoded).unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 1;
        let tampered = format!("NPQ1:CBC512:{}", BASE64.encode(blob));
        assert_eq!(
            decrypt(Algorithm::AesCbcHmacSha512, &tampered, "pw"),
            Err(CryptoError::AuthenticationFailed)
        );
        let mut blob = BASE64.decode(encoded).unwrap();
        blob[SALT_LEN + CBC_HMAC_IV_LEN] ^= 1;
        let tampered = format!("NPQ1:CBC512:{}", BASE64.encode(blob));
        assert_eq!(
            decrypt(Algorithm::AesCbcHmacSha512, &tampered, "pw"),
            Err(CryptoError::AuthenticationFailed)
        );
        assert_eq!(
            decrypt(Algorithm::AesGcm, &envelope, "pw"),
            Err(CryptoError::NotAnEnvelope)
        );
        assert_eq!(
            decrypt(Algorithm::AesCbcHmacSha512, "NPQ1:CBC512:AAAA", "pw"),
            Err(CryptoError::InvalidEnvelope)
        );
    }

    #[test]
    fn aad_binds_the_algorithm() {
        // A C20P envelope must not decrypt as AGCM, even with the right key.
        let envelope = encrypt(Algorithm::ChaCha20, "secret", "pw");
        assert_eq!(
            decrypt(Algorithm::AesGcm, &envelope, "pw"),
            Err(CryptoError::NotAnEnvelope)
        );
    }

    #[test]
    fn rejects_malformed_envelopes() {
        assert_eq!(
            decode_envelope("not an envelope", Algorithm::AesGcm),
            Err(CryptoError::NotAnEnvelope)
        );
        assert_eq!(
            decode_envelope("NPQ1:AGCM:!!!", Algorithm::AesGcm),
            Err(CryptoError::InvalidEncoding)
        );
        assert_eq!(
            decode_envelope("NPQ1:AGCM:AAAA", Algorithm::AesGcm),
            Err(CryptoError::InvalidEnvelope)
        );
    }

    #[test]
    fn legacy_round_trip() {
        for algorithm in [Algorithm::AesGcm, Algorithm::ChaCha20] {
            let salt = [7u8; 16];
            let nonce = [9u8; 12];
            let key = derive_key("pw", &salt, 32, LEGACY_KDF_ITERATIONS);
            let ciphertext = match algorithm {
                Algorithm::AesGcm => Aes256Gcm::new_from_slice(&key)
                    .unwrap()
                    .encrypt(
                        AesNonce::from_slice(&nonce),
                        Payload {
                            msg: b"legacy text",
                            aad: &[],
                        },
                    )
                    .unwrap(),
                Algorithm::ChaCha20 => ChaCha20Poly1305::new_from_slice(&key)
                    .unwrap()
                    .encrypt(
                        ChaChaNonce::from_slice(&nonce),
                        Payload {
                            msg: b"legacy text",
                            aad: &[],
                        },
                    )
                    .unwrap(),
                Algorithm::AesCbcHmacSha512 => unreachable!(),
            };
            let mut blob = salt.to_vec();
            blob.extend_from_slice(&nonce);
            blob.extend_from_slice(&ciphertext);
            let envelope = BASE64.encode(blob);
            assert_eq!(
                legacy_decrypt(algorithm, &envelope, "pw").unwrap(),
                "legacy text"
            );
        }
    }

    #[test]
    fn xor_and_caesar() {
        let raw = b"hello world";
        let key = b"key";
        let xored: Vec<u8> = raw
            .iter()
            .enumerate()
            .map(|(i, &b)| b ^ key[i % key.len()])
            .collect();
        let encoded = BASE64.encode(&xored);
        assert_eq!(xor_decrypt(&encoded, "key").unwrap(), "hello world");
        assert_eq!(caesar_decrypt("Wklv lv d Whvw", 3), "This is a Test");
        assert_eq!(caesar_decrypt("Città", 3), "Zfqqu");
    }

    fn hex(value: &str) -> Vec<u8> {
        value
            .as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn matches_upstream_vectors_from_python_cryptography() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/ui/npq_crypto_vectors.json"))
                .unwrap();
        let password = vectors["password"].as_str().unwrap();
        let plaintext = vectors["plaintext"].as_str().unwrap();
        let salt = hex(vectors["salt_hex"].as_str().unwrap());
        let nonce = hex(vectors["nonce_hex"].as_str().unwrap());
        // Busta moderna: stesso salt/nonce → stesso testo, byte per byte.
        assert_eq!(
            encrypt_with(Algorithm::AesGcm, plaintext, password, &salt, &nonce),
            vectors["aes_gcm"].as_str().unwrap()
        );
        assert_eq!(
            encrypt_with(Algorithm::ChaCha20, plaintext, password, &salt, &nonce),
            vectors["chacha20"].as_str().unwrap()
        );
        for (algorithm, field) in [
            (Algorithm::AesGcm, "aes_gcm"),
            (Algorithm::ChaCha20, "chacha20"),
        ] {
            assert_eq!(
                decrypt(algorithm, vectors[field].as_str().unwrap(), password).unwrap(),
                plaintext
            );
        }
        // Formati legacy pre-NPQ1 (100 000 iterazioni, nessun AAD).
        assert_eq!(
            legacy_decrypt(
                Algorithm::AesGcm,
                vectors["legacy_aes_gcm"].as_str().unwrap(),
                password
            )
            .unwrap(),
            plaintext
        );
        assert_eq!(
            legacy_decrypt(
                Algorithm::ChaCha20,
                vectors["legacy_chacha20"].as_str().unwrap(),
                password
            )
            .unwrap(),
            plaintext
        );
        // Legacy CBC: vettori di `cryptography`, decifrati anche dalle
        // `_aes_decrypt`/`_des_decrypt` di upstream.
        for (format, field) in [
            (LegacyCbc::Aes256, "legacy_aes256_cbc"),
            (LegacyCbc::Aes128, "legacy_aes128_cbc"),
            (LegacyCbc::TripleDes, "legacy_3des_cbc"),
            (LegacyCbc::Des, "legacy_des_cbc"),
        ] {
            let envelope = vectors[field].as_str().unwrap();
            assert_eq!(
                legacy_cbc_decrypt(format, envelope, password).as_deref(),
                Ok(plaintext),
                "{field}"
            );
            assert!(
                legacy_cbc_decrypt(format, envelope, "sbagliata").is_err(),
                "{field}: password sbagliata"
            );
        }
        // Formato sbagliato per il blob: niente panico.
        assert!(
            legacy_cbc_decrypt(
                LegacyCbc::Aes256,
                vectors["legacy_des_cbc"].as_str().unwrap(),
                password
            )
            .is_err()
        );
        assert_eq!(
            legacy_cbc_decrypt(LegacyCbc::Des, "AAAA", password),
            Err(CryptoError::InvalidEnvelope)
        );
    }

    #[test]
    fn derive_key_matches_known_vector() {
        // PBKDF2-HMAC-SHA256("password", "salt", 1, 32)
        let key = derive_key("password", b"salt", 32, 1);
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
    }

    #[test]
    fn seal_round_trips_with_a_random_key_and_rejects_others() {
        let key = random_key();
        let sealed = seal(&key, "appunti «riservati»").unwrap();
        assert!(sealed.starts_with("OXK1:"));
        assert!(!sealed.contains("riservati"));
        assert_eq!(open(&key, &sealed).unwrap(), "appunti «riservati»");
        assert_ne!(seal(&key, "x").unwrap(), seal(&key, "x").unwrap());
        assert_eq!(
            open(&random_key(), &sealed),
            Err(CryptoError::AuthenticationFailed)
        );
        assert_eq!(open(&key, "nulla"), Err(CryptoError::NotAnEnvelope));
    }
}
