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

/// `(alias, display, extensions, line_comment, block_open, block_close)`.
type PyLanguage = (String, String, Vec<String>, String, String, String);

fn language_tuple(language: &pq_syntax::languages::Language) -> PyLanguage {
    (
        language.alias.to_string(),
        language.display.to_string(),
        language
            .extensions
            .iter()
            .map(|extension| (*extension).to_string())
            .collect(),
        language.line_comment.to_string(),
        language.block_comment.0.to_string(),
        language.block_comment.1.to_string(),
    )
}

#[pyfunction]
fn languages() -> Vec<PyLanguage> {
    pq_syntax::languages::LANGUAGES
        .iter()
        .map(language_tuple)
        .collect()
}

#[pyfunction]
fn language_by_alias(alias: &str) -> Option<PyLanguage> {
    pq_syntax::languages::by_alias(alias).map(language_tuple)
}

#[pyfunction]
fn language_by_extension(extension: &str) -> Option<PyLanguage> {
    pq_syntax::languages::by_extension(extension).map(language_tuple)
}

#[pymodule]
fn pq_syntax_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(classify, m)?)?;
    m.add_function(wrap_pyfunction!(style_name, m)?)?;
    m.add_function(wrap_pyfunction!(theme_key, m)?)?;
    m.add_function(wrap_pyfunction!(is_safe_restart, m)?)?;
    m.add_function(wrap_pyfunction!(languages, m)?)?;
    m.add_function(wrap_pyfunction!(language_by_alias, m)?)?;
    m.add_function(wrap_pyfunction!(language_by_extension, m)?)?;
    Ok(())
}
