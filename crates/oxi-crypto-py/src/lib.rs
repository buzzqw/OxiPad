//! Python binding for the Rust encryption envelopes.
//!
//! Function names mirror `plugins/encrypt_plugin.py` so the Python module can
//! delegate with a one-line `if _native is not None`.

use oxi_crypto::{Algorithm, CryptoError};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn to_py_error(py: Python<'_>, error: CryptoError) -> PyErr {
    // Drop-in compatibility: the Python implementation lets
    // cryptography.exceptions.InvalidTag propagate on authentication failure.
    if error == CryptoError::AuthenticationFailed {
        if let Ok(module) = py.import("cryptography.exceptions") {
            if let Ok(class) = module.getattr("InvalidTag") {
                if let Ok(instance) = class.call1((error.to_string(),)) {
                    return PyErr::from_value(instance);
                }
            }
        }
    }
    PyValueError::new_err(error.to_string())
}

/// AES-256-GCM encrypt into a versioned, authenticated text envelope.
#[pyfunction]
fn aes_gcm_encrypt(text: &str, password: &str) -> String {
    oxi_crypto::encrypt(Algorithm::AesGcm, text, password)
}

/// AES-256-GCM encrypt with an explicit salt and nonce (deterministic).
#[pyfunction]
fn aes_gcm_encrypt_with(text: &str, password: &str, salt: &[u8], nonce: &[u8]) -> String {
    oxi_crypto::encrypt_with(Algorithm::AesGcm, text, password, salt, nonce)
}

/// Decrypt only the current AES-GCM envelope format.
#[pyfunction]
fn aes_gcm_decrypt(py: Python<'_>, envelope: &str, password: &str) -> PyResult<String> {
    oxi_crypto::decrypt(Algorithm::AesGcm, envelope, password).map_err(|e| to_py_error(py, e))
}

/// ChaCha20-Poly1305 encrypt.
#[pyfunction]
fn chacha20_encrypt(text: &str, password: &str) -> String {
    oxi_crypto::encrypt(Algorithm::ChaCha20, text, password)
}

/// ChaCha20-Poly1305 encrypt with an explicit salt and nonce (deterministic).
#[pyfunction]
fn chacha20_encrypt_with(text: &str, password: &str, salt: &[u8], nonce: &[u8]) -> String {
    oxi_crypto::encrypt_with(Algorithm::ChaCha20, text, password, salt, nonce)
}

/// ChaCha20-Poly1305 decrypt.
#[pyfunction]
fn chacha20_decrypt(py: Python<'_>, envelope: &str, password: &str) -> PyResult<String> {
    oxi_crypto::decrypt(Algorithm::ChaCha20, envelope, password).map_err(|e| to_py_error(py, e))
}

/// Compatibility reader for the pre-NPQ1 AES-GCM blob format.
#[pyfunction]
fn legacy_aes_gcm_decrypt(py: Python<'_>, envelope: &str, password: &str) -> PyResult<String> {
    oxi_crypto::legacy_decrypt(Algorithm::AesGcm, envelope, password)
        .map_err(|e| to_py_error(py, e))
}

/// Compatibility reader for the pre-NPQ1 ChaCha20-Poly1305 blob format.
#[pyfunction]
fn legacy_chacha20_decrypt(py: Python<'_>, envelope: &str, password: &str) -> PyResult<String> {
    oxi_crypto::legacy_decrypt(Algorithm::ChaCha20, envelope, password)
        .map_err(|e| to_py_error(py, e))
}

/// XOR decrypt from Base64 (unauthenticated legacy format).
#[pyfunction]
fn xor_decrypt(py: Python<'_>, envelope: &str, password: &str) -> PyResult<String> {
    oxi_crypto::xor_decrypt(envelope, password).map_err(|e| to_py_error(py, e))
}

/// Caesar decrypt.
#[pyfunction]
fn caesar_decrypt(text: &str, shift: i32) -> String {
    oxi_crypto::caesar_decrypt(text, shift)
}

/// Derive a key with PBKDF2-HMAC-SHA256 (exposed for cross-checks).
#[pyfunction]
fn derive_key(
    py: Python<'_>,
    password: &str,
    salt: &[u8],
    key_len: usize,
    iterations: u32,
) -> Py<pyo3::types::PyBytes> {
    pyo3::types::PyBytes::new(
        py,
        &oxi_crypto::derive_key(password, salt, key_len, iterations),
    )
    .unbind()
}

#[pymodule]
fn pq_crypto_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("MODERN_KDF_ITERATIONS", oxi_crypto::MODERN_KDF_ITERATIONS)?;
    m.add("LEGACY_KDF_ITERATIONS", oxi_crypto::LEGACY_KDF_ITERATIONS)?;
    m.add_function(wrap_pyfunction!(aes_gcm_encrypt, m)?)?;
    m.add_function(wrap_pyfunction!(aes_gcm_encrypt_with, m)?)?;
    m.add_function(wrap_pyfunction!(aes_gcm_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(chacha20_encrypt, m)?)?;
    m.add_function(wrap_pyfunction!(chacha20_encrypt_with, m)?)?;
    m.add_function(wrap_pyfunction!(chacha20_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(legacy_aes_gcm_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(legacy_chacha20_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(xor_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(caesar_decrypt, m)?)?;
    m.add_function(wrap_pyfunction!(derive_key, m)?)?;
    Ok(())
}
