//! Asset identity — port of `media/storage/asset-ref.ts` + `hashing.ts`.

use serde::{Deserialize, Serialize};

/// Stable content identity (TS: asset-ref hash + resolver key).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetId(pub String);

impl AssetId {
    pub fn new(id: &str) -> Self {
        Self(id.to_string())
    }
}
