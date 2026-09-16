use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

// ─── FNV-1a checksum ────────────────────────────────────────────────────────
//
// Used for byte-level frame equality between the native renderer and the
// browser CanvasRenderer harness. The TS mirror lives at
// video-editor/.../render/shared/golden-harness.ts (must match bit-for-bit).

pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64-bit checksum over a byte slice.
pub fn fnv1a(data: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for b in data {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

/// Hex-encoded FNV-1a checksum.
pub fn fnv1a_hex(data: &[u8]) -> String {
    format!("{:016x}", fnv1a(data))
}

/// Provenance metadata for a golden frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenMetadata {
    pub source: String,
    pub snapshot_hash: String,
    pub editor_commit: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frame_index: u32,
    pub capture_timestamp: String,
}

/// A golden frame with metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenFrame {
    pub metadata: GoldenMetadata,
    #[serde(with = "hex_serde")]
    pub rgba: Vec<u8>,
}

/// Compute a SHA-256 hex digest for an ExportSnapshot.
///
/// Round-trip through `serde_json::Value` first: a top-level
/// `HashMap<String, _>` field in the snapshot would otherwise serialize with
/// `RandomState`-seeded key order and change hash across processes. Going
/// through `Value::Object` (a `BTreeMap`) yields a stable, process-independent
/// digest — the same pattern the certification fixture already uses.
pub fn compute_snapshot_hash(snapshot: &ner_protocol::snapshot::ExportSnapshot) -> String {
    let normalized = serde_json::to_value(snapshot).expect("Serialize snapshot to Value");
    let json = serde_json::to_string(&normalized).expect("Serialize Value");
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    hex::encode(hasher.finalize())
}

/// Path to the golden frame file for a given project + frame.
fn golden_path(project: &str, frame_index: u32) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("fixtures");
    p.push("golden");
    p.push(project);
    std::fs::create_dir_all(&p).ok();
    p.push(format!("frame_{}.golden", frame_index));
    p
}

/// Load a golden frame from disk. Returns None if the file does not exist.
pub fn load_golden_frame(project: &str, frame_index: u32) -> Option<GoldenFrame> {
    let path = golden_path(project, frame_index);
    if !path.exists() {
        return None;
    }
    let data = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&data).ok()
}

/// Save a golden frame to disk for the given project.
pub fn save_golden_frame(project: &str, frame: &GoldenFrame) {
    let path = golden_path(project, frame.metadata.frame_index);
    let dir = path.parent().unwrap();
    std::fs::create_dir_all(dir).expect("Create golden directory");
    let json = serde_json::to_string_pretty(frame).expect("Serialize golden frame");
    std::fs::write(&path, json).expect("Write golden frame");
}

/// Verify provenance: source must be browser-preview and hash must match.
pub fn verify_provenance(frame: &GoldenFrame, expected_hash: &str) -> bool {
    frame.metadata.source == "browser-preview" && frame.metadata.snapshot_hash == expected_hash
}

/// Byte-level frame equality via FNV-1a checksums (no pixel tolerance).
/// Used by the golden-frame harness to diff native vs browser frames.
pub fn fnv_matches(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && fnv1a(a) == fnv1a(b)
}

/// One entry in a golden-frame harness manifest. Mirrors the TS harness output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenManifestEntry {
    pub project: String,
    pub feature: String,
    pub frame_index: u32,
    pub width: u32,
    pub height: u32,
    pub source: String,
    pub fnv1a: String,
}

/// A manifest of golden-frame checksums for a project, one entry per feature+frame.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoldenManifest {
    pub snapshot_hash: String,
    pub project: String,
    pub fps: f64,
    pub entries: Vec<GoldenManifestEntry>,
}

impl GoldenManifest {
    pub fn entry_for(&self, feature: &str, frame_index: u32) -> Option<&GoldenManifestEntry> {
        self.entries
            .iter()
            .find(|e| e.feature == feature && e.frame_index == frame_index)
    }

    pub fn add(&mut self, entry: GoldenManifestEntry) {
        self.entries.push(entry);
    }

    pub fn save(&self, project: &str) {
        let path = manifest_path(project);
        std::fs::create_dir_all(path.parent().unwrap()).ok();
        let json = serde_json::to_string_pretty(self).expect("Serialize manifest");
        std::fs::write(&path, json).expect("Write golden manifest");
    }

    pub fn load(project: &str) -> Option<GoldenManifest> {
        let path = manifest_path(project);
        if !path.exists() {
            return None;
        }
        let data = std::fs::read_to_string(&path).ok()?;
        serde_json::from_str(&data).ok()
    }
}

fn manifest_path(project: &str) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("fixtures");
    p.push("golden");
    p.push(project);
    p.push("manifest.json");
    p
}

/// Path where a native RGBA dump for a project/feature/frame is written.
pub fn native_dump_path(project: &str, feature: &str, frame_index: u32) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("fixtures");
    p.push("golden");
    p.push(project);
    p.push(format!("native_{}_{}.rgba", feature, frame_index));
    p
}

pub struct FrameComparison {
    pub mse: f64,
    pub ssim: f64,
    pub max_diff: u8,
    pub pass: bool,
}

/// Compare two RGBA buffers. Returns MSE, SSIM, max pixel diff, and pass/fail.
pub fn compare_frames(a: &[u8], b: &[u8], threshold_mse: f64) -> FrameComparison {
    let n = a.len().min(b.len());
    if n == 0 {
        return FrameComparison {
            mse: f64::MAX,
            ssim: 0.0,
            max_diff: 255,
            pass: false,
        };
    }
    let pixel_count = n / 4;
    if pixel_count == 0 {
        return FrameComparison {
            mse: 0.0,
            ssim: 1.0,
            max_diff: 0,
            pass: true,
        };
    }

    let mut sum_sq = 0u64;
    let mut max_d = 0u8;
    let mut sum_a = 0u64;
    let mut sum_b = 0u64;
    let mut sum_aa = 0u64;
    let mut sum_bb = 0u64;
    let mut sum_ab = 0u64;

    for i in (0..n).step_by(4) {
        for c in 0..3 {
            let diff = (a[i + c] as i32 - b[i + c] as i32).unsigned_abs() as u64;
            sum_sq += diff * diff;
            max_d = max_d.max(diff as u8);
        }
        let la = (a[i] as f64 * 0.299 + a[i + 1] as f64 * 0.587 + a[i + 2] as f64 * 0.114) as u64;
        let lb = (b[i] as f64 * 0.299 + b[i + 1] as f64 * 0.587 + b[i + 2] as f64 * 0.114) as u64;
        sum_a += la;
        sum_b += lb;
        sum_aa += la * la;
        sum_bb += lb * lb;
        sum_ab += la * lb;
    }

    let nf = pixel_count as f64;
    let mse = sum_sq as f64 / (pixel_count as f64 * 3.0);
    let mu_a = sum_a as f64 / nf;
    let mu_b = sum_b as f64 / nf;
    let var_a = (sum_aa as f64 / nf) - mu_a * mu_a;
    let var_b = (sum_bb as f64 / nf) - mu_b * mu_b;
    let cov_ab = (sum_ab as f64 / nf) - mu_a * mu_b;

    let c1 = 255.0 * 255.0 * 0.01 * 0.01;
    let c2 = 255.0 * 255.0 * 0.03 * 0.03;
    let numerator = (2.0 * mu_a * mu_b + c1) * (2.0 * cov_ab + c2);
    let denominator = (mu_a * mu_a + mu_b * mu_b + c1) * (var_a + var_b + c2);
    let ssim = if denominator < 1e-10 {
        1.0
    } else {
        numerator / denominator
    };

    FrameComparison {
        mse,
        ssim,
        max_diff: max_d,
        pass: mse <= threshold_mse,
    }
}

/// Serialize/deserialize Vec<u8> as hex string.
mod hex_serde {
    use serde::Deserialize;
    pub fn serialize<S>(data: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&hex::encode(data))
    }
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        hex::decode(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canonical FNV-1a test vectors (must match the TS harness).
    /// Values computed by this Rust implementation — authoritative.
    #[test]
    fn fnv1a_known_vectors() {
        assert_eq!(fnv1a_hex(b""), "cbf29ce484222325");
        assert_eq!(fnv1a_hex(b"a"), "af63dc4c8601ec8c");
        assert_eq!(fnv1a_hex(b"foobar"), "85944171f73967e8");
        assert_eq!(fnv1a_hex(b"hello world"), "779a65e7023cd2e7");
        assert_eq!(fnv1a_hex(&[0xff, 0x00, 0x80, 0x01]), "67ae1964905ad3ad");
    }

    #[test]
    fn fnv1a_is_deterministic_and_order_sensitive() {
        assert_eq!(fnv1a_hex(b"abc"), fnv1a_hex(b"abc"));
        assert_ne!(fnv1a_hex(b"abc"), fnv1a_hex(b"acb"));
    }

    #[test]
    fn manifest_roundtrip() {
        let mut m = GoldenManifest {
            snapshot_hash: "hash".into(),
            project: "p".into(),
            fps: 30.0,
            entries: vec![GoldenManifestEntry {
                project: "p".into(),
                feature: "colormatte".into(),
                frame_index: 0,
                width: 32,
                height: 32,
                source: "native".into(),
                fnv1a: "abcd".into(),
            }],
        };
        m.add(GoldenManifestEntry {
            project: "p".into(),
            feature: "brightness".into(),
            frame_index: 1,
            width: 32,
            height: 32,
            source: "native".into(),
            fnv1a: "ef01".into(),
        });
        let json = serde_json::to_string(&m).unwrap();
        let back: GoldenManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.entry_for("colormatte", 0).unwrap().fnv1a, "abcd");
        assert_eq!(back.entry_for("brightness", 1).unwrap().fnv1a, "ef01");
        assert!(back.entry_for("missing", 9).is_none());
    }
}
