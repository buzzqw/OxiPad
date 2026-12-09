//! Python binding for the Rust regex helpers.
//!
//! Drop-in for the heuristic in `core/safe_regex.py`.

use pq_regex::has_catastrophic_backtracking as has_catastrophic_backtracking_impl;
use pq_regex::text_search::{
    fold_typography as fold_typography_impl, literal_search_source as literal_search_source_impl,
};
use pyo3::prelude::*;

/// True for common nested-quantifier regex patterns.
#[pyfunction]
fn has_catastrophic_backtracking(pattern: &str) -> bool {
    has_catastrophic_backtracking_impl(pattern)
}

/// Bring apostrophes, quotes, dashes and spaces back to their ASCII form.
#[pyfunction]
fn fold_typography(text: &str) -> String {
    fold_typography_impl(text)
}

/// Regex source for a literal search tolerant to typographic variants.
#[pyfunction]
fn literal_search_source(query: &str) -> String {
    literal_search_source_impl(query)
}

#[pymodule]
fn pq_regex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(has_catastrophic_backtracking, m)?)?;
    m.add_function(wrap_pyfunction!(fold_typography, m)?)?;
    m.add_function(wrap_pyfunction!(literal_search_source, m)?)?;
    Ok(())
}
