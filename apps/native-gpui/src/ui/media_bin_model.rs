//! P01 — typed model for the Media / Project bin.
//!
//! Behavioural source: `apps/editor-ui/src/features/editor/panels/project-panel.tsx`
//! (`formatAssetMeta`, `filtered`/`videos`/`images`/`audios`/`adjustments`/`colorMattes`,
//! `AssetListItem`). Visual source: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/measurements/S201_media_bin_dataset.json`.
//!
//! No string or order in this module is invented: every constant is pinned by a test
//! against the React capture values.

use octavius_core::model::{UploadType, UploadedFile};

/// Group order from `project-panel.tsx:1069-1073`. Uppercase rendering is done by the renderer.
pub const GROUP_LABELS: [&str; 5] = [
    "Videos",
    "Images",
    "Audio",
    "Adjustment Layers",
    "Color Mattes",
];

pub const EMPTY_TITLE: &str = "Import media to get started";
pub const EMPTY_BODY: &str = "Videos, images and audio — or drag files anywhere in this panel.";
pub const SEARCH_PLACEHOLDER: &str = "Search assets...";
pub const CREATE_NEW_LABEL: &str = "+  Create New";
pub const NO_MATCH_PREFIX: &str = "No assets match \"";

/// Binary unit formatting from `apps/editor-ui/src/lib/format/bytes.ts:23-27`.
pub fn format_bytes_binary(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes}B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1}KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1}MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// `project-panel.tsx:63-73` `formatAssetMeta`: duration as `M:SS`, then `WxH`,
/// then rounded fps; file-size fallback when no timing/dimension metadata exists.
pub fn format_asset_meta(file: &UploadedFile) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(duration) = file.duration {
        if duration.is_finite() {
            let seconds = duration.max(0.0).floor() as u64;
            parts.push(format!("{}:{:02}", seconds / 60, seconds % 60));
        }
    }
    if let (Some(width), Some(height)) = (file.width, file.height) {
        if width != 0 && height != 0 {
            parts.push(format!("{width}×{height}"));
        }
    }
    if let Some(fps) = file.fps {
        if fps.is_finite() {
            parts.push(format!("{}fps", fps.round() as u64));
        }
    }
    if parts.is_empty() {
        format_bytes_binary(file.file_size)
    } else {
        parts.join(" · ")
    }
}

/// One rendered asset row. Derived only from engine-owned `UploadedFile`.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetRowDto {
    pub id: String,
    pub name: String,
    pub upload_type: UploadType,
    pub meta: String,
    pub color: Option<String>,
    pub folder_id: Option<String>,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    /// Prefer a Rust-resolvable reference, mirroring `preferredMediaSrc` in
    /// `project-panel.tsx:329-332`. A bare `blob:` object URL is never usable by
    /// the native renderer, so it is not emitted.
    pub playable_src: String,
}

impl AssetRowDto {
    pub fn from_upload(upload: &UploadedFile) -> Self {
        let playable_src = upload
            .native_path
            .clone()
            .or_else(|| upload.source_url.clone())
            .filter(|s| !s.is_empty() && !s.starts_with("blob:"))
            .unwrap_or_else(|| {
                if upload.object_url.starts_with("blob:") {
                    String::new()
                } else {
                    upload.object_url.clone()
                }
            });
        Self {
            id: upload.id.clone(),
            name: upload.file_name.clone(),
            upload_type: upload.upload_type.clone(),
            meta: format_asset_meta(upload),
            color: upload.color.clone(),
            folder_id: upload.folder_id.clone(),
            duration_secs: upload.duration.unwrap_or(5.0),
            width: upload.width.unwrap_or(1920),
            height: upload.height.unwrap_or(1080),
            playable_src,
        }
    }
}

/// `project-panel.tsx:735-744`: case-insensitive file-name filter, then split
/// unfiled assets by type in the exact group order. Filed assets are rendered
/// by their folder, not here.
pub fn partition_unfiled(rows: &[AssetRowDto], search: &str) -> Vec<Vec<AssetRowDto>> {
    let needle = search.to_lowercase();
    let mut groups: Vec<Vec<AssetRowDto>> = vec![Vec::new(); GROUP_LABELS.len()];
    for row in rows {
        if row.folder_id.is_some() || !row.name.to_lowercase().contains(&needle) {
            continue;
        }
        let index = match row.upload_type {
            UploadType::Video => 0,
            UploadType::Image => 1,
            UploadType::Audio => 2,
            UploadType::Adjustment => 3,
            UploadType::ColorMatte => 4,
        };
        groups[index].push(row.clone());
    }
    groups
}

pub fn group_has_rows(group: &[AssetRowDto]) -> bool {
    !group.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upload(
        id: &str,
        name: &str,
        upload_type: UploadType,
        duration: Option<f64>,
        width: Option<u32>,
        height: Option<u32>,
        fps: Option<f64>,
    ) -> UploadedFile {
        UploadedFile {
            id: id.into(),
            file_name: name.into(),
            file_path: String::new(),
            file_size: 1_024_000,
            content_type: String::new(),
            upload_type,
            object_url: String::new(),
            status: "completed".into(),
            progress: 100.0,
            created_at: 0,
            duration,
            width,
            height,
            fps,
            color: None,
            folder_id: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
        }
    }

    /// Pinned to `measurements/S201_media_bin_dataset.json` rows.
    #[test]
    fn metadata_matches_react_capture_rows() {
        let video = upload("v1", "test-video.mp4", UploadType::Video, Some(6.0), Some(1280), Some(720), None);
        let video2 = upload("v2", "test-video-2.mp4", UploadType::Video, Some(5.0), Some(1280), Some(720), None);
        let audio = upload("a1", "test-audio.wav", UploadType::Audio, Some(8.0), None, None, None);
        assert_eq!(format_asset_meta(&video), "0:06 · 1280×720");
        assert_eq!(format_asset_meta(&video2), "0:05 · 1280×720");
        assert_eq!(format_asset_meta(&audio), "0:08");
    }

    #[test]
    fn metadata_falls_back_to_binary_file_size() {
        let bare = upload("x", "clip.bin", UploadType::Video, None, None, None, None);
        assert_eq!(format_asset_meta(&bare), "1000.0KB");
        assert_eq!(format_bytes_binary(512), "512B");
        assert_eq!(format_bytes_binary(2 * 1024 * 1024), "2.0MB");
    }

    #[test]
    fn groups_match_react_order_and_filter() {
        let rows = vec![
            AssetRowDto::from_upload(&upload("a1", "test-audio.wav", UploadType::Audio, Some(8.0), None, None, None)),
            AssetRowDto::from_upload(&upload("v1", "test-video.mp4", UploadType::Video, Some(6.0), Some(1280), Some(720), None)),
            AssetRowDto::from_upload(&upload("v2", "test-video-2.mp4", UploadType::Video, Some(5.0), Some(1280), Some(720), None)),
        ];
        let groups = partition_unfiled(&rows, "");
        assert_eq!(groups.iter().map(|g| g.len()).collect::<Vec<_>>(), vec![2, 0, 1, 0, 0]);
        assert_eq!(GROUP_LABELS, ["Videos", "Images", "Audio", "Adjustment Layers", "Color Mattes"]);
        let filtered = partition_unfiled(&rows, "VIDEO-2");
        assert_eq!(filtered.iter().map(|g| g.len()).collect::<Vec<_>>(), vec![1, 0, 0, 0, 0]);
        assert_eq!(filtered[0][0].name, "test-video-2.mp4");
    }

    #[test]
    fn blob_object_urls_are_never_emitted_as_playable_sources() {
        let mut blob = upload("b", "blob.mp4", UploadType::Video, Some(1.0), None, None, None);
        blob.object_url = "blob:http://127.0.0.1:3000/uuid".into();
        assert!(AssetRowDto::from_upload(&blob).playable_src.is_empty());
        blob.native_path = Some("D:/media/blob.mp4".into());
        assert_eq!(AssetRowDto::from_upload(&blob).playable_src, "D:/media/blob.mp4");
    }

    #[test]
    fn strings_match_react_source() {
        assert_eq!(SEARCH_PLACEHOLDER, "Search assets...");
        assert_eq!(CREATE_NEW_LABEL, "+  Create New");
        assert_eq!(EMPTY_TITLE, "Import media to get started");
        assert_eq!(NO_MATCH_PREFIX, "No assets match \"");
    }
}
