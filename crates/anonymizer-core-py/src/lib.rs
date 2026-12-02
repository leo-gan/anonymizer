//! PyO3 `abi3-py310` bindings exposing `anonymizer-core-rs` as `pdf_anonymizer_core._native`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anonymizer_core_rs::{csv_stream, spans, table_privacy};
use anonymizer_vault as vault;
use pyo3::exceptions::{PyIOError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

#[pyfunction]
fn locate_spans(
    py: Python<'_>,
    full_text: &str,
    entity_texts: Vec<String>,
) -> Vec<(usize, usize, String)> {
    py.allow_threads(|| {
        let refs: Vec<&str> = entity_texts.iter().map(String::as_str).collect();
        spans::locate_spans(full_text, &refs)
            .into_iter()
            .map(|s| (s.start, s.end, s.text))
            .collect()
    })
}

#[pyfunction]
fn pick_non_overlapping(
    py: Python<'_>,
    raw_spans: Vec<(usize, usize, String)>,
) -> Vec<(usize, usize, String)> {
    py.allow_threads(|| {
        let converted: Vec<spans::CharSpan> = raw_spans
            .into_iter()
            .map(|(start, end, text)| spans::CharSpan { start, end, text })
            .collect();
        spans::pick_non_overlapping(converted)
            .into_iter()
            .map(|s| (s.start, s.end, s.text))
            .collect()
    })
}

#[pyfunction]
fn replace_entities(
    py: Python<'_>,
    full_text: &str,
    entity_texts: Vec<String>,
    mapping: HashMap<String, String>,
) -> String {
    py.allow_threads(|| {
        let refs: Vec<&str> = entity_texts.iter().map(String::as_str).collect();
        let map_refs: HashMap<&str, &str> = mapping
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        spans::replace_entities(full_text, &refs, &map_refs)
    })
}

#[pyfunction]
#[pyo3(signature = (in_path, out_path, entity_texts, mapping, chunk_bytes=4194304))]
fn replace_entities_file(
    py: Python<'_>,
    in_path: &str,
    out_path: &str,
    entity_texts: Vec<String>,
    mapping: HashMap<String, String>,
    chunk_bytes: usize,
) -> PyResult<usize> {
    py.allow_threads(|| {
        let refs: Vec<&str> = entity_texts.iter().map(String::as_str).collect();
        let map_refs: HashMap<&str, &str> = mapping
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        spans::replace_entities_file(
            Path::new(in_path),
            Path::new(out_path),
            &refs,
            &map_refs,
            chunk_bytes,
        )
    })
    .map_err(|e| PyIOError::new_err(e.to_string()))
}

#[pyfunction]
fn find_deny_list_hits(
    py: Python<'_>,
    text: &str,
    existing_lower: HashSet<String>,
    phrases: Vec<String>,
) -> Vec<String> {
    py.allow_threads(|| {
        let refs: Vec<&str> = phrases.iter().map(String::as_str).collect();
        spans::find_deny_list_hits(text, &existing_lower, &refs)
    })
}

#[pyfunction]
fn restore_placeholders_in_text(
    py: Python<'_>,
    text: &str,
    placeholder_to_original: HashMap<String, String>,
) -> (String, Vec<String>) {
    py.allow_threads(|| {
        let map_refs: HashMap<&str, &str> = placeholder_to_original
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        spans::restore_placeholders_in_text(text, &map_refs)
    })
}

#[pyfunction]
fn generalize(value: &str, kind: &str, level: usize) -> String {
    table_privacy::generalize(value, kind, level)
}

#[pyfunction]
fn column_kind(name: &str) -> &'static str {
    table_privacy::column_kind(name)
}

#[pyfunction]
fn choose_levels(
    py: Python<'_>,
    rows: Vec<Vec<String>>,
    columns: Vec<usize>,
    kinds: Vec<String>,
    k: usize,
) -> PyResult<Vec<usize>> {
    py.allow_threads(|| {
        let kind_refs: Vec<&str> = kinds.iter().map(String::as_str).collect();
        table_privacy::choose_levels(&rows, &columns, &kind_refs, k)
    })
    .map_err(PyValueError::new_err)
}

#[pyfunction]
#[pyo3(signature = (quasi_rows, k, sensitive=None))]
fn prosecutor_stats<'py>(
    py: Python<'py>,
    quasi_rows: Vec<Vec<String>>,
    k: usize,
    sensitive: Option<Vec<String>>,
) -> PyResult<Bound<'py, PyDict>> {
    let stats =
        py.allow_threads(|| table_privacy::prosecutor_stats(&quasi_rows, k, sensitive.as_deref()));
    let dict = PyDict::new(py);
    dict.set_item("k_achieved", stats.k_achieved)?;
    dict.set_item("k_met", stats.k_met)?;
    dict.set_item("records", stats.records)?;
    dict.set_item("classes", stats.classes)?;
    dict.set_item("min_class_size", stats.min_class_size)?;
    dict.set_item("average_prosecutor_risk", stats.average_prosecutor_risk)?;
    dict.set_item("max_prosecutor_risk", stats.max_prosecutor_risk)?;
    dict.set_item("records_below_k", stats.records_below_k)?;
    if sensitive.is_some() {
        dict.set_item("l_diversity", stats.l_diversity)?;
        dict.set_item("t_closeness", stats.t_closeness)?;
    }
    Ok(dict)
}

#[pyfunction]
#[pyo3(signature = (in_path, out_path, entity_texts, mapping, delimiter=b',', neutralize_formulas=true))]
fn stream_anonymize_csv(
    py: Python<'_>,
    in_path: &str,
    out_path: &str,
    entity_texts: Vec<String>,
    mapping: HashMap<String, String>,
    delimiter: u8,
    neutralize_formulas: bool,
) -> PyResult<(usize, usize)> {
    py.allow_threads(|| {
        let refs: Vec<&str> = entity_texts.iter().map(String::as_str).collect();
        let map_refs: HashMap<&str, &str> = mapping
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        csv_stream::stream_anonymize_csv(
            Path::new(in_path),
            Path::new(out_path),
            &refs,
            &map_refs,
            delimiter,
            neutralize_formulas,
        )
    })
    .map_err(|e| PyIOError::new_err(e.to_string()))
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (mapping, passphrase, source_sha256=None, schema_version=None, iterations=None, lanes=None, memory_cost=None))]
fn vault_encrypt_mapping_json(
    py: Python<'_>,
    mapping: HashMap<String, String>,
    passphrase: &str,
    source_sha256: Option<&str>,
    schema_version: Option<u64>,
    iterations: Option<u32>,
    lanes: Option<u32>,
    memory_cost: Option<u32>,
) -> PyResult<String> {
    let btree: BTreeMap<String, String> = mapping.into_iter().collect();
    let kdf_params = if iterations.is_some() || lanes.is_some() || memory_cost.is_some() {
        let def = vault::Argon2Params::default();
        Some(vault::Argon2Params {
            iterations: iterations.unwrap_or(def.iterations),
            lanes: lanes.unwrap_or(def.lanes),
            memory_cost: memory_cost.unwrap_or(def.memory_cost),
        })
    } else {
        None
    };
    let value = py
        .allow_threads(|| {
            vault::encrypt_mapping(
                &btree,
                passphrase.as_bytes(),
                source_sha256,
                schema_version,
                kdf_params,
            )
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    serde_json::to_string(&value).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
#[pyo3(signature = (envelope_json, passphrase, source_sha256=None, schema_version=None))]
fn vault_decrypt_mapping_json(
    py: Python<'_>,
    envelope_json: &str,
    passphrase: &str,
    source_sha256: Option<&str>,
    schema_version: Option<u64>,
) -> PyResult<HashMap<String, String>> {
    let payload: serde_json::Value =
        serde_json::from_str(envelope_json).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let decrypted = py
        .allow_threads(|| {
            vault::decrypt_mapping(
                &payload,
                passphrase.as_bytes(),
                source_sha256,
                schema_version,
            )
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(decrypted.into_iter().collect())
}

#[pyfunction]
#[pyo3(signature = (path, mapping, passphrase=None, source_sha256=None))]
fn vault_encrypt_mapping_to_file(
    py: Python<'_>,
    path: &str,
    mapping: HashMap<String, String>,
    passphrase: Option<&str>,
    source_sha256: Option<&str>,
) -> PyResult<()> {
    let btree: BTreeMap<String, String> = mapping.into_iter().collect();
    py.allow_threads(|| {
        vault::encrypt_mapping_to_file(
            Path::new(path),
            &btree,
            passphrase.map(str::as_bytes),
            source_sha256,
        )
    })
    .map_err(|e| match e {
        vault::VaultError::Io(msg) => PyIOError::new_err(msg),
        other => PyValueError::new_err(other.to_string()),
    })
}

#[pyfunction]
#[pyo3(signature = (path, passphrase=None, source_sha256=None, schema_version=None))]
fn vault_decrypt_mapping_from_file(
    py: Python<'_>,
    path: &str,
    passphrase: Option<&str>,
    source_sha256: Option<&str>,
    schema_version: Option<u64>,
) -> PyResult<HashMap<String, String>> {
    let decrypted = py
        .allow_threads(|| {
            vault::decrypt_mapping_from_file(
                Path::new(path),
                passphrase.map(str::as_bytes),
                source_sha256,
                schema_version,
            )
        })
        .map_err(|e| match e {
            vault::VaultError::Io(msg) => PyIOError::new_err(msg),
            other => PyValueError::new_err(other.to_string()),
        })?;
    Ok(decrypted.into_iter().collect())
}

#[pyfunction]
fn vault_encrypt_value(original: &str, secret: &str) -> PyResult<String> {
    vault::encrypt_value(original, secret.as_bytes())
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn vault_decrypt_value(token: &str, secret: &str) -> PyResult<String> {
    vault::decrypt_value(token, secret.as_bytes()).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn vault_restore_encrypt_tokens(py: Python<'_>, text: &str, secret: &str) -> String {
    py.allow_threads(|| vault::restore_encrypt_tokens(text, secret.as_bytes()))
}

#[pymodule(name = "_native")]
fn anonymizer_core_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(locate_spans, m)?)?;
    m.add_function(wrap_pyfunction!(pick_non_overlapping, m)?)?;
    m.add_function(wrap_pyfunction!(replace_entities, m)?)?;
    m.add_function(wrap_pyfunction!(replace_entities_file, m)?)?;
    m.add_function(wrap_pyfunction!(find_deny_list_hits, m)?)?;
    m.add_function(wrap_pyfunction!(restore_placeholders_in_text, m)?)?;
    m.add_function(wrap_pyfunction!(generalize, m)?)?;
    m.add_function(wrap_pyfunction!(column_kind, m)?)?;
    m.add_function(wrap_pyfunction!(choose_levels, m)?)?;
    m.add_function(wrap_pyfunction!(prosecutor_stats, m)?)?;
    m.add_function(wrap_pyfunction!(stream_anonymize_csv, m)?)?;
    m.add_function(wrap_pyfunction!(vault_encrypt_mapping_json, m)?)?;
    m.add_function(wrap_pyfunction!(vault_decrypt_mapping_json, m)?)?;
    m.add_function(wrap_pyfunction!(vault_encrypt_mapping_to_file, m)?)?;
    m.add_function(wrap_pyfunction!(vault_decrypt_mapping_from_file, m)?)?;
    m.add_function(wrap_pyfunction!(vault_encrypt_value, m)?)?;
    m.add_function(wrap_pyfunction!(vault_decrypt_value, m)?)?;
    m.add_function(wrap_pyfunction!(vault_restore_encrypt_tokens, m)?)?;
    Ok(())
}
