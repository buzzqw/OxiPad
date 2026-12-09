//! Python binding for the Rust LaTeX scanner.
//!
//! Drop-in replacement for `core._latex_native` (the C++ accelerator), with
//! the same API shape:
//!
//! - `style(text, start, end, mode, envs) -> (safe, styles: bytes, checkpoints)`
//! - `state(text, start, end, mode, envs) -> (mode, envs: tuple)`
//!
//! The heavy work lives in `pq-latex-lexer`; this module only converts.

use pq_latex_lexer::{Mode, scan_state, style as lex_style};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// One checkpoint: `(byte position, mode name, environment names)`.
type PyCheckpoint = (usize, String, Py<PyTuple>);
/// `(safe offset, style bytes, checkpoints)`.
type PyStyleOutput = (usize, Py<PyBytes>, Vec<PyCheckpoint>);

fn envs_tuple(py: Python<'_>, envs: &[String]) -> PyResult<Py<PyTuple>> {
    let items = envs.iter().map(String::as_str);
    Ok(PyTuple::new(py, items)?.unbind())
}

/// Style one bounded UTF-8 LaTeX chunk.
#[pyfunction]
fn style(
    py: Python<'_>,
    text: &[u8],
    start: isize,
    end: isize,
    mode: &str,
    envs: Vec<String>,
) -> PyResult<PyStyleOutput> {
    let start = usize::try_from(start).unwrap_or(0);
    let end = usize::try_from(end).unwrap_or(0);
    let output = lex_style(text, start, end, Mode::from_name(mode), &envs);
    let checkpoints = output
        .checkpoints
        .iter()
        .map(|checkpoint| {
            Ok((
                checkpoint.position,
                checkpoint.mode.as_str().to_string(),
                envs_tuple(py, &checkpoint.envs)?,
            ))
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok((
        output.safe,
        PyBytes::new(py, &output.styles).unbind(),
        checkpoints,
    ))
}

/// Compute the LaTeX state over a byte range.
#[pyfunction]
fn state(
    py: Python<'_>,
    text: &[u8],
    start: isize,
    end: isize,
    mode: &str,
    envs: Vec<String>,
) -> PyResult<(String, Py<PyTuple>)> {
    let start = usize::try_from(start).unwrap_or(0);
    let end = usize::try_from(end).unwrap_or(0);
    let (mode, envs) = scan_state(text, start, end, Mode::from_name(mode), &envs);
    Ok((mode.as_str().to_string(), envs_tuple(py, &envs)?))
}

#[pymodule]
fn pq_latex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "NATIVE_MAX_STYLE_BYTES",
        pq_latex_lexer::NATIVE_MAX_STYLE_BYTES,
    )?;
    m.add_function(wrap_pyfunction!(style, m)?)?;
    m.add_function(wrap_pyfunction!(state, m)?)?;
    m.add_function(wrap_pyfunction!(is_latex_escaped, m)?)?;
    m.add_function(wrap_pyfunction!(mask_latex_comments, m)?)?;
    m.add_function(wrap_pyfunction!(strip_latex_comments, m)?)?;
    m.add_function(wrap_pyfunction!(read_latex_group, m)?)?;
    m.add_function(wrap_pyfunction!(command_sets, m)?)?;
    m.add_function(wrap_pyfunction!(scan_annotations, m)?)?;
    Ok(())
}

/// Whether the character at `position` has an odd slash prefix.
#[pyfunction]
fn is_latex_escaped(text: &str, position: usize) -> bool {
    pq_latex::is_latex_escaped(text, position)
}

/// Mask comments with spaces without changing any character offsets.
#[pyfunction]
fn mask_latex_comments(text: &str) -> String {
    pq_latex::mask_latex_comments(text)
}

/// Remove TeX comments while preserving line breaks.
#[pyfunction]
fn strip_latex_comments(text: &str) -> String {
    pq_latex::strip_latex_comments(text)
}

/// Content span of a balanced group, as character indices.
#[pyfunction]
fn read_latex_group(text: &str, start: usize, opening: char) -> Option<(usize, usize)> {
    pq_latex::read_latex_group(text, start, opening)
}

/// The command sets shared with the Python module (for the drift test).
#[pyfunction]
fn command_sets() -> Vec<(&'static str, Vec<&'static str>)> {
    pq_latex::annotations::command_sets()
        .iter()
        .map(|(name, entries)| (*name, entries.to_vec()))
        .collect()
}

/// One token: `(kind, key, start, end, command_start)`.
type PyToken = (&'static str, String, usize, usize, usize);
/// One citation: `(key, start, end, command_start, line, column)`.
type PyCitation = (String, usize, usize, usize, usize, usize);

/// Scan labels, references and citations: `(tokens, citations)`.
#[pyfunction]
fn scan_annotations(
    text: &str,
    tokens: bool,
    citations: bool,
) -> (Vec<PyToken>, Vec<PyCitation>) {
    let spans = pq_latex::annotations::scan_annotations(text, tokens, citations);
    (
        spans
            .tokens
            .into_iter()
            .map(|t| (t.kind, t.key, t.start, t.end, t.command_start))
            .collect(),
        spans
            .citations
            .into_iter()
            .map(|c| (c.key, c.start, c.end, c.command_start, c.line, c.column))
            .collect(),
    )
}
