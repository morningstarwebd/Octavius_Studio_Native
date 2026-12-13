//! Sequence publish-time validation (extracted from `sequence` so the
//! adapter module stays within line limits; validation separate from
//! mutation per the module rules). Batch 5 (D4) completed canvas
//! ownership; this module carries the gate checks for every owned
//! sequence property: fps bounds, canvas bounds, negative duration,
//! zero timebase, invalid pixel aspect.

use crate::adapter::types::{Violation, ViolationSeverity};
use octavius_core::model::Project;

pub(super) fn validate_sequences(p: &Project) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (id, seq) in &p.sequences {
        if !seq.fps.is_finite() || seq.fps <= 0.0 || seq.fps > octavius_core::settings_validation::MAX_FPS {
            violations.push(Violation {
                code: "INVALID_FPS".to_string(),
                path: format!("sequence.{}.fps", id),
                message: format!("Sequence '{}' has invalid fps: {}", id, seq.fps),
                severity: ViolationSeverity::Fatal,
            });
        }
        // Batch 5 (D4): owned canvas must satisfy the P0 bounds at the
        // publication gate (mirrors settings_validation).
        {
            let (w, h) = (seq.canvas.width, seq.canvas.height);
            if w == 0
                || h == 0
                || w > octavius_core::settings_validation::MAX_CANVAS_SIDE
                || h > octavius_core::settings_validation::MAX_CANVAS_SIDE
                || u64::from(w) * u64::from(h) > octavius_core::settings_validation::MAX_CANVAS_PIXELS
            {
                violations.push(Violation {
                    code: "INVALID_CANVAS".to_string(),
                    path: format!("sequence.{}.canvas", id),
                    message: format!(
                        "Sequence '{}' has invalid canvas {}x{} (positive sides ≤ {} px, area ≤ {} px)",
                        id, w, h,
                        octavius_core::settings_validation::MAX_CANVAS_SIDE,
                        octavius_core::settings_validation::MAX_CANVAS_PIXELS,
                    ),
                    severity: ViolationSeverity::Fatal,
                });
            }
        }
        if seq.duration < 0.0 {
            violations.push(Violation {
                code: "NEGATIVE_DURATION".to_string(),
                path: format!("sequence.{}.duration", id),
                message: format!("Sequence '{}' has negative duration: {}", id, seq.duration),
                severity: ViolationSeverity::Fatal,
            });
        }
        if let Some(tb) = &seq.timebase {
            if tb.num == 0 || tb.den == 0 {
                violations.push(Violation {
                    code: "ZERO_TIMEBASE".to_string(),
                    path: format!("sequence.{}.timebase", id),
                    message: format!("Sequence '{}' has invalid zero timebase {}/{}", id, tb.num, tb.den),
                    severity: ViolationSeverity::Fatal,
                });
            }
        }
        if let Some(pa) = &seq.pixel_aspect {
            if pa.num == 0
                || pa.den == 0
                || pa.num > octavius_core::settings_validation::MAX_PAR_COMPONENT
                || pa.den > octavius_core::settings_validation::MAX_PAR_COMPONENT
            {
                violations.push(Violation {
                    code: "ZERO_PIXEL_ASPECT".to_string(),
                    path: format!("sequence.{}.pixel_aspect", id),
                    message: format!("Sequence '{}' has invalid pixel aspect {}/{}", id, pa.num, pa.den),
                    severity: ViolationSeverity::Fatal,
                });
            }
        }
    }
violations
}

