//! Python binding for the Rust regex helpers.
//!
//! Drop-in for the heuristic in `core/safe_regex.py`.

use pq_regex::has_catastrophic_backtracking as has_catastrophic_backtracking_impl;
use pyo3::prelude::*;

/// True for common nested-quantifier regex patterns.
#[pyfunction]
fn has_catastrophic_backtracking(pattern: &str) -> bool {
    has_catastrophic_backtracking_impl(pattern)
}

#[pymodule]
fn pq_regex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(has_catastrophic_backtracking, m)?)?;
    Ok(())
}
