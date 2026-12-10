//! Temporary PyO3 adapter for `oxi-latex-project`.
//!
//! The Python 2.x module is the oracle during Fase 0; the real target is the
//! pure Rust crate, which has no dependency on this file.

use std::path::{Path, PathBuf};

use pyo3::prelude::*;

fn path_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

#[pyfunction]
fn resolve_relative_path(base_dir: &str, reference: &str) -> String {
    path_string(oxi_latex_project::resolve_relative_path(
        Path::new(base_dir),
        Path::new(reference),
    ))
}

#[pyfunction]
fn resolve_project_root(current_file: &str, content: Option<&str>) -> String {
    path_string(oxi_latex_project::resolve_project_root(
        Path::new(current_file),
        content,
    ))
}

#[pyfunction]
#[pyo3(signature = (root_file, max_depth=5))]
fn collect_included_files(root_file: &str, max_depth: usize) -> Vec<String> {
    oxi_latex_project::collect_included_files(Path::new(root_file), max_depth)
        .into_iter()
        .map(path_string)
        .collect()
}

#[pyfunction]
fn detect_latex_program(content: Option<&str>) -> Option<String> {
    oxi_latex_project::detect_latex_program(content)
}

#[pyfunction]
fn detect_bibliography_program(content: Option<&str>) -> Option<String> {
    oxi_latex_project::detect_bibliography_program(content)
}

#[pyfunction]
fn detect_spellcheck_language(content: Option<&str>) -> Option<String> {
    oxi_latex_project::detect_spellcheck_language(content)
}

#[pyfunction]
fn detect_source_encoding(path: &str) -> String {
    oxi_latex_project::detect_source_encoding(Path::new(path))
}

#[pyfunction]
#[pyo3(signature = (root_file, output_dir=None))]
fn get_output_directory(root_file: &str, output_dir: Option<&str>) -> String {
    path_string(oxi_latex_project::get_output_directory(
        Path::new(root_file),
        output_dir.map(Path::new),
    ))
}

#[pyfunction]
#[pyo3(signature = (root_file, output_dir=None))]
fn expected_pdf_path(root_file: &str, output_dir: Option<&str>) -> String {
    path_string(oxi_latex_project::expected_pdf_path(
        Path::new(root_file),
        output_dir.map(Path::new),
    ))
}

#[pymodule]
fn pq_latex_project_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(resolve_relative_path, m)?)?;
    m.add_function(wrap_pyfunction!(resolve_project_root, m)?)?;
    m.add_function(wrap_pyfunction!(collect_included_files, m)?)?;
    m.add_function(wrap_pyfunction!(detect_latex_program, m)?)?;
    m.add_function(wrap_pyfunction!(detect_bibliography_program, m)?)?;
    m.add_function(wrap_pyfunction!(detect_spellcheck_language, m)?)?;
    m.add_function(wrap_pyfunction!(detect_source_encoding, m)?)?;
    m.add_function(wrap_pyfunction!(get_output_directory, m)?)?;
    m.add_function(wrap_pyfunction!(expected_pdf_path, m)?)?;
    Ok(())
}
