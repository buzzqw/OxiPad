//! Python binding for the Rust Find in Files matcher.
//!
//! Drop-in for `_search_text` in `ui/find_replace.py`; the Python loop stays
//! as the fallback.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Search `text` line by line.
///
/// Returns `(match_count, [(line_index, line, char_start, char_end), ...])`,
/// with at most `max_entries` lines.  Offsets are converted from the kernel's
/// bytes to the characters Python's `re` reports.
/// `(line_index, line, char_start, char_end)` for one reported line.
type PyHit = (usize, String, usize, usize);

#[pyfunction]
fn search_text(
    py: Python<'_>,
    text: &str,
    pattern: &str,
    case_insensitive: bool,
    max_entries: usize,
) -> PyResult<(usize, Vec<PyHit>)> {
    let outcome = py
        .detach(|| pq_search::search_text(text, pattern, case_insensitive, max_entries))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let hits = outcome
        .hits
        .into_iter()
        .map(|hit| {
            let start = hit.line[..hit.start].chars().count();
            let end = hit.line[..hit.end].chars().count();
            (hit.line_index, hit.line, start, end)
        })
        .collect();
    Ok((outcome.count, hits))
}

#[pymodule]
fn pq_search_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(search_text, m)?)?;
    Ok(())
}
