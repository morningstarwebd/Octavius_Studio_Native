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
}
