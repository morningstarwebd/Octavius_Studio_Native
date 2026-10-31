use ner_mask_intel::*;

fn t(ms: i64) -> MediaTime {
    MediaTime::new(ms, 1, 1000).expect("valid time base")
}

#[test]
fn native_prompt_segmentation_positive_and_negative_points() {
    let engine = NativePromptSegmentationEngine::default();
    assert!(engine.backend_id().contains("sam2") || engine.backend_id().contains("sam"));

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
