//! Python binding for the Rust BibTeX scanner.
//!
//! Drop-in for the pure-Python functions in `core/bibtex_parser.py`.

use pq_bibtex as kernel;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Remove `%` comments outside braced fields and quoted strings.
#[pyfunction]
fn strip_bib_comments(text: &str) -> String {
    kernel::strip_bib_comments(text)
}

/// Split an entry body on top-level commas, respecting braces and quotes.
#[pyfunction]
fn split_bibtex_items(text: &str) -> Vec<String> {
    kernel::split_bibtex_items(text)
}

/// Matching closing delimiter for a BibTeX entry, as a char index.
#[pyfunction]
fn find_bibtex_entry_end(text: &str, opening_index: usize, opening: char) -> Option<usize> {
    kernel::find_bibtex_entry_end(text, opening_index, opening)
}

/// Extract ordinary entry keys, excluding comments and metadata entries.
#[pyfunction]
fn find_bibtex_keys(text: &str) -> Vec<String> {
    kernel::find_bibtex_keys(text)
}

/// `{key: metadata}` for ordinary BibTeX entries.
#[pyfunction]
fn parse_bibtex_entries(py: Python<'_>, text: &str) -> PyResult<Py<PyDict>> {
    let entries = PyDict::new(py);
    for (key, entry) in kernel::parse_bibtex_entries(text) {
        let metadata = PyDict::new(py);
        metadata.set_item("type", entry.entry_type)?;
        metadata.set_item("author", entry.author)?;
        metadata.set_item("year", entry.year)?;
        metadata.set_item("title", entry.title)?;
        entries.set_item(key, metadata)?;
    }
    Ok(entries.unbind())
}

#[pymodule]
fn pq_bibtex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(strip_bib_comments, m)?)?;
    m.add_function(wrap_pyfunction!(split_bibtex_items, m)?)?;
    m.add_function(wrap_pyfunction!(find_bibtex_entry_end, m)?)?;
    m.add_function(wrap_pyfunction!(find_bibtex_keys, m)?)?;
    m.add_function(wrap_pyfunction!(parse_bibtex_entries, m)?)?;
    Ok(())
}
