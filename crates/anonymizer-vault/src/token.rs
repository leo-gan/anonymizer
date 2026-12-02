//! Deterministic `ENC1_` AES-256-GCM token operator matching `operators.py`.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::envelope::VaultError;
use crate::locked::LockedBuf;

pub const ENCRYPT_PREFIX: &str = "ENC1_";
pub const ENCRYPT_AAD: &[u8] = b"pdf-anonymizer-encrypt-v1";

type HmacSha256 = Hmac<Sha256>;

fn derive_token_key(secret: &[u8]) -> LockedBuf {
    let mut hasher = Sha256::new();
    hasher.update(b"pdf-anonymizer-encrypt-v1:");
    hasher.update(secret);
    let digest = hasher.finalize();
    LockedBuf::from_slice(&digest)
}

pub fn encrypt_value(original: &str, secret: &[u8]) -> Result<String, VaultError> {
    if secret.is_empty() {
        return Err(VaultError::Validation(
            "The encrypt operator needs --encrypt-secret or ANONYMIZER_ENCRYPT_SECRET.".to_string(),
        ));
    }
    let key = derive_token_key(secret);
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key.as_slice())
        .map_err(|_| VaultError::Decrypt("HMAC init failed".to_string()))?;
    mac.update(original.as_bytes());
    let mac_bytes = mac.finalize().into_bytes();
    let nonce_slice = &mac_bytes[..12];

    let cipher = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(|_| VaultError::Decrypt("AES-GCM init failed".to_string()))?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(nonce_slice),
            Payload {
                msg: original.as_bytes(),
                aad: ENCRYPT_AAD,
            },
        )
        .map_err(|_| VaultError::Decrypt("Token encryption failed".to_string()))?;

    let mut blob = Vec::with_capacity(12 + ciphertext.len());
    blob.extend_from_slice(nonce_slice);
    blob.extend_from_slice(&ciphertext);
    Ok(format!("{ENCRYPT_PREFIX}{}", URL_SAFE_NO_PAD.encode(&blob)))
}

pub fn looks_like_encrypt_token(text: &str) -> bool {
    let trimmed = text.trim();
    let Some(rest) = trimmed.strip_prefix(ENCRYPT_PREFIX) else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn decrypt_value(token: &str, secret: &[u8]) -> Result<String, VaultError> {
    if secret.is_empty() {
        return Err(VaultError::Validation(
            "The encrypt operator needs --encrypt-secret or ANONYMIZER_ENCRYPT_SECRET.".to_string(),
        ));
    }
    let raw = token.trim();
    if !looks_like_encrypt_token(raw) {
        return Err(VaultError::Validation("Not an encrypt token.".to_string()));
    }
    let payload = &raw[ENCRYPT_PREFIX.len()..];
    let blob = URL_SAFE_NO_PAD
        .decode(payload.as_bytes())
        .map_err(|_| VaultError::Validation("encrypt token is not valid base64.".to_string()))?;
    if blob.len() < 12 + 16 {
        return Err(VaultError::Validation(
            "encrypt token is truncated.".to_string(),
        ));
    }
    let key = derive_token_key(secret);
    let cipher = Aes256Gcm::new_from_slice(key.as_slice()).map_err(|_| {
        VaultError::Decrypt("Could not decrypt token. Check --encrypt-secret.".to_string())
    })?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&blob[..12]),
            Payload {
                msg: &blob[12..],
                aad: ENCRYPT_AAD,
            },
        )
        .map_err(|_| {
            VaultError::Decrypt("Could not decrypt token. Check --encrypt-secret.".to_string())
        })?;

    let locked = LockedBuf::from_slice(&plain);
    drop(zeroize::Zeroizing::new(plain));
    std::str::from_utf8(locked.as_slice())
        .map(str::to_string)
        .map_err(|_| {
            VaultError::Decrypt("Could not decrypt token. Check --encrypt-secret.".to_string())
        })
}

/// Replace every valid `ENC1_...` token in `text`. Unknown or wrong-key tokens stay unchanged.
pub fn restore_encrypt_tokens(text: &str, secret: &[u8]) -> String {
    if secret.is_empty() || !text.contains(ENCRYPT_PREFIX) {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    while let Some(rel) = text[pos..].find(ENCRYPT_PREFIX) {
        let start = pos + rel;
        let mut end = start + ENCRYPT_PREFIX.len();
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'-' || bytes[end] == b'_')
        {
            end += 1;
        }
        out.push_str(&text[pos..start]);
        let candidate = &text[start..end];
        if end > start + ENCRYPT_PREFIX.len() {
            if let Ok(plain) = decrypt_value(candidate, secret) {
                out.push_str(&plain);
            } else {
                out.push_str(candidate);
            }
        } else {
            out.push_str(candidate);
        }
        pos = end;
    }
    out.push_str(&text[pos..]);
    out
}
