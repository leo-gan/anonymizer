//! Multi-needle word-boundary span matching, O(S log S) overlap resolution,
//! single-pass UTF-8 replacement, and streaming file scrubbing.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteSpan {
    pub start: usize,
    pub end: usize,
    pub text_idx: usize,
    pub char_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharSpan {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[inline]
pub fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn check_boundaries_with_prev(
    text: &str,
    start: usize,
    end: usize,
    check_left: bool,
    check_right: bool,
    prev_char_before_text: Option<char>,
) -> bool {
    if check_left {
        let prev = if start > 0 {
            text[..start].chars().next_back()
        } else {
            prev_char_before_text
        };
        if prev.is_some_and(is_word_char) {
            return false;
        }
    }
    if check_right && end < text.len() {
        if let Some(next) = text[end..].chars().next() {
            if is_word_char(next) {
                return false;
            }
        }
    }
    true
}

fn dedup_non_empty<'a>(entity_texts: &[&'a str]) -> Vec<&'a str> {
    let mut seen: HashSet<&'a str> = HashSet::with_capacity(entity_texts.len());
    let mut unique: Vec<&'a str> = Vec::with_capacity(entity_texts.len());
    for &t in entity_texts {
        if !t.is_empty() && seen.insert(t) {
            unique.push(t);
        }
    }
    unique
}

fn build_ac(patterns: &[&str]) -> Option<AhoCorasick> {
    if patterns.is_empty() {
        return None;
    }
    AhoCorasickBuilder::new()
        .match_kind(MatchKind::Standard)
        .build(patterns)
        .ok()
}

fn locate_byte_spans(text: &str, unique: &[&str]) -> Vec<ByteSpan> {
    locate_byte_spans_with_prev(text, unique, None)
}

fn locate_byte_spans_with_prev(
    text: &str,
    unique: &[&str],
    prev_char: Option<char>,
) -> Vec<ByteSpan> {
    if text.is_empty() || unique.is_empty() {
        return Vec::new();
    }
    let Some(ac) = build_ac(unique) else {
        return Vec::new();
    };

    let flags: Vec<(bool, bool, usize)> = unique
        .iter()
        .map(|s| {
            let left = s.chars().next().is_some_and(is_word_char);
            let right = s.chars().next_back().is_some_and(is_word_char);
            let char_len = s.chars().count();
            (left, right, char_len)
        })
        .collect();

    // Prevent self-overlap for identical pattern IDs (matching Python finditer/str.find).
    let mut last_end_by_pid = vec![0usize; unique.len()];
    let mut spans = Vec::new();

    for m in ac.find_overlapping_iter(text) {
        let pid = m.pattern().as_usize();
        let start = m.start();
        let end = m.end();
        if start < last_end_by_pid[pid] {
            continue;
        }
        let (check_left, check_right, char_len) = flags[pid];
        if check_boundaries_with_prev(text, start, end, check_left, check_right, prev_char) {
            last_end_by_pid[pid] = end;
            spans.push(ByteSpan {
                start,
                end,
                text_idx: pid,
                char_len,
            });
        }
    }
    spans
}

fn pick_non_overlapping_bytes(mut spans: Vec<ByteSpan>) -> Vec<ByteSpan> {
    if spans.len() <= 1 {
        return spans;
    }
    // Longest char length first; tie-break by earliest start.
    spans.sort_unstable_by(|a, b| {
        b.char_len
            .cmp(&a.char_len)
            .then_with(|| a.start.cmp(&b.start))
    });

    let mut taken: BTreeMap<usize, usize> = BTreeMap::new();
    let mut accepted = Vec::with_capacity(spans.len());

    for span in spans {
        if let Some((_, &prev_end)) = taken.range(..=span.start).next_back() {
            if prev_end > span.start {
                continue;
            }
        }
        if let Some((&next_start, _)) = taken.range(span.start..).next() {
            if next_start < span.end {
                continue;
            }
        }
        taken.insert(span.start, span.end);
        accepted.push(span);
    }
    accepted
}

fn map_byte_offsets_to_chars(text: &str, sorted_offsets: &[usize]) -> HashMap<usize, usize> {
    let mut map = HashMap::with_capacity(sorted_offsets.len());
    let mut target_idx = 0usize;
    let total = sorted_offsets.len();
    let mut char_idx = 0usize;

    for (byte_idx, _) in text.char_indices() {
        while target_idx < total && sorted_offsets[target_idx] == byte_idx {
            map.insert(byte_idx, char_idx);
            target_idx += 1;
        }
        if target_idx == total {
            return map;
        }
        char_idx += 1;
    }
    while target_idx < total {
        map.insert(sorted_offsets[target_idx], char_idx);
        target_idx += 1;
    }
    map
}

/// Find every bounded occurrence of each entity text in `text`, returning Unicode char offsets.
pub fn locate_spans(text: &str, entity_texts: &[&str]) -> Vec<CharSpan> {
    let unique = dedup_non_empty(entity_texts);
    let raw = locate_byte_spans(text, &unique);
    if raw.is_empty() {
        return Vec::new();
    }
    if text.is_ascii() {
        raw.into_iter()
            .map(|s| CharSpan {
                start: s.start,
                end: s.end,
                text: unique[s.text_idx].to_string(),
            })
            .collect()
    } else {
        let mut offsets = Vec::with_capacity(raw.len() * 2);
        for s in &raw {
            offsets.push(s.start);
            offsets.push(s.end);
        }
        offsets.sort_unstable();
        offsets.dedup();
        let b2c = map_byte_offsets_to_chars(text, &offsets);
        raw.into_iter()
            .map(|s| CharSpan {
                start: b2c[&s.start],
                end: b2c[&s.end],
                text: unique[s.text_idx].to_string(),
            })
            .collect()
    }
}

/// Keep longest non-overlapping char spans; ties broken by earliest start.
pub fn pick_non_overlapping(mut spans: Vec<CharSpan>) -> Vec<CharSpan> {
    if spans.len() <= 1 {
        return spans;
    }
    spans.sort_unstable_by(|a, b| {
        (b.end - b.start)
            .cmp(&(a.end - a.start))
            .then_with(|| a.start.cmp(&b.start))
    });
    let mut taken: BTreeMap<usize, usize> = BTreeMap::new();
    let mut accepted = Vec::with_capacity(spans.len());
    for span in spans {
        if let Some((_, &prev_end)) = taken.range(..=span.start).next_back() {
            if prev_end > span.start {
                continue;
            }
        }
        if let Some((&next_start, _)) = taken.range(span.start..).next() {
            if next_start < span.end {
                continue;
            }
        }
        taken.insert(span.start, span.end);
        accepted.push(span);
    }
    accepted
}

/// Locate, resolve overlaps longest-first, and replace in a single UTF-8 pass.
pub fn replace_entities(
    full_text: &str,
    entity_texts: &[&str],
    mapping: &HashMap<&str, &str>,
) -> String {
    if full_text.is_empty() || entity_texts.is_empty() {
        return full_text.to_string();
    }
    let unique = dedup_non_empty(entity_texts);
    if unique.is_empty() {
        return full_text.to_string();
    }
    let raw = locate_byte_spans(full_text, &unique);
    if raw.is_empty() {
        return full_text.to_string();
    }
    let mut accepted = pick_non_overlapping_bytes(raw);
    accepted.sort_unstable_by_key(|s| s.start);

    let mut out = String::with_capacity(full_text.len());
    let mut cursor = 0usize;
    let mut replaced_any = false;
    for span in accepted {
        if span.start < cursor {
            continue;
        }
        if let Some(&replacement) = mapping.get(unique[span.text_idx]) {
            out.push_str(&full_text[cursor..span.start]);
            out.push_str(replacement);
            cursor = span.end;
            replaced_any = true;
        }
    }
    if !replaced_any {
        return full_text.to_string();
    }
    out.push_str(&full_text[cursor..]);
    out
}

/// Stream a large UTF-8 file from `in_path` to `out_path`, replacing entity spans
/// with bounded memory (`~chunk_bytes` instead of loading the whole file).
pub fn replace_entities_file(
    in_path: &Path,
    out_path: &Path,
    entity_texts: &[&str],
    mapping: &HashMap<&str, &str>,
    chunk_bytes: usize,
) -> io::Result<usize> {
    let unique = dedup_non_empty(entity_texts);
    let mut reader = BufReader::new(File::open(in_path)?);
    let mut writer = BufWriter::new(File::create(out_path)?);

    if unique.is_empty() {
        let mut buf = vec![0u8; chunk_bytes.max(64 * 1024)];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n])?;
        }
        writer.flush()?;
        return Ok(0);
    }

    let max_entity_bytes = unique.iter().map(|s| s.len()).max().unwrap_or(0);
    // Keep > 2*max_entity_bytes of lookahead so any overlapping longer entity
    // starting right before the flush boundary is fully visible inside `carry`.
    let overlap_guard = max_entity_bytes.saturating_mul(2).saturating_add(16);
    let read_size = chunk_bytes.max(overlap_guard * 4).max(64 * 1024);

    let mut raw_buf = vec![0u8; read_size];
    let mut pending_bytes: Vec<u8> = Vec::new();
    let mut carry = String::new();
    let mut prev_char: Option<char> = None;
    let mut total_replacements = 0usize;

    loop {
        let n = reader.read(&mut raw_buf)?;
        let eof = n == 0;
        if n > 0 {
            pending_bytes.extend_from_slice(&raw_buf[..n]);
        }

        // Split valid UTF-8 prefix from any incomplete trailing multibyte sequence.
        let valid_len = match std::str::from_utf8(&pending_bytes) {
            Ok(_) => pending_bytes.len(),
            Err(err) => {
                if err.error_len().is_none() && !eof {
                    err.valid_up_to()
                } else {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, err));
                }
            }
        };

        if valid_len > 0 {
            let chunk_str = std::str::from_utf8(&pending_bytes[..valid_len])
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            carry.push_str(chunk_str);
            pending_bytes.drain(..valid_len);
        }

        if carry.is_empty() && eof {
            break;
        }

        if !eof && carry.len() <= overlap_guard * 2 {
            continue;
        }

        let raw = locate_byte_spans_with_prev(&carry, &unique, prev_char);
        let mut accepted = pick_non_overlapping_bytes(raw);
        accepted.sort_unstable_by_key(|s| s.start);

        let mut flush_limit = if eof {
            carry.len()
        } else {
            let mut cut = carry.len().saturating_sub(overlap_guard);
            while cut > 0 && !carry.is_char_boundary(cut) {
                cut -= 1;
            }
            cut
        };

        if !eof {
            // Do not cut through a span that straddles `flush_limit`.
            for span in &accepted {
                if span.start < flush_limit && span.end > flush_limit {
                    flush_limit = span.start;
                    break;
                }
            }
        }

        let mut cursor = 0usize;
        for span in accepted {
            if span.end > flush_limit {
                break;
            }
            if span.start < cursor {
                continue;
            }
            if let Some(&replacement) = mapping.get(unique[span.text_idx]) {
                writer.write_all(&carry.as_bytes()[cursor..span.start])?;
                writer.write_all(replacement.as_bytes())?;
                cursor = span.end;
                total_replacements += 1;
            }
        }
        writer.write_all(&carry.as_bytes()[cursor..flush_limit])?;
        if flush_limit > 0 {
            prev_char = carry[..flush_limit].chars().next_back();
            carry.drain(..flush_limit);
        }

        if eof {
            break;
        }
    }

    writer.flush()?;
    Ok(total_replacements)
}

/// Find first case-insensitive match in `text` for each deny-list phrase not in `existing_lower`.
/// Returns matched substrings in the original casing from `text`, preserving phrase order.
pub fn find_deny_list_hits(
    text: &str,
    existing_lower: &HashSet<String>,
    phrases: &[&str],
) -> Vec<String> {
    if text.is_empty() || phrases.is_empty() {
        return Vec::new();
    }

    let mut seen_lower: HashSet<String> = existing_lower.clone();
    let mut candidate_phrases: Vec<(&str, String)> = Vec::new();
    for &p in phrases {
        if p.is_empty() {
            continue;
        }
        let lower = p.to_lowercase();
        if seen_lower.contains(&lower) {
            continue;
        }
        candidate_phrases.push((p, lower));
    }
    if candidate_phrases.is_empty() {
        return Vec::new();
    }

    let all_ascii = text.is_ascii() && candidate_phrases.iter().all(|(p, _)| p.is_ascii());
    let mut first_hit_by_idx: Vec<Option<String>> = vec![None; candidate_phrases.len()];

    if all_ascii {
        let needles: Vec<&str> = candidate_phrases.iter().map(|(p, _)| *p).collect();
        if let Ok(ac) = AhoCorasickBuilder::new()
            .ascii_case_insensitive(true)
            .match_kind(MatchKind::Standard)
            .build(&needles)
        {
            for m in ac.find_overlapping_iter(text) {
                let idx = m.pattern().as_usize();
                if first_hit_by_idx[idx].is_none() {
                    first_hit_by_idx[idx] = Some(text[m.start()..m.end()].to_string());
                }
            }
        }
    } else {
        // Unicode fallback: preserve exact substring from original text via lowercase char scan.
        let text_lower = text.to_lowercase();
        let lower_needles: Vec<&str> = candidate_phrases.iter().map(|(_, l)| l.as_str()).collect();
        if let Ok(ac) = AhoCorasickBuilder::new()
            .match_kind(MatchKind::Standard)
            .build(&lower_needles)
        {
            for m in ac.find_overlapping_iter(&text_lower) {
                let idx = m.pattern().as_usize();
                if first_hit_by_idx[idx].is_none() {
                    // Best-effort slice when byte lengths match (true for almost all Unicode);
                    // otherwise return the candidate phrase itself.
                    let found = if text.len() == text_lower.len()
                        && text.is_char_boundary(m.start())
                        && text.is_char_boundary(m.end())
                    {
                        text[m.start()..m.end()].to_string()
                    } else {
                        candidate_phrases[idx].0.to_string()
                    };
                    first_hit_by_idx[idx] = Some(found);
                }
            }
        }
    }

    let mut hits = Vec::new();
    for (idx, maybe_found) in first_hit_by_idx.into_iter().enumerate() {
        if let Some(found) = maybe_found {
            let lower = found.to_lowercase();
            if seen_lower.insert(lower) {
                hits.push(found);
            }
        } else {
            let _ = idx;
        }
    }
    hits
}

/// Replace longest-first `\bPLACEHOLDER(?:\.v_\d+)?\b` tokens in a single pass.
/// Returns `(restored_text, used_placeholders)`.
pub fn restore_placeholders_in_text(
    text: &str,
    placeholder_to_original: &HashMap<&str, &str>,
) -> (String, Vec<String>) {
    if text.is_empty() || placeholder_to_original.is_empty() {
        return (text.to_string(), Vec::new());
    }

    let mut keys: Vec<&str> = placeholder_to_original
        .keys()
        .copied()
        .filter(|k| !k.is_empty())
        .collect();
    if keys.is_empty() {
        return (text.to_string(), Vec::new());
    }
    // Sort longest first so longer placeholder keys win at equal start positions.
    keys.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    let Some(ac) = build_ac(&keys) else {
        return (text.to_string(), Vec::new());
    };

    // Match candidates: (start, end, key_idx). Check `\b(KEY)(?:\.v_\d+)?\b`.
    let mut candidates: Vec<(usize, usize, usize)> = Vec::new();
    for m in ac.find_overlapping_iter(text) {
        let start = m.start();
        let mut end = m.end();
        let pid = m.pattern().as_usize();
        let key = keys[pid];

        let left_word = key.chars().next().is_some_and(is_word_char);
        if left_word && start > 0 {
            if let Some(prev) = text[..start].chars().next_back() {
                if is_word_char(prev) {
                    continue;
                }
            }
        }

        // Optional `.v_\d+` suffix
        let rest = &text[end..];
        if let Some(after_v) = rest.strip_prefix(".v_") {
            let digits_len = after_v.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digits_len > 0 {
                end += 3 + digits_len;
            }
        }

        // Right `\b` check (always active because either key ends in word char or `.v_\d+` ends in digit)
        let last_ch_is_word = text[..end].chars().next_back().is_some_and(is_word_char);
        if last_ch_is_word && end < text.len() {
            if let Some(next) = text[end..].chars().next() {
                if is_word_char(next) {
                    continue;
                }
            }
        }

        candidates.push((start, end, pid));
    }

    if candidates.is_empty() {
        return (text.to_string(), Vec::new());
    }

    // Leftmost, then longest (matching Python's `\b(longest|...|shortest)(?:\.v_\d+)?\b`).
    candidates.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut out = String::with_capacity(text.len());
    let mut used: HashSet<String> = HashSet::new();
    let mut cursor = 0usize;

    for (start, end, pid) in candidates {
        if start < cursor {
            continue;
        }
        let full_match = &text[start..end];
        let base_key = keys[pid];
        if let Some(&orig) = placeholder_to_original.get(base_key) {
            out.push_str(&text[cursor..start]);
            out.push_str(orig);
            used.insert(full_match.to_string());
            cursor = end;
        }
    }

    out.push_str(&text[cursor..]);
    let mut used_vec: Vec<String> = used.into_iter().collect();
    used_vec.sort();
    (out, used_vec)
}
