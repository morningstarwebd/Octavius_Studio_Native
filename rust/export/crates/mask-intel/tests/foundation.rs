use std::sync::Arc;

use ner_mask_intel::*;

fn t(ms: i64) -> MediaTime {
    MediaTime::new(ms, 1, 1000).expect("valid time base")
}

fn frame_r8(w: u32, h: u32, ms: i64, alpha: Vec<u8>) -> MatteFrame {
    MatteFrame::from_r8(w, h, t(ms), alpha, 0.9).expect("valid frame")
}

fn solid(w: u32, h: u32, value: u8) -> Vec<u8> {
    vec![value; (w * h) as usize]
}

#[test]
fn combine_modes_match_donor_semantics() {
    // Verified against filmcraft `MaskMode::combine`.
    assert_eq!(CombineMode::Add.combine(0.5, 0.5), 0.75);
    assert_eq!(CombineMode::Subtract.combine(0.5, 0.5), 0.25);
    assert_eq!(CombineMode::Intersect.combine(0.5, 0.5), 0.25);
    assert_eq!(CombineMode::Lighten.combine(0.2, 0.7), 0.7);
    assert_eq!(CombineMode::Darken.combine(0.2, 0.7), 0.2);
    assert_eq!(CombineMode::Difference.combine(0.5, 0.5), 0.5);
    assert_eq!(CombineMode::None.combine(0.3, 1.0), 0.3);
}

#[test]
fn combine_start_values_are_frame_aware() {
    assert_eq!(CombineMode::Lighten.start(), 0.0);
    assert_eq!(CombineMode::Subtract.start(), 1.0);
    assert_eq!(CombineMode::Intersect.start(), 1.0);
    assert_eq!(CombineMode::Darken.start(), 1.0);
}

#[test]
fn legacy_union_alias_maps_to_lighten() {
    assert_eq!(CombineMode::from_wire("union"), Some(CombineMode::Lighten));
    assert_eq!(CombineMode::from_wire("MAX"), Some(CombineMode::Lighten));
    assert_eq!(
        CombineMode::from_wire("subtract"),
        Some(CombineMode::Subtract)
    );
    assert_eq!(CombineMode::from_wire("bogus"), None);
    // Wire index round-trip keeps GPU/CPU in agreement.
    for mode in CombineMode::ALL {
        assert_eq!(CombineMode::from_index(mode.index()), Some(mode));
    }
}

#[test]
fn combine_stack_empty_is_fully_visible() {
    let coverage = combine_stack(std::iter::empty(), |_| 0.0);
    assert_eq!(coverage, 1.0);
}

#[test]
fn combine_stack_folds_in_order() {
    // Intersect after subtract is order-sensitive; the fold must respect it.
    let modes = [CombineMode::Lighten, CombineMode::Subtract];
    let values = [0.8, 0.5];
    let mut i = 0;
    let out = combine_stack(modes, |_| {
        i += 1;
        values[i - 1]
    });
    assert!((out - 0.4).abs() < 1e-9);
}

#[test]
fn matte_r8_bilinear_sampling() {
    // 2x2: top row 0, 255; bottom row 255, 0.
    let f = frame_r8(2, 2, 0, vec![0, 255, 255, 0]);
    assert!((f.sample_norm(0.0, 0.0) - 0.0).abs() < 1e-6);
    assert!((f.sample_norm(1.0, 0.0) - 1.0).abs() < 1e-6);
    assert!((f.sample_norm(0.5, 0.5) - 0.5).abs() < 1e-6);
    assert!((f.mean_coverage() - 0.5).abs() < 1e-3);
}

#[test]
fn matte_samples_at_pixel_centers() {
    // 4x1 with distinct texels. A coordinate exactly at a pixel center must
    // land on that texel (canonical center convention), not between texels.
    let f = frame_r8(4, 1, 0, vec![0, 64, 128, 255]);
    assert!((f.sample_norm(0.125, 0.0) - 0.0).abs() < 1e-6);
    assert!((f.sample_norm(0.375, 0.0) - 64.0 / 255.0).abs() < 1e-6);
    assert!((f.sample_norm(0.625, 0.0) - 128.0 / 255.0).abs() < 1e-6);
    assert!((f.sample_norm(0.875, 0.0) - 1.0).abs() < 1e-6);
    // Midway between centers still interpolates linearly.
    assert!((f.sample_norm(0.25, 0.0) - 32.0 / 255.0).abs() < 1e-6);
    // Continuous pixel coordinates use the same convention.
    assert!((f.sample_px(1.0, 0.0) - 64.0 / 255.0).abs() < 1e-6);
    // Degenerate axes clamp instead of dividing by zero.
    let one = frame_r8(1, 1, 0, vec![200]);
    assert!((one.sample_norm(0.9, 0.9) - 200.0 / 255.0).abs() < 1e-6);
}

#[test]
fn matte_r16_half_float_reads_back() {
    // 0x3800 is exactly 0.5 in IEEE-754 binary16.
    let f = MatteFrame::new(
        1,
        1,
        t(0),
        MatteFormat::R16Float,
        0x3800u16.to_le_bytes().to_vec(),
        1.0,
    )
    .expect("valid r16 frame");
    assert!((f.sample_norm(0.0, 0.0) - 0.5).abs() < 1e-6);
}

#[test]
fn matte_rejects_wrong_byte_length() {
    let err = MatteFrame::from_r8(2, 2, t(0), vec![0; 3], 1.0);
    assert!(err.is_err());
}

#[test]
fn provider_resolves_exact_and_nearest_frame() {
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", frame_r8(2, 2, 1000, solid(2, 2, 255)));
    provider.insert("set-a", frame_r8(2, 2, 2000, solid(2, 2, 128)));

    let exact = provider
        .get_matte("set-a", t(1000))
        .expect("known set")
        .expect("frame");
    assert_eq!(exact.mean_coverage(), 1.0);

    // 1 µs off still resolves to the same frame.
    let near = provider
        .get_matte("set-a", MediaTime::new(1_000_001, 1, 1_000_000).unwrap())
        .expect("known set")
        .expect("nearest frame");
    assert_eq!(near.pts.micros(), 1_000_000);

    assert!(provider.get_matte("missing", t(0)).is_err());
}

#[test]
fn store_roundtrip_and_selective_invalidation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = MatteStore::open(dir.path());
    let mask = "mask_person_001";

    for ms in [0, 33, 66, 100] {
        store
            .write_frame(mask, &frame_r8(4, 4, ms, solid(4, 4, 200)))
            .expect("write");
    }
    store
        .write_manifest(&MaskManifest {
            mask_id: mask.into(),
            revision: 3,
            backend_id: "geometry".into(),
            format: MatteFormat::R8Unorm,
            frame_count: 4,
            min_confidence: 0.5,
            version: 0,
            fps: 0.0,
            total_frames: 0,
            analysis_width: 0,
            analysis_height: 0,
        })
        .expect("manifest");

    assert_eq!(
        store.list_frames(mask).expect("list"),
        vec![0, 33_000, 66_000, 100_000]
    );
    let read = store
        .read_frame(mask, 33_000)
        .expect("read")
        .expect("exists");
    assert!((read.mean_coverage() - 200.0 / 255.0).abs() < 1e-3);
    assert_eq!(
        store
            .read_manifest(mask)
            .expect("manifest")
            .unwrap()
            .revision,
        3
    );

    // A correction at 66 ms invalidates 66..end only.
    let removed = store.invalidate_from(mask, 66_000).expect("invalidate");
    assert_eq!(removed, 2);
    assert_eq!(store.list_frames(mask).expect("list"), vec![0, 33_000]);
}

#[test]
fn store_rejects_unsafe_ids() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = MatteStore::open(dir.path());
    let f = frame_r8(1, 1, 0, vec![0]);
    assert!(store.write_frame("../escape", &f).is_err());
    assert!(store.write_frame("a/b", &f).is_err());
}

#[test]
fn registry_shares_one_asset_and_guards_deletion() {
    let mut registry = MaskRegistry::new();
    let asset = MaskAsset::new(
        "mask_1",
        "clip_1",
        "Person 01",
        MaskSource::Geometry {
            kind: GeometryKind::Oval,
            path: None,
        },
        t(0),
    );
    registry.register(asset).expect("register");
    registry.bind("mask_1", "effect_blur").expect("bind blur");
    registry.bind("mask_1", "effect_glow").expect("bind glow");
    registry.bind("mask_1", "effect_glow").expect("idempotent");

    assert_eq!(registry.consumer_count("mask_1"), 2);
    assert_eq!(registry.bindings_for_effect("effect_glow"), vec!["mask_1"]);

    // Editing bumps revision so every consumer sees the change.
    let revision = registry
        .mutate("mask_1", |a| a.refinement.feather = 2.0)
        .expect("mutate");
    assert_eq!(revision, 1);

    assert!(registry.remove("mask_1").is_err());
    registry.unbind("mask_1", "effect_glow");
    registry.unbind("mask_1", "effect_blur");
    registry.remove("mask_1").expect("unbound removal");
}

#[test]
fn cache_key_changes_with_revision_and_invalidates_by_range() {
    let k1 = cache_key("m", 1, "geometry", "f=0", 1920, 1080);
    let k2 = cache_key("m", 2, "geometry", "f=0", 1920, 1080);
    assert_ne!(k1, k2);

    let mut cache = MatteCache::new();
    for ms in [0, 33, 66, 100] {
        let f = Arc::new(frame_r8(2, 2, ms, solid(2, 2, 255)));
        cache.put("m", k1.clone(), f);
    }
    assert!(cache.get("m", 33_000, &k1).is_some());
    assert!(cache.get("m", 33_000, &k2).is_none());

    let removed = cache.invalidate_range("m", 33_000, 66_000);
    assert_eq!(removed, 2);
    assert!(cache.get("m", 33_000, &k1).is_none());
    assert!(cache.get("m", 0, &k1).is_some());
}

#[test]
fn asset_correction_bumps_revision_and_covers_range() {
    let mut asset = MaskAsset::new(
        "m",
        "c",
        "Hair",
        MaskSource::Segmentation(SegmentationSource {
            backend_id: "onnx:test:1".into(),
            prompts: vec![SelectionPrompt::Point {
                position: [0.5, 0.5],
                polarity: PromptPolarity::Positive,
            }],
            reference: t(0),
        }),
        t(0),
    );
    asset.start = Some(t(0));
    asset.end = Some(t(1000));
    assert!(asset.covers(500_000));
    assert!(!asset.covers(1_500_000));
    assert!(asset.source.requires_inference());

    let revision = asset.push_correction(CorrectionEvent {
        pts: t(250),
        kind: CorrectionKind::Prompt,
        prompts: vec![],
        propagate: true,
    });
    assert_eq!(revision, 1);
}

#[test]
fn model_manifest_and_pack_manager_offline_verification() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mgr = ModelPackManager::new(tmp.path());

    // 1. Initial scan: weights missing
    let reports = mgr.scan_all();
    assert_eq!(reports.len(), 3);
    for r in &reports {
        assert_eq!(r.state, ModelInstallState::MissingWeights);
        assert!(r.manifest.commercial_use_allowed);
    }

    // 2. Write a simulated checkpoint file and test checksum verification
    let test_file = tmp.path().join("test_model.onnx");
    std::fs::write(&test_file, b"test onnx weights binary payload").unwrap();
    let expected_hash = compute_file_sha256(&test_file).unwrap();

    let mut custom_manifest = ModelManifest::efficient_sam_ti();
    custom_manifest.file_name = "test_model.onnx".into();
    custom_manifest.sha256_checksum = expected_hash;

    let report_ready = mgr.check_model(&custom_manifest);
    assert_eq!(report_ready.state, ModelInstallState::Ready);

    // 3. Corrupt checkpoint: verify mismatch detection
    custom_manifest.sha256_checksum = "0000000000000000000000000000000000000000000000000000000000000000".into();
    let report_corrupt = mgr.check_model(&custom_manifest);
    assert!(matches!(report_corrupt.state, ModelInstallState::ChecksumMismatch { .. }));
}

#[test]
fn native_prompt_segmentation_positive_and_negative_points() {
    let engine = NativePromptSegmentationEngine::default();
    assert_eq!(engine.backend_id(), "efficientsam-ti-v1");

    let w = 64u32;
    let h = 64u32;
    let image_rgba = vec![128u8; (w * h * 4) as usize];

    // Positive point at center (0.5, 0.5)
    let req = SegmentationRequest {
        image_rgba: &image_rgba,
        width: w,
        height: h,
        prompts: &[
            SelectionPrompt::Point {
                position: [0.5, 0.5],
                polarity: PromptPolarity::Positive,
            },
        ],
        reference_time: t(0),
    };

    let res = engine.segment_frame(&req).expect("segmentation succeeds");
    assert!(res.confidence > 0.50);
    // Center pixel must be active foreground
    let center_idx = (32 * 64 + 32) as usize;
    assert!(res.matte.data[center_idx] > 200, "center pixel should have high coverage");

    // Add negative point near center to verify suppression
    let req_with_neg = SegmentationRequest {
        image_rgba: &image_rgba,
        width: w,
        height: h,
        prompts: &[
            SelectionPrompt::Point {
                position: [0.5, 0.5],
                polarity: PromptPolarity::Positive,
            },
            SelectionPrompt::Point {
                position: [0.52, 0.52],
                polarity: PromptPolarity::Negative,
            },
        ],
        reference_time: t(0),
    };

    let res_neg = engine.segment_frame(&req_with_neg).expect("segmentation with negative succeeds");
    let suppressed_idx = (33 * 64 + 33) as usize;
    assert!(res_neg.matte.data[suppressed_idx] < res.matte.data[suppressed_idx], "negative point must suppress local alpha");
}

#[test]
fn native_temporal_propagation_and_tracking_states() {
    let engine = NativePromptSegmentationEngine::default();
    let w = 32u32;
    let h = 32u32;
    let curr_image = vec![128u8; (w * h * 4) as usize];

    // Create a 10x10 square in reference matte
    let mut ref_data = vec![0u8; (w * h) as usize];
    for y in 10..20 {
        for x in 10..20 {
            ref_data[y * 32 + x] = 255;
        }
    }
    let ref_matte = MatteFrame {
        width: w,
        height: h,
        pts: t(0),
        format: MatteFormat::R8Unorm,
        data: ref_data.clone(),
        confidence: 0.95,
    };

    // Propagate to next frame: normal tracking
    let (next_matte, report) = engine.propagate_track(&ref_matte, &curr_image, w, h, t(33)).expect("propagate succeeds");
    assert_eq!(report.state, TrackingState::Tracking);
    assert!(report.confidence >= 0.85);
    assert_eq!(next_matte.data.len(), (w * h) as usize);

    // Empty matte leads to honest Lost state
    let empty_matte = MatteFrame {
        width: w,
        height: h,
        pts: t(0),
        format: MatteFormat::R8Unorm,
        data: vec![0u8; (w * h) as usize],
        confidence: 0.0,
    };
    let (_, lost_report) = engine.propagate_track(&empty_matte, &curr_image, w, h, t(33)).expect("empty matte handled");
    assert_eq!(lost_report.state, TrackingState::Lost);
}
