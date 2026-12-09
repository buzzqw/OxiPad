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
use std::path::PathBuf;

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

/// Classify label definitions: `[(key, file, command_start)]` and
/// `[(path, text)]` in, sorted `(key, kind)` out.
#[pyfunction]
fn label_contexts(
    definitions: Vec<(String, Option<String>, usize)>,
    sources: Vec<(Option<String>, String)>,
) -> Vec<(String, String)> {
    let files: Vec<Option<PathBuf>> = definitions
        .iter()
        .map(|(_, file, _)| file.as_deref().map(PathBuf::from))
        .collect();
    let paths: Vec<Option<PathBuf>> = sources
        .iter()
        .map(|(path, _)| path.as_deref().map(PathBuf::from))
        .collect();
    let defs: Vec<pq_latex::labels::LabelDefinition<'_>> = definitions
        .iter()
        .zip(&files)
        .map(
            |((key, _, start), file)| pq_latex::labels::LabelDefinition {
                key,
                file: file.as_deref(),
                command_start: *start,
            },
        )
        .collect();
    let views: Vec<pq_latex::labels::LabelSource<'_>> = sources
        .iter()
        .zip(&paths)
        .map(|((_, text), path)| pq_latex::labels::LabelSource {
            path: path.as_deref(),
            text,
        })
        .collect();
    pq_latex::labels::label_contexts(&defs, &views)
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
    m.add_function(wrap_pyfunction!(scan_document, m)?)?;
    m.add_function(wrap_pyfunction!(scan_used_packages, m)?)?;
    m.add_function(wrap_pyfunction!(scan_package_options, m)?)?;
    m.add_function(wrap_pyfunction!(scan_bib_entries, m)?)?;
    m.add_function(wrap_pyfunction!(scan_citation_keys, m)?)?;
    m.add_function(wrap_pyfunction!(wrap_with_environment, m)?)?;
    m.add_function(wrap_pyfunction!(toggle_math_delimiters, m)?)?;
    m.add_function(wrap_pyfunction!(section_shift_edits, m)?)?;
    m.add_function(wrap_pyfunction!(environment_balance, m)?)?;
    m.add_function(wrap_pyfunction!(label_contexts, m)?)?;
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
fn scan_annotations(text: &str, tokens: bool, citations: bool) -> (Vec<PyToken>, Vec<PyCitation>) {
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

/// One document pass: `(sections, packages, custom_commands,
/// custom_environments, hypertargets, bibliography)`.
type PyDocumentSpans = (
    Vec<(String, String, usize)>,
    Vec<String>,
    Vec<(String, usize, Option<usize>, bool)>,
    Vec<(String, usize)>,
    Vec<String>,
    Vec<String>,
);

/// Classify sections, packages, custom macros and bibliographies.
#[pyfunction]
fn scan_document(code: &str) -> PyDocumentSpans {
    let spans = pq_latex::tokenizer::scan_document(code);
    (
        spans
            .sections
            .into_iter()
            .map(|s| (s.kind, s.name, s.offset))
            .collect(),
        spans.packages.into_iter().collect(),
        spans
            .custom_commands
            .into_iter()
            .map(|c| (c.name, c.offset, c.arguments, c.has_default))
            .collect(),
        spans
            .custom_environments
            .into_iter()
            .map(|e| (e.name, e.offset))
            .collect(),
        spans.hypertargets.into_iter().collect(),
        spans.bibliography_references,
    )
}

/// Packages loaded with `\usepackage`/`\RequirePackage`.
#[pyfunction]
fn scan_used_packages(code: &str) -> Vec<String> {
    pq_latex::tokenizer::scan_used_packages(code)
        .into_iter()
        .collect()
}

/// `{package: {option}}` for classes and packages.
#[pyfunction]
fn scan_package_options(code: &str) -> Vec<(String, Vec<String>)> {
    pq_latex::tokenizer::scan_package_options(code)
        .into_iter()
        .map(|(package, options)| (package, options.into_iter().collect()))
        .collect()
}

/// BibTeX entry keys from a `.bib` source.
#[pyfunction]
fn scan_bib_entries(code: &str) -> Vec<String> {
    pq_latex::tokenizer::scan_bib_entries(code)
        .into_iter()
        .collect()
}

/// Citation keys, ignoring the `*` wildcard.
#[pyfunction]
fn scan_citation_keys(code: &str) -> Vec<String> {
    pq_latex::tokenizer::scan_citation_keys(code)
        .into_iter()
        .collect()
}

/// Wrap `selected` in `\begin{environment}` / `\end`.
#[pyfunction]
fn wrap_with_environment(selected: &str, environment: &str, options: &str) -> String {
    pq_latex::structure::wrap_with_environment(selected, environment, options)
}

/// Cycle the math delimiters around the cursor:
/// `(start_line, start_column, end_line, end_column, replacement)`.
#[pyfunction]
fn toggle_math_delimiters(
    text: &str,
    line_index: usize,
    column: usize,
) -> Option<(usize, usize, usize, usize, String)> {
    pq_latex::structure::toggle_math_delimiters(text, line_index, column).map(|edit| {
        (
            edit.start_line,
            edit.start_column,
            edit.end_line,
            edit.end_column,
            edit.replacement,
        )
    })
}

/// Edits that promote/demote the section at `line_index`:
/// `(line, start_column, end_column, replacement)`.
#[pyfunction]
fn section_shift_edits(
    text: &str,
    line_index: usize,
    delta: i32,
) -> Vec<(usize, usize, usize, String)> {
    pq_latex::structure::section_shift_edits(text, line_index, delta)
        .into_iter()
        .map(|edit| {
            (
                edit.line,
                edit.start_column,
                edit.end_column,
                edit.replacement,
            )
        })
        .collect()
}

/// One balance issue: `(kind, environment, offset, open_environment,
/// open_offset)`, with character offsets like the Python dataclass.
type BalanceIssue = (&'static str, String, usize, Option<String>, Option<usize>);

#[pyfunction]
fn environment_balance(code: &str) -> Vec<BalanceIssue> {
    pq_latex::checks::environment_balance(code)
        .into_iter()
        .map(|issue| {
            (
                issue.kind,
                issue.environment,
                issue.offset,
                issue.open_environment,
                issue.open_offset,
            )
        })
        .collect()
}
