use sha2::{Digest, Sha256};
use std::fmt;
use std::path::Path;

/// Content-addressed asset identity: `asset://sha256:<hex>`
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct AssetId(pub String);

impl AssetId {
    pub fn from_hex(hex: &str) -> Self {
        Self(format!("asset://sha256:{hex}"))
    }

    pub fn hex(&self) -> &str {
        self.0.strip_prefix("asset://sha256:").unwrap_or(&self.0)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Compute SHA-256 of file contents. Streams to avoid loading large files.
pub fn compute_sha256(path: &Path) -> anyhow::Result<AssetId> {
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path)?;
    std::io::copy(&mut file, &mut hasher)?;
    let hash = hasher.finalize();
    let hex = hex::encode(hash);
    Ok(AssetId::from_hex(&hex))
}

pub fn compute_sha256_bytes(data: &[u8]) -> AssetId {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let hash = hasher.finalize();
    AssetId::from_hex(&hex::encode(hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asset_id_roundtrip() {
        let id = AssetId::from_hex("abc123");
        assert_eq!(id.as_str(), "asset://sha256:abc123");
        assert_eq!(id.hex(), "abc123");
    }
    #[test]
    fn sha256_bytes_deterministic() {
        let a = compute_sha256_bytes(b"hello");
        let b = compute_sha256_bytes(b"hello");
        assert_eq!(a, b);
        let c = compute_sha256_bytes(b"world");
        assert_ne!(a, c);
    }
}
