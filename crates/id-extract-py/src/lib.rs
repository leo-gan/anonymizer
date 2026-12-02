//! PyO3 `abi3-py310` bindings exposing `id-extract-core` as `id_extract._native`.

use id_extract_core::{self as core, Entity, OptInSelection};
use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

fn to_py_err(err: core::Error) -> PyErr {
    PyValueError::new_err(err.to_string())
}

fn parse_opt_in(opt_in_mode: Option<&str>, opt_in_keys: Option<Vec<String>>) -> OptInSelection {
    match opt_in_mode {
        Some("all") => OptInSelection::AllSelective,
        Some("named") => OptInSelection::Named(opt_in_keys.unwrap_or_default()),
        _ => OptInSelection::None,
    }
}

fn entities_to_pylist<'py>(py: Python<'py>, entities: Vec<Entity>) -> PyResult<Bound<'py, PyList>> {
    let k_text = intern!(py, "text");
    let k_type = intern!(py, "type");
    let k_base_form = intern!(py, "base_form");
    let k_start = intern!(py, "start");
    let k_end = intern!(py, "end");
    let k_score = intern!(py, "score");
    let k_source = intern!(py, "source");
    let v_regex = intern!(py, "regex");

    let mut items = Vec::with_capacity(entities.len());
    for ent in entities {
        let dict = PyDict::new(py);
        dict.set_item(k_text, &ent.text)?;
        dict.set_item(k_type, &ent.entity_type)?;
        dict.set_item(k_base_form, &ent.base_form)?;
        dict.set_item(k_start, ent.start)?;
        dict.set_item(k_end, ent.end)?;
        dict.set_item(k_score, ent.score)?;
        if ent.source == "regex" {
            dict.set_item(k_source, v_regex)?;
        } else {
            dict.set_item(k_source, &ent.source)?;
        }
        items.push(dict);
    }
    PyList::new(py, items)
}

#[pyfunction]
#[pyo3(signature = (text, countries=None, opt_in_mode=None, opt_in_keys=None))]
fn extract<'py>(
    py: Python<'py>,
    text: &str,
    countries: Option<Vec<String>>,
    opt_in_mode: Option<&str>,
    opt_in_keys: Option<Vec<String>>,
) -> PyResult<Bound<'py, PyList>> {
    let opt_in = parse_opt_in(opt_in_mode, opt_in_keys);
    let entities = py
        .allow_threads(|| {
            let refs: Option<Vec<&str>> = countries
                .as_ref()
                .map(|c| c.iter().map(String::as_str).collect());
            core::extract(text, refs.as_deref(), &opt_in)
        })
        .map_err(to_py_err)?;
    entities_to_pylist(py, entities)
}

#[pyfunction]
fn extract_custom<'py>(
    py: Python<'py>,
    text: &str,
    patterns: Vec<(String, String)>,
) -> PyResult<Bound<'py, PyList>> {
    let entities = py.allow_threads(|| core::extract_custom(text, &patterns));
    entities_to_pylist(py, entities)
}

#[pyfunction]
#[pyo3(signature = (texts, countries=None, opt_in_mode=None, opt_in_keys=None))]
fn extract_many<'py>(
    py: Python<'py>,
    texts: Vec<String>,
    countries: Option<Vec<String>>,
    opt_in_mode: Option<&str>,
    opt_in_keys: Option<Vec<String>>,
) -> PyResult<Bound<'py, PyList>> {
    let opt_in = parse_opt_in(opt_in_mode, opt_in_keys);
    let results = py
        .allow_threads(|| {
            let refs: Option<Vec<&str>> = countries
                .as_ref()
                .map(|c| c.iter().map(String::as_str).collect());
            core::extract_many(&texts, refs.as_deref(), &opt_in)
        })
        .map_err(to_py_err)?;

    let mut outer = Vec::with_capacity(results.len());
    for batch in results {
        outer.push(entities_to_pylist(py, batch)?);
    }
    PyList::new(py, outer)
}

#[pyfunction]
fn extract_many_custom<'py>(
    py: Python<'py>,
    texts: Vec<String>,
    patterns: Vec<(String, String)>,
) -> PyResult<Bound<'py, PyList>> {
    let results = py.allow_threads(|| core::extract_many_custom(&texts, &patterns));
    let mut outer = Vec::with_capacity(results.len());
    for batch in results {
        outer.push(entities_to_pylist(py, batch)?);
    }
    PyList::new(py, outer)
}

#[pyfunction]
#[pyo3(signature = (countries=None, opt_in_mode=None, opt_in_keys=None))]
fn patterns(
    countries: Option<Vec<String>>,
    opt_in_mode: Option<&str>,
    opt_in_keys: Option<Vec<String>>,
) -> PyResult<Vec<(String, String)>> {
    let opt_in = parse_opt_in(opt_in_mode, opt_in_keys);
    let refs: Option<Vec<&str>> = countries
        .as_ref()
        .map(|c| c.iter().map(String::as_str).collect());
    core::patterns(refs.as_deref(), &opt_in).map_err(to_py_err)
}

#[pyfunction]
fn available_countries() -> Vec<String> {
    core::available_countries()
}

#[pyfunction]
fn available_opt_in() -> Vec<String> {
    core::available_opt_in()
}

#[pyfunction]
fn normalize_country(code: &str) -> String {
    core::normalize_country(code)
}

#[pyfunction]
fn pattern_country(key: &str) -> Option<String> {
    core::pattern_country(key)
}

#[pyfunction]
fn has_checksum(entity_type: &str) -> bool {
    core::has_checksum(entity_type)
}

#[pyfunction]
fn strict_checksum(entity_type: &str) -> bool {
    core::strict_checksum(entity_type)
}

#[pyfunction]
fn passes_checksum(entity_type: &str, text: &str) -> bool {
    core::passes_checksum(entity_type, text)
}

#[pyfunction]
fn luhn_ok(digits: &str) -> bool {
    core::luhn_ok(digits)
}

#[pyfunction]
fn verhoeff_ok(digits: &str) -> bool {
    core::verhoeff_ok(digits)
}

#[pyfunction]
fn like_type(entity_type: &str) -> String {
    core::like_type(entity_type)
}

#[pyfunction]
fn parent_type(entity_type: &str) -> String {
    core::parent_type(entity_type)
}

#[pyfunction]
fn type_matches_filter(entity_type: &str, allowed: Vec<String>) -> bool {
    let refs: Vec<&str> = allowed.iter().map(String::as_str).collect();
    core::type_matches_filter(entity_type, &refs)
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(extract, m)?)?;
    m.add_function(wrap_pyfunction!(extract_custom, m)?)?;
    m.add_function(wrap_pyfunction!(extract_many, m)?)?;
    m.add_function(wrap_pyfunction!(extract_many_custom, m)?)?;
    m.add_function(wrap_pyfunction!(patterns, m)?)?;
    m.add_function(wrap_pyfunction!(available_countries, m)?)?;
    m.add_function(wrap_pyfunction!(available_opt_in, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_country, m)?)?;
    m.add_function(wrap_pyfunction!(pattern_country, m)?)?;
    m.add_function(wrap_pyfunction!(has_checksum, m)?)?;
    m.add_function(wrap_pyfunction!(strict_checksum, m)?)?;
    m.add_function(wrap_pyfunction!(passes_checksum, m)?)?;
    m.add_function(wrap_pyfunction!(luhn_ok, m)?)?;
    m.add_function(wrap_pyfunction!(verhoeff_ok, m)?)?;
    m.add_function(wrap_pyfunction!(like_type, m)?)?;
    m.add_function(wrap_pyfunction!(parent_type, m)?)?;
    m.add_function(wrap_pyfunction!(type_matches_filter, m)?)?;
    Ok(())
}
