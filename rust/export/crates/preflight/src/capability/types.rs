use super::effects::EffectKind;
use super::features::{AnimationKind, BlendModeKind, ClipTypeKind, MaskType, TypographyFeature};
use super::transitions::TransitionKind;

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub enum Capability {
    Effect(EffectKind),
    BlendMode(BlendModeKind),
    Transition(TransitionKind),
    Mask(MaskType),
    Typography(TypographyFeature),
    Animation(AnimationKind),
    ClipType(ClipTypeKind),
}

impl Capability {
    pub fn family(&self) -> &'static str {
        match self {
            Capability::Effect(_) => "effect",
            Capability::BlendMode(_) => "blend_mode",
            Capability::Transition(_) => "transition",
            Capability::Mask(_) => "mask",
            Capability::Typography(_) => "typography",
            Capability::Animation(_) => "animation",
            Capability::ClipType(_) => "clip_type",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Capability::Effect(k) => k.as_str(),
            Capability::BlendMode(k) => k.as_str(),
            Capability::Transition(k) => k.as_str(),
            Capability::Mask(k) => k.as_str(),
            Capability::Typography(k) => k.as_str(),
            Capability::Animation(k) => k.as_str(),
            Capability::ClipType(k) => k.as_str(),
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]

pub enum FeatureSource {
    Clip { clip_id: String },
    Transition { transition_id: String },
    Project,
}

#[derive(Debug, Clone)]
pub struct UnsupportedFeature {
    pub feature: Capability,
    pub source: FeatureSource,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct CapabilityReport {
    /// True only if the GPU executor supports every requirement.
    pub gpu_supported: bool,
    /// True only if the CPU renderer supports every requirement.
    pub cpu_supported: bool,
    /// Features the GPU executor cannot handle.
    pub gpu_unsupported: Vec<UnsupportedFeature>,
    /// Features the CPU renderer cannot handle.
    pub cpu_unsupported: Vec<UnsupportedFeature>,
    /// Every feature requirement discovered in the project.
    pub requirements: Vec<(Capability, FeatureSource)>,
    pub gpu_reasons: Vec<String>,
    pub cpu_reasons: Vec<String>,
}

impl CapabilityReport {
    pub fn any_backend_supported(&self) -> bool {
        self.gpu_supported || self.cpu_supported
    }

    pub fn preferred_backend(&self) -> Option<&'static str> {
        if self.gpu_supported {
            Some("gpu")
        } else if self.cpu_supported {
            Some("cpu")
        } else {
            None
        }
    }

    /// True when every feature the GPU executor lacks is a transition the CPU
    /// compositor draws FRAME BY FRAME — a donor (FilmCraft) kind with a CPU
    /// kernel and no WGSL shader, the only kind the analyzer records as
    /// GPU-unsupported while the CPU has it.
    ///
    /// Such a project keeps a GPU session: `RenderPipeline` routes just the
    /// transition-window frames to the CPU compositor, so one adopted 0.5 s
    /// transition no longer puts a multi-minute export entirely on the CPU
    /// backend. Any other GPU gap (effects, blend modes, masks) still forces
    /// whole-session CPU.
    pub fn gpu_gaps_are_per_frame_cpu_transitions(&self) -> bool {
        !self.gpu_unsupported.is_empty()
            && self
                .gpu_unsupported
                .iter()
                .all(|u| matches!(&u.feature, Capability::Transition(_)))
    }

    /// True when every GPU gap can be rendered by the CPU compositor on the
    /// frame that carries it: adopted transitions and the pinned CPU-only
    /// effects (temporal / glyph rasterisation / plain alias donor kernels,
    /// F-08-Alias). This keeps the GPU session
    /// alive and prevents one CPU-only clip from forcing the whole export to
    /// the CPU backend. Any other gap still forces whole-session CPU.
    pub fn gpu_gaps_are_per_frame_cpu_capabilities(&self) -> bool {
        !self.gpu_unsupported.is_empty()
            && self.gpu_unsupported.iter().all(|u| match &u.feature {
                Capability::Transition(_) => true,
                Capability::Effect(kind) => {
                    ner_protocol::effect_backends::is_gpu_unsupported_effect(kind.as_str())
                }
                _ => false,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_with_gaps(gaps: Vec<Capability>) -> CapabilityReport {
        CapabilityReport {
            gpu_supported: false,
            cpu_supported: true,
            gpu_unsupported: gaps
                .into_iter()
                .map(|feature| UnsupportedFeature {
                    feature,
                    source: FeatureSource::Project,
                    reason: "test gap".to_string(),
                })
                .collect(),
            cpu_unsupported: Vec::new(),
            requirements: Vec::new(),
            gpu_reasons: Vec::new(),
            cpu_reasons: Vec::new(),
        }
    }

    #[test]
    fn hybrid_predicate_accepts_pinned_cpu_only_effects_and_transitions() {
        let report = report_with_gaps(vec![
            Capability::Effect(EffectKind::TemporalEcho),
            Capability::Effect(EffectKind::SimpleText),
        ]);
        assert!(report.gpu_gaps_are_per_frame_cpu_capabilities());
    }

    #[test]
    fn hybrid_predicate_rejects_an_unpinned_effect_gap() {
        let report = report_with_gaps(vec![Capability::Effect(EffectKind::Brightness)]);
        assert!(!report.gpu_gaps_are_per_frame_cpu_capabilities());
    }
}
