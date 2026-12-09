//! Temporary PyO3 adapter for `pq-syntax` (style classification only).

use pyo3::prelude::*;

#[pyfunction]
fn classify(token_type: &str) -> u8 {
    pq_syntax::classify(token_type) as u8
}

#[pyfunction]
fn style_name(style: u8) -> Option<&'static str> {
    pq_syntax::Style::from_id(style).map(pq_syntax::Style::name)
}

#[pyfunction]
fn theme_key(style: u8) -> Option<&'static str> {
    pq_syntax::Style::from_id(style).map(pq_syntax::Style::theme_key)
}

#[pyfunction]
fn is_safe_restart(style: u8) -> bool {
    pq_syntax::Style::from_id(style).is_some_and(pq_syntax::Style::is_safe_restart)
}

#[pymodule]
fn pq_syntax_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(classify, m)?)?;
    m.add_function(wrap_pyfunction!(style_name, m)?)?;
    m.add_function(wrap_pyfunction!(theme_key, m)?)?;
    m.add_function(wrap_pyfunction!(is_safe_restart, m)?)?;
    Ok(())
}
