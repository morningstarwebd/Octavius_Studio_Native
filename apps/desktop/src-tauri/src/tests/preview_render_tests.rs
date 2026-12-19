//! Bake-profile + consumption-gate unit tests.
//!
//! Only the PURE decision functions are testable without a live Tauri
//! `AppHandle` (the bake service's worker threads need a real app). These
//! pin the CONSUMPTION RULE the pipeline hangs on: the reader and the still
//! path serve a cached frame only when its pixels are exactly the preview
//! config's size, so the bake must derive its size from that config —
//! never from a clamp that the monitor cannot match.

use crate::models::PreviewConfig;
use crate::preview_render::service::monitor_bake_size;
use octavius_preview_cache::codec::PreviewCodecPolicy;

fn proxy() -> PreviewCodecPolicy {
    PreviewCodecPolicy::ProxyH264 { crf: 18 }
}

#[test]
fn an_active_codec_legal_monitor_owns_the_bake_size() {
    let cfg = PreviewConfig {
        enabled: true,
        width: 1920,
        height: 1080,
        rendering_profile: ner_protocol::rendering_profile::RenderingProfile::Rgba8Fast,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), Some((1920, 1080)));
}

#[test]
fn a_disabled_monitor_falls_back_to_the_canvas_tiers() {
    let cfg = PreviewConfig {
        enabled: false,
        width: 1920,
        height: 1080,
        rendering_profile: ner_protocol::rendering_profile::RenderingProfile::Rgba8Fast,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), None);
}

#[test]
fn an_odd_monitor_size_cannot_be_keyed_exactly_so_it_falls_back() {
    // yuv420p requires even dims: 1365 would constrain to 1364, and an
    // artifact at 1364 could then never pass the exact-size gates (the
    // config still asks for 1365). Refuse rather than bake an unusable
    // proxy.
    let cfg = PreviewConfig {
        enabled: true,
        width: 1365,
        height: 768,
        rendering_profile: ner_protocol::rendering_profile::RenderingProfile::Rgba8Fast,
    };
    assert_eq!(monitor_bake_size(cfg, &proxy()), None);
}

#[test]
fn intersecting_chunks_align_with_canonical_sequence_grid() {
    use octavius_preview_cache::time::{plan_chunks, FrameRange};

    let total_frames = 180;
    let chunk_frames = 60;
    let canonical_chunks = plan_chunks(FrameRange::new(0, total_frames), chunk_frames).unwrap();
    assert_eq!(
        canonical_chunks,
        vec![
            FrameRange::new(0, 60),
            FrameRange::new(60, 120),
            FrameRange::new(120, 180),
        ]
    );

    // Range A: In=15, Out=45 (within chunk 0).
    let range_a = FrameRange::new(15, 45);
    let chunks_a: Vec<FrameRange> = canonical_chunks
        .iter()
        .copied()
        .filter(|c| c.intersects(&range_a))
        .collect();
    assert_eq!(chunks_a, vec![FrameRange::new(0, 60)]);

    // Range B: In=75, Out=150 (spans chunk 1 and 2).
    let range_b = FrameRange::new(75, 150);
    let chunks_b: Vec<FrameRange> = canonical_chunks
        .iter()
        .copied()
        .filter(|c| c.intersects(&range_b))
        .collect();
    assert_eq!(
        chunks_b,
        vec![FrameRange::new(60, 120), FrameRange::new(120, 180)]
    );

    // Both ranges use the exact canonical chunks: range A does not invalidate or replace range B.
    assert!(canonical_chunks.contains(&chunks_a[0]));
    assert!(canonical_chunks.contains(&chunks_b[0]));
    assert!(canonical_chunks.contains(&chunks_b[1]));
}

#[test]
fn range_conversion_and_chunk_selection_cover_edge_cases() {
    use octavius_preview_cache::time::{
        plan_chunks, range_end_frame, range_start_frame, time_of_frame, FrameRange,
    };

    let fps = 30.0;
    let total_frames = 150;
    let canonical_chunks = plan_chunks(FrameRange::new(0, total_frames), 60).unwrap();
    // [0..60, 60..120, 120..150]

    // 1. Non-aligned marks: 1010ms (frame 30) to 2500ms (frame 75).
    let s1 = range_start_frame(1010.0, fps);
    let e1 = range_end_frame(2500.0, fps);
    assert_eq!(s1, 30);
    assert_eq!(e1, 76); // inclusive of frame 75 -> 76 exclusive
    let r1 = FrameRange::new(s1, e1);
    let chunks1: Vec<FrameRange> = canonical_chunks.iter().copied().filter(|c| c.intersects(&r1)).collect();
    assert_eq!(chunks1, vec![FrameRange::new(0, 60), FrameRange::new(60, 120)]);

    // 2. Marks exactly on chunk boundary: frame 0 to frame 59.
    let s2 = range_start_frame(time_of_frame(0, fps), fps);
    let e2 = range_end_frame(time_of_frame(59, fps), fps);
    assert_eq!(s2, 0);
    assert_eq!(e2, 60);
    let r2 = FrameRange::new(s2, e2);
    let chunks2: Vec<FrameRange> = canonical_chunks.iter().copied().filter(|c| c.intersects(&r2)).collect();
    assert_eq!(chunks2, vec![FrameRange::new(0, 60)]);

    // 3. Short range (single frame at 0ms).
    let s3 = range_start_frame(time_of_frame(0, fps), fps);
    let e3 = range_end_frame(time_of_frame(0, fps), fps);
    assert_eq!(s3, 0);
    assert_eq!(e3, 1);
    let r3 = FrameRange::new(s3, e3);
    let chunks3: Vec<FrameRange> = canonical_chunks.iter().copied().filter(|c| c.intersects(&r3)).collect();
    assert_eq!(chunks3, vec![FrameRange::new(0, 60)]);

    // 4. Range near end of sequence: frame 145 to total_frames (150).
    let s4 = range_start_frame(time_of_frame(145, fps), fps).clamp(0, total_frames);
    let e4 = range_end_frame(time_of_frame(149, fps), fps).clamp(0, total_frames);
    assert_eq!(s4, 145);
    assert_eq!(e4, 150);
    let r4 = FrameRange::new(s4, e4);
    let chunks4: Vec<FrameRange> = canonical_chunks.iter().copied().filter(|c| c.intersects(&r4)).collect();
    assert_eq!(chunks4, vec![FrameRange::new(120, 150)]);
}
