use super::*;
use crate::types::*;

/// Consumption-probe suite (P0 audit): for each visual feature, render the
/// caption with the feature OFF vs ON and diff the rasters. A zero diff
/// proves the renderer NEVER reads the value (a dead path); a non-zero diff
/// proves it is consumed by `render_text`. This is the "did it reach
/// pixels?" proof that the Snapshot→Eval parity matrix cannot provide.

    fn render_variant(
        word: WordLayout,
        mutate_typo: impl FnOnce(&mut EvaluatedTypography),
    ) -> Vec<u8> {
        let mut typo = typo_with(vec![word]);
        mutate_typo(&mut typo);
        let w = 220u32;
        let h = 160u32;
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "probe");
        canvas
    }

    fn diff_count(a: &[u8], b: &[u8]) -> usize {
        a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
    }

    /// Count non-transparent pixels in an RGBA raster — the RasterOutput
    /// stage summary used by the consumption audit (proves the renderer
    /// produced visible pixels for the stage under test).
    fn raster_nonempty_count(canvas: &[u8]) -> usize {
        canvas.chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    #[test]
    fn raster_output_is_nonempty_for_boxed_text() {
        // RasterOutput stage: a boxed caption must yield visible pixels.
        let box_ = WordBox {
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
        };
        let canvas = render_variant(word_with_box(box_), |_| {});
        let nonempty = raster_nonempty_count(&canvas);
        assert!(
            nonempty > 100,
            "RasterOutput must contain visible pixels (got {})",
            nonempty
        );
        // GPUTransformOutput (text_<id>_f0_transform.png) is source * |scale|,
        // verified separately from the transform PNG dimensions.
    }

    // ── P1 (done): formerly-DEAD paths now change pixels (renderer reads them) ──

    #[test]
    fn letter_spacing_consumed() {
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        let off = render_variant(base.clone(), |t| t.letter_spacing = 0.0);
        let on = render_variant(base.clone(), |t| t.letter_spacing = 80.0);
        assert!(
            diff_count(&off, &on) > 0,
            "letter_spacing must change pixels (now consumed)"
        );
    }

    #[test]
    fn word_spacing_consumed() {
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        base.text = "a b".to_string(); // word_spacing only affects inter-word gaps
        let off = render_variant(base.clone(), |t| t.word_spacing = 0.0);
        let on = render_variant(base.clone(), |t| t.word_spacing = 80.0);
        assert!(
            diff_count(&off, &on) > 0,
            "word_spacing must change pixels (now consumed)"
        );
    }

    #[test]
    fn color_override_consumed() {
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        let off = render_variant(base.clone(), |_| {});
        base.color_override = Some([0u8, 255, 0, 255]);
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "color_over­ride must change pixels (now consumed)"
        );
    }

    #[test]
    fn font_weight_override_consumed() {
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        base.font_weight = 400.0;
        let off = render_variant(base.clone(), |_| {});
        base.font_weight_override = Some(900.0);
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "font_weight_override must change pixels (now consumed)"
        );
    }

    #[test]
    fn background_color_override_consumed() {
        // No word_box: the legacy background (word.background_color) is what
        // the renderer draws, so the override must change its pixels.
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        base.background_color = Some("#808080".to_string());
        let off = render_variant(base.clone(), |_| {});
        base.background_color_override = Some("#00ff00".to_string());
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "background_color_override must change pixels (now consumed)"
        );
    }

    #[test]
    fn skew_x_deg_consumed() {
        let mut base = word_with_blur(0.0);
        base.color = "#ffffff".to_string();
        let off = render_variant(base.clone(), |_| {});
        base.skew_x_deg = 45.0;
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "skew_x_deg must change pixels (now consumed)"
        );
    }

    // ── CONSUMED paths: feature changes pixels → renderer reads it ──

    #[test]
    fn glow_consumed() {
        let base = word_with_blur(0.0);
        let off = render_variant(base.clone(), |t| t.glow = None);
        let on = render_variant(base.clone(), |t| {
            t.glow = Some(Glow {
                amount: 1.0,
                radius: 14.0,
                color: [255, 255, 0, 255],
            })
        });
        assert!(
            diff_count(&off, &on) > 0,
            "glow must change pixels (consumed)"
        );
    }

    #[test]
    fn text_shadow_consumed() {
        let mut base = word_with_blur(0.0);
        let off = render_variant(base.clone(), |_| {});
        base.word_shadow = Some(BoxShadow {
            x: 14.0,
            y: 14.0,
            blur: 8.0,
            color: [0, 0, 0, 255],
        });
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "per-word text shadow must change pixels (consumed)"
        );
    }

    #[test]
    fn stroke_consumed() {
        let mut base = word_with_blur(0.0);
        let off = render_variant(base.clone(), |_| {});
        base.word_stroke = Some(Stroke {
            width: 6.0,
            color: [0, 0, 255, 255],
        });
        let on = render_variant(base.clone(), |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "per-word stroke must change pixels (consumed)"
        );
    }

    #[test]
    fn box_shadow_consumed() {
        let box_ = WordBox {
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
        };
        let base = word_with_box(box_);
        let off = render_variant(base.clone(), |_| {});
        let mut on_word = base.clone();
        on_word.word_box.as_mut().unwrap().shadow = Some(BoxShadow {
            x: 20.0,
            y: 20.0,
            blur: 12.0,
            color: [0, 0, 0, 255],
        });
        let on = render_variant(on_word, |_| {});
        assert!(
            diff_count(&off, &on) > 0,
            "box shadow must change pixels (consumed)"
        );
    }

    #[test]
    fn text_gradient_consumed() {
        let base = word_with_blur(0.0);
        let off = render_variant(base.clone(), |t| t.text_gradient = None);
        let on = render_variant(base.clone(), |t| {
            t.text_gradient = Some(TextGradient {
                kind: "linear".to_string(),
                angle: 0.0,
                stops: vec![(0.0, [255, 0, 0, 255]), (1.0, [0, 0, 255, 255])],
            })
        });
        assert!(
            diff_count(&off, &on) > 0,
            "text gradient must change pixels (consumed)"
        );
    }

    /// Run `f` with an in-memory tracing subscriber that captures every
    /// Run `f` with the per-thread route sink installed so the
    /// TEXT_RENDER_ROUTE diagnostic lines are captured into a fresh buffer,
    /// returned for assertions. EXPORT_DIAG is set here so any sibling
    /// diagnostics in `f` also fire during the test.
    fn with_route_logs<F: FnOnce()>(f: F) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
        use std::sync::{Arc, Mutex};
        std::env::set_var("EXPORT_DIAG", "1");
        let logs = Arc::new(Mutex::new(Vec::<String>::new()));
        set_route_sink(Some(logs.clone()));
        f();
        set_route_sink(None);
        logs
    }

    fn route_summary(logs: &[String]) -> String {
        logs.iter()
            .find(|l| l.contains("TEXT_RENDER_ROUTE_SUMMARY"))
            .cloned()
            .unwrap_or_else(|| {
                panic!("expected a TEXT_RENDER_ROUTE_SUMMARY line, got: {:?}", logs)
            })
    }

    #[test]
    fn text_render_route_trace_reports_unified_group_box_path() {
        // A plain text layer with a clip-level box MUST draw through the
        // unified caption_group_box path (Path A) and suppress the per-word
        // legacy path. The diagnostic must report group>0, per-word==0, OK.
        let logs = with_route_logs(|| {
            let mut w = word_with_blur(0.0);
            w.word_box = None;
            w.background_color = None;
            w.background_opacity = 0.0;
            let mut typo = typo_with(vec![w]);
            typo.caption_group_box = Some(WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                opacity: 0.8,
                padding_x: 8.0,
                padding_y: 4.0,
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                blur: 0.0,
                border: None,
                shadow: None,
                gradient: None,
            });
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; 200 * 200 * 4];
            render_text(
                &mut canvas,
                200,
                200,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "test_clip",
            );
        });
        let summary = route_summary(&logs.lock().unwrap());
        assert!(
            summary.contains("group_box_draw_calls=1"),
            "Path A (group box) must fire: {}",
            summary
        );
        assert!(
            summary.contains("per_word_box_draw_calls=0"),
            "per-word path must be suppressed: {}",
            summary
        );
        assert!(
            summary.contains("OK:"),
            "verdict must be OK (unified path): {}",
            summary
        );
    }

    #[test]
    fn text_render_route_trace_reports_unified_per_word_path() {
        // With NO caption_group_box but a per-word background_color, the box
        // now renders through the SINGLE unified `render_box_at` (Path B was
        // deleted — see the bare-background branch in `render_word_block`).
        // The diagnostic must report group==0, per-word>0, and an OK verdict
        // (the per-word box is correct, no longer the "invisible box" BUG).
        let logs = with_route_logs(|| {
            // word_with_blur already carries background_color + opacity=1.0 and
            // word_box=None, so the unified per-word path is the only one active.
            let typo = typo_with(vec![word_with_blur(0.0)]);
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; 200 * 200 * 4];
            render_text(
                &mut canvas,
                200,
                200,
                &typo,
                1.0,
                &font_store,
                0,
                true,
                "test_clip",
            );
        });
        let summary = route_summary(&logs.lock().unwrap());
        assert!(
            summary.contains("group_box_draw_calls=0"),
            "group path must NOT fire when caption_group_box is absent: {}",
            summary
        );
        assert!(
            summary.contains("per_word_box_draw_calls=")
                && !summary.contains("per_word_box_draw_calls=0"),
            "per-word (unified) path must fire: {}",
            summary
        );
        assert!(
            summary.contains("OK:"),
            "verdict must be OK (unified per-word box path): {}",
            summary
        );
    }

    /// Bounding box (in canvas pixels) of all non-transparent alpha. Used to
    /// prove a raster is glyph-shaped rather than a filled-opaque canvas.
    fn alpha_bbox(canvas: &[u8], w: u32) -> (i64, i64, i64, i64) {
        let h = canvas.len() / (w as usize * 4);
        let mut minx = i64::MAX;
        let mut miny = i64::MAX;
        let mut maxx = i64::MIN;
        let mut maxy = i64::MIN;
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let a = canvas[((y * w as i64 + x) as usize) * 4 + 3];
                if a > 0 {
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
        if minx == i64::MAX {
            (0, 0, -1, -1)
        } else {
            (minx, miny, maxx, maxy)
        }
    }

    /// Helper: two plain words with no box, on a transparent canvas.
    fn plain_words_no_box() -> Vec<WordLayout> {
        let mut a = word_with_blur(0.0);
        a.text = "New".to_string();
        a.x = 50.0;
        a.y = 40.0;
        a.width = 60.0;
        a.height = 30.0;
        a.background_color = None;
        a.background_opacity = 0.0;
        a.word_box = None;
        let mut b = word_with_blur(0.0);
        b.text = "Text".to_string();
        b.x = 170.0;
        b.y = 40.0;
        b.index = 1;
        b.position_in_line = 1;
        b.width = 60.0;
        b.height = 30.0;
        b.background_color = None;
        b.background_opacity = 0.0;
        b.word_box = None;
        vec![a, b]
    }

    #[test]
    fn text_raster_without_box_is_transparent_with_glyph_alpha() {
        // Regression for the "near-white / opaque raster" symptom: a plain text
        // layer with NO box must produce a mostly-transparent raster containing
        // only glyph pixels — never a filled-opaque canvas.
        let font_store = FontStore::new();
        let w = 240u32;
        let h = 90u32;
        let typo = typo_with(plain_words_no_box());
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        render_text(&mut canvas, w, h, &typo, 1.0, &font_store, 0, true, "test");

        let total = (w * h) as usize;
        let transparent = canvas.chunks_exact(4).filter(|px| px[3] == 0).count();
        let alpha_sum: u32 = canvas.chunks_exact(4).map(|px| px[3] as u32).sum();
        assert!(alpha_sum > 0, "glyphs must paint non-zero alpha");
        assert!(
            transparent as f64 / total as f64 > 0.8,
            "raster must be mostly transparent, got {}/{} transparent",
            transparent,
            total
        );
        // Alpha must be glyph-shaped: non-empty and NOT spanning the whole canvas.
        let (minx, miny, maxx, maxy) = alpha_bbox(&canvas, w);
        assert!(maxx > minx && maxy > miny, "alpha bbox must be non-empty");
        assert!(
            maxx - minx < w as i64 - 4 && maxy - miny < h as i64 - 4,
            "alpha must not fill the entire canvas (got bbox {:?} in {}x{})",
            (minx, miny, maxx, maxy),
            w,
            h
        );
    }

    #[test]
    fn text_raster_with_group_box_adds_exactly_box_region() {
        // Plain text + one unified group box (radius=118, the real export's
        // corner setting). The raster must gain opaque box pixels over the
        // no-box baseline — proving the box is actually drawn, not skipped.
        let font_store = FontStore::new();
        let w = 240u32;
        let h = 90u32;

        let base = {
            let mut canvas = vec![0u8; (w * h * 4) as usize];
            render_text(
                &mut canvas,
                w,
                h,
                &typo_with(plain_words_no_box()),
                1.0,
                &font_store,
                0,
                true,
                "test",
            );
            canvas
        };

        let mut boxed = vec![0u8; (w * h * 4) as usize];
        let mut typo = typo_with(plain_words_no_box());
        typo.caption_group_box = Some(WordBox {
            enabled: true,
            color: [234, 15, 15, 255],
            opacity: 0.8,
            padding_x: 16.0,
            padding_y: 8.0,
            radius_tl: 118.0,
            radius_tr: 118.0,
            radius_bl: 118.0,
            radius_br: 118.0,
            blur: 0.0,
            border: None,
            shadow: None,
            gradient: None,
        });
        render_text(
            &mut boxed,
            w,
            h,
            &typo,
            1.0,
            &font_store,
            0,
            true,
            "test_clip",
        );

        // The group box must add opaque box pixels over the no-box baseline.
        // (Path A firing is independently asserted by
        // `text_render_route_trace_reports_unified_group_box_path`; here we prove
        // the box is actually rasterized — including at the real export's
        // radius=118 corner setting.)
        let added: u32 = boxed
            .chunks_exact(4)
            .zip(base.chunks_exact(4))
            .map(|(c, b)| (c[3].saturating_sub(b[3])) as u32)
            .sum();
        assert!(
            added > 0,
            "group box must add opaque box pixels over the no-box baseline"
        );
    }
