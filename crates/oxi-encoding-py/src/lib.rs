//! Python binding for the Rust encoding helpers.
//!
//! Drop-in for the deterministic parts of `core/file_manager.py`.  The
//! probabilistic detector (`chardet`) stays in Python.

use oxi_encoding as kernel;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Detect a BOM: `(encoding, bom_len)` or `None`.
#[pyfunction]
fn detect_bom(raw: &[u8]) -> Option<(String, usize)> {
    kernel::detect_bom(raw).map(|(name, length)| (name.to_string(), length))
}

/// Recognise BOM-less UTF-16/UTF-32 from the NUL-byte pattern.
#[pyfunction]
fn detect_bomless_unicode(raw: &[u8]) -> Option<String> {
    kernel::detect_bomless_unicode(raw).map(str::to_string)
}

/// Keep only the lines that carry encoding information.
#[pyfunction]
fn encoding_sample(py: Python<'_>, raw: &[u8], limit: usize) -> Py<PyBytes> {
    PyBytes::new(py, &kernel::encoding_sample(raw, limit)).unbind()
}

/// Heuristic for search/replace: skip binary files, keep UTF-16/32 text.
#[pyfunction]
fn looks_binary(raw: &[u8]) -> bool {
    kernel::looks_binary(raw)
}

#[pyfunction]
fn detect_line_ending(text: &str) -> &'static str {
    oxi_encoding::detect_line_ending(text).name()
}

#[pymodule]
fn pq_encoding_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("ENCODING_SAMPLE_BYTES", kernel::ENCODING_SAMPLE_BYTES)?;
    m.add_function(wrap_pyfunction!(detect_bom, m)?)?;
    m.add_function(wrap_pyfunction!(detect_bomless_unicode, m)?)?;
    m.add_function(wrap_pyfunction!(encoding_sample, m)?)?;
    m.add_function(wrap_pyfunction!(looks_binary, m)?)?;
    m.add_function(wrap_pyfunction!(detect_line_ending, m)?)?;
    Ok(())
}
