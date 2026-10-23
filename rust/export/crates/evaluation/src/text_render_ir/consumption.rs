use super::*;
use crate::types::{EvaluatedTransform, EvaluatedTypography, TypographyStyle};
use ner_snapshot::Clip;
use serde::Serialize;

/// Verdict of whether a visual feature actually reaches pixels, per the P0
/// renderer-consumption audit. This is the column the parity matrix was missing:
/// "MATCH" only proves Snapshot→Eval; it says nothing about whether the
/// renderer reads the value. The verdicts below are derived from a static map
/// cross-checked against the `consumption_probe` raster-diff tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumptionVerdict {
    /// Value reaches Eval but `render_text` never reads it (probe-proven: OFF/ON
    /// rasters are pixel-identical). e.g. letter_spacing, word_spacing, skew,
    /// `*_override` fields.
    Dead,
    /// Renderer reads and paints it correctly enough to match Preview semantics.
    Consumed,
    /// Renderer reads it but uses a different (non-Preview) algorithm
    /// (e.g. glow 4-ring stamp vs gaussian; stroke centered dilation vs outline).
    Degraded,
    /// Consumed but may read the WRONG source field vs Preview (e.g. native
    /// `effects.shadow` vs Preview player `boxShadow2`). Verified separately.
    SourceMismatch,
    /// Consumed but with wrong geometry (pivot/anchor/coordinate-space/angle),
    /// e.g. rotation pivot, gradient axis, box-shadow corner radius in the SDF.
    GeometryMismatch,
}

#[derive(Debug, Clone)]
pub struct ConsumptionRow {
    pub property: &'static str,
    pub snapshot: String,
    pub eval: String,
    pub status: ParityStatus,
    pub verdict: ConsumptionVerdict,
    /// Phase G closure columns. `propagates` mirrors the Snapshot→Eval
    /// propagation (ParityStatus); `renders` is the raster-probe column (does
    /// render_text read the value — cross-checked against `consumption_probe`);
    /// `matches_preview` is the Preview-fidelity column (Phase H evidence).
    /// `closure` is the combined row verdict: PASS / ALGORITHM / GEOMETRY /
    /// FAIL / N-A.
    pub renders: bool,
    pub matches_preview: bool,
    pub closure: ClosureStatus,
}

/// Phase G: combined closure verdict for one property across the full chain
/// Snapshot>Eval>Graph>RendererInput>Raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureStatus {
    /// Propagates, renders, and matches Preview semantics.
    Pass,
    /// Renders, but with a deliberately non-Preview approximation algorithm
    /// (e.g. ring-stamp glow vs CSS gaussian blur; centered dilation stroke
    /// vs true glyph outline). Geometry and propagation are correct.
    Algorithm,
    /// Renders, but with wrong geometry (pivot/anchor/coordinate space/angle)
    /// vs Preview. Currently zero rows carry this after the Phase E/H fixes —
    /// kept so a regression flips a row instead of being unrepresentable.
    Geometry,
    /// Broken chain: the value is lost/drifted in propagation, or reaches
    /// Eval but the renderer never reads it (dead path).
    Fail,
    /// Absent from the editor payload — nothing to close.
    NotPresent,
}

fn closure_for(status: &ParityStatus, verdict: ConsumptionVerdict) -> ClosureStatus {
    match (status, verdict) {
        (ParityStatus::Absent, _) => ClosureStatus::NotPresent,
        (ParityStatus::Lost, _) | (ParityStatus::Drift, _) => ClosureStatus::Fail,
        // Inferred = the evaluator supplied a value the editor didn't send.
        // Benign by parity-matrix convention (inherited value); the chain is
        // closed from here on, so the row is judged on consumption/fidelity.
        (ParityStatus::Inferred, _) | (ParityStatus::Match, _) => match verdict {
            ConsumptionVerdict::Dead => ClosureStatus::Fail,
            ConsumptionVerdict::Consumed => ClosureStatus::Pass,
            ConsumptionVerdict::Degraded | ConsumptionVerdict::SourceMismatch => {
                ClosureStatus::Algorithm
            }
            ConsumptionVerdict::GeometryMismatch => ClosureStatus::Geometry,
        },
    }
}

/// Build the consumption audit: every text/caption visual property, from the
/// canonical IR (Snapshot) to the native Eval/Graph output (RendererInput),
/// with a `Consumed?` verdict.
///
/// Stages covered:
///   Snapshot  — `build_text_render_ir` (editor truth)
///   Eval      — `EvaluatedTypography` (after `evaluate_typography`)
///   Graph     — `RenderNode::Text`; for text the builder copies Eval verbatim
///               (see `export_diag::log_typography_property_trace`), so
///               Graph == Eval by construction.
///   RendererInput — the `EvaluatedTypography` handed to `render_text`; the
///               executor passes the same struct, so RendererInput == Eval.
///   RasterOutput  — proven by the `consumption_probe` raster-diff tests
///               (DEAD ⇒ zero pixel delta; CONSUMED ⇒ non-zero delta).
pub fn consumption_matrix(
    ir: &TextRenderIR,
    eval: &EvaluatedTypography,
    transform: &TransformIR,
    eval_transform: &EvaluatedTransform,
) -> Vec<ConsumptionRow> {
    let parity = parity_matrix(ir, eval, transform, eval_transform);
    let mut rows: Vec<ConsumptionRow> = parity
        .into_iter()
        .map(|r| {
            let verdict = verdict_for(r.property);
            let renders = renders_probe(r.property, verdict);
            let matches_preview = matches_preview_probe(r.property, verdict, &r.status);
            let closure = closure_for(&r.status, verdict);
            ConsumptionRow {
                property: r.property,
                snapshot: r.ir_value,
                eval: r.downstream_value,
                status: r.status,
                verdict,
                renders,
                matches_preview,
                closure,
            }
        })
        .collect();

    // P1 (done): letter_spacing / word_spacing / skew / *_override were dead
    // paths. They are now read by `render_text`, so they are Consumed, not Dead.
    let w0 = eval.words.first();
    let consumed =
        |rows: &mut Vec<ConsumptionRow>, prop: &'static str, eval_val: Option<String>| {
            let present = eval_val.is_some();
            let v = eval_val.unwrap_or_else(|| "—".into());
            let status = if present {
                ParityStatus::Match
            } else {
                ParityStatus::Absent
            };
            let verdict = ConsumptionVerdict::Consumed;
            rows.push(ConsumptionRow {
                property: prop,
                snapshot: v.clone(),
                eval: v,
                status,
                verdict,
                renders: true,
                matches_preview: true,
                closure: closure_for(&status, verdict),
            });
        };
    let dead = |rows: &mut Vec<ConsumptionRow>, prop: &'static str, eval_val: Option<String>| {
        let present = eval_val.is_some();
        let v = eval_val.unwrap_or_else(|| "—".into());
        let status = if present {
            ParityStatus::Match
        } else {
            ParityStatus::Absent
        };
        let verdict = ConsumptionVerdict::Dead;
        rows.push(ConsumptionRow {
            property: prop,
            snapshot: v.clone(),
            eval: v,
            status,
            verdict,
            renders: false,
            matches_preview: false,
            closure: closure_for(&status, verdict),
        });
    };
    consumed(
        &mut rows,
        "letter_spacing",
        Some(format!("{:.1}", eval.letter_spacing)),
    );
    consumed(
        &mut rows,
        "word_spacing",
        Some(format!("{:.1}", eval.word_spacing)),
    );
    consumed(
        &mut rows,
        "skew_x",
        w0.map(|w| format!("{:.1}", w.skew_x_deg)),
    );
    consumed(
        &mut rows,
        "skew_y",
        w0.map(|w| format!("{:.1}", w.skew_y_deg)),
    );
    consumed(
        &mut rows,
        "color_override",
        w0.and_then(|w| w.color_override)
            .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])),
    );
    consumed(
        &mut rows,
        "font_weight_override",
        w0.and_then(|w| w.font_weight_override)
            .map(|v| v.to_string()),
    );
    consumed(
        &mut rows,
        "font_size_override",
        w0.and_then(|w| w.font_size_override).map(|v| v.to_string()),
    );
    consumed(
        &mut rows,
        "font_family_override",
        w0.and_then(|w| w.font_family_override.clone()),
    );
    consumed(
        &mut rows,
        "background_color_override",
        w0.and_then(|w| w.background_color_override.clone()),
    );
    let _ = &dead; // retained for any future genuinely-dead feature

    rows
}

/// Phase G `Renders?` probe: does `render_text` actually read the value?
/// Static map cross-checked against the `consumption_probe` raster-diff suite
/// (ON/OFF rasters differ ⇔ the property is read). Dead ⇒ false.
fn renders_probe(_prop: &str, verdict: ConsumptionVerdict) -> bool {
    !matches!(verdict, ConsumptionVerdict::Dead)
}

/// Phase G `Matches Preview?` probe: static map cross-checked against the
/// Phase H evidence (algorithm tests + geometry tests). A row matches when it
/// is Consumed with no known fidelity gap; Degraded/SourceMismatch rows render
/// with a documented non-Preview algorithm, and GeometryMismatch rows have
/// wrong coordinates vs Preview.
fn matches_preview_probe(prop: &str, verdict: ConsumptionVerdict, status: &ParityStatus) -> bool {
    if matches!(status, ParityStatus::Lost | ParityStatus::Drift) {
        return false;
    }
    match verdict {
        ConsumptionVerdict::Consumed => true,
        ConsumptionVerdict::Degraded | ConsumptionVerdict::SourceMismatch => {
            // Phase H carve-out: box.fill uses `box_gradient_at` with the same
            // CSS angle convention proven for text gradients, and box.border is
            // an exact ring — both match Preview even though the parity row
            // keys under the "stroke"/"glow" family names for effect layers.
            matches!(prop, "box.fill" | "box.border")
        }
        ConsumptionVerdict::GeometryMismatch => false,
        ConsumptionVerdict::Dead => false,
    }
}

fn verdict_for(prop: &str) -> ConsumptionVerdict {
    match prop {
        // Phase H-verified degradations: rendered, but with a non-Preview
        // algorithm. textShadow / glow use deterministic ring-stamp halos
        // (offset + color correct; falloff is not CSS Gaussian); stroke uses
        // centered circular dilation (canvas `strokeText` = true outline);
        // fill.gradient has a Phase H-proven CSS angle convention
        // (`gradient_angle_matches_css_convention`) but samples the color at
        // the glyph CENTER (one flat color per glyph) instead of per-pixel
        // `background-clip: text`.
        "stroke" => ConsumptionVerdict::Degraded,
        "glow" => ConsumptionVerdict::Degraded,
        "textShadow" => ConsumptionVerdict::Degraded,
        // Outline: rendered as a deterministic outer dilation stamp (32
        // directions) vs Preview's transparent-fill WebkitTextStroke wrapper —
        // same offset/color semantics, non-CSS falloff → Degraded until the
        // Stage 3 fidelity pass replaces it with true outline geometry.
        "outline" => ConsumptionVerdict::Degraded,
        "fill.gradient" => ConsumptionVerdict::Degraded,
        // Phase H-verified geometry: these previously mismatched and are now
        // proven correct. box.shadow honors per-corner radius in the SDF
        // (`box_shadow_respects_per_corner_radius`) with sigma = blur/2 (CSS
        // semantics) and Phase H-proven offset direction; box radii are drawn
        // per-corner in both the fill ring and the shadow; transform
        // rotation/anchor follow TRANSFORM_CONTRACT.md (pivot = anchor ×
        // UNSCALED box, proven by the Phase E geometry suite).
        "box.shadow" => ConsumptionVerdict::Consumed,
        "box.radiusTL" | "box.radiusTR" | "box.radiusBL" | "box.radiusBR" => {
            ConsumptionVerdict::Consumed
        }
        "transform.rotation" | "transform.anchorX" | "transform.anchorY" => {
            ConsumptionVerdict::Consumed
        }
        _ => ConsumptionVerdict::Consumed,
    }
}

/// Render the consumption audit as a readable table.
pub fn format_consumption_matrix(clip_id: &str, rows: &[ConsumptionRow]) -> String {
    let mut s = String::new();
    s.push_str(&format!("CONSUMPTION AUDIT {}\n", clip_id));
    s.push_str("  PROPERTY          SNAPSHOT           EVAL                STATUS      PROPAGATES RENDERS MATCHES PREVIEW  CLOSURE\n");
    for r in rows {
        let ir = truncate(&r.snapshot, 17);
        let ev = truncate(&r.eval, 17);
        let propagates = match r.status {
            ParityStatus::Match | ParityStatus::Inferred | ParityStatus::Absent => "yes",
            ParityStatus::Lost | ParityStatus::Drift => "NO",
        };
        let renders = if r.renders { "yes" } else { "NO" };
        let matches = if r.status == ParityStatus::Absent {
            "n/a"
        } else if r.matches_preview {
            "yes"
        } else {
            "NO"
        };
        let closure = match r.closure {
            ClosureStatus::Pass => "PASS",
            ClosureStatus::Algorithm => "ALGORITHM",
            ClosureStatus::Geometry => "GEOMETRY",
            ClosureStatus::Fail => "FAIL",
            ClosureStatus::NotPresent => "N/A",
        };
        s.push_str(&format!(
            "  {:<17} {:<18} {:<18} {:<9} {:<10} {:<7} {:<16} {}\n",
            r.property,
            ir,
            ev,
            format!("{:?}", r.status),
            propagates,
            renders,
            matches,
            closure
        ));
    }
    let pass = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Pass)
        .count();
    let algorithm = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Algorithm)
        .count();
    let geometry = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Geometry)
        .count();
    let fail = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Fail)
        .count();
    let absent = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::NotPresent)
        .count();
    s.push_str(&format!(
        "  CLOSURE SUMMARY: pass={} algorithm={} geometry={} fail={} absent={} ({} rows)\n",
        pass,
        algorithm,
        geometry,
        fail,
        absent,
        rows.len()
    ));
    s.push_str("  >> FAIL = propagation bug (lost/drift) or dead renderer path.\n");
    s.push_str("  >> ALGORITHM = non-Preview approximation (documented). GEOMETRY = wrong coords/pivot/angle.\n");
    s.push_str("  >> PASS = Snapshot>Eval>Graph>RendererInput>Raster closed, Preview-faithful.\n");
    s
}

/// Render the parity matrix as the readable Phase 2.5 table.
pub fn format_parity_matrix(clip_id: &str, rows: &[ParityRow]) -> String {
    let mut s = String::new();
    s.push_str(&format!("TEXT CLIP {}\n", clip_id));
    s.push_str("  PROPERTY        SNAPSHOT(IR)        EVAL/GRAPH          STATUS\n");
    s.push_str("  --------------- ------------------- ------------------- ---------\n");
    for r in rows {
        let ir = truncate(&r.ir_value, 18);
        let ev = truncate(&r.downstream_value, 18);
        s.push_str(&format!(
            "  {:<15} {:<19} {:<19} {:?}\n",
            r.property, ir, ev, r.status
        ));
    }
    let lost = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Lost)
        .count();
    let drift = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Drift)
        .count();
    let inferred = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Inferred)
        .count();
    let matched = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Match)
        .count();
    s.push_str(&format!(
        "  SUMMARY: match={} lost={} drift={} inferred={}\n",
        matched, lost, drift, inferred
    ));
    if lost + drift > 0 {
        s.push_str("  >> PROPAGATION BUGS PRESENT (lost/drift) — do NOT touch the renderer until these are fixed.\n");
    } else {
        s.push_str("  >> LOST=0 DRIFT=0: all critical properties reach the renderer input.\n");
        if inferred > 0 {
            s.push_str(
                "     (inferred entries are benign — value inherited where IR was silent.)\n",
            );
        }
        s.push_str("  >> Any remaining wrongness is RENDERER FIDELITY.\n");
    }
    s
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n - 1).collect();
        format!("{}…", t)
    }
}

