use super::*;
use crate::types::*;

/// Phase H: effect-algorithm verification. The `consumption_probe` suite
/// proves each effect REACHES pixels; this suite locks the ALGORITHM each
/// effect is rasterized with — direction, falloff profile, geometry —
/// against Preview semantics. Static claims in the closure matrix
/// (`text_render_ir::verdict_for`) are cross-checked against these tests.

const W: u32 = 220;
const H: u32 = 160;

#[test]
fn word_opacity_scales_all_effect_layers() {
    // Container/animation opacity must dim EVERY layer (glow, shadow,
    // stroke, fill) proportionally — a half-opacity word must paint
    // roughly half the light, not full brightness.
    let total_light = |anim_opacity: f64| {
        let mut word = word_with_blur(0.0);
        word.text = "Hi".to_string();
        word.x = 110.0;
        word.y = 80.0;
        word.width = 40.0;
        word.height = 20.0;
        word.color = "#ffffff".to_string();
        word.background_color = None;
        word.background_opacity = 0.0;
        word.word_box = None;
        word.anim_opacity = anim_opacity;
        let mut typo = typo_with(vec![word]);
        typo.stroke = Some(Stroke {
            width: 6.0,
            color: [0, 0, 255, 255],
        });
        typo.glow_layers = vec![Glow {
            amount: 1.0,
            radius: 12.0,
            color: [255, 255, 0, 255],
        }];
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (W * H * 4) as usize];
        render_text(
            &mut canvas,
            W,
            H,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "opacity",
        );
        canvas.chunks_exact(4).map(|c| c[3] as u64).sum::<u64>()
    };
    let full = total_light(1.0);
    let half = total_light(0.5);
    eprintln!(
        "[DBG dim] full={} half={} ratio={:.3}",
        full,
        half,
        half as f64 / full as f64
    );
    assert!(half < full, "dimmed word must paint less light");
    let ratio = half as f64 / full as f64;
    assert!(
        (ratio - 0.5).abs() < 0.15,
        "half opacity ≈ half light, got {}",
        ratio
    );
}

/// Render a single-word fixture. `mutate_word` runs before
/// `mutate_typo` so style-level tests can start from a clean word.
fn render_fx(
    mutate_word: impl FnOnce(&mut WordLayout),
    mutate_typo: impl FnOnce(&mut EvaluatedTypography),
) -> Vec<u8> {
    let mut word = word_with_blur(0.0);
    word.text = "Hi".to_string();
    word.x = 110.0;
    word.y = 80.0;
    word.width = 40.0;
    word.height = 20.0;
    word.color = "#ffffff".to_string();
    word.background_color = None;
    word.background_opacity = 0.0;
    word.word_box = None;
    mutate_word(&mut word);
    let mut typo = typo_with(vec![word]);
    mutate_typo(&mut typo);
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (W * H * 4) as usize];
    render_text(
        &mut canvas,
        W,
        H,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "phase_h",
    );
    canvas
}

fn diff(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
}

fn pixel_rgba(canvas: &[u8], x: i64, y: i64) -> (u8, u8, u8, u8) {
    let idx = ((y as usize) * W as usize + x as usize) * 4;
    (
        canvas[idx],
        canvas[idx + 1],
        canvas[idx + 2],
        canvas[idx + 3],
    )
}

/// Alpha bbox of non-transparent pixels in a WxH canvas.
fn alpha_bbox(canvas: &[u8]) -> (i64, i64, i64, i64) {
    let h = canvas.len() / (W as usize * 4);
    let (mut minx, mut miny, mut maxx, mut maxy) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for y in 0..h as i64 {
        for x in 0..W as i64 {
            if canvas[((y * W as i64 + x) as usize) * 4 + 3] > 0 {
                if x < minx {
                    minx = x;
                }
                if x > maxx {
                    maxx = x;
                }
                if y < miny {
                    miny = y;
                }
                if y > maxy {
                    maxy = y;
                }
            }
        }
    }
    (minx, miny, maxx, maxy)
}

// ── H1 gradient ──────────────────────────────────────────────────

#[test]
fn gradient_axis_is_monotonic_and_clamped_outside_bbox() {
    let g = TextGradient {
        kind: "linear".to_string(),
        angle: 90.0,
        stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
    };
    let bbox = (0.0, 0.0, 100.0, 50.0);
    let (mut prev_blue, mut prev_red) = (-1i16, 256i16);
    for x in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let c = gradient_color_at(&g, x, 25.0, bbox);
        assert!(
            (c[2] as i16) > prev_blue,
            "blue channel must increase along the axis"
        );
        assert!(
            (c[0] as i16) < prev_red,
            "red channel must decrease along the axis"
        );
        prev_blue = c[2] as i16;
        prev_red = c[0] as i16;
    }
    // Values outside the bbox clamp to the end stops (CSS gradient
    // extension), so sampled colors never extrapolate past the stops.
    assert_eq!(
        gradient_color_at(&g, 100.0, 25.0, bbox),
        gradient_color_at(&g, 999.0, 25.0, bbox)
    );
    assert_eq!(
        gradient_color_at(&g, 0.0, 25.0, bbox),
        gradient_color_at(&g, -999.0, 25.0, bbox)
    );
}

#[test]
fn gradient_multi_stop_interpolates_between_adjacent_stops() {
    let g = TextGradient {
        kind: "linear".to_string(),
        angle: 90.0,
        stops: vec![
            (0.0, [0, 0, 0, 255]),
            (0.5, [255, 0, 0, 255]),
            (1.0, [255, 255, 255, 255]),
        ],
    };
    let bbox = (0.0, 0.0, 100.0, 10.0);
    // t = 0.25: midway between stop0 (black, pos 0) and stop1 (red, pos 0.5).
    let c = gradient_color_at(&g, 25.0, 5.0, bbox);
    assert!(
        (c[0] as i16 - 127).unsigned_abs() <= 2,
        "t=0.25 red ≈ 128, got {}",
        c[0]
    );
    assert!(
        c[1] < 2 && c[2] < 2,
        "green/blue stay 0 before the white stop, got {:?}",
        c
    );
}

#[test]
fn gradient_radial_center_is_first_stop_edge_is_last() {
    let g = TextGradient {
        kind: "radial".to_string(),
        angle: 0.0,
        stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
    };
    let bbox = (0.0, 0.0, 100.0, 40.0);
    let center = gradient_color_at(&g, 50.0, 20.0, bbox);
    assert!(
        center[0] > 250,
        "radial center must be the first stop (red), got {:?}",
        center
    );
    let edge = gradient_color_at(&g, 100.0, 20.0, bbox);
    assert!(
        edge[2] > 200,
        "radial edge must reach the last stop (blue), got {:?}",
        edge
    );
}

// ── H2 box shadow ────────────────────────────────────────────────

#[test]
fn box_shadow_offset_direction_is_right_and_down() {
    // Hard shadow (+20x, +30y) must land the silhouette right+down from
    // the content box (CSS `box-shadow`; screen +y is down). word is at
    // (110,80) size 40x20, no padding → box spans (90,70)-(130,90).
    let mut word = word_with_blur(0.0);
    word.x = 110.0;
    word.y = 80.0;
    word.width = 40.0;
    word.height = 20.0;
    word.color = "#ff0000".to_string();
    word.background_color = None;
    word.background_opacity = 0.0;
    word.word_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 0.0,
        padding_y: 0.0,
        radius_tl: 0.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 0.0,
        blur: 0.0,
        border: None,
        shadow: Some(BoxShadow {
            x: 20.0,
            y: 30.0,
            blur: 0.0,
            color: [0, 0, 0, 255],
        }),
        gradient: None,
    });
    let typo = typo_with(vec![word]);
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (W * H * 4) as usize];
    render_text(
        &mut canvas,
        W,
        H,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "phase_h",
    );

    // Shadow silhouette = box shifted (20,30) → (110,100)-(150,120).
    let inside_shadow = alpha_at(&canvas, W, 140, 110);
    assert!(
        inside_shadow > 200,
        "pixel right+down of the box must be the shadow, got {}",
        inside_shadow
    );
    let left_up_gap = alpha_at(&canvas, W, 84, 64);
    assert_eq!(
        left_up_gap, 0,
        "pixel left+up of the box must stay transparent (shadow is NOT mirrored)"
    );
    let between = alpha_at(&canvas, W, 100, 95);
    assert_eq!(
        between, 0,
        "gap between box (ends y=90) and shadow (starts y=100) must be empty"
    );
}

#[test]
fn box_shadow_blur_falls_off_monotonically_with_sigma_half_blur() {
    // blur = 20 → sigma = 10. Walking outward from the box edge the
    // alpha must decay (Gaussian SDF tail) and reach ~e^-2 near 2σ.
    let mut word = word_with_blur(0.0);
    word.x = 110.0;
    word.y = 80.0;
    word.width = 40.0;
    word.height = 20.0;
    word.color = "#ff0000".to_string();
    word.background_color = None;
    word.background_opacity = 0.0;
    word.word_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 0.0,
        padding_y: 0.0,
        radius_tl: 0.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 0.0,
        blur: 0.0,
        border: None,
        shadow: Some(BoxShadow {
            x: 0.0,
            y: 0.0,
            blur: 20.0,
            color: [0, 0, 0, 255],
        }),
        gradient: None,
    });
    let typo = typo_with(vec![word]);
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (W * H * 4) as usize];
    render_text(
        &mut canvas,
        W,
        H,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "phase_h",
    );

    // Box bottom edge y=90; walk down the shadow axis below the box.
    let near = alpha_at(&canvas, W, 110, 92);
    let mid = alpha_at(&canvas, W, 110, 100);
    let far = alpha_at(&canvas, W, 110, 112);
    assert!(
        near > mid && mid > far && far > 0,
        "shadow alpha must decay monotonically with distance: near={} mid={} far={}",
        near,
        mid,
        far
    );
    // ~2σ = 20px from the edge: exp(-2) ≈ 0.135 → well below mid.
    assert!(
        far < mid / 3,
        "2σ falloff must be steep: mid={} far={}",
        mid,
        far
    );
}

// ── H3 text shadow ───────────────────────────────────────────────

#[test]
fn text_shadow_direction_extends_silhouette_right_and_down() {
    // CSS text-shadow: +x right, +y down; painted behind the glyph.
    let base = render_fx(|_| {}, |_| {});
    let shadowed = render_fx(
        |w| {
            w.word_shadow = Some(BoxShadow {
                x: 12.0,
                y: 8.0,
                blur: 0.0,
                color: [0, 0, 0, 255],
            });
        },
        |_| {},
    );
    assert!(diff(&base, &shadowed) > 0, "word shadow must change pixels");

    let (bx0, by0, bx1, by1) = alpha_bbox(&base);
    let (sx0, sy0, sx1, sy1) = alpha_bbox(&shadowed);
    assert!(
        sx1 >= bx1 + 4,
        "shadow must extend the silhouette right ({} >= {})",
        sx1,
        bx1 + 4
    );
    assert!(
        sy1 >= by1 + 4,
        "shadow must extend the silhouette down ({} >= {})",
        sy1,
        by1 + 4
    );
    assert!(
        sx0 >= bx0 - 2 && sy0 >= by0 - 2,
        "shadow must NOT extend the silhouette up/left: ({},{}) vs base ({},{})",
        sx0,
        sy0,
        bx0,
        by0
    );
    // The newly-painted fringe is the shadow color (black), not glyph fill.
    let fr = pixel_rgba(&shadowed, bx1 + 2, by1 + 2);
    assert!(
        fr.3 > 0,
        "fringe pixel right+down of the glyph must be painted"
    );
    assert!(
        fr.0 + fr.1 + fr.2 < 60,
        "fringe pixel must be the shadow color (black), got {:?}",
        fr
    );
}

// ── H4 stroke ────────────────────────────────────────────────────

#[test]
fn stroke_is_centered_dilation_bounded_by_half_width() {
    // Stroke dilates the glyph by width/2 in every direction (canvas
    // strokeText = centered outline). Expansion must appear on all four
    // sides and never exceed the stroke width.
    let base = render_fx(|_| {}, |t| t.stroke = None);
    let stroked = render_fx(
        |_| {},
        |t| {
            t.stroke = Some(Stroke {
                width: 8.0,
                color: [0, 0, 255, 255],
            })
        },
    );
    assert!(diff(&base, &stroked) > 0, "stroke must change pixels");

    let (bx0, by0, bx1, by1) = alpha_bbox(&base);
    let (sx0, sy0, sx1, sy1) = alpha_bbox(&stroked);
    assert!(sx0 <= bx0 - 1, "stroke must expand left");
    assert!(sy0 <= by0 - 1, "stroke must expand up");
    assert!(sx1 >= bx1 + 1, "stroke must expand right");
    assert!(sy1 >= by1 + 1, "stroke must expand down");
    // Centered: each side grows by ≤ width/2 (+ antialias slack).
    assert!(bx0 - sx0 <= 5, "left growth {} ≤ width/2", bx0 - sx0);
    assert!(sx1 - bx1 <= 5, "right growth {} ≤ width/2", sx1 - bx1);
}

#[test]
fn per_word_stroke_override_beats_style_level_stroke() {
    // word.word_stroke (per-word) must win over typography.stroke
    // (style-level), matching Preview's per-word override precedence.
    let stroked = render_fx(
        |w| {
            w.word_stroke = Some(Stroke {
                width: 8.0,
                color: [0, 0, 255, 255],
            })
        },
        |t| {
            t.stroke = Some(Stroke {
                width: 8.0,
                color: [255, 0, 0, 255],
            })
        },
    );
    let bbox = alpha_bbox(&stroked);
    // The outermost painted column is the stroke ring (glyph can't reach
    // it), so its color must be the per-word override (blue), not red.
    let ring = pixel_rgba(&stroked, bbox.0, (bbox.1 + bbox.3) / 2);
    assert_eq!(
        (ring.0, ring.1, ring.2),
        (0, 0, 255),
        "ring pixel {:?} must be the per-word stroke color (blue), the override wins",
        ring
    );
}

// ── H5 glow ──────────────────────────────────────────────────────

#[test]
fn glow_halo_extends_beyond_glyphs_with_glow_color() {
    let base = render_fx(|_| {}, |_| {});
    let glowing = render_fx(
        |_| {},
        |t| {
            t.glow = Some(Glow {
                amount: 1.0,
                radius: 14.0,
                color: [255, 255, 0, 255],
            })
        },
    );
    assert!(diff(&base, &glowing) > 0, "glow must change pixels");

    let (bx0, by0, bx1, by1) = alpha_bbox(&base);
    let (gx0, gy0, gx1, gy1) = alpha_bbox(&glowing);
    assert!(
        gx0 <= bx0 - 2 && gy0 <= by0 - 2 && gx1 >= bx1 + 2 && gy1 >= by1 + 2,
        "glow halo must extend the silhouette on every side: base={:?} glow={:?}",
        (bx0, by0, bx1, by1),
        (gx0, gy0, gx1, gy1)
    );
    // The halo fringe carries the glow color (yellow), not glyph white.
    // Gaussian falloff makes the exact reach row-dependent (inter-glyph
    // gaps push the silhouette inward on some rows), so scan the whole
    // outermost column for its most-opaque pixel instead of probing a
    // single mid-height point.
    let mut fringe = (0u8, 0u8, 0u8, 0u8);
    let mut fringe_best = 0u8;
    for y in gy0..=gy1 {
        let px = pixel_rgba(&glowing, gx1, y);
        if px.3 > fringe_best {
            fringe_best = px.3;
            fringe = px;
        }
    }
    assert!(
        fringe.0 > 200 && fringe.2 < 60,
        "halo fringe must be the glow color, got {:?}",
        fringe
    );
}

#[test]
fn large_radius_glow_is_a_smooth_halo_not_ghost_glyphs() {
    // Regression for the "repeated text / white splash" export bug:
    // the old renderer stamped 64+ full-alpha glyph copies on rings,
    // so a large-radius white glow produced hard ghost-glyph edges in
    // the halo band. The alpha-mask gaussian must instead fall off
    // SMOOTHLY x adjacent halo pixels differ gently, and points well
    // beyond the glyphs stay far from full alpha.
    let base = render_fx(|_| {}, |_| {});
    let glowing = render_fx(
        |_| {},
        |t| {
            t.glow_layers = vec![Glow {
                amount: 1.0,
                radius: 60.0,
                color: [255, 255, 255, 255],
            }];
        },
    );
    let (bx0, by0, bx1, by1) = alpha_bbox(&base);
    let (gx0, gy0, gx1, gy1) = alpha_bbox(&glowing);
    assert!(
        gx0 < bx0 && gy0 < by0 && gx1 > bx1 && gy1 > by1,
        "halo must extend past glyphs: base={:?} glow={:?}",
        (bx0, by0, bx1, by1),
        (gx0, gy0, gx1, gy1)
    );

    // Scanline through the vertical middle of the right halo band
    // (between glyph edge and silhouette edge): no adjacent-pixel
    // alpha jump larger than 96 (a ghost glyph stamp would jump ~255).
    let y = (by0 + by1) / 2;
    let mut prev_a = pixel_rgba(&glowing, bx1 + 4, y).3;
    for x in (bx1 + 5)..gx1 {
        let a = pixel_rgba(&glowing, x, y).3;
        assert!(
            (i32::from(a) - i32::from(prev_a)).abs() <= 96,
            "halo must be smooth at x={x}: alpha {prev_a} -> {a}"
        );
        prev_a = a;
    }
}

#[test]
fn colorized_mask_blends_over_opaque_destination() {
    // Regression: composite_colorized_mask_at multiplied the byte-space
    // composite by 255 a second time, saturating every glow/shadow pixel
    // over an opaque destination to the full layer color regardless of
    // mask alpha (a 25% white glow painted solid white over black).
    let w = 4u32;
    let mut canvas = vec![255u8; (w * 4) as usize]; // opaque white
    let mask = [0.5f32, 0.25, 1.0, 0.0];
    composite_colorized_mask_at(
        &mut canvas, w, 1, &mask, w, 1, 0, 0, [0, 0, 0, 255], 1.0, None,
    );
    let px = |i: usize| canvas[i * 4];
    assert!(
        (120..=136).contains(&px(0)),
        "50% black over white = ~128, got {}",
        px(0)
    );
    assert!(
        (188..=200).contains(&px(1)),
        "25% black over white = ~191, got {}",
        px(1)
    );
    assert!(px(2) <= 2, "100% black = 0, got {}", px(2));
    assert_eq!(px(3), 255, "zero mask leaves destination untouched");

    // Dim white glow over opaque black stays dim (the KP-001 case).
    let mut canvas = vec![0u8; (w * 4) as usize];
    for p in canvas.chunks_exact_mut(4) {
        p[3] = 255;
    }
    composite_colorized_mask_at(
        &mut canvas,
        w,
        1,
        &[1.0f32, 1.0, 1.0, 1.0],
        w,
        1,
        0,
        0,
        [255, 255, 255, 255],
        0.25,
        None,
    );
    assert!(
        (58..=70).contains(&canvas[0]),
        "25% white over black = ~64, got {}",
        canvas[0]
    );
}

#[test]
fn all_glyph_shadow_layers_render_not_just_the_first() {
    // Regression: `effects.shadow` supports multiple layers (Preview
    // paints every layer as a CSS text-shadow); the native evaluator
    // collapsed them to `.first()`, so layers 2..n silently vanished.
    let glowing = render_fx(
        |w| {
            w.color = "#ffffff".to_string();
            w.background_color = None;
            w.background_opacity = 0.0;
        },
        |t| {
            t.glyph_shadow_layers = vec![
                BoxShadow {
                    x: 16.0,
                    y: 0.0,
                    blur: 0.0,
                    color: [255, 0, 0, 255],
                },
                BoxShadow {
                    x: -16.0,
                    y: 0.0,
                    blur: 0.0,
                    color: [0, 0, 255, 255],
                },
            ];
        },
    );
    let mut red_right = 0u32;
    let mut blue_left = 0u32;
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            let px = pixel_rgba(&glowing, x, y);
            if px.3 < 200 {
                continue;
            }
            if px.0 > 180 && px.2 < 80 {
                red_right += 1;
            }
            if px.2 > 180 && px.0 < 80 {
                blue_left += 1;
            }
        }
    }
    assert!(
        red_right > 20,
        "layer[0] (red, +x) must paint, got {red_right} px"
    );
    assert!(
        blue_left > 20,
        "layer[1] (blue, -x) must paint too, got {blue_left} px"
    );
}

#[test]
fn per_word_shadow_override_beats_multi_layer_style() {
    // Precedence preserved: a per-word shadow replaces the style stack
    // entirely (Preview semantics) even when style layers exist.
    let out = render_fx(
        |w| {
            w.color = "#ffffff".to_string();
            w.background_color = None;
            w.background_opacity = 0.0;
            w.word_shadow = Some(BoxShadow {
                x: 10.0,
                y: 0.0,
                blur: 0.0,
                color: [0, 255, 0, 255],
            });
        },
        |t| {
            t.glyph_shadow_layers = vec![
                BoxShadow {
                    x: 16.0,
                    y: 0.0,
                    blur: 0.0,
                    color: [255, 0, 0, 255],
                },
                BoxShadow {
                    x: -16.0,
                    y: 0.0,
                    blur: 0.0,
                    color: [0, 0, 255, 255],
                },
            ];
        },
    );
    let mut green = 0u32;
    let mut stray_style = 0u32;
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            let px = pixel_rgba(&out, x, y);
            if px.3 < 200 {
                continue;
            }
            if px.1 > 180 && px.0 < 80 && px.2 < 80 {
                green += 1;
            }
            let is_red = px.0 > 180 && px.2 < 80 && px.1 < 80;
            let is_blue = px.2 > 180 && px.0 < 80 && px.1 < 80;
            if is_red || is_blue {
                stray_style += 1;
            }
        }
    }
    assert!(green > 20, "per-word override must paint, got {green} px");
    assert_eq!(
        stray_style, 0,
        "style layers must be fully replaced by the override, got {stray_style} px"
    );
}

// ── H6 style-level layer wiring (clip → renderer) ───────────────

#[test]
fn style_level_layers_are_consumed_without_per_word_overrides() {
    // The clip-level style surfaces (stroke_layers / glow_layers /
    // shadow_layers / text_gradient) must reach pixels on their own —
    // per-word carriers stay None. shadow_layers binds to box
    // backgrounds (glyph shadows use the text_shadow path).
    let plain_word = |w: &mut WordLayout| {
        w.word_box = Some(WordBox {
            enabled: true,
            color: [255, 0, 0, 255],
            opacity: 1.0,
            padding_x: 4.0,
            padding_y: 4.0,
            radius_tl: 0.0,
            radius_tr: 0.0,
            radius_bl: 0.0,
            radius_br: 0.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        })
    };

    let off = render_fx(|w| w.word_stroke = None, |_| {});
    let on_stroke = render_fx(
        |w| w.word_stroke = None,
        |t| {
            t.stroke_layers = vec![Stroke {
                width: 6.0,
                color: [0, 0, 255, 255],
            }]
        },
    );
    assert!(
        diff(&off, &on_stroke) > 0,
        "style-level stroke_layers must be consumed"
    );

    let off_glow = render_fx(|w| w.word_glow = None, |_| {});
    let on_glow = render_fx(
        |w| w.word_glow = None,
        |t| {
            t.glow_layers = vec![Glow {
                amount: 1.0,
                radius: 10.0,
                color: [255, 255, 0, 255],
            }]
        },
    );
    assert!(
        diff(&off_glow, &on_glow) > 0,
        "style-level glow_layers must be consumed"
    );

    let off_shadow = render_fx(plain_word, |_t| {});
    let on_shadow = render_fx(plain_word, |t| {
        t.shadow_layers = vec![BoxShadow {
            x: 8.0,
            y: 8.0,
            blur: 6.0,
            color: [0, 0, 0, 200],
        }]
    });
    assert!(
        diff(&off_shadow, &on_shadow) > 0,
        "style-level shadow_layers must be consumed on boxes"
    );

    let off_grad = render_fx(|_| {}, |_| {});
    let on_grad = render_fx(
        |_| {},
        |t| {
            t.text_gradient = Some(TextGradient {
                kind: "linear".to_string(),
                angle: 90.0,
                stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
            })
        },
    );
    assert!(
        diff(&off_grad, &on_grad) > 0,
        "style-level text_gradient must be consumed"
    );
}

#[test]
fn caption_group_box_shadow_uses_group_geometry_per_corner() {
    // The unified group box draws ONE shadow around the whole run with
    // the group's per-corner radius (not per-word), honoring blur > 0.
    let make_word = |x: f64, idx: u32| {
        let mut w = word_with_blur(0.0);
        w.index = idx;
        w.x = x;
        w.y = 60.0;
        w.width = 30.0;
        w.height = 20.0;
        w.background_color = Some("#ff0000".to_string());
        w.background_opacity = 1.0;
        w.word_box = None;
        w
    };
    let mut typo = typo_with(vec![make_word(60.0, 0), make_word(130.0, 1)]);
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 8.0,
        padding_y: 8.0,
        radius_tl: 10.0,
        radius_tr: 10.0,
        radius_bl: 10.0,
        radius_br: 10.0,
        blur: 0.0,
        border: None,
        shadow: Some(BoxShadow {
            x: 0.0,
            y: 10.0,
            blur: 8.0,
            color: [0, 0, 0, 255],
        }),
        gradient: None,
    });
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (W * H * 4) as usize];
    render_text(
        &mut canvas,
        W,
        H,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "phase_h",
    );

    // Group run spans x≈45..153; the shadow (y+10, blurred) must be
    // visible beneath the GROUP's gap (x≈92) — one shadow, not two.
    let under_gap = alpha_at(&canvas, W, 95, 82);
    assert!(
        under_gap > 40,
        "shadow must be present under the gap between the two words, got {}",
        under_gap
    );
    let beyond_edge = alpha_at(&canvas, W, 95, 105);
    assert_eq!(
        beyond_edge, 0,
        "far below the blurred shadow tail nothing may be painted"
    );
}

// ── TXT-032B (Option A): stroke layers paint widest-first ──────────
// Approved semantics: all eligible layers preserved; composited in
// descending width order (widest first, narrowest last) so distinct-width
// layers stay visible as nested rings. Equal widths: stable order keeps
// authored relative order, so the last authored equal layer paints last
// (deterministic; identical geometry collapses to one visible colour).

fn count_rgb(canvas: &[u8], pred: impl Fn(u8, u8, u8) -> bool) -> u32 {
    let mut n = 0u32;
    for y in 0..H as i64 {
        for x in 0..W as i64 {
            let px = pixel_rgba(canvas, x, y);
            if px.3 >= 200 && pred(px.0, px.1, px.2) {
                n += 1;
            }
        }
    }
    n
}

fn is_blue(r: u8, g: u8, b: u8) -> bool {
    b > 180 && r < 80 && g < 80
}
fn is_yellow(r: u8, g: u8, b: u8) -> bool {
    r > 180 && g > 180 && b < 80
}
fn is_magenta(r: u8, g: u8, b: u8) -> bool {
    r > 180 && b > 180 && g < 80
}
fn is_red_paint(r: u8, g: u8, b: u8) -> bool {
    r > 180 && g < 80 && b < 80
}

fn stroke_fixture(layers: Vec<(f64, [u8; 4])>) -> Vec<u8> {
    render_fx(
        |w| w.word_stroke = None,
        |t| {
            t.stroke_layers = layers
                .into_iter()
                .map(|(width, color)| Stroke { width, color })
                .collect();
        },
    )
}

#[test]
fn txt032b_ascending_widths_both_layers_visible() {
    // RED pre-fix (TXT-032A): authored [blue3, yellow6] painted in order ->
    // yellow's wider dilation covers blue entirely (blue = 0px).
    let out = stroke_fixture(vec![
        (3.0, [0, 0, 255, 255]),
        (6.0, [255, 255, 0, 255]),
    ]);
    // Threshold calibrated in-harness (TXT-032B red run): pre-fix ascending
    // blue was 2px of anti-alias fringe; the descending-order reference of
    // the same layer set paints blue=121px. >=20 requires a real ring.
    assert!(
        count_rgb(&out, is_blue) >= 20,
        "ascending: narrow first layer (blue) must remain visible as a ring, got {}px",
        count_rgb(&out, is_blue)
    );
    assert!(
        count_rgb(&out, is_yellow) > 0,
        "ascending: wide layer (yellow) must remain visible"
    );
}

#[test]
fn txt032b_descending_widths_both_layers_visible() {
    let out = stroke_fixture(vec![
        (6.0, [255, 255, 0, 255]),
        (3.0, [0, 0, 255, 255]),
    ]);
    assert!(count_rgb(&out, is_blue) > 0, "descending: blue must paint");
    assert!(count_rgb(&out, is_yellow) > 0, "descending: yellow must paint");
}

#[test]
fn txt032b_equal_widths_deterministic_last_authored_wins() {
    let layers = || {
        vec![
            (4.0, [0, 0, 255, 255]),
            (4.0, [255, 255, 0, 255]),
        ]
    };
    let a = stroke_fixture(layers());
    let b = stroke_fixture(layers());
    assert_eq!(a, b, "equal-width paint must be byte-deterministic");
    assert!(
        count_rgb(&a, is_yellow) > 0,
        "equal widths: last authored (yellow) paints last and covers blue"
    );
    assert_eq!(
        count_rgb(&a, is_blue),
        0,
        "equal widths: identical geometry collapses to the last authored colour"
    );
}

#[test]
fn txt032b_single_layer_unchanged() {
    let out = stroke_fixture(vec![(6.0, [0, 0, 255, 255])]);
    assert!(count_rgb(&out, is_blue) > 0, "single stroke layer must paint");
    assert_eq!(count_rgb(&out, is_yellow), 0);
}

#[test]
fn txt032b_three_distinct_widths_all_visible() {
    // RED pre-fix: authored [red2, green5-as-yellow, blue3] -> green covers red.
    let out = stroke_fixture(vec![
        (2.0, [255, 0, 0, 255]),
        (5.0, [255, 255, 0, 255]),
        (3.0, [0, 0, 255, 255]),
    ]);
    assert!(count_rgb(&out, is_red_paint) > 0, "narrowest layer must stay visible");
    assert!(count_rgb(&out, is_yellow) > 0, "widest layer must stay visible");
    assert!(count_rgb(&out, is_blue) > 0, "middle layer must stay visible");
}

#[test]
fn txt032b_border_appended_layer_sorts_by_width() {
    // IR appends the legacy border stroke LAST (builder.rs) regardless of
    // width; composited here as authored [blue3, yellow6, magenta2(border)].
    // RED pre-fix: yellow covers both blue and magenta.
    let out = stroke_fixture(vec![
        (3.0, [0, 0, 255, 255]),
        (6.0, [255, 255, 0, 255]),
        (2.0, [255, 0, 255, 255]),
    ]);
    assert!(count_rgb(&out, is_blue) > 0, "border interaction: blue must paint");
    assert!(count_rgb(&out, is_yellow) > 0, "border interaction: yellow must paint");
    assert!(count_rgb(&out, is_magenta) > 0, "border interaction: appended narrow layer must paint");
}
