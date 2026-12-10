//! Python binding for the Rust regex helpers.
//!
//! Drop-in for the heuristic in `core/safe_regex.py`, the literal search
//! helpers in `core/text_search.py` and the Python-`re` compatibility layer
//! in `oxi_regex::python_compat`.
//!
//! Offsets are returned as **character** indices, like Python `re`, not bytes.

use oxi_regex::has_catastrophic_backtracking as has_catastrophic_backtracking_impl;
use oxi_regex::python_compat::{self, Flags};
use oxi_regex::text_search;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn to_py_error(error: python_compat::RegexError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// One match: `(start, end, groups)` with character offsets.
type PyMatch = (usize, usize, Vec<Option<String>>);

fn flags(case_insensitive: bool, multiline: bool) -> Flags {
    Flags {
        case_insensitive,
        multiline,
        dot_all: false,
    }
}

/// True for common nested-quantifier regex patterns.
#[pyfunction]
fn has_catastrophic_backtracking(pattern: &str) -> bool {
    has_catastrophic_backtracking_impl(pattern)
}

/// Bring apostrophes, quotes, dashes and spaces back to their ASCII form.
#[pyfunction]
fn fold_typography(text: &str) -> String {
    text_search::fold_typography(text)
}

/// Regex source for a literal search tolerant to typographic variants.
#[pyfunction]
fn literal_search_source(query: &str) -> String {
    text_search::literal_search_source(query)
}

/// Classify a Python pattern: `("linear" | "fancy", translated_pattern)`.
#[pyfunction]
fn classify(pattern: &str) -> PyResult<(String, String)> {
    let classification = python_compat::classify(pattern).map_err(to_py_error)?;
    let engine = match classification.engine {
        python_compat::Engine::Linear => "linear",
        python_compat::Engine::Fancy => "fancy",
    };
    Ok((engine.to_string(), classification.translated))
}

/// All matches as `(start, end, groups)` with character offsets.
#[pyfunction]
fn find_all(
    pattern: &str,
    text: &str,
    case_insensitive: bool,
    multiline: bool,
) -> PyResult<Vec<PyMatch>> {
    let matches = python_compat::find_all(pattern, text, flags(case_insensitive, multiline))
        .map_err(to_py_error)?;
    // Matches are sorted: convert byte -> char offsets in one pass.
    let mut byte_cursor = 0usize;
    let mut char_cursor = 0usize;
    let mut to_char = |byte: usize| {
        while byte_cursor < byte {
            let ch = text[byte_cursor..].chars().next().expect("char boundary");
            byte_cursor += ch.len_utf8();
            char_cursor += 1;
        }
        char_cursor
    };
    Ok(matches
        .into_iter()
        .map(|m| (to_char(m.start), to_char(m.end), m.groups))
        .collect())
}

/// Replace every match with a Python replacement template: `(text, count)`.
#[pyfunction]
fn sub(
    pattern: &str,
    replacement: &str,
    text: &str,
    case_insensitive: bool,
    multiline: bool,
) -> PyResult<(String, usize)> {
    let result = python_compat::sub(
        pattern,
        replacement,
        text,
        flags(case_insensitive, multiline),
    )
    .map_err(to_py_error)?;
    Ok((result.text, result.count))
}

#[pymodule]
fn pq_regex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(has_catastrophic_backtracking, m)?)?;
    m.add_function(wrap_pyfunction!(fold_typography, m)?)?;
    m.add_function(wrap_pyfunction!(literal_search_source, m)?)?;
    m.add_function(wrap_pyfunction!(classify, m)?)?;
    m.add_function(wrap_pyfunction!(find_all, m)?)?;
    m.add_function(wrap_pyfunction!(sub, m)?)?;
    Ok(())
}
