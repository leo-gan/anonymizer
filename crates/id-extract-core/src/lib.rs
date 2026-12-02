//! `id-extract-core`: ReDoS-safe linear-time structured PII and identifier detector
//! across 38 countries with 26 check-digit validators.

pub mod catalog;
pub mod checksums;
pub mod engine;

use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub use checksums::{
    has_checksum, luhn_ok, passes_checksum, strict_checksum, verhoeff_ok, ALL_CHECKSUM_TYPES,
    STRICT_CHECKSUMS,
};
pub use engine::{
    available_countries, available_opt_in, normalize_country, pattern_country, patterns,
    resolve_countries, CompiledEngine,
};

pub const LIKE_SUFFIX: &str = "_LIKE";

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Entity {
    pub text: String,
    #[cfg_attr(feature = "serde", serde(rename = "type"))]
    pub entity_type: String,
    pub base_form: String,
    pub start: usize,
    pub end: usize,
    pub score: f64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OptInSelection {
    #[default]
    None,
    AllSelective,
    Named(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnknownCountry(String),
    UnknownOptIn(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownCountry(msg) | Error::UnknownOptIn(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for Error {}

pub fn like_type(entity_type: &str) -> String {
    format!("{}{}", entity_type.to_ascii_uppercase(), LIKE_SUFFIX)
}

pub fn parent_type(entity_type: &str) -> String {
    let upper = entity_type.to_ascii_uppercase();
    if upper.ends_with(LIKE_SUFFIX) && upper.len() > LIKE_SUFFIX.len() {
        upper[..upper.len() - LIKE_SUFFIX.len()].to_string()
    } else {
        upper
    }
}

pub fn type_matches_filter(entity_type: &str, allowed: &[&str]) -> bool {
    let upper = entity_type.to_ascii_uppercase();
    let parent = parent_type(&upper);
    for raw in allowed {
        let item = raw.to_ascii_uppercase();
        if upper == item || parent == item {
            return true;
        }
        let prefix = format!("{item}_");
        let suffix = format!("_{item}");
        if upper.starts_with(&prefix)
            || parent.starts_with(&prefix)
            || upper.ends_with(&suffix)
            || parent.ends_with(&suffix)
        {
            return true;
        }
    }
    false
}

/// Scan `text` using bundled country and opt-in pattern catalogs.
pub fn extract(
    text: &str,
    countries: Option<&[&str]>,
    opt_in: &OptInSelection,
) -> Result<Vec<Entity>, Error> {
    let rules = patterns(countries, opt_in)?;
    let engine = engine::cached_engine(&rules);
    Ok(engine.extract(text))
}

/// Scan `text` using a caller-supplied `(entity_type, pattern)` sequence.
pub fn extract_custom(text: &str, custom_patterns: &[(String, String)]) -> Vec<Entity> {
    let engine = engine::cached_engine(custom_patterns);
    engine.extract(text)
}

/// Batch-scan multiple texts using bundled country and opt-in catalogs.
pub fn extract_many<S: AsRef<str>>(
    texts: &[S],
    countries: Option<&[&str]>,
    opt_in: &OptInSelection,
) -> Result<Vec<Vec<Entity>>, Error> {
    let rules = patterns(countries, opt_in)?;
    let engine = engine::cached_engine(&rules);
    Ok(texts.iter().map(|t| engine.extract(t.as_ref())).collect())
}

/// Batch-scan multiple texts using caller-supplied patterns.
pub fn extract_many_custom<S: AsRef<str>>(
    texts: &[S],
    custom_patterns: &[(String, String)],
) -> Vec<Vec<Entity>> {
    let engine = engine::cached_engine(custom_patterns);
    texts.iter().map(|t| engine.extract(t.as_ref())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn types_of(ents: &[Entity]) -> HashSet<&str> {
        ents.iter().map(|e| e.entity_type.as_str()).collect()
    }

    #[test]
    fn test_default_extract_all_countries() {
        let text = "Card 4111111111111111 and SSN 123-45-6789 and NINO AB123456C";
        let ents = extract(text, None, &OptInSelection::None).unwrap();
        let types = types_of(&ents);
        assert!(types.contains("CREDIT_CARD"));
        assert!(types.contains("SSN_US") || types.contains("SSN"));
        assert!(types.contains("NINO_GB"));
    }

    #[test]
    fn test_country_filter_and_uk_alias() {
        let gb = patterns(Some(&["GB"]), &OptInSelection::None).unwrap();
        let uk = patterns(Some(&["uk"]), &OptInSelection::None).unwrap();
        assert_eq!(gb, uk);
        let ents = extract(
            "SSN 123-45-6789 and NINO AB123456C",
            Some(&["GB"]),
            &OptInSelection::None,
        )
        .unwrap();
        let types = types_of(&ents);
        assert!(types.contains("NINO_GB"));
        assert!(!types.contains("SSN_US"));
        assert!(!types.contains("SSN"));
    }

    #[test]
    fn test_unicode_char_offsets() {
        let text = "Привет 👋 Paid €1,234.56 to ada@example.com!";
        let ents = extract(text, Some(&["US"]), &OptInSelection::None).unwrap();
        let chars: Vec<char> = text.chars().collect();
        for ent in &ents {
            let slice: String = chars[ent.start..ent.end].iter().collect();
            assert_eq!(slice, ent.text, "offset mismatch for {:?}", ent);
        }
        let email = ents.iter().find(|e| e.entity_type == "EMAIL").unwrap();
        assert_eq!((email.start, email.end), (27, 42));
        let curr = ents
            .iter()
            .find(|e| e.entity_type == "CURRENCY_AMOUNT")
            .unwrap();
        assert_eq!((curr.start, curr.end), (13, 23));
    }

    #[test]
    fn test_preferred_over_itin_and_clabe() {
        let itin = extract("ITIN 900-70-0000", None, &OptInSelection::None).unwrap();
        let types = types_of(&itin);
        assert!(types.contains("ITIN_US"));
        assert!(!types.contains("SSN_US"));
        assert!(!types.contains("SSN"));

        let clabe = extract(
            "CLABE 000000000000000000",
            Some(&["MX"]),
            &OptInSelection::None,
        )
        .unwrap();
        let ctypes = types_of(&clabe);
        assert!(ctypes.contains("CLABE_MX"));
        assert!(!ctypes.contains("CREDIT_CARD"));
    }

    #[test]
    fn test_all_26_checksums_valid_and_invalid() {
        assert!(passes_checksum("CREDIT_CARD", "4111 1111 1111 1111"));
        assert!(!passes_checksum("CREDIT_CARD", "1234-5678-9012-3456"));
        assert!(passes_checksum("MEDICAL_NPI_US", "1234567893"));
        assert!(!passes_checksum("MEDICAL_NPI_US", "1234567890"));
        assert!(passes_checksum("SIN_CA", "046-454-286"));
        assert!(!passes_checksum("SIN_CA", "046-454-285"));
        assert!(passes_checksum("IBAN", "DE89370400440532013000"));
        assert!(!passes_checksum("IBAN", "GB00WEST12345698765432"));
        assert!(passes_checksum("VIN", "1HGCM82633A004352"));
        assert!(!passes_checksum("VIN", "1HGCM82633A123456"));
        assert!(passes_checksum("DNI_ES", "12345678Z"));
        assert!(!passes_checksum("DNI_ES", "12345678A"));
        assert!(passes_checksum("NIE_ES", "Y1234567X"));
        assert!(!passes_checksum("NIE_ES", "Y1234567A"));
        assert!(passes_checksum("RESIDENT_ID_CN", "110105199001011232"));
        assert!(!passes_checksum("RESIDENT_ID_CN", "110105199001011230"));
        assert!(passes_checksum("AADHAAR_IN", "2345 6789 0124"));
        assert!(!passes_checksum("AADHAAR_IN", "2345 6789 0123"));
        assert!(passes_checksum("CPF_BR", "123.456.789-09"));
        assert!(!passes_checksum("CPF_BR", "111.111.111-11"));
        assert!(passes_checksum("CODICE_FISCALE_IT", "RSSMRA85M01H501Q"));
        assert!(!passes_checksum("CODICE_FISCALE_IT", "RSSMRA85M01H501A"));
        assert!(passes_checksum("PESEL_PL", "44051401359"));
        assert!(!passes_checksum("PESEL_PL", "44051401350"));
        assert!(passes_checksum("RTN_US", "010000003"));
        assert!(!passes_checksum("RTN_US", "010000000"));
        assert!(passes_checksum("PHN_BC_CA", "9012372173"));
        assert!(!passes_checksum("PHN_BC_CA", "9012372170"));
        assert!(passes_checksum("CLABE_MX", "000000000000000000"));
        assert!(!passes_checksum("CLABE_MX", "000000000000000001"));
        assert!(passes_checksum("DEA_US", "AB1234563"));
        assert!(!passes_checksum("DEA_US", "AB1234567"));
        assert!(passes_checksum("PERSONALAUSWEIS_DE", "C00000004"));
        assert!(passes_checksum("PERSONALAUSWEIS_DE", "T22000129"));
        assert!(!passes_checksum("PERSONALAUSWEIS_DE", "C00000005"));
        assert!(passes_checksum("ACN_AU", "530 000 009"));
        assert!(!passes_checksum("ACN_AU", "530 000 000"));
        assert!(passes_checksum("MEDICARE_AU", "2428 77813 1"));
        assert!(!passes_checksum("MEDICARE_AU", "2428778141"));
        assert!(passes_checksum("NHS_GB", "943 476 5919"));
        assert!(!passes_checksum("NHS_GB", "9434765918"));
        assert!(passes_checksum("UEN_SG", "201912345R"));
        assert!(!passes_checksum("UEN_SG", "201912345A"));
        assert!(passes_checksum("HETU_FI", "131052-308T"));
        assert!(!passes_checksum("HETU_FI", "131052-308A"));
        assert!(passes_checksum("NATIONAL_ID_TH", "1101700200001"));
        assert!(!passes_checksum("NATIONAL_ID_TH", "1101700200000"));
        assert!(passes_checksum("NATIONAL_ID_TR", "10000000146"));
        assert!(!passes_checksum("NATIONAL_ID_TR", "10000000147"));
        assert!(passes_checksum("STEUER_ID_DE", "26954371827"));
        assert!(!passes_checksum("STEUER_ID_DE", "26954371820"));
    }

    #[test]
    fn test_strict_drop_vs_like_relabel() {
        let bad_cc = extract("card 1234-5678-9012-3456", None, &OptInSelection::None).unwrap();
        assert!(types_of(&bad_cc).contains("CREDIT_CARD_LIKE"));
        let bad_nhs = extract("NHS 9434765918", Some(&["GB"]), &OptInSelection::None).unwrap();
        assert!(!types_of(&bad_nhs).contains("NHS_GB"));
        assert!(!types_of(&bad_nhs).contains("NHS_GB_LIKE"));
    }

    #[test]
    fn test_opt_in_selective_and_named() {
        let us = patterns(Some(&["US"]), &OptInSelection::AllSelective).unwrap();
        let keys: HashSet<&str> = us.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains("DL_FL_US"));
        assert!(keys.contains("RTN_US"));
        assert!(keys.contains("CUSIP_NNA"));
        assert!(!keys.contains("LICENSE_IL_US"));
        assert!(!keys.contains("NAM_QC_CA"));

        let err = patterns(None, &OptInSelection::Named(vec!["NOT_A_KEY".into()])).unwrap_err();
        assert!(err.to_string().contains("NOT_A_KEY"));
    }

    #[test]
    fn test_extract_many() {
        let batch = ["ada@example.com", "no pii here", "SSN 123-45-6789"];
        let res = extract_many(&batch, Some(&["US"]), &OptInSelection::None).unwrap();
        assert_eq!(res.len(), 3);
        assert!(types_of(&res[0]).contains("EMAIL"));
        assert!(res[1].is_empty());
        assert!(types_of(&res[2]).contains("SSN_US"));
    }
}
