//! Typed connector between the GPUI shell and the authoritative Rust engine.
//!
//! No Tauri IPC is involved: the engine crates are linked in-process and the
//! `Store` owned by `EngineBridge` is the only owner of project state. This
//! module adds the shell-level glue that the Tauri commands normally provide:
//! native media import, upload-row mirroring, frame-source resolution and
//! project persistence.

use octavius_app::dispatch::Store;
use octavius_app::media_ops;
use octavius_core::commands::add_upload;
use octavius_core::model::{UploadType, UploadedFile};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub mod frames;

/// Result of one native media import, expressed in engine units.
#[derive(Debug, Clone)]
pub struct ImportedMedia {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub duration_ms: f64,
    pub width: f64,
    pub height: f64,
    pub fps: f64,
    pub path: String,
}

/// Import a real file into the authoritative Store.
///
/// The engine import registers a `MediaAsset` in `project.media_assets`. The
/// GPUI media bin reads `project.uploads`, so a matching upload row is mirrored
/// in the SAME store, with the SAME id, so clips resolved by `assetId` work.
/// Both writes are typed `EditorCommand`s; no presentation code mutates the
/// project directly.
pub fn import_media_file(store: &mut Store, path: &Path) -> Result<ImportedMedia, String> {
    let imported = media_ops::import_media_file_as(store, path, None)
        .map_err(|error| format!("Import failed: {error}"))?;

    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let upload_type = match imported.kind.as_str() {
        "image" => UploadType::Image,
        "audio" => UploadType::Audio,
        _ => UploadType::Video,
    };
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let native_path = imported.path.clone();
    let upload = UploadedFile {
        id: imported.id.clone(),
        file_name: imported.source_name.clone(),
        file_path: native_path.clone(),
        file_size: imported.size_bytes,
        content_type: media_ops::mime_for_extension(extension).to_string(),
        upload_type,
        object_url: String::new(),
        status: "completed".to_string(),
        progress: 100.0,
        created_at: now_ms,
        duration: imported.duration_ms.map(|ms| ms / 1000.0),
        width: imported.width,
        height: imported.height,
        fps: imported.fps,
        color: None,
        folder_id: None,
        probe: None,
        persist_status: None,
        asset_ref: Some(imported.id.clone()),
        decode_strategy: None,
        native_path: Some(native_path.clone()),
        source_url: None,
    };
    if !store.dispatch(add_upload(upload)) {
        return Err("Import failed: the reducer rejected the mirrored upload row".to_string());
    }

    Ok(ImportedMedia {
        id: imported.id.clone(),
        name: imported.source_name.clone(),
        kind: imported.kind.clone(),
        duration_ms: imported.duration_ms.unwrap_or(0.0),
        width: imported.width.unwrap_or(1920) as f64,
        height: imported.height.unwrap_or(1080) as f64,
        fps: imported.fps.unwrap_or(0.0),
        path: native_path,
    })
}

/// A decodable media source for the clip currently under the playhead.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipSource {
    pub path: PathBuf,
    pub time_ms: f64,
    /// Stable identity of the displayed still. Frame extraction is skipped
    /// while this key is unchanged, so render/paint never spawns ffmpeg.
    pub key: String,
}

/// Resolve the native media backing the clip under the playhead. A clip may
/// name its media through `details.src` (non-blob path) or through `assetId`
/// resolved against the engine-owned `media_assets` / mirrored `uploads`.
pub fn source_at_playhead(store: &Store, playhead_ms: f64) -> Option<ClipSource> {
    let project = &store.project;
    let mut candidates: Vec<_> = project
        .clips
        .values()
        .filter(|clip| clip.display.from <= playhead_ms && playhead_ms < clip.display.to)
        .collect();
    candidates.sort_by(|a, b| b.display.from.total_cmp(&a.display.from));

    for clip in candidates {
        let direct = clip
            .details
            .get("src")
            .and_then(|value| value.as_str())
            .filter(|src| !src.is_empty() && !src.starts_with("blob:"));
        let path = direct
            .map(PathBuf::from)
            .or_else(|| {
                let asset_id = clip.asset_id.as_deref()?;
                project
                    .media_assets
                    .iter()
                    .find(|asset| asset.id == asset_id)
                    .and_then(|asset| asset.native_path.as_deref())
                    .map(PathBuf::from)
            })
            .or_else(|| {
                let asset_id = clip.asset_id.as_deref()?;
                project
                    .uploads
                    .iter()
                    .find(|upload| upload.id == asset_id)
                    .and_then(|upload| upload.native_path.as_deref())
                    .map(PathBuf::from)
            });
        if let Some(path) = path {
            let time_ms = playhead_ms - clip.display.from + clip.trim.from;
            let bucket = (time_ms / 100.0).round() as i64;
            return Some(ClipSource {
                path,
                time_ms: time_ms.max(0.0),
                key: format!("{}:{bucket}", clip.id),
            });
        }
    }
    None
}

/// Save the authoritative project to a native path.
pub fn save_project(store: &Store, path: &Path) -> Result<(), String> {
    octavius_app::persistence_ops::save_project_to_file(&store.project, path)
        .map_err(|error| format!("Save failed: {error}"))
}

/// Load a project and install it as the authoritative project.
pub fn load_project(store: &mut Store, path: &Path) -> Result<(), String> {
    let (project, _file) = octavius_app::persistence_ops::load_project_from_file(path)
        .map_err(|error| format!("Load failed: {error}"))?;
    store.replace_project(project);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_type_matches_engine_kind() {
        let ext_video = media_ops::kind_for_extension("mp4");
        assert_eq!(ext_video, "video");
        assert_eq!(media_ops::kind_for_extension("png"), "image");
        assert_eq!(media_ops::kind_for_extension("wav"), "audio");
    }

    /// A native import must be visible in BOTH engine-owned collections:
    /// `media_assets` is authoritative for clips, `uploads` is what the GPUI
    /// media bin renders. Dropping either half leaves the editor inert.
    #[test]
    fn import_registers_authoritative_asset_and_visible_upload_row() {
        let path = std::env::temp_dir().join("octavius-connector-fixture.png");
        let image = image::DynamicImage::new_rgb8(16, 16);
        image.save(&path).expect("write fixture image");

        let mut store = Store::new("connector-test");
        let imported = import_media_file(&mut store, &path).expect("import fixture");

        assert_eq!(store.project.media_assets.len(), 1);
        assert_eq!(store.project.uploads.len(), 1);
        let asset = &store.project.media_assets[0];
        let upload = &store.project.uploads[0];
        assert_eq!(asset.id, imported.id);
        assert_eq!(upload.id, imported.id, "clip assetId must resolve to the same row");
        assert_eq!(asset.native_path.as_deref(), Some(path.to_string_lossy().as_ref()));
        assert_eq!(upload.native_path.as_deref(), Some(path.to_string_lossy().as_ref()));
        assert_eq!(upload.upload_type, UploadType::Image);
        assert!(upload.folder_id.is_none(), "filed rows are hidden by the bin");

        std::fs::remove_file(&path).ok();
    }
}
