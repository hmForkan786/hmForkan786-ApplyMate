//! Laravel-compatible APP_KEY format validation and generation.
//!
//! Approved format (Stage 3C-5T D1): `base64:<43-character unpadded Base64
//! encoding of exactly 32 bytes>`. No secret value is ever logged.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PREFIX: &str = "base64:";
const KEY_BYTES: usize = 32;

fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4 + 2) / 3);
    for chunk in bytes.chunks(3) {
        let combined = ((chunk[0] as u32) << 16)
            | ((chunk.get(1).copied().unwrap_or(0) as u32) << 8)
            | chunk.get(2).copied().unwrap_or(0) as u32;
        out.push(ALPHABET[((combined >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((combined >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(combined & 63) as usize] as char);
        }
    }
    out
}

fn decode(text: &str) -> Option<Vec<u8>> {
    if text.len() != 43 || !text.is_ascii() {
        return None;
    }
    let mut accumulator = 0u32;
    let mut bits = 0u32;
    let mut out = Vec::with_capacity(KEY_BYTES);
    for byte in text.bytes() {
        let value = ALPHABET.iter().position(|candidate| *candidate == byte)? as u32;
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((accumulator >> bits) as u8);
            accumulator &= (1u32 << bits) - 1;
        }
    }
    if accumulator != 0 || out.len() != KEY_BYTES {
        return None;
    }
    Some(out)
}

/// Validates the canonical `base64:` APP_KEY representation.
pub fn validate_app_key(value: &str) -> bool {
    let Some(encoded) = value.strip_prefix(PREFIX) else {
        return false;
    };
    match decode(encoded) {
        Some(bytes) => encode(&bytes) == encoded,
        None => false,
    }
}

/// Generates a key from the OS CSPRNG. Plaintext is returned to the caller for
/// immediate DPAPI storage only; it is never printed or logged here.
pub fn generate_app_key() -> Result<String, String> {
    let bytes = crate::win::random_bytes(KEY_BYTES).map_err(|_| "csprng_failed".to_string())?;
    if bytes.len() != KEY_BYTES {
        return Err("csprng_failed".to_string());
    }
    let encoded = encode(&bytes);
    let key = format!("{}{}", PREFIX, encoded);
    if !validate_app_key(&key) {
        return Err("key_format_failed".to_string());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_key_has_canonical_format() {
        let key = generate_app_key().expect("key");
        assert!(key.starts_with(PREFIX));
        assert_eq!(key.len(), PREFIX.len() + 43);
        assert!(validate_app_key(&key));
    }

    #[test]
    fn malformed_keys_are_rejected() {
        assert!(!validate_app_key(""));
        assert!(!validate_app_key("base64:"));
        assert!(!validate_app_key("plain-key"));
        assert!(!validate_app_key(&format!("base64:{}", "A".repeat(42))));
        assert!(!validate_app_key(&format!("base64:{}=", "A".repeat(43))));
        let mut wrong = generate_app_key().expect("key");
        wrong.push('A');
        assert!(!validate_app_key(&wrong));
    }
}
