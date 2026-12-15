use ner_snapshot::{Clip, ProjectState};

use crate::types::*;

pub fn evaluate_typography(
    project: &ProjectState,
    clip: &Clip,
    ctx: &FrameContext,
    transform: &EvaluatedTransform,
) -> Option<EvaluatedTypography> {
    let text = clip
        .details
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if text.is_empty() {
        return None;
    }

    let canvas_width = project.width as f64;
    let canvas_height = project.height as f64;

    // Single source of truth: build the canonical IR once. Every visual value
    // downstream derives from it — no second parse of `clip.details`.
    let ir = crate::text_render_ir::build_text_render_ir(clip);

    // Single shared layout engine (TRANSFORM_CONTRACT.md §3/§5): `build_layout`
    // measures into the content box, places its top-left at the object's
    // position, and resolves the immutable LayoutResult (box, pivot, baseline,
    // bounds, line metrics, layout hash) exactly once.
    let built = match ctx.measurer.as_deref() {
        Some(measurer) => crate::typography_eval::build_layout(
            clip,
            canvas_width,
            canvas_height,
            transform,
            measurer,
            ctx.time_ms,
            ctx.fps,
        ),
        None => crate::typography_eval::build_layout(
            clip,
            canvas_width,
            canvas_height,
            transform,
            &crate::types::HeuristicTextMeasurer,
            ctx.time_ms,
            ctx.fps,
        ),
    };

    let mut words = built.words;
    let layout = built.layout;
    let style = crate::text_render_ir::ir_to_typography_style(&ir, canvas_width);
    // Clip-level container background for ALL modes (caption boxed modes AND
    // plain text). Preview draws one continuous box around the whole text run
    // ("text run background"), not one per word — so plain text now resolves onto
    // the same unified group-box path as captions. `resolve_text_group_box`
    // returns None when any word carries its own background override, preserving
    // per-word backgrounds for caption word-highlight behavior.
    // A per-word background override (Preview word-highlight) lives in the
    // `wordBoxes` / `wordBackgrounds` detail objects — the same latch
    // `typography_eval` uses to suppress per-word boxes. Critically this must
    // NOT key off `word.background_color`: `build_layout` inherits the
    // clip-level `boxColor` into every word's `background_color` (via
    // `style.background_color`), so a plain clip-level box would otherwise be
    // mistaken for a per-word override and the unified group box would be
    // suppressed — losing the single background entirely.
    let has_per_word_bg = clip
        .details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .map_or(false, |o| !o.is_empty())
        || clip
            .details
            .get("wordBackgrounds")
            .and_then(|v| v.as_object())
            .map_or(false, |o| !o.is_empty());
    let mut caption_group_box = crate::word_resolve::resolve_text_group_box(
        clip,
        (style.background_color.as_deref(), style.background_opacity),
        has_per_word_bg,
    );
    // `resolve_text_group_box` attaches a per-word-scoped `boxShadow2` shadow
    // when present. For a clip-level unified box the box shadow comes from the
    // editor's BOX-shadow sources (`boxShadow2` / legacy `boxShadow`) only —
    // collected into `style.shadow_layers`. `effects.shadow` is the editor's
    // TEXT Shadow control and must never land on the box (glyph shadows are
    // applied below via `glyph_shadow_layers`).
    if let Some(gb) = caption_group_box.as_mut() {
        if gb.shadow.is_none() {
            gb.shadow = style.shadow_layers.first().cloned();
        }
    }
    // Hard invariant (Text/Caption Render Contract §2): a unified clip-level
    // group box and per-word boxes are mutually exclusive. When the group box is
    // active and no word carries its own background override, EVERY
    // `WordLayout.word_box` MUST be `None` — the group box is the single source
    // of truth for background/border/padding/radius/shadow. Enforced at the
    // MODEL level (not only the renderer) so the diagnostic trace can never
    // report both `caption_group_box` and inherited per-word boxes at once.
    // This covers the plain-text path (`layout_with_style_full` unconditionally
    // resolves a per-word box from the inherited `boxColor`); the caption path
    // already suppresses via `suppress_per_word_bg`, so this is idempotent there.
    if caption_group_box.is_some() && !has_per_word_bg {
        for w in words.iter_mut() {
            w.word_box = None;
        }
    }

    // Round A (consolidated): clip-level glyph shadows (word_shadow) derive
    // from the single IR, resolved once in `build_text_render_ir`. The modern
    // `effects.shadow` layers (`glyph_shadow_layers` — the editor's Text Shadow
    // control) take precedence; the legacy `textShadow` family (ir.shadow) is
    // the fallback. No second parse of `clip.details` here.
    let glyph_shadow = ir
        .glyph_shadow_layers
        .first()
        .cloned()
        .or_else(|| ir.shadow.clone());
    if let Some(ts) = &glyph_shadow {
        let shadow = BoxShadow {
            x: ts.x,
            y: ts.y,
            blur: ts.blur,
            color: [ts.color.0, ts.color.1, ts.color.2, ts.color.3],
        };
        for w in words.iter_mut() {
            if w.word_shadow.is_none() {
                w.word_shadow = Some(shadow);
            }
        }
    }

    // Resolve the final weight/style. The editor sometimes ships a single font
    // file whose PostScript name already encodes the intended weight/style
    // ("Pacifico-BoldItalic") but does NOT set details.fontWeight/fontStyle.
    // When details doesn't carry an explicit weight/style, infer it from the
    // clip's referenced font so the rasterizer requests the correct face
    // instead of collapsing everything to Regular 400.
    let explicit_weight = clip
        .details
        .get("fontWeight")
        .or_else(|| clip.details.get("font_weight"))
        .is_some();
    let explicit_style = clip.details.get("fontStyle").is_some();
    let (final_weight, final_style) = if explicit_weight && explicit_style {
        (style.font_weight, style.font_style.clone())
    } else if let Some((w, st)) = crate::typography_eval::infer_clip_font(project, clip) {
        let weight = if explicit_weight {
            style.font_weight
        } else {
            w as f64
        };
        let st = if explicit_style {
            style.font_style.clone()
        } else {
            st
        };
        (weight, st)
    } else {
        (style.font_weight, style.font_style.clone())
    };

    let canonical_words = if words.is_empty() {
        None
    } else {
        Some(crate::word_resolve::resolve_canonical_words(
            clip,
            &style,
            &words,
            ctx.time_ms,
            ctx.fps,
        ))
    };

    // ── Property trace (always-on): Evaluator stage ──
    // Record every resolved canonical property path (canonicalWord.* /
    // canonicalTypography.* / layout.*) plus per-word override inheritance
    // and animation status. Observational only — never mutates `typo`.

    let mut typo = EvaluatedTypography {
        font_family: style.font_family,
        font_size: style.font_size,
        font_weight: final_weight,
        font_style: final_style,
        color: style.color,
        text_align: style.text_align,
        background_color: style.background_color,
        background_opacity: style.background_opacity,
        border_radius: style.border_radius,
        padding: style.padding,
        box_shadow: style.box_shadow,
        stroke: style.stroke,
        text_gradient: style.text_gradient,
        glow: style.glow,
        letter_spacing: style.letter_spacing,
        line_height: style.line_height,
        text_transform: style.text_transform,
        text_decoration: style.text_decoration,
        word_spacing: style.word_spacing,
        word_break: style.word_break,
        writing_mode: style.writing_mode,
        max_width: style.max_width,
        words,
        layout,
        caption_group_box,
        canonical_words,
        dynamic: None, // filled in below by typography::animation::evaluate_dynamic
        stroke_layers: style.stroke_layers,
        glow_layers: style.glow_layers,
        shadow_layers: style.shadow_layers,
        // ALL effects.shadow layers (Preview paints every layer as a CSS
        // text-shadow on the glyphs). The single-layer `word_shadow` stamp
        // below stays for per-word-override precedence and diagnostics.
        glyph_shadow_layers: ir
            .glyph_shadow_layers
            .iter()
            .map(|ts| BoxShadow {
                x: ts.x,
                y: ts.y,
                blur: ts.blur,
                color: [ts.color.0, ts.color.1, ts.color.2, ts.color.3],
            })
            .collect(),
        outline_layers: style.outline_layers,
        background_gradient: style.background_gradient,
    };

    // ── Animation / reveal technology (gallery family + reveals) ────────────
    // Runs AFTER static layout/paint resolution so it can fold its state into
    // the renderer-independent `dynamic` channel. Caption karaoke continues to
    // flow through WordLayout.anim_* as before; this path carries the gallery
    // in/out/loop + per-word entry + reveal families.
    // TXT-024 (N6): single-producer gate. When Producer A (layout anim_*)
    // already consumed the gallery configuration, evaluate_dynamic would
    // fold the same animation a second time in the renderer. Skip it on
    // GallerySkipDynamic only; typewriter/flip channel-gap exceptions
    // (GalleryKeepDynamic) and template-fallback shapes keep Producer B
    // exactly as before (identity-valued for corpus names).
    let anim_config = crate::animation_eval::AnimationConfig::from_clip(clip);
    if !matches!(
        crate::animation_eval::gallery_route(&anim_config),
        crate::animation_eval::GalleryRoute::GallerySkipDynamic
    ) {
        crate::typography::animation::evaluate_dynamic(
            &clip.details,
            ctx.time_ms,
            clip.display.from,
            clip.display.to,
            &mut typo,
        );
    }

    // OBSERVATIONAL ONLY: dump every evaluated field at the Evaluator stage.
    // This never alters the values flowing downstream.
    if crate::diag::diag_enabled() {
        crate::diag::log_stage_rows("Evaluator", &clip.id, &crate::diag::typography_rows(&typo));
    }

    crate::diag::trace_evaluator(&clip.id, clip, &typo);
    crate::diag::trace_evaluator_word_overrides(&clip.id, clip, &typo.words);

    Some(typo)
}
