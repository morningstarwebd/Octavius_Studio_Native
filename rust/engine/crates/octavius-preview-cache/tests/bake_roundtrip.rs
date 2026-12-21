//! R0-B2 disk-bake integration: the real producer and consumer halves of the
//! persistent preview artifact cache.
//!
//! Producer: `project_chunk` -> `expected_segment_key` -> real ffmpeg segment
//! -> ffprobe validation -> manifest -> `PreviewArtifactStore::commit`.
//! Consumer: `PreviewArtifactStore::lookup` -> `artifact_path` ->
//! `SegmentSequentialReader` decode.
//!
//! It is skipped (with a message) when ffmpeg/ffprobe are not on PATH. The
//! bake worker thread and the reader worker loop are not started; every
//! component below is the one they use.

use octavius_preview_cache::deps::{project_chunk, AssetIdentityIndex, TemporalFootprint};
use octavius_preview_cache::manifest::{PersistedArtifactStatus, PreviewSegmentManifest};
use octavius_preview_cache::store::{now_unix_ms, sha256_of_file};
use octavius_preview_cache::{
    build_profile, expected_segment_key, probe_segment, time::FrameRange, CachePolicy,
    PreviewArtifactStore, PreviewCodecPolicy, PreviewQualityTier, PreviewSegmentEncoder,
    SegmentSequentialReader, RENDERER_BUILD_ID,
};
use std::path::PathBuf;

const WIDTH: u32 = 64;
const HEIGHT: u32 = 36;
const FRAMES: i64 = 30;
const FPS: f64 = 30.0;

fn tool(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for candidate in [dir.join(format!("{name}.exe")), dir.join(name)] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn state() -> ner_snapshot::ProjectState {
    ner_snapshot::ProjectState {
        width: WIDTH,
        height: HEIGHT,
        fps: FPS,
        total_frames: 300,
        duration_ms: 10_000.0,
        background: ner_protocol::snapshot::Background::default(),
        global_grading: ner_protocol::snapshot::GlobalGrading::default(),
        tracks: vec![ner_snapshot::Track {
            id: "track-1".into(),
            track_type: "video".into(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec!["clip-1".into()],
            solo: false,
            effects: vec![],
        }],
        clips: vec![ner_snapshot::Clip {
            id: "clip-1".into(),
            name: "Clip 1".into(),
            clip_type: ner_snapshot::ClipType::Video,
            track_id: "track-1".into(),
            display: ner_protocol::snapshot::TimeRange { from: 0.0, to: 1000.0 },
            trim: ner_protocol::snapshot::TimeRange { from: 0.0, to: 1000.0 },
            transform: ner_protocol::snapshot::Transform::default(),
            details: std::collections::HashMap::new(),
            effects: Vec::new(),
            keyframe_ids: Vec::new(),
            source_fps: Some(FPS),
            source_duration: Some(1000.0),
            is_merged: false,
            merged_clip_data: Vec::new(),
            colormatte_color: None,
        }],
        transitions: Vec::new(),
        keyframe_tracks: std::collections::HashMap::new(),
        fonts: Vec::new(),
    }
}

fn frame_bytes(index: usize) -> Vec<u8> {
    let mut data = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let i = ((y * WIDTH + x) * 4) as usize;
            data[i] = ((x * 4) % 256) as u8;
            data[i + 1] = ((y * 7 + index as u32) % 256) as u8;
            data[i + 2] = 128;
            data[i + 3] = 255;
        }
    }
    data
}

fn key_for(
    state: &ner_snapshot::ProjectState,
    profile: &octavius_preview_cache::PreviewRenderProfile,
) -> octavius_preview_cache::PreviewSegmentKey {
    let projection = project_chunk(
        state,
        FrameRange::new(0, FRAMES),
        FPS,
        AssetIdentityIndex::empty(),
        TemporalFootprint::frame_local(),
    )
    .expect("projection");
    expected_segment_key("seq-1", &projection, profile, RENDERER_BUILD_ID).expect("key")
}

#[test]
fn disk_bake_producer_to_consumer_roundtrip() {
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        eprintln!("SKIP disk_bake_producer_to_consumer_roundtrip: ffmpeg/ffprobe not on PATH");
        return;
    };
    let codec = PreviewCodecPolicy::default();
    let profile = build_profile(
        PreviewQualityTier::Full,
        (WIDTH, HEIGHT),
        FPS,
        &codec,
        1280,
        RENDERER_BUILD_ID,
    )
    .expect("profile");
    let state = state();
    let key = key_for(&state, &profile);

    let root = std::env::temp_dir().join(format!(
        "octavius-bake-roundtrip-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&root).expect("temp root");
    let store =
        PreviewArtifactStore::open(root.join("cache"), CachePolicy::default()).expect("store");

    // ---- Producer: encode, validate, commit ----
    let temp = root.join("segment.mp4");
    let mut encoder =
        PreviewSegmentEncoder::open(&ffmpeg, &temp, WIDTH, HEIGHT, profile.fps, &codec)
            .expect("encoder");
    for i in 0..FRAMES as usize {
        encoder.write_frame(&frame_bytes(i)).expect("write frame");
    }
    let encoded = encoder.finish().expect("finish");
    let probe = probe_segment(&ffprobe, &encoded).expect("probe");
    probe
        .validate(WIDTH, HEIGHT, FRAMES as u64, codec.expected_pix_fmt())
        .expect("validate");
    let manifest = PreviewSegmentManifest {
        key: key.clone(),
        artifact_relative_path: String::new(),
        codec_id: codec.codec_id().into(),
        width: WIDTH,
        height: HEIGHT,
        fps: profile.fps,
        chunk_start_frame: 0,
        chunk_end_frame_exclusive: FRAMES,
        expected_frame_count: FRAMES as u64,
        encoded_frame_count: FRAMES as u64,
        byte_length: std::fs::metadata(&encoded).map(|m| m.len()).unwrap_or(0),
        content_sha256: sha256_of_file(&encoded).expect("content hash"),
        renderer_build_id: RENDERER_BUILD_ID.into(),
        evaluated_scene_digest: key.dependency_hash.clone(),
        committed_at_unix_ms: now_unix_ms(),
        status: PersistedArtifactStatus::Ready,
    };
    let published = store.commit(&encoded, manifest, key.clone()).expect("commit");

    // ---- Consumer: unchanged inputs hit, and the artifact really decodes ----
    let hit = store.lookup(&key).expect("unchanged inputs must hit");
    assert_eq!(hit.encoded_frame_count, FRAMES as u64);
    let artifact = store.artifact_path(&published);
    assert!(artifact.is_file(), "committed artifact must exist on disk");
    let mut reader =
        SegmentSequentialReader::open(&ffmpeg, &artifact, WIDTH, HEIGHT, &codec).expect("reader");
    let first = reader.frame_at(0).expect("decode frame 0");
    assert_eq!((first.width, first.height), (WIDTH, HEIGHT));
    assert!(
        first.rgba.chunks_exact(4).any(|p| p[0] > 0 || p[1] > 0),
        "decoded frame must contain the rendered content"
    );
    let last = reader.frame_at(FRAMES as u64 - 1).expect("decode last frame");
    assert_eq!(last.rgba.len(), (WIDTH * HEIGHT * 4) as usize);
    reader.close();

    // ---- Dependency change: miss ----
    let mut renamed = state.clone();
    renamed.clips[0].name = "Renamed".into();
    let renamed_key = key_for(&renamed, &profile);
    assert_ne!(key.dependency_hash, renamed_key.dependency_hash);
    assert!(store.lookup(&renamed_key).is_none(), "a renamed clip must miss");

    // ---- Profile change: miss ----
    let quality = profile
        .clone()
        .with_rendering_profile(ner_protocol::rendering_profile::RenderingProfile::Rgba16FloatQuality);
    let quality_key = key_for(&state, &quality);
    assert_ne!(key.profile_hash, quality_key.profile_hash);
    assert!(store.lookup(&quality_key).is_none(), "a profile change must miss");

    // ---- Old schema artifact: cannot be reused ----
    let mut old_schema = key.clone();
    old_schema.schema_version = octavius_preview_cache::PREVIEW_CACHE_SCHEMA_VERSION - 1;
    assert!(store.lookup(&old_schema).is_none(), "old schema must not be reused");

    // ---- Same snapshot, same key: producer and consumer agree ----
    assert_eq!(key, key_for(&state, &profile));

    let _ = std::fs::remove_dir_all(&root);
}
