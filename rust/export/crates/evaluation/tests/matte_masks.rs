//! Matte masks through the single evaluation mask pipeline.
//!
//! These tests cover parsing (additive wire fields), resolution policy, alpha
//! interpretation, combine semantics and the geometry-preservation guarantee.

use ner_evaluation::clip_eval::{parse_mask_bag, parse_mask_bag_timed, MaskTimes};
use ner_evaluation::{Mask, MaskShape, ResolvedMaskStack};
use ner_mask_intel::{
    CombineMode, InMemoryMatteProvider, MaskError, MatteFormat, MatteFrame, MediaTime,
};
use serde_json::json;

fn at_ms(ms: i64) -> MediaTime {
    MediaTime::new(ms * 1000, 1, 1_000_000).unwrap()
}

/// 2x1 matte: left texel full coverage, right texel empty.
fn split_frame(ms: i64) -> MatteFrame {
    MatteFrame::from_r8(2, 1, at_ms(ms), vec![255, 0], 1.0).unwrap()
}

fn matte_bag(extra: serde_json::Value) -> serde_json::Value {
    let mut matte = json!({
        "id": "m1",
        "type": "matte",
        "matteSetId": "set-a",
        "matteAssetId": "asset-a",
        "mattePtsUs": 250_000,
        "matteWidth": 2,
        "matteHeight": 1,
        "matteFormat": "r8",
    });
    if let (Some(base), Some(extra)) = (matte.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
    json!({ "masks": [matte] })
}

#[test]
fn geometry_masks_without_matte_fields_are_unchanged() {
    let bag = json!({ "masks": [{
        "id": "g1",
        "type": "rectangle",
        "x": 0.25,
        "width": 0.5,
        "height": 1.0,
        "combine": "subtract",
    }]});
    let masks = parse_mask_bag(Some(&bag), None, 0.0);
    assert_eq!(masks.len(), 1);
    assert!(masks[0].matte.is_none());
    assert_eq!(masks[0].combine, CombineMode::Subtract);
    assert_eq!(masks[0].mask_type, MaskShape::Rectangle);
}

#[test]
fn matte_descriptor_is_parsed_additively() {
    let bag = matte_bag(json!({
        "matteAlpha": "inverted",
        "missingMatte": "transparent",
        "opacity": 0.5,
        "combine": "subtract",
    }));
    let masks = parse_mask_bag(Some(&bag), None, 0.0);
    assert_eq!(masks.len(), 1);
    let input = masks[0].matte.as_ref().expect("matte parsed");
    assert_eq!(input.asset_id, "asset-a");
    assert_eq!(input.set_id, "set-a");
    assert_eq!(input.pts.micros(), 250_000);
    assert_eq!((input.width, input.height), (2, 1));
    assert_eq!(input.format, MatteFormat::R8Unorm);
    assert_eq!(masks[0].opacity, 0.5);
    assert_eq!(masks[0].combine, CombineMode::Subtract);
    // The mask type stays a placeholder; geometry is never sampled.
    assert_eq!(masks[0].mask_type, MaskShape::Rectangle);
}

#[test]
fn matte_timestamp_defaults_to_evaluation_time() {
    let bag = json!({ "masks": [{
        "type": "matte",
        "matteSetId": "set-a",
        "matteWidth": 2,
        "matteHeight": 1,
    }]});
    let masks = parse_mask_bag(Some(&bag), None, 500.0);
    assert_eq!(masks[0].matte.as_ref().unwrap().pts.micros(), 500_000);
}

#[test]
fn matte_time_domain_selects_the_clock() {
    let bag = |domain: &str| {
        json!({ "masks": [{
            "type": "matte",
            "matteSetId": "set-a",
            "matteTimeDomain": domain,
            "matteWidth": 2,
            "matteHeight": 1,
        }]})
    };
    let times = MaskTimes {
        clip_ms: 500.0,
        source_ms: 3000.0,
        timeline_ms: 4500.0,
    };
    let pts = |domain: &str| {
        parse_mask_bag_timed(Some(&bag(domain)), None, times)[0]
            .matte
            .as_ref()
            .unwrap()
            .pts
            .micros()
    };
    assert_eq!(pts("clip"), 500_000);
    assert_eq!(pts("source"), 3_000_000);
    assert_eq!(pts("timeline"), 4_500_000);
    // Unknown domains keep the legacy clip-local default.
    assert_eq!(pts("nonsense"), 500_000);
}

#[test]
fn pinned_matte_pts_overrides_the_selected_domain() {
    let bag = json!({ "masks": [{
        "type": "matte",
        "matteSetId": "set-a",
        "matteTimeDomain": "timeline",
        "mattePtsUs": 250_000,
        "matteWidth": 2,
        "matteHeight": 1,
    }]});
    let times = MaskTimes {
        clip_ms: 500.0,
        source_ms: 3000.0,
        timeline_ms: 4500.0,
    };
    let masks = parse_mask_bag_timed(Some(&bag), None, times);
    assert_eq!(
        masks[0].matte.as_ref().unwrap().pts.micros(),
        250_000,
        "an explicit pinned timestamp always wins"
    );
}

#[test]
fn resolved_stack_samples_the_matte_frame() {
    let masks = parse_mask_bag(Some(&matte_bag(json!({}))), None, 0.0);
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", split_frame(250));

    let stack = ResolvedMaskStack::new(&masks, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 1.0);
    assert_eq!(stack.coverage(1.0, 0.5, 100.0, 100.0), 0.0);
}

#[test]
fn seeking_resolves_a_different_frame() {
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", split_frame(0));
    // At t=0 the left texel is opaque; at t=1s both texels are empty.
    provider.insert(
        "set-a",
        MatteFrame::from_r8(2, 1, at_ms(1000), vec![0, 0], 1.0).unwrap(),
    );

    let early = parse_mask_bag(Some(&matte_bag(json!({ "mattePtsUs": 0 }))), None, 0.0);
    let late = parse_mask_bag(
        Some(&matte_bag(json!({ "mattePtsUs": 1_000_000 }))),
        None,
        0.0,
    );
    let stack_early = ResolvedMaskStack::new(&early, Some(&provider)).unwrap();
    let stack_late = ResolvedMaskStack::new(&late, Some(&provider)).unwrap();
    assert_eq!(stack_early.coverage(0.0, 0.5, 100.0, 100.0), 1.0);
    assert_eq!(stack_late.coverage(0.0, 0.5, 100.0, 100.0), 0.0);
}

#[test]
fn missing_frame_policies_are_explicit() {
    let provider = InMemoryMatteProvider::new();
    let fail = parse_mask_bag(Some(&matte_bag(json!({}))), None, 0.0);
    match ResolvedMaskStack::new(&fail, Some(&provider)) {
        Err(MaskError::MissingMatte { set_id, pts_us }) => {
            assert_eq!(set_id, "set-a");
            assert_eq!(pts_us, 250_000);
        }
        _ => panic!("default policy must fail, never substitute a mask"),
    }

    let transparent = parse_mask_bag(
        Some(&matte_bag(json!({ "missingMatte": "transparent" }))),
        None,
        0.0,
    );
    let stack = ResolvedMaskStack::new(&transparent, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 0.0);

    let opaque = parse_mask_bag(
        Some(&matte_bag(json!({ "missingMatte": "opaque" }))),
        None,
        0.0,
    );
    let stack = ResolvedMaskStack::new(&opaque, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 1.0);
}

#[test]
fn dimension_contract_mismatch_is_an_error_not_a_rescale() {
    let masks = parse_mask_bag(Some(&matte_bag(json!({}))), None, 0.0);
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        "set-a",
        MatteFrame::from_r8(4, 2, at_ms(250), vec![255; 8], 1.0).unwrap(),
    );
    assert!(matches!(
        ResolvedMaskStack::new(&masks, Some(&provider)),
        Err(MaskError::InvalidMatte(_))
    ));
}

#[test]
fn inverted_alpha_flips_before_mask_semantics() {
    let masks = parse_mask_bag(
        Some(&matte_bag(json!({ "matteAlpha": "inverted" }))),
        None,
        0.0,
    );
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", split_frame(250));
    let stack = ResolvedMaskStack::new(&masks, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 0.0);
    assert_eq!(stack.coverage(1.0, 0.5, 100.0, 100.0), 1.0);
}

#[test]
fn matte_entries_share_opacity_inversion_and_combine() {
    // Full-frame matte minus a left-half matte (subtract combine).
    let bag = json!({ "masks": [
        {
            "type": "matte", "matteSetId": "full", "mattePtsUs": 0,
            "matteWidth": 2, "matteHeight": 1, "combine": "lighten",
        },
        {
            "type": "matte", "matteSetId": "left", "mattePtsUs": 0,
            "matteWidth": 2, "matteHeight": 1, "combine": "subtract",
        },
    ]});
    let masks = parse_mask_bag(Some(&bag), None, 0.0);
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        "full",
        MatteFrame::from_r8(2, 1, at_ms(0), vec![255, 255], 1.0).unwrap(),
    );
    provider.insert("left", split_frame(0));
    let stack = ResolvedMaskStack::new(&masks, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 0.0);
    assert_eq!(stack.coverage(1.0, 0.5, 100.0, 100.0), 1.0);
}

#[test]
fn geometry_entries_are_unaffected_when_the_stack_also_has_a_matte() {
    let bag = json!({ "masks": [
        {
            "type": "rectangle", "x": 0.5, "y": 0.5,
            "width": 1.0, "height": 1.0,
        },
        {
            "type": "matte", "matteSetId": "left", "mattePtsUs": 0,
            "matteWidth": 2, "matteHeight": 1, "combine": "subtract",
        },
    ]});
    let masks = parse_mask_bag(Some(&bag), None, 0.0);
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("left", split_frame(0));
    let stack = ResolvedMaskStack::new(&masks, Some(&provider)).unwrap();
    assert_eq!(stack.coverage(0.0, 0.5, 100.0, 100.0), 0.0);
    assert_eq!(stack.coverage(1.0, 0.5, 100.0, 100.0), 1.0);
    // The geometry-only path remains byte-compatible.
    assert_eq!(
        Mask::combined_coverage(&masks[..1], 0.0, 0.5, 100.0, 100.0),
        1.0
    );
}

/// 8x1 matte: the left half full coverage, the right half empty.
fn half_frame(ms: i64) -> MatteFrame {
    MatteFrame::from_r8(8, 1, at_ms(ms), vec![255, 255, 255, 255, 0, 0, 0, 0], 1.0).unwrap()
}

#[test]
fn a_matte_feather_softens_the_stored_edge_instead_of_ignoring_the_control() {
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", half_frame(0));
    let hard = parse_mask_bag(
        Some(&matte_bag(json!({
            "mattePtsUs": 0, "matteWidth": 8, "matteHeight": 1,
        }))),
        None,
        0.0,
    );
    let soft = parse_mask_bag(
        Some(&matte_bag(json!({
            "mattePtsUs": 0, "matteWidth": 8, "matteHeight": 1, "feather": 0.25,
        }))),
        None,
        0.0,
    );
    let hard_stack = ResolvedMaskStack::new(&hard, Some(&provider)).unwrap();
    let soft_stack = ResolvedMaskStack::new(&soft, Some(&provider)).unwrap();

    // The authored transition is ¼ of the element width, so one quarter of the
    // frame — previously a hard 1.0 well inside the ramp — becomes a ramp value.
    assert_eq!(hard_stack.coverage(3.0 / 8.0, 0.5, 8.0, 1.0), 1.0);
    let inside = soft_stack.coverage(3.0 / 8.0, 0.5, 8.0, 1.0);
    assert!(
        inside > 0.6 && inside < 0.9,
        "a quarter-width feather must soften inside the former plateau, got {inside}"
    );
    let crossing = soft_stack.coverage(0.5, 0.5, 8.0, 1.0);
    assert!(
        (crossing - hard_stack.coverage(0.5, 0.5, 8.0, 1.0)).abs() < 0.02,
        "the crossing point stays at half coverage: the edge softened, it did not move ({crossing})"
    );
    assert!(
        soft_stack.coverage(0.5 / 8.0, 0.5, 8.0, 1.0) > 0.9,
        "deep inside stays included"
    );
    assert!(
        soft_stack.coverage(7.5 / 8.0, 0.5, 8.0, 1.0) < 0.05,
        "deep outside stays excluded — a feather is not a blur of the whole clip"
    );
}

#[test]
fn a_matte_expansion_moves_the_edge_as_authored() {
    let mut provider = InMemoryMatteProvider::new();
    provider.insert("set-a", half_frame(0));
    let grown = parse_mask_bag(
        Some(&matte_bag(json!({
            "mattePtsUs": 0, "matteWidth": 8, "matteHeight": 1, "expansion": 0.125,
        }))),
        None,
        0.0,
    );
    let shrunk = parse_mask_bag(
        Some(&matte_bag(json!({
            "mattePtsUs": 0, "matteWidth": 8, "matteHeight": 1, "expansion": -0.125,
        }))),
        None,
        0.0,
    );
    let grown_stack = ResolvedMaskStack::new(&grown, Some(&provider)).unwrap();
    let shrunk_stack = ResolvedMaskStack::new(&shrunk, Some(&provider)).unwrap();

    // One texel outward on each side, and nothing else changes.
    assert_eq!(grown_stack.coverage(4.5 / 8.0, 0.5, 8.0, 1.0), 1.0, "dilated");
    assert_eq!(grown_stack.coverage(6.5 / 8.0, 0.5, 8.0, 1.0), 0.0, "past the growth");
    assert_eq!(shrunk_stack.coverage(3.5 / 8.0, 0.5, 8.0, 1.0), 0.0, "eroded");
    assert_eq!(shrunk_stack.coverage(1.5 / 8.0, 0.5, 8.0, 1.0), 1.0, "still solid inside");
}
