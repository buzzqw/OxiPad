//! Python binding for the Rust build-command expansion.
//!
//! Drop-in for the pure helpers in `core/build_manager.py`.

use std::path::PathBuf;

use oxi_build::BuildContext;
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn context(
    path: Option<&str>,
    line: usize,
    column: usize,
    output_dir: Option<&str>,
    root_file: Option<&str>,
    quote_paths: bool,
    windows: bool,
) -> BuildContext {
    BuildContext {
        path: path.map(PathBuf::from),
        line,
        column,
        output_dir: output_dir.map(PathBuf::from),
        root_file: root_file.map(PathBuf::from),
        quote_paths,
        windows,
    }
}

/// Replace `${NAME}` and `$(NAME)` in a build command.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn expand_vars(
    command: &str,
    path: Option<&str>,
    line: usize,
    column: usize,
    output_dir: Option<&str>,
    root_file: Option<&str>,
    quote_paths: bool,
    windows: bool,
) -> String {
    oxi_build::expand_vars(
        command,
        &context(
            path,
            line,
            column,
            output_dir,
            root_file,
            quote_paths,
            windows,
        ),
    )
}

/// Shell-profile expansion: placeholders become environment variables first.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn expand_shell_vars(
    command: &str,
    path: Option<&str>,
    line: usize,
    column: usize,
    output_dir: Option<&str>,
    root_file: Option<&str>,
    windows: bool,
) -> String {
    oxi_build::expand_shell_vars(
        command,
        &context(path, line, column, output_dir, root_file, false, windows),
    )
}

/// Quote one value for a shell, like `shlex.quote`.
#[pyfunction]
fn quote_shell_value(value: &str, windows: bool) -> String {
    oxi_build::quote_shell_value(value, windows)
}

/// Does the command use shell syntax?
#[pyfunction]
fn command_needs_shell(command: &str) -> bool {
    oxi_build::command_needs_shell(command)
}

/// Parse compiler diagnostics: list of dicts for `LatexDiagnostic`.
#[pyfunction]
#[pyo3(signature = (output, source="latex", default_file=None))]
fn parse_latex_diagnostics(
    py: Python<'_>,
    output: &str,
    source: &str,
    default_file: Option<&str>,
) -> PyResult<Vec<Py<PyDict>>> {
    let diagnostics =
        py.detach(|| oxi_build::diagnostics::parse_latex_diagnostics(output, source, default_file));
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            let dict = PyDict::new(py);
            dict.set_item("file", diagnostic.file)?;
            dict.set_item("line", diagnostic.line)?;
            dict.set_item("column", diagnostic.column)?;
            dict.set_item("message", diagnostic.message)?;
            dict.set_item("severity", diagnostic.severity)?;
            dict.set_item("source", diagnostic.source)?;
            dict.set_item("code", diagnostic.code)?;
            Ok(dict.into())
        })
        .collect()
}

#[pyfunction]
fn detect_latex_auxiliary_tools(text: &str) -> Vec<&'static str> {
    oxi_build::diagnostics::detect_latex_auxiliary_tools(text)
}

#[pymodule]
fn pq_build_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(expand_vars, m)?)?;
    m.add_function(wrap_pyfunction!(expand_shell_vars, m)?)?;
    m.add_function(wrap_pyfunction!(quote_shell_value, m)?)?;
    m.add_function(wrap_pyfunction!(command_needs_shell, m)?)?;
    m.add_function(wrap_pyfunction!(parse_latex_diagnostics, m)?)?;
    m.add_function(wrap_pyfunction!(detect_latex_auxiliary_tools, m)?)?;
    Ok(())
}
