use super::types::*;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IRValidationError {
    pub property: &'static str,
    pub reason: String,
}

/// Validate required properties. Absence is an ERROR, never a silent default.
/// This is what makes "Caption white → yellow" and "Bold → Regular" impossible
/// to pass unnoticed: the export diagnostic FAILS instead of guessing.
pub fn validate_text_render_ir(ir: &TextRenderIR) -> Vec<IRValidationError> {
    let mut errors = Vec::new();
    if ir.font.family.is_none() {
        errors.push(IRValidationError {
            property: "font.family",
            reason: "editor did not emit fontFamily".into(),
        });
    }
    if ir.font.weight.is_none() {
        errors.push(IRValidationError {
            property: "font.weight",
            reason: "editor did not emit fontWeight (no Regular-400 inference allowed)".into(),
        });
    }
    if ir.font.style.is_none() {
        errors.push(IRValidationError {
            property: "font.style",
            reason: "editor did not emit fontStyle (no Regular inference allowed)".into(),
        });
    }
    if ir.fill.is_none() {
        errors.push(IRValidationError {
            property: "fill",
            reason: "editor did not emit color/fill (no #FFD700 fallback allowed)".into(),
        });
    }
    if ir.r#box.enabled && (ir.r#box.padding_x.is_none() || ir.r#box.padding_y.is_none()) {
        errors.push(IRValidationError {
            property: "box.padding",
            reason: "boxed clip did not emit boxPaddingX/Y".into(),
        });
    }
    errors
}

