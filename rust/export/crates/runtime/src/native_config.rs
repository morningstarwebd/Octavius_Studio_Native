//! Native (non-network) runtime configuration.
//!
//! Split from the legacy `config.rs`, which mixed transport settings
//! (`DEFAULT_PORT`, `allowed_origins`, `runtime.toml`) with filesystem needs.
//! `config.rs` stays untouched for the legacy binary; everything new uses this
//! module. No ports, no hosts, no origins here.

use std::path::PathBuf;

/// Directories owned by the Rust side of the export. The frontend never
/// constructs these; it only receives the final output path.
#[derive(Debug, Clone)]
pub struct NativeDirs {
    /// Working root: `%TEMP%/native-export` (same location the WS runtime
    /// used in `job.rs::compute_output_path`, now without any URL).
    pub work_root: PathBuf,
    /// Content-addressed asset staging (`stage_path` destination).
    pub assets_dir: PathBuf,
}

impl NativeDirs {
    pub fn standard() -> Self {
        let work_root = std::env::temp_dir().join("native-export");
        let assets_dir = work_root.join("assets");
        Self {
            work_root,
            assets_dir,
        }
    }

    /// Create working directories if missing. Idempotent.
    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.work_root)?;
        std::fs::create_dir_all(&self.assets_dir)?;
        Ok(())
    }

    /// Rust-owned output path for one job. `{work_root}/{job_id}.mp4`.
    /// The caller validates the job id is filename-safe before calling.
    pub fn output_for(&self, job_id: &str) -> PathBuf {
        self.work_root.join(format!("{job_id}.mp4"))
    }
}
