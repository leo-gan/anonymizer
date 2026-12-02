//! Linkage-risk scoring for already-masked text, matching `pdf_anonymizer_core.risk`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

const QUASI_TYPES: &[&str] = &[
    "PERSON",
    "JOB_TITLE",
    "ORGANIZATION",
    "LOCATION",
    "ADDRESS",
    "DATE",
    "DATE_ISO",
    "AGE",
    "INDIRECT",
];

const IDENTITY_CORE: &[&str] = &[
    "PERSON",
    "JOB_TITLE",
    "ORGANIZATION",
    "LOCATION",
    "ADDRESS",
    "INDIRECT",
];

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RiskWindow {
    pub level: String,
    pub types: Vec<String>,
    pub placeholders: Vec<String>,
    pub excerpt: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RiskReport {
    pub overall: String,
    pub window_count: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub windows: Vec<RiskWindow>,
    pub rewritten: bool,
}

fn placeholder_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b([A-Z][A-Z0-9_]*_[0-9]+(?:\.v_[0-9]+)?)\b").unwrap())
}

fn paragraph_split_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\n\s*\n").unwrap())
}

pub fn looks_like_placeholder(text: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[A-Z_]+_[0-9]+(?:\.v_[0-9]+)?$").unwrap());
    let trimmed = text.trim();
    !trimmed.is_empty() && re.is_match(trimmed)
}

pub fn placeholder_type(token: &str) -> String {
    let base = token.split(".v_").next().unwrap_or(token);
    if let Some((name, maybe_num)) = base.rsplit_once('_') {
        if !maybe_num.is_empty() && maybe_num.bytes().all(|b| b.is_ascii_digit()) {
            return name.to_string();
        }
    }
    base.to_string()
}

fn windows(text: &str) -> Vec<String> {
    let parts: Vec<&str> = paragraph_split_regex()
        .split(text)
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return if text.trim().is_empty() {
            Vec::new()
        } else {
            vec![text.to_string()]
        };
    }
    let mut out = Vec::new();
    for part in parts {
        let chars: Vec<char> = part.chars().collect();
        if chars.len() <= 800 {
            out.push(part.to_string());
            continue;
        }
        let mut i = 0;
        while i < chars.len() {
            let end = (i + 800).min(chars.len());
            let chunk: String = chars[i..end].iter().collect();
            let trimmed = chunk.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            i += 600;
        }
    }
    out
}

fn level_rank(level: &str) -> u8 {
    match level {
        "high" => 3,
        "medium" => 2,
        _ => 1,
    }
}

fn score_types(types: &[String]) -> (&'static str, &'static str) {
    let present: HashSet<&str> = types.iter().map(String::as_str).collect();
    let quasi: HashSet<&str> = present
        .iter()
        .copied()
        .filter(|t| QUASI_TYPES.contains(t))
        .collect();
    let core: HashSet<&str> = present
        .iter()
        .copied()
        .filter(|t| IDENTITY_CORE.contains(t))
        .collect();

    if quasi.contains("INDIRECT") {
        return (
            "high",
            "A nameless phrase that still points to one person sits in this passage.",
        );
    }
    if quasi.contains("JOB_TITLE") && quasi.contains("ORGANIZATION") && quasi.contains("LOCATION") {
        return (
            "high",
            "A job, a company, and a place sit together (the 'CEO of Tesla in Austin' pattern).",
        );
    }
    if quasi.contains("PERSON") && quasi.contains("ORGANIZATION") && quasi.contains("LOCATION") {
        return ("high", "A person, a company, and a place sit together.");
    }
    if quasi.contains("PERSON") && quasi.contains("JOB_TITLE") && quasi.contains("ORGANIZATION") {
        return ("high", "A person, a job, and a company sit together.");
    }
    if core.len() >= 3 {
        return (
            "high",
            "Three or more identity clues sit in the same passage.",
        );
    }
    if core.len() >= 2
        || (quasi.contains("PERSON")
            && (quasi.contains("DATE") || quasi.contains("DATE_ISO") || quasi.contains("AGE")))
    {
        return ("medium", "Two identity clues sit in the same passage.");
    }
    if !quasi.is_empty() {
        return ("low", "Only one kind of identity clue is in this passage.");
    }
    ("low", "No identity-clue combination in this passage.")
}

pub fn assess_linkage_risk(text: &str) -> RiskReport {
    let re = placeholder_regex();
    let mut findings: Vec<RiskWindow> = Vec::new();
    let mut overall = "low";

    for excerpt in windows(text) {
        let tokens: Vec<String> = re
            .captures_iter(&excerpt)
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
            .collect();
        if tokens.is_empty() {
            continue;
        }
        let type_set: BTreeSet<String> = tokens.iter().map(|t| placeholder_type(t)).collect();
        let types: Vec<String> = type_set.into_iter().collect();
        let quasi_here: Vec<String> = types
            .iter()
            .filter(|t| QUASI_TYPES.contains(&t.as_str()))
            .cloned()
            .collect();
        if quasi_here.is_empty() {
            continue;
        }
        let (level, reason) = score_types(&types);
        if level_rank(level) > level_rank(overall) {
            overall = level;
        }
        let placeholders: Vec<String> = tokens
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let chars: Vec<char> = excerpt.chars().collect();
        let short_excerpt = if chars.len() <= 280 {
            excerpt
        } else {
            let mut s: String = chars[..277].iter().collect();
            s.push_str("...");
            s
        };
        findings.push(RiskWindow {
            level: level.to_string(),
            types: quasi_here,
            placeholders,
            excerpt: short_excerpt,
            reason: reason.to_string(),
        });
    }

    let mut combo_counts: HashMap<Vec<String>, usize> = HashMap::new();
    for f in &findings {
        *combo_counts.entry(f.placeholders.clone()).or_insert(0) += 1;
    }
    for f in &mut findings {
        if combo_counts.get(&f.placeholders).copied().unwrap_or(0) == 1 && f.types.len() >= 2 {
            if level_rank(&f.level) < level_rank("medium") {
                f.level = "medium".to_string();
                f.reason =
                    "This mix of clues appears only once, so it is easier to pin on one person."
                        .to_string();
            }
            if level_rank(&f.level) > level_rank(overall) {
                overall = if f.level == "high" { "high" } else { "medium" };
            }
        }
    }

    let high_count = findings.iter().filter(|f| f.level == "high").count();
    let medium_count = findings.iter().filter(|f| f.level == "medium").count();
    let low_count = findings.iter().filter(|f| f.level == "low").count();

    RiskReport {
        overall: overall.to_string(),
        window_count: findings.len(),
        high_count,
        medium_count,
        low_count,
        windows: findings,
        rewritten: false,
    }
}
