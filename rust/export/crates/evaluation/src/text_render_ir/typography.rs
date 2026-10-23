use super::types::*;
use crate::types::{
    BoxShadow, EvaluatedTransform, EvaluatedTypography, Glow, Stroke, TextGradient, TypographyStyle,
};

/// Single mapper: `TextRenderIR` → `TypographyStyle`. This is the ONLY place a
/// `TypographyStyle` is produced, and it reads nothing from `clip.details` —
/// every value derives from the IR. `parse_typography_style` now delegates
/// here, so `build_text_render_ir` is the sole resolver of editor details.
pub fn ir_to_typography_style(ir: &TextRenderIR, canvas_width: f64) -> TypographyStyle {
    let font_family = ir
        .font
        .family
        .clone()
        .unwrap_or_else(|| "Inter".to_string());
    let font_size = ir.font.size.unwrap_or(32.0);
    let font_weight = ir.font.weight.map(|w| w as f64).unwrap_or(400.0);
    let color = ir
        .color_raw
        .clone()
        .unwrap_or_else(|| "#ffffff".to_string());
    let text_align = match ir.font.alignment {
        Some(TextAlignIR::Left) => "left",
        Some(TextAlignIR::Right) => "right",
        _ => "center",
    }
    .to_string();
    let font_style = match ir.font.style {
        Some(FontStyleIR::Italic) => "italic",
        Some(FontStyleIR::Oblique) => "oblique",
        _ => "normal",
    }
    .to_string();
    let stroke = ir.stroke.as_ref().map(|s| Stroke {
        width: s.width,
        color: [s.color.0, s.color.1, s.color.2, s.color.3],
    });
    let glow = ir.glow.as_ref().map(|g| Glow {
        amount: g.amount,
        radius: g.radius,
        color: [g.color.0, g.color.1, g.color.2, g.color.3],
    });
    let text_gradient = match &ir.fill {
        // Carry the editor's gradient kind verbatim (linear | radial). The
        // renderer's gradient_color_at already implements radial sampling;
        // hardcoding "linear" here silently flattened every radial gradient.
        Some(FillIR::Gradient {
            stops, angle, kind, ..
        }) => Some(TextGradient {
            kind: kind.clone(),
            angle: *angle,
            stops: stops
                .iter()
                .map(|(pos, c)| (*pos, [c.0, c.1, c.2, c.3]))
                .collect(),
        }),
        _ => None,
    };
    let max_width = if ir.max_width > 0.0 {
        ir.max_width
    } else {
        canvas_width * 0.8
    };
    let text_decoration = if ir.decorations.underline && ir.decorations.strikethrough {
        "underline line-through"
    } else if ir.decorations.underline {
        "underline"
    } else if ir.decorations.strikethrough {
        "line-through"
    } else {
        "none"
    }
    .to_string();

    TypographyStyle {
        font_family,
        font_size,
        font_weight,
        color,
        text_align,
        background_color: ir.background_color.clone(),
        background_opacity: ir.background_opacity,
        border_radius: ir.border_radius,
        padding: ir.padding,
        box_shadow: ir.box_shadow.clone(),
        stroke,
        text_gradient,
        glow,
        // Unset spacing fields stay NaN — the sentinel the layout/canonical
        // code tests with `is_finite()` (NaN ⇒ "use the resolved default",
        // 0.0 ⇒ "explicitly zero"). Collapsing to 0.0 silently turned an
        // unset `lineHeight` into a zero-height layout.
        letter_spacing: ir.font.letter_spacing.unwrap_or(f64::NAN),
        line_height: ir.font.line_height.unwrap_or(f64::NAN),
        font_style,
        text_transform: ir.text_transform.clone(),
        text_decoration,
        word_spacing: ir.font.word_spacing.unwrap_or(f64::NAN),
        word_break: ir.word_break.clone(),
        writing_mode: ir.writing_mode.clone(),
        max_width,
        stroke_layers: ir.stroke_layers.clone(),
        glow_layers: ir.glow_layers.clone(),
        shadow_layers: ir.shadow_layers.clone(),
        outline_layers: ir.outline_layers.clone(),
        background_gradient: ir.background_gradient.clone(),
    }
}

