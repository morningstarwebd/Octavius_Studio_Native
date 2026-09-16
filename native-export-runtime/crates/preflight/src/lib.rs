pub mod analyzer;
pub mod capability;
pub mod manifest;
pub mod validator;

pub use analyzer::analyze_project_requirements;
pub use capability::{
    Capability, CapabilityRegistry, CapabilityReport, MaskType, TypographyFeature,
};
pub use manifest::{BrowserFeatureManifest, FeatureCoverage, ManifestComparison, KNOWN_LOSSES};

use ner_protocol::snapshot::ExportSnapshot;
use ner_snapshot::ProjectState;
use validator::{validate_snapshot, ValidationResult};

#[derive(Debug, Clone)]
pub struct PreflightIssue {
    pub clip_id: String,
    pub operation: String,
    pub family: String,
    pub severity: IssueSeverity,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IssueSeverity {
    Unsupported,
    Warning,
}

#[derive(Debug, Clone)]
pub struct PreflightReport {
    pub valid: bool,
    pub issues: Vec<PreflightIssue>,
    pub structural_validation: ValidationResult,
}

impl PreflightReport {
    pub fn has_blocking_issues(&self) -> bool {
        !self.structural_validation.valid
            || self
                .issues
                .iter()
                .any(|i| i.severity == IssueSeverity::Unsupported)
    }

    pub fn blocking_summary(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.structural_validation.structural_errors {
            out.push(format!("[STRUCTURAL] {}", e));
        }
        for i in &self.issues {
            if i.severity == IssueSeverity::Unsupported {
                out.push(format!(
                    "[UNSUPPORTED] clip={} operation={} family={}: {}",
                    i.clip_id, i.operation, i.family, i.detail
                ));
            }
        }
        out
    }

    pub fn warning_summary(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for w in &self.structural_validation.semantic_warnings {
            out.push(format!("[WARNING] {}", w));
        }
        for i in &self.issues {
            if i.severity == IssueSeverity::Warning {
                out.push(format!(
                    "[WARNING] clip={} operation={} family={}: {}",
                    i.clip_id, i.operation, i.family, i.detail
                ));
            }
        }
        out
    }
}

pub struct PreflightChecker {
    registry: CapabilityRegistry,
}

impl PreflightChecker {
    pub fn new(registry: CapabilityRegistry) -> Self {
        Self { registry }
    }

    pub fn with_default_registry() -> Self {
        Self {
            registry: CapabilityRegistry::with_currently_supported(),
        }
    }

    pub fn registry(&self) -> &CapabilityRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut CapabilityRegistry {
        &mut self.registry
    }

    pub fn check_snapshot(&self, snapshot: &ExportSnapshot) -> PreflightReport {
        let structural = validate_snapshot(snapshot);
        let mut issues: Vec<PreflightIssue> = Vec::new();

        for clip in &snapshot.clips {
            let clip_id = &clip.id;

            for effect in &clip.applied_effects {
                if !effect.enabled {
                    continue;
                }
                if !self.registry.is_effect_supported(&effect.kind) {
                    issues.push(PreflightIssue {
                        clip_id: clip_id.clone(),
                        operation: format!("effect:{}", effect.kind),
                        family: "effect".to_string(),
                        severity: IssueSeverity::Unsupported,
                        detail: format!(
                            "Effect '{}' (id={}) is not supported by the native renderer",
                            effect.kind, effect.id
                        ),
                    });
                }
            }

            if let Some(blend_str) = clip.details.get("blendMode").and_then(|v| v.as_str()) {
                if !self.registry.is_blend_mode_supported(blend_str) {
                    issues.push(PreflightIssue {
                        clip_id: clip_id.clone(),
                        operation: format!("blend_mode:{}", blend_str),
                        family: "blend_mode".to_string(),
                        severity: IssueSeverity::Unsupported,
                        detail: format!(
                            "Blend mode '{}' is not supported by this native runtime version",
                            blend_str
                        ),
                    });
                }
            }

            if let Some(masks) = clip.details.get("masks").and_then(|v| v.as_object()) {
                if let Some(mask_list) = masks.get("masks").and_then(|v| v.as_array()) {
                    for mask in mask_list {
                        if let Some(mask_type) = mask.get("type").and_then(|v| v.as_str()) {
                            if !matches!(
                                mask_type,
                                "oval" | "ellipse" | "rectangle" | "rect" | "custom" | "polygon"
                            ) {
                                issues.push(PreflightIssue {
                                    clip_id: clip_id.clone(),
                                    operation: format!("mask_type:{}", mask_type),
                                    family: "mask".to_string(),
                                    severity: IssueSeverity::Unsupported,
                                    detail: format!("Mask type '{}' is not recognized", mask_type),
                                });
                            } else if MaskType::from_str(mask_type).is_none() {
                                issues.push(PreflightIssue {
                                    clip_id: clip_id.clone(),
                                    operation: format!("mask:{}", mask_type),
                                    family: "mask".to_string(),
                                    severity: IssueSeverity::Warning,
                                    detail: format!(
                                        "Mask type '{}' may have limited support",
                                        mask_type
                                    ),
                                });
                            }
                        }
                    }
                }
            }

            // Capability-driven typography check: only warn when a text/caption
            // feature the clip actually uses is NOT in the supported registry.
            // The registry is the single source of truth — under-reporting there
            // previously caused a false "basic fill only" warning for every
            // text clip even though shadow/stroke/gradient/box are implemented.
            // If a feature is registered it must work (fidelity debt is tracked
            // separately via the coverage-audit `DEGRADED` status, not here).
            const ADVANCED_TYPOGRAPHY: &[(&str, TypographyFeature)] = &[
                ("boxShadow", TypographyFeature::TextShadow),
                ("boxShadow2", TypographyFeature::TextShadow),
                ("effects", TypographyFeature::TextShadow),
                ("glow", TypographyFeature::TextStroke),
                ("textGradient", TypographyFeature::GradientFill),
                ("boxBackgroundEnabled", TypographyFeature::BoxBackground),
                ("boxBlur", TypographyFeature::BackgroundBlur),
                ("backdropBlur", TypographyFeature::BackgroundBlur),
                ("boxBorderWidth", TypographyFeature::BoxBorder),
                ("wordColors", TypographyFeature::PerWordLayout),
                ("wordGlows", TypographyFeature::PerWordLayout),
                ("wordStrokes", TypographyFeature::PerWordLayout),
                ("wordShadows", TypographyFeature::PerWordLayout),
                ("animation", TypographyFeature::WordAnimation),
                ("animations", TypographyFeature::WordAnimation),
                ("wordBehavior", TypographyFeature::PerWordLayout),
            ];
            for (detail_key, feature) in ADVANCED_TYPOGRAPHY {
                if clip.details.contains_key(*detail_key)
                    && !self
                        .registry
                        .is_supported(&Capability::Typography(feature.clone()))
                {
                    let font_family = clip
                        .details
                        .get("fontFamily")
                        .and_then(|v| v.as_str())
                        .unwrap_or("<unknown>");
                    issues.push(PreflightIssue {
                        clip_id: clip_id.clone(),
                        operation: format!("typography:font_family={}", font_family),
                        family: "typography".to_string(),
                        severity: IssueSeverity::Warning,
                        detail: format!(
                            "Text/caption feature '{}' (font '{}') is not supported by the native renderer",
                            detail_key, font_family
                        ),
                    });
                }
            }
        }

        for transition in &snapshot.transitions {
            if !self.registry.is_transition_supported(&transition.kind) {
                issues.push(PreflightIssue {
                    clip_id: format!("transition:{}", transition.id),
                    operation: format!("transition:{}", transition.kind),
                    family: "transition".to_string(),
                    // NO-FAKE-PARITY: a transition the active backend cannot
                    // render must BLOCK the export, never be quietly swapped
                    // for a different effect. Substituting cross-dissolve
                    // would produce a file that looks successful while
                    // containing the wrong transition — the user would only
                    // discover it after delivery. The issue names the exact
                    // kind and the backend gap so the user can switch backend
                    // or pick a supported transition.
                    severity: IssueSeverity::Unsupported,
                    detail: format!(
                        "Transition '{}' (id={}) has no implementation on the active native backend. \
                         The export will not substitute a different transition — switch to a backend \
                         that supports it or replace the transition. \
                         Unsupported transitions must never be silently replaced (NO-FAKE-PARITY).",
                        transition.kind, transition.id
                    ),
                });
            }
        }

        if snapshot.global_grading.enabled {
            issues.push(PreflightIssue {
                clip_id: "project".to_string(),
                operation: "global_grading".to_string(),
                family: "color_grading".to_string(),
                severity: IssueSeverity::Unsupported,
                detail: "Global grading is deserialized but not yet applied in the native renderer"
                    .to_string(),
            });
        }

        let valid = structural.valid
            && !issues
                .iter()
                .any(|i| i.severity == IssueSeverity::Unsupported);

        PreflightReport {
            valid,
            issues,
            structural_validation: structural,
        }
    }

    pub fn check_project(&self, project: &ProjectState) -> PreflightReport {
        let mut issues: Vec<PreflightIssue> = Vec::new();

        for clip in &project.clips {
            for effect in &clip.effects {
                let is_enabled = effect
                    .params
                    .get("__muted")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !is_enabled && !self.registry.is_effect_supported(&effect.kind) {
                    issues.push(PreflightIssue {
                        clip_id: clip.id.clone(),
                        operation: format!("effect:{}", effect.kind),
                        family: "effect".to_string(),
                        severity: IssueSeverity::Unsupported,
                        detail: format!(
                            "Effect '{}' is not supported by the native renderer",
                            effect.kind
                        ),
                    });
                }
            }
        }

        for transition in &project.transitions {
            if !self.registry.is_transition_supported(&transition.kind) {
                issues.push(PreflightIssue {
                    clip_id: format!("transition:{}", transition.id),
                    operation: format!("transition:{}", transition.kind),
                    family: "transition".to_string(),
                    // Same rule as `check_snapshot`: an unrenderable transition
                    // blocks the export. It is never silently swapped for
                    // cross-dissolve, because that would report success for a
                    // file containing the wrong transition.
                    severity: IssueSeverity::Unsupported,
                    detail: format!(
                        "Transition '{}' (id={}) has no implementation on the active native backend. \
                         The export will not substitute a different transition — switch to a backend \
                         that supports it or replace the transition. \
                         Unsupported transitions must never be silently replaced (NO-FAKE-PARITY).",
                        transition.kind, transition.id
                    ),
                });
            }
        }

        if project.global_grading.enabled {
            issues.push(PreflightIssue {
                clip_id: "project".to_string(),
                operation: "global_grading".to_string(),
                family: "color_grading".to_string(),
                severity: IssueSeverity::Unsupported,
                detail: "Global grading is not yet applied in the native renderer".to_string(),
            });
        }

        let valid = !issues
            .iter()
            .any(|i| i.severity == IssueSeverity::Unsupported);

        PreflightReport {
            valid,
            issues,
            structural_validation: validator::ValidationResult {
                structural_errors: vec![],
                semantic_warnings: vec![],
                valid: true,
            },
        }
    }
}
