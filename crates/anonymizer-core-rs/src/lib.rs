//! Native Rust kernels for `pdf-anonymizer-core`:
//! - `spans`: SIMD Aho-Corasick span location, O(S log S) overlap resolution,
//!   single-pass replacement, streaming large-file rewrite, deny-list matching,
//!   and placeholder restoration.
//! - `table_privacy`: fast k-anonymity level search, generalization,
//!   prosecutor risk, l-diversity, and t-closeness.
//! - `csv_stream`: constant-memory streaming CSV replacement.

pub mod csv_stream;
pub mod risk;
pub mod spans;
pub mod table_privacy;

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use crate::spans::{
        find_deny_list_hits, locate_spans, pick_non_overlapping, replace_entities,
        replace_entities_file, restore_placeholders_in_text,
    };
    use crate::table_privacy::{choose_levels, column_kind, generalize, prosecutor_stats};

    #[test]
    fn test_spans_longest_wins_even_when_starting_later() {
        let map = HashMap::from([("a bc", "SHORT"), ("bc defg", "LONG")]);
        assert_eq!(
            replace_entities("a bc defg", &["a bc", "bc defg"], &map),
            "a LONG"
        );
    }

    #[test]
    fn test_spans_word_boundary_and_unicode() {
        let text = "Johnson saw John and Müller ($100.00).";
        let map = HashMap::from([
            ("John", "PERSON_1"),
            ("Müller", "PERSON_2"),
            ("$100.00", "AMT_1"),
        ]);
        let out = replace_entities(text, &["John", "Müller", "$100.00"], &map);
        assert_eq!(out, "Johnson saw PERSON_1 and PERSON_2 (AMT_1).");

        let found = locate_spans("John Doe met John.", &["John Doe", "John"]);
        let kept = pick_non_overlapping(found);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].text, "John Doe");
        assert_eq!(kept[1].text, "John");
    }

    #[test]
    fn test_restore_placeholders_with_variations() {
        let map = HashMap::from([
            ("PERSON_1", "John Doe"),
            ("PERSON_10", "Jane Roe"),
            ("EMAIL_1", "john@example.com"),
        ]);
        let (restored, used) = restore_placeholders_in_text(
            "Hi PERSON_1, PERSON_1.v_2, PERSON_10, and EMAIL_1 (not PERSON_100).",
            &map,
        );
        assert_eq!(
            restored,
            "Hi John Doe, John Doe, Jane Roe, and john@example.com (not PERSON_100)."
        );
        assert!(used.contains(&"PERSON_1".to_string()));
        assert!(used.contains(&"PERSON_1.v_2".to_string()));
        assert!(used.contains(&"PERSON_10".to_string()));
        assert!(used.contains(&"EMAIL_1".to_string()));
    }

    #[test]
    fn test_find_deny_list_hits() {
        let existing = HashSet::from(["alice".to_string()]);
        let hits = find_deny_list_hits(
            "Alice works on Project Falcon with Bob.",
            &existing,
            &["alice", "project falcon", "missing", "BOB"],
        );
        assert_eq!(hits, vec!["Project Falcon", "Bob"]);
    }

    #[test]
    fn test_streaming_file_replace() {
        let dir = std::env::temp_dir();
        let src = dir.join("anon_rs_stream_in.txt");
        let dst = dir.join("anon_rs_stream_out.txt");
        let content = "Contact ada@example.com.\n".repeat(10_000);
        std::fs::write(&src, &content).unwrap();

        let map = HashMap::from([("ada@example.com", "EMAIL_1")]);
        let replaced = replace_entities_file(&src, &dst, &["ada@example.com"], &map, 1024).unwrap();
        assert!(replaced > 0);
        let out = std::fs::read_to_string(&dst).unwrap();
        assert_eq!(out, "Contact EMAIL_1.\n".repeat(10_000));
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_file(&dst);
    }

    #[test]
    fn test_table_privacy_generalize_and_choose_levels() {
        assert_eq!(column_kind("Zip_Code"), "zip");
        assert_eq!(generalize("02139", "zip", 1), "021**");
        assert_eq!(generalize("42", "age", 1), "40-44");
        assert_eq!(generalize("1981-04-12", "date", 2), "1981");
        assert_eq!(generalize("F", "categorical", 1), "*");

        let rows = vec![
            vec!["02139".into(), "F".into()],
            vec!["02139".into(), "F".into()],
            vec!["10001".into(), "M".into()],
        ];
        let levels = choose_levels(&rows, &[0, 1], &["zip", "categorical"], 2).unwrap();
        assert_eq!(levels, vec![3, 1]);

        let stats = prosecutor_stats(&rows, 2, Some(&["flu".into(), "cold".into(), "flu".into()]));
        assert_eq!(stats.max_prosecutor_risk, Some(1.0));
        assert_eq!(stats.records_below_k, 1);
        assert_eq!(stats.l_diversity, Some(1));
    }
}
