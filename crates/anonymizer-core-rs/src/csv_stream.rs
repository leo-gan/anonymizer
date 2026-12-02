//! Streaming CSV scrubber using the `csv` crate + `spans::replace_entities`.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use crate::spans::replace_entities;

/// Neutralize spreadsheet formula triggers (`=`, `+`, `-`, `@`, `\t`, `\r`) matching `tables.py`.
fn neutralize_formula(cell: &str) -> String {
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_string()
    }
}

/// Stream-anonymize a CSV file row by row with constant memory.
/// Returns `(rows_processed, cells_modified)`.
pub fn stream_anonymize_csv(
    in_path: &Path,
    out_path: &Path,
    entity_texts: &[&str],
    mapping: &HashMap<&str, &str>,
    delimiter: u8,
    neutralize_formulas: bool,
) -> io::Result<(usize, usize)> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_path(in_path)
        .map_err(io::Error::other)?;

    let mut wtr = csv::WriterBuilder::new()
        .flexible(true)
        .delimiter(delimiter)
        .from_path(out_path)
        .map_err(io::Error::other)?;

    let mut rows = 0usize;
    let mut modified_cells = 0usize;
    let mut out_row: Vec<String> = Vec::new();

    for result in rdr.records() {
        let record = result.map_err(io::Error::other)?;
        out_row.clear();
        for field in record.iter() {
            let replaced = replace_entities(field, entity_texts, mapping);
            if replaced != field {
                modified_cells += 1;
            }
            if neutralize_formulas && replaced != field {
                out_row.push(neutralize_formula(&replaced));
            } else {
                out_row.push(replaced);
            }
        }
        wtr.write_record(&out_row).map_err(io::Error::other)?;
        rows += 1;
    }

    wtr.flush()?;
    Ok((rows, modified_cells))
}
