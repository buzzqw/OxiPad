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

/// Tokenize `text` with the named U0 lexer.  `tables` is the JSON emitted by
/// `tools/oracle/gen_pygments_tables.py`; temporary adapter for differentials.
#[pyfunction]
fn tokenize(
    py: Python<'_>,
    alias: &str,
    text: &str,
    tables: &str,
) -> PyResult<Vec<(usize, usize, String)>> {
    let lexer = py
        .detach(|| pq_syntax::engine::Lexer::from_tables(tables, alias))
        .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
    let tokens = py.detach(|| lexer.tokenize(text));
    // Pygments reports character offsets; the engine works in bytes.
    let byte_offsets: Vec<usize> = text.char_indices().map(|(byte, _)| byte).collect();
    let to_char = |byte: usize| byte_offsets.partition_point(|&start| start < byte);
    Ok(tokens
        .into_iter()
        .map(|token| (to_char(token.start), to_char(token.end), token.token_type))
        .collect())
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
    m.add_function(wrap_pyfunction!(tokenize, m)?)?;
    Ok(())
}
