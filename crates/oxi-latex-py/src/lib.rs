//! Python binding for the Rust LaTeX scanner.
//!
//! Drop-in replacement for `core._latex_native` (the C++ accelerator), with
//! the same API shape:
//!
//! - `style(text, start, end, mode, envs) -> (safe, styles: bytes, checkpoints)`
//! - `state(text, start, end, mode, envs) -> (mode, envs: tuple)`
//!
//! The heavy work lives in `oxi-latex-lexer`; this module only converts.

use oxi_latex_lexer::{Mode, scan_state, style as lex_style};
use std::path::{Path, PathBuf};

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyTuple};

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
    let defs: Vec<oxi_latex::labels::LabelDefinition<'_>> = definitions
        .iter()
        .zip(&files)
        .map(
            |((key, _, start), file)| oxi_latex::labels::LabelDefinition {
                key,
                file: file.as_deref(),
                command_start: *start,
            },
        )
        .collect();
    let views: Vec<oxi_latex::labels::LabelSource<'_>> = sources
        .iter()
        .zip(&paths)
        .map(|((_, text), path)| oxi_latex::labels::LabelSource {
            path: path.as_deref(),
            text,
        })
        .collect();
    oxi_latex::labels::label_contexts(&defs, &views)
}

// ─── Tabular and TikZ checks ────────────────────────────────────────────────

#[pyfunction]
fn read_group(text: &str, start: usize) -> Option<(String, usize)> {
    oxi_latex::tabular::read_group_text(text, start)
}

#[pyfunction]
fn looks_like_length(spec: &str) -> bool {
    oxi_latex::tabular::looks_like_length(spec)
}

#[pyfunction]
fn separator_positions(row: &str) -> Vec<usize> {
    oxi_latex::tabular::separator_positions(row)
}

#[pyfunction]
fn multicolumn_counts(row: &str) -> Vec<usize> {
    oxi_latex::tabular::multicolumn_counts(row)
}

#[pyfunction]
fn count_tabular_cols(col_spec: &str) -> usize {
    oxi_latex::tabular::count_tabular_cols(col_spec)
}

#[pyfunction]
fn count_row_cols(row: &str) -> usize {
    oxi_latex::tabular::count_row_cols(row)
}

#[pyfunction]
fn nth_ampersand_pos(row: &str, n: usize) -> i64 {
    oxi_latex::tabular::nth_ampersand_pos(row, n)
}

#[pyfunction]
#[pyo3(signature = (after_begin, offset, env_name=""))]
fn extract_col_spec(
    after_begin: &str,
    offset: usize,
    env_name: &str,
) -> Option<(String, i64, i64)> {
    let (spec, start, end) = oxi_latex::tabular::extract_col_spec(after_begin, offset, env_name);
    spec.map(|spec| (spec, start, end))
}

#[pyfunction]
#[pyo3(signature = (col_spec, line_offset, excess_count=0))]
fn excess_col_positions(col_spec: &str, line_offset: usize, excess_count: usize) -> Vec<usize> {
    oxi_latex::tabular::excess_col_positions(col_spec, line_offset, excess_count)
}

#[pyfunction]
#[pyo3(signature = (text, already_stripped=false))]
fn tabular_column_issues(
    py: Python<'_>,
    text: &str,
    already_stripped: bool,
) -> PyResult<Vec<Py<PyDict>>> {
    let issues = py.detach(|| oxi_latex::tabular::tabular_column_issues(text, already_stripped));
    issues
        .into_iter()
        .map(|issue| {
            let dict = PyDict::new(py);
            match issue {
                oxi_latex::tabular::TabularIssue::Row {
                    line,
                    col_line,
                    col_start,
                    col_end,
                    msg,
                    highlight_start,
                    highlight_end,
                } => {
                    dict.set_item("line", line)?;
                    dict.set_item("severity", "warning")?;
                    dict.set_item("msg", msg)?;
                    dict.set_item("col_line", col_line)?;
                    dict.set_item("col_start", col_start)?;
                    dict.set_item("col_end", col_end)?;
                    dict.set_item("highlight_start", highlight_start)?;
                    dict.set_item("highlight_end", highlight_end)?;
                }
                oxi_latex::tabular::TabularIssue::Spec {
                    line,
                    col_line,
                    col_start,
                    col_end,
                    msg,
                    excess_positions,
                } => {
                    dict.set_item("line", line)?;
                    dict.set_item("severity", "warning")?;
                    dict.set_item("msg", msg)?;
                    dict.set_item("col_line", col_line)?;
                    dict.set_item("col_start", col_start)?;
                    dict.set_item("col_end", col_end)?;
                    dict.set_item("excess_positions", excess_positions)?;
                }
            }
            Ok(dict.into())
        })
        .collect()
}

#[pyfunction]
#[pyo3(signature = (text, already_stripped=false))]
fn tikz_semicolon_issues(
    py: Python<'_>,
    text: &str,
    already_stripped: bool,
) -> PyResult<Vec<Py<PyDict>>> {
    let issues = py.detach(|| oxi_latex::tikz::tikz_semicolon_issues(text, already_stripped));
    issues
        .into_iter()
        .map(|issue| {
            let dict = PyDict::new(py);
            dict.set_item("line", issue.line)?;
            dict.set_item("severity", "warning")?;
            dict.set_item("msg", issue.msg)?;
            Ok(dict.into())
        })
        .collect()
}

// ─── LaTeX text utilities ───────────────────────────────────────────────────

#[pyfunction]
fn find_open_environments(py: Python<'_>, text: &str, line: usize, col: usize) -> Vec<String> {
    py.detach(|| oxi_latex::text::find_open_environments(text, line, col))
}

#[pyfunction]
fn count_words(py: Python<'_>, text: &str) -> PyResult<Py<PyDict>> {
    let counts = py.detach(|| oxi_latex::text::count_words(text));
    let dict = PyDict::new(py);
    dict.set_item("words", counts.words)?;
    dict.set_item("chars", counts.chars)?;
    dict.set_item("chars_nospace", counts.chars_nospace)?;
    dict.set_item("lines", counts.lines)?;
    dict.set_item("paragraphs", counts.paragraphs)?;
    Ok(dict.into())
}

#[pyfunction]
fn is_in_math_mode(py: Python<'_>, text: &str, position: usize) -> bool {
    py.detach(|| oxi_latex::text::is_in_math_mode(text, position))
}

// ─── Shared analysis index ──────────────────────────────────────────────────

use oxi_latex::index::{AnnotationItem, IndexedSource, LatexIndex};

fn path_item(path: &Option<PathBuf>) -> Option<String> {
    path.as_ref()
        .map(|path| path.to_string_lossy().into_owned())
}

fn annotation_dict(py: Python<'_>, item: &AnnotationItem) -> PyResult<Py<PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item("kind", &item.kind)?;
    dict.set_item("key", &item.key)?;
    dict.set_item("start", item.start)?;
    dict.set_item("end", item.end)?;
    dict.set_item("command_start", item.command_start)?;
    dict.set_item("line", item.line)?;
    if let Some(path) = path_item(&item.file) {
        dict.set_item("file", path)?;
    }
    Ok(dict.into())
}

/// `(kind, environment, line, open_environment, open_line, file)`.
type BalanceRow = (
    String,
    String,
    usize,
    Option<String>,
    Option<usize>,
    Option<String>,
);

/// Temporary wrapper around the pure Rust index, for the Python oracle tests.
#[pyclass(name = "Index")]
struct PyIndex {
    inner: LatexIndex,
}

#[pymethods]
impl PyIndex {
    #[new]
    #[pyo3(signature = (sources, current=None))]
    fn new(
        py: Python<'_>,
        sources: Vec<(Option<String>, String)>,
        current: Option<String>,
    ) -> Self {
        let inner = py.detach(|| {
            let sources = sources
                .into_iter()
                .map(|(path, text)| IndexedSource::new(path.map(PathBuf::from), text))
                .collect();
            LatexIndex::build(sources, current.map(PathBuf::from))
        });
        Self { inner }
    }

    fn to_dict(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        let dict = PyDict::new(py);
        dict.set_item(
            "definitions",
            self.inner
                .definitions
                .iter()
                .map(|item| annotation_dict(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        dict.set_item(
            "references",
            self.inner
                .references
                .iter()
                .map(|item| annotation_dict(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        dict.set_item(
            "duplicates",
            self.inner
                .duplicates
                .iter()
                .map(|item| annotation_dict(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        dict.set_item(
            "unused",
            self.inner
                .unused
                .iter()
                .map(|item| annotation_dict(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?;
        dict.set_item(
            "undefined",
            self.inner
                .undefined
                .iter()
                .map(|item| annotation_dict(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?;

        let sections = self
            .inner
            .sections
            .iter()
            .map(|section| {
                let dict = PyDict::new(py);
                dict.set_item("kind", &section.kind)?;
                dict.set_item("name", &section.name)?;
                dict.set_item("line", section.line)?;
                dict.set_item("level", section.level)?;
                dict.set_item("signature", &section.signature)?;
                dict.set_item("icon", section.icon)?;
                if let Some(path) = path_item(&section.file) {
                    dict.set_item("file", path)?;
                }
                Ok(dict.into())
            })
            .collect::<PyResult<Vec<Py<PyDict>>>>()?;
        dict.set_item("sections", sections)?;

        let declarations = self
            .inner
            .custom_declarations
            .iter()
            .map(|declaration| {
                let dict = PyDict::new(py);
                dict.set_item("name", &declaration.name)?;
                dict.set_item("kind", declaration.kind)?;
                dict.set_item("line", declaration.line)?;
                if let Some(path) = path_item(&declaration.file) {
                    dict.set_item("file", path)?;
                }
                dict.set_item("signature", &declaration.signature)?;
                Ok(dict.into())
            })
            .collect::<PyResult<Vec<Py<PyDict>>>>()?;
        dict.set_item("custom_declarations", declarations)?;

        let citations = self
            .inner
            .citation_occurrences
            .iter()
            .map(|occurrence| {
                let dict = PyDict::new(py);
                dict.set_item("key", &occurrence.key)?;
                dict.set_item("line", occurrence.line)?;
                dict.set_item("column", occurrence.column)?;
                if let Some(path) = path_item(&occurrence.file) {
                    dict.set_item("file", path)?;
                }
                Ok(dict.into())
            })
            .collect::<PyResult<Vec<Py<PyDict>>>>()?;
        dict.set_item("citation_occurrences", citations)?;

        dict.set_item("packages", self.inner.packages.iter().collect::<Vec<_>>())?;
        dict.set_item(
            "custom_environments",
            self.inner.custom_environments.iter().collect::<Vec<_>>(),
        )?;
        dict.set_item("custom_commands", &self.inner.custom_commands)?;
        dict.set_item(
            "custom_command_completions",
            &self.inner.custom_command_completions,
        )?;
        dict.set_item(
            "hypertargets",
            self.inner.hypertargets.iter().collect::<Vec<_>>(),
        )?;
        dict.set_item(
            "citation_references",
            self.inner.citation_references.iter().collect::<Vec<_>>(),
        )?;
        dict.set_item(
            "bibtex_keys",
            self.inner.bibtex_keys.iter().collect::<Vec<_>>(),
        )?;
        dict.set_item("labels", self.inner.labels.iter().collect::<Vec<_>>())?;
        dict.set_item("label_contexts", &self.inner.label_contexts)?;
        Ok(dict.into())
    }

    #[pyo3(signature = (current=None))]
    fn current_document_words(&self, current: Option<String>) -> Vec<String> {
        self.inner
            .current_document_words(current.as_deref().map(Path::new))
    }

    fn document_words(&self) -> Vec<String> {
        self.inner.document_words()
    }

    /// `(kind, environment, line, open_environment, open_line, file)`.
    fn balance_issues(&self) -> Vec<BalanceRow> {
        let mut rows = Vec::new();
        for source in &self.inner.sources {
            for issue in oxi_latex::checks::environment_balance(&source.code) {
                rows.push((
                    issue.kind.to_string(),
                    issue.environment,
                    source.line_for_offset(issue.offset),
                    issue.open_environment,
                    issue
                        .open_offset
                        .map(|offset| source.line_for_offset(offset)),
                    path_item(&source.path),
                ));
            }
        }
        rows
    }
}

/// `(title, [(start, end, replacement)])` for a quick fix.
type PyQuickFix = (&'static str, Vec<(usize, usize, String)>);

#[pyfunction]
fn quick_fix_for(
    source: &str,
    code: &str,
    line: &str,
    column: Option<usize>,
) -> Option<PyQuickFix> {
    oxi_latex::quickfix::quick_fix_for(source, code, line, column).map(|fix| {
        (
            fix.title,
            fix.edits
                .into_iter()
                .map(|edit| (edit.start, edit.end, edit.text))
                .collect(),
        )
    })
}

#[pymodule]
fn pq_latex_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "NATIVE_MAX_STYLE_BYTES",
        oxi_latex_lexer::NATIVE_MAX_STYLE_BYTES,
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
    m.add_function(wrap_pyfunction!(read_group, m)?)?;
    m.add_function(wrap_pyfunction!(looks_like_length, m)?)?;
    m.add_function(wrap_pyfunction!(separator_positions, m)?)?;
    m.add_function(wrap_pyfunction!(multicolumn_counts, m)?)?;
    m.add_function(wrap_pyfunction!(count_tabular_cols, m)?)?;
    m.add_function(wrap_pyfunction!(count_row_cols, m)?)?;
    m.add_function(wrap_pyfunction!(nth_ampersand_pos, m)?)?;
    m.add_function(wrap_pyfunction!(extract_col_spec, m)?)?;
    m.add_function(wrap_pyfunction!(excess_col_positions, m)?)?;
    m.add_function(wrap_pyfunction!(tabular_column_issues, m)?)?;
    m.add_function(wrap_pyfunction!(tikz_semicolon_issues, m)?)?;
    m.add_function(wrap_pyfunction!(find_open_environments, m)?)?;
    m.add_function(wrap_pyfunction!(count_words, m)?)?;
    m.add_function(wrap_pyfunction!(is_in_math_mode, m)?)?;
    m.add_class::<PyIndex>()?;
    m.add_function(wrap_pyfunction!(quick_fix_for, m)?)?;
    Ok(())
}

/// Whether the character at `position` has an odd slash prefix.
#[pyfunction]
fn is_latex_escaped(text: &str, position: usize) -> bool {
    oxi_latex::is_latex_escaped(text, position)
}

/// Mask comments with spaces without changing any character offsets.
#[pyfunction]
fn mask_latex_comments(text: &str) -> String {
    oxi_latex::mask_latex_comments(text)
}

/// Remove TeX comments while preserving line breaks.
#[pyfunction]
fn strip_latex_comments(text: &str) -> String {
    oxi_latex::strip_latex_comments(text)
}

/// Content span of a balanced group, as character indices.
#[pyfunction]
fn read_latex_group(text: &str, start: usize, opening: char) -> Option<(usize, usize)> {
    oxi_latex::read_latex_group(text, start, opening)
}

/// The command sets shared with the Python module (for the drift test).
#[pyfunction]
fn command_sets() -> Vec<(&'static str, Vec<&'static str>)> {
    oxi_latex::annotations::command_sets()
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
    let spans = oxi_latex::annotations::scan_annotations(text, tokens, citations);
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
    let spans = oxi_latex::tokenizer::scan_document(code);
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
    oxi_latex::tokenizer::scan_used_packages(code)
        .into_iter()
        .collect()
}

/// `{package: {option}}` for classes and packages.
#[pyfunction]
fn scan_package_options(code: &str) -> Vec<(String, Vec<String>)> {
    oxi_latex::tokenizer::scan_package_options(code)
        .into_iter()
        .map(|(package, options)| (package, options.into_iter().collect()))
        .collect()
}

/// BibTeX entry keys from a `.bib` source.
#[pyfunction]
fn scan_bib_entries(code: &str) -> Vec<String> {
    oxi_latex::tokenizer::scan_bib_entries(code)
        .into_iter()
        .collect()
}

/// Citation keys, ignoring the `*` wildcard.
#[pyfunction]
fn scan_citation_keys(code: &str) -> Vec<String> {
    oxi_latex::tokenizer::scan_citation_keys(code)
        .into_iter()
        .collect()
}

/// Wrap `selected` in `\begin{environment}` / `\end`.
#[pyfunction]
fn wrap_with_environment(selected: &str, environment: &str, options: &str) -> String {
    oxi_latex::structure::wrap_with_environment(selected, environment, options)
}

/// Cycle the math delimiters around the cursor:
/// `(start_line, start_column, end_line, end_column, replacement)`.
#[pyfunction]
fn toggle_math_delimiters(
    text: &str,
    line_index: usize,
    column: usize,
) -> Option<(usize, usize, usize, usize, String)> {
    oxi_latex::structure::toggle_math_delimiters(text, line_index, column).map(|edit| {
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
    oxi_latex::structure::section_shift_edits(text, line_index, delta)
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
    oxi_latex::checks::environment_balance(code)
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
