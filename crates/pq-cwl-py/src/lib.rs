//! Python binding for the Rust CWL parser and completion queries.
//!
//! Drop-in for the pure parts of `editor/cwl.py`; reading files from disk,
//! caching and the Qt popup stay in Python.

use pq_cwl as kernel;
use pq_cwl::{CwlArgument, CwlCommand, CwlEnvironment, CwlModel, CwlPackage};
use pyo3::conversion::FromPyObject;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyDictMethods, PyList, PyListMethods};

fn get_value<'py, T>(dict: &Bound<'py, PyDict>, key: &str) -> PyResult<T>
where
    T: for<'a> FromPyObject<'a, 'py, Error = PyErr>,
{
    match dict.get_item(key)? {
        Some(value) => value.extract::<T>(),
        None => Err(PyKeyError::new_err(key.to_string())),
    }
}

fn command_to_py<'py>(py: Python<'py>, command: &CwlCommand) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item("name", &command.name)?;
    dict.set_item("signature", &command.signature)?;
    let arguments = PyList::empty(py);
    for argument in &command.arguments {
        arguments.append((
            argument.name.clone(),
            argument.optional,
            argument.opening,
            argument.closing,
        ))?;
    }
    dict.set_item("arguments", arguments)?;
    dict.set_item("description", &command.description)?;
    dict.set_item("package", &command.package)?;
    dict.set_item("star", command.star)?;
    Ok(dict)
}

fn environment_to_py<'py>(
    py: Python<'py>,
    environment: &CwlEnvironment,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item("name", &environment.name)?;
    dict.set_item("description", &environment.description)?;
    dict.set_item("package", &environment.package)?;
    Ok(dict)
}

fn package_to_py<'py>(py: Python<'py>, package: &CwlPackage) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item("name", &package.name)?;
    dict.set_item("source", package.source.clone())?;
    dict.set_item("description", &package.description)?;

    let commands = PyList::empty(py);
    for command in &package.commands {
        commands.append(command_to_py(py, command)?)?;
    }
    dict.set_item("commands", commands)?;

    let variants = PyDict::new(py);
    for (key, group) in &package.variants {
        let entries = PyList::empty(py);
        for command in group {
            entries.append(command_to_py(py, command)?)?;
        }
        variants.set_item(key, entries)?;
    }
    dict.set_item("variants", variants)?;

    let environments = PyList::empty(py);
    for environment in &package.environments {
        environments.append(environment_to_py(py, environment)?)?;
    }
    dict.set_item("environments", environments)?;

    let keyvals = PyDict::new(py);
    for (context, entries) in &package.keyvals {
        keyvals.set_item(context, entries)?;
    }
    dict.set_item("keyvals", keyvals)?;

    dict.set_item("includes", package.includes.clone())?;
    dict.set_item("conditional_includes", package.conditional_includes.clone())?;
    Ok(dict)
}

fn command_from_py(value: &Bound<'_, PyAny>) -> PyResult<CwlCommand> {
    let dict = value.cast::<PyDict>()?;
    let arguments: Vec<(String, bool, char, char)> = get_value(dict, "arguments")?;
    Ok(CwlCommand {
        name: get_value(dict, "name")?,
        signature: get_value(dict, "signature")?,
        arguments: arguments
            .into_iter()
            .map(|(name, optional, opening, closing)| CwlArgument {
                name,
                optional,
                opening,
                closing,
            })
            .collect(),
        description: get_value(dict, "description")?,
        package: get_value(dict, "package")?,
        star: get_value(dict, "star")?,
    })
}

fn commands_from_py(value: &Bound<'_, PyAny>) -> PyResult<Vec<CwlCommand>> {
    let list = value.cast::<PyList>()?;
    list.iter().map(|item| command_from_py(&item)).collect()
}

fn environment_from_py(value: &Bound<'_, PyAny>) -> PyResult<CwlEnvironment> {
    let dict = value.cast::<PyDict>()?;
    Ok(CwlEnvironment {
        name: get_value(dict, "name")?,
        description: get_value(dict, "description")?,
        package: get_value(dict, "package")?,
    })
}

fn environments_from_py(value: &Bound<'_, PyAny>) -> PyResult<Vec<CwlEnvironment>> {
    let list = value.cast::<PyList>()?;
    list.iter().map(|item| environment_from_py(&item)).collect()
}

fn variants_from_py(dict: &Bound<'_, PyDict>) -> PyResult<kernel::CommandVariants> {
    let Some(value) = dict.get_item("variants")? else {
        return Ok(Vec::new());
    };
    let mapping = value.cast::<PyDict>()?;
    let mut variants = Vec::new();
    for (key, group) in mapping.iter() {
        variants.push((key.extract()?, commands_from_py(&group)?));
    }
    Ok(variants)
}

fn keyvals_from_py(dict: &Bound<'_, PyDict>) -> PyResult<kernel::KeyvalEntries> {
    let Some(value) = dict.get_item("keyvals")? else {
        return Ok(Vec::new());
    };
    let mapping = value.cast::<PyDict>()?;
    let mut keyvals = Vec::new();
    for (context, entries) in mapping.iter() {
        keyvals.push((context.extract()?, entries.extract::<Vec<String>>()?));
    }
    Ok(keyvals)
}

fn optional_string(dict: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<String>> {
    match dict.get_item(key)? {
        Some(value) if !value.is_none() => Ok(Some(value.extract()?)),
        _ => Ok(None),
    }
}

fn package_from_py(value: &Bound<'_, PyAny>) -> PyResult<CwlPackage> {
    let dict = value.cast::<PyDict>()?;
    let commands = match dict.get_item("commands")? {
        Some(value) => commands_from_py(&value)?,
        None => Vec::new(),
    };
    let environments = match dict.get_item("environments")? {
        Some(value) => environments_from_py(&value)?,
        None => Vec::new(),
    };
    Ok(CwlPackage {
        name: get_value(dict, "name")?,
        source: optional_string(dict, "source")?,
        description: get_value(dict, "description")?,
        commands,
        variants: variants_from_py(dict)?,
        environments,
        keyvals: keyvals_from_py(dict)?,
        includes: get_value(dict, "includes")?,
        conditional_includes: get_value(dict, "conditional_includes")?,
    })
}

fn packages_from_py(value: &Bound<'_, PyAny>) -> PyResult<Vec<CwlPackage>> {
    let list = value.cast::<PyList>()?;
    list.iter().map(|item| package_from_py(&item)).collect()
}

fn model_from_py(value: &Bound<'_, PyAny>) -> PyResult<CwlModel> {
    let dict = value.cast::<PyDict>()?;
    let packages = match dict.get_item("packages")? {
        Some(value) => packages_from_py(&value)?,
        None => Vec::new(),
    };
    let commands = match dict.get_item("commands")? {
        Some(value) => commands_from_py(&value)?,
        None => Vec::new(),
    };
    let environments = match dict.get_item("environments")? {
        Some(value) => environments_from_py(&value)?,
        None => Vec::new(),
    };
    Ok(CwlModel {
        packages,
        commands,
        variants: variants_from_py(dict)?,
        environments,
    })
}

/// Opaque, ready-to-query native model cached by `CWLModel`.
#[pyclass(module = "pq_cwl_native")]
struct NativeModel {
    model: CwlModel,
}

/// Build the queryable native model once from a Python `CWLModel`.
#[pyfunction]
fn build_model(value: &Bound<'_, PyAny>) -> PyResult<NativeModel> {
    Ok(NativeModel {
        model: model_from_py(value)?,
    })
}

/// Parse one CWL text into the same fields as the Python `CWLPackage`.
#[pyfunction]
#[pyo3(signature = (text, package = "", source = None))]
fn parse_cwl(
    py: Python<'_>,
    text: &str,
    package: &str,
    source: Option<&str>,
) -> PyResult<Py<PyDict>> {
    let parsed = py.detach(|| kernel::parse_cwl(text, package, source));
    Ok(package_to_py(py, &parsed)?.unbind())
}

/// Commands of the requested packages, in the same order as `CWLModel`.
#[pyfunction]
fn commands_for(
    py: Python<'_>,
    model: PyRef<'_, NativeModel>,
    packages: Vec<String>,
) -> PyResult<Vec<Py<PyDict>>> {
    let wanted: Vec<&str> = packages.iter().map(String::as_str).collect();
    model
        .model
        .commands_for(&wanted)
        .iter()
        .map(|command| Ok(command_to_py(py, command)?.unbind()))
        .collect()
}

/// Environments of the requested packages.
#[pyfunction]
fn environments_for(
    py: Python<'_>,
    model: PyRef<'_, NativeModel>,
    packages: Vec<String>,
) -> PyResult<Vec<Py<PyDict>>> {
    let wanted: Vec<&str> = packages.iter().map(String::as_str).collect();
    model
        .model
        .environments_for(&wanted)
        .iter()
        .map(|environment| Ok(environment_to_py(py, environment)?.unbind()))
        .collect()
}

/// Optional argument names and `#keyvals` hints for a command.
#[pyfunction]
fn option_candidates_for(
    model: PyRef<'_, NativeModel>,
    command: &str,
    packages: Vec<String>,
) -> PyResult<Vec<String>> {
    let wanted: Vec<&str> = packages.iter().map(String::as_str).collect();
    Ok(model.model.option_candidates_for(command, &wanted))
}

#[pymodule]
fn pq_cwl_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<NativeModel>()?;
    m.add_function(wrap_pyfunction!(build_model, m)?)?;
    m.add_function(wrap_pyfunction!(parse_cwl, m)?)?;
    m.add_function(wrap_pyfunction!(commands_for, m)?)?;
    m.add_function(wrap_pyfunction!(environments_for, m)?)?;
    m.add_function(wrap_pyfunction!(option_candidates_for, m)?)?;
    Ok(())
}
