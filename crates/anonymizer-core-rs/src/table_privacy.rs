//! Native k-anonymity level search, generalization, prosecutor risk,
//! l-diversity, and t-closeness for CSV and Excel tables.

use std::collections::{HashMap, HashSet};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub const SUPPRESSED: &str = "*";

const HINTS: &[(&str, &str)] = &[
    ("zipcode", "zip"),
    ("zip", "zip"),
    ("postal", "zip"),
    ("postcode", "zip"),
    ("gender", "categorical"),
    ("sex", "categorical"),
    ("race", "categorical"),
    ("ethnicity", "categorical"),
    ("city", "categorical"),
    ("state", "categorical"),
    ("age", "age"),
    ("dob", "date"),
    ("birthdate", "date"),
    ("birthday", "date"),
    ("birth", "date"),
    ("date", "date"),
];

pub fn max_level(kind: &str) -> usize {
    match kind {
        "zip" => 3,
        "age" | "date" => 4,
        _ => 1,
    }
}

pub fn column_kind(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    let tokens: HashSet<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    for &(hint, kind) in HINTS {
        if tokens.contains(hint) {
            return kind;
        }
    }
    "text"
}

fn parse_year_month(text: &str) -> (Option<u32>, Option<u32>) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i + 4 <= len {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            let year = (bytes[i] - b'0') as u32 * 1000
                + (bytes[i + 1] - b'0') as u32 * 100
                + (bytes[i + 2] - b'0') as u32 * 10
                + (bytes[i + 3] - b'0') as u32;
            let mut month = None;
            let sep = i + 4;
            if sep + 1 < len
                && (bytes[sep] == b'-' || bytes[sep] == b'/')
                && bytes[sep + 1].is_ascii_digit()
            {
                let mut m = (bytes[sep + 1] - b'0') as u32;
                if sep + 2 < len && bytes[sep + 2].is_ascii_digit() {
                    m = m * 10 + (bytes[sep + 2] - b'0') as u32;
                }
                if (1..=12).contains(&m) {
                    month = Some(m);
                }
            }
            return (Some(year), month);
        }
        i += 1;
    }
    (None, None)
}

/// Coarsen one quasi-identifier value. Level 0 keeps the trimmed value.
pub fn generalize(value: &str, kind: &str, level: usize) -> String {
    let text = value.trim();
    if level == 0 || text.is_empty() {
        return text.to_string();
    }
    match kind {
        "zip" => {
            let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
            if level == 1 && digits.len() >= 3 {
                format!("{}**", &digits[..3])
            } else if level == 2 && !digits.is_empty() {
                format!("{}****", &digits[..1])
            } else {
                SUPPRESSED.to_string()
            }
        }
        "age" => {
            let Ok(parsed_f) = text.parse::<f64>() else {
                return SUPPRESSED.to_string();
            };
            if !parsed_f.is_finite() {
                return SUPPRESSED.to_string();
            }
            let age = parsed_f as i64;
            let width: i64 = match level {
                1 => 5,
                2 => 10,
                3 => 20,
                _ => return SUPPRESSED.to_string(),
            };
            let start = age.div_euclid(width) * width;
            format!("{start}-{}", start + width - 1)
        }
        "date" => {
            let (Some(year), month) = parse_year_month(text) else {
                return SUPPRESSED.to_string();
            };
            if level == 1 {
                if let Some(m) = month {
                    return format!("{year:04}-{m:02}");
                }
                return format!("{year:04}");
            }
            if level == 2 {
                return format!("{year:04}");
            }
            if level == 3 {
                let decade = (year / 10) * 10;
                return format!("{decade}s");
            }
            SUPPRESSED.to_string()
        }
        _ => SUPPRESSED.to_string(),
    }
}

/// Pre-intern each column's generalized values at every level `0..=max_level`
/// into dense integer IDs so trial evaluation hashes `Vec<u32>` instead of Strings.
fn build_level_tables(
    rows: &[Vec<String>],
    columns: &[usize],
    kinds: &[&str],
) -> Vec<Vec<Vec<u32>>> {
    let num_rows = rows.len();
    columns
        .iter()
        .enumerate()
        .map(|(ci, &col)| {
            let kind = kinds[ci];
            let max_l = max_level(kind);
            (0..=max_l)
                .map(|lvl| {
                    let mut intern: HashMap<String, u32> = HashMap::new();
                    let mut ids = Vec::with_capacity(num_rows);
                    for row in rows {
                        let raw = row.get(col).map(String::as_str).unwrap_or("");
                        let val = generalize(raw, kind, lvl);
                        let next_id = intern.len() as u32;
                        let id = *intern.entry(val).or_insert(next_id);
                        ids.push(id);
                    }
                    ids
                })
                .collect()
        })
        .collect()
}

fn eval_levels(
    tables: &[Vec<Vec<u32>>],
    levels: &[usize],
    num_rows: usize,
    k: usize,
) -> (usize, usize) {
    let ncols = levels.len();
    let mut counts: HashMap<Vec<u32>, usize> = HashMap::with_capacity(num_rows.min(1024));
    let col_slices: Vec<&[u32]> = tables
        .iter()
        .zip(levels.iter())
        .map(|(col_levels, &lvl)| col_levels[lvl].as_slice())
        .collect();
    let mut key = vec![0u32; ncols];
    for r in 0..num_rows {
        for (slot, col) in key.iter_mut().zip(col_slices.iter()) {
            *slot = col[r];
        }
        if let Some(cnt) = counts.get_mut(&key) {
            *cnt += 1;
        } else {
            counts.insert(key.clone(), 1);
        }
    }
    let min_class = counts.values().copied().min().unwrap_or(0);
    let covered: usize = counts.values().filter(|&&c| c >= k).sum();
    (min_class, covered)
}

/// Greedy level-raising search matching `table_privacy.choose_levels`.
/// Returns `levels` aligned with `columns`.
pub fn choose_levels(
    rows: &[Vec<String>],
    columns: &[usize],
    kinds: &[&str],
    k: usize,
) -> Result<Vec<usize>, String> {
    if k < 2 {
        return Err("k must be at least 2.".to_string());
    }
    let ncols = columns.len();
    let mut levels = vec![0usize; ncols];
    if rows.is_empty() || ncols == 0 {
        return Ok(levels);
    }

    let tables = build_level_tables(rows, columns, kinds);
    let max_levels: Vec<usize> = kinds.iter().map(|kind| max_level(kind)).collect();
    let max_iters: usize = max_levels.iter().sum::<usize>() + 1;
    let num_rows = rows.len();

    for _ in 0..max_iters {
        let (min_class, _) = eval_levels(&tables, &levels, num_rows, k);
        if min_class >= k {
            return Ok(levels);
        }
        let candidates: Vec<usize> = (0..ncols).filter(|&c| levels[c] < max_levels[c]).collect();
        if candidates.is_empty() {
            return Ok(levels);
        }
        let mut best_c = candidates[0];
        let mut best_score: Option<(usize, isize)> = None;
        for &c in &candidates {
            let mut trial = levels.clone();
            trial[c] += 1;
            let (_, covered) = eval_levels(&tables, &trial, num_rows, k);
            let score = (covered, -(trial[c] as isize));
            if best_score.is_none_or(|best| score > best) {
                best_score = Some(score);
                best_c = c;
            }
        }
        levels[best_c] += 1;
    }

    Ok(levels)
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ProsecutorStats {
    pub k_achieved: usize,
    pub k_met: bool,
    pub records: usize,
    pub classes: usize,
    pub min_class_size: usize,
    pub average_prosecutor_risk: Option<f64>,
    pub max_prosecutor_risk: Option<f64>,
    pub records_below_k: usize,
    pub l_diversity: Option<usize>,
    pub t_closeness: Option<f64>,
}

pub fn prosecutor_stats(
    quasi_rows: &[Vec<String>],
    k: usize,
    sensitive: Option<&[String]>,
) -> ProsecutorStats {
    let mut counts: HashMap<&[String], usize> = HashMap::new();
    for row in quasi_rows {
        *counts.entry(row.as_slice()).or_insert(0) += 1;
    }

    let records = quasi_rows.len();
    let classes = counts.len();
    let k_achieved = counts.values().copied().min().unwrap_or(0);
    let k_met = classes > 0 && k_achieved >= k;

    let (average_prosecutor_risk, max_prosecutor_risk) = if records == 0 {
        (None, None)
    } else {
        // Sum over rows of (1 / count[row]) == number of distinct classes!
        let avg = classes as f64 / records as f64;
        let max_r = 1.0 / k_achieved as f64;
        (Some(avg), Some(max_r))
    };

    let records_below_k: usize = counts.values().filter(|&&c| c < k).sum();

    let (l_diversity, t_closeness) = if let Some(sens) = sensitive {
        let mut by_class: HashMap<&[String], Vec<&str>> = HashMap::new();
        for (q, s) in quasi_rows.iter().zip(sens.iter()) {
            by_class.entry(q.as_slice()).or_default().push(s.as_str());
        }
        let mut global_counts: HashMap<&str, usize> = HashMap::new();
        for s in sens {
            *global_counts.entry(s.as_str()).or_insert(0) += 1;
        }
        let total = sens.len().max(1) as f64;
        let mut min_ell: Option<usize> = None;
        let mut max_dist: Option<f64> = None;

        for values in by_class.values() {
            let mut local: HashMap<&str, usize> = HashMap::new();
            for &v in values {
                *local.entry(v).or_insert(0) += 1;
            }
            let ell = local.len();
            min_ell = Some(min_ell.map_or(ell, |cur| cur.min(ell)));

            let n_local = values.len() as f64;
            let mut sum_diff = 0.0f64;
            for (&key, &g_cnt) in &global_counts {
                let l_cnt = local.get(key).copied().unwrap_or(0);
                sum_diff += ((l_cnt as f64 / n_local) - (g_cnt as f64 / total)).abs();
            }
            for (&key, &l_cnt) in &local {
                if !global_counts.contains_key(key) {
                    sum_diff += l_cnt as f64 / n_local;
                }
            }
            let dist = 0.5 * sum_diff;
            max_dist = Some(max_dist.map_or(dist, |cur| cur.max(dist)));
        }
        (min_ell, max_dist)
    } else {
        (None, None)
    };

    ProsecutorStats {
        k_achieved,
        k_met,
        records,
        classes,
        min_class_size: k_achieved,
        average_prosecutor_risk,
        max_prosecutor_risk,
        records_below_k,
        l_diversity,
        t_closeness,
    }
}
