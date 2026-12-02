//! Envelope v2 (Argon2id + AES-256-GCM + canonical AAD) and legacy v1 (scrypt) support.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64_STD;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::io::write_private_bytes;
use crate::locked::LockedBuf;

pub const MAPPING_KEY_ENV: &str = "ANONYMIZER_MAPPING_KEY";

pub const FORMAT: &str = "pdf-anonymizer-mapping";
pub const VERSION: u64 = 2;
pub const LEGACY_VERSION: u64 = 1;
pub const MAPPING_SCHEMA_VERSION: u64 = 1;

pub const CIPHER_NAME: &str = "AES-256-GCM";
pub const KDF_ARGON2ID: &str = "argon2id";
pub const KDF_SCRYPT: &str = "scrypt";

pub const DEFAULT_ARGON2_ITERATIONS: u32 = 2;
pub const DEFAULT_ARGON2_LANES: u32 = 1;
pub const DEFAULT_ARGON2_MEMORY: u32 = 19_456;

const MAX_ARGON2_ITERATIONS: u32 = 10;
const MAX_ARGON2_LANES: u32 = 8;
const MAX_ARGON2_MEMORY: u32 = 1_048_576; // 1 GiB (KiB units)
const MIN_ARGON2_MEMORY_PER_LANE: u32 = 8;

const KEY_LEN: usize = 32;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const MAX_CIPHERTEXT_LEN: usize = 32 * 1024 * 1024;

const SCRYPT_LOG_N: u8 = 14;
const SCRYPT_R: u32 = 8;
const SCRYPT_P: u32 = 1;

const GENERIC_DECRYPT_ERROR: &str =
    "Could not decrypt the mapping. Check the passphrase and the file.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultError {
    Validation(String),
    Decrypt(String),
    Io(String),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::Validation(msg) | VaultError::Decrypt(msg) | VaultError::Io(msg) => {
                f.write_str(msg)
            }
        }
    }
}

impl std::error::Error for VaultError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Argon2Params {
    pub iterations: u32,
    pub lanes: u32,
    pub memory_cost: u32,
}

impl Default for Argon2Params {
    fn default() -> Self {
        Self {
            iterations: DEFAULT_ARGON2_ITERATIONS,
            lanes: DEFAULT_ARGON2_LANES,
            memory_cost: DEFAULT_ARGON2_MEMORY,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnvelopeMeta {
    pub version: u64,
    pub kdf: String,
    pub cipher: String,
    pub salt: Vec<u8>,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub source_sha256: String,
    pub schema_version: u64,
    pub argon2_params: Option<Argon2Params>,
    pub aad: Option<Vec<u8>>,
}

/// Constant-time equality over arbitrary byte slices without short-circuiting on length mismatch.
pub fn constant_time_equals(left: &[u8], right: &[u8]) -> bool {
    let dl = Sha256::digest(left);
    let dr = Sha256::digest(right);
    let len_l = (left.len() as u64).to_be_bytes();
    let len_r = (right.len() as u64).to_be_bytes();
    bool::from(len_l.ct_eq(&len_r) & dl.as_slice().ct_eq(dr.as_slice()))
}

pub fn constant_time_u64_equals(left: u64, right: u64) -> bool {
    bool::from(left.to_be_bytes().ct_eq(&right.to_be_bytes()))
}

pub fn sha256_file(path: &Path) -> Result<String, VaultError> {
    let mut file = File::open(path).map_err(|e| VaultError::Io(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| VaultError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn encode_aad(source_sha256: &str, schema_version: u64, envelope_version: u64) -> Vec<u8> {
    format!("{FORMAT}\nv={envelope_version}\nschema={schema_version}\nsha256={source_sha256}\n")
        .into_bytes()
}

fn normalize_sha256(value: Option<&str>) -> Result<String, VaultError> {
    let Some(raw) = value else {
        return Ok(String::new());
    };
    let text = raw.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Ok(String::new());
    }
    if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(VaultError::Validation(
            "source_sha256 must be a 64-character hex SHA-256 digest.".to_string(),
        ));
    }
    Ok(text)
}

fn unb64(val: Option<&Value>) -> Result<Vec<u8>, VaultError> {
    let Some(text) = val.and_then(Value::as_str) else {
        return Err(VaultError::Validation(
            "Envelope field is not base64 text.".to_string(),
        ));
    };
    B64_STD
        .decode(text.as_bytes())
        .map_err(|_| VaultError::Validation("Envelope field is not valid base64.".to_string()))
}

pub fn is_encrypted_mapping(payload: &Value) -> bool {
    let Some(obj) = payload.as_object() else {
        return false;
    };
    let fmt_str = obj.get("format").and_then(Value::as_str).unwrap_or("");
    constant_time_equals(fmt_str.as_bytes(), FORMAT.as_bytes()) && obj.contains_key("ciphertext")
}

fn validate_argon2_params(params: Argon2Params) -> Result<Argon2Params, VaultError> {
    if params.iterations < 1 || params.iterations > MAX_ARGON2_ITERATIONS {
        return Err(VaultError::Validation(
            "Argon2id iterations are out of the allowed range.".to_string(),
        ));
    }
    if params.lanes < 1 || params.lanes > MAX_ARGON2_LANES {
        return Err(VaultError::Validation(
            "Argon2id lanes are out of the allowed range.".to_string(),
        ));
    }
    let min_mem = MIN_ARGON2_MEMORY_PER_LANE.saturating_mul(params.lanes);
    if params.memory_cost < min_mem || params.memory_cost > MAX_ARGON2_MEMORY {
        return Err(VaultError::Validation(
            "Argon2id memory_cost is out of the allowed range.".to_string(),
        ));
    }
    Ok(params)
}

/// Strict pre-KDF envelope validation matching `mapping_crypto.validate_envelope`.
pub fn validate_envelope(payload: &Value) -> Result<EnvelopeMeta, VaultError> {
    let Some(obj) = payload.as_object() else {
        return Err(VaultError::Validation(
            "Encrypted mapping envelope must be a JSON object.".to_string(),
        ));
    };
    let fmt_str = obj.get("format").and_then(Value::as_str).unwrap_or("");
    if !constant_time_equals(fmt_str.as_bytes(), FORMAT.as_bytes()) {
        return Err(VaultError::Validation(
            "This file is not an encrypted mapping.".to_string(),
        ));
    }

    let Some(version_raw) = obj.get("v").and_then(Value::as_u64) else {
        return Err(VaultError::Validation(
            "Envelope version is missing or not an integer.".to_string(),
        ));
    };
    let is_v1 = constant_time_u64_equals(version_raw, LEGACY_VERSION);
    let is_v2 = constant_time_u64_equals(version_raw, VERSION);
    if !(is_v1 || is_v2) {
        return Err(VaultError::Validation(
            "Unsupported mapping envelope version.".to_string(),
        ));
    }
    let version = if is_v1 { LEGACY_VERSION } else { VERSION };

    let kdf = obj
        .get("kdf")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let cipher = obj
        .get("cipher")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let expected_kdf = if version == LEGACY_VERSION {
        KDF_SCRYPT
    } else {
        KDF_ARGON2ID
    };
    if !constant_time_equals(kdf.as_bytes(), expected_kdf.as_bytes()) {
        return Err(VaultError::Validation(
            "Envelope key-derivation algorithm is not allowed.".to_string(),
        ));
    }
    if !constant_time_equals(cipher.as_bytes(), CIPHER_NAME.as_bytes()) {
        return Err(VaultError::Validation(
            "Envelope cipher is not allowed.".to_string(),
        ));
    }

    let salt = unb64(obj.get("salt"))?;
    let nonce = unb64(obj.get("nonce"))?;
    let ciphertext = unb64(obj.get("ciphertext"))?;
    if salt.len() != SALT_LEN {
        return Err(VaultError::Validation(
            "Envelope salt has an unexpected length.".to_string(),
        ));
    }
    if nonce.len() != NONCE_LEN {
        return Err(VaultError::Validation(
            "Envelope nonce has an unexpected length.".to_string(),
        ));
    }
    if ciphertext.is_empty() {
        return Err(VaultError::Validation(
            "Envelope ciphertext is empty.".to_string(),
        ));
    }
    if ciphertext.len() > MAX_CIPHERTEXT_LEN {
        return Err(VaultError::Validation(
            "Envelope ciphertext is larger than the allowed maximum.".to_string(),
        ));
    }

    let argon2_params = if version == LEGACY_VERSION {
        if let Some(raw) = obj.get("kdf_params") {
            let ok = raw.is_null() || raw.as_object().is_some_and(|m| m.is_empty());
            if !ok {
                return Err(VaultError::Validation(
                    "Legacy scrypt envelopes do not accept kdf_params.".to_string(),
                ));
            }
        }
        None
    } else {
        let Some(raw) = obj.get("kdf_params") else {
            return Err(VaultError::Validation(
                "Argon2id envelopes must include kdf_params.".to_string(),
            ));
        };
        let Some(kobj) = raw.as_object() else {
            return Err(VaultError::Validation(
                "kdf_params must be an object.".to_string(),
            ));
        };
        let parse_u32 = |key: &str| -> Result<u32, VaultError> {
            let v = kobj.get(key).ok_or_else(|| {
                VaultError::Validation(
                    "kdf_params must include iterations, lanes, and memory_cost.".to_string(),
                )
            })?;
            let n = v.as_i64().ok_or_else(|| {
                VaultError::Validation(
                    "kdf_params must include iterations, lanes, and memory_cost.".to_string(),
                )
            })?;
            if n < 0 {
                return Err(VaultError::Validation(format!(
                    "Argon2id {key} are out of the allowed range."
                )));
            }
            u32::try_from(n).map_err(|_| {
                VaultError::Validation(format!("Argon2id {key} are out of the allowed range."))
            })
        };
        let params = validate_argon2_params(Argon2Params {
            iterations: parse_u32("iterations")?,
            lanes: parse_u32("lanes")?,
            memory_cost: parse_u32("memory_cost")?,
        })?;
        Some(params)
    };

    let mut source_sha256 = String::new();
    let mut schema_version = MAPPING_SCHEMA_VERSION;
    let mut aad = None;

    if version == VERSION {
        let Some(aad_obj) = obj.get("aad").and_then(Value::as_object) else {
            return Err(VaultError::Validation(
                "Envelope AAD metadata is missing.".to_string(),
            ));
        };
        let hash_raw = aad_obj
            .get("source_sha256")
            .and_then(Value::as_str)
            .unwrap_or("");
        source_sha256 = normalize_sha256(Some(hash_raw))?;
        let schema_val = aad_obj.get("schema_version");
        schema_version = match schema_val {
            None => MAPPING_SCHEMA_VERSION,
            Some(v) => v.as_u64().ok_or_else(|| {
                VaultError::Validation("Envelope schema_version is not an integer.".to_string())
            })?,
        };
        if !(1..=16).contains(&schema_version) {
            return Err(VaultError::Validation(
                "Envelope schema_version is out of range.".to_string(),
            ));
        }
        aad = Some(encode_aad(&source_sha256, schema_version, version));
    }

    Ok(EnvelopeMeta {
        version,
        kdf,
        cipher,
        salt,
        nonce,
        ciphertext,
        source_sha256,
        schema_version,
        argon2_params,
        aad,
    })
}

fn derive_key_argon2id(
    passphrase: &LockedBuf,
    salt: &[u8],
    params: Argon2Params,
    key_out: &mut LockedBuf,
) -> Result<(), VaultError> {
    let argon_params = Params::new(
        params.memory_cost,
        params.iterations,
        params.lanes,
        Some(KEY_LEN),
    )
    .map_err(|e| VaultError::Validation(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    argon2
        .hash_password_into(passphrase.as_slice(), salt, key_out.as_mut_slice())
        .map_err(|_| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))
}

fn derive_key_scrypt(
    passphrase: &LockedBuf,
    salt: &[u8],
    key_out: &mut LockedBuf,
) -> Result<(), VaultError> {
    let params = scrypt::Params::new(SCRYPT_LOG_N, SCRYPT_R, SCRYPT_P, KEY_LEN)
        .map_err(|e| VaultError::Validation(e.to_string()))?;
    scrypt::scrypt(passphrase.as_slice(), salt, &params, key_out.as_mut_slice())
        .map_err(|_| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))
}

/// Encrypt a mapping dictionary into a v2 JSON envelope using locked zeroized memory.
pub fn encrypt_mapping(
    mapping: &BTreeMap<String, String>,
    passphrase: &[u8],
    source_sha256: Option<&str>,
    schema_version: Option<u64>,
    kdf_params: Option<Argon2Params>,
) -> Result<Value, VaultError> {
    if passphrase.is_empty() {
        return Err(VaultError::Validation(
            "A non-empty passphrase is required to encrypt a mapping.".to_string(),
        ));
    }
    let digest = normalize_sha256(source_sha256)?;
    let schema = schema_version.unwrap_or(MAPPING_SCHEMA_VERSION);
    if !(1..=16).contains(&schema) {
        return Err(VaultError::Validation(
            "schema_version is out of range.".to_string(),
        ));
    }
    let params = validate_argon2_params(kdf_params.unwrap_or_default())?;

    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::getrandom(&mut salt).map_err(|e| VaultError::Io(e.to_string()))?;
    getrandom::getrandom(&mut nonce_bytes).map_err(|e| VaultError::Io(e.to_string()))?;

    let aad = encode_aad(&digest, schema, VERSION);
    let serialized = serde_json::to_vec(mapping).map_err(|e| VaultError::Io(e.to_string()))?;
    let plaintext = LockedBuf::from_slice(&serialized);
    // Drop & zeroize intermediate serialized Vec immediately.
    drop(zeroize::Zeroizing::new(serialized));

    let password = LockedBuf::from_slice(passphrase);
    let mut key = LockedBuf::new(KEY_LEN);
    derive_key_argon2id(&password, &salt, params, &mut key)?;

    let cipher = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(|_| VaultError::Decrypt("AES-GCM init failed".to_string()))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| VaultError::Decrypt("AES-GCM encryption failed".to_string()))?;

    Ok(json!({
        "format": FORMAT,
        "v": VERSION,
        "kdf": KDF_ARGON2ID,
        "cipher": CIPHER_NAME,
        "kdf_params": {
            "iterations": params.iterations,
            "lanes": params.lanes,
            "memory_cost": params.memory_cost,
        },
        "salt": B64_STD.encode(salt),
        "nonce": B64_STD.encode(nonce_bytes),
        "ciphertext": B64_STD.encode(ciphertext),
        "aad": {
            "source_sha256": digest,
            "schema_version": schema,
        },
    }))
}

/// Decrypt a v1 or v2 JSON envelope back into `placeholder -> original`.
pub fn decrypt_mapping(
    payload: &Value,
    passphrase: &[u8],
    expected_source_sha256: Option<&str>,
    expected_schema_version: Option<u64>,
) -> Result<BTreeMap<String, String>, VaultError> {
    if passphrase.is_empty() {
        return Err(VaultError::Validation(
            "A passphrase is required to open an encrypted mapping.".to_string(),
        ));
    }

    let meta = validate_envelope(payload)?;

    if let Some(expected) = expected_source_sha256 {
        let norm = normalize_sha256(Some(expected))?;
        if !constant_time_equals(meta.source_sha256.as_bytes(), norm.as_bytes()) {
            return Err(VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()));
        }
    }
    if let Some(expected_schema) = expected_schema_version {
        if !constant_time_u64_equals(meta.schema_version, expected_schema) {
            return Err(VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()));
        }
    }

    let password = LockedBuf::from_slice(passphrase);
    let mut key = LockedBuf::new(KEY_LEN);
    if meta.version == LEGACY_VERSION {
        derive_key_scrypt(&password, &meta.salt, &mut key)?;
    } else {
        let params = meta
            .argon2_params
            .ok_or_else(|| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))?;
        derive_key_argon2id(&password, &meta.salt, params, &mut key)?;
    }

    let cipher = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(|_| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))?;
    let nonce = Nonce::from_slice(&meta.nonce);
    let aad_slice: &[u8] = meta.aad.as_deref().unwrap_or(&[]);
    let raw_plain = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &meta.ciphertext,
                aad: aad_slice,
            },
        )
        .map_err(|_| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))?;

    let plaintext = LockedBuf::from_slice(&raw_plain);
    drop(zeroize::Zeroizing::new(raw_plain));

    let parsed: Value = serde_json::from_slice(plaintext.as_slice())
        .map_err(|_| VaultError::Decrypt(GENERIC_DECRYPT_ERROR.to_string()))?;
    let Some(obj) = parsed.as_object() else {
        return Err(VaultError::Validation(
            "Decrypted mapping is not a JSON object.".to_string(),
        ));
    };

    let mut out = BTreeMap::new();
    for (k, v) in obj {
        let val = match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        out.insert(k.clone(), val);
    }
    Ok(out)
}

/// Resolve passphrase directly into locked memory from explicit slice or `ANONYMIZER_MAPPING_KEY`.
pub fn resolve_passphrase_locked(
    explicit: Option<&[u8]>,
    env_var: Option<&str>,
) -> Result<LockedBuf, VaultError> {
    if let Some(bytes) = explicit {
        if !bytes.is_empty() {
            return Ok(LockedBuf::from_slice(bytes));
        }
    }
    let key_name = env_var.unwrap_or(MAPPING_KEY_ENV);
    if let Ok(val) = std::env::var(key_name) {
        if !val.is_empty() {
            let locked = LockedBuf::from_slice(val.as_bytes());
            drop(zeroize::Zeroizing::new(val));
            return Ok(locked);
        }
    }
    Err(VaultError::Validation(format!(
        "A non-empty passphrase is required (pass explicitly or set {key_name})."
    )))
}

/// Encrypt a mapping and write the JSON envelope atomically with mode `0600`.
pub fn encrypt_mapping_to_file(
    path: &Path,
    mapping: &BTreeMap<String, String>,
    passphrase: Option<&[u8]>,
    source_sha256: Option<&str>,
) -> Result<(), VaultError> {
    let pw = resolve_passphrase_locked(passphrase, None)?;
    let envelope = encrypt_mapping(mapping, pw.as_slice(), source_sha256, None, None)?;
    let mut bytes =
        serde_json::to_vec_pretty(&envelope).map_err(|e| VaultError::Io(e.to_string()))?;
    bytes.push(b'\n');
    write_private_bytes(path, &bytes).map_err(|e| VaultError::Io(e.to_string()))
}

/// Read an encrypted (or plaintext) mapping JSON file from disk and decrypt it.
pub fn decrypt_mapping_from_file(
    path: &Path,
    passphrase: Option<&[u8]>,
    expected_source_sha256: Option<&str>,
    expected_schema_version: Option<u64>,
) -> Result<BTreeMap<String, String>, VaultError> {
    let raw = std::fs::read(path).map_err(|e| VaultError::Io(e.to_string()))?;
    let payload: Value =
        serde_json::from_slice(&raw).map_err(|e| VaultError::Validation(e.to_string()))?;
    if is_encrypted_mapping(&payload) {
        let pw = resolve_passphrase_locked(passphrase, None)?;
        decrypt_mapping(
            &payload,
            pw.as_slice(),
            expected_source_sha256,
            expected_schema_version,
        )
    } else {
        let Some(obj) = payload.as_object() else {
            return Err(VaultError::Validation(
                "Mapping file must be a JSON object.".to_string(),
            ));
        };
        let mut out = BTreeMap::new();
        for (k, v) in obj {
            let val = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            out.insert(k.clone(), val);
        }
        Ok(out)
    }
}
