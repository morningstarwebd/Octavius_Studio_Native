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

    /// Container kind for output path derivation (D-12, D-13).
    pub fn output_for(&self, job_id: &str) -> PathBuf {
        self.output_for_container(job_id, ContainerKind::Mp4)
    }

    /// Derive the Rust-owned output path (or sequence pattern) for `container`.
    pub fn output_for_container(&self, job_id: &str, container: ContainerKind) -> PathBuf {
        match container {
            ContainerKind::Mp4 => self.work_root.join(format!("{job_id}.mp4")),
            ContainerKind::Mov => self.work_root.join(format!("{job_id}.mov")),
            ContainerKind::Webm => self.work_root.join(format!("{job_id}.webm")),
            ContainerKind::Mkv => self.work_root.join(format!("{job_id}.mkv")),
            ContainerKind::PngSequence => self.work_root.join(format!("{job_id}-%06d.png")),
            ContainerKind::JpgSequence => self.work_root.join(format!("{job_id}-%06d.jpg")),
        }
    }
}

/// Supported export container kinds for path derivation (D-12, D-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    Mp4,
    Mov,
    Webm,
    Mkv,
    PngSequence,
    JpgSequence,
}

impl ContainerKind {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "mov" | "quicktime" => Self::Mov,
            "webm" => Self::Webm,
            "mkv" | "matroska" => Self::Mkv,
            "png" | "png-sequence" | "png_sequence" => Self::PngSequence,
            "jpg" | "jpeg" | "jpg-sequence" | "jpg_sequence" => Self::JpgSequence,
            _ => Self::Mp4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d12_d13_output_for_container_derives_pattern_and_extension() {
        let dirs = NativeDirs::standard();
        let png = dirs.output_for_container("job1", ContainerKind::PngSequence);
        assert!(png.to_string_lossy().ends_with("job1-%06d.png"));
        let mov = dirs.output_for_container("job1", ContainerKind::Mov);
        assert!(mov.to_string_lossy().ends_with("job1.mov"));
        let mp4 = dirs.output_for("job1");
        assert!(mp4.to_string_lossy().ends_with("job1.mp4"));
    }
}
