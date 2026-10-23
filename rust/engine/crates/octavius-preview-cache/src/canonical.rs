//! The canonical byte encoding used for content keys.
//!
//! A content key is only useful if two semantically identical states produce
//! byte-identical output, on every machine, in every process, forever. That
//! requires three things this module enforces:
//!
//! 1. **Explicit tags.** Every value carries a type tag, so `1` (int) and
//!    `1.0` (float) and `"1"` (string) never collide, and a length prefix
//!    stops `("ab", "c")` from colliding with `("a", "bc")`.
//!
//! 2. **Sorted maps.** Every unordered collection is sorted by its key
//!    BEFORE it is written. `HashMap` iteration order is not stable across
//!    processes, so an unsorted map would produce a different key for the
//!    same project on every restart — silently destroying cache reuse.
//!
//! 3. **Exact numbers.** JSON integers are written at full width with their
//!    own tags. Converting every number to `f64` is lossy above 2^53 and is
//!    not an injective encoding, so two different projects could hash the
//!    same. Genuine floats use normalized IEEE-754 bits (finite only,
//!    `-0.0` collapsed to `+0.0`).
//!
//! The writer is deliberately NOT a `serde` serializer: `serde_json`'s map
//! ordering is a feature of the value type, not a guarantee we can rely on
//! at every boundary, and the project model nests raw `serde_json::Value`
//! maps that must be canonicalized on the way in.

use octavius_media::media_hash::Sha256;

use crate::error::PreviewError;

/// A deterministic byte writer.
#[derive(Debug, Default)]
pub struct CanonicalWriter {
    buf: Vec<u8>,
}

impl CanonicalWriter {
    /// A writer with a sensible initial capacity.
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(4096),
        }
    }

    /// A writer sized for an expected payload.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
        }
    }

    /// Write a type tag.
    pub fn tag(&mut self, tag: u8) {
        self.buf.push(tag);
    }

    /// Write a `u64`.
    pub fn u64(&mut self, value: u64) {
        self.buf.push(0x10);
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Write an `i64`.
    pub fn i64(&mut self, value: i64) {
        self.buf.push(0x11);
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Write a `bool`.
    pub fn bool(&mut self, value: bool) {
        self.buf.push(0x12);
        self.buf.push(u8::from(value));
    }

    /// Write an `f64` as normalized IEEE-754 bits.
    ///
    /// Non-finite values are rejected: they have no stable byte
    /// representation across platforms that would let two different values
    /// collide, and a NaN in a project is a bug we want surfaced, not
    /// silently hashed.
    pub fn f64(&mut self, value: f64) -> Result<(), PreviewError> {
        if !value.is_finite() {
            return Err(PreviewError::NonFinite);
        }
        // Collapse -0.0 to +0.0: they compare equal but have different bits.
        let value = if value == 0.0 { 0.0 } else { value };
        self.buf.push(0x13);
        self.buf.extend_from_slice(&value.to_bits().to_le_bytes());
        Ok(())
    }

    /// Write a string, length-prefixed so it cannot run into its neighbour.
    pub fn str(&mut self, value: &str) {
        self.buf.push(0x14);
        self.buf
            .extend_from_slice(&(value.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(value.as_bytes());
    }

    /// Write an optional string (`None` is distinguishable from `Some("")`).
    pub fn opt_str(&mut self, value: Option<&str>) {
        match value {
            None => self.tag(0x00),
            Some(v) => {
                self.tag(0x01);
                self.str(v);
            }
        }
    }

    /// Write a byte slice, length-prefixed.
    pub fn bytes(&mut self, value: &[u8]) {
        self.buf.push(0x15);
        self.buf
            .extend_from_slice(&(value.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(value);
    }

    /// Write a JSON value in canonical form.
    ///
    /// Object keys are sorted by byte order. Numbers keep their integer
    /// identity: a `u64` above 2^53 survives exactly.
    pub fn json(&mut self, value: &serde_json::Value) -> Result<(), PreviewError> {
        match value {
            serde_json::Value::Null => self.tag(0x20),
            serde_json::Value::Bool(b) => self.bool(*b),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    self.tag(0x25);
                    self.i64(i);
                } else if let Some(u) = n.as_u64() {
                    self.tag(0x26);
                    self.u64(u);
                } else {
                    let f = n.as_f64().ok_or(PreviewError::NonFinite)?;
                    self.tag(0x27);
                    self.f64(f)?;
                }
            }
            serde_json::Value::String(s) => self.str(s),
            serde_json::Value::Array(items) => {
                self.tag(0x21);
                self.u64(items.len() as u64);
                for item in items {
                    self.json(item)?;
                }
            }
            serde_json::Value::Object(map) => {
                self.tag(0x22);
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort_unstable();
                self.u64(keys.len() as u64);
                for key in keys {
                    self.str(key);
                    self.json(&map[key])?;
                }
            }
        }
        Ok(())
    }

    /// Write a `HashMap<String, serde_json::Value>` in canonical form.
    ///
    /// The map is SORTED before it is written. This is the boundary that the
    /// project model hands us raw (`Clip.details`,
    /// `ner_protocol::snapshot::Effect::params`).
    pub fn json_map(
        &mut self,
        map: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<(), PreviewError> {
        self.tag(0x23);
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort_unstable();
        self.u64(keys.len() as u64);
        for key in keys {
            self.str(key);
            self.json(&map[key])?;
        }
        Ok(())
    }

    /// Write a `HashMap<String, f64>` in canonical form (sorted).
    pub fn f64_map(
        &mut self,
        map: &std::collections::HashMap<String, f64>,
    ) -> Result<(), PreviewError> {
        self.tag(0x24);
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort_unstable();
        self.u64(keys.len() as u64);
        for key in keys {
            self.str(key);
            self.f64(map[key])?;
        }
        Ok(())
    }

    /// Write a sorted list of `(key, value)` string pairs.
    pub fn str_map(&mut self, pairs: &[(String, String)]) {
        self.tag(0x28);
        self.u64(pairs.len() as u64);
        for (k, v) in pairs {
            self.str(k);
            self.str(v);
        }
    }

    /// The canonical bytes.
    pub fn finish(self) -> Vec<u8> {
        self.buf
    }

    /// The canonical bytes as a slice (before consumption).
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }
}

/// The SHA-256 of a byte slice, as lowercase hex.
///
/// Uses the pure-Rust implementation that already ships in
/// `octavius-media` — no new crypto dependency is introduced by this crate.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.hex_digest()
}

/// The SHA-256 of a byte slice, as raw bytes.
pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let hex = hasher.hex_digest();
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn json_object_key_order_does_not_matter() {
        let mut a = CanonicalWriter::new();
        a.json(&json!({"z": 1, "a": 2, "m": 3})).unwrap();
        let mut b = CanonicalWriter::new();
        b.json(&json!({"m": 3, "z": 1, "a": 2})).unwrap();
        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn json_integers_above_two_pow_53_survive_exactly() {
        let big = 9_007_199_254_740_993u64; // 2^53 + 1
        let mut a = CanonicalWriter::new();
        a.json(&json!(big)).unwrap();
        let mut b = CanonicalWriter::new();
        b.json(&json!(big + 1)).unwrap();
        let mut f = CanonicalWriter::new();
        f.json(&json!(big as f64)).unwrap();

        let bytes_a = a.finish();
        let bytes_b = b.finish();
        let bytes_f = f.finish();
        assert_ne!(
            bytes_a, bytes_b,
            "two adjacent u64s above 2^53 must not collide"
        );
        assert_ne!(
            bytes_a, bytes_f,
            "an integer above 2^53 must not collide with its f64 rounding"
        );
    }

    #[test]
    fn integers_and_floats_are_distinguishable() {
        let mut a = CanonicalWriter::new();
        a.json(&json!(1)).unwrap();
        let mut b = CanonicalWriter::new();
        b.json(&json!(1.0)).unwrap();
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn negative_zero_is_normalized() {
        let mut a = CanonicalWriter::new();
        a.f64(-0.0).unwrap();
        let mut b = CanonicalWriter::new();
        b.f64(0.0).unwrap();
        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn non_finite_floats_are_rejected() {
        let mut w = CanonicalWriter::new();
        assert!(matches!(w.f64(f64::NAN), Err(PreviewError::NonFinite)));
        let mut w = CanonicalWriter::new();
        assert!(matches!(w.f64(f64::INFINITY), Err(PreviewError::NonFinite)));
    }

    #[test]
    fn length_prefixes_stop_adjacent_string_collisions() {
        let mut a = CanonicalWriter::new();
        a.str("ab");
        a.str("c");
        let mut b = CanonicalWriter::new();
        b.str("a");
        b.str("bc");
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn map_boundaries_sort_their_keys() {
        let mut map = HashMap::new();
        map.insert("b".to_string(), json!(2));
        map.insert("a".to_string(), json!(1));
        let mut a = CanonicalWriter::new();
        a.json_map(&map).unwrap();

        let mut map2 = HashMap::new();
        map2.insert("a".to_string(), json!(1));
        map2.insert("b".to_string(), json!(2));
        let mut b = CanonicalWriter::new();
        b.json_map(&map2).unwrap();

        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn f64_map_boundary_sorts_its_keys() {
        let mut map = HashMap::new();
        map.insert("y".to_string(), 2.0);
        map.insert("x".to_string(), 1.0);
        let mut a = CanonicalWriter::new();
        a.f64_map(&map).unwrap();

        let mut map2 = HashMap::new();
        map2.insert("x".to_string(), 1.0);
        map2.insert("y".to_string(), 2.0);
        let mut b = CanonicalWriter::new();
        b.f64_map(&map2).unwrap();

        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn sha256_matches_the_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
