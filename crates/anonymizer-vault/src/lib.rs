//! `anonymizer-vault`: hardened mapping encryption and deterministic `ENC1_` token engine.

pub mod envelope;
pub mod io;
pub mod locked;
pub mod token;

pub use envelope::{
    constant_time_equals, constant_time_u64_equals, decrypt_mapping, decrypt_mapping_from_file,
    encode_aad, encrypt_mapping, encrypt_mapping_to_file, is_encrypted_mapping,
    resolve_passphrase_locked, sha256_file, validate_envelope, Argon2Params, EnvelopeMeta,
    VaultError, CIPHER_NAME, DEFAULT_ARGON2_ITERATIONS, DEFAULT_ARGON2_LANES,
    DEFAULT_ARGON2_MEMORY, FORMAT, KDF_ARGON2ID, KDF_SCRYPT, LEGACY_VERSION, MAPPING_KEY_ENV,
    MAPPING_SCHEMA_VERSION, VERSION,
};
pub use io::{write_private_bytes, PRIVATE_DIR_MODE, PRIVATE_FILE_MODE};
pub use locked::LockedBuf;
pub use token::{
    decrypt_value, encrypt_value, looks_like_encrypt_token, restore_encrypt_tokens, ENCRYPT_AAD,
    ENCRYPT_PREFIX,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn test_locked_buf_wipe() {
        let mut buf = LockedBuf::from_slice(b"super secret pii");
        assert_eq!(buf.as_slice(), b"super secret pii");
        buf.wipe();
        assert!(buf.as_slice().iter().all(|&b| b == 0));
    }

    #[test]
    fn test_envelope_v2_round_trip_and_aad_tamper() {
        let mut mapping = BTreeMap::new();
        mapping.insert("PERSON_1".to_string(), "Ada Lovelace".to_string());
        mapping.insert("EMAIL_1".to_string(), "ada@example.com".to_string());

        let hash = "a".repeat(64);
        let env = encrypt_mapping(&mapping, b"correct horse", Some(&hash), None, None).unwrap();
        assert!(is_encrypted_mapping(&env));
        assert!(!env.to_string().contains("Ada Lovelace"));

        let dec = decrypt_mapping(&env, b"correct horse", Some(&hash), Some(1)).unwrap();
        assert_eq!(dec, mapping);

        // Wrong passphrase
        assert!(decrypt_mapping(&env, b"wrong", Some(&hash), None).is_err());
        // Wrong expected hash (transposition check)
        let other = "b".repeat(64);
        assert!(decrypt_mapping(&env, b"correct horse", Some(&other), None).is_err());

        // Tamper with AAD field in JSON -> GCM tag fails
        let mut tampered = env.clone();
        tampered["aad"]["source_sha256"] = serde_json::json!(other);
        assert!(decrypt_mapping(&tampered, b"correct horse", None, None).is_err());
    }

    #[test]
    fn test_envelope_dos_caps_rejected_before_kdf() {
        let mut env = encrypt_mapping(&BTreeMap::new(), b"secret", None, None, None).unwrap();
        env["kdf_params"]["memory_cost"] = serde_json::json!(1_000_000_000_000u64);
        let err = validate_envelope(&env).unwrap_err();
        assert!(err.to_string().contains("memory_cost"));
    }

    #[test]
    fn test_encrypt_token_deterministic_and_restore() {
        let tok1 = encrypt_value("Ada Lovelace", b"my-secret").unwrap();
        let tok2 = encrypt_value("Ada Lovelace", b"my-secret").unwrap();
        assert_eq!(tok1, tok2);
        assert!(tok1.starts_with(ENCRYPT_PREFIX));
        assert_eq!(decrypt_value(&tok1, b"my-secret").unwrap(), "Ada Lovelace");
        assert!(decrypt_value(&tok1, b"wrong").is_err());

        let doc = format!("Hello {tok1} and ENC1_invalid!");
        assert_eq!(
            restore_encrypt_tokens(&doc, b"my-secret"),
            "Hello Ada Lovelace and ENC1_invalid!"
        );
    }

    #[test]
    fn test_file_round_trip_0600() {
        let path = std::env::temp_dir().join("anonymizer_vault_test.mapping.json.enc");
        let mut mapping = BTreeMap::new();
        mapping.insert("PERSON_1".to_string(), "Grace Hopper".to_string());
        encrypt_mapping_to_file(&path, &mapping, Some(b"pass"), None).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, PRIVATE_FILE_MODE);
        }

        let loaded = decrypt_mapping_from_file(&path, Some(b"pass"), None, None).unwrap();
        assert_eq!(loaded, mapping);
        let _ = std::fs::remove_file(&path);
    }
}
