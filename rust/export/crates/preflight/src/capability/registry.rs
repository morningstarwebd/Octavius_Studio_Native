use std::collections::HashSet;
use super::types::{Capability, FeatureSource, UnsupportedFeature};
use super::effects::EffectKind;
use super::transitions::TransitionKind;
use super::features::{AnimationKind, BlendModeKind, ClipTypeKind, MaskType, TypographyFeature};

#[derive(Debug, Clone)]
pub struct CapabilityRegistry {
    pub(crate) effects: HashSet<EffectKind>,
    pub(crate) blend_modes: HashSet<BlendModeKind>,
    pub(crate) transitions: HashSet<TransitionKind>,
    pub(crate) masks: HashSet<MaskType>,
    pub(crate) typography: HashSet<TypographyFeature>,
    pub(crate) animations: HashSet<AnimationKind>,
    pub(crate) clip_types: HashSet<ClipTypeKind>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self {
            effects: HashSet::new(),
            blend_modes: HashSet::new(),
            transitions: HashSet::new(),
            masks: HashSet::new(),
            typography: HashSet::new(),
            animations: HashSet::new(),
            clip_types: HashSet::new(),
        }
    }

    pub fn register_effect(&mut self, kind: EffectKind) {
        self.effects.insert(kind);
    }

    pub fn register_blend_mode(&mut self, kind: BlendModeKind) {
        self.blend_modes.insert(kind);
    }

    pub fn register_transition(&mut self, kind: TransitionKind) {
        self.transitions.insert(kind);
    }

    pub fn register_mask(&mut self, kind: MaskType) {
        self.masks.insert(kind);
    }

    pub fn register_typography(&mut self, feature: TypographyFeature) {
        self.typography.insert(feature);
    }

    pub fn register_animation(&mut self, kind: AnimationKind) {
        self.animations.insert(kind);
    }

    pub fn register_clip_type(&mut self, kind: ClipTypeKind) {
        self.clip_types.insert(kind);
    }

    pub fn is_supported(&self, cap: &Capability) -> bool {
        match cap {
            Capability::Effect(k) => self.effects.contains(k),
            Capability::BlendMode(k) => self.blend_modes.contains(k),
            Capability::Transition(k) => self.transitions.contains(k),
            Capability::Mask(k) => self.masks.contains(k),
            Capability::Typography(k) => self.typography.contains(k),
            Capability::Animation(k) => self.animations.contains(k),
            Capability::ClipType(k) => self.clip_types.contains(k),
        }
    }

    pub fn is_effect_supported(&self, kind: &str) -> bool {
        EffectKind::from_str(kind)
            .map(|k| self.effects.contains(&k))
            .unwrap_or(false)
    }

    /// PREVIEW_FIX 1.3 — stage-aware capabilities. `is_effect_supported`
    /// above is ambiguous ("processable somewhere"); these distinguish the
    /// video pixel stage from the audio DSP stage.
    pub fn is_audio_effect_supported(&self, kind: &str) -> bool {
        EffectKind::from_str(kind)
            .map(|k| k.is_audio() && self.effects.contains(&k))
            .unwrap_or(false)
    }

    /// True only when a non-audio kind is registered. Audio-rack kinds are
    /// never video-pixel supported, even though the mixer processes them.
    pub fn is_video_pixel_effect_supported(&self, kind: &str) -> bool {
        EffectKind::from_str(kind)
            .map(|k| !k.is_audio() && self.effects.contains(&k))
            .unwrap_or(false)
    }

    pub fn is_blend_mode_supported(&self, kind: &str) -> bool {
        BlendModeKind::from_str(kind)
            .map(|k| self.blend_modes.contains(&k))
            .unwrap_or(false)
    }

    pub fn is_transition_supported(&self, kind: &str) -> bool {
        TransitionKind::from_str(kind)
            .map(|k| self.transitions.contains(&k))
            .unwrap_or(false)
    }

    pub fn supported_effect_kinds(&self) -> Vec<&'static str> {
        self.effects.iter().map(|k| k.as_str()).collect()
    }

    pub fn supported_blend_modes(&self) -> Vec<&'static str> {
        self.blend_modes.iter().map(|k| k.as_str()).collect()
    }

    pub fn supported_transitions(&self) -> Vec<&'static str> {
        self.transitions.iter().map(|k| k.as_str()).collect()
    }
}

impl Default for CapabilityRegistry {
    fn default() -> Self {
        Self::with_currently_supported()
    }
}
