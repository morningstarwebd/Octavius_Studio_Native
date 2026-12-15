use super::*;
use crate::types::*;

mod consumption_probe;
mod font_store_resolution;
mod phase_h_effects;

fn word_with_blur(blur: f64) -> WordLayout {
    WordLayout {
        text: "Hi".to_string(),
        index: 0,
        line_index: 0,
        position_in_line: 0,
        line_word_count: 1,
        start_ms: 0.0,
        end_ms: f64::MAX,
        // word.x/y are the CENTER of the word. The background rect then
        // spans x = 30-20 .. 30-20+40+8 = 10..58 and y = 20-10 .. 20-10+20+4 = 10..34.
        x: 30.0,
        y: 20.0,
        width: 40.0,
        height: 20.0,
        is_active: true,
        is_appeared: true,
        is_keyword: false,
        is_power: false,
        color: "#ff0000".to_string(),
        opacity: 1.0,
        font_size: 20.0,
        font_weight: 400.0,
        font_family: "Arial".to_string(),
        background_color: Some("#ff0000".to_string()),
        background_opacity: 1.0,
        color_override: None,
        opacity_override: None,
        font_size_override: None,
        font_weight_override: None,
        font_family_override: None,
        background_color_override: None,
        background_opacity_override: None,
        text_align: "center".to_string(),
        animation: None,
        anim_opacity: 1.0,
        anim_offset_x: 0.0,
        anim_offset_y: 0.0,
        anim_scale: 1.0,
        anim_blur: blur,
        anim_rotation: 0.0,
        font_style: "normal".to_string(),
        rotation: 0.0,
        scale: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
        skew_x_deg: 0.0,
        skew_y_deg: 0.0,
        anchor_x: 0.5,
        anchor_y: 0.5,
        blur: 0.0,
        word_box: None,
        underline: false,
        strikethrough: false,
        word_shadow: None,
        word_glow: None,
        word_stroke: None,
        outline: None,
        word_gradient: None,
        decoration_override: None,
    }
}

fn typo_with(words: Vec<WordLayout>) -> EvaluatedTypography {
    EvaluatedTypography {
        font_family: "Arial".to_string(),
        font_size: 20.0,
        font_weight: 400.0,
        color: "#ff0000".to_string(),
        text_align: "center".to_string(),
        background_color: None,
        background_opacity: 0.0,
        border_radius: 0.0,
        padding: 0.0,
        box_shadow: None,
        stroke: None,
        text_gradient: None,
        glow: None,
        letter_spacing: 0.0,
        line_height: 24.0,
        font_style: "normal".to_string(),
        text_transform: "none".to_string(),
        text_decoration: "none".to_string(),
        word_spacing: 0.0,
        word_break: "normal".to_string(),
        writing_mode: "horizontal-tb".to_string(),
        max_width: 0.0,
        words,
        canonical_words: None,
        dynamic: None,
        stroke_layers: Vec::new(),
        glow_layers: Vec::new(),
        shadow_layers: Vec::new(),
        glyph_shadow_layers: Vec::new(),
        outline_layers: Vec::new(),
        background_gradient: None,
        layout: LayoutResult {
            version: LAYOUT_VERSION,
            box_width: 0.0,
            box_height: 0.0,
            baseline: 0.0,
            content_bounds: Bounds4 {
                x0: 0.0,
                y0: 0.0,
                x1: 0.0,
                y1: 0.0,
            },
            pivot: Point2D { x: 0.0, y: 0.0 },
            line_metrics: Vec::new(),
            line_count: 0,
            word_count: 0,
            word_behavior: "plain".to_string(),
            layout_hash: String::new(),
        },
        caption_group_box: None,
    }
}

fn alpha_at(canvas: &[u8], w: u32, x: i64, y: i64) -> u8 {
    if x < 0 || y < 0 {
        return 0;
    }
    let width = w as usize;
    let height = canvas.len() / (width * 4);
    if x as usize >= width || y as usize >= height {
        return 0;
    }
    canvas[((y as usize) * width + x as usize) * 4 + 3]
}

#[test]
fn style_underline_is_continuous_across_words_and_spaces() {
    // Regression: a style-level underline used to be painted per word,
    // leaving a gap at every space ("broken underline" between two words).
    // DOM parity: one continuous line from the first word's left edge to
    // the last word's right edge, spanning the inter-word gap.
    let mut w1 = word_with_blur(0.0);
    w1.text = "New".to_string();
    w1.x = 60.0;
    w1.y = 30.0;
    w1.width = 40.0;
    w1.height = 20.0;
    w1.background_color = None;
    w1.background_opacity = 0.0;
    w1.word_box = None;
    let mut w2 = w1.clone();
    w2.text = "Text".to_string();
    w2.x = 150.0; // gap 60+20=80 .. 150-20=130 must be bridged
    let mut typo = typo_with(vec![w1, w2]);
    typo.layout.word_behavior = "plain".to_string();
    typo.text_decoration = "underline".to_string();

    let font_store = FontStore::new();
    let (w, h) = (240u32, 80u32);
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );

    // Underline row: base_y = y + height*0.45 = 39, thickness ~1.6 → row 39.
    let deco_y = 39i64;
    // Midpoint of the gap between the two words must be painted.
    let mid_gap = alpha_at(&canvas, w, 105, deco_y);
    assert!(
        mid_gap > 200,
        "underline must span the inter-word gap, got {mid_gap} at x=105"
    );
    // Edges of each word must be painted (line covers the full run).
    assert!(
        alpha_at(&canvas, w, 42, deco_y) > 200,
        "underline must start at the first word's left edge"
    );
    assert!(
        alpha_at(&canvas, w, 168, deco_y) > 200,
        "underline must end at the last word's right edge"
    );
}

#[test]
fn style_strike_is_continuous_across_words_and_spaces() {
    let mut w1 = word_with_blur(0.0);
    w1.text = "New".to_string();
    w1.x = 60.0;
    w1.y = 40.0;
    w1.width = 40.0;
    w1.height = 20.0;
    w1.background_color = None;
    w1.background_opacity = 0.0;
    w1.word_box = None;
    let mut w2 = w1.clone();
    w2.text = "Text".to_string();
    w2.x = 150.0;
    let mut typo = typo_with(vec![w1, w2]);
    typo.layout.word_behavior = "plain".to_string();
    typo.text_decoration = "line-through".to_string();

    let font_store = FontStore::new();
    let (w, h) = (240u32, 90u32);
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );

    // Line-through row: y = word.y = 40, thickness ~1.6 → row 40.
    let deco_y = 40i64;
    let mid_gap = alpha_at(&canvas, w, 105, deco_y);
    assert!(
        mid_gap > 200,
        "strike must span the inter-word gap, got {mid_gap}"
    );
}

#[test]
fn per_word_blur_softens_edges_without_changing_hard_edges() {
    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();

    // Background rect spans x=10..58, y=10..34 (opaque red).
    let mut sharp = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut sharp,
        w,
        h,
        &typo_with(vec![word_with_blur(0.0)]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );
    assert_eq!(
        alpha_at(&sharp, w, 59, 11),
        0,
        "sharp edge must be hard (alpha 0 outside rect)"
    );
    assert!(
        alpha_at(&sharp, w, 25, 25) > 200,
        "inside rect must be opaque"
    );

    let mut soft = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut soft,
        w,
        h,
        &typo_with(vec![word_with_blur(5.0)]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );
    let outside = alpha_at(&soft, w, 61, 11);
    assert!(
        outside > 0 && outside < 255,
        "blur must spread a soft edge, got {}",
        outside
    );
    assert!(
        alpha_at(&soft, w, 25, 25) > 200,
        "center must stay opaque after blur"
    );
}

#[test]
fn empty_store_uses_bundled_inter_fallback_and_renders_glyphs() {
    // Regression guard for Phase 1b: get_font must never return None. An
    // empty store previously fell through to TEXT_FALLBACK rectangles (or
    // silent nothing) for any family the project didn't ship bytes for.
    let font_store = FontStore::new();
    let font = font_store.get_font("TotallyUnknownFamily", 400, "normal");
    let font = font.expect("fallback chain must never return None");

    // No background rect in this word, so non-zero alpha can only come from
    // real glyph rasterization of the bundled Inter font.
    let mut word = word_with_blur(0.0);
    word.font_family = "TotallyUnknownFamily".to_string();
    word.background_color = None;
    word.background_opacity = 0.0;

    let w = 200u32;
    let h = 60u32;
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    let alpha_sum: u32 = canvas.chunks_exact(4).map(|px| px[3] as u32).sum();
    assert!(
        alpha_sum > 0,
        "bundled Inter fallback must paint real glyph pixels"
    );
    let _ = font;
}

#[test]
fn caption_group_background_paints_for_boxed_modes() {
    // Two words on the same line, far apart. With a splitBlocks-style
    // container box (stackedLines exercises per-line grouping), the native
    // renderer must paint one continuous background spanning both words,
    // including the gap between them (parity with the preview renderer).
    let font_store = FontStore::new();
    let mut a = word_with_blur(0.0);
    a.x = 40.0;
    let mut b = word_with_blur(0.0);
    b.x = 180.0;
    b.index = 1;
    b.position_in_line = 1;
    let mut typo = typo_with(vec![a, b]);
    typo.layout.word_behavior = "stackedLines".to_string();
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [0, 128, 255, 255],
        opacity: 1.0,
        padding_x: 10.0,
        padding_y: 6.0,
        radius_tl: 0.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 0.0,
        blur: 0.0,
        border: None,
        shadow: None,
        gradient: None,
    });
    let w = 240u32;
    let h = 80u32;
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "test");
    let px = 110i64;
    let py = 20i64;
    let alpha = alpha_at(&canvas, w, px, py);
    assert!(
        alpha > 200,
        "group background should paint between words, got alpha {}",
        alpha
    );
    let idx = ((py as u32 * w + px as u32) * 4) as usize;
    assert!(
        canvas[idx + 2] > 200 && canvas[idx] < 60,
        "group bg should be blue, got rgb=({},{},{})",
        canvas[idx],
        canvas[idx + 1],
        canvas[idx + 2]
    );
}

fn word_with_box(box_: WordBox) -> WordLayout {
    let mut w = word_with_blur(0.0);
    w.word_box = Some(box_);
    w
}

// -- Path A per-corner geometry (the four-corner probes) ----------------
// The export diagnostic proved radius=(106,8,8,120) reaches render_text
// intact, yet the exported frame looked nearly square. These tests pin the
// actual rasterization: each single-corner case must round ONLY its own
// corner, and the real asymmetric configuration must show TL+BR rounded
// with TR+BL square x exactly like Preview.

/// Render a wide unified group box with the given corner radii and return
/// (canvas, box alpha bbox). Two words on one line produce a ~320150 box.
fn render_group_box(radii: (f64, f64, f64, f64)) -> (Vec<u8>, u32, (i64, i64, i64, i64)) {
    let font_store = FontStore::new();
    let mut a = word_with_blur(0.0);
    a.x = 80.0;
    a.y = 80.0;
    a.width = 100.0;
    a.height = 120.0;
    a.font_size = 60.0;
    let mut b = word_with_blur(0.0);
    b.x = 240.0;
    b.y = 80.0;
    b.width = 100.0;
    b.height = 120.0;
    b.font_size = 60.0;
    b.index = 1;
    b.position_in_line = 1;
    let mut typo = typo_with(vec![a, b]);
    typo.layout.word_behavior = "plain".to_string();
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 10.0,
        padding_y: 10.0,
        radius_tl: radii.0,
        radius_tr: radii.1,
        radius_bl: radii.2,
        radius_br: radii.3,
        blur: 0.0,
        border: None,
        shadow: None,
        gradient: None,
    });
    let w = 400u32;
    let h = 200u32;
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "path_a",
    );
    // Glyph pixels pollute a naive alpha bbox; measure only RED box pixels.
    let (mut minx, mut miny, mut maxx, mut maxy) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let idx = ((y as u32 * w + x as u32) * 4) as usize;
            if canvas[idx] > 200 && canvas[idx + 3] > 200 {
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    assert!(minx < maxx && miny < maxy, "group box must paint");
    (canvas, w, (minx, miny, maxx, maxy))
}

#[test]
fn path_a_rounds_only_the_single_tl_corner() {
    let (canvas, w, bbox) = render_group_box((100.0, 0.0, 0.0, 0.0));
    // TL extreme corner cut away...
    assert_eq!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2),
        0,
        "TL corner must be transparent with radius=100"
    );
    // ...but the same inset on the other three corners stays filled.
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
        "TR must stay square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
        "BL must stay square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
        "BR must stay square"
    );
}

#[test]
fn path_a_rounds_only_the_single_tr_corner() {
    let (canvas, w, bbox) = render_group_box((0.0, 100.0, 0.0, 0.0));
    assert_eq!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2),
        0,
        "TR corner cut"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
        "TL square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
        "BL square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
        "BR square"
    );
}

#[test]
fn path_a_rounds_only_the_single_bl_corner() {
    let (canvas, w, bbox) = render_group_box((0.0, 0.0, 100.0, 0.0));
    assert_eq!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2),
        0,
        "BL corner cut"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
        "TL square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
        "TR square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2) > 200,
        "BR square"
    );
}

#[test]
fn path_a_rounds_only_the_single_br_corner() {
    let (canvas, w, bbox) = render_group_box((0.0, 0.0, 0.0, 100.0));
    assert_eq!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2),
        0,
        "BR corner cut"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2) > 200,
        "TL square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
        "TR square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
        "BL square"
    );
}

#[test]
fn path_a_reproduces_the_asymmetric_106_8_8_120_shape() {
    // The real export's configuration. TL and BR must be dramatically
    // rounded while TR and BL remain (nearly) square.
    let (canvas, w, bbox) = render_group_box((106.0, 8.0, 8.0, 120.0));
    assert_eq!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.1 + 2),
        0,
        "TL rounded away"
    );
    assert_eq!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.3 - 2),
        0,
        "BR rounded away"
    );
    assert!(
        alpha_at(&canvas, w, bbox.2 - 2, bbox.1 + 2) > 200,
        "TR nearly square"
    );
    assert!(
        alpha_at(&canvas, w, bbox.0 + 2, bbox.3 - 2) > 200,
        "BL nearly square"
    );
}

#[test]
fn group_box_follows_the_container_animation_transform() {
    // Regression: with an entrance/container animation mid-flight,
    // render_text folds the container translate/scale into every WORD's
    // offset x but the unified group box was drawn at the STATIC layout
    // position. Preview moves box and glyphs together through one CSS
    // wrapper transform; export must too.
    let font_store = FontStore::new();
    let mut a = word_with_blur(0.0);
    a.x = 80.0;
    a.y = 80.0;
    a.width = 100.0;
    a.height = 120.0;
    a.font_size = 60.0;
    let mut typo = typo_with(vec![a]);
    typo.layout.word_behavior = "plain".to_string();
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 10.0,
        padding_y: 10.0,
        radius_tl: 40.0,
        radius_tr: 40.0,
        radius_bl: 40.0,
        radius_br: 40.0,
        blur: 0.0,
        border: None,
        shadow: None,
        gradient: None,
    });
    typo.dynamic = Some(TypographyDynamicState {
        container_translate_x: 60.0,
        container_translate_y: 40.0,
        ..Default::default()
    });

    let w = 400u32;
    let h = 260u32;
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "path_a_dyn",
    );

    // Static box would span x[20..140], y[10..150] (center 80,80).
    // With translate (60,40) the transformed box spans [80..220][50..190]
    // (center 140,120). Probe the transformed CENTER (always filled) and
    // the STATIC interior (must be empty now).
    let at = |x: i64, y: i64| alpha_at(&canvas, w, x, y);
    assert_eq!(at(80, 80), 0, "no box may remain at the static position");
    assert!(
        at(140, 120) > 200,
        "box must appear at static position + translate(60,40)"
    );
}

#[test]
fn rounded_rect_background_respects_radius_and_padding() {
    // Word centered at (30,20), size 40x20. Box with 4px padding all
    // around and a 6px corner radius.
    let box_ = WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 4.0,
        padding_y: 4.0,
        radius_tl: 6.0,
        radius_tr: 6.0,
        radius_bl: 6.0,
        radius_br: 6.0,
        blur: 0.0,
        border: None,
        shadow: None,
        gradient: None,
    };
    let mut word = word_with_box(box_);
    word.background_color = None;
    word.background_opacity = 0.0;

    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    // Box spans x = 30-20-4 .. 30-20-4+40+8 = 6..54, y = 20-10-4 .. +28 = 6..34.
    // A corner pixel must be transparent (rounded corner cut).
    assert_eq!(
        alpha_at(&canvas, w, 6, 6),
        0,
        "corner pixel is cut by radius"
    );
    // Center of the box is opaque.
    assert!(
        alpha_at(&canvas, w, 30, 20) > 200,
        "box center must be opaque"
    );
    // Outside the box is transparent.
    assert_eq!(alpha_at(&canvas, w, 56, 20), 0, "outside box right edge");
    // Straight edge (not corner) must be present.
    assert!(
        alpha_at(&canvas, w, 30, 8) > 200,
        "top straight edge must be opaque"
    );
}

#[test]
fn box_shadow_respects_per_corner_radius() {
    // Word centered at (40,40), size 40x20. Box with asymmetric radii
    // (TL/BR rounded, TR/BL square). Shadow is offset down (+40y) and hard
    // (blur 0) so the silhouette is exactly the rounded rect, fully visible
    // below the box fill. This locks in per-corner shadow geometry — the
    // previous code averaged the four radii into one.
    let box_ = WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 0.0,
        padding_y: 0.0,
        radius_tl: 120.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 120.0,
        blur: 0.0,
        border: None,
        shadow: Some(BoxShadow {
            x: 0.0,
            y: 40.0,
            blur: 0.0,
            color: [0, 0, 0, 255],
        }),
        gradient: None,
    };
    let mut word = word_with_box(box_);
    word.background_color = None;
    word.background_opacity = 0.0;

    let w = 100u32;
    let h = 120u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    // Word center is (30,20), box content spans (10,10)-(50,34). The shadow
    // offset (+40y, hard) lands it at (10,50)-(50,70). TL/BR are rounded
    // (120px, clamped to 10px by the small box); TR/BL are square (0).
    // TL corner (10,50) must be rounded away; TR corner (49,50) must be
    // square/opaque; center (30,60) opaque.
    assert_eq!(
        alpha_at(&canvas, w, 10, 50),
        0,
        "TL corner of shadow must be rounded away (per-corner radius)"
    );
    assert_eq!(
        alpha_at(&canvas, w, 49, 69),
        0,
        "BR corner of shadow must be rounded away (per-corner radius)"
    );
    assert!(
        alpha_at(&canvas, w, 49, 50) > 200,
        "TR corner of shadow must be square/opaque (independent radius)"
    );
    assert!(
        alpha_at(&canvas, w, 10, 69) > 200,
        "BL corner of shadow must be square/opaque (independent radius)"
    );
    assert!(
        alpha_at(&canvas, w, 30, 60) > 200,
        "shadow center must be opaque"
    );
}

#[test]
fn box_gradient_fills_background() {
    // Linear gradient from red (A) to blue (B). Left edge = red, right = blue.
    let box_ = WordBox {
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
        shadow: None,
        gradient: Some(BoxGradient {
            kind: "linear".to_string(),
            angle: 0.0,
            color_a: "#ff0000".to_string(),
            color_b: "#0000ff".to_string(),
        }),
    };
    let mut word = word_with_box(box_);
    word.background_color = None;
    word.background_opacity = 0.0;

    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    // Box spans x=10..50, y=10..30 (no padding).
    let left = canvas[((20 * 80 + 11) * 4) as usize];
    let right = canvas[((20 * 80 + 48) * 4) as usize];
    assert!(left > 200, "left edge is red-ish, got {}", left);
    assert!(right < 80, "right edge is blue-ish, got {}", right);
}

#[test]
fn border_ring_draws_only_on_the_boundary() {
    let box_ = WordBox {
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
        border: Some(Border {
            width: 2.0,
            color: [0, 255, 0, 255],
        }),
        shadow: None,
        gradient: None,
    };
    let mut word = word_with_box(box_);
    word.background_color = None;
    word.background_opacity = 0.0;

    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    // Box spans x=8..52, y=8..32 (border inset by 2px). The border ring is
    // the outer 2px (lx ∈ [0,2)); interior fill starts at lx=2.
    assert!(
        canvas[((20 * 80 + 9) * 4 + 1) as usize] > 200,
        "border pixel is green"
    );
    // Interior (fill) is red, not green.
    assert!(canvas[((20 * 80 + 40) * 4) as usize] > 200, "fill is red");
    assert!(
        canvas[((20 * 80 + 40) * 4 + 1) as usize] < 80,
        "fill is not green"
    );
}

#[test]
fn per_word_static_transforms_are_folded_into_render() {
    // Static offset_x moves the word right by 10px; verify the box moved.
    let box_ = WordBox {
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
        shadow: None,
        gradient: None,
    };
    let mut word = word_with_box(box_);
    word.background_color = None;
    word.background_opacity = 0.0;
    word.offset_x = 10.0;

    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo_with(vec![word]),
        1.0,
        &font_store,
        0,
        true,
        "test",
    );

    // Box now spans x = 10+10..50+10 = 20..60.
    assert!(
        alpha_at(&canvas, w, 15, 20) == 0,
        "box shifted right — left edge moved"
    );
    assert!(
        alpha_at(&canvas, w, 25, 20) > 200,
        "box shifted right — center present"
    );
}

#[test]
fn property_trace_records_renderer_raster_composite_stages() {
    use ner_forensic::property_trace;

    property_trace::begin_job("trace-stage-test");
    let w = 80u32;
    let h = 60u32;
    let font_store = FontStore::new();

    // A blurred word: the evaluator resolved blur>0, so the Renderer stage
    // plans the blur primitive and Raster confirms the composited pass ran.
    let typo = typo_with(vec![word_with_blur(5.0)]);

    // Renderer stage (the executor calls this right after rasterizing).
    crate::diag::trace_renderer("clip-1", &typo, 1.0);

    // Raster + Composite stages are recorded from inside render_text.
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );

    let json = property_trace::drain_json();
    // Tests run in parallel and other render_text callers can record into
    // the process-global job store — select THIS clip instead of assuming
    // clips[0].
    let props = json["clips"]
        .as_array()
        .expect("properties")
        .iter()
        .find(|c| c["clipId"] == "clip-1")
        .and_then(|c| c["properties"].as_array())
        .expect("clip-1 properties");
    let stages_of = |prop: &str| -> Vec<String> {
        props
            .iter()
            .find(|p| p["property"] == prop)
            .map(|p| {
                p["stages"]
                    .as_object()
                    .expect("stages map")
                    .keys()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };

    let text_stages = stages_of("canonicalWord.text");
    for stage in ["Renderer", "Raster", "Composite"] {
        assert!(
            text_stages.contains(&stage.to_string()),
            "canonicalWord.text must be recorded at {stage}, got {text_stages:?}"
        );
    }
    // A blurred word also confirms the composited blur pass on both stages.
    for stage in ["Renderer", "Raster"] {
        let blur_stages = stages_of("canonicalWord.blur");
        assert!(
            blur_stages.contains(&stage.to_string()),
            "canonicalWord.blur must be recorded at {stage}, got {blur_stages:?}"
        );
    }
    // Healthy render must not report a false divergence.
    assert!(
        json["clips"][0]["firstDivergence"].is_null(),
        "no false divergence for a healthy render, got {:?}",
        json["clips"][0]["firstDivergence"]
    );
}

#[test]
fn unified_caption_group_box_spans_gap_not_per_word_boxes() {
    // Renderer-consumption regression: with a unified `caption_group_box`, the
    // clip-level `boxColor` the evaluator inherits into every word's
    // `background_color` must NOT repaint one box per word. The renderer must
    // draw a single box spanning the whole run, so the GAP between two words is
    // filled (proving one unified box, not two).
    let make_word = |x: f64, idx: u32| {
        let mut w = word_with_blur(0.0);
        w.index = idx;
        w.x = x;
        w.y = 30.0;
        w.width = 40.0;
        w.height = 20.0;
        // Clip-level boxColor inherited into the per-word background_color —
        // this is exactly what used to repaint per-word boxes.
        w.background_color = Some("#ff0000".to_string());
        w.background_opacity = 1.0;
        w.word_box = None;
        w
    };
    let words = vec![make_word(30.0, 0), make_word(300.0, 1)];
    let mut typo = typo_with(words);
    typo.layout.word_behavior = "plain".to_string();
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 10.0,
        padding_y: 10.0,
        radius_tl: 0.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 0.0,
        blur: 0.0,
        border: None,
        shadow: None,
        gradient: None,
    });

    let w = 360u32;
    let h = 60u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );

    // Gap midpoint (x=165) sits between the two words (10..50 and 280..320).
    // Only a unified box spanning 0..330 fills it; per-word boxes leave it empty.
    assert!(
        alpha_at(&canvas, w, 165, 30) > 200,
        "unified group box must span the gap between words (got {})",
        alpha_at(&canvas, w, 165, 30)
    );
    // Word regions are also filled (by the unified box).
    assert!(
        alpha_at(&canvas, w, 30, 30) > 200,
        "word-1 region filled by unified box"
    );
    assert!(
        alpha_at(&canvas, w, 300, 30) > 200,
        "word-2 region filled by unified box"
    );

    // Control: without a group box, per-word legacy backgrounds leave the gap empty.
    let mut typo_pw = typo.clone();
    typo_pw.caption_group_box = None;
    let mut canvas_pw = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas_pw,
        w,
        h,
        &typo_pw,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );
    assert_eq!(
        alpha_at(&canvas_pw, w, 165, 30),
        0,
        "without group box, gap between per-word boxes must stay empty"
    );
}

#[test]
fn unified_caption_group_box_draws_shadow() {
    // Renderer-consumption regression: the group box shadow (clip-level
    // effects.shadow / boxShadow) must actually be painted. `render_box_at`
    // only draws fill+border, so the shadow used to be dropped entirely.
    let mut word = word_with_blur(0.0);
    word.x = 60.0;
    word.y = 30.0;
    word.width = 40.0;
    word.height = 20.0;
    word.background_color = Some("#ff0000".to_string());
    word.background_opacity = 1.0;
    word.word_box = None;
    let mut typo = typo_with(vec![word]);
    typo.layout.word_behavior = "plain".to_string();
    typo.caption_group_box = Some(WordBox {
        enabled: true,
        color: [255, 0, 0, 255],
        opacity: 1.0,
        padding_x: 10.0,
        padding_y: 10.0,
        radius_tl: 0.0,
        radius_tr: 0.0,
        radius_bl: 0.0,
        radius_br: 0.0,
        blur: 0.0,
        border: None,
        shadow: Some(BoxShadow {
            x: 0.0,
            y: 8.0,
            blur: 6.0,
            color: [0, 0, 0, 180],
        }),
        gradient: None,
    });

    let w = 120u32;
    let h = 80u32;
    let font_store = FontStore::new();
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut canvas,
        w,
        h,
        &typo,
        1.0,
        &font_store,
        0,
        true,
        "clip-1",
    );

    // The shadow is offset +8y and blurred, so a few px below the box (y ~ 60)
    // should carry partial shadow alpha even outside the red fill.
    let shadow_alpha = alpha_at(&canvas, w, 60, 62);
    assert!(
        shadow_alpha > 0,
        "group box shadow must be painted below the box (got {})",
        shadow_alpha
    );
}

#[test]
fn gradient_angle_matches_css_convention() {
    // Red→blue linear gradient over a 100x100 bbox.
    let g = TextGradient {
        kind: "linear".to_string(),
        angle: 90.0,
        stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
    };
    let bbox = (0.0, 0.0, 100.0, 100.0);
    // 90deg = to right: left edge red (0%), right edge blue (100%).
    let left = gradient_color_at(&g, 0.0, 50.0, bbox);
    let right = gradient_color_at(&g, 100.0, 50.0, bbox);
    assert_eq!(left[0], 255, "90deg left edge must be red");
    assert_eq!(right[2], 255, "90deg right edge must be blue");
    // 0deg = to top: bottom edge red (0%), top edge blue (100%).
    let g0 = TextGradient {
        angle: 0.0,
        ..g.clone()
    };
    let bottom = gradient_color_at(&g0, 50.0, 100.0, bbox);
    let top = gradient_color_at(&g0, 50.0, 0.0, bbox);
    assert_eq!(bottom[0], 255, "0deg bottom edge must be red");
    assert_eq!(top[2], 255, "0deg top edge must be blue");
}

#[test]
fn canonical_family_key_variants_collapse_only_style_suffixes() {
    let a = crate::text_renderer::canonical_family_key("Anonymous Pro");
    let b = crate::text_renderer::canonical_family_key("AnonymousPro-BoldItalic");
    let c = crate::text_renderer::canonical_family_key("Anonymous Pro Italic");
    assert_eq!(a, "anonymouspro");
    assert_eq!(b, "anonymouspro");
    assert_eq!(c, "anonymouspro");
    assert_ne!(
        crate::text_renderer::canonical_family_key("Proxima Nova"),
        crate::text_renderer::canonical_family_key("Proxima Nova Condensed")
    );
    assert_ne!(
        crate::text_renderer::canonical_family_key("Inter"),
        crate::text_renderer::canonical_family_key("Inter Variable")
    );
    assert_eq!(
        crate::text_renderer::canonical_family_key("InstrumentSerifItalic"),
        "instrumentserif"
    );
    assert_eq!(
        crate::text_renderer::canonical_family_key("InstrumentSerif-Italic"),
        "instrumentserif"
    );
}

#[test]
fn clip_wide_shadow_does_not_cover_earlier_glyph() {
    // w1 at 80, w2 at 120, w2 shadow -40 lands exactly on w1. With clip-wide, w1 fill must be on top at its center.
    let mut w1 = word_with_blur(0.0);
    w1.text = "H".into();
    w1.x = 80.0;
    w1.y = 100.0;
    w1.width = 50.0;
    w1.height = 40.0;
    w1.font_family = "Inter".into();
    w1.color = "#ffffff".into();
    w1.font_size = 60.0;
    w1.word_shadow = None;
    let mut w2 = word_with_blur(0.0);
    w2.text = "H".into();
    w2.x = 120.0;
    w2.y = 100.0;
    w2.width = 50.0;
    w2.height = 40.0;
    w2.font_family = "Inter".into();
    w2.color = "#ffffff".into();
    w2.font_size = 60.0;
    w2.word_shadow = Some(BoxShadow {
        x: -40.0,
        y: 0.0,
        blur: 0.0,
        color: [255, 0, 0, 255],
    });
    w2.index = 1;
    let mut typo = typo_with(vec![w1, w2]);
    typo.glyph_shadow_layers = Vec::new();
    let store = FontStore::new();
    let mut canvas = vec![0u8; 300 * 200 * 4];
    render_text(
        &mut canvas,
        300,
        200,
        &typo,
        1.0,
        &store,
        0,
        true,
        "shadow_test",
    );
    // Center of w1 (80,100) should be white interior, not red. With per-word old order red would be on top.
    let idx = (100 * 300 + 80) * 4;
    let (r, g, b, a) = (
        canvas[idx],
        canvas[idx + 1],
        canvas[idx + 2],
        canvas[idx + 3],
    );
    assert!(a > 200, "center of w1 must be opaque, got a={}", a);
    // White fill should dominate; red shadow behind must not make pixel red.
    assert!(
        r > 200 && g > 200 && b > 200,
        "clip-wide: w1 center must be white, got r={} g={} b={}",
        r,
        g,
        b
    );
}

#[test]
fn composited_word_keeps_atomic_stacking_between_direct_words() {
    let mut w1 = word_with_blur(0.0);
    w1.text = "A".into();
    w1.x = 60.0;
    w1.y = 100.0;
    w1.width = 30.0;
    w1.height = 30.0;
    w1.font_family = "Inter".into();
    w1.color = "#ffffff".into();
    let mut w2 = word_with_blur(0.0);
    w2.text = "B".into();
    w2.x = 120.0;
    w2.y = 100.0;
    w2.width = 30.0;
    w2.height = 30.0;
    w2.font_family = "Inter".into();
    w2.color = "#ffffff".into();
    w2.word_shadow = Some(BoxShadow {
        x: -50.0,
        y: 0.0,
        blur: 0.0,
        color: [0, 255, 0, 255],
    });
    w2.rotation = 15.0;
    w2.index = 1;
    let mut w3 = word_with_blur(0.0);
    w3.text = "C".into();
    w3.x = 180.0;
    w3.y = 100.0;
    w3.width = 30.0;
    w3.height = 30.0;
    w3.font_family = "Inter".into();
    w3.color = "#ffffff".into();
    w3.index = 2;
    let mut typo = typo_with(vec![w1, w2, w3]);
    typo.glyph_shadow_layers = Vec::new();
    let store = FontStore::new();
    let mut canvas = vec![0u8; 300 * 200 * 4];
    render_text(
        &mut canvas,
        300,
        200,
        &typo,
        1.0,
        &store,
        0,
        true,
        "composited_test",
    );
    let alpha = |x: usize, y: usize| canvas[(y * 300 + x) * 4 + 3];
    assert!(
        alpha(120, 100) > 0 || alpha(115, 100) > 0,
        "composited word B must paint"
    );
}

#[test]
fn route_sink_installation_does_not_change_rendered_pixels() {
    use std::sync::{Arc, Mutex};

    let mut word = word_with_blur(0.0);
    word.text = "Route".to_string();
    word.x = 80.0;
    word.y = 50.0;
    word.width = 90.0;
    word.height = 30.0;
    let typo = typo_with(vec![word]);
    let store = FontStore::new();
    let (w, h) = (240u32, 120u32);

    let mut plain = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut plain,
        w,
        h,
        &typo,
        1.0,
        &store,
        0,
        false,
        "route-parity",
    );

    let logs = Arc::new(Mutex::new(Vec::<String>::new()));
    set_route_sink(Some(logs.clone()));
    assert!(
        route_diagnostics_enabled(),
        "an installed route sink must enable route diagnostics"
    );
    let mut routed = vec![0u8; (w * h * 4) as usize];
    render_text(
        &mut routed,
        w,
        h,
        &typo,
        1.0,
        &store,
        0,
        false,
        "route-parity",
    );
    set_route_sink(None);

    assert_eq!(
        routed, plain,
        "installing the diagnostic route sink must not change pixels"
    );
    assert!(
        logs.lock()
            .unwrap()
            .iter()
            .any(|line| line.contains("TEXT_RENDER_ROUTE_SUMMARY")),
        "an installed sink must still receive the route summary"
    );
}
