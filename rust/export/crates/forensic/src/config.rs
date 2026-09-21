//! Forensic configuration, driven entirely by environment variables so the
//! subsystem never becomes part of the normal export pipeline.
//!
//! | Env var                    | Meaning                                             | Default        |
//! |----------------------------|-----------------------------------------------------|----------------|
//! | `EXPORT_FORENSIC=1`        | Master switch                                       | off            |
//! | `EXPORT_FORENSIC_LEVEL=1`  | JSON + hash + validators                            | 1              |
//! | `EXPORT_FORENSIC_LEVEL=2`  | + raw RGBA stage buffers                            |                |
//! | `EXPORT_FORENSIC_LEVEL=3`  | + PNG visualizations                                |                |
//! | `EXPORT_FORENSIC_LEVEL=4`  | + full glyph metrics + blend diagnostics + report   |                |
//! | `EXPORT_FORENSIC_DIR`      | Output directory for dumps + report.html            | exports/forensic |
//! | `EXPORT_FORENSIC_FRAMES`   | Comma-separated frame indices to capture            | 0              |

use std::collections::BTreeSet;
use std::path::PathBuf;

/// Tolerance for a pixel-pair comparison. `stage_a` output is diffed against
/// `stage_b` output for matching frames/dimensions; the pair FAILS when the
/// fraction of differing pixels exceeds `tolerance`.
#[derive(Debug, Clone)]
pub struct RgbaPair {
    pub stage_a: &'static str,
    pub stage_b: &'static str,
    pub tolerance: f64,
}

#[derive(Debug, Clone)]
pub struct ForensicConfig {
    pub enabled: bool,
    pub level: u8,
    pub out_dir: PathBuf,
    pub frames: BTreeSet<u64>,
    pub pairs: Vec<RgbaPair>,
}

impl Default for ForensicConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            level: 1,
            out_dir: PathBuf::from("exports/forensic"),
            frames: BTreeSet::from([0]),
            pairs: default_pairs(),
        }
    }
}

impl ForensicConfig {
    pub fn from_env() -> Self {
        let level = std::env::var("EXPORT_FORENSIC_LEVEL")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(1)
            .clamp(1, 4);

        let master = std::env::var("EXPORT_FORENSIC")
            .map(|v| v.trim() == "1")
            .unwrap_or(false);
        let enabled = master || std::env::var("EXPORT_FORENSIC_LEVEL").is_ok();

        let out_dir = std::env::var("EXPORT_FORENSIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("exports/forensic"));

        let frames = std::env::var("EXPORT_FORENSIC_FRAMES")
            .ok()
            .map(|v| {
                v.split(',')
                    .filter_map(|s| s.trim().parse::<u64>().ok())
                    .collect::<BTreeSet<_>>()
            })
            .filter(|set| !set.is_empty())
            .unwrap_or_else(|| BTreeSet::from([0]));

        Self {
            enabled,
            level,
            out_dir,
            frames,
            pairs: default_pairs(),
        }
    }

    /// Whether a frame should be captured (forensic enabled AND frame selected).
    pub fn should_capture(&self, frame: u64) -> bool {
        self.enabled && (self.frames.is_empty() || self.frames.contains(&frame))
    }
}

pub fn default_pairs() -> Vec<RgbaPair> {
    vec![
        // CPU-rasterized text buffer vs the same bytes read back from the GPU
        // texture after the aligned upload — catches upload corruption.
        RgbaPair {
            stage_a: "cpu_raster",
            stage_b: "gpu_upload",
            tolerance: 0.001,
        },
        // CPU-rasterized text buffer vs the text region cropped out of the GPU
        // readback at the SAME node bounds — catches text distortion between
        // the CPU raster and the composited GPU frame (the first divergent
        // pixel pinpoints the corrupting stage).
        RgbaPair {
            stage_a: "cpu_raster",
            stage_b: "gpu_readback",
            tolerance: 0.005,
        },
        // Full frame rendered by the GPU executor vs the software renderer
        // for the SAME evaluated frame — the primary renderer-divergence gate.
        RgbaPair {
            stage_a: "gpu_readback",
            stage_b: "cpu_reference",
            tolerance: 0.005,
        },
        // The frame returned to the encoder vs the raw GPU readback — catches
        // any post-readback corruption before encode.
        RgbaPair {
            stage_a: "final_frame",
            stage_b: "gpu_readback",
            tolerance: 0.001,
        },
        // Final frame vs a per-run preview reference (browser PNG) — populated
        // only when a `preview` stage is recorded. Canonical JSON remains the
        // primary reference; this is a visual-parity check only.
        RgbaPair {
            stage_a: "final_frame",
            stage_b: "preview",
            tolerance: 0.01,
        },
    ]
}
