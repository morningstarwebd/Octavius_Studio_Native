use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use octavius_core::model::{
    Clip, ClipType, MediaAsset, Project, Transition, TransitionAlignment, TransitionEasing,
    TransitionHandles, TransitionPlacement,
};
use crate::media_providers::*;
use super::common::*;

    /// A project whose single clip is a media clip on the cold-open video track,
    /// sourcing `src` relative to the provider cache's assets dir. The canvas is
    /// set to `width`x`height` so the clip fills the frame exactly.
    ///
    /// `clip_type` is the kebab-case serde tag (`"image"`, `"video"`).
    pub(crate) fn media_project_with_src(src: &str, clip_type: &str, width: u32, height: u32) -> Project {
        let mut project = octavius_core::model::create_empty_project("preview-render");
        for seq in project.sequences.values_mut() {
            seq.canvas = octavius_core::model::CanvasSize { width, height };
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project
                        .tracks
                        .get(*id)
                        .is_some_and(|t| t.track_type == octavius_core::model::TrackType::Video)
                })
            })
            .cloned()
            .expect("cold-open V1 track");

        let value = serde_json::json!({
            "id": "c1",
            "type": clip_type,
            "trackId": track_id,
            "display": { "from": 0.0, "to": FIXTURE_MS },
            "trim": { "from": 0.0, "to": FIXTURE_MS },
            "details": { "src": src, "width": width, "height": height },
        });

        let clip: Clip = serde_json::from_value(value).expect("media clip fixture");
        project
            .tracks
            .get_mut(&track_id)
            .unwrap()
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    /// Classic two-clip cut from the ONE fixture video, with a linear centre-
    /// aligned 500ms `cross-dissolve` across the join at 1000ms (window
    /// 750..1250). A shows source media 0..1000; B is trimmed so its visible
    /// run starts at media 1500 — the two live frames inside the window are
    /// then genuinely different content from the same file, which is what lets
    /// a pixel assertion tell "blended" from "one source painted over the
    /// other". B's 1500ms trim head also gives the incoming side a real
    /// handle, the shape a user creates by trimming before overlapping.
    pub(crate) fn two_clip_dissolve_project() -> Project {
        let mut project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let track_id = project
            .tracks
            .values()
            .find(|t| t.track_type == octavius_core::model::TrackType::Video)
            .expect("cold-open V1 track")
            .id
            .clone();
        // Replace the single full-length clip with the two-clip cut.
        project.tracks.get_mut(&track_id).unwrap().clip_ids.clear();
        project.clips.clear();
        for (id, display_from, display_to, trim_from) in [
            ("a", 0.0, 1000.0, 0.0),
            ("b", 1000.0, 2000.0, 1500.0),
        ] {
            let value = serde_json::json!({
                "id": id,
                "type": "video",
                "trackId": track_id,
                "display": { "from": display_from, "to": display_to },
                "trim": { "from": trim_from, "to": 2000.0 },
                "details": { "src": VIDEO_SRC, "width": FIXTURE_W, "height": FIXTURE_H },
            });
            let clip: Clip = serde_json::from_value(value).expect("media clip fixture");
            project
                .tracks
                .get_mut(&track_id)
                .unwrap()
                .clip_ids
                .push(id.to_string());
            project.clips.insert(id.to_string(), clip);
        }
        assert!(
            octavius_core::reducer::reduce(
                &mut project,
                octavius_core::commands::apply_transition(
                    "a",
                    Some("b".to_string()),
                    "cross-dissolve",
                    500.0,
                    HashMap::new(),
                    Some(TransitionAlignment::Center),
                    Some(TransitionEasing::Linear),
                    Some(false),
                    Some(TransitionPlacement::Between),
                ),
            ),
            "the half-second centre cross-dissolve must apply"
        );
        project
    }

    /// Mean luma (Rec. 709) over a frame, 0..255. Deliberately typed on `&[u8]`
    /// so this module does not need `ner-renderer` as a direct dependency just
    /// to name the frame type.
    pub(crate) fn mean_luma(rgba: &[u8]) -> f64 {
        rgba.chunks_exact(4)
            .map(|px| 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64)
            .sum::<f64>()
            / (rgba.len() / 4) as f64
    }

    /// Minimal RGBA PNG writer (no compression dependency): one stored deflate
    /// block wrapping the raw scanlines.
    pub(crate) fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        let mut bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        push_chunk(&mut bytes, b"IHDR", &ihdr);

        // One scanline = filter byte (0 = None) + w RGBA pixels; the image is a
        // solid colour, so every scanline is identical and built once.
        let mut scanline: Vec<u8> = Vec::with_capacity(1 + (w * 4) as usize);
        scanline.push(0);
        for _ in 0..w {
            scanline.extend_from_slice(&rgba);
        }
        let mut raw: Vec<u8> = Vec::with_capacity(h as usize * scanline.len());
        for _ in 0..h {
            raw.extend_from_slice(&scanline);
        }
        let mut zlib: Vec<u8> = vec![0x78, 0x01];
        let len = raw.len() as u16;
        zlib.push(0x01);
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        push_chunk(&mut bytes, b"IDAT", &zlib);
        push_chunk(&mut bytes, b"IEND", &[]);

        std::fs::write(path, bytes).unwrap();
    }

    pub(crate) fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = Crc32::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.finish().to_be_bytes());
    }

    pub(crate) fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in data {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// A disposable root for the project-scope tests. Unique per call, so two
    /// tests never share a project directory.
    pub(crate) fn scope_test_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "octavius-scope-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("create scope root");
        root
    }

    /// One project's asset storage: `<root>/project-<id>/assets`, the layout
    /// `project_assets_dir` produces.
    pub(crate) fn project_assets_dir_for(root: &Path, project_id: &str) -> PathBuf {
        let dir = root.join(format!("project-{project_id}")).join("assets");
        std::fs::create_dir_all(&dir).expect("create project assets dir");
        dir
    }

    /// A project with the given id, registered assets and clips.
    pub(crate) fn project_with_assets(
        id: &str,
        assets: Vec<MediaAsset>,
        clips: Vec<(String, Clip)>,
    ) -> Project {
        let mut project = octavius_core::model::create_empty_project(id);
        project.id = id.to_string();
        project.media_assets = assets;
        project.clips = clips.into_iter().collect();
        project
    }

    /// A registered media asset pointing at one stored file.
    pub(crate) fn media_asset(id: &str, native_path: &Path) -> MediaAsset {
        MediaAsset {
            id: id.to_string(),
            name: "clip.png".to_string(),
            kind: "image".to_string(),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: Some(native_path.to_string_lossy().into_owned()),
            source_url: None,
            provenance: None,
            storage_mode: None,
            content_hash: None,
            size_bytes: None,
            source_review: None,
            proxy: None,
        }
    }

    /// A media clip that may name a project asset and/or store a native path.
    pub(crate) fn clip_with_asset(
        id: &str,
        asset_id: Option<&str>,
        src: &str,
        native_path: Option<&str>,
    ) -> (String, Clip) {
        let mut details = serde_json::Map::new();
        details.insert("src".to_string(), serde_json::Value::String(src.to_string()));
        if let Some(native_path) = native_path {
            details.insert(
                "nativePath".to_string(),
                serde_json::Value::String(native_path.to_string()),
            );
        }
        let mut value = serde_json::json!({
            "id": id,
            "type": "image",
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
        });
        value["details"] = serde_json::Value::Object(details);
        if let Some(asset_id) = asset_id {
            value["assetId"] = serde_json::Value::String(asset_id.to_string());
        }
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    pub(crate) struct Crc32(u32);
    impl Crc32 {
        fn new() -> Self {
            Crc32(0xFFFF_FFFF)
        }
        fn update(&mut self, data: &[u8]) {
            for &b in data {
                self.0 ^= b as u32;
                for _ in 0..8 {
                    let mask = (self.0 & 1).wrapping_neg();
                    self.0 = (self.0 >> 1) ^ (0xEDB8_8320 & mask);
                }
            }
        }
        fn finish(self) -> u32 {
            self.0 ^ 0xFFFF_FFFF
        }
    }
