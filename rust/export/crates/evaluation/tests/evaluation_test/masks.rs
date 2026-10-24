use ner_evaluation::{Mask, MaskShape};

// --- Mask tests ---

#[test]
fn test_mask_rectangle_pixel_inside() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(mask.is_pixel_inside(0.5, 0.5), "Center should be inside");
    assert!(mask.is_pixel_inside(0.5, 0.25), "Top edge should be inside");
    assert!(
        mask.is_pixel_inside(0.75, 0.5),
        "Right edge should be inside"
    );
    assert!(
        !mask.is_pixel_inside(0.9, 0.5),
        "Outside right should be outside"
    );
    assert!(
        !mask.is_pixel_inside(0.5, 0.9),
        "Outside bottom should be outside"
    );
}

#[test]
fn test_mask_rectangle_inverted() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: true,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Center should be outside when inverted"
    );
    assert!(
        mask.is_pixel_inside(0.9, 0.5),
        "Outside should be inside when inverted"
    );
}

#[test]
fn test_mask_oval_pixel_inside() {
    let mask = Mask {
        mask_type: MaskShape::Oval,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(mask.is_pixel_inside(0.5, 0.5), "Center should be inside");
    assert!(
        mask.is_pixel_inside(0.5, 0.25),
        "Top edge should be inside (circle)"
    );
    assert!(
        !mask.is_pixel_inside(0.5, 0.0),
        "Top outside should be outside"
    );
}

#[test]
fn test_mask_oval_zero_size() {
    let mask = Mask {
        mask_type: MaskShape::Oval,
        x: 0.5,
        y: 0.5,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Zero-size oval should not contain any point"
    );
}

#[test]
fn test_mask_custom_point_in_polygon() {
    // Square polygon in normalized coordinates (center 0.5,0.5, half-size 0.25).
    let mask = Mask {
        mask_type: MaskShape::Custom,
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        points: vec![(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)],
        ..Default::default()
    };
    assert!(
        mask.is_pixel_inside(0.5, 0.5),
        "Center should be inside the polygon"
    );
    assert!(
        !mask.is_pixel_inside(0.9, 0.9),
        "Corner outside should be outside the polygon"
    );
    assert!(
        !mask.is_pixel_inside(0.0, 0.0),
        "Outside should be outside the polygon"
    );
}

#[test]
fn test_mask_custom_empty_points_never_inside() {
    // <3 points means the polygon is degenerate -> never inside.
    let mask = Mask {
        mask_type: MaskShape::Custom,
        x: 0.5,
        y: 0.5,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Empty custom mask should not contain any point"
    );
    assert!(!mask.inverted, "inverted=false keeps hard-out");
}

#[test]
fn test_mask_debug_clone() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    let _ = format!("{:?}", mask);
    let cloned = mask.clone();
    assert_eq!(cloned.x, 0.5);
}

#[test]
fn test_mask_shape_partial_eq() {
    assert_eq!(MaskShape::Oval, MaskShape::Oval);
    assert_ne!(MaskShape::Oval, MaskShape::Rectangle);
    assert_ne!(MaskShape::Rectangle, MaskShape::Custom);
}
