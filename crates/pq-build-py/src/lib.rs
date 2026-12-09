//! Python binding for the Rust build-command expansion.
//!
//! Drop-in for the pure helpers in `core/build_manager.py`.

use std::path::PathBuf;

use pq_build::BuildContext;
use pyo3::prelude::*;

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
    pq_build::expand_vars(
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
    pq_build::expand_shell_vars(
        command,
        &context(path, line, column, output_dir, root_file, false, windows),
    )
}

/// Quote one value for a shell, like `shlex.quote`.
#[pyfunction]
fn quote_shell_value(value: &str, windows: bool) -> String {
    pq_build::quote_shell_value(value, windows)
}

/// Does the command use shell syntax?
#[pyfunction]
fn command_needs_shell(command: &str) -> bool {
    pq_build::command_needs_shell(command)
}

#[pymodule]
fn pq_build_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(expand_vars, m)?)?;
    m.add_function(wrap_pyfunction!(expand_shell_vars, m)?)?;
    m.add_function(wrap_pyfunction!(quote_shell_value, m)?)?;
    m.add_function(wrap_pyfunction!(command_needs_shell, m)?)?;
    Ok(())
}
