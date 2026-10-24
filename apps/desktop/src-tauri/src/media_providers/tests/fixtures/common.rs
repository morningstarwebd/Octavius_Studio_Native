use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use octavius_core::model::{
    Clip, ClipType, MediaAsset, Project, Transition, TransitionAlignment, TransitionEasing,
    TransitionHandles, TransitionPlacement,
};
use crate::media_providers::*;
use super::projects::*;

    /// The committed H.264/AAC fixture the parity harness also uses: 2.0s,
    /// 320x240, 30fps, 60 frames, with a moving mid-grey pattern (mean luma
    /// ~125, and ~11% of pixels change between 100ms and 1500ms). Chosen because
    /// it is *decodable* and *distinguishable from black* — a black or static
    /// fixture could not tell "the provider reached the renderer" from "nothing
    /// was rendered", which is exactly the bug these tests pin.
    pub(crate) const FIXTURE_W: u32 = 320;
    pub(crate) const FIXTURE_H: u32 = 240;
    pub(crate) const FIXTURE_MS: f64 = 2000.0;
    pub(crate) const FIXTURE_FPS: f64 = 30.0;
    /// The name the project references. The cache's assets dir is the fixture's
    /// own directory, so the `src` is just the file name — the same shape a
    /// native import produces.
    pub(crate) const VIDEO_SRC: &str = "clip.mp4";


    /// The fixture, resolved from this crate's manifest dir so the test does not
    /// depend on the process CWD.
    pub(crate) fn video_fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../verify/parity/media/clip.mp4")
    }

    /// ffmpeg is a HARD precondition for verifying the native preview's video
    /// path, and this fails loudly rather than skipping.
    ///
    /// A silent skip would be the worst outcome: on a machine without ffmpeg the
    /// native video preview cannot work at all (`VideoProvider::open_blocking`
    /// fails, the cache records a failure, the clip renders transparent), so a
    /// "pass" here would record a false green for a path that was never
    /// exercised — the exact failure mode this project has already been bitten
    /// by.
    ///
    /// Takes the resolution RESULT rather than calling the resolver itself so the
    /// failure branch is reachable from a test. It cannot be reached by clearing
    /// `PATH`: `resolve_tool` also searches `C:\ffmpeg\<version>\bin` (it recurses
    /// one level into each well-known root) and the WinGet / Chocolatey / Scoop
    /// shim directories, so a machine that has ffmpeg installed cannot hide it
    /// from the resolver. An untestable guard is indistinguishable from no guard,
    /// hence the injection.
    pub(crate) fn assert_ffmpeg_present(found: Option<String>) {
        if found.is_none() {
            panic!(
                "ffmpeg is required to verify the native preview's VIDEO path. \
                 Install ffmpeg on PATH, or point OCTAVIUS_FFMPEG at the binary. \
                 This test deliberately FAILS instead of skipping, so that a machine \
                 without ffmpeg cannot report a green native video preview."
            );
        }
    }

    /// The precondition, as the video tests use it.
    pub(crate) fn require_ffmpeg() {
        assert_ffmpeg_present(ner_decoder::find_ffmpeg().ok());
    }

    /// Open the fixture through the cache, asserting it really opened. Returns
    /// the providers plus the project, so each test can render from them.
    pub(crate) fn open_fixture() -> (Project, HashMap<String, Provider>) {
        require_ffmpeg();
        let fixture = video_fixture();
        assert!(
            fixture.is_file(),
            "video fixture missing: {} — it is committed at verify/parity/media/clip.mp4",
            fixture.display()
        );

        let dir = fixture
            .parent()
            .expect("fixture has a parent dir")
            .to_path_buf();
        let project = media_project_with_src(VIDEO_SRC, "video", FIXTURE_W, FIXTURE_H);
        let cache = MediaProviderCache::new(dir);
        let providers = cache.snapshot(&project);

        let key = ner_evaluation::provider_key_for(VIDEO_SRC, "c1");
        assert!(
            providers.contains_key(&key),
            "the video's provider_key must resolve; recorded failure: {:?}",
            cache.failure_reason(VIDEO_SRC)
        );
        assert_eq!(cache.failed_count(), 0);

    (project, providers)
    }

    /// An empty disposable assets dir for scope-switch tests.
    pub(crate) fn temp_dir_b_for_scope_test() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "octavius-scope-test-empty-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create scope dir");
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Replicate Tauri's `convertFileSrc`, i.e. JS `encodeURIComponent` on the
    /// whole path: alphanumerics and `-_.!~*'()` survive, everything else
    /// becomes `%XX` of its UTF-8 byte. This is byte-for-byte what
    /// `nativeFileUrl` (`native-asset-url.ts`) writes into `details.src` on a
    /// native import, so the string built here is the real one.
    pub(crate) fn tauri_asset_url(path: &Path) -> String {
        let encoded: String = path
            .to_string_lossy()
            .bytes()
            .map(|b| {
                let c = b as char;
                if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
                    c.to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        format!("http://asset.localhost/{encoded}")
    }

    /// A clip fixture with an optional `src`. `clip_type` is the kebab-case
    /// serde tag (`"video"`, `"image"`, `"audio"`, …).
    pub(crate) fn clip_with_src(id: &str, clip_type: &str, src: Option<&str>) -> (String, Clip) {
        let mut value = serde_json::json!({
            "id": id,
            "type": clip_type,
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
        });
        if let Some(src) = src {
            value["details"] = serde_json::json!({ "src": src });
        }
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    pub(crate) fn project_with(clips: Vec<(String, Clip)>) -> Project {
        let mut p = octavius_core::model::create_empty_project("providers");
        p.clips = clips.into_iter().collect();
        p
    }

    /// A media clip fixture with an explicit `display` window.
    pub(crate) fn clip_at(id: &str, clip_type: &str, src: &str, from: f64, to: f64) -> (String, Clip) {
        let value = serde_json::json!({
            "id": id,
            "type": clip_type,
            "trackId": "t1",
            "display": { "from": from, "to": to },
            "trim": { "from": 0.0, "to": to - from },
            "details": { "src": src },
        });
        (
            id.to_string(),
            serde_json::from_value(value).expect("clip fixture"),
        )
    }

    pub(crate) fn transition(outgoing: &str, incoming: &str) -> Transition {
        Transition {
            id: "t1".to_string(),
            kind: "additive-dissolve".to_string(),
            outgoing_clip_id: outgoing.to_string(),
            incoming_clip_id: Some(incoming.to_string()),
            placement: TransitionPlacement::Between,
            duration_ms: 500.0,
            alignment: TransitionAlignment::Center,
            easing: TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: TransitionHandles {
                left_available_ms: 500.0,
                right_available_ms: 500.0,
                warning: false,
            },
        }
    }