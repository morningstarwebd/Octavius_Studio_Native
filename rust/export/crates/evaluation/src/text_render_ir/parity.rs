use super::*;
use crate::types::{EvaluatedTransform, EvaluatedTypography, TypographyStyle};
use ner_snapshot::Clip;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ParityStatus {
    /// Present and identical in IR (editor truth) and the native Eval/Graph
    /// (renderer input). Any remaining visual wrongness is RENDERER FIDELITY.
    Match,
    /// Present in IR but lost downstream (PROPAGATION BUG — never reached renderer).
    Lost,
    /// Present in IR, downstream produced a value but it differs (PROPAGATION BUG,
    /// usually a default substituted for the editor's value).
    Drift,
    /// Absent in IR (editor didn't send it) but the native layer produced a value
    /// anyway — i.e. the evaluator INFERRED/DEFAULTED. This is the inverse
    /// propagation bug (e.g. editor omitted fontWeight, eval shows 400/regular).
    Inferred,
    /// Absent in both (editor didn't send it, native didn't invent it).
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParityRow {
    pub property: &'static str,
    pub ir_value: String,
    pub downstream_value: String,
    pub status: ParityStatus,
}

fn cmp_opt_f64(ir: Option<f64>, dn: Option<f64>, eps: f64) -> ParityStatus {
    match (ir, dn) {
        (None, _) => ParityStatus::Absent,
        (Some(_), None) => ParityStatus::Lost,
        (Some(a), Some(b)) if (a - b).abs() <= eps => ParityStatus::Match,
        (Some(_), Some(_)) => ParityStatus::Drift,
    }
}

/// Build the per-property parity rows for one clip: IR (editor truth) vs the
/// evaluated typography produced by the native Evaluator. The caller feeds the
/// result into the export diagnostic, which FAILS on any `Lost`/`Drift`.
pub fn parity_rows(
    ir: &TextRenderIR,
    eval_font_weight: Option<u16>,
    eval_font_style: Option<FontStyleIR>,
    eval_has_glow: bool,
    eval_has_stroke: bool,
    eval_has_shadow: bool,
    eval_box_padding_x: Option<f64>,
    eval_box_padding_y: Option<f64>,
    eval_box_radius_tl: Option<f64>,
    eval_box_opacity: Option<f64>,
) -> Vec<ParityRow> {
    let mut rows = Vec::new();
    rows.push(ParityRow {
        property: "font.weight",
        ir_value: fmt_opt(ir.font.weight.map(|w| w as f64)),
        downstream_value: fmt_opt(eval_font_weight.map(|w| w as f64)),
        status: match (ir.font.weight, eval_font_weight) {
            (None, _) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        },
    });
    rows.push(ParityRow {
        property: "font.style",
        ir_value: fmt_opt(ir.font.style.map(|s| match s {
            FontStyleIR::Regular => 0.0,
            FontStyleIR::Italic => 1.0,
            FontStyleIR::Oblique => 2.0,
        })),
        downstream_value: fmt_opt(eval_font_style.map(|s| match s {
            FontStyleIR::Regular => 0.0,
            FontStyleIR::Italic => 1.0,
            FontStyleIR::Oblique => 2.0,
        })),
        status: match (ir.font.style, eval_font_style) {
            (None, _) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        },
    });
    rows.push(ParityRow {
        property: "glow",
        ir_value: if ir.glow.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_glow {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.glow.is_some(), eval_has_glow) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "stroke",
        ir_value: if ir.stroke.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_stroke {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.stroke.is_some(), eval_has_stroke) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "shadow",
        ir_value: if ir.shadow.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_shadow {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.shadow.is_some(), eval_has_shadow) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "box.paddingX",
        ir_value: fmt_opt(ir.r#box.padding_x),
        downstream_value: fmt_opt(eval_box_padding_x),
        status: cmp_opt_f64(ir.r#box.padding_x, eval_box_padding_x, 0.01),
    });
    rows.push(ParityRow {
        property: "box.paddingY",
        ir_value: fmt_opt(ir.r#box.padding_y),
        downstream_value: fmt_opt(eval_box_padding_y),
        status: cmp_opt_f64(ir.r#box.padding_y, eval_box_padding_y, 0.01),
    });
    rows.push(ParityRow {
        property: "box.radiusTL",
        ir_value: fmt_opt(ir.r#box.radius_tl),
        downstream_value: fmt_opt(eval_box_radius_tl),
        status: cmp_opt_f64(ir.r#box.radius_tl, eval_box_radius_tl, 0.01),
    });
    rows.push(ParityRow {
        property: "box.opacity",
        ir_value: fmt_opt(Some(ir.r#box.opacity)),
        downstream_value: fmt_opt(eval_box_opacity),
        status: cmp_opt_f64(Some(ir.r#box.opacity), eval_box_opacity, 0.01),
    });
    rows
}

fn fmt_opt(v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(f) => format!("{:.2}", f),
    }
}

/// Produce a human-readable TextRenderIR contract report for one clip. Used by
/// the export diagnostic to FAIL loudly (instead of silently defaulting) when
/// the editor omitted a required property.
pub fn contract_report(clip: &Clip) -> String {
    let ir = build_text_render_ir(clip);
    let errors = validate_text_render_ir(&ir);
    let mut s = String::new();
    if errors.is_empty() {
        s.push_str("  [OK] TextRenderIR contract satisfied (no inference)\n");
    } else {
        s.push_str(&format!(
            "  [FAIL] {} TextRenderIR contract error(s):\n",
            errors.len()
        ));
        for e in &errors {
            s.push_str(&format!("    - {}: {}\n", e.property, e.reason));
        }
    }
    s.push_str(&format!(
        "  font.family={:?} weight={:?} style={:?} fill={:?}\n",
        ir.font.family, ir.font.weight, ir.font.style, ir.fill
    ));
    s.push_str(&format!(
        "  box.enabled={} opacity={:.2} padding=({}, {}) border={:?}\n",
        ir.r#box.enabled,
        ir.r#box.opacity,
        fmt_opt(ir.r#box.padding_x),
        fmt_opt(ir.r#box.padding_y),
        ir.r#box
            .border
            .as_ref()
            .map(|b| format!("{:.1}px", b.width))
            .unwrap_or_else(|| "none".into())
    ));
    s.push_str(&format!(
        "  box.radius tl={:?} tr={:?} bl={:?} br={:?} shadow={:?}\n",
        fmt_opt(ir.r#box.radius_tl),
        fmt_opt(ir.r#box.radius_tr),
        fmt_opt(ir.r#box.radius_bl),
        fmt_opt(ir.r#box.radius_br),
        ir.r#box.shadow.is_some()
    ));
    s.push_str(&format!(
        "  glow={:?} stroke={:?} textShadow={:?} words={}\n",
        ir.glow.is_some(),
        ir.stroke.is_some(),
        ir.shadow.is_some(),
        ir.words.len()
    ));
    s
}

/// Build the full Phase 2.5 parity matrix: every text/caption visual property,
/// from the canonical IR (editor truth) to the native Eval/Graph output (the
/// renderer input). This is what separates propagation bugs (LOST/DRIFT/INFERRED)
/// from renderer-fidelity bugs (MATCH but still wrong pixels).
/// Build an `EvaluatedTransform` from the canonical `TransformIR` so callers
/// that only have the IR (no full `EvaluatedClip`) can still feed the parity
/// matrix's Eval column. Used by unit tests where IR == Eval by construction.
pub(crate) fn eval_transform_from_ir(t: &TransformIR) -> EvaluatedTransform {
    EvaluatedTransform {
        x: t.x,
        y: t.y,
        scale_x: t.scale_x,
        scale_y: t.scale_y,
        rotate: t.rotation,
        anchor_x: t.anchor_x,
        anchor_y: t.anchor_y,
        width: 0.0,
        height: 0.0,
        flip_x: t.flip_x,
        flip_y: t.flip_y,
    }
}

pub fn parity_matrix(
    ir: &TextRenderIR,
    eval: &EvaluatedTypography,
    transform: &TransformIR,
    eval_transform: &EvaluatedTransform,
) -> Vec<ParityRow> {
    let mut rows: Vec<ParityRow> = Vec::new();

    let ir_hex = |fill: &Option<FillIR>| -> Option<String> {
        match fill {
            Some(FillIR::Solid(c)) => {
                Some(format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3))
            }
            Some(FillIR::Gradient { .. }) => Some("gradient".into()),
            None => None,
        }
    };

    let eval_hex = |s: &str| -> Option<String> {
        parse_color(s)
            .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3))
            .or_else(|| {
                if s.is_empty() {
                    None
                } else {
                    Some(s.to_string())
                }
            })
    };
    let box_ = eval.caption_group_box.as_ref();

    let mut add = |property: &'static str, ir_val: Option<String>, eval_val: Option<String>| {
        let status = match (ir_val.as_ref(), eval_val.as_ref()) {
            (None, None) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (None, Some(_)) => ParityStatus::Inferred,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        };
        rows.push(ParityRow {
            property,
            ir_value: ir_val.unwrap_or_else(|| "—".into()),
            downstream_value: eval_val.unwrap_or_else(|| "—".into()),
            status,
        });
    };

    // ── Typography ──
    add(
        "font.family",
        ir.font.family.clone(),
        Some(eval.font_family.clone()),
    );
    add(
        "font.weight",
        ir.font.weight.map(|w| w.to_string()),
        Some(eval.font_weight.to_string()),
    );
    add(
        "font.style",
        ir.font.style.map(|s| match s {
            FontStyleIR::Regular => "regular".into(),
            FontStyleIR::Italic => "italic".into(),
            FontStyleIR::Oblique => "oblique".into(),
        }),
        Some(eval.font_style.clone()),
    );
    add(
        "font.size",
        ir.font.size.map(|s| format!("{:.1}", s)),
        Some(format!("{:.1}", eval.font_size)),
    );

    // ── Fill ──
    // When the fill is a gradient, the solid `fill.color` is superseded by
    // `text_gradient` (the renderer never paints the solid color). The renderer
    // reads `word_gradient`/`text_gradient`, validated by the `fill.gradient`
    // row below. So a gradient fill must NOT flag the solid color as drift.
    let ir_is_gradient = matches!(ir.fill, Some(FillIR::Gradient { .. }));
    if !ir_is_gradient {
        add("fill.color", ir_hex(&ir.fill), eval_hex(&eval.color));
    }
    add(
        "fill.gradient",
        match &ir.fill {
            Some(FillIR::Gradient { kind, .. }) => Some(format!("gradient:{kind}")),
            _ => None,
        },
        // Eval side: text_gradient carries the kind verbatim (linear|radial);
        // background/word gradients are still "gradient" (presence). Comparing
        // the kind catches the hardcoded-"linear" flatten regression.
        match eval.text_gradient.as_ref() {
            Some(g) => Some(format!("gradient:{}", g.kind)),
            None if eval.background_gradient.is_some()
                || eval.words.iter().any(|w| w.word_gradient.is_some()) =>
            {
                Some("gradient".into())
            }
            _ => None,
        },
    );

    // ── Decorations ──
    add(
        "underline",
        if ir.decorations.underline {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.underline) {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "strikethrough",
        if ir.decorations.strikethrough {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.strikethrough) {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Glyph effects (clip-level; per-word overrides checked separately) ──
    add(
        "textShadow",
        // IR side: legacy `textShadow` family (ir.shadow) OR modern
        // `effects.shadow` layers (glyph_shadow_layers) — both feed per-word
        // `word_shadow`. Counting only `ir.shadow` made effects.shadow look
        // like an eval-invented shadow (false INFERRED).
        if ir.shadow.is_some() || !ir.glyph_shadow_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.word_shadow.is_some()) {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "glow",
        if ir.glow.is_some() || !ir.glow_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.glow.is_some()
            || !eval.glow_layers.is_empty()
            || eval.words.iter().any(|w| w.word_glow.is_some())
        {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "stroke",
        if ir.stroke.is_some() || !ir.stroke_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.stroke.is_some()
            || !eval.stroke_layers.is_empty()
            || eval.words.iter().any(|w| w.word_stroke.is_some())
        {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "outline",
        if !ir.outline_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if !eval.outline_layers.is_empty() || eval.words.iter().any(|w| w.outline.is_some()) {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Group box ──
    add(
        "box.enabled",
        Some(if ir.r#box.enabled {
            "true".into()
        } else {
            "false".into()
        }),
        Some(if box_.is_some() {
            "true".into()
        } else {
            "false".into()
        }),
    );
    add(
        "box.fill",
        ir_hex(&ir.r#box.fill),
        box_.map(|b| {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                b.color[0], b.color[1], b.color[2], b.color[3]
            )
        }),
    );
    add(
        "box.opacity",
        if ir.r#box.enabled {
            Some(format!("{:.2}", ir.r#box.opacity))
        } else {
            None
        },
        box_.map(|b| format!("{:.2}", b.opacity)),
    );
    add(
        "box.paddingX",
        ir.r#box.padding_x.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.padding_x)),
    );
    add(
        "box.paddingY",
        ir.r#box.padding_y.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.padding_y)),
    );
    add(
        "box.radiusTL",
        ir.r#box.radius_tl.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_tl)),
    );
    add(
        "box.radiusTR",
        ir.r#box.radius_tr.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_tr)),
    );
    add(
        "box.radiusBL",
        ir.r#box.radius_bl.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_bl)),
    );
    add(
        "box.radiusBR",
        ir.r#box.radius_br.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_br)),
    );
    add(
        "box.border",
        ir.r#box.border.as_ref().map(|b| format!("{:.1}", b.width)),
        box_.and_then(|b| b.border.as_ref())
            .map(|b| format!("{:.1}", b.width)),
    );
    add(
        "box.shadow",
        if ir.r#box.shadow.is_some() {
            Some("set".into())
        } else {
            None
        },
        if box_.and_then(|b| b.shadow.as_ref()).is_some() {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Per-word override (word 0) ──
    if let (Some(iw), Some(ew)) = (ir.words.first(), eval.words.first()) {
        add(
            "word[0].fill",
            ir_hex(&iw.fill),
            eval_hex(&ew.color).or_else(|| {
                ew.color_override
                    .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]))
            }),
        );
        add(
            "word[0].weight",
            iw.font
                .as_ref()
                .and_then(|f| f.weight.map(|w| w.to_string())),
            Some(ew.font_weight.to_string()),
        );
        add(
            "word[0].style",
            iw.font.as_ref().and_then(|f| {
                f.style.map(|s| match s {
                    FontStyleIR::Regular => "regular".into(),
                    FontStyleIR::Italic => "italic".into(),
                    FontStyleIR::Oblique => "oblique".into(),
                })
            }),
            Some(ew.font_style.clone()),
        );
        add(
            "word[0].boxOverride",
            if iw.box_override.is_some() {
                Some("set".into())
            } else {
                None
            },
            if ew.word_box.is_some() {
                Some("set".into())
            } else {
                None
            },
        );
    }

    // ── Transform ──
    // Snapshot column = IR transform (resolved directly from the editor
    // `clip.details`, the raw requested value). Eval column = the EvaluatedClip
    // transform that ACTUALLY drives geometry (after keyframe animation), i.e.
    // what the builder feeds the RenderGraph Transform node and what the GPU
    // executor applies. Comparing these two surfaces scale/anchor/rotation drift
    // between the requested transform and the geometry that is really built — a
    // prior bug masked this by comparing the IR against itself (always Match).
    add(
        "transform.x",
        Some(format!("{:.1}", transform.x)),
        Some(format!("{:.1}", eval_transform.x)),
    );
    add(
        "transform.y",
        Some(format!("{:.1}", transform.y)),
        Some(format!("{:.1}", eval_transform.y)),
    );
    add(
        "transform.scale",
        Some(format!("{:.3}", transform.scale_x)),
        Some(format!("{:.3}", eval_transform.scale_x)),
    );
    add(
        "transform.rotation",
        Some(format!("{:.1}", transform.rotation)),
        Some(format!("{:.1}", eval_transform.rotate)),
    );
    add(
        "transform.anchorX",
        Some(format!("{:.2}", transform.anchor_x)),
        Some(format!("{:.2}", eval_transform.anchor_x)),
    );
    add(
        "transform.anchorY",
        Some(format!("{:.2}", transform.anchor_y)),
        Some(format!("{:.2}", eval_transform.anchor_y)),
    );
    add(
        "transform.flipX",
        Some(transform.flip_x.to_string()),
        Some(eval_transform.flip_x.to_string()),
    );
    add(
        "transform.flipY",
        Some(transform.flip_y.to_string()),
        Some(eval_transform.flip_y.to_string()),
    );

    // When the fill is a gradient, emit the (benign) superseded solid-color row
    // as Match. The gradient itself is validated by the `fill.gradient` row.
    if ir_is_gradient {
        rows.push(ParityRow {
            property: "fill.color",
            ir_value: "gradient".into(),
            downstream_value: eval_hex(&eval.color).unwrap_or_else(|| "—".into()),
            status: ParityStatus::Match,
        });
    }

    rows
}

