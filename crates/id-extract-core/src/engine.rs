//! Single-pass multi-pattern scanning engine built on `regex::RegexSet` + `regex::Regex`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};

use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};

use crate::catalog::{
    COUNTRY_ALIASES, COUNTRY_CODES, COUNTRY_PATTERNS, OPT_IN_PATTERNS, PATTERN_COUNTRY_ALIASES,
    PREFERRED_OVER, UNIVERSAL_PATTERNS,
};
use crate::checksums::{has_checksum, passes_checksum, strict_checksum};
use crate::{like_type, Entity, Error, OptInSelection};

const MAX_CACHE_ENTRIES: usize = 64;
const REGEX_SIZE_LIMIT: usize = 32 * 1024 * 1024;

struct CompiledRule {
    entity_type_upper: String,
    regex: Regex,
}

pub struct CompiledEngine {
    ascii_set: Option<RegexSet>,
    ascii_rules: Vec<CompiledRule>,
    unicode_rules: Vec<CompiledRule>,
}

/// Normalize known non-ASCII character classes in bundled patterns so ASCII
/// `\d`, `\w`, `\s`, `\b` remain RE2-identical under `unicode(false)`.
fn normalize_for_ascii_mode(pattern: &str) -> String {
    if pattern.is_ascii() {
        return pattern.to_string();
    }
    // Bundled CURRENCY_AMOUNT uses `[\$€£¥₹₩₽]` alongside ASCII `\d`, `\s`, `\b`.
    pattern.replace("[\\$€£¥₹₩₽]", "(?u:[\\$€£¥₹₩₽])")
}

impl CompiledEngine {
    pub fn compile(rules: &[(String, String)]) -> Self {
        let mut ascii_patterns: Vec<String> = Vec::with_capacity(rules.len());
        let mut ascii_rules: Vec<CompiledRule> = Vec::with_capacity(rules.len());
        let mut unicode_rules: Vec<CompiledRule> = Vec::new();

        for (entity_type, pattern_str) in rules {
            let normalized = normalize_for_ascii_mode(pattern_str);
            let upper = entity_type.to_ascii_uppercase();
            if let Ok(re) = RegexBuilder::new(&normalized)
                .unicode(false)
                .size_limit(REGEX_SIZE_LIMIT)
                .dfa_size_limit(REGEX_SIZE_LIMIT)
                .build()
            {
                ascii_patterns.push(normalized);
                ascii_rules.push(CompiledRule {
                    entity_type_upper: upper,
                    regex: re,
                });
            } else if let Ok(re) = RegexBuilder::new(pattern_str)
                .unicode(true)
                .size_limit(REGEX_SIZE_LIMIT)
                .dfa_size_limit(REGEX_SIZE_LIMIT)
                .build()
            {
                unicode_rules.push(CompiledRule {
                    entity_type_upper: upper,
                    regex: re,
                });
            }
            // Invalid custom regexes are skipped to match Python `extract.py`.
        }

        let ascii_set = if ascii_patterns.is_empty() {
            None
        } else {
            RegexSetBuilder::new(&ascii_patterns)
                .unicode(false)
                .size_limit(REGEX_SIZE_LIMIT)
                .dfa_size_limit(REGEX_SIZE_LIMIT)
                .build()
                .ok()
        };

        Self {
            ascii_set,
            ascii_rules,
            unicode_rules,
        }
    }

    pub fn extract(&self, text: &str) -> Vec<Entity> {
        if text.is_empty() {
            return Vec::new();
        }

        // Raw hits store UTF-8 byte offsets; we convert to Unicode scalar indices once.
        struct RawHit {
            text: String,
            entity_type: String,
            byte_start: usize,
            byte_end: usize,
            score: f64,
        }

        let mut raw_hits: Vec<RawHit> = Vec::new();

        let mut collect_rule = |rule: &CompiledRule| {
            for m in rule.regex.find_iter(text) {
                let matched = m.as_str();
                if matched.trim().is_empty() {
                    continue;
                }
                let mut kind = rule.entity_type_upper.clone();
                let score = if has_checksum(&kind) {
                    if passes_checksum(&kind, matched) {
                        0.95
                    } else if strict_checksum(&kind) {
                        continue;
                    } else {
                        kind = like_type(&kind);
                        0.55
                    }
                } else {
                    0.85
                };
                raw_hits.push(RawHit {
                    text: matched.to_string(),
                    entity_type: kind,
                    byte_start: m.start(),
                    byte_end: m.end(),
                    score,
                });
            }
        };

        if let Some(ref set) = self.ascii_set {
            let matches = set.matches(text);
            if matches.matched_any() {
                for idx in matches.iter() {
                    collect_rule(&self.ascii_rules[idx]);
                }
            }
        } else {
            for rule in &self.ascii_rules {
                collect_rule(rule);
            }
        }

        for rule in &self.unicode_rules {
            collect_rule(rule);
        }

        if raw_hits.is_empty() {
            return Vec::new();
        }

        let entities: Vec<Entity> = if text.is_ascii() {
            raw_hits
                .into_iter()
                .map(|h| Entity {
                    base_form: h.text.clone(),
                    text: h.text,
                    entity_type: h.entity_type,
                    start: h.byte_start,
                    end: h.byte_end,
                    score: h.score,
                    source: "regex".to_string(),
                })
                .collect()
        } else {
            let mut offsets: Vec<usize> = Vec::with_capacity(raw_hits.len() * 2);
            for h in &raw_hits {
                offsets.push(h.byte_start);
                offsets.push(h.byte_end);
            }
            offsets.sort_unstable();
            offsets.dedup();
            let byte_to_char = map_byte_offsets_to_chars(text, &offsets);
            raw_hits
                .into_iter()
                .map(|h| {
                    let start = byte_to_char[&h.byte_start];
                    let end = byte_to_char[&h.byte_end];
                    Entity {
                        base_form: h.text.clone(),
                        text: h.text,
                        entity_type: h.entity_type,
                        start,
                        end,
                        score: h.score,
                        source: "regex".to_string(),
                    }
                })
                .collect()
        };

        drop_broader_labels(entities)
    }
}

fn map_byte_offsets_to_chars(text: &str, sorted_offsets: &[usize]) -> HashMap<usize, usize> {
    let mut map = HashMap::with_capacity(sorted_offsets.len());
    let mut target_idx = 0;
    let total_targets = sorted_offsets.len();
    let mut char_idx = 0usize;

    for (byte_idx, _) in text.char_indices() {
        while target_idx < total_targets && sorted_offsets[target_idx] == byte_idx {
            map.insert(byte_idx, char_idx);
            target_idx += 1;
        }
        if target_idx == total_targets {
            return map;
        }
        char_idx += 1;
    }

    while target_idx < total_targets {
        map.insert(sorted_offsets[target_idx], char_idx);
        target_idx += 1;
    }
    map
}

fn drop_broader_labels(entities: Vec<Entity>) -> Vec<Entity> {
    let mut by_span: HashMap<(usize, usize), HashSet<&str>> = HashMap::new();
    for ent in &entities {
        by_span
            .entry((ent.start, ent.end))
            .or_default()
            .insert(ent.entity_type.as_str());
    }

    let mut dropped: HashMap<(usize, usize), HashSet<&'static str>> = HashMap::new();
    for (&span, types) in &by_span {
        for &(winner, broader) in PREFERRED_OVER {
            if types.contains(winner) {
                for &loser in broader {
                    if types.contains(loser) {
                        dropped.entry(span).or_default().insert(loser);
                    }
                }
            }
        }
    }

    if dropped.is_empty() {
        return entities;
    }

    entities
        .into_iter()
        .filter(|ent| {
            dropped
                .get(&(ent.start, ent.end))
                .is_none_or(|losers| !losers.contains(ent.entity_type.as_str()))
        })
        .collect()
}

pub fn normalize_country(code: &str) -> String {
    let upper = code.trim().to_ascii_uppercase();
    for &(alias, canonical) in COUNTRY_ALIASES {
        if upper == alias {
            return canonical.to_string();
        }
    }
    upper
}

pub fn pattern_country(key: &str) -> Option<String> {
    let upper = key.to_ascii_uppercase();
    for &(alias, code) in PATTERN_COUNTRY_ALIASES {
        if upper == alias {
            return Some(code.to_string());
        }
    }
    let suffix = upper.rsplit('_').next().unwrap_or("");
    if COUNTRY_CODES.contains(&suffix) {
        return Some(suffix.to_string());
    }
    None
}

pub fn available_countries() -> Vec<String> {
    COUNTRY_PATTERNS
        .iter()
        .map(|&(code, _)| code.to_string())
        .collect()
}

pub fn available_opt_in() -> Vec<String> {
    let mut keys: Vec<String> = OPT_IN_PATTERNS
        .iter()
        .map(|item| item.key.to_string())
        .collect();
    keys.sort();
    keys
}

pub fn resolve_countries(countries: Option<&[&str]>) -> Result<Option<BTreeSet<String>>, Error> {
    let Some(items) = countries else {
        return Ok(None);
    };
    let mut wanted = BTreeSet::new();
    for raw in items {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let norm = normalize_country(trimmed);
        if norm == "ALL" {
            return Ok(None);
        }
        wanted.insert(norm);
    }
    if wanted.is_empty() {
        return Ok(None);
    }
    let unknown: Vec<String> = wanted
        .iter()
        .filter(|c| !COUNTRY_CODES.contains(&c.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Err(Error::UnknownCountry(format!(
            "Unknown country code(s): {}. Use ISO-2 codes such as US, GB, FR (UK is accepted as GB).",
            unknown.join(", ")
        )));
    }
    Ok(Some(wanted))
}

pub fn resolve_opt_in_patterns(
    opt_in: &OptInSelection,
    countries: Option<&BTreeSet<String>>,
) -> Result<Vec<(String, String)>, Error> {
    match opt_in {
        OptInSelection::None => Ok(Vec::new()),
        OptInSelection::AllSelective => {
            let mut out = Vec::new();
            for item in OPT_IN_PATTERNS {
                if !item.selective {
                    continue;
                }
                let ok = match countries {
                    None => true,
                    Some(wanted) => item.countries.iter().any(|c| wanted.contains(*c)),
                };
                if ok {
                    out.push((item.key.to_string(), item.pattern.to_string()));
                }
            }
            Ok(out)
        }
        OptInSelection::Named(names) => {
            let mut unknown = Vec::new();
            let mut chosen = Vec::new();
            for raw in names {
                let key = raw.trim().to_ascii_uppercase();
                if key.is_empty() {
                    continue;
                }
                if key == "ALL" {
                    return resolve_opt_in_patterns(&OptInSelection::AllSelective, countries);
                }
                if let Some(item) = OPT_IN_PATTERNS.iter().find(|it| it.key == key) {
                    chosen.push((item.key.to_string(), item.pattern.to_string()));
                } else {
                    unknown.push(key);
                }
            }
            if !unknown.is_empty() {
                return Err(Error::UnknownOptIn(format!(
                    "Unknown opt-in key(s): {}. Use available_opt_in() or 'all'.",
                    unknown.join(", ")
                )));
            }
            Ok(chosen)
        }
    }
}

pub fn patterns(
    countries: Option<&[&str]>,
    opt_in: &OptInSelection,
) -> Result<Vec<(String, String)>, Error> {
    let wanted = resolve_countries(countries)?;
    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();

    let mut insert = |k: &str, v: &str| {
        if !merged.contains_key(k) {
            order.push(k.to_string());
        }
        merged.insert(k.to_string(), v.to_string());
    };

    for &(k, v) in UNIVERSAL_PATTERNS {
        insert(k, v);
    }

    match &wanted {
        None => {
            for &(_, pats) in COUNTRY_PATTERNS {
                for &(k, v) in pats {
                    insert(k, v);
                }
            }
        }
        Some(codes) => {
            for &(code, pats) in COUNTRY_PATTERNS {
                if codes.contains(code) {
                    for &(k, v) in pats {
                        insert(k, v);
                    }
                }
            }
        }
    }

    for (k, v) in resolve_opt_in_patterns(opt_in, wanted.as_ref())? {
        insert(&k, &v);
    }

    Ok(order
        .into_iter()
        .filter_map(|k| merged.remove(&k).map(|v| (k, v)))
        .collect())
}

type RuleList = Vec<(String, String)>;
type EngineMap = HashMap<RuleList, Arc<CompiledEngine>>;

fn engine_cache() -> &'static RwLock<EngineMap> {
    static CACHE: OnceLock<RwLock<EngineMap>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn cached_engine(rules: &[(String, String)]) -> Arc<CompiledEngine> {
    let key: Vec<(String, String)> = rules.to_vec();
    if let Ok(guard) = engine_cache().read() {
        if let Some(engine) = guard.get(&key) {
            return Arc::clone(engine);
        }
    }
    let compiled = Arc::new(CompiledEngine::compile(&key));
    if let Ok(mut guard) = engine_cache().write() {
        if guard.len() >= MAX_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&compiled));
    }
    compiled
}
