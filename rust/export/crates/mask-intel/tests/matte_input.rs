use ner_mask_intel::{
    InMemoryMatteProvider, MaskError, MatteAlpha, MatteFormat, MatteFrame, MatteInput,
    MatteRefine, MissingMattePolicy,
};

fn input() -> MatteInput {
    MatteInput::at_ms("asset-1", "set-a", 100.0, 2, 1, MatteFormat::R8Unorm)
}

fn provider_with_input(input: &MatteInput) -> InMemoryMatteProvider {
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        input.set_id.clone(),
        MatteFrame::from_r8(2, 1, input.pts, vec![0, 255], 1.0).unwrap(),
    );
    provider
}

#[test]
fn resolves_and_samples_exact_frame() {
    let input = input();
    let provider = provider_with_input(&input);
    let resolved = input.resolve(Some(&provider), MatteRefine::default()).unwrap();
    assert!((input.sample(&resolved, 0.0, 0.0) - 0.0).abs() < 1e-6);
    assert!((input.sample(&resolved, 1.0, 0.0) - 1.0).abs() < 1e-6);
    assert!((input.sample(&resolved, 0.5, 0.0) - 0.5).abs() < 1e-3);
}

#[test]
fn lookup_is_timestamp_exact() {
    let input = input();
    let provider = provider_with_input(&input);
    let other = MatteInput {
        pts: ner_mask_intel::MediaTime::new(250_000, 1, 1_000_000).unwrap(),
        ..input.clone()
    };
    assert!(other.resolve(Some(&provider), MatteRefine::default()).is_err());
}

#[test]
fn resolution_mismatch_is_an_error_not_a_rescale() {
    let input = input();
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        input.set_id.clone(),
        MatteFrame::from_r8(4, 1, input.pts, vec![255; 4], 1.0).unwrap(),
    );
    assert!(matches!(
        input.resolve(Some(&provider), MatteRefine::default()),
        Err(MaskError::InvalidMatte(_))
    ));
}

#[test]
fn format_mismatch_is_an_error() {
    let input = input();
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        input.set_id.clone(),
        MatteFrame::new(
            2,
            1,
            input.pts,
            MatteFormat::R16Float,
            vec![0, 0, 0, 0x3c],
            1.0,
        )
        .unwrap(),
    );
    assert!(matches!(
        input.resolve(Some(&provider), MatteRefine::default()),
        Err(MaskError::InvalidMatte(_))
    ));
}

#[test]
fn missing_frame_policies_are_explicit() {
    let mut input = input();
    let provider = InMemoryMatteProvider::new();
    assert!(matches!(
        input.resolve(Some(&provider), MatteRefine::default()),
        Err(MaskError::MissingMatte { .. })
    ));

    input.missing = MissingMattePolicy::Transparent;
    let resolved = input.resolve(Some(&provider), MatteRefine::default()).unwrap();
    assert_eq!(input.sample(&resolved, 0.5, 0.5), 0.0);

    input.missing = MissingMattePolicy::Opaque;
    let resolved = input.resolve(Some(&provider), MatteRefine::default()).unwrap();
    assert_eq!(input.sample(&resolved, 0.5, 0.5), 1.0);
}

#[test]
fn alpha_interpretation_is_applied_before_mask_semantics() {
    let mut input = input();
    let provider = provider_with_input(&input);
    input.alpha = MatteAlpha::Inverted;
    let resolved = input.resolve(Some(&provider), MatteRefine::default()).unwrap();
    assert!((input.sample(&resolved, 0.0, 0.0) - 1.0).abs() < 1e-6);
    assert!((input.sample(&resolved, 1.0, 0.0) - 0.0).abs() < 1e-6);
}

#[test]
fn absent_provider_is_missing_not_an_identity_mask() {
    let input = input();
    assert!(matches!(
        input.resolve(None, MatteRefine::default()),
        Err(MaskError::MissingMatte { .. })
    ));
}
