//! FNV-1a 64-bit hashing for forensic stage fingerprints.
//!
//! Kept inline (no external dependency) so the crate stays dependency-lean.
//! `json_hash` serializes compactly for a stable byte representation of a
//! `serde_json::Value`; `rgba_hash` hashes raw RGBA bytes.

use serde_json::Value;

/// FNV-1a 64-bit hash of a byte slice.
pub fn fnv1a64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Hex-encoded 16-digit FNV-1a hash.
pub fn hex(h: u64) -> String {
    format!("{h:016x}")
}

/// Compact FNV-1a hash of a JSON value (deterministic byte representation).
pub fn json_hash(value: &Value) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_else(|_| b"<unserializable>".to_vec());
    hex(fnv1a64(&bytes))
}

/// FNV-1a hash of raw RGBA bytes.
pub fn rgba_hash(bytes: &[u8]) -> String {
    hex(fnv1a64(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a64_differs_by_byte() {
        assert_ne!(fnv1a64(b"hello"), fnv1a64(b"hellp"));
    }

    #[test]
    fn json_hash_is_deterministic() {
        let a = serde_json::json!({"b": 1, "a": [1, 2, 3]});
        let b = serde_json::json!({"b": 1, "a": [1, 2, 3]});
        assert_eq!(json_hash(&a), json_hash(&b));
    }

    #[test]
    fn json_hash_differs_on_value_change() {
        let a = serde_json::json!({"k": 1.0});
        let b = serde_json::json!({"k": 2.0});
        assert_ne!(json_hash(&a), json_hash(&b));
    }
}
