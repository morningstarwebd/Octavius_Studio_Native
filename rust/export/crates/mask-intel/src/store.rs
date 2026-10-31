use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{MaskError, MaskResult};
use crate::matte::{MatteFormat, MatteFrame};
use crate::time::MediaTime;
use crate::MATTE_FILE_VERSION;

const MAGIC: &[u8; 4] = b"OMM1";
/// magic(4) + version(1) + format(1) + width(4) + height(4) + pts(8)
/// + time_base_num(4) + time_base_den(4) + confidence(4).
pub(crate) const HEADER_LEN: usize = 34;

/// Per-asset manifest. Prompts/corrections stay in the project document;
/// this records what produced the stored frames so a stale set is detectable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskManifest {
    pub mask_id: String,
    pub revision: u64,
    pub backend_id: String,
    pub format: MatteFormat,
    #[serde(default)]
    pub frame_count: u32,
    /// Producer confidence summary, `0..1`.
    #[serde(default)]
    pub min_confidence: f32,
    /// Set revision as authored by the producer (directory is `v<version>`).
    /// `revision` stays the store's monotonic counter; `version` is the
    /// identity the project references. Defaults to 0 for older manifests.
    #[serde(default)]
    pub version: u32,
    /// Producer frame rate, used for nearest-timestamp lookup only.
    #[serde(default)]
    pub fps: f64,
    /// Total frames in the source set (may exceed the staged subset).
    #[serde(default)]
    pub total_frames: u32,
    /// Analysis resolution the stored frames were produced at.
    #[serde(default)]
    pub analysis_width: u32,
    #[serde(default)]
    pub analysis_height: u32,
}

/// Persistent matte store:
///
/// ```text
/// <root>/<mask_id>/manifest.json
/// <root>/<mask_id>/frames/<pts_micros>.matte
/// ```
///
/// Derived data only — deleting the directory is always safe.
#[derive(Clone, Debug)]
pub struct MatteStore {
    root: PathBuf,
}

impl MatteStore {
    pub fn open(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn frames_dir(&self, mask_id: &str) -> MaskResult<PathBuf> {
        Ok(self.mask_dir(mask_id)?.join("frames"))
    }

    pub fn frame_path(&self, mask_id: &str, pts_micros: i64) -> MaskResult<PathBuf> {
        Ok(self
            .frames_dir(mask_id)?
            .join(format!("{pts_micros}.matte")))
    }

    fn mask_dir(&self, mask_id: &str) -> MaskResult<PathBuf> {
        validate_id(mask_id)?;
        Ok(self.root.join(mask_id))
    }

    pub fn write_frame(&self, mask_id: &str, frame: &MatteFrame) -> MaskResult<PathBuf> {
        let dir = self.frames_dir(mask_id)?;
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.matte", frame.pts.micros()));
        let tmp = dir.join(format!("{}.tmp", frame.pts.micros()));

        let mut file = fs::File::create(&tmp)?;
        file.write_all(&encode_frame(frame))?;
        file.sync_all()?;
        drop(file);

        // Windows `rename` refuses to replace; remove first. The temp file
        // makes the window where neither file exists as small as possible.
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::rename(&tmp, &path)?;
        Ok(path)
    }

    pub fn read_frame(&self, mask_id: &str, pts_micros: i64) -> MaskResult<Option<MatteFrame>> {
        let path = self.frame_path(mask_id, pts_micros)?;
        match fs::read(&path) {
            Ok(bytes) => decode_frame(&bytes).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(MaskError::Io(e)),
        }
    }

    pub fn has_frame(&self, mask_id: &str, pts_micros: i64) -> bool {
        self.frame_path(mask_id, pts_micros)
            .map(|p| p.exists())
            .unwrap_or(false)
    }

    /// Stored timestamps (microseconds), ascending.
    pub fn list_frames(&self, mask_id: &str) -> MaskResult<Vec<i64>> {
        let dir = self.frames_dir(mask_id)?;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(MaskError::Io(e)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(stem) = name.strip_suffix(".matte") else {
                continue;
            };
            if let Ok(pts) = stem.parse::<i64>() {
                out.push(pts);
            }
        }
        out.sort_unstable();
        Ok(out)
    }

    /// Delete frames at or after `from_micros`. Returns how many were removed.
    /// Used when a correction invalidates forward propagation.
    pub fn invalidate_from(&self, mask_id: &str, from_micros: i64) -> MaskResult<usize> {
        let mut removed = 0;
        for pts in self.list_frames(mask_id)? {
            if pts >= from_micros {
                fs::remove_file(self.frame_path(mask_id, pts)?)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Delete frames inside `[from_micros, to_micros]`.
    pub fn invalidate_range(
        &self,
        mask_id: &str,
        from_micros: i64,
        to_micros: i64,
    ) -> MaskResult<usize> {
        if from_micros > to_micros {
            return Ok(0);
        }
        let mut removed = 0;
        for pts in self.list_frames(mask_id)? {
            if pts >= from_micros && pts <= to_micros {
                fs::remove_file(self.frame_path(mask_id, pts)?)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    pub fn write_manifest(&self, manifest: &MaskManifest) -> MaskResult<()> {
        let dir = self.mask_dir(&manifest.mask_id)?;
        fs::create_dir_all(&dir)?;
        let json = serde_json::to_vec_pretty(manifest)?;
        let path = dir.join("manifest.json");
        let tmp = dir.join("manifest.json.tmp");
        fs::write(&tmp, &json)?;
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn read_manifest(&self, mask_id: &str) -> MaskResult<Option<MaskManifest>> {
        let path = self.mask_dir(mask_id)?.join("manifest.json");
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(MaskError::Io(e)),
        }
    }
}

/// Reject ids that could escape the store root or collide with files.
pub(crate) fn validate_id(mask_id: &str) -> MaskResult<()> {
    let bad = mask_id.is_empty()
        || mask_id == "."
        || mask_id == ".."
        || mask_id.contains('/')
        || mask_id.contains('\\')
        || mask_id.contains(':')
        || mask_id.contains('\0');
    if bad {
        return Err(MaskError::InvalidMatte(format!(
            "unsafe mask id {mask_id:?}"
        )));
    }
    Ok(())
}

pub(crate) fn encode_frame(frame: &MatteFrame) -> Vec<u8> {
    let format = match frame.format {
        MatteFormat::R8Unorm => 0u8,
        MatteFormat::R16Float => 1u8,
    };
    let mut out = Vec::with_capacity(HEADER_LEN + frame.data.len());
    out.extend_from_slice(MAGIC);
    out.push(MATTE_FILE_VERSION);
    out.push(format);
    out.extend_from_slice(&frame.width.to_le_bytes());
    out.extend_from_slice(&frame.height.to_le_bytes());
    out.extend_from_slice(&frame.pts.pts.to_le_bytes());
    out.extend_from_slice(&frame.pts.time_base_num.to_le_bytes());
    out.extend_from_slice(&frame.pts.time_base_den.to_le_bytes());
    out.extend_from_slice(&frame.confidence.to_le_bytes());
    out.extend_from_slice(&frame.data);
    out
}

pub(crate) fn decode_frame(bytes: &[u8]) -> MaskResult<MatteFrame> {
    if bytes.len() < HEADER_LEN || &bytes[0..4] != MAGIC {
        return Err(MaskError::InvalidMatte(
            "bad magic or truncated header".into(),
        ));
    }
    let version = bytes[4];
    if version != MATTE_FILE_VERSION {
        return Err(MaskError::InvalidMatte(format!(
            "unsupported matte version {version}"
        )));
    }
    let format = match bytes[5] {
        0 => MatteFormat::R8Unorm,
        1 => MatteFormat::R16Float,
        other => return Err(MaskError::InvalidMatte(format!("unknown format {other}"))),
    };
    let width = read_u32(bytes, 6)?;
    let height = read_u32(bytes, 10)?;
    let pts = read_i64(bytes, 14)?;
    let tbn = read_i32(bytes, 22)?;
    let tbd = read_i32(bytes, 26)?;
    let confidence = read_f32(bytes, 30)?;
    let time = MediaTime::new(pts, tbn, tbd)
        .ok_or_else(|| MaskError::InvalidMatte("invalid time base".into()))?;
    MatteFrame::new(
        width,
        height,
        time,
        format,
        bytes[HEADER_LEN..].to_vec(),
        confidence,
    )
}

fn read_u32(bytes: &[u8], at: usize) -> MaskResult<u32> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| MaskError::InvalidMatte("truncated header".into()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32(bytes: &[u8], at: usize) -> MaskResult<i32> {
    Ok(read_u32(bytes, at)? as i32)
}

fn read_i64(bytes: &[u8], at: usize) -> MaskResult<i64> {
    let lo = u64::from(read_u32(bytes, at)?);
    let hi = u64::from(read_u32(bytes, at + 4)?);
    Ok(((hi << 32) | lo) as i64)
}

fn read_f32(bytes: &[u8], at: usize) -> MaskResult<f32> {
    Ok(f32::from_bits(read_u32(bytes, at)?))
}
